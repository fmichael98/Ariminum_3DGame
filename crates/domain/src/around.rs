//! What is around something that moves, falls and rolls: the little of the
//! city it can touch, and nothing else.
//!
//! The city is one, in [`Solid`](crate::solid::Solid) and
//! [`Walkable`](crate::walkable::Walkable). Of it, only the squares near the
//! thing are handed to the solver that works out its contacts
//! ([`solids`]); they come as it gets near and go as it leaves. Which squares,
//! and in which order, depends on where the thing is and how it moves, never
//! on a clock: the same way gives the same falls. See
//! `docs/adr/0007-il-corpo-dell-auto.md`.
//!
//! The things of the street that are in those squares ([`crate::things`]) are
//! in the solver too, and [`loose`] says what becomes of them
//! (`docs/adr/0009-gli-oggetti-della-strada.md`).

use alloc::collections::BTreeSet;

use glam::{Vec2, Vec3};

use crate::car::CLIMB;
use crate::grid::Area;
use crate::math::{closest_on_segment, to_plan, to_world};
use crate::matter::Matter;
use crate::turn::Turn;
use crate::walkable::Sides;
use crate::world::World;
use solids::Solids;

mod loose;
mod solids;

/// Side of a square, in metres.
const SIDE: f32 = 8.0;
/// Squares nearer than this must be there, at any cost; those nearer than
/// this to where it will be in so many seconds are made ready, a few at a
/// time; the others go, a little later than they came.
const TOUCHES: f32 = 4.0;
const NEAR: f32 = 9.0;
const SOON: f32 = 0.7;
const LEAVES: f32 = 17.0;
const AT_ONCE: usize = 1;
/// A low wall is made this tall, or a fast nose would slide up on it.
const LOWEST_WALL: f32 = 0.9;
/// What is higher than this over the ground is not reached.
const REACHED: f32 = 3.0;
/// Floors look up at least this much; the rest are walls, and the data of the
/// map say better than the drawing which of those stop anybody.
const LOOKS_UP: f32 = 0.35;
/// How far under water a car stands.
const WADING: f32 = 1.2;
/// How thick the walls are, one sided and two sided, and how tall at most.
const THICK: [f32; 2] = [0.4, 0.1];
const TALLEST: f32 = 8.0;

/// A square of the plan, by its column and row.
type Square = (i32, i32);

/// A thing with a weight, free to go and turn any way. Everything is over
/// the mass, so that the mass itself is never needed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mass {
    /// The middle of its weight, in the world.
    pub place: Vec3,
    /// How it is turned.
    pub turn: Turn,
    /// How it moves, in metres per second.
    pub velocity: Vec3,
    /// How it turns: around which way, and how many radians per second.
    pub spin: Vec3,
}

impl Mass {
    /// Something that does not move.
    pub fn still(place: Vec3, turn: Turn) -> Self {
        Self {
            place,
            turn,
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
        }
    }

    /// The energy of its going and turning, over the mass.
    pub fn moves(&self) -> f32 {
        let spin = self.turn.back(self.spin);
        let turns = (spin * spin * crate::car::INERTIA).dot(Vec3::ONE);
        f32::midpoint(self.velocity.length_squared(), turns)
    }

    /// How a point of it moves, given from the middle of its weight.
    pub fn speed_at(&self, arm: Vec3) -> Vec3 {
        self.velocity + self.spin.cross(arm)
    }

    /// A point of it goes no more against what is there.
    pub fn stop_at(&mut self, arm: Vec3, normal: Vec3) {
        self.slow_at(arm, normal, 1.0);
    }

    /// A point of it loses this part of its speed against something: a blow,
    /// that turns it too.
    pub fn slow_at(&mut self, arm: Vec3, normal: Vec3, part: f32) {
        let into = -self.speed_at(arm).dot(normal) * part;
        if into <= 0.0 {
            return;
        }
        let twist = self.turn.back(arm.cross(normal)) / crate::car::INERTIA;
        let twist = self.turn.out(twist);
        let give = 1.0 + normal.dot(twist.cross(arm));
        self.velocity += normal * (into / give);
        self.spin += twist * (into / give);
    }
}

/// What pushes it for an instant, over the mass.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Push {
    /// In m/s².
    pub force: Vec3,
    /// Around the middle of its weight.
    pub torque: Vec3,
}

impl Push {
    /// Pushes a point of it, given from the middle of its weight.
    pub fn at(&mut self, arm: Vec3, force: Vec3) {
        self.force += force;
        self.torque += arm.cross(force);
    }
}

/// What its body met in an instant.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Met {
    /// Whether it touches something.
    pub touches: bool,
    /// Whether that is the city itself, and nothing that gives way.
    pub walls: bool,
    /// How much of its speed the blow took, in metres per second.
    pub speed: f32,
}

/// A wall, as a slab: its middle, which way it runs, half its length, height
/// and thickness.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Slab {
    middle: Vec3,
    yaw: f32,
    half: Vec3,
}

/// What of the city is in a square.
#[derive(Debug, Clone, Default, PartialEq)]
struct Things {
    floors: Vec<[Vec3; 3]>,
    walls: Vec<Slab>,
}

impl Things {
    fn of(world: &World, square: Square) -> Self {
        let low = Vec2::new(square.0 as f32, square.1 as f32) * SIDE;
        let area = Area {
            min: low,
            max: low + SIDE,
        };
        let walkable = world.walkable();
        let parts = [0.0, 0.5, 1.0].map(|part| part * SIDE);
        let high = parts
            .iter()
            .flat_map(|x| parts.map(|y| low + Vec2::new(*x, y)))
            .map(|at| walkable.top_support(at).height())
            .fold(f32::MIN, f32::max);
        let mut floors = Vec::new();
        let (from, to) = (
            Vec3::new(area.min.x, -200.0, -area.max.y),
            Vec3::new(area.max.x, high + REACHED, -area.min.y),
        );
        world.solid().touching(from, to, |corners, matter| {
            let [a, b, c] = corners;
            let normal = (b - a).cross(c - a);
            if normal.y < normal.length() * LOOKS_UP {
                return;
            }
            let down = if matter == Matter::Water { WADING } else { 0.0 };
            floors.push(corners.map(|corner| corner - Vec3::Y * down));
        });
        if floors.is_empty() {
            floors = bare(world, low);
        }
        let walls = walkable.walls(area).filter_map(|wall| {
            let (low, top) = reached(wall.foot, wall.top, wall.ground)?;
            let thick = THICK[usize::from(wall.sides == Sides::Both)];
            let along = wall.b - wall.a;
            let back = match wall.sides {
                Sides::One => wall.normal * (thick / 2.0),
                Sides::Both => Vec2::ZERO,
            };
            let middle = wall.a.midpoint(wall.b) - back;
            Some(Slab {
                middle: to_world(middle, f32::midpoint(low, top)),
                yaw: crate::math::atan2(along.y, along.x),
                half: Vec3::new(along.length() / 2.0, (top - low) / 2.0, thick / 2.0),
            })
        });
        Self {
            floors,
            walls: walls.collect(),
        }
    }
}

/// Between which heights something upright is a wall, over the ground it
/// stands on; `None` when it is none. A wheel gets on what is low, and under
/// an arch one goes through.
fn reached(foot: f32, top: f32, ground: f32) -> Option<(f32, f32)> {
    let low = foot.max(ground - 1.0);
    let top = top.min(ground + TALLEST);
    if top - ground <= CLIMB || low - ground > REACHED {
        return None;
    }
    let top = top.max(ground + LOWEST_WALL);
    (top > low).then_some((low, top))
}

/// The ground of a square where nothing is drawn, as the data say it is.
fn bare(world: &World, corner: Vec2) -> Vec<[Vec3; 3]> {
    const CUTS: usize = 4;
    let side = SIDE / CUTS as f32;
    let point = |x: usize, y: usize| {
        let at = corner + Vec2::new(x as f32, y as f32) * side;
        to_world(at, world.walkable().terrain().height_at(at))
    };
    (0..CUTS * CUTS)
        .map(|at| (at % CUTS, at / CUTS))
        .flat_map(|(x, y)| {
            let [a, b] = [point(x, y), point(x + 1, y)];
            let [c, d] = [point(x, y + 1), point(x + 1, y + 1)];
            [[a, b, c], [b, d, c]]
        })
        .collect()
}

/// See the [module docs](self).
#[derive(Debug, Default)]
pub struct Around {
    solids: Solids,
    squares: BTreeSet<Square>,
    brought: u32,
    /// What the loose things of the street are about: see [`loose`].
    stir: loose::Stir,
}

impl Clone for Around {
    /// What is around is found again from where the thing is: a copy begins
    /// with nothing, and gathers its own.
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// How far a square is from a stretch of the way.
fn far(square: Square, from: Vec2, to: Vec2) -> f32 {
    let middle = (Vec2::new(square.0 as f32, square.1 as f32) + 0.5) * SIDE;
    let gap = (closest_on_segment(middle, from, to) - middle).abs() - SIDE / 2.0;
    gap.max(Vec2::ZERO).length()
}

/// The squares within some metres of a stretch of the way, the nearest first.
fn near(from: Vec2, to: Vec2, within: f32) -> Vec<Square> {
    let cell = |at: Vec2| (at / SIDE).floor();
    let low = cell(from.min(to) - within);
    let high = cell(from.max(to) + within);
    let mut found: Vec<(f32, Square)> = (low.x as i32..=high.x as i32)
        .flat_map(|x| (low.y as i32..=high.y as i32).map(move |y| (x, y)))
        .map(|square| (far(square, from, to), square))
        .filter(|(far, _)| *far <= within)
        .collect();
    found.sort_by(|one, other| one.0.total_cmp(&other.0).then(one.1.cmp(&other.1)));
    found.into_iter().map(|(_, square)| square).collect()
}

impl Around {
    /// Takes in what the thing may touch in the next steps, lets go of what
    /// it has left behind.
    pub fn gather(&mut self, world: &World, mass: &Mass) {
        self.solids.mount();
        let at = to_plan(mass.place);
        let then = at + to_plan(mass.velocity) * SOON;
        let others = self.awake(world);
        let left = |square: &Square| {
            far(*square, at, then) > LEAVES
                && others.iter().all(|one| far(*square, *one, *one) > LEAVES)
        };
        let gone: Vec<Square> = self.squares.iter().copied().filter(left).collect();
        for square in gone {
            self.leave(world, square);
        }
        let now = near(at, at, TOUCHES);
        let soon = near(at, then, NEAR);
        for square in self.missing(now) {
            self.bring(world, square);
        }
        for square in self.missing(soon).into_iter().take(AT_ONCE) {
            self.bring(world, square);
        }
        self.follow(world, &others);
    }

    fn missing(&self, of: Vec<Square>) -> Vec<Square> {
        of.into_iter()
            .filter(|one| !self.squares.contains(one))
            .collect()
    }

    fn bring(&mut self, world: &World, square: Square) {
        self.solids.put(square, &Things::of(world, square));
        self.squares.insert(square);
        self.brought += 1;
        self.set_out(world, square);
    }

    /// Moves a thing for an instant, pushed like this, against what is
    /// around; its weight is a push like the others.
    pub fn advance(&mut self, mass: &mut Mass, push: &Push, seconds: f32) -> Met {
        self.solids.advance(mass, push, seconds)
    }

    /// How many squares were ever brought here.
    pub fn brought(&self) -> u32 {
        self.brought
    }

    /// How many squares and how many triangles are here now.
    pub fn held(&self) -> (usize, usize) {
        (self.squares.len(), self.solids.triangles())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    #[test]
    fn only_what_is_near_is_held_and_it_is_ready_before_one_gets_there() {
        let world = fixtures::road(|_| 0.0);
        let mut around = Around::default();
        let mut mass = Mass::still(Vec3::new(0.0, 0.5, 150.0), Turn::NONE);
        mass.velocity = Vec3::new(0.0, 0.0, -60.0);
        let mut most = 0;
        for _ in 0..240 {
            around.gather(&world, &mass);
            let here = near(to_plan(mass.place), to_plan(mass.place), TOUCHES);
            assert!(here.iter().all(|square| around.squares.contains(square)));
            most = most.max(around.held().0);
            mass.place += mass.velocity / 60.0;
        }
        assert!((9..60).contains(&most), "{most} squares");
        let (_, triangles) = around.held();
        assert!(triangles > 100 && triangles < 20_000, "{triangles}");
    }

    #[test]
    fn a_square_has_floors_and_walls_and_not_what_is_low_or_high() {
        let world = fixtures::world();
        let of = |at: Vec2| {
            let cell = (at / SIDE).floor();
            Things::of(&world, (cell.x as i32, cell.y as i32))
        };
        let fence = of(fixtures::FENCE_AT);
        assert!(!fence.floors.is_empty() && !fence.walls.is_empty());
        assert!(
            fence
                .walls
                .iter()
                .any(|wall| (wall.half.y - 1.75).abs() < 0.01)
        );
        // The roof of the house is nine metres up.
        let house = of(fixtures::ROOF_AT);
        let high = house.floors.iter().flatten().map(|corner| corner.y);
        assert!(high.fold(0.0, f32::max) < 1.0);
        // Off the map there is still the ground.
        assert_eq!(of(Vec2::splat(500.0)).floors.len(), 32);
        let low = fixtures::kerb(0.0, 0.38);
        assert_eq!(Things::of(&low, (0, -1)).walls, []);
        let high = fixtures::kerb(0.0, 0.5);
        assert_eq!(Things::of(&high, (0, -1)).walls.len(), 1);
    }
}
