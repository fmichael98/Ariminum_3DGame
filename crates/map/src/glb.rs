//! The drawn city: glTF 2.0 without extensions, one mesh for each zone,
//! surface and matter; trees are nodes that show the mesh of their crown.

use std::collections::BTreeMap;
use std::ops::Range;

use game_app::scenery::{Content, Cover, Crown, Mesh, Picture, Piece, Surface, Tree};
use game_domain::grid::Area;
use game_domain::matter::Matter;
use game_domain::solid::{Block, SolidError};
use glam::{Quat, Vec2, Vec3};
use gltf::Gltf;
use gltf::image::Source;
use serde::Deserialize;

use crate::parallel;
use crate::picture;

/// Pieces that go this far beyond the city are the lawn up to the horizon:
/// drawn, but nothing one plays in.
const OUTSKIRTS: f32 = 400.0;

/// Why a file is not a drawn city.
#[derive(Debug, thiserror::Error)]
pub enum GlbError {
    /// It is not glTF.
    #[error(transparent)]
    Gltf(#[from] gltf::Error),
    /// The part with the numbers is missing.
    #[error("manca la parte binaria")]
    NoNumbers,
    /// A mesh lacks positions, normals, texture coordinates or triangles.
    #[error("il pezzo «{0}» non è completo")]
    Incomplete(String),
    /// A picture cannot be read.
    #[error("l'immagine {index}: {problem}")]
    Picture {
        /// Which.
        index: usize,
        /// Why.
        problem: String,
    },
    /// The triangles of a zone are not triangles.
    #[error("la zona «{zone}»: {problem}")]
    Zone {
        /// Which.
        zone: String,
        /// Why.
        problem: SolidError,
    },
}

/// What a mesh and its node say of themselves.
#[derive(Debug, Default, Deserialize)]
struct Extras {
    #[serde(default)]
    materia: String,
    #[serde(default)]
    zona: String,
}

fn extras(of: &gltf::json::Extras) -> Extras {
    of.as_ref()
        .and_then(|raw| serde_json::from_str(raw.get()).ok())
        .unwrap_or_default()
}

/// A file of the package, open.
#[derive(Debug)]
pub struct Glb {
    document: gltf::Document,
    /// The whole file: the numbers are a part of it, and are not copied out.
    file: Vec<u8>,
    numbers: Range<usize>,
}

/// The parts of a binary glTF file: where its sheet is, and its numbers.
fn parts(file: &[u8]) -> Option<(Range<usize>, Range<usize>)> {
    let word = |at: usize| {
        let four = file.get(at..at.checked_add(4)?)?.first_chunk::<4>()?;
        usize::try_from(u32::from_le_bytes(*four)).ok()
    };
    let chunk = |at: usize, kind: &[u8; 4]| {
        let from = at + 8;
        let to = from.checked_add(word(at)?)?;
        (file.get(at + 4..from)? == kind && to <= file.len()).then_some(from..to)
    };
    let sheet = chunk(12, b"JSON").filter(|_| file.starts_with(b"glTF"))?;
    let numbers = chunk(sheet.end, b"BIN\0")?;
    Some((sheet, numbers))
}

impl Glb {
    /// Opens a file from its bytes.
    pub fn open(file: Vec<u8>) -> Result<Self, GlbError> {
        let (sheet, numbers) = parts(&file).ok_or(GlbError::NoNumbers)?;
        let document = Gltf::from_slice(&file[sheet])?.document;
        Ok(Self {
            document,
            file,
            numbers,
        })
    }

    fn numbers(&self) -> &[u8] {
        &self.file[self.numbers.clone()]
    }

    fn mesh(&self, mesh: &gltf::Mesh<'_>) -> Result<Mesh, GlbError> {
        let incomplete = || GlbError::Incomplete(mesh.name().unwrap_or("senza nome").to_owned());
        let primitive = mesh.primitives().next().ok_or_else(incomplete)?;
        let reader = primitive.reader(|buffer| (buffer.index() == 0).then_some(self.numbers()));
        Ok(Mesh {
            positions: reader.read_positions().ok_or_else(incomplete)?.collect(),
            normals: reader.read_normals().ok_or_else(incomplete)?.collect(),
            uvs: reader
                .read_tex_coords(0)
                .ok_or_else(incomplete)?
                .into_f32()
                .collect(),
            tints: reader
                .read_colors(0)
                .map(|tints| tints.into_rgba_u8().collect())
                .unwrap_or_default(),
            indices: reader
                .read_indices()
                .ok_or_else(incomplete)?
                .into_u32()
                .collect(),
        })
    }

    /// The surfaces: one for each material, in the order of the file.
    pub fn surfaces(&self) -> Vec<Surface> {
        let index = |texture: Option<gltf::texture::Info<'_>>| {
            texture.map(|info| info.texture().source().index())
        };
        self.document
            .materials()
            .map(|material| {
                let look = material.pbr_metallic_roughness();
                Surface {
                    name: material.name().unwrap_or_default().to_owned(),
                    base: look.base_color_factor(),
                    roughness: look.roughness_factor(),
                    colour: index(look.base_color_texture()),
                    relief: material
                        .normal_texture()
                        .map(|normal| normal.texture().source().index()),
                    occlusion_roughness: index(look.metallic_roughness_texture()),
                    cover: match material.alpha_mode() {
                        gltf::material::AlphaMode::Opaque => Cover::Whole,
                        gltf::material::AlphaMode::Mask => Cover::CutOut,
                        gltf::material::AlphaMode::Blend => Cover::Film,
                    },
                }
            })
            .collect()
    }

    /// The pictures, with their smaller copies.
    pub fn pictures(&self, surfaces: &[Surface]) -> Result<Vec<Picture>, GlbError> {
        let content = |index: usize| {
            surfaces
                .iter()
                .find(|surface| surface.colour == Some(index))
                .map_or(Content::Data, |surface| match surface.cover {
                    Cover::Whole => Content::Colour,
                    Cover::CutOut => Content::CutOut,
                    Cover::Film => Content::Film,
                })
        };
        let images: Vec<usize> = self.document.images().map(|image| image.index()).collect();
        parallel::each(&images, |index| {
            let fault = |problem| GlbError::Picture {
                index: *index,
                problem,
            };
            picture::decode(self.encoded_picture(*index)?, content(*index)).map_err(fault)
        })
        .into_iter()
        .collect()
    }

    /// A picture as it is in the file: JPEG or PNG.
    pub fn encoded_picture(&self, index: usize) -> Result<&[u8], GlbError> {
        let fault = |problem: &str| GlbError::Picture {
            index,
            problem: problem.to_owned(),
        };
        let image = self.document.images().nth(index);
        let Source::View { view, .. } = image.ok_or_else(|| fault("non c'è"))?.source() else {
            return Err(fault("sta in un altro file"));
        };
        self.numbers()
            .get(view.offset()..view.offset() + view.length())
            .ok_or_else(|| fault("è fuori dal file"))
    }

    /// The pieces of the city, crowns apart: the zone of each, and its place
    /// in the file for [`piece`](Self::piece).
    pub fn outline(&self) -> Vec<(String, usize)> {
        self.document
            .nodes()
            .filter(|node| !is_tree(node))
            .filter_map(|node| node.mesh())
            .map(|mesh| (extras(mesh.extras()).zona, mesh.index()))
            .collect()
    }

    /// One of them.
    pub fn piece(&self, at: usize) -> Result<Piece, GlbError> {
        let missing = || GlbError::Incomplete(format!("numero {at}"));
        let mesh = self.document.meshes().nth(at).ok_or_else(missing)?;
        let surface = mesh
            .primitives()
            .next()
            .and_then(|primitive| primitive.material().index());
        let name = mesh.name().unwrap_or_default().to_owned();
        Ok(Piece {
            surface: surface.ok_or_else(|| GlbError::Incomplete(name.clone()))?,
            matter: Matter::named(&extras(mesh.extras()).materia),
            mesh: self.mesh(&mesh)?,
            name,
        })
    }

    /// All of them, with their zones.
    pub fn pieces(&self) -> Result<Vec<(String, Piece)>, GlbError> {
        parallel::each(&self.outline(), |(zone, at)| {
            Ok((zone.clone(), self.piece(*at)?))
        })
        .into_iter()
        .collect()
    }

    /// The meshes of the crowns, and every tree as crown, place, turn, size.
    /// Crowns are numbered as they are met, so near and far files agree only
    /// through their trees: see [`crowns`].
    fn grove(&self) -> Result<(Vec<Mesh>, Vec<Tree>), GlbError> {
        let mut places: BTreeMap<usize, usize> = BTreeMap::new();
        let (mut meshes, mut trees) = (Vec::new(), Vec::new());
        for node in self.document.nodes().filter(is_tree) {
            let Some(mesh) = node.mesh() else { continue };
            let crown = if let Some(known) = places.get(&mesh.index()) {
                *known
            } else {
                meshes.push(self.mesh(&mesh)?);
                places.insert(mesh.index(), meshes.len() - 1);
                meshes.len() - 1
            };
            let (at, turn, scale) = node.transform().decomposed();
            trees.push(Tree {
                crown,
                at: Vec3::from(at),
                turn: Quat::from_array(turn).normalize(),
                scale: Vec3::from(scale),
            });
        }
        Ok((meshes, trees))
    }

    /// The surface of the crowns.
    pub fn leaves(&self) -> Option<usize> {
        let mesh = self.document.nodes().find(is_tree)?.mesh()?;
        mesh.primitives().next()?.material().index()
    }
}

/// Only trees are placed; everything else is already in the world.
fn is_tree(node: &gltf::Node<'_>) -> bool {
    node.name().is_some_and(|name| name.starts_with("albero"))
}

/// The crowns near and far, and the trees. The two files plant the same
/// trees in the same places: the nth tree of one is the nth of the other.
pub fn crowns(near: &Glb, far: Option<&Glb>) -> Result<(Vec<Crown>, Vec<Tree>), GlbError> {
    let (near_meshes, trees) = near.grove()?;
    let (far_meshes, far_trees) = far.map(Glb::grove).transpose()?.unwrap_or_default();
    let mut far_of: Vec<Option<usize>> = vec![None; near_meshes.len()];
    if far_trees.len() == trees.len() {
        for (one, other) in trees.iter().zip(&far_trees) {
            if one.at.distance_squared(other.at) < 0.01 {
                far_of[one.crown] = Some(other.crown);
            }
        }
    }
    let crowns = near_meshes
        .into_iter()
        .zip(far_of)
        .map(|(near, far)| {
            let far = far
                .and_then(|index| far_meshes.get(index))
                .unwrap_or(&near)
                .clone();
            Crown { near, far }
        })
        .collect();
    Ok((crowns, trees))
}

/// The triangles that stop a shot, zone by zone; veils of dirt do not.
pub fn blocks(
    pieces: &[(String, Piece)],
    surfaces: &[Surface],
    city: Area,
) -> Result<Vec<Block>, GlbError> {
    let near = |piece: &Piece| {
        let grown = Area {
            min: city.min - OUTSKIRTS,
            max: city.max + OUTSKIRTS,
        };
        piece
            .mesh
            .positions
            .iter()
            .all(|[x, _, z]| grown.contains(Vec2::new(*x, -*z)))
    };
    let is_film = |piece: &Piece| {
        let surface = surfaces.get(piece.surface);
        surface.is_some_and(|surface| surface.cover == Cover::Film)
    };
    let mut zones: BTreeMap<&str, Vec<&Piece>> = BTreeMap::new();
    for (zone, piece) in pieces {
        if !piece.matter.lets_shots_through() && !is_film(piece) && near(piece) {
            zones.entry(zone).or_default().push(piece);
        }
    }
    let zones: Vec<(&str, Vec<&Piece>)> = zones.into_iter().collect();
    parallel::each(&zones, |(zone, pieces)| {
        let (mut corners, mut triangles) = (Vec::new(), Vec::new());
        for piece in pieces {
            let first = corners.len() as u32;
            corners.extend(
                piece
                    .mesh
                    .positions
                    .iter()
                    .map(|corner| Vec3::from(*corner)),
            );
            let (names, _) = piece.mesh.indices.as_chunks::<3>();
            triangles.extend(
                names
                    .iter()
                    .map(|name| (name.map(|corner| first + corner), piece.matter)),
            );
        }
        Block::new(corners, triangles).map_err(|problem| GlbError::Zone {
            zone: (*zone).to_owned(),
            problem,
        })
    })
    .into_iter()
    .collect()
}
