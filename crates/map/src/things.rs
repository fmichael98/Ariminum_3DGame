//! `oggetti.json` and `oggetti.glb`: the things of the street, one by one.
//!
//! Both are younger than the format. Without them the city is as it always
//! was: the same things are in `citta.glb`, and nothing of them moves. With
//! them the pieces of `citta.glb` that are marked `oggetti` are left out, and
//! their rows of `camminabile.json` and `luci.json` go to the thing they are
//! of.
//!
//! Panes one leans on are made things here too ([`panes`](crate::panes)): the
//! map has them in the city.

use std::collections::{BTreeMap, BTreeSet};

use game_app::scenery::{Mesh, Piece as Drawn, Shape, Surface};
use game_domain::matter::Matter;
use game_domain::things::manners::{Kind, Stands, stays_closed};
use game_domain::things::{Facts, Model, Piece, Role, Top};
use game_domain::walkable::{Against, Datum, Obstacle, Sides};
use glam::{Vec2, Vec3};
use serde::Deserialize;

use crate::glb::{Glb, GlbError};

/// How tall the hem of an umbrella that we open ourselves is, over its edge,
/// and how far its pole goes over the cloth.
const HEM: f32 = 0.16;
const TIP: f32 = 0.08;
/// How steep its sides are, and how wide it is when nobody says it.
const STEEP: f32 = 0.32;
const WIDE: f32 = 1.5;
/// Half the side of a pole.
const POLE: f32 = 0.03;

#[derive(Debug, Deserialize)]
struct File {
    modelli: Vec<Look>,
    oggetti: Vec<One>,
}

/// A model, as the map tells it.
#[derive(Debug, Deserialize)]
struct Look {
    nome: String,
    #[serde(default)]
    tipo: String,
    #[serde(default = "usual_file")]
    file: String,
    pezzi: Vec<Part>,
    #[serde(default)]
    superfici: Vec<Flat>,
}

fn usual_file() -> String {
    FILE.to_owned()
}

/// The file with the shapes, unless a model says another.
pub const FILE: &str = "oggetti.glb";

#[derive(Debug, Deserialize)]
struct Part {
    #[serde(default)]
    nome: String,
    mesh: String,
    #[serde(default)]
    materia: String,
    massa: f32,
}

/// Where one stands on it.
#[derive(Debug, Deserialize)]
struct Flat {
    #[serde(default)]
    pezzo: String,
    contorno: Vec<[f32; 3]>,
}

/// A thing of the street.
#[derive(Debug, Deserialize)]
struct One {
    id: String,
    #[serde(default)]
    tipo: String,
    modello: String,
    posto: [f32; 3],
    #[serde(default)]
    giro: f32,
    #[serde(default)]
    massa: f32,
    #[serde(default)]
    posa: String,
    #[serde(default)]
    stato: Option<String>,
    #[serde(default)]
    ostacoli: Vec<usize>,
    #[serde(default)]
    pavimenti: Vec<usize>,
    #[serde(default)]
    luci: Vec<u32>,
    #[serde(default)]
    legato_a: Vec<String>,
}

/// The things of a city, before they are put in it.
#[derive(Debug, Default)]
pub struct Stock {
    /// Their shapes, for the rules.
    pub models: Vec<Model>,
    /// The same, for the eyes: as many.
    pub shapes: Vec<Shape>,
    /// What is said of each.
    pub facts: Vec<Facts>,
    /// For each, its rows of the obstacles.
    rows: Vec<Vec<usize>>,
    /// The rows that are somebody's, and the floors.
    pub taken: BTreeSet<usize>,
    /// See [`taken`](Self::taken).
    pub floors: BTreeSet<usize>,
    /// Umbrellas that the map has closed and the game would open, each with
    /// the model it would have.
    closed: Vec<(usize, usize)>,
}

/// What a piece is to the whole.
fn role(kind: Kind, name: &str, matter: Matter) -> Role {
    match (kind, name) {
        (Kind::Umbrella, "base") => Role::Foot,
        (_, "telo") => Role::Cloth,
        (_, "lampada") => Role::Lamp,
        (_, "vaso") if matter == Matter::Terracotta => Role::Pot,
        (_, "pianta") => Role::Plant,
        _ => Role::Body,
    }
}

/// A piece for the rules, from what is drawn of it.
fn solid(role: Role, matter: Matter, mass: f32, drawn: &[Drawn]) -> Result<Piece, GlbError> {
    let (mut corners, mut triangles) = (Vec::new(), Vec::new());
    for one in drawn {
        let first = corners.len() as u32;
        corners.extend(one.mesh.positions.iter().map(|corner| Vec3::from(*corner)));
        let (names, _) = one.mesh.indices.as_chunks::<3>();
        triangles.extend(
            names
                .iter()
                .map(|name| (name.map(|corner| first + corner), one.matter)),
        );
    }
    Piece::new(role, matter, mass, corners, triangles).map_err(|problem| GlbError::Zone {
        zone: FILE.to_owned(),
        problem,
    })
}

/// Reads the two files. `surfaces` are those of the city: the things look
/// like them, by name. A thing that is not complete is left out with its rows,
/// that stay with the city.
pub fn read(text: &[u8], drawn: &Glb<'_>, surfaces: &mut Vec<Surface>) -> Result<Stock, String> {
    let file: File = serde_json::from_slice(text).map_err(|problem| problem.to_string())?;
    let meshes = drawn
        .named(surfaces)
        .map_err(|problem| problem.to_string())?;
    let mut stock = Stock::default();
    let mut places: BTreeMap<&str, usize> = BTreeMap::new();
    for look in &file.modelli {
        // Another file, for a kind that does not exist yet: it is not ours to
        // guess.
        if look.file != FILE {
            continue;
        }
        if let Some((model, shape)) = look.built(&meshes) {
            places.insert(&look.nome, stock.models.len());
            stock.models.push(model);
            stock.shapes.push(shape);
        }
    }
    let looks: BTreeMap<&str, &Look> = file.modelli.iter().map(|one| (&*one.nome, one)).collect();
    for one in &file.oggetti {
        let Some(&model) = places.get(&*one.modello) else {
            continue;
        };
        let [east, north, high] = one.posto;
        let kind = Kind::named(&one.tipo);
        let shut = kind == Kind::Umbrella && one.stato.as_deref() == Some("chiuso");
        if shut && !stays_closed(&one.id) {
            let tall = |name: &str| looks.get(name).map_or(0.0, |look| look.tall(&meshes));
            let open = opened(
                (&one.modello, tall(&one.modello)),
                &file,
                &meshes,
                &tall,
                &mut stock,
            );
            if let Some(open) = open {
                stock.closed.push((stock.facts.len(), open));
            }
        }
        stock.taken.extend(&one.ostacoli);
        stock.floors.extend(&one.pavimenti);
        stock.rows.push(one.ostacoli.clone());
        stock.facts.push(Facts {
            id: one.id.clone(),
            kind,
            stands: Stands::named(&one.posa),
            model,
            place: Vec3::new(east, high, -north),
            yaw: one.giro,
            mass: one.massa,
            sides: Vec::new(),
            lamps: one.luci.clone(),
            tied: one.legato_a.clone(),
        });
    }
    Ok(stock)
}

impl Look {
    fn built(&self, meshes: &BTreeMap<String, Vec<Drawn>>) -> Option<(Model, Shape)> {
        let kind = Kind::named(&self.tipo);
        let mut pieces = Vec::new();
        let mut shape = Shape::default();
        for part in &self.pezzi {
            let drawn = meshes.get(&part.mesh)?;
            let matter = Matter::named(&part.materia);
            let role = role(kind, &part.nome, matter);
            pieces.push(solid(role, matter, part.massa, drawn).ok()?);
            shape.pieces.push(drawn.clone());
        }
        let tops = self.superfici.iter().filter_map(|flat| {
            let mut names = self.pezzi.iter();
            Some(Top {
                piece: names.position(|part| part.nome == flat.pezzo)?,
                ring: flat.contorno.iter().map(|at| Vec3::from(*at)).collect(),
            })
        });
        Some((Model::new(pieces, tops.collect())?, shape))
    }

    fn mesh(&self, name: &str) -> Option<&str> {
        let mut parts = self.pezzi.iter();
        let part = parts.find(|part| part.nome == name)?;
        Some(&part.mesh)
    }

    fn tall(&self, meshes: &BTreeMap<String, Vec<Drawn>>) -> f32 {
        let drawn = self.pezzi.iter().filter_map(|part| meshes.get(&part.mesh));
        let corners = drawn.flatten().flat_map(|one| &one.mesh.positions);
        corners.map(|corner| corner[1]).fold(0.0, f32::max)
    }
}

/// A closed umbrella as it would be open: like the open one of the map that
/// is as tall, or one of ours if the map has none; of its own colour.
fn opened(
    (closed, high): (&str, f32),
    file: &File,
    meshes: &BTreeMap<String, Vec<Drawn>>,
    tall: &impl Fn(&str) -> f32,
    stock: &mut Stock,
) -> Option<usize> {
    let like = file
        .modelli
        .iter()
        .filter(|look| look.tipo == "ombrellone" && !look.superfici.is_empty())
        .min_by(|one, other| {
            let far = |look: &Look| (tall(&look.nome) - high).abs();
            far(one).total_cmp(&far(other))
        });
    let look = file.modelli.iter().find(|look| look.nome == closed)?;
    let own = meshes.get(look.mesh("telo")?)?.first()?;
    let (model, mut shape) = match like {
        Some(like) => like.built(meshes)?,
        None => unfurled(look, high, own, meshes)?,
    };
    // Its colour is the one of its own cloth.
    let tint = mean_tint(&own.mesh);
    let cloth = like.and_then(|like| like.pezzi.iter().position(|part| part.nome == "telo"));
    for one in shape
        .pieces
        .get_mut(cloth.unwrap_or(2))
        .into_iter()
        .flatten()
    {
        one.surface = own.surface;
        one.mesh.tints = vec![tint; one.mesh.positions.len()];
    }
    stock.models.push(model);
    stock.shapes.push(shape);
    Some(stock.models.len() - 1)
}

fn mean_tint(mesh: &Mesh) -> [u8; 4] {
    let count = mesh.tints.len().max(1) as u32;
    let sum = mesh.tints.iter().fold([0_u32; 4], |sum, tint| {
        core::array::from_fn(|at| sum[at] + u32::from(tint[at]))
    });
    if mesh.tints.is_empty() {
        return [255; 4];
    }
    sum.map(|part| (part / count) as u8)
}

/// A square cloth of four sides with a hem, on a pole, over the same foot.
fn unfurled(
    look: &Look,
    high: f32,
    own: &Drawn,
    meshes: &BTreeMap<String, Vec<Drawn>>,
) -> Option<(Model, Shape)> {
    let foot = meshes.get(look.mesh("base")?)?.clone();
    let iron = foot.first()?;
    let (tip, edge) = (high - TIP, high - TIP - STEEP * WIDE);
    let corner = |at: usize, high: f32, half: f32| {
        let (x, z) = [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)][at % 4];
        Vec3::new(half * x, high, half * z)
    };
    let mut cloth = Mesh::default();
    let mut pole = Mesh::default();
    let mut tops = Vec::new();
    for at in 0..4 {
        let (a, b) = (corner(at, edge, WIDE), corner(at + 1, edge, WIDE));
        let side = vec![a, b, Vec3::Y * tip];
        face(&mut cloth, &side, true);
        tops.push(Top {
            piece: 2,
            ring: side,
        });
        let down = Vec3::NEG_Y * HEM;
        face(&mut cloth, &[a + down, b + down, b, a], true);
        let post = |at: usize, high: f32| corner(at, high, POLE);
        let sides = [
            post(at, 0.0),
            post(at + 1, 0.0),
            post(at + 1, high),
            post(at, high),
        ];
        face(&mut pole, &sides, false);
    }
    let drawn = |from: &Drawn, mesh: Mesh| {
        vec![Drawn {
            mesh: Mesh {
                tints: vec![mean_tint(&from.mesh); mesh.positions.len()],
                ..mesh
            },
            ..from.clone()
        }]
    };
    let mass = |name: &str| {
        let mut parts = look.pezzi.iter();
        let part = parts.find(|part| part.nome == name);
        part.map_or(10.0, |part| part.massa)
    };
    let (pole, cloth) = (drawn(iron, pole), drawn(own, cloth));
    let pieces = vec![
        solid(Role::Foot, iron.matter, mass("base"), &foot).ok()?,
        solid(Role::Body, iron.matter, mass("palo"), &pole).ok()?,
        solid(Role::Cloth, own.matter, mass("telo"), &cloth).ok()?,
    ];
    let shape = Shape {
        pieces: vec![foot, pole, cloth],
    };
    Some((Model::new(pieces, tops)?, shape))
}

/// Adds a flat face, counter-clockwise from outside; with two sides if asked.
fn face(mesh: &mut Mesh, ring: &[Vec3], both: bool) {
    let [a, b, c, ..] = ring else { return };
    let normal = (b - a).cross(c - a).normalize_or(Vec3::Y);
    for side in [Some(normal), both.then_some(-normal)]
        .into_iter()
        .flatten()
    {
        let first = mesh.positions.len() as u32;
        let along = (b - a).normalize_or(Vec3::X);
        for corner in ring {
            mesh.positions.push(corner.to_array());
            mesh.normals.push(side.to_array());
            let off = corner - a;
            mesh.uvs
                .push([off.dot(along), off.dot(normal.cross(along))]);
        }
        for at in 1..ring.len() as u32 - 1 {
            let [one, other] = if side == normal {
                [at, at + 1]
            } else {
                [at + 1, at]
            };
            mesh.indices.extend([first, first + one, first + other]);
        }
    }
}

impl Stock {
    /// Gives each thing of the map its rows of the obstacles; the panes, that
    /// come after, have taken theirs.
    pub fn give(&mut self, obstacles: &[Option<Obstacle>]) {
        for (facts, rows) in self.facts.iter_mut().zip(&self.rows) {
            let mine = rows.iter().filter_map(|row| *obstacles.get(*row)?);
            facts.sides = mine.collect();
        }
    }

    /// Opens the umbrellas that are to be open and have room for it: under
    /// `has_room`, a round thing between two heights over the ground.
    pub fn open(&mut self, has_room: impl Fn(Vec2, f32, (f32, f32)) -> bool) -> usize {
        let mut count = 0;
        for (which, model) in core::mem::take(&mut self.closed) {
            let Some(facts) = self.facts.get_mut(which) else {
                continue;
            };
            let at = Vec2::new(facts.place.x, -facts.place.z);
            let tall = self.models[model].tall();
            if !has_room(at, WIDE * 0.9, (tall - 0.7, tall)) {
                continue;
            }
            facts.model = model;
            facts.sides = pole(at, tall);
            count += 1;
        }
        count
    }
}

/// The sides of the pole of an umbrella: all that stops who walks.
fn pole(at: Vec2, tall: f32) -> Vec<Obstacle> {
    let corner = |turn: usize| {
        let off = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][turn % 4];
        at + Vec2::from(off) * POLE
    };
    let side = |turn: usize| {
        let (a, b) = (corner(turn), corner(turn + 1));
        Obstacle {
            a,
            b,
            normal: Vec2::new(b.y - a.y, a.x - b.x).normalize_or(Vec2::X),
            foot: f32::NEG_INFINITY,
            top: tall,
            sides: Sides::Both,
            against: Against::Body,
            datum: Datum::Ground,
        }
    };
    (0..4).map(side).collect()
}
