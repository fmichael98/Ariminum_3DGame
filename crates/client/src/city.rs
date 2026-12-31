//! The city as Bevy draws it.
//!
//! Everything heavy (tangents, packing the vertices) happens in
//! [`prepare`], away from the main thread; [`spawn`] only hands the results
//! to the renderer. Vertices are packed to less than half their size: the whole
//! city must fit beside its pictures in the memory of the card.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::{
    Indices, MeshAttributeCompressionFlags, MeshCompressionArgs, PrimitiveTopology,
    VertexAttributeValues,
};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::tasks::ComputeTaskPool;
use game_app::domain::matter::Matter;
use game_app::domain::rng::DetRng;
use game_app::layers;
use game_app::scenery::{self, Content, Cover, Lamp, Picture, Scenery, Surface, Tree};

use crate::night::{self, HourlyLooks, Lamps, PaintedSky};

/// From how far a tree is a dot and is not drawn, in metres.
const NO_CROWNS: f32 = 1500.0;
/// Pictures repeated more times than this keep whole coordinates.
const MOST_REPEATED: f32 = 48.0;

/// How far a piece of the city is worth drawing.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CityPiece {
    /// Walls, roofs, ground.
    Large,
    /// Railings, shutters, beams: dots from afar.
    Fine,
}

/// How rooms with somebody in shine at night: lamps, candles, a screen.
const SHINES: [LinearRgba; 3] = [
    LinearRgba::rgb(1.55, 0.86, 0.34),
    LinearRgba::rgb(1.35, 0.98, 0.58),
    LinearRgba::rgb(0.42, 0.62, 0.95),
];
/// How much farther from the walls the dirt is drawn, in metres.
const FILM_OUT: f32 = 0.005;
/// Which part of the windows is lit, and of the shop fronts.
const AWAKE: f32 = 0.3;
const OPEN: f32 = 0.42;

/// A piece ready for the renderer.
#[derive(Debug)]
pub struct Dressed {
    surface: usize,
    mesh: Mesh,
    size: CityPiece,
    /// Panes with a light behind, as a place in [`SHINES`].
    shine: Option<usize>,
    /// One walks on it: by night it is wet.
    paved: bool,
    /// Flat ground shades nothing.
    casts_shadow: bool,
}

/// A city ready to be shown.
#[derive(Debug)]
pub struct Prepared {
    /// Its geometry.
    pub pieces: Vec<Dressed>,
    /// Where trees stand.
    pub trees: Vec<Tree>,
    /// How many triangles it has, each crown counted once.
    pub triangles: usize,
    crowns: Vec<[Mesh; 2]>,
    surfaces: Vec<Surface>,
    pictures: Vec<Image>,
    /// For each surface with panes, what shines of it.
    rooms: Vec<(usize, Option<Image>)>,
    leaves: Option<usize>,
    far_from: f32,
    towards_sun: Vec3,
    lamps: Vec<Lamp>,
    sky: PaintedSky,
}

/// Which way the sun is, as the map suggests.
#[derive(Resource, Debug, Clone, Copy)]
pub struct TowardsSun(pub Vec3);

/// How large the box around some points is, on its longest side.
fn extent<const N: usize>(points: &[[f32; N]]) -> f32 {
    (0..N)
        .map(|axis| {
            let (low, high) = points
                .iter()
                .fold((f32::MAX, f32::MIN), |(low, high), point| {
                    (low.min(point[axis]), high.max(point[axis]))
                });
            high - low
        })
        .fold(0.0, f32::max)
}

/// A mesh with tangents and packed vertices.
fn dress(from: scenery::Mesh) -> Mesh {
    let mut packing = MeshCompressionArgs::regular();
    // Packed positions make the pieces vanish in Bevy 0.20.1 (seen on this
    // map), and would save four bytes only.
    packing.compress_attributes -= MeshAttributeCompressionFlags::COMPRESS_POSITION;
    if extent(&from.uvs) > MOST_REPEATED {
        packing.compress_attributes -= MeshAttributeCompressionFlags::COMPRESS_UV0;
    }
    // Only the renderer needs the triangles: no copy stays in main memory.
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, from.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, from.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, from.uvs)
    .with_inserted_indices(Indices::U32(from.indices));
    if !from.tints.is_empty() {
        let tints: Vec<[f32; 4]> = from
            .tints
            .iter()
            .map(|tint| tint.map(|part| f32::from(part) / 255.0))
            .collect();
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_COLOR,
            VertexAttributeValues::Float32x4(tints),
        );
    }
    if let Err(problem) = mesh.generate_tangents() {
        // Without them the relief is flat: seen, not fatal.
        warn!("a piece without tangents: {problem}");
    }
    match mesh.compressed_mesh(&packing) {
        Ok(mesh) => mesh,
        Err((mesh, problems)) => {
            warn!("a piece is not packed: {problems:?}");
            mesh
        }
    }
}

fn is_flat_ground(piece: &scenery::Piece) -> bool {
    matches!(
        piece.matter,
        Matter::Paving | Matter::Asphalt | Matter::Gravel | Matter::Earth | Matter::Water
    ) && piece.mesh.normals.iter().all(|normal| normal[1] > 0.5)
}

fn image_of(picture: Picture) -> Image {
    let format = match picture.content {
        Content::Colour | Content::CutOut | Content::Film => TextureFormat::Rgba8UnormSrgb,
        Content::Data => TextureFormat::Rgba8Unorm,
    };
    let size = Extent3d {
        width: picture.size,
        height: picture.size,
        depth_or_array_layers: 1,
    };
    let mut image = Image::new_uninit(
        size,
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(picture.pixels);
    image.texture_descriptor.mip_level_count = picture.levels;
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
    image
}

/// The first corner of the pane a corner belongs to.
fn root(first: &mut [u32], mut corner: u32) -> u32 {
    while first[corner as usize] != corner {
        first[corner as usize] = first[first[corner as usize] as usize];
        corner = first[corner as usize];
    }
    corner
}

/// Divides the panes of a mesh among those in the dark and those with a
/// light behind: the triangles that share corners are one pane, and where it
/// is decides. The same window is lit every night.
fn lit_panes(mesh: &scenery::Mesh, part: f32) -> [Vec<u32>; 1 + SHINES.len()] {
    // Each corner points to another of its pane, down to the first.
    let mut first: Vec<u32> = (0..mesh.positions.len() as u32).collect();
    let (triangles, _) = mesh.indices.as_chunks::<3>();
    for [a, b, c] in triangles {
        for other in [b, c] {
            let (one, other) = (root(&mut first, *a), root(&mut first, *other));
            first[one.max(other) as usize] = one.min(other);
        }
    }
    let mut kinds: [Vec<u32>; 1 + SHINES.len()] = Default::default();
    for triangle in triangles {
        let place = mesh.positions[root(&mut first, triangle[0]) as usize];
        // Decimetres: the last digits of a position do not change its fate.
        let [x, y, z] = place.map(|part| (part * 10.0).round() as i64 as u64);
        let mut rng = DetRng::new(x ^ y.rotate_left(21) ^ z.rotate_left(42));
        let kind = if rng.unit() < part {
            // Nearly all are warm; now and then a screen.
            [1, 1, 1, 2, 2, 2, 2, 3][(rng.unit() * 7.99) as usize]
        } else {
            0
        };
        kinds[kind].extend(triangle);
    }
    kinds
}

/// Only some triangles of a mesh, with the corners they need.
fn only(mesh: &scenery::Mesh, indices: &[u32]) -> scenery::Mesh {
    let mut places = vec![u32::MAX; mesh.positions.len()];
    let mut out = scenery::Mesh::default();
    for index in indices {
        let at = *index as usize;
        if places[at] == u32::MAX {
            places[at] = out.positions.len() as u32;
            out.positions.push(mesh.positions[at]);
            out.normals.push(mesh.normals[at]);
            out.uvs.push(mesh.uvs[at]);
            if let Some(tint) = mesh.tints.get(at) {
                out.tints.push(*tint);
            }
        }
        out.indices.push(places[at]);
    }
    out
}

/// What shines of a window: its panes, which its picture paints dark, with
/// something like a curtain; not its frame.
fn room_of(picture: &Picture) -> Picture {
    let mut room = picture.clone();
    let (mut start, mut side) = (0, picture.size as usize);
    for _ in 0..picture.levels {
        let end = (start + side * side * 4).min(room.pixels.len());
        let (pixels, _) = room.pixels[start..end].as_chunks_mut::<4>();
        for (at, pixel) in pixels.iter_mut().enumerate() {
            let light = pixel[..3].iter().map(|part| f32::from(*part)).sum::<f32>() / 765.0;
            let pane = ((0.62 - light) * 5.0).clamp(0.0, 1.0);
            let (x, y) = (
                (at % side) as f32 / side as f32,
                (at / side) as f32 / side as f32,
            );
            let folds = 0.86 + 0.14 * (x * 61.0).sin() * (x * 23.0 + 1.0).sin();
            let shade = (1.0 - (y - 0.45).abs() * 0.6) * folds;
            let value = (pane * shade * 255.0) as u8;
            *pixel = [value, value, value, 255];
        }
        start = end;
        side = (side / 2).max(1);
    }
    room
}

/// Does the heavy work. Slow: call it from a thread of its own.
pub fn prepare(mut scenery: Scenery) -> Prepared {
    let triangles = scenery.triangles();
    let surfaces = &scenery.surfaces;
    let lifted = layers::part(&mut scenery.pieces, |piece| {
        let surface = surfaces.get(piece.surface)?;
        (surface.cover == Cover::Whole).then(|| rank(&surface.name))
    });
    info!("{lifted} faces lay at the very height of another");
    let pool = ComputeTaskPool::get();
    let surfaces = &scenery.surfaces;
    let pieces = pool
        .scope(|scope| {
            for piece in scenery.pieces {
                let name = surfaces
                    .get(piece.surface)
                    .map_or("", |surface| surface.name.as_str());
                let film = surfaces
                    .get(piece.surface)
                    .is_some_and(|surface| surface.cover == Cover::Film);
                let size = match name {
                    _ if film => CityPiece::Fine,
                    "metal" | "shutter" | "wood" => CityPiece::Fine,
                    _ => CityPiece::Large,
                };
                let awake = match name {
                    "window" => AWAKE,
                    "glass" => OPEN,
                    _ => 0.0,
                };
                scope.spawn(async move { dress_piece(piece, size, awake, film) });
            }
        })
        .into_iter()
        .flatten()
        .collect();
    let rooms = scenery
        .surfaces
        .iter()
        .enumerate()
        .filter(|(_, surface)| matches!(surface.name.as_str(), "window" | "glass"))
        .map(|(index, surface)| {
            let picture = surface.colour.filter(|_| surface.name == "window");
            let picture = picture.and_then(|picture| scenery.pictures.get(picture));
            (index, picture.map(|picture| image_of(room_of(picture))))
        })
        .collect();
    let crowns = pool.scope(|scope| {
        for crown in scenery.crowns {
            scope.spawn(async move { [dress(crown.near), dress(crown.far)] });
        }
    });
    Prepared {
        pieces,
        crowns,
        triangles,
        rooms,
        trees: scenery.trees,
        surfaces: scenery.surfaces,
        pictures: scenery.pictures.into_iter().map(image_of).collect(),
        leaves: scenery.leaves,
        far_from: scenery.far_from,
        towards_sun: scenery.towards_sun,
        lamps: scenery.lamps,
        sky: night::paint_sky(),
    }
}

/// A piece of the package, whole, or divided by who is awake behind it.
fn dress_piece(mut piece: scenery::Piece, size: CityPiece, awake: f32, film: bool) -> Vec<Dressed> {
    if film {
        farther_out(&mut piece.mesh);
    }
    let casts_shadow = !film && !is_flat_ground(&piece);
    let paved = !film && matches!(piece.matter, Matter::Paving | Matter::Asphalt);
    let surface = piece.surface;
    let whole = |mesh, shine| Dressed {
        surface,
        mesh: dress(mesh),
        size,
        shine,
        paved,
        casts_shadow,
    };
    if awake <= 0.0 {
        return vec![whole(piece.mesh, None)];
    }
    lit_panes(&piece.mesh, awake)
        .iter()
        .enumerate()
        .filter(|(_, indices)| !indices.is_empty())
        .map(|(kind, indices)| whole(only(&piece.mesh, indices), kind.checked_sub(1)))
        .collect()
}

/// Who is seen when two flat things of the map lie at the very same height:
/// what trims goes over what it trims (see [`layers`]).
fn rank(name: &str) -> u8 {
    match name {
        "marble" | "stone" | "limestone" | "sandstone" | "granite" | "kerb" | "paint" => 3,
        "grating" | "metal" | "porphyry" | "porphyry_pointed" => 2,
        "plaster" | "brick" | "pale_brick" | "old_brick" | "worn_brick" | "ashlar" | "corten" => 1,
        _ => 0,
    }
}

/// The dirt is drawn a few millimetres in front of the walls: from the other
/// side of a square that is too little. It goes out by as much again.
fn farther_out(mesh: &mut scenery::Mesh) {
    for (place, normal) in mesh.positions.iter_mut().zip(&mesh.normals) {
        for (place, normal) in place.iter_mut().zip(normal) {
            *place += normal * FILM_OUT;
        }
    }
}

/// The material of a surface: the package says colour, relief and
/// roughness; what shines and lets light through is ours to say.
fn material_of(surface: &Surface, pictures: &[Handle<Image>]) -> StandardMaterial {
    let picture = |index: Option<usize>| index.and_then(|index| pictures.get(index)).cloned();
    let [red, green, blue, alpha] = surface.base;
    let base = StandardMaterial {
        base_color: Color::linear_rgba(red, green, blue, alpha),
        base_color_texture: picture(surface.colour),
        normal_map_texture: picture(surface.relief),
        metallic_roughness_texture: picture(surface.occlusion_roughness),
        occlusion_texture: picture(surface.occlusion_roughness),
        perceptual_roughness: surface.roughness,
        metallic: 0.0,
        ..default()
    };
    if surface.cover == Cover::Film {
        return StandardMaterial {
            alpha_mode: AlphaMode::Blend,
            ..base
        };
    }
    if surface.cover == Cover::CutOut {
        // The normals of leaves say how the crown faces, not the card: they
        // must not be turned for who sees its back (`double_sided`).
        return StandardMaterial {
            alpha_mode: AlphaMode::Mask(0.5),
            cull_mode: None,
            double_sided: false,
            diffuse_transmission: 0.25,
            reflectance: 0.2,
            ..base
        };
    }
    match surface.name.as_str() {
        "glass" | "window" => StandardMaterial {
            reflectance: 0.5,
            ..base
        },
        "water" => StandardMaterial {
            reflectance: 0.6,
            ..base
        },
        _ => base,
    }
}

/// Hands a prepared city to the renderer.
pub fn spawn(
    commands: &mut Commands,
    prepared: Prepared,
    meshes: &mut Assets<Mesh>,
    images: &mut Assets<Image>,
    materials: &mut Assets<StandardMaterial>,
) {
    let pictures: Vec<Handle<Image>> = prepared
        .pictures
        .into_iter()
        .map(|image| images.add(image))
        .collect();
    let looks: Vec<Handle<StandardMaterial>> = prepared
        .surfaces
        .iter()
        .map(|surface| materials.add(material_of(surface, &pictures)))
        .collect();
    // For each surface with panes, a look for each way a room shines.
    let mut hourly = HourlyLooks::default();
    let mut rooms: Vec<(usize, [Handle<StandardMaterial>; SHINES.len()])> = Vec::new();
    for (surface, picture) in prepared.rooms {
        let Some(plain) = prepared.surfaces.get(surface) else {
            continue;
        };
        let shown = picture.map(|picture| images.add(picture));
        // A shop front has no picture of its room: it shines less, evenly.
        let strength = if shown.is_some() { 1.0 } else { 0.3 };
        let shining = SHINES.map(|shine| {
            let look = materials.add(StandardMaterial {
                emissive_texture: shown.clone(),
                ..material_of(plain, &pictures)
            });
            hourly.lit.push((look.clone(), shine * strength));
            look
        });
        rooms.push((surface, shining));
    }
    for (index, (look, surface)) in looks.iter().zip(&prepared.surfaces).enumerate() {
        if prepared
            .pieces
            .iter()
            .any(|piece| piece.surface == index && piece.paved)
        {
            hourly.paved.push((look.clone(), surface.roughness));
        }
    }
    commands.insert_resource(hourly);
    commands.insert_resource(TowardsSun(prepared.towards_sun));
    commands.insert_resource(Lamps(prepared.lamps));
    night::hang_sky(commands, prepared.sky, images);
    for piece in prepared.pieces {
        let shining = piece.shine.and_then(|shine| {
            let (_, looks) = rooms
                .iter()
                .find(|(surface, _)| *surface == piece.surface)?;
            looks.get(shine)
        });
        let Some(look) = shining.or(looks.get(piece.surface)) else {
            continue;
        };
        let mut spawned = commands.spawn((
            Mesh3d(meshes.add(piece.mesh)),
            MeshMaterial3d(look.clone()),
            piece.size,
            VisibilityRange::abrupt(0.0, f32::MAX),
        ));
        if !piece.casts_shadow {
            spawned.insert(NotShadowCaster);
        }
    }
    let Some(leaves) = prepared.leaves.and_then(|index| looks.get(index)) else {
        return;
    };
    let crowns: Vec<[Handle<Mesh>; 2]> = prepared
        .crowns
        .into_iter()
        .map(|pair| pair.map(|mesh| meshes.add(mesh)))
        .collect();
    // At once and not little by little: crowns full of holes fade to ghosts.
    let ranges = [(0.0, prepared.far_from), (prepared.far_from, NO_CROWNS)];
    for tree in &prepared.trees {
        let Some(crown) = crowns.get(tree.crown) else {
            continue;
        };
        for (mesh, (from, to)) in crown.iter().zip(ranges) {
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(leaves.clone()),
                Transform {
                    translation: tree.at,
                    rotation: tree.turn,
                    scale: tree.scale,
                },
                VisibilityRange::abrupt(from, to),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(side: f32, tint: bool) -> scenery::Mesh {
        scenery::Mesh {
            positions: vec![
                [0.0, 0.0, 0.0],
                [0.0, 0.0, side],
                [side, 0.0, side],
                [side, 0.0, 0.0],
            ],
            normals: vec![[0.0, 1.0, 0.0]; 4],
            uvs: vec![[0.0, 0.0], [0.0, side], [side, side], [side, 0.0]],
            tints: if tint {
                vec![[255, 0, 0, 255]; 4]
            } else {
                Vec::new()
            },
            indices: vec![0, 1, 2, 0, 2, 3],
        }
    }

    fn bytes(mesh: &Mesh) -> u64 {
        mesh.get_vertex_size()
    }

    #[test]
    fn vertices_are_packed_as_far_as_nothing_is_lost() {
        let (small, large) = (dress(square(20.0, true)), dress(square(5000.0, false)));
        // Whole positions; packed normal, coordinates, tangent and tint.
        assert_eq!(bytes(&small), 12 + 4 + 4 + 4 + 4);
        // Repeated many times, the coordinates stay whole too.
        assert_eq!(bytes(&large), 12 + 4 + 8 + 4);
        assert!(matches!(small.indices(), Some(Indices::U16(_))));
    }

    #[test]
    fn leaves_have_holes_and_unknown_surfaces_are_just_drawn() {
        let surface = |name: &str, cover| Surface {
            name: name.to_owned(),
            base: [1.0; 4],
            roughness: 1.0,
            colour: Some(0),
            relief: Some(9),
            occlusion_roughness: None,
            cover,
        };
        let pictures = [Handle::default()];
        let leaves = material_of(&surface("fronds", Cover::CutOut), &pictures);
        assert!(leaves.cull_mode.is_none() && !leaves.double_sided);
        let new = material_of(&surface("moonstone", Cover::Whole), &pictures);
        assert!(new.base_color_texture.is_some() && new.normal_map_texture.is_none());
        let marble = material_of(&surface("marble", Cover::Whole), &pictures);
        let slabs = material_of(&surface("slabs", Cover::Whole), &pictures);
        assert!(rank("marble") > rank("slabs"), "one of the two wins");
        // Written in the depth it would be centimetres, on what is near.
        assert_eq!((marble.depth_bias, slabs.depth_bias), (0.0, 0.0));
        let dirt = material_of(&surface("stains", Cover::Film), &pictures);
        assert_eq!(
            (dirt.alpha_mode, new.alpha_mode),
            (AlphaMode::Blend, AlphaMode::Opaque)
        );
    }

    #[test]
    fn a_window_is_lit_whole_and_always_the_same() {
        // A hundred panes in a row, two triangles each.
        let mut wall = scenery::Mesh::default();
        for pane in 0..100u32 {
            let mut one = square(0.5, true);
            for corner in &mut one.positions {
                corner[0] += pane as f32 * 2.0;
            }
            let first = wall.positions.len() as u32;
            wall.positions.extend(one.positions);
            wall.normals.extend(one.normals);
            wall.uvs.extend(one.uvs);
            wall.tints.extend(one.tints);
            wall.indices
                .extend(one.indices.iter().map(|index| first + index));
        }
        let kinds = lit_panes(&wall, 0.3);
        assert_eq!(kinds, lit_panes(&wall, 0.3));
        assert_eq!(kinds.iter().map(Vec::len).sum::<usize>(), 600);
        let whole = kinds.iter().all(|indices| indices.len().is_multiple_of(6));
        assert!(whole, "no half panes");
        let lit = 100 - kinds[0].len() / 6;
        assert!((15..45).contains(&lit), "{lit}");
        let some = only(&wall, &kinds[0]);
        assert_eq!(some.positions.len(), kinds[0].len() / 6 * 4);
        assert_eq!(some.tints.len(), some.positions.len());
    }

    #[test]
    fn the_panes_shine_and_the_frame_does_not() {
        let picture = Picture {
            size: 2,
            levels: 1,
            content: Content::Colour,
            pixels: [[60, 62, 68, 255], [245, 245, 245, 255]].concat().repeat(2),
        };
        let room = room_of(&picture);
        assert!(
            room.pixels[0] > 90 && room.pixels[4] == 0,
            "{:?}",
            room.pixels
        );
    }

    #[test]
    fn only_flat_ground_shades_nothing() {
        let piece = |matter, mesh| scenery::Piece {
            name: String::new(),
            surface: 0,
            matter,
            mesh,
        };
        assert!(is_flat_ground(&piece(Matter::Paving, square(3.0, false))));
        assert!(!is_flat_ground(&piece(
            Matter::Terracotta,
            square(3.0, false)
        )));
        let mut step = square(3.0, false);
        step.normals[0] = [1.0, 0.0, 0.0];
        assert!(!is_flat_ground(&piece(Matter::Paving, step)));
    }
}
