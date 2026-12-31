//! `camminabile.json`: where one stands and what stops a body.
//!
//! What a field means is written in `docs/CAMMINABILITA.md` of the map.
//! Fields we do not know are ignored: the format may grow.

use game_domain::matter::Matter;
use game_domain::walkable::{
    Against, Datum, Floor, FreePlaces, Obstacle, Sides, Terrain, Walkable, WalkableError,
};
use glam::Vec2;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct File {
    terreno: Ground,
    ostacoli: Obstacles,
    /// What things are of; obstacles say it by the place in this list.
    #[serde(default)]
    materie: Vec<String>,
    pavimenti: Vec<Level>,
    liberi: Free,
}

#[derive(Debug, Deserialize)]
struct Ground {
    x: f32,
    y: f32,
    lato: f32,
    colonne: usize,
    righe: usize,
    quote: Vec<f32>,
    #[serde(default)]
    banchine: Vec<Vec<f32>>,
}

/// `ax, ay, bx, by, nx, ny, piede, cima, bit, materia`; more may follow.
#[derive(Debug, Deserialize)]
struct Obstacles {
    campi: Vec<String>,
    valori: Vec<Vec<Option<f32>>>,
    soccorso: f32,
}

#[derive(Debug, Deserialize)]
struct Level {
    contorno: Vec<f32>,
    quota: f32,
    materia: String,
}

/// The contract calls the rows `righe`; what is written has the number of
/// rows there, and the rows in `celle` (see `SEGNALAZIONI-MAPPA.md`).
#[derive(Debug, Deserialize)]
struct Free {
    x: f32,
    y: f32,
    lato: f32,
    celle: Vec<String>,
}

/// What an obstacle's `bit` adds up from.
const BOTH_SIDES: u32 = 1;
const FEET_ONLY: u32 = 2;
const FROM_THE_SEA: u32 = 4;

/// Why the file is not a place to walk.
#[derive(Debug, thiserror::Error)]
pub enum WalkError {
    /// It is not what the contract says.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// A column of the obstacles is missing.
    #[error("gli ostacoli non hanno il campo «{0}»")]
    MissingField(&'static str),
    /// The numbers do not make a surface.
    #[error(transparent)]
    Numbers(#[from] WalkableError),
}

fn points(numbers: &[f32]) -> Vec<Vec2> {
    numbers
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[x, y]| Vec2::new(*x, *y))
        .collect()
}

/// Reads the file.
pub fn read(text: &[u8]) -> Result<Walkable, WalkError> {
    let file: File = serde_json::from_slice(text)?;
    let ground = file.terreno;
    let quays = ground
        .banchine
        .iter()
        .map(|numbers| {
            let corner = |[x, y, height]: &[f32; 3]| (Vec2::new(*x, *y), *height);
            let (corners, _) = numbers.as_chunks::<3>();
            let (triangles, _) = corners.as_chunks::<3>();
            triangles
                .iter()
                .map(|triangle| [0, 1, 2].map(|at| corner(&triangle[at])))
                .collect()
        })
        .collect();
    let terrain = Terrain::new(
        Vec2::new(ground.x, ground.y),
        ground.lato,
        ground.colonne,
        ground.righe,
        ground.quote,
    )?
    .with_quays(quays);
    let floors = file
        .pavimenti
        .iter()
        .filter_map(|level| {
            Floor::new(
                points(&level.contorno),
                level.quota,
                Matter::named(&level.materia),
            )
        })
        .collect();
    let free: Vec<Vec<bool>> = file
        .liberi
        .celle
        .iter()
        .map(|row| row.bytes().map(|cell| cell == b'1').collect())
        .collect();
    let free = FreePlaces::new(
        Vec2::new(file.liberi.x, file.liberi.y),
        file.liberi.lato,
        &free,
    )?;
    let leaves = file.materie.iter().position(|name| name == "foliage");
    let obstacles = obstacles(&file.ostacoli, leaves)?;
    Ok(Walkable::new(
        terrain,
        floors,
        obstacles,
        free,
        file.ostacoli.soccorso,
    ))
}

/// `leaves` is the place of the leaves in the list of what things are of.
fn obstacles(table: &Obstacles, leaves: Option<usize>) -> Result<Vec<Obstacle>, WalkError> {
    // By name: the contract lets columns be added.
    let column = |name: &'static str| {
        table
            .campi
            .iter()
            .position(|field| field == name)
            .ok_or(WalkError::MissingField(name))
    };
    let [ax, ay, bx, by] = [column("ax")?, column("ay")?, column("bx")?, column("by")?];
    let [nx, ny, foot] = [column("nx")?, column("ny")?, column("piede")?];
    let [top, bits, matter] = [column("cima")?, column("bit")?, column("materia")?];
    let read = |row: &Vec<Option<f32>>| {
        // Outer `None`: no such column in this row; inner: `null`.
        let cell = |at: usize| row.get(at).copied();
        let number = |at: usize| cell(at).flatten();
        let bits = number(bits)? as u32;
        let has = |bit: u32| bits & bit != 0;
        Some(Obstacle {
            a: Vec2::new(number(ax)?, number(ay)?),
            b: Vec2::new(number(bx)?, number(by)?),
            normal: Vec2::new(number(nx)?, number(ny)?),
            foot: cell(foot)?.unwrap_or(f32::NEG_INFINITY),
            top: cell(top)?.unwrap_or(f32::INFINITY),
            sides: if has(BOTH_SIDES) {
                Sides::Both
            } else {
                Sides::One
            },
            against: if number(matter).is_some_and(|at| leaves == Some(at as usize)) {
                // The map stops who walks at a hedge; here one goes through.
                Against::Nothing
            } else if has(FEET_ONLY) {
                Against::Feet
            } else {
                Against::Body
            },
            datum: if has(FROM_THE_SEA) {
                Datum::Sea
            } else {
                Datum::Ground
            },
        })
    };
    // A row that is not an obstacle never stops the reading.
    Ok(table.valori.iter().filter_map(read).collect())
}

#[cfg(test)]
mod tests {
    use game_domain::walkable::Stature;

    use super::*;

    const FILE: &str = r#"{
        "formato": 1, "nome": "Prova", "una_novita": [1, 2],
        "terreno": {"x": -10, "y": -10, "lato": 20, "colonne": 2, "righe": 2,
            "quote": [1, 1, 1, 1], "banchine": [[-9, -9, -2, -5, -9, -2, -9, -5, -2]]},
        "materie": ["plaster", "brick", "foliage"],
        "ostacoli": {"campi": ["ax","ay","bx","by","nx","ny","piede","cima","bit","materia","nuovo"],
            "quanti": 3, "soccorso": 0.3, "valori": [
            [5, -5, 5, 5, -1, 0, null, null, 0, 1, 7],
            [-5, 5, 5, 5, 0, 1, 3.4, 9, 5, 1, 7],
            [-6, -9, -6, 9, 1, 0, null, 1.4, 1, 2, 7],
            [1, 2]]},
        "pavimenti": [{"contorno": [0, 0, 2, 0, 2, 2, 0, 2], "quota": 1.2, "sotto": null, "materia": "stone"}],
        "liberi": {"x": -10, "y": -10, "lato": 10, "colonne": 2, "righe": 2, "celle": ["10", "11"]}
    }"#;

    #[test]
    fn the_file_is_read_as_the_contract_says() {
        let yard = read(FILE.as_bytes()).expect("a yard");
        assert_eq!(yard.terrain().height_at(Vec2::new(-8.0, -8.0)), -2.0);
        assert_eq!(yard.support(Vec2::ONE, 1.0).height(), 1.2);
        let body = Stature {
            radius: 0.3,
            feet: 1.0,
            tall: 1.8,
        };
        // A wall without end, with one side.
        assert!(!yard.has_room(Vec2::new(4.9, 0.0), body));
        assert!(!yard.has_room(
            Vec2::new(4.9, 0.0),
            Stature {
                feet: 900.0,
                ..body
            }
        ));
        // A hedge: it is there, and lets one through.
        let hedge = Vec2::new(-6.0, 7.0);
        assert!(yard.has_room(hedge, body) && yard.is_in_leaves(hedge, body));
        // A lintel measured from the sea: 2.4 m above this ground.
        assert!(yard.has_room(Vec2::new(0.0, 5.0), body));
        assert!(!yard.has_room(Vec2::new(0.0, 5.0), Stature { tall: 2.6, ..body }));
        assert!(!yard.free_places().holds(Vec2::new(5.0, -5.0)));
    }

    #[test]
    fn a_missing_column_is_said() {
        let without = FILE.replace("\"cima\"", "\"altro\"");
        let error = read(without.as_bytes()).expect_err("no top");
        assert_eq!(error.to_string(), "gli ostacoli non hanno il campo «cima»");
        assert!(read(b"{}").is_err());
    }
}
