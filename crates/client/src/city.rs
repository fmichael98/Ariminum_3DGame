//! The city as Bevy draws it.
//!
//! Everything heavy happens in a [`Wardrobe`], away from the main thread and
//! a batch at a time; [`Fitting`] hands what is ready to the renderer, as
//! much of it in a frame as the frame can bear. Vertices are packed to less
//! than half their size: the whole city must fit beside its pictures in the
//! memory of the card.

use std::collections::VecDeque;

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
use game_app::domain::matter::Matter;
use game_app::domain::rng::DetRng;
use game_app::errands::{Batch, Errand};
use game_app::kept::CityLifts;
use game_app::layers::{self, Layers, Lifts};
use game_app::ports::{Gallery, SourceError};
use game_app::scenery::{self, Content, Cover, Lamp, Picture, Placed, Scenery, Surface, Tree};
use game_app::{parallel, tangents, whole};

use crate::config::{Hour, Quality};
use crate::night::{self, HourlyLooks, Lamps, PaintedSky};
use crate::street::{Leaves, PieceOf};
use crate::weave::{Look, Weaving, Woven, is_light};

/// The leaves of a tree.
#[derive(Component, Debug)]
pub struct Crown;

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
    /// Chairs, cones: sooner still.
    Small,
}

impl CityPiece {
    /// From how far it is drawn: by night the haze hides what is far.
    pub fn seen(self, hour: Hour) -> VisibilityRange {
        let farthest = match (self, hour) {
            (Self::Large, Hour::Night) => 760.0,
            (Self::Large, Hour::Day) => 30_000.0,
            (Self::Fine, Hour::Night) => 230.0,
            (Self::Fine, Hour::Day) => 420.0,
            (Self::Small, Hour::Night) => 110.0,
            (Self::Small, Hour::Day) => 190.0,
        };
        VisibilityRange {
            use_aabb: true,
            ..VisibilityRange::abrupt(0.0, farthest)
        }
    }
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
    /// Flat ground shades nothing.
    casts_shadow: bool,
}

/// What all the pieces of a city have in common, and who is to come.
#[derive(Debug)]
pub struct Cloth {
    /// How many triangles the city has, each crown counted once.
    pub triangles: usize,
    /// How many pictures are to come.
    pub pictures: usize,
    surfaces: Vec<Surface>,
    /// The surfaces one walks on: by night they are wet.
    paved: Vec<usize>,
    /// For each surface with panes, the picture of what shines of it.
    rooms: Vec<(usize, Option<usize>)>,
    crowns: Vec<[Mesh; 2]>,
    /// For each shape of the things of the street, its meshes.
    shapes: Vec<Vec<Worn>>,
    /// The hedges as they are, to be parted by who goes through them.
    hedges: Leaves,
    leaves: Option<usize>,
    far_from: f32,
    towards_sun: Vec3,
    lamps: Vec<Lamp>,
}

/// A mesh of a thing of the street.
#[derive(Debug)]
struct Worn<M = Mesh> {
    /// Of which of its pieces.
    piece: u8,
    surface: usize,
    mesh: M,
    size: CityPiece,
    casts_shadow: bool,
}

/// Something ready to be handed to the renderer.
#[derive(Debug)]
pub enum Parcel {
    /// A picture, by its place; of a window, also what shines of it.
    Picture(usize, Box<Image>, Option<Box<Image>>),
    /// A batch of the city.
    Batch(usize, Vec<Dressed>, Vec<Tree>, Vec<(u32, Placed)>),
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
pub(crate) fn dress(from: scenery::Mesh) -> Mesh {
    let along = tangents::of(&from);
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
    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, along)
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
    match mesh.compressed_mesh(&packing) {
        Ok(mesh) => mesh,
        Err((mesh, problems)) => {
            warn!("a piece is not packed: {problems:?}");
            mesh
        }
    }
}

/// A mesh as it is, or with its repetitions counted, if its surface is taken
/// apart by counting them.
pub(crate) fn counted(mesh: &scenery::Mesh, surface: Option<&Surface>) -> scenery::Mesh {
    let mut mesh = mesh.clone();
    let weave = surface.and_then(|surface| surface.weave.as_ref());
    if weave.is_some_and(|weave| weave.way.counts()) {
        whole::count(&mut mesh);
    }
    mesh
}

fn is_flat_ground(piece: &scenery::Piece) -> bool {
    matches!(
        piece.matter,
        Matter::Paving | Matter::Asphalt | Matter::Gravel | Matter::Earth | Matter::Water
    ) && piece.mesh.normals.iter().all(|normal| normal[1] > 0.5)
}

pub(crate) fn image_of(picture: Picture) -> Image {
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

/// Where the city is prepared, by as many as one likes at once.
#[derive(Debug)]
pub struct Wardrobe<'a> {
    scenery: &'a Scenery,
    gallery: &'a dyn Gallery,
    batches: &'a [Batch],
    lifts: Known<'a>,
}

/// Where one knows from which faces are to be lifted.
#[derive(Debug)]
enum Known<'a> {
    /// It was worked out another time.
    Kept(CityLifts),
    /// It is to be worked out.
    Scratch(Layers<'a>),
}

impl<'a> Wardrobe<'a> {
    /// For a city already divided; with what is to be lifted, if somebody
    /// has kept it.
    pub fn new(
        scenery: &'a Scenery,
        gallery: &'a dyn Gallery,
        batches: &'a [Batch],
        kept: Option<CityLifts>,
    ) -> Self {
        let kept = kept.filter(|kept| kept.fit(&scenery.pieces));
        let lifts = kept.map_or_else(
            || {
                Known::Scratch(Layers::new(&scenery.pieces, |piece| {
                    let surface = scenery.surfaces.get(piece.surface)?;
                    (surface.cover == Cover::Whole).then(|| rank(&surface.name))
                }))
            },
            Known::Kept,
        );
        Self {
            scenery,
            gallery,
            batches,
            lifts,
        }
    }

    /// How many pieces the city has.
    pub fn pieces(&self) -> usize {
        self.scenery.pieces.len()
    }

    /// How many pictures it has.
    pub fn pictures(&self) -> usize {
        self.gallery.count()
    }

    /// Whether what is lifted is being worked out now: then it is worth
    /// keeping.
    pub fn is_from_scratch(&self) -> bool {
        matches!(self.lifts, Known::Scratch(_))
    }

    /// Does one of the things to be done; of a batch says also what was
    /// lifted of its pieces.
    pub fn run(&self, errand: Errand) -> Result<(Parcel, Vec<Lifts>), SourceError> {
        match errand {
            Errand::Picture(index) => {
                let picture = self.gallery.picture(index)?;
                let is_window = |(_, shown): &(usize, Option<usize>)| *shown == Some(index);
                let room = rooms(&self.scenery.surfaces).iter().any(is_window);
                let room = room.then(|| Box::new(image_of(room_of(&picture))));
                let picture = Box::new(image_of(picture));
                Ok((Parcel::Picture(index, picture, room), Vec::new()))
            }
            Errand::Batch(index) => {
                let Some(batch) = self.batches.get(index) else {
                    let nothing = (Vec::new(), Vec::new(), Vec::new());
                    return Ok((
                        Parcel::Batch(index, nothing.0, nothing.1, nothing.2),
                        Vec::new(),
                    ));
                };
                let (pieces, trees) = (&batch.pieces, &batch.trees);
                let lifts = match &self.lifts {
                    Known::Kept(kept) => {
                        let of = |piece: &usize| kept.0.get(*piece).cloned().unwrap_or_default();
                        pieces.iter().map(of).collect()
                    }
                    Known::Scratch(layers) => layers.lifts(pieces),
                };
                let pieces = pieces.iter().zip(&lifts).filter_map(|(piece, lifts)| {
                    Some(self.dress_piece(self.scenery.pieces.get(*piece)?, lifts))
                });
                let pieces = pieces.flatten().collect();
                let trees = trees
                    .iter()
                    .filter_map(|tree| self.scenery.trees.get(*tree));
                let trees = trees.copied().collect();
                let things = batch.things.iter().filter_map(|thing| {
                    let placed = self.scenery.things.get(*thing)?;
                    Some((*thing as u32, *placed))
                });
                let things = things.collect();
                Ok((Parcel::Batch(index, pieces, trees, things), lifts))
            }
        }
    }

    /// A piece of the package, whole, or divided by who is awake behind it.
    fn dress_piece(&self, piece: &scenery::Piece, lifts: &Lifts) -> Vec<Dressed> {
        let surface = self.scenery.surfaces.get(piece.surface);
        let film = surface.is_some_and(|surface| surface.cover == Cover::Film);
        let name = surface.map_or("", |surface| surface.name.as_str());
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
        let mut mesh = counted(&piece.mesh, surface);
        layers::raise(&mut mesh, lifts);
        if film {
            farther_out(&mut mesh);
        }
        let casts_shadow = !film && !is_flat_ground(piece);
        let whole = |mesh, shine| Dressed {
            surface: piece.surface,
            mesh: dress(mesh),
            size,
            shine,
            casts_shadow,
        };
        if awake <= 0.0 {
            return vec![whole(mesh, None)];
        }
        lit_panes(&mesh, awake)
            .iter()
            .enumerate()
            .filter(|(_, indices)| !indices.is_empty())
            .map(|(kind, indices)| whole(only(&mesh, indices), kind.checked_sub(1)))
            .collect()
    }
}

/// The surfaces with panes, each with the picture of its rooms if it has one.
fn rooms(surfaces: &[Surface]) -> Vec<(usize, Option<usize>)> {
    let panes =
        |(_, surface): &(usize, &Surface)| matches!(surface.name.as_str(), "window" | "glass");
    surfaces
        .iter()
        .enumerate()
        .filter(panes)
        .map(|(index, surface)| (index, surface.colour.filter(|_| surface.name == "window")))
        .collect()
}

impl Cloth {
    /// What a city has in common. Dresses the crowns: from a thread of its
    /// own.
    pub fn of(scenery: &Scenery, gallery: &dyn Gallery) -> Self {
        let mut paved: Vec<usize> = Vec::new();
        for piece in &scenery.pieces {
            let surface = scenery.surfaces.get(piece.surface);
            let film = surface.is_some_and(|surface| surface.cover == Cover::Film);
            let walked = matches!(piece.matter, Matter::Paving | Matter::Asphalt);
            if walked && !film && !paved.contains(&piece.surface) {
                paved.push(piece.surface);
            }
        }
        Self {
            triangles: scenery.triangles(),
            pictures: gallery.count(),
            surfaces: scenery.surfaces.clone(),
            paved,
            rooms: rooms(&scenery.surfaces),
            crowns: parallel::each(&scenery.crowns, |crown| {
                [dress(crown.near.clone()), dress(crown.far.clone())]
            }),
            shapes: parallel::each(&scenery.shapes, |shape| wear(shape, &scenery.surfaces)),
            hedges: Leaves::of(scenery),
            leaves: scenery.leaves,
            far_from: scenery.far_from,
            towards_sun: scenery.towards_sun,
            lamps: scenery.lamps.clone(),
        }
    }
}

/// The meshes of a shape, ready for the renderer.
fn wear(shape: &scenery::Shape, surfaces: &[Surface]) -> Vec<Worn> {
    let drawn = || shape.pieces.iter().flatten();
    let tall = drawn()
        .flat_map(|one| &one.mesh.positions)
        .map(|corner| corner[1])
        .fold(0.0, f32::max);
    let size = match tall {
        ..1.25 => CityPiece::Small,
        ..3.9 => CityPiece::Fine,
        _ => CityPiece::Large,
    };
    let pieces = shape.pieces.iter().enumerate();
    pieces
        .flat_map(|(at, all)| all.iter().map(move |one| (at as u8, one)))
        .map(|(piece, one)| Worn {
            piece,
            surface: one.surface,
            mesh: dress(counted(&one.mesh, surfaces.get(one.surface))),
            size,
            casts_shadow: surfaces
                .get(one.surface)
                .is_none_or(|surface| surface.cover != Cover::Film),
        })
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
            // Seen askew a pane mirrors the sky.
            reflectance: if surface.is_pane() { 0.6 } else { 0.5 },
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

/// The same, for what is laid, built or spread: the pictures are read by our
/// own shader, and the engine is only told the rest.
pub(crate) fn look_of(
    surface: &Surface,
    pictures: &[Handle<Image>],
    light: bool,
    plain: &mut Assets<StandardMaterial>,
    woven: &mut Assets<Woven>,
) -> Look {
    let weave = surface.weave.as_ref();
    let Some(weave) = weave.filter(|_| surface.cover == Cover::Whole) else {
        return Look::Plain(plain.add(material_of(surface, pictures)));
    };
    Look::Woven(woven.add(Woven {
        base: material_of(surface, &[]),
        extension: Weaving::of(surface, weave, pictures, light),
    }))
}

/// The looks of the city, ready for its pieces, and the parcels that wait
/// to be handed to the renderer.
#[derive(Resource, Debug)]
pub struct Fitting {
    pictures: Vec<Handle<Image>>,
    /// For each picture of a window, what shines of it.
    shining: Vec<(usize, Handle<Image>)>,
    looks: Vec<Look>,
    /// For each surface with panes, a look for each way a room shines.
    rooms: Vec<(usize, [Handle<StandardMaterial>; SHINES.len()])>,
    crowns: Vec<[Handle<Mesh>; 2]>,
    shapes: Vec<Vec<Worn<Handle<Mesh>>>>,
    leaves: Option<Look>,
    far_from: f32,
    waiting: VecDeque<Parcel>,
}

/// What a tree costs to hand over, in bytes: it has no mesh of its own, but
/// it is two things more for the engine.
const TREE: usize = 4096;

impl Fitting {
    /// Hangs the sky, the lamps and the looks; the pictures are only
    /// promised, and what needs one is not seen until it comes.
    pub fn begin(
        commands: &mut Commands,
        cloth: Cloth,
        sky: PaintedSky,
        meshes: &mut Assets<Mesh>,
        images: &mut Assets<Image>,
        (materials, woven): (&mut Assets<StandardMaterial>, &mut Assets<Woven>),
        quality: Quality,
    ) -> Self {
        let pictures: Vec<Handle<Image>> = (0..cloth.pictures)
            .map(|_| images.reserve_handle())
            .collect();
        let light = is_light(quality);
        let looks: Vec<Look> = cloth
            .surfaces
            .iter()
            .map(|surface| look_of(surface, &pictures, light, materials, woven))
            .collect();
        let mut hourly = HourlyLooks::default();
        let (mut rooms, mut shining) = (Vec::new(), Vec::<(usize, Handle<Image>)>::new());
        for (surface, picture) in cloth.rooms {
            let Some(plain) = cloth.surfaces.get(surface) else {
                continue;
            };
            let shown = picture.map(|picture| {
                let mut known = shining.iter();
                let known = known.find(|(of, _)| *of == picture);
                if let Some((_, known)) = known {
                    return known.clone();
                }
                let shown = images.reserve_handle();
                shining.push((picture, shown.clone()));
                shown
            });
            // A shop front has no picture of its room: it shines less, evenly.
            let strength = if shown.is_some() { 1.0 } else { 0.3 };
            let looks = SHINES.map(|shine| {
                let look = materials.add(StandardMaterial {
                    emissive_texture: shown.clone(),
                    ..material_of(plain, &pictures)
                });
                hourly.lit.push((look.clone(), shine * strength));
                look
            });
            rooms.push((surface, looks));
        }
        for surface in cloth.paved {
            if let (Some(look), Some(plain)) = (looks.get(surface), cloth.surfaces.get(surface)) {
                hourly.paved.push((look.clone(), plain.roughness));
            }
        }
        commands.insert_resource(hourly);
        commands.insert_resource(cloth.hedges);
        commands.insert_resource(TowardsSun(cloth.towards_sun));
        commands.insert_resource(Lamps(cloth.lamps));
        night::hang_sky(commands, sky, images);
        let crowns = cloth.crowns.into_iter();
        Self {
            leaves: cloth.leaves.and_then(|index| looks.get(index)).cloned(),
            crowns: crowns
                .map(|pair| pair.map(|mesh| meshes.add(mesh)))
                .collect(),
            shapes: cloth
                .shapes
                .into_iter()
                .map(|shape| {
                    let worn = |one: Worn| Worn {
                        piece: one.piece,
                        surface: one.surface,
                        mesh: meshes.add(one.mesh),
                        size: one.size,
                        casts_shadow: one.casts_shadow,
                    };
                    shape.into_iter().map(worn).collect()
                })
                .collect(),
            pictures,
            shining,
            looks,
            rooms,
            far_from: cloth.far_from,
            waiting: VecDeque::new(),
        }
    }

    /// Takes a parcel, to be handed over when there is time.
    pub fn take(&mut self, parcel: Parcel) {
        self.waiting.push_back(parcel);
    }

    /// Hands over what waits, up to about some bytes but always something;
    /// says what is now there to the last piece.
    pub fn hand_over(
        &mut self,
        most: usize,
        hour: Hour,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        images: &mut Assets<Image>,
    ) -> Vec<Errand> {
        let (mut given, mut done) = (0, Vec::new());
        let most = most.max(1);
        while given < most
            && let Some(parcel) = self.waiting.pop_front()
        {
            match parcel {
                Parcel::Picture(index, picture, room) => {
                    let shown = self.shining.iter().find(|(of, _)| *of == index);
                    let room = shown.map(|(_, handle)| handle).zip(room);
                    let picture = self.pictures.get(index).zip(Some(picture));
                    for (handle, picture) in picture.into_iter().chain(room) {
                        given += bytes_in(&picture);
                        if let Err(problem) = images.insert(handle.id(), *picture) {
                            warn!("a picture has lost its place: {problem}");
                        }
                    }
                    done.push(Errand::Picture(index));
                }
                Parcel::Batch(index, mut pieces, mut trees, mut things) => {
                    while given < most
                        && let Some(piece) = pieces.pop()
                    {
                        given += bytes_of(&piece.mesh);
                        self.lay(piece, hour, commands, meshes);
                    }
                    while given < most
                        && let Some(tree) = trees.pop()
                    {
                        given += TREE;
                        self.plant(&tree, commands);
                    }
                    while given < most
                        && let Some((which, placed)) = things.pop()
                    {
                        given += TREE;
                        self.set_down(which, &placed, hour, commands);
                    }
                    if pieces.is_empty() && trees.is_empty() && things.is_empty() {
                        done.push(Errand::Batch(index));
                    } else {
                        let rest = Parcel::Batch(index, pieces, trees, things);
                        self.waiting.push_front(rest);
                    }
                }
            }
        }
        done
    }

    fn lay(&self, piece: Dressed, hour: Hour, commands: &mut Commands, meshes: &mut Assets<Mesh>) {
        let shining = piece.shine.and_then(|shine| {
            let mut rooms = self.rooms.iter();
            let (_, looks) = rooms.find(|(surface, _)| *surface == piece.surface)?;
            looks.get(shine).cloned().map(Look::Plain)
        });
        let Some(look) = shining.or_else(|| self.looks.get(piece.surface).cloned()) else {
            return;
        };
        let mut spawned = commands.spawn((
            Mesh3d(meshes.add(piece.mesh)),
            piece.size,
            piece.size.seen(hour),
        ));
        look.dress(&mut spawned);
        if !piece.casts_shadow {
            spawned.insert(NotShadowCaster);
        }
    }

    /// A thing of the street, piece by piece: things that are the same show
    /// the same meshes, and the engine draws them together.
    fn set_down(&self, which: u32, placed: &Placed, hour: Hour, commands: &mut Commands) {
        for one in self.shapes.get(placed.shape).into_iter().flatten() {
            let Some(look) = self.looks.get(one.surface) else {
                continue;
            };
            let mut spawned = commands.spawn((
                Mesh3d(one.mesh.clone()),
                Transform {
                    translation: placed.at,
                    rotation: placed.turn,
                    scale: Vec3::ONE,
                },
                Visibility::Inherited,
                one.size,
                one.size.seen(hour),
                PieceOf {
                    thing: which,
                    piece: one.piece,
                },
            ));
            look.dress(&mut spawned);
            if !one.casts_shadow {
                spawned.insert(NotShadowCaster);
            }
        }
    }

    fn plant(&self, tree: &Tree, commands: &mut Commands) {
        let (Some(leaves), Some(crown)) = (&self.leaves, self.crowns.get(tree.crown)) else {
            return;
        };
        // At once and not little by little: crowns full of holes fade to ghosts.
        let ranges = [(0.0, self.far_from), (self.far_from, NO_CROWNS)];
        for (mesh, (from, to)) in crown.iter().zip(ranges) {
            let mut spawned = commands.spawn((
                Crown,
                Mesh3d(mesh.clone()),
                Transform {
                    translation: tree.at,
                    rotation: tree.turn,
                    scale: tree.scale,
                },
                VisibilityRange::abrupt(from, to),
            ));
            leaves.dress(&mut spawned);
        }
    }
}

fn bytes_of(mesh: &Mesh) -> usize {
    mesh.get_vertex_buffer_size() + mesh.get_index_buffer_bytes().map_or(0, <[u8]>::len)
}

fn bytes_in(image: &Image) -> usize {
    image.data.as_ref().map_or(0, Vec::len)
}

#[cfg(test)]
mod tests {
    use game_app::weave::Weave;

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

    /// How the pictures run is worked out here faster than the engine does:
    /// on what is flat, and a city is, it must come to the same.
    #[test]
    fn the_relief_lies_as_the_engine_would_lay_it() {
        let turned = |mirrored: bool| {
            let mut pane = square(3.0, false);
            for (place, uv) in pane.positions.iter_mut().zip(&mut pane.uvs) {
                let [x, _, z] = *place;
                *place = [x * 0.8 - z * 0.6, 1.0, x * 0.6 + z * 0.8];
                if mirrored {
                    uv[0] = -uv[0];
                }
            }
            pane
        };
        for pane in [square(4.0, false), turned(false), turned(true)] {
            let ours = tangents::of(&pane);
            let mut theirs = Mesh::new(PrimitiveTopology::TriangleList, default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pane.positions)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, pane.normals)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, pane.uvs)
                .with_inserted_indices(Indices::U32(pane.indices));
            theirs.generate_tangents().expect("tangents");
            let Some(VertexAttributeValues::Float32x4(theirs)) =
                theirs.attribute(Mesh::ATTRIBUTE_TANGENT)
            else {
                panic!("four numbers each");
            };
            for (one, other) in ours.iter().zip(theirs) {
                let apart = Vec4::from(*one).distance(Vec4::from(*other));
                assert!(apart < 1e-3, "{one:?} {other:?}");
            }
        }
    }

    #[derive(Debug)]
    struct Wall;

    impl Gallery for Wall {
        fn count(&self) -> usize {
            1
        }

        fn picture(&self, _: usize) -> Result<Picture, SourceError> {
            Ok(Picture {
                size: 1,
                levels: 1,
                content: Content::Colour,
                pixels: vec![90, 90, 90, 255],
            })
        }
    }

    #[test]
    fn a_city_comes_whole_a_little_at_a_time() {
        let pane = |surface| scenery::Piece {
            name: String::new(),
            surface,
            matter: Matter::Paving,
            mesh: square(9.0, false),
        };
        let surface = |name: &str| Surface {
            name: name.to_owned(),
            base: [1.0; 4],
            roughness: 1.0,
            colour: Some(0),
            relief: None,
            occlusion_roughness: None,
            cover: Cover::Whole,
            cubes: None,
            side: 4.0,
            weave: (name != "window").then(Weave::unknown),
        };
        let scenery = Scenery {
            // The marble lies at the very height of the slabs.
            pieces: vec![pane(0), pane(1), pane(2)],
            surfaces: vec![surface("slabs"), surface("marble"), surface("window")],
            crowns: vec![scenery::Crown {
                near: square(1.0, false),
                far: square(1.0, false),
            }],
            trees: vec![
                Tree {
                    crown: 0,
                    at: Vec3::new(2.0, 0.0, 2.0),
                    turn: Quat::IDENTITY,
                    scale: Vec3::ONE,
                };
                3
            ],
            leaves: Some(0),
            ..Scenery::default()
        };
        let batches = game_app::errands::batches(&scenery);
        let wardrobe = Wardrobe::new(&scenery, &Wall, &batches, None);
        assert!(wardrobe.is_from_scratch());
        let (picture, _) = wardrobe.run(Errand::Picture(0)).expect("a picture");
        assert!(matches!(&picture, Parcel::Picture(0, _, Some(_))), "a room");
        let (batch, lifts) = wardrobe.run(Errand::Batch(0)).expect("a batch");
        assert!(lifts[0].is_empty() && lifts[1].len() == 2, "{lifts:?}");
        // With what was kept it comes out the same.
        let again = Wardrobe::new(&scenery, &Wall, &batches, Some(CityLifts(lifts.clone())));
        assert!(!again.is_from_scratch());
        let (_, same) = again.run(Errand::Batch(0)).expect("a batch");
        assert_eq!(same, lifts);
        // What was kept of another city is not believed.
        let other = Some(CityLifts(vec![Lifts::new()]));
        assert!(Wardrobe::new(&scenery, &Wall, &batches, other).is_from_scratch());

        let mut world = World::new();
        let (mut meshes, mut images) = (Assets::<Mesh>::default(), Assets::<Image>::default());
        let mut materials = Assets::<StandardMaterial>::default();
        let mut woven = Assets::<Woven>::default();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, &world);
        let cloth = Cloth::of(&scenery, &Wall);
        let sky = PaintedSky::default();
        let mut fitting = Fitting::begin(
            &mut commands,
            cloth,
            sky,
            &mut meshes,
            &mut images,
            (&mut materials, &mut woven),
            Quality::High,
        );
        assert_eq!(woven.iter().count(), 2, "the window is one, and whole");
        fitting.take(picture);
        fitting.take(batch);
        let (mut done, mut turns) = (Vec::new(), 0);
        while done.len() < 2 && turns < 100 {
            done.extend(fitting.hand_over(1, Hour::Day, &mut commands, &mut meshes, &mut images));
            turns += 1;
        }
        assert_eq!(done, [Errand::Picture(0), Errand::Batch(0)]);
        assert!(turns > 4, "a thing at a time: {turns}");
        queue.apply(&mut world);
        let drawn = world.query::<&Mesh3d>().iter(&world).count();
        assert!(drawn >= 3 + 3 * 2, "{drawn}");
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
            cubes: None,
            side: 4.0,
            weave: None,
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
