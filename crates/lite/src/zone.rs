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

/// Triangles of a skin made of one matter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    /// The matter, as the map names it.
    pub matter: String,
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
        match self.parts.last_mut() {
            Some(last) if last.matter == matter => last.triangles += triangles,
            _ => self.parts.push(Part {
                matter: matter.to_owned(),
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

/// Writes the file.
pub fn write(skins: &[Skin]) -> Result<Vec<u8>, ZoneError> {
    let (low, high) = bounds(skins);
    let step = ((high - low) / LAST).max(Vec3::splat(1e-6));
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

/// The triangles of a file that stop a shot.
pub fn block(file: &[u8]) -> Result<Block, ZoneError> {
    let (sheet, numbers) = open(file)?;
    let (origin, step) = (Vec3::from(sheet.origin), Vec3::from(sheet.step));
    let (mut corners, mut triangles) = (Vec::new(), Vec::new());
    for skin in sheet.skins.iter().filter(|skin| skin.stops) {
        let first = corners.len() as u32;
        let count: usize = skin.parts.iter().map(|part| part.triangles as usize).sum();
        let places = skin.at..skin.at + skin.corners * 8;
        let before = 8 + 4 + 4 + if skin.flat { 0 } else { 8 };
        let wide = if skin.corners < SHORT { 2 } else { 4 };
        let names = skin.at + skin.corners * before;
        let names = names..names + count * 3 * wide;
        let places = numbers.get(places).ok_or(ZoneError::Cut)?;
        let names = numbers.get(names).ok_or(ZoneError::Cut)?;
        corners.extend(
            places
                .as_chunks::<8>()
                .0
                .iter()
                .map(|[a, b, c, d, e, f, ..]| {
                    let steps = [[*a, *b], [*c, *d], [*e, *f]];
                    let steps = steps.map(|two| f32::from(u16::from_le_bytes(two)));
                    origin + Vec3::from(steps) * step
                }),
        );
        let named: Vec<u32> = if wide == 2 {
            let (two, _) = names.as_chunks::<2>();
            two.iter()
                .map(|two| u16::from_le_bytes(*two).into())
                .collect()
        } else {
            let (four, _) = names.as_chunks::<4>();
            four.iter().map(|four| u32::from_le_bytes(*four)).collect()
        };
        let (named, _) = named.as_chunks::<3>();
        let mut named = named.iter();
        for part in &skin.parts {
            let matter = Matter::named(&part.matter);
            let of_it = named.by_ref().take(part.triangles as usize);
            triangles.extend(of_it.map(|name| (name.map(|corner| first + corner), matter)));
        }
    }
    Ok(Block::new(corners, triangles)?)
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
        let city = Solid::new(vec![block(&file).expect("a block")]);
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
        let found = block(&write(&[skin]).expect("a file")).expect("a block");
        assert_eq!(found.len(), 34_000);
    }

    #[test]
    fn a_broken_file_is_an_error_and_not_a_fall() {
        let file = write(&two_walls()).expect("a file");
        assert_eq!(block(b"glTF").err(), Some(ZoneError::NotAZone));
        assert_eq!(block(&file[..6]).err(), Some(ZoneError::Cut));
        assert_eq!(block(&file[..file.len() - 40]).err(), Some(ZoneError::Cut));
        let mut odd = file.clone();
        odd[9] = b'!';
        assert!(matches!(block(&odd), Err(ZoneError::Sheet(_))));
        assert!(
            block(&write(&[]).expect("nothing"))
                .expect("nothing")
                .is_empty()
        );
    }
}
