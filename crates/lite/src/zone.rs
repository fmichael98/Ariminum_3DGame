//! The file of a part of the city.
//!
//! It is downloaded once and serves twice: the page gives its numbers to the
//! graphics card without touching them, and the rules take from it the
//! triangles that stop a shot.
//!
//! ```text
//! "ALZ1", length of the sheet (u32), the sheet (JSON, filled up with spaces
//! to a multiple of 4), then the numbers of each skin from its `at`:
//!   corners  u16 × 4   steps from the origin, and nothing
//!   normals  i8 × 4    already divided for a mesh scaled by the steps
//!   uvs      f32 × 2   only if it is not flat
//!   tints    u8 × 4    linear
//!   indices  u16 (u32 from 65 536 corners on), filled up to a multiple of 4
//! ```
//!
//! It is ours, and made again with every package: no promise to anybody.

use game_app::scenery::Mesh;
use game_domain::matter::Matter;
use game_domain::solid::{Block, SolidError};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use thiserror::Error;

const MAGIC: &[u8; 4] = b"ALZ1";
/// The last step a corner can be at.
const LAST: f32 = 65_535.0;
/// Corners one can name with two bytes.
const SHORT: usize = 65_536;

/// Why some bytes are not a part of the city, or cannot become one.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ZoneError {
    /// It does not begin like one.
    #[error("non è il file di una zona")]
    NotAZone,
    /// It ends before it should.
    #[error("il file della zona è incompleto")]
    Cut,
    /// The sheet is not readable.
    #[error("il foglio della zona non si legge: {0}")]
    Sheet(String),
    /// The triangles are not.
    #[error("i triangoli della zona: {0}")]
    Solid(#[from] SolidError),
}

/// Triangles of a skin made of one matter: they have corners of their own,
/// and are in the order a [`Block`] keeps them, so that to shoot at them
/// nobody has to sort them again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    /// The matter, as the map names it.
    pub matter: String,
    /// How many corners.
    pub corners: u32,
    /// How many triangles.
    pub triangles: u32,
}

/// Everything in a part of the city that looks the same.
#[derive(Debug, Clone, Default)]
pub struct Skin {
    /// A name, for who needs one.
    pub name: String,
    /// The place of its surface in the index; nothing when its tints are
    /// its colours.
    pub surface: Option<usize>,
    /// Worth drawing only from near.
    pub fine: bool,
    /// Whether it stops a shot.
    pub stops: bool,
    /// What its triangles are made of, in order.
    pub parts: Vec<Part>,
    /// Its triangles.
    pub mesh: Mesh,
}

impl Skin {
    /// Puts some triangles of a matter after the others.
    pub fn add(&mut self, matter: &str, mesh: &Mesh) {
        let first = self.mesh.positions.len() as u32;
        self.mesh.positions.extend(&mesh.positions);
        self.mesh.normals.extend(&mesh.normals);
        self.mesh.uvs.extend(&mesh.uvs);
        if mesh.tints.is_empty() {
            let corners = self.mesh.positions.len();
            self.mesh.tints.resize(corners, [255; 4]);
        } else {
            self.mesh.tints.extend(&mesh.tints);
        }
        let named = mesh.indices.iter().map(|corner| first + corner);
        self.mesh.indices.extend(named);
        let triangles = (mesh.indices.len() / 3) as u32;
        let corners = mesh.positions.len() as u32;
        match self.parts.last_mut() {
            Some(last) if last.matter == matter => {
                last.triangles += triangles;
                last.corners += corners;
            }
            _ => self.parts.push(Part {
                matter: matter.to_owned(),
                corners,
                triangles,
            }),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Sheet {
    /// Where the steps are counted from, in the world.
    origin: [f32; 3],
    /// How long a step is, in metres.
    step: [f32; 3],
    skins: Vec<Entry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Entry {
    name: String,
    surface: Option<usize>,
    fine: bool,
    stops: bool,
    /// Without texture coordinates.
    flat: bool,
    corners: usize,
    parts: Vec<Part>,
    /// Where its numbers begin, counted from the end of the sheet.
    at: usize,
}

/// The box around some skins; a point at zero when there is nothing.
pub fn bounds(skins: &[Skin]) -> (Vec3, Vec3) {
    let corners = skins.iter().flat_map(|skin| &skin.mesh.positions);
    let (low, high) = corners.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), at| {
        (low.min(Vec3::from(*at)), high.max(Vec3::from(*at)))
    });
    if low.is_finite() && high.is_finite() {
        (low, high)
    } else {
        (Vec3::ZERO, Vec3::ZERO)
    }
}

/// Where the steps of a file are counted from, and how long they are.
fn steps(skins: &[Skin]) -> (Vec3, Vec3) {
    let (low, high) = bounds(skins);
    (low, ((high - low) / LAST).max(Vec3::splat(1e-6)))
}

/// Puts the corners where the file will have them, and sorts the triangles
/// that stop a shot, part by part; those left without an area go.
fn settle(skins: &[Skin]) -> Result<Vec<Skin>, ZoneError> {
    let (low, step) = steps(skins);
    let settled = skins.iter().map(|skin| -> Result<Skin, ZoneError> {
        let mut skin = skin.clone();
        if !skin.stops {
            return Ok(skin);
        }
        let places: Vec<Vec3> = skin
            .mesh
            .positions
            .iter()
            .map(|at| low + ((Vec3::from(*at) - low) / step).round() * step)
            .collect();
        let (mut corner, mut name) = (0, 0);
        let mut indices = Vec::with_capacity(skin.mesh.indices.len());
        for part in &mut skin.parts {
            let names = &skin.mesh.indices[name..name + part.triangles as usize * 3];
            name += names.len();
            let own = names.as_chunks::<3>().0.iter().map(|names| {
                let of_it = names.map(|one| one - corner);
                (of_it, Matter::Other)
            });
            let places = places[corner as usize..(corner + part.corners) as usize].to_vec();
            let block = Block::new(places, own.collect())?;
            part.triangles = block.len() as u32;
            indices.extend(block.names().flatten().map(|one| one + corner));
            corner += part.corners;
        }
        skin.mesh.indices = indices;
        Ok(skin)
    });
    settled.collect()
}

/// Writes the file.
pub fn write(skins: &[Skin]) -> Result<Vec<u8>, ZoneError> {
    let (low, step) = steps(skins);
    let skins = &settle(skins)?;
    let mut numbers: Vec<u8> = Vec::new();
    let mut entries = Vec::new();
    for skin in skins {
        let mesh = &skin.mesh;
        let flat = mesh.uvs.is_empty();
        entries.push(Entry {
            name: skin.name.clone(),
            surface: skin.surface,
            fine: skin.fine,
            stops: skin.stops,
            flat,
            corners: mesh.positions.len(),
            parts: skin.parts.clone(),
            at: numbers.len(),
        });
        for at in &mesh.positions {
            let steps = ((Vec3::from(*at) - low) / step).round();
            for value in steps.to_array() {
                numbers.extend((value.clamp(0.0, LAST) as u16).to_le_bytes());
            }
            numbers.extend([0; 2]);
        }
        for normal in &mesh.normals {
            // Who draws it divides by the scale: here it is multiplied.
            let normal = (Vec3::from(*normal) * step).normalize_or(Vec3::Y) * 127.0;
            let parts = normal.round().to_array();
            numbers.extend(parts.map(|part| (part as i8).to_le_bytes()[0]));
            numbers.push(0);
        }
        for uv in &mesh.uvs {
            // Finer than a pixel, and it takes less room once compressed.
            let round = |value: f32| (value * 2048.0).round() / 2048.0;
            numbers.extend(round(uv[0]).to_le_bytes());
            numbers.extend(round(uv[1]).to_le_bytes());
        }
        numbers.extend(mesh.tints.iter().flatten());
        for corner in &mesh.indices {
            if mesh.positions.len() < SHORT {
                numbers.extend((*corner as u16).to_le_bytes());
            } else {
                numbers.extend(corner.to_le_bytes());
            }
        }
        numbers.resize(numbers.len().next_multiple_of(4), 0);
    }
    let sheet = Sheet {
        origin: low.to_array(),
        step: step.to_array(),
        skins: entries,
    };
    let mut sheet =
        serde_json::to_vec(&sheet).map_err(|problem| ZoneError::Sheet(problem.to_string()))?;
    sheet.resize(sheet.len().next_multiple_of(4), b' ');
    let mut file = MAGIC.to_vec();
    file.extend((sheet.len() as u32).to_le_bytes());
    file.extend(sheet);
    file.extend(numbers);
    Ok(file)
}

fn open(file: &[u8]) -> Result<(Sheet, &[u8]), ZoneError> {
    let (magic, rest) = file.split_first_chunk::<4>().ok_or(ZoneError::NotAZone)?;
    if magic != MAGIC {
        return Err(ZoneError::NotAZone);
    }
    let (length, rest) = rest.split_first_chunk::<4>().ok_or(ZoneError::Cut)?;
    let (sheet, numbers) = rest
        .split_at_checked(u32::from_le_bytes(*length) as usize)
        .ok_or(ZoneError::Cut)?;
    let sheet =
        serde_json::from_slice(sheet).map_err(|problem| ZoneError::Sheet(problem.to_string()))?;
    Ok((sheet, numbers))
}

/// What of a file stops a shot, a block for each matter of each skin.
pub fn blocks(file: &[u8]) -> Result<Vec<Block>, ZoneError> {
    let (sheet, numbers) = open(file)?;
    let (origin, step) = (Vec3::from(sheet.origin), Vec3::from(sheet.step));
    let mut blocks = Vec::new();
    for skin in sheet.skins.iter().filter(|skin| skin.stops) {
        let before = 8 + 4 + 4 + if skin.flat { 0 } else { 8 };
        let wide = if skin.corners < SHORT { 2 } else { 4 };
        let mut place = skin.at;
        let mut name = skin.at + skin.corners * before;
        let mut first = 0;
        for part in &skin.parts {
            let places = place..place + part.corners as usize * 8;
            let names = name..name + part.triangles as usize * 3 * wide;
            (place, name) = (places.end, names.end);
            let places = numbers.get(places).ok_or(ZoneError::Cut)?;
            let names = numbers.get(names).ok_or(ZoneError::Cut)?;
            let corner = |[a, b, c, d, e, f, ..]: &[u8; 8]| {
                let steps = [[*a, *b], [*c, *d], [*e, *f]];
                let steps = steps.map(|two| f32::from(u16::from_le_bytes(two)));
                origin + Vec3::from(steps) * step
            };
            let corners = places.as_chunks::<8>().0.iter().map(corner).collect();
            let matter = Matter::named(&part.matter);
            // A corner of another part is a corner that does not exist.
            let own = |names: [u32; 3]| (names.map(|one| one.wrapping_sub(first)), matter);
            let triangles = if wide == 2 {
                let (names, _) = names.as_chunks::<6>();
                let two = |[a, b, c, d, e, f]: &[u8; 6]| {
                    own([[*a, *b], [*c, *d], [*e, *f]].map(|two| u16::from_le_bytes(two).into()))
                };
                names.iter().map(two).collect()
            } else {
                let (fours, _) = names.as_chunks::<4>();
                let (names, _) = fours.as_chunks::<3>();
                let four = |names: &[[u8; 4]; 3]| own(names.map(u32::from_le_bytes));
                names.iter().map(four).collect()
            };
            first += part.corners;
            blocks.push(Block::in_order(corners, triangles)?);
        }
    }
    Ok(blocks)
}

#[cfg(test)]
mod tests {
    use game_domain::solid::{Ray, Solid};

    use super::*;

    /// A wall of four metres that looks towards west.
    fn wall(east: f32) -> Mesh {
        Mesh {
            positions: vec![
                [east, 0.0, -2.0],
                [east, 0.0, 2.0],
                [east, 4.0, 2.0],
                [east, 4.0, -2.0],
            ],
            normals: vec![[-1.0, 0.0, 0.0]; 4],
            uvs: vec![[0.0, 1.0]; 4],
            tints: Vec::new(),
            indices: vec![0, 1, 2, 0, 2, 3],
        }
    }

    fn two_walls() -> Vec<Skin> {
        let mut walls = Skin {
            surface: Some(3),
            stops: true,
            ..Skin::default()
        };
        walls.add("brick", &wall(90.0));
        walls.add("marble", &wall(20.0));
        let mut veil = Skin {
            surface: Some(4),
            fine: true,
            ..Skin::default()
        };
        veil.add("plaster", &wall(10.0));
        vec![veil, walls]
    }

    #[test]
    fn what_is_written_stops_shots_where_it_was() {
        let file = write(&two_walls()).expect("a file");
        assert_eq!(file.len() % 4, 0);
        let city = Solid::new(blocks(&file).expect("blocks"));
        let along = Ray::new(Vec3::new(0.0, 1.0, 0.3), Vec3::X).expect("a ray");
        let hit = city.first_hit(&along, 200.0).expect("a wall");
        assert_eq!(hit.matter, Matter::Marble, "not the veil in front of it");
        assert!((hit.distance - 20.0).abs() < 0.002, "{}", hit.distance);
        assert!(hit.normal.distance(-Vec3::X) < 1e-3);
        assert_eq!(city.triangles(), 4);
    }

    #[test]
    fn parts_of_one_matter_in_a_row_are_one() {
        let mut skin = Skin::default();
        for (matter, east) in [("brick", 1.0), ("brick", 2.0), ("iron", 3.0)] {
            skin.add(matter, &wall(east));
        }
        let parts: Vec<(&str, u32)> = skin
            .parts
            .iter()
            .map(|part| (part.matter.as_str(), part.triangles))
            .collect();
        assert_eq!(parts, [("brick", 4), ("iron", 2)]);
        assert_eq!(skin.mesh.tints, vec![[255; 4]; 12]);
    }

    #[test]
    fn many_corners_are_named_with_four_bytes() {
        let mut skin = Skin {
            stops: true,
            ..Skin::default()
        };
        for at in 0..17_000u16 {
            skin.add("stone", &wall(f32::from(at) * 0.01));
        }
        let found = blocks(&write(&[skin]).expect("a file")).expect("blocks");
        let triangles: usize = found.iter().map(Block::len).sum();
        assert_eq!(triangles, 34_000);
    }

    #[test]
    fn a_broken_file_is_an_error_and_not_a_fall() {
        let file = write(&two_walls()).expect("a file");
        assert_eq!(blocks(b"glTF").err(), Some(ZoneError::NotAZone));
        assert_eq!(blocks(&file[..6]).err(), Some(ZoneError::Cut));
        assert_eq!(blocks(&file[..file.len() - 40]).err(), Some(ZoneError::Cut));
        let mut odd = file.clone();
        odd[9] = b'!';
        assert!(matches!(blocks(&odd), Err(ZoneError::Sheet(_))));
        let nothing = write(&[]).expect("nothing");
        assert!(blocks(&nothing).expect("nothing").is_empty());
    }
}
