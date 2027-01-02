//! The drawn city: glTF 2.0 without extensions, one mesh for each zone,
//! surface and matter; trees are nodes that show the mesh of their crown.

use std::borrow::Cow;
use std::collections::BTreeMap;

use game_app::parallel;
use game_app::ports::{Gallery, SourceError};
use game_app::scenery::{Content, Cover, Crown, Mesh, Picture, Piece, Surface, Tree};
use game_domain::grid::Area;
use game_domain::matter::Matter;
use game_domain::solid::{Block, SolidError};
use glam::{Quat, Vec2, Vec3};
use gltf::image::Source;
use gltf::{Glb as Binary, Gltf};
use serde::Deserialize;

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
    /// It is in `oggetti.glb` too, one thing at a time.
    #[serde(default)]
    oggetti: bool,
    /// Of a material: how many metres its picture covers.
    #[serde(default)]
    lato_metri: f32,
}

fn extras(of: &gltf::json::Extras) -> Extras {
    of.as_ref()
        .and_then(|raw| serde_json::from_str(raw.get()).ok())
        .unwrap_or_default()
}

/// A file of the package, open.
#[derive(Debug)]
pub struct Glb<'a> {
    document: Gltf,
    /// As they are in the file: of a large city they are a gigabyte, and a
    /// copy costs as much as reading them.
    numbers: Cow<'a, [u8]>,
}

impl<'a> Glb<'a> {
    /// Opens a file from its bytes.
    pub fn open(bytes: &'a [u8]) -> Result<Self, GlbError> {
        let binary = Binary::from_slice(bytes)?;
        let numbers = binary.bin.ok_or(GlbError::NoNumbers)?;
        let document = Gltf::from_slice(&binary.json)?;
        Ok(Self { document, numbers })
    }

    fn mesh(&self, mesh: &gltf::Mesh<'_>) -> Result<Mesh, GlbError> {
        let name = mesh.name().unwrap_or("senza nome");
        let primitive = mesh.primitives().next();
        let primitive = primitive.ok_or_else(|| GlbError::Incomplete(name.to_owned()))?;
        self.primitive(name, &primitive)
    }

    fn primitive(&self, name: &str, primitive: &gltf::Primitive<'_>) -> Result<Mesh, GlbError> {
        let incomplete = || GlbError::Incomplete(name.to_owned());
        let reader = primitive.reader(|buffer| (buffer.index() == 0).then_some(&*self.numbers));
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

    /// The surfaces: one for each material, in the order of the file. How
    /// each is kept from repeating is not written here.
    pub fn surfaces(&self) -> Vec<Surface> {
        let index = |texture: Option<gltf::texture::Info<'_>>| {
            texture.map(|info| info.texture().source().index())
        };
        self.document
            .materials()
            .map(|material| {
                let look = material.pbr_metallic_roughness();
                let side = extras(material.extras()).lato_metri;
                Surface {
                    name: material.name().unwrap_or_default().to_owned(),
                    cubes: None,
                    side: if side > 0.0 { side } else { 1.0 },
                    weave: None,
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

    /// The pictures, to be decoded when they are needed.
    pub fn pictures(&self, surfaces: &[Surface]) -> Result<Pictures, GlbError> {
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
        let pictures = self.document.images().map(|image| {
            let index = image.index();
            let fault = |problem: &str| GlbError::Picture {
                index,
                problem: problem.to_owned(),
            };
            let Source::View { view, .. } = image.source() else {
                return Err(fault("sta in un altro file"));
            };
            let bytes = self
                .numbers
                .get(view.offset()..view.offset() + view.length())
                .ok_or_else(|| fault("è fuori dal file"))?;
            Ok((bytes.to_vec(), content(index)))
        });
        pictures.collect::<Result<_, _>>().map(Pictures)
    }

    /// The meshes of the things of the street by name, each with a piece for
    /// every surface. A surface is the one of the city with the same name;
    /// what the city does not have is added, without its pictures.
    pub fn named(
        &self,
        surfaces: &mut Vec<Surface>,
    ) -> Result<BTreeMap<String, Vec<Piece>>, GlbError> {
        let own = self.surfaces();
        let mut places = Vec::with_capacity(own.len());
        for mut surface in own {
            let known = surfaces.iter().position(|one| one.name == surface.name);
            places.push(known.unwrap_or_else(|| {
                (surface.colour, surface.relief) = (None, None);
                surface.occlusion_roughness = None;
                surfaces.push(surface);
                surfaces.len() - 1
            }));
        }
        let mut found = BTreeMap::new();
        for mesh in self.document.meshes() {
            let name = mesh.name().unwrap_or_default().to_owned();
            let mut pieces = Vec::new();
            for primitive in mesh.primitives() {
                let surface = primitive.material().index();
                let surface = surface.and_then(|index| places.get(index)).copied();
                pieces.push(Piece {
                    name: name.clone(),
                    surface: surface.ok_or_else(|| GlbError::Incomplete(name.clone()))?,
                    matter: Matter::named(&extras(primitive.extras()).materia),
                    mesh: self.primitive(&name, &primitive)?,
                });
            }
            found.insert(name, pieces);
        }
        Ok(found)
    }

    /// The pieces of the city, crowns apart; and without the things of the
    /// street, if they come one by one from somewhere else.
    pub fn pieces(&self, with_things: bool) -> Result<Vec<(String, Piece)>, GlbError> {
        let shown: Vec<gltf::Mesh<'_>> = self
            .document
            .nodes()
            .filter(|node| !is_tree(node))
            .filter_map(|n| n.mesh())
            .filter(|mesh| with_things || !extras(mesh.extras()).oggetti)
            .collect();
        parallel::each(&shown, |mesh| {
            let said = extras(mesh.extras());
            let surface = mesh
                .primitives()
                .next()
                .and_then(|primitive| primitive.material().index());
            let name = mesh.name().unwrap_or_default().to_owned();
            let piece = Piece {
                surface: surface.ok_or_else(|| GlbError::Incomplete(name.clone()))?,
                matter: Matter::named(&said.materia),
                mesh: self.mesh(mesh)?,
                name,
            };
            Ok((said.zona, piece))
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

/// The pictures of a file, as they were written: the numbers of the city
/// need not stay in memory for them.
pub struct Pictures(Vec<(Vec<u8>, Content)>);

impl core::fmt::Debug for Pictures {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("Pictures").field(&self.0.len()).finish()
    }
}

impl Pictures {
    /// One more, that is a file of its own; gives its place.
    pub fn add(&mut self, bytes: Vec<u8>, content: Content) -> usize {
        self.0.push((bytes, content));
        self.0.len() - 1
    }
}

impl Gallery for Pictures {
    fn count(&self) -> usize {
        self.0.len()
    }

    fn picture(&self, index: usize) -> Result<Picture, SourceError> {
        let fault = |problem: String| {
            let fault = GlbError::Picture { index, problem };
            SourceError(fault.to_string())
        };
        let Some((bytes, content)) = self.0.get(index) else {
            return Err(fault("non c'è".to_owned()));
        };
        picture::decode(bytes, *content).map_err(fault)
    }
}

/// Only trees are placed; everything else is already in the world.
fn is_tree(node: &gltf::Node<'_>) -> bool {
    node.name().is_some_and(|name| name.starts_with("albero"))
}

/// The crowns near and far, and the trees. The two files plant the same
/// trees in the same places: the nth tree of one is the nth of the other.
pub fn crowns(near: &Glb<'_>, far: Option<&Glb<'_>>) -> Result<(Vec<Crown>, Vec<Tree>), GlbError> {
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

/// The triangles that stop a shot, zone by zone. Veils of dirt do not; a pane
/// one sees through is a veil too, for who draws it, but it is glass.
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
        let veil = surface.is_some_and(|surface| surface.cover == Cover::Film);
        veil && !(piece.matter == Matter::Glass && surface.is_some_and(Surface::is_pane))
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
