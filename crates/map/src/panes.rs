//! The glass one leans on, made a thing of the street.
//!
//! The map draws the sheets one sees through (`pane`) in the city, together:
//! the parapets around a dig, and the floors of glass over it. A parapet can
//! break, and then it stops nobody; so it becomes a thing, a stretch at a
//! time, and takes with it the obstacles it is. What lies flat stays in the
//! city: a shot marks it, and it bears.

use game_app::scenery::{Mesh, Piece as Drawn, Shape, Surface};
use game_domain::things::manners::{Kind, Stands};
use game_domain::things::{Facts, Model, Piece, Role};
use game_domain::walkable::Obstacle;
use glam::{Vec2, Vec3};

use crate::things::Stock;

/// A stretch that breaks at once is as long as this, more or less.
const BAY: f32 = 1.5;
/// Two faces this near are of the same sheet; an edge is not wider.
const THICK: f32 = 0.09;
/// What stands less than this is the side of a floor.
const STANDS: f32 = 0.35;
/// Faces that look up more than this lie flat.
const FLAT: f32 = 0.6;
/// How many kilogrammes a square metre of a parapet weighs: two sheets of a
/// centimetre.
const WEIGHS: f32 = 50.0;

/// A corner with all it has.
#[derive(Debug, Clone, Copy)]
struct Corner {
    place: Vec3,
    normal: Vec3,
    uv: Vec2,
    tint: [u8; 4],
}

impl Corner {
    fn towards(&self, other: &Self, part: f32) -> Self {
        Self {
            place: self.place.lerp(other.place, part),
            normal: self.normal.lerp(other.normal, part),
            uv: self.uv.lerp(other.uv, part),
            tint: self.tint,
        }
    }
}

/// A sheet that stands: the way it runs on the plan, how far it is from the
/// origin, and its triangles.
#[derive(Debug)]
struct Sheet {
    along: Vec2,
    off: f32,
    triangles: Vec<[Corner; 3]>,
}

fn plan(place: Vec3) -> Vec2 {
    Vec2::new(place.x, -place.z)
}

/// Takes the parapets of glass out of the city and puts them among the things.
/// `glass` says which obstacles are of glass; those that become the side of a
/// pane are no longer of the city.
pub fn take_out(
    pieces: &mut Vec<(String, Drawn)>,
    surfaces: &[Surface],
    obstacles: &[Option<Obstacle>],
    glass: &[bool],
    stock: &mut Stock,
) {
    let mut kept = Vec::with_capacity(pieces.len());
    for (zone, piece) in core::mem::take(pieces) {
        if !surfaces.get(piece.surface).is_some_and(Surface::is_pane) {
            kept.push((zone, piece));
            continue;
        }
        let (flat, sheets) = sort(&piece.mesh);
        for sheet in sheets {
            sheet.break_up(&piece, obstacles, glass, stock);
        }
        if !flat.is_empty() {
            let mesh = drawn(&flat, Vec3::ZERO);
            kept.push((zone, Drawn { mesh, ..piece }));
        }
    }
    *pieces = kept;
}

/// The triangles of a mesh that lie flat, and the sheets that stand.
fn sort(mesh: &Mesh) -> (Vec<[Corner; 3]>, Vec<Sheet>) {
    let corner = |at: u32| {
        let at = at as usize;
        Corner {
            place: Vec3::from(mesh.positions[at]),
            normal: Vec3::from(mesh.normals[at]),
            uv: Vec2::from(mesh.uvs[at]),
            tint: mesh.tints.get(at).copied().unwrap_or([255; 4]),
        }
    };
    let (names, _) = mesh.indices.as_chunks::<3>();
    let (mut flat, mut edges) = (Vec::new(), Vec::new());
    let mut sheets: Vec<Sheet> = Vec::new();
    for name in names {
        let triangle = name.map(corner);
        let [a, b, c] = triangle.map(|corner| corner.place);
        let normal = (b - a).cross(c - a).normalize_or_zero();
        let wide = plan(b - a).perp_dot(plan(c - a)).abs();
        let long = plan(b - a)
            .length()
            .max(plan(c - a).length())
            .max(plan(c - b).length());
        if normal.y.abs() > FLAT {
            // The top of a parapet is an edge; what is wider is a floor.
            if long > 0.0 && wide / long > THICK {
                flat.push(triangle);
            } else {
                edges.push(triangle);
            }
            continue;
        }
        if long < THICK {
            edges.push(triangle);
            continue;
        }
        let out = plan(normal).normalize_or(Vec2::X);
        let along = Vec2::new(-out.y, out.x);
        // The two faces of a sheet look opposite ways and run the same way.
        let along = if along.x < 0.0 || along.x == 0.0 && along.y < 0.0 {
            -along
        } else {
            along
        };
        let off = plan(a).perp_dot(along);
        let same = sheets.iter_mut().find(|sheet| {
            sheet.along.dot(along) > 0.999
                && (plan(a).perp_dot(sheet.along) - sheet.off).abs() < THICK
        });
        if let Some(sheet) = same {
            sheet.triangles.push(triangle);
        } else {
            sheets.push(Sheet {
                along,
                off,
                triangles: vec![triangle],
            });
        }
    }
    // An edge goes with the sheet it is on.
    for triangle in edges {
        let middle = plan(triangle.iter().map(|one| one.place).sum::<Vec3>() / 3.0);
        let near = sheets.iter_mut().find(|sheet| {
            let (from, to) = sheet.reaches();
            let at = middle.dot(sheet.along);
            (middle.perp_dot(sheet.along) - sheet.off).abs() < THICK
                && at > from - THICK
                && at < to + THICK
        });
        if let Some(sheet) = near {
            sheet.triangles.push(triangle);
        }
    }
    let (sheets, low): (Vec<Sheet>, Vec<Sheet>) =
        sheets.into_iter().partition(|sheet| sheet.tall() > STANDS);
    flat.extend(low.into_iter().flat_map(|sheet| sheet.triangles));
    (flat, sheets)
}

impl Sheet {
    fn tall(&self) -> f32 {
        let places = self.triangles.iter().flatten();
        let (foot, top) = places.fold((f32::MAX, f32::MIN), |(foot, top), corner| {
            (foot.min(corner.place.y), top.max(corner.place.y))
        });
        top - foot
    }

    /// From where to where it goes, along itself.
    fn reaches(&self) -> (f32, f32) {
        let places = self.triangles.iter().flatten();
        places.fold((f32::MAX, f32::MIN), |(from, to), corner| {
            let at = plan(corner.place).dot(self.along);
            (from.min(at), to.max(at))
        })
    }

    /// Cuts it in bays, and makes each a thing with its stretch of obstacle.
    fn break_up(
        &self,
        like: &Drawn,
        obstacles: &[Option<Obstacle>],
        glass: &[bool],
        stock: &mut Stock,
    ) {
        let (from, to) = self.reaches();
        let count = ((to - from) / BAY).round().max(1.0) as usize;
        let long = (to - from) / count as f32;
        let mut bays = Vec::new();
        for bay in 0..count {
            let (low, high) = (from + long * bay as f32, from + long * (bay + 1) as f32);
            let cut: Vec<[Corner; 3]> = self
                .triangles
                .iter()
                .flat_map(|triangle| self.between(triangle, low, high))
                .collect();
            if !cut.is_empty() {
                bays.push((low, high, cut));
            }
        }
        for (low, high, cut) in bays {
            let places = || cut.iter().flatten().map(|corner| corner.place);
            let (foot, top) = places().fold((f32::MAX, f32::MIN), |(foot, top), place| {
                (foot.min(place.y), top.max(place.y))
            });
            let across = Vec2::new(-self.along.y, self.along.x);
            let middle = self.along * f32::midpoint(low, high) - across * self.off;
            let place = Vec3::new(middle.x, foot, -middle.y);
            let mesh = drawn(&cut, place);
            let mass = (high - low) * (top - foot) * WEIGHS;
            let corners = mesh.positions.iter().map(|corner| Vec3::from(*corner));
            let (names, _) = mesh.indices.as_chunks::<3>();
            let triangles = names.iter().map(|name| (*name, like.matter)).collect();
            let piece = Piece::new(Role::Pane, like.matter, mass, corners.collect(), triangles);
            let Some(model) = piece
                .ok()
                .and_then(|piece| Model::new(vec![piece], Vec::new()))
            else {
                continue;
            };
            let sides = self.sides(low, high, obstacles, glass, stock);
            stock.facts.push(Facts {
                id: format!("vetrata/{:.1}_{:.1}_{:.1}", place.x, -place.z, foot),
                kind: Kind::Pane,
                stands: Stands::Screwed,
                model: stock.models.len(),
                place,
                yaw: 0.0,
                mass,
                sides,
                lamps: Vec::new(),
                tied: Vec::new(),
            });
            stock.models.push(model);
            stock.shapes.push(Shape {
                pieces: vec![vec![Drawn {
                    mesh,
                    ..like.clone()
                }]],
            });
        }
    }

    /// The obstacles of glass that run along it, as far as this stretch goes.
    fn sides(
        &self,
        low: f32,
        high: f32,
        obstacles: &[Option<Obstacle>],
        glass: &[bool],
        stock: &mut Stock,
    ) -> Vec<Obstacle> {
        let mut mine = Vec::new();
        for (row, side) in obstacles.iter().enumerate() {
            let Some(side) = side.filter(|_| glass.get(row).copied().unwrap_or(false)) else {
                continue;
            };
            let on = |at: Vec2| (at.perp_dot(self.along) - self.off).abs() < THICK * 2.0;
            if !on(side.a) || !on(side.b) {
                continue;
            }
            let (a, b) = (side.a.dot(self.along), side.b.dot(self.along));
            let (from, to) = (a.min(b).max(low), a.max(b).min(high));
            if to < from || (b - a).abs() > THICK && to - from < 1e-3 {
                continue;
            }
            stock.taken.insert(row);
            let at = |along: f32| {
                let part = if (b - a).abs() > 1e-4 {
                    (along - a) / (b - a)
                } else {
                    0.0
                };
                side.a.lerp(side.b, part)
            };
            // The ends of a sheet, as wide as it is thick, stay as they are.
            let whole = (b - a).abs() <= THICK;
            mine.push(Obstacle {
                a: if whole { side.a } else { at(from) },
                b: if whole { side.b } else { at(to) },
                ..side
            });
        }
        mine
    }

    /// What of a triangle is between two cuts across the sheet.
    fn between(&self, triangle: &[Corner; 3], low: f32, high: f32) -> Vec<[Corner; 3]> {
        let along = |corner: &Corner| plan(corner.place).dot(self.along);
        let mut ring = triangle.to_vec();
        for (at, side) in [(low, 1.0), (high, -1.0)] {
            let inside = |corner: &Corner| (along(corner) - at) * side;
            let mut cut = Vec::with_capacity(ring.len() + 1);
            for index in 0..ring.len() {
                let (one, next) = (ring[index], ring[(index + 1) % ring.len()]);
                let (here, there) = (inside(&one), inside(&next));
                if here >= 0.0 {
                    cut.push(one);
                }
                if (here > 0.0 && there < 0.0) || (here < 0.0 && there > 0.0) {
                    cut.push(one.towards(&next, here / (here - there)));
                }
            }
            ring = cut;
            if ring.len() < 3 {
                return Vec::new();
            }
        }
        (1..ring.len() - 1)
            .map(|at| [ring[0], ring[at], ring[at + 1]])
            .filter(|[a, b, c]| (b.place - a.place).cross(c.place - a.place).length() > 1e-6)
            .collect()
    }
}

/// Some triangles as a mesh, seen from a place.
fn drawn(triangles: &[[Corner; 3]], from: Vec3) -> Mesh {
    let corners = || triangles.iter().flatten();
    Mesh {
        positions: corners().map(|one| (one.place - from).to_array()).collect(),
        normals: corners()
            .map(|one| one.normal.normalize_or(Vec3::Y).to_array())
            .collect(),
        uvs: corners().map(|one| one.uv.to_array()).collect(),
        tints: corners().map(|one| one.tint).collect(),
        indices: (0..triangles.len() as u32 * 3).collect(),
    }
}
