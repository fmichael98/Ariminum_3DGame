//! A small invented yard: a paved square with a house to the east, an arch,
//! a parapet, two steps and a road. Flat, at the height of the sea.

use glam::{Vec2, Vec3};

use crate::math::{FRAC_PI_2, PI, to_plan, to_world};
use crate::matter::Matter;
use crate::solid::{Block, Solid};
use crate::streets::{Street, Streets};
use crate::things::manners::{Kind, Stands};
use crate::things::{Facts, Model, Piece, Role, Things, Top};
use crate::turn::Turn;
use crate::walkable::{
    Against, Datum, Floor, FreePlaces, Obstacle, STEP_RISE, Sides, Terrain, Walkable,
};
use crate::world::{Place, PlaceKind, World};

/// The first of two steps; the second is one metre to the east.
pub const STEPS_AT: Vec2 = Vec2::new(-10.0, 10.0);
/// Under the lintel of an arch 2.4 m high.
pub const ARCH_AT: Vec2 = Vec2::new(-10.0, -10.0);
/// On a parapet one metre high.
pub const PARAPET_AT: Vec2 = Vec2::new(0.0, 15.0);
/// A point over the water, a metre and a half below.
pub const POND_AT: Vec2 = Vec2::new(0.0, -28.5);
/// The middle of a fence two metres and a half high.
pub const FENCE_AT: Vec2 = Vec2::new(-20.0, -4.0);
/// The middle of a hedge across the road, to the east.
pub const HEDGE_AT: Vec2 = Vec2::new(22.0, -20.0);
/// In the middle of a road drawn 12 cm lower.
pub const ROAD_AT: Vec2 = Vec2::new(0.0, -20.0);
/// The middle of a block of stone, two metres by four and [`BLOCK_TOP`] high,
/// that is drawn and stops who walks, but is no floor of the map.
pub const BLOCK_AT: Vec2 = Vec2::new(-20.0, 4.0);
/// See [`BLOCK_AT`].
pub const BLOCK_TOP: f32 = 0.8;
/// On the roof of the house, that goes up towards east by a third.
pub const ROOF_AT: Vec2 = Vec2::new(13.0, 0.0);
/// Half the side of the yard.
const HALF: f32 = 30.0;

fn stretch(a: Vec2, b: Vec2, normal: Vec2, top: f32) -> Obstacle {
    Obstacle {
        a,
        b,
        normal,
        foot: f32::NEG_INFINITY,
        top,
        sides: Sides::Both,
        against: Against::Body,
        datum: Datum::Ground,
    }
}

fn square(centre: Vec2, half: Vec2) -> Vec<Vec2> {
    vec![
        centre - half,
        centre + Vec2::new(half.x, -half.y),
        centre + half,
        centre + Vec2::new(-half.x, half.y),
    ]
}

/// Where one walks in the yard.
///
/// # Panics
/// Never: the numbers are written here.
#[expect(clippy::expect_used, reason = "constants of a test yard")]
pub fn yard() -> Walkable {
    let corner = Vec2::splat(-HALF);
    let terrain = Terrain::new(corner, HALF, 3, 3, vec![0.0; 9]).expect("a flat ground");
    let half = Vec2::new(0.5, 1.0);
    let floors = [(STEPS_AT, 0.25), (STEPS_AT + Vec2::X, 0.5)]
        .into_iter()
        .filter_map(|(at, level)| Floor::new(square(at, half), level, Matter::Stone))
        .collect();
    let across = Vec2::new(3.0, 0.0);
    let block = square(BLOCK_AT, Vec2::new(1.0, 2.0));
    let around = (0..4).map(|at| {
        let (a, b) = (block[at], block[(at + 1) % 4]);
        let out = Vec2::new(b.y - a.y, a.x - b.x).normalize_or_zero();
        stretch(a, b, out, BLOCK_TOP)
    });
    let mut obstacles = vec![
        // The house: its front looks to the west.
        Obstacle {
            sides: Sides::One,
            ..stretch(Vec2::new(10.0, -8.0), Vec2::new(10.0, 8.0), -Vec2::X, 9.0)
        },
        // The lintel of the arch.
        Obstacle {
            foot: 2.4,
            ..stretch(ARCH_AT - across, ARCH_AT + across, Vec2::Y, 5.0)
        },
        stretch(PARAPET_AT - across, PARAPET_AT + across, Vec2::Y, 1.0),
        stretch(FENCE_AT - across, FENCE_AT + across, Vec2::Y, 2.5),
        Obstacle {
            against: Against::Nothing,
            ..stretch(
                HEDGE_AT - Vec2::new(0.0, 3.0),
                HEDGE_AT + Vec2::new(0.0, 3.0),
                Vec2::X,
                1.2,
            )
        },
        // The bank of the water: never climbed.
        stretch(
            Vec2::new(-HALF, -27.0),
            Vec2::new(HALF, -27.0),
            Vec2::Y,
            f32::INFINITY,
        ),
        // The side of the second step, for who comes from the east.
        Obstacle {
            against: Against::Feet,
            sides: Sides::One,
            ..stretch(
                STEPS_AT + Vec2::new(1.5, -1.0),
                STEPS_AT + Vec2::new(1.5, 1.0),
                Vec2::X,
                0.5,
            )
        },
    ];
    obstacles.extend(around);
    let rows: Vec<Vec<bool>> = (0..30)
        .map(|row| {
            (0..30)
                .map(|column| {
                    let at = corner + (Vec2::new(column as f32, row as f32) + 0.5) * 2.0;
                    at.y > -26.0 && !(at.x > 10.0 && at.y.abs() < 8.0)
                })
                .collect()
        })
        .collect();
    let free = FreePlaces::new(corner, 2.0, &rows).expect("a rectangle");
    Walkable::new(terrain, floors, obstacles, free, 0.3)
}

/// Two triangles over four corners, counter-clockwise from the side they look to.
fn pane(corners: [Vec3; 4], matter: Matter, into: &mut (Vec<Vec3>, Vec<([u32; 3], Matter)>)) {
    let first = into.0.len() as u32;
    into.0.extend(corners);
    into.1.push(([first, first + 1, first + 2], matter));
    into.1.push(([first, first + 2, first + 3], matter));
}

/// The yard with what is drawn of it.
pub fn world() -> World {
    drawn(None)
}

/// The same, with a vault over the road from here to the east.
pub fn vaulted(from: f32) -> World {
    drawn(Some(from))
}

/// # Panics
/// Never: the numbers are written here.
#[expect(clippy::expect_used, reason = "constants of a test yard")]
fn drawn(vault: Option<f32>) -> World {
    let mut drawn = (Vec::new(), Vec::new());
    let mut lay = |south: f32, north: f32, height: f32, matter: Matter| {
        let corners = [(-HALF, south), (HALF, south), (HALF, north), (-HALF, north)]
            .map(|(east, north)| to_world(Vec2::new(east, north), height));
        pane(corners, matter, &mut drawn);
    };
    lay(-HALF, -27.0, -1.5, Matter::Water);
    lay(-27.0, -24.0, 0.0, Matter::Paving);
    lay(-24.0, -16.0, -0.12, Matter::Asphalt);
    lay(-16.0, HALF, 0.0, Matter::Paving);
    // The front of the house, seen from the west.
    let front = [(8.0, 0.0), (-8.0, 0.0), (-8.0, 9.0), (8.0, 9.0)]
        .map(|(north, height)| to_world(Vec2::new(10.0, north), height));
    pane(front, Matter::Plaster, &mut drawn);
    let mut top = |middle: Vec2, half: Vec2, low: f32, high: f32, matter: Matter| {
        let corners = square(middle, half);
        let heights = [low, high, high, low];
        let corners = [0, 1, 2, 3].map(|at| to_world(corners[at], heights[at]));
        pane(corners, matter, &mut drawn);
    };
    let roof = Vec2::new(3.0, 8.0);
    top(ROOF_AT, roof, 9.0, 11.0, Matter::Terracotta);
    top(
        BLOCK_AT,
        Vec2::new(1.0, 2.0),
        BLOCK_TOP,
        BLOCK_TOP,
        Matter::Stone,
    );
    // Ivy and a skylight over the roof carry nobody.
    top(ROOF_AT, roof, 9.2, 11.2, Matter::Foliage);
    top(ROOF_AT, roof, 9.15, 11.15, Matter::Glass);
    if let Some(from) = vault {
        let over = [(from, -25.0), (from, -15.0), (HALF, -15.0), (HALF, -25.0)]
            .map(|(east, north)| to_world(Vec2::new(east, north), 4.5));
        pane(over, Matter::Plaster, &mut drawn);
    }
    let block = Block::new(drawn.0, drawn.1).expect("sound triangles");
    let place = Place {
        name: "Piazza di prova".to_owned(),
        kind: PlaceKind::Square,
        at: Vec2::ZERO,
        seen_from: Vec2::new(0.0, -10.0),
        yaw: 0.0,
    };
    let road = vec![Vec2::new(-28.0, -20.0), Vec2::new(28.0, -20.0)];
    let road = Street::new(Some("Via di prova".to_owned()), road, true);
    World::new(yard(), Solid::new(vec![block]), vec![place], Vec2::ZERO)
        .with_streets(Streets::new(road.into_iter().collect()))
}

/// A sheet of asphalt five kilometres wide with nothing on it.
pub fn plain() -> World {
    slope(0.0)
}

/// The same, going up towards north by this much for every metre.
///
/// # Panics
/// Never: the numbers are written here.
pub fn slope(steep: f32) -> World {
    sheet(steep, Matter::Asphalt)
}

/// The same, of anything.
///
/// # Panics
/// Never: the numbers are written here.
#[expect(clippy::expect_used, reason = "constants of a test plain")]
pub fn sheet(steep: f32, matter: Matter) -> World {
    let half = 5000.0;
    let corner = Vec2::splat(-half);
    let heights = [-1.0, 0.0, 1.0]
        .iter()
        .flat_map(|north| [north * half * steep; 3]);
    let ground = Terrain::new(corner, half, 3, 3, heights.collect()).expect("a flat ground");
    let free = FreePlaces::new(corner, half, &[vec![true; 2], vec![true; 2]]).expect("squares");
    let mut drawn = (Vec::new(), Vec::new());
    let corners = [(-half, -half), (half, -half), (half, half), (-half, half)]
        .map(|(east, north)| to_world(Vec2::new(east, north), north * steep));
    pane(corners, matter, &mut drawn);
    let block = Block::new(drawn.0, drawn.1).expect("sound triangles");
    let walkable = Walkable::new(ground, Vec::new(), Vec::new(), free, 0.3);
    World::new(walkable, Solid::new(vec![block]), Vec::new(), Vec2::ZERO)
}

/// A road that runs north with this height at every metre, two hundred
/// metres each way, drawn as it is: ramps, humps, banks.
///
/// # Panics
/// Never, as long as the heights are numbers.
#[expect(clippy::expect_used, reason = "a road made for a test")]
pub fn road(height: impl Fn(Vec2) -> f32) -> World {
    let (half, long) = (40_usize, 200_usize);
    let corner = -Vec2::new(half as f32, long as f32);
    let (columns, rows) = (2 * half + 1, 2 * long + 1);
    let points: Vec<Vec2> = (0..rows)
        .flat_map(|row| (0..columns).map(move |column| Vec2::new(column as f32, row as f32)))
        .map(|off| corner + off)
        .collect();
    let heights: Vec<f32> = points.iter().map(|at| height(*at)).collect();
    let corners = points.iter().zip(&heights);
    let corners = corners.map(|(at, height)| to_world(*at, *height)).collect();
    // Cut as the ground is: from the south-east to the north-west corner.
    let triangles = (0..(rows - 1) * columns)
        .filter(|at| at % columns != columns - 1)
        .flat_map(|at| {
            let [a, b] = [at as u32, at as u32 + 1];
            let [c, d] = [a + columns as u32, b + columns as u32];
            [[a, b, c], [b, d, c]].map(|names| (names, Matter::Asphalt))
        })
        .collect();
    let block = Block::new(corners, triangles).expect("sound triangles");
    let ground = Terrain::new(corner, 1.0, columns, rows, heights).expect("a road");
    let free = FreePlaces::new(corner, 40.0, &vec![vec![true; 2]; 10]).expect("squares");
    let walkable = Walkable::new(ground, Vec::new(), Vec::new(), free, 0.3);
    World::new(walkable, Solid::new(vec![block]), Vec::new(), Vec2::ZERO)
}

/// Flat ground with a pavement across it from here to the north, this high,
/// as the map makes them: a floor, and a side that stops the feet when it is
/// too high for a step.
///
/// # Panics
/// Never: the numbers are written here.
#[expect(clippy::expect_used, reason = "a kerb made for a test")]
pub fn kerb(from: f32, high: f32) -> World {
    let half = 100.0;
    let corner = Vec2::splat(-half);
    let ground = Terrain::new(corner, half, 3, 3, vec![0.0; 9]).expect("a flat ground");
    let free = FreePlaces::new(corner, half, &[vec![true; 2], vec![true; 2]]).expect("squares");
    let mut drawn = (Vec::new(), Vec::new());
    let strip = |south: f32, north: f32| {
        [
            Vec2::new(-half, south),
            Vec2::new(half, south),
            Vec2::new(half, north),
            Vec2::new(-half, north),
        ]
    };
    let (road, pavement) = (strip(-half, from), strip(from, half));
    pane(road.map(|at| to_world(at, 0.0)), Matter::Paving, &mut drawn);
    pane(
        pavement.map(|at| to_world(at, high)),
        Matter::Stone,
        &mut drawn,
    );
    let side = Obstacle {
        against: Against::Feet,
        sides: Sides::One,
        ..stretch(pavement[0], pavement[1], Vec2::NEG_Y, high)
    };
    let sides = (high > STEP_RISE).then_some(side).into_iter().collect();
    let floor = Floor::new(pavement.to_vec(), high, Matter::Stone);
    let walkable = Walkable::new(ground, floor.into_iter().collect(), sides, free, 0.3);
    let block = Block::new(drawn.0, drawn.1).expect("sound triangles");
    World::new(walkable, Solid::new(vec![block]), Vec::new(), Vec2::ZERO)
}

/// A bridge three metres high from west to east, with a way under it and a
/// stair at its west end.
///
/// # Panics
/// Never: the numbers are written here.
#[expect(clippy::expect_used, reason = "a bridge made for a test")]
pub fn bridge() -> World {
    let half = 40.0;
    let corner = Vec2::splat(-half);
    let ground = Terrain::new(corner, half, 3, 3, vec![0.0; 9]).expect("a flat ground");
    let free = FreePlaces::new(corner, half, &[vec![true; 2], vec![true; 2]]).expect("squares");
    let deck = (Vec2::ZERO, Vec2::new(10.5, 3.0), 3.0);
    let stair = (1..12).map(|step| {
        let east = -22.0 + step as f32;
        (
            Vec2::new(east, 0.0),
            Vec2::new(0.55, 3.0),
            step as f32 * 0.25,
        )
    });
    let floors = core::iter::once(deck)
        .chain(stair)
        .filter_map(|(at, half, level)| Floor::new(square(at, half), level, Matter::Stone));
    let walkable = Walkable::new(ground, floors.collect(), Vec::new(), free, 0.3);
    World::new(walkable, Solid::default(), Vec::new(), Vec2::ZERO)
}

/// A thing for a test: what it is, how it stands, where, how it is turned,
/// what it weighs, and how wide, tall and deep it is.
#[derive(Debug, Clone, Copy)]
pub struct Sample {
    /// As the map calls it.
    pub kind: &'static str,
    /// As the map calls it.
    pub stands: &'static str,
    /// On the plan.
    pub at: Vec2,
    /// Which way it looks.
    pub yaw: f32,
    /// In kilogrammes.
    pub mass: f32,
    /// Wide, tall, deep.
    pub size: Vec3,
}

/// The usual one of a kind, as the map has them.
///
/// # Panics
/// If it is a kind nobody has written here.
#[expect(clippy::panic, reason = "a mistake in a test is to be seen")]
pub fn sample(kind: &'static str, at: Vec2) -> Sample {
    let (stands, mass, size) = match kind {
        "sedia" => ("appoggiato", 4.0, [0.44, 0.84, 0.48]),
        "tavolino" => ("appoggiato", 14.0, [0.6, 0.74, 0.6]),
        "cono" => ("appoggiato", 3.0, [0.36, 0.54, 0.36]),
        "lavagnetta" => ("appoggiato", 8.0, [0.61, 1.1, 0.59]),
        "bicicletta" => ("appoggiato", 16.0, [0.56, 1.02, 1.77]),
        "transenna" => ("appoggiato", 17.6, [2.2, 1.1, 0.47]),
        "cestino" => ("fissato", 18.0, [0.4, 0.92, 0.38]),
        "vaso" => ("appoggiato", 101.0, [0.79, 1.07, 0.87]),
        "fioriera" => ("appoggiato", 245.0, [1.5, 1.3, 0.8]),
        "cassonetto" => ("appoggiato", 62.6, [1.37, 1.36, 1.05]),
        "scooter" => ("appoggiato", 115.0, [0.65, 1.13, 1.8]),
        "panchina" => ("fissato", 60.0, [1.7, 0.48, 0.5]),
        "panchina_di_pietra" => ("appoggiato", 490.0, [1.9, 0.46, 0.5]),
        "cartello" => ("murato", 14.8, [0.6, 2.95, 0.09]),
        "ombrellone" => ("fissato", 70.0, [3.0, 2.78, 3.0]),
        "paletto" => ("murato", 12.8, [0.22, 0.85, 0.22]),
        "parcometro" => ("fissato", 90.0, [0.36, 1.65, 0.28]),
        "rastrelliera" => ("fissato", 34.2, [3.8, 0.8, 0.71]),
        "cassetta_posta" => ("fissato", 45.0, [0.46, 1.4, 0.34]),
        "lampione" => ("fissato", 170.0, [0.36, 4.47, 0.36]),
        "lampione di ghisa" => ("fissato", 237.0, [0.66, 6.2, 0.66]),
        "paracarro" => ("murato", 137.5, [0.31, 0.72, 0.31]),
        "sfera" => ("murato", 95.0, [0.42, 0.44, 0.42]),
        "siepe" => ("radicato", 90.0, [4.0, 1.4, 0.8]),
        "vetrata" => ("fissato", 60.0, [2.0, 1.1, 0.02]),
        other => panic!("no sample of «{other}»"),
    };
    Sample {
        kind: kind.split(' ').next().unwrap_or(kind),
        stands,
        at,
        yaw: 0.0,
        mass,
        size: Vec3::from_array(size),
    }
}

/// A box from one corner to the other, with its foot on the origin.
fn crate_of(low: Vec3, high: Vec3, matter: Matter) -> (Vec<Vec3>, Vec<([u32; 3], Matter)>) {
    let corner = |at: u32| {
        let pick = |bit: u32, low: f32, high: f32| if at & bit == 0 { low } else { high };
        Vec3::new(
            pick(1, low.x, high.x),
            pick(2, low.y, high.y),
            pick(4, low.z, high.z),
        )
    };
    let faces = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let triangles = faces
        .iter()
        .flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]])
        .map(|names| (names, matter));
    ((0..8).map(corner).collect(), triangles.collect())
}

/// The pieces of a sample, and where one stands on it.
fn pieces_of(one: &Sample) -> (Vec<Piece>, Vec<Top>) {
    let half = one.size.with_y(0.0) / 2.0;
    let tall = one.size.y;
    let slim = Vec3::new(0.04, 0.0, 0.04);
    let piece = |role, matter, part: f32, low: Vec3, high: Vec3| {
        let (corners, triangles) = crate_of(low, high, matter);
        Piece::new(role, matter, one.mass * part, corners, triangles).ok()
    };
    let level = |piece: usize, half: Vec3, high: f32| Top {
        piece,
        ring: [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)]
            .map(|(x, z)| Vec3::new(half.x * x, high, half.z * z))
            .to_vec(),
    };
    let whole = |matter| vec![piece(Role::Body, matter, 1.0, -half, half.with_y(tall))];
    let (pieces, tops) = match one.kind {
        "lampione" => {
            let lamp = tall - 0.4;
            let (foot, top) = (half / 3.0, half.with_y(tall));
            let pole = piece(Role::Body, Matter::Iron, 0.96, -foot, foot.with_y(lamp));
            let glass = piece(Role::Lamp, Matter::Glass, 0.04, (-half).with_y(lamp), top);
            (vec![pole, glass], Vec::new())
        }
        "ombrellone" => {
            let foot = Vec3::new(0.25, 0.0, 0.25);
            let (edge, tip) = (tall - 0.56, tall - 0.08);
            let corners: Vec<Vec3> = [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)]
                .map(|(x, z)| Vec3::new(half.x * x, edge, half.z * z))
                .into_iter()
                .chain([Vec3::Y * tip])
                .collect();
            let names = [[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]];
            let tops = names.map(|names| Top {
                piece: 2,
                ring: names.map(|at: u32| corners[at as usize]).to_vec(),
            });
            let sides = names.map(|names| (names, Matter::Foliage)).to_vec();
            let cloth = Piece::new(
                Role::Cloth,
                Matter::Foliage,
                one.mass * 0.15,
                corners.clone(),
                sides,
            );
            let base = piece(Role::Foot, Matter::Iron, 0.6, -foot, foot.with_y(0.11));
            let pole = piece(Role::Body, Matter::Iron, 0.25, -slim, slim.with_y(tall));
            (vec![base, pole, cloth.ok()], tops.to_vec())
        }
        "vaso" => {
            let pot = half.with_y(tall * 0.5);
            let earthen = piece(Role::Pot, Matter::Terracotta, 0.9, -half, pot);
            let low = (-half).with_y(tall * 0.5);
            let plant = piece(Role::Plant, Matter::Foliage, 0.1, low, half.with_y(tall));
            (vec![earthen, plant], Vec::new())
        }
        "tavolino" => {
            let leg = Vec3::new(0.2, 0.0, 0.2);
            let board = piece(
                Role::Body,
                Matter::Iron,
                0.4,
                (-half).with_y(tall - 0.03),
                half.with_y(tall),
            );
            let foot = piece(Role::Body, Matter::Iron, 0.6, -leg, leg.with_y(tall - 0.03));
            (vec![board, foot], vec![level(0, half, tall)])
        }
        "vetrata" => {
            let glass = piece(Role::Pane, Matter::Glass, 1.0, -half, half.with_y(tall));
            (vec![glass], Vec::new())
        }
        "sedia" | "panchina" => (whole(Matter::Wood), vec![level(0, half, 0.48)]),
        "cassonetto" | "fioriera" => (whole(Matter::Iron), vec![level(0, half, tall)]),
        "panchina_di_pietra" | "paracarro" => (whole(Matter::Stone), vec![level(0, half, tall)]),
        "siepe" => (whole(Matter::Foliage), Vec::new()),
        _ => (whole(Matter::Iron), Vec::new()),
    };
    (pieces.into_iter().flatten().collect(), tops)
}

/// The same place with some things in it, each of its own model and with the
/// sides the map would give it.
pub fn furnished(world: World, samples: &[Sample]) -> World {
    let mut models = Vec::new();
    let mut facts = Vec::new();
    for (number, one) in samples.iter().enumerate() {
        let (pieces, tops) = pieces_of(one);
        let Some(model) = Model::new(pieces, tops) else {
            continue;
        };
        models.push(model);
        // Under an umbrella one passes, and a sign is a post.
        let wide = match one.kind {
            "ombrellone" | "cartello" | "lampione" => Vec2::splat(0.06),
            _ => Vec2::new(one.size.x, one.size.z) / 2.0,
        };
        let turn = Turn::looking(one.yaw, 0.0, 0.0);
        let ring: Vec<Vec2> = square(Vec2::ZERO, wide)
            .iter()
            .map(|corner| one.at + to_plan(turn.out(to_world(*corner, 0.0))))
            .collect();
        let against = if one.kind == "siepe" {
            Against::Nothing
        } else {
            Against::Body
        };
        let sides = (0..4).map(|at| {
            let (a, b) = (ring[at], ring[(at + 1) % 4]);
            let out = Vec2::new(b.y - a.y, a.x - b.x).normalize_or_zero();
            Obstacle {
                against,
                ..stretch(a, b, out, one.size.y)
            }
        });
        let ground = world.walkable().terrain().height_at(one.at);
        facts.push(Facts {
            id: format!("{}/{number}", one.kind),
            kind: Kind::named(one.kind),
            stands: Stands::named(one.stands),
            model: number,
            place: to_world(one.at, ground),
            yaw: one.yaw,
            mass: one.mass,
            sides: sides.collect(),
            lamps: Vec::new(),
            tied: Vec::new(),
        });
    }
    world.with_things(Things::new(models, facts))
}

/// Tables with four chairs each and an umbrella for every second table, in
/// rows four metres apart, from a corner to the east and to the north.
pub fn bar(corner: Vec2, columns: usize, rows: usize) -> Vec<Sample> {
    let mut all = Vec::new();
    for (row, column) in (0..rows).flat_map(|row| (0..columns).map(move |column| (row, column))) {
        let at = corner + Vec2::new(column as f32, row as f32) * 3.2;
        all.push(sample("tavolino", at));
        for (way, yaw) in [
            (Vec2::X, FRAC_PI_2),
            (Vec2::Y, PI),
            (Vec2::NEG_X, -FRAC_PI_2),
            (Vec2::NEG_Y, 0.0),
        ] {
            all.push(Sample {
                yaw,
                ..sample("sedia", at + way * 0.62)
            });
        }
        if (row + column) % 2 == 0 {
            all.push(sample("ombrellone", at + Vec2::new(1.2, 1.2)));
        }
    }
    all
}
