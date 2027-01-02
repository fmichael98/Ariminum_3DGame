//! Where one stands and what stops a body, as the package of the map says
//! it (`camminabile.json`, `docs/CAMMINABILITA.md` in the repo of the map):
//! the ground, the floors above it, and upright stretches with a foot and a
//! top. No triangle is read here.

use glam::Vec2;
use thiserror::Error;

use crate::grid::{Area, Grid};
use crate::math::closest_on_segment;
use crate::matter::Matter;

/// The highest step a leg climbs without jumping, in metres.
pub const STEP_RISE: f32 = 0.3;
/// How near the middle of the body comes to the side of a floor it cannot climb.
pub const TOE: f32 = 0.15;
/// Side of the cells that file obstacles and floors, in metres.
const CELL: f32 = 6.0;
/// The same for the quays, that are long.
const QUAY_CELL: f32 = 20.0;

/// Why the data of the map are not a place to walk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum WalkableError {
    /// The lattice of the ground is not complete.
    #[error("the ground has {found} heights, its lattice needs {needed}")]
    Lattice {
        /// How many there are.
        found: usize,
        /// How many there should be.
        needed: usize,
    },
    /// The lattice has no size, or a height is not a number.
    #[error("the ground is not a surface")]
    NotASurface,
    /// The rows of the map of free places are not all as long as they say.
    #[error("the map of free places is not a rectangle")]
    FreePlaces,
}

/// The bare ground: heights on a lattice, and the quays that lie lower.
#[derive(Debug, Clone)]
pub struct Terrain {
    origin: Vec2,
    step: f32,
    columns: usize,
    rows: usize,
    heights: Vec<f32>,
    quays: Vec<Quay>,
    /// Where the quays are: they are few, and asked for all the time.
    quay_grid: Option<Grid>,
}

/// A stretch of ground lower than the lattice: triangles of (east, north, height).
#[derive(Debug, Clone)]
struct Quay {
    area: Area,
    triangles: Vec<[(Vec2, f32); 3]>,
}

impl Terrain {
    /// The ground from its lattice, row by row from the south-west corner.
    pub fn new(
        origin: Vec2,
        step: f32,
        columns: usize,
        rows: usize,
        heights: Vec<f32>,
    ) -> Result<Self, WalkableError> {
        let needed = columns * rows;
        if heights.len() != needed {
            return Err(WalkableError::Lattice {
                found: heights.len(),
                needed,
            });
        }
        let finite =
            origin.is_finite() && step.is_finite() && heights.iter().all(|h| h.is_finite());
        if needed == 0 || step <= 0.0 || !finite {
            return Err(WalkableError::NotASurface);
        }
        Ok(Self {
            origin,
            step,
            columns,
            rows,
            heights,
            quays: Vec::new(),
            quay_grid: None,
        })
    }

    /// The same with lower stretches along the water; where two overlap the
    /// first counts. What is not a surface is left out.
    #[must_use]
    pub fn with_quays(mut self, quays: Vec<Vec<[(Vec2, f32); 3]>>) -> Self {
        self.quays = quays
            .into_iter()
            .filter_map(|triangles| {
                let points = triangles.iter().flatten().map(|(at, _)| *at);
                Area::around(points).map(|area| Quay { area, triangles })
            })
            .collect();
        let areas: Vec<Area> = self.quays.iter().map(|quay| quay.area).collect();
        self.quay_grid = (!areas.is_empty()).then(|| Grid::new(&areas, QUAY_CELL));
        self
    }

    /// The height of the ground at a point, in metres above the sea.
    pub fn height_at(&self, at: Vec2) -> f32 {
        let quay = |quay: &Quay| {
            quay.area
                .contains(at)
                .then(|| {
                    quay.triangles
                        .iter()
                        .find_map(|triangle| height_in(triangle, at))
                })
                .flatten()
        };
        // In the order of the map: where two overlap the first counts.
        let here = Area { min: at, max: at };
        let near = self.quay_grid.iter().flat_map(|grid| grid.near(here));
        near.map(|index| &self.quays[index])
            .find_map(quay)
            .unwrap_or_else(|| self.lattice_at(at))
    }

    fn lattice_at(&self, at: Vec2) -> f32 {
        // Beyond the edge the ground goes on as it is at the edge.
        let last = Vec2::new((self.columns - 1) as f32, (self.rows - 1) as f32);
        let place = ((at - self.origin) / self.step).clamp(Vec2::ZERO, last);
        let column = (place.x as usize).min(self.columns.saturating_sub(2));
        let row = (place.y as usize).min(self.rows.saturating_sub(2));
        let part = place - Vec2::new(column as f32, row as f32);
        let height = |east: usize, north: usize| {
            let column = (column + east).min(self.columns - 1);
            let row = (row + north).min(self.rows - 1);
            self.heights[row * self.columns + column]
        };
        // Each cell is cut from its south-east to its north-west corner.
        if part.x + part.y <= 1.0 {
            let corner = height(0, 0);
            corner + (height(1, 0) - corner) * part.x + (height(0, 1) - corner) * part.y
        } else {
            let corner = height(1, 1);
            corner
                + (height(0, 1) - corner) * (1.0 - part.x)
                + (height(1, 0) - corner) * (1.0 - part.y)
        }
    }
}

/// The height of a triangle above a point of the plan, if it is above it.
fn height_in(triangle: &[(Vec2, f32); 3], at: Vec2) -> Option<f32> {
    let [(a, ha), (b, hb), (c, hc)] = *triangle;
    let whole = (b - a).perp_dot(c - a);
    if whole.abs() < 1e-9 {
        return None;
    }
    let beta = (at - a).perp_dot(c - a) / whole;
    let gamma = (b - a).perp_dot(at - a) / whole;
    let inside = beta >= -1e-5 && gamma >= -1e-5 && beta + gamma <= 1.0 + 1e-5;
    inside.then_some(ha + (hb - ha) * beta + (hc - ha) * gamma)
}

/// A level surface above the ground: a step, a landing, the floor of a portico.
#[derive(Debug, Clone, PartialEq)]
pub struct Floor {
    outline: Vec<Vec2>,
    level: f32,
    matter: Matter,
}

impl Floor {
    /// A floor; `None` when the outline encloses nothing or a number is not one.
    pub fn new(outline: Vec<Vec2>, level: f32, matter: Matter) -> Option<Self> {
        let sound = outline.len() >= 3
            && level.is_finite()
            && outline.iter().all(|corner| corner.is_finite());
        sound.then_some(Self {
            outline,
            level,
            matter,
        })
    }

    /// Whether a point is on it: the even-odd rule.
    fn holds(&self, point: Vec2) -> bool {
        let mut inside = false;
        let mut previous = self.outline[self.outline.len() - 1];
        for corner in &self.outline {
            if (corner.y > point.y) != (previous.y > point.y) {
                let along = (point.y - corner.y) / (previous.y - corner.y);
                if point.x < corner.x + (previous.x - corner.x) * along {
                    inside = !inside;
                }
            }
            previous = *corner;
        }
        inside
    }
}

/// Which sides of an obstacle one can stand on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sides {
    /// Only the side its normal looks to: the outline of a building.
    One,
    /// Both: a wall, a parapet.
    Both,
}

/// What of a body an obstacle stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Against {
    /// The whole body.
    Body,
    /// The feet: the side of a floor too high to step on.
    Feet,
    /// Nothing: leaves, that give way to whoever goes through.
    Nothing,
}

/// Where the heights of an obstacle are measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Datum {
    /// The ground under whoever comes against it.
    Ground,
    /// The sea.
    Sea,
}

/// An upright stretch one does not walk through.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obstacle {
    /// One end.
    pub a: Vec2,
    /// The other.
    pub b: Vec2,
    /// Unit normal towards the side one can stand on.
    pub normal: Vec2,
    /// Where it begins: one passes under. −∞: from the ground.
    pub foot: f32,
    /// Where it ends: one passes over. +∞: never.
    pub top: f32,
    /// Which sides one can stand on.
    pub sides: Sides,
    /// What of a body it stops.
    pub against: Against,
    /// Where its heights are measured from.
    pub datum: Datum,
}

impl Obstacle {
    fn is_sound(&self) -> bool {
        self.a.is_finite()
            && self.b.is_finite()
            && self.normal.is_finite()
            && self.normal.length_squared() > 0.5
            && self.foot < self.top
    }

    pub(crate) fn stops(&self, stature: Stature, ground: f32) -> bool {
        let feet = match self.datum {
            Datum::Ground => stature.feet - ground,
            Datum::Sea => stature.feet,
        };
        self.against != Against::Nothing
            && feet + STEP_RISE < self.top
            && self.foot < feet + stature.tall
    }

    /// Where a round thing goes to be free of it; `None` if it already is.
    /// `rescue`: how far behind a one-sided one it is still put in front.
    pub(crate) fn free_of(&self, at: Vec2, radius: f32, rescue: f32) -> Option<Vec2> {
        let radius = match self.against {
            Against::Body | Against::Nothing => radius,
            Against::Feet => radius.min(TOE),
        };
        let nearest = closest_on_segment(at, self.a, self.b);
        let gap = at - nearest;
        let side = (at - self.a).dot(self.normal);
        let beside =
            nearest.distance_squared(self.a) > 1e-8 && nearest.distance_squared(self.b) > 1e-8;
        if self.sides == Sides::One && beside {
            // Too close in front of the wall, or just behind it.
            let caught = side < radius && side > -rescue;
            return caught.then(|| at + self.normal * (radius - side));
        }
        let distance = gap.length();
        (distance < radius).then(|| {
            let away = if distance > 1e-5 {
                gap / distance
            } else if side >= 0.0 {
                self.normal
            } else {
                -self.normal
            };
            at + away * (radius - distance)
        })
    }
}

/// An upright stretch as it stands in the world: for who is not a body that
/// walks, and goes against it in its own way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wall {
    /// One end.
    pub a: Vec2,
    /// The other.
    pub b: Vec2,
    /// Unit normal towards the side one can stand on.
    pub normal: Vec2,
    /// Which sides one can stand on.
    pub sides: Sides,
    /// Where it begins above the sea; −∞ from the ground.
    pub foot: f32,
    /// Where it ends above the sea; +∞ never.
    pub top: f32,
    /// The lowest ground along it.
    pub ground: f32,
}

/// How much room a body takes: its radius, where its feet are above the
/// sea, and how tall it stands now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stature {
    /// Half its width, in metres.
    pub radius: f32,
    /// Height of the feet above the sea.
    pub feet: f32,
    /// From the feet to the top of the head.
    pub tall: f32,
}

/// The squares where somebody can be put down.
#[derive(Debug, Clone)]
pub struct FreePlaces {
    origin: Vec2,
    side: f32,
    columns: usize,
    cells: Vec<bool>,
}

impl FreePlaces {
    /// From rows of squares, south to north, each from west to east.
    pub fn new(origin: Vec2, side: f32, rows: &[Vec<bool>]) -> Result<Self, WalkableError> {
        let columns = rows.first().map_or(0, Vec::len);
        let sound = columns > 0 && side > 0.0 && origin.is_finite();
        if !sound || rows.iter().any(|row| row.len() != columns) {
            return Err(WalkableError::FreePlaces);
        }
        Ok(Self {
            origin,
            side,
            columns,
            cells: rows.concat(),
        })
    }

    fn index_at(&self, at: Vec2) -> Option<usize> {
        let place = (at - self.origin) / self.side;
        let inside = place.x >= 0.0 && place.y >= 0.0 && place.x < self.columns as f32;
        inside.then(|| place.y as usize * self.columns + place.x as usize)
    }

    /// The corners of what the map covers: south-west and north-east.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        let rows = self.cells.len() / self.columns.max(1);
        let size = Vec2::new(self.columns as f32, rows as f32) * self.side;
        (self.origin, self.origin + size)
    }

    /// Whether the square around a point is free.
    pub fn holds(&self, at: Vec2) -> bool {
        self.index_at(at)
            .and_then(|index| self.cells.get(index))
            .copied()
            .unwrap_or(false)
    }

    /// The middles of the free squares within some metres of a point.
    pub fn near(&self, centre: Vec2, within: f32) -> impl Iterator<Item = Vec2> + '_ {
        let low = ((centre - within - self.origin) / self.side).max(Vec2::ZERO);
        let high = ((centre + within - self.origin) / self.side).max(Vec2::ZERO);
        let columns = low.x as usize..=(high.x as usize).min(self.columns - 1);
        (low.y as usize..=high.y as usize)
            .flat_map(move |row| columns.clone().map(move |column| (row, column)))
            .filter(|(row, column)| {
                self.cells
                    .get(row * self.columns + column)
                    .copied()
                    .unwrap_or(false)
            })
            .map(|(row, column)| {
                self.origin + (Vec2::new(column as f32, row as f32) + 0.5) * self.side
            })
            .filter(move |at| at.distance(centre) <= within)
    }
}

/// What carries the feet somewhere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Support {
    /// The bare ground.
    Ground {
        /// Metres above the sea.
        height: f32,
    },
    /// A floor.
    Floor {
        /// Metres above the sea.
        height: f32,
        /// What it is made of.
        matter: Matter,
    },
}

impl Support {
    /// Metres above the sea.
    pub fn height(self) -> f32 {
        match self {
            Self::Ground { height } | Self::Floor { height, .. } => height,
        }
    }
}

/// See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Walkable {
    terrain: Terrain,
    floors: Vec<Floor>,
    floor_grid: Grid,
    obstacles: Vec<Obstacle>,
    obstacle_grid: Grid,
    free: FreePlaces,
    /// How far behind a one-sided obstacle a body is still put back in front.
    rescue: f32,
}

impl Walkable {
    /// Puts the pieces together. Obstacles that are not one are left out.
    pub fn new(
        terrain: Terrain,
        floors: Vec<Floor>,
        mut obstacles: Vec<Obstacle>,
        free: FreePlaces,
        rescue: f32,
    ) -> Self {
        obstacles.retain(Obstacle::is_sound);
        let nowhere = Area {
            min: Vec2::ZERO,
            max: Vec2::ZERO,
        };
        let areas: Vec<Area> = floors
            .iter()
            .map(|floor| Area::around(floor.outline.iter().copied()).unwrap_or(nowhere))
            .collect();
        let stretches: Vec<Area> = obstacles
            .iter()
            .map(|one| Area {
                min: one.a.min(one.b),
                max: one.a.max(one.b),
            })
            .collect();
        Self {
            floor_grid: Grid::new(&areas, CELL),
            obstacle_grid: Grid::new(&stretches, CELL),
            rescue: if rescue.is_finite() {
                rescue.clamp(0.0, 1.0)
            } else {
                0.0
            },
            terrain,
            floors,
            obstacles,
            free,
        }
    }

    /// The bare ground.
    pub fn terrain(&self) -> &Terrain {
        &self.terrain
    }

    /// The squares where somebody can be put down.
    pub fn free_places(&self) -> &FreePlaces {
        &self.free
    }

    /// How far behind a one-sided obstacle a body is still put in front.
    pub(crate) fn rescue(&self) -> f32 {
        self.rescue
    }

    /// What carries feet that are at this height: the highest surface not
    /// more than a step above them.
    pub fn support(&self, at: Vec2, feet: f32) -> Support {
        let ground = Support::Ground {
            height: self.terrain.height_at(at),
        };
        self.floor_grid
            .near(Area { min: at, max: at })
            .map(|index| &self.floors[index])
            .filter(|floor| floor.level <= feet + STEP_RISE && floor.holds(at))
            .fold(ground, |best, floor| {
                if floor.level > best.height() {
                    Support::Floor {
                        height: floor.level,
                        matter: floor.matter,
                    }
                } else {
                    best
                }
            })
    }

    /// Every surface there is at a point: the ground, then its floors.
    pub fn supports(&self, at: Vec2) -> impl Iterator<Item = f32> + '_ {
        let floors = self.floor_grid.near(Area { min: at, max: at });
        let floors = floors
            .map(|index| &self.floors[index])
            .filter(move |floor| floor.holds(at))
            .map(|floor| floor.level);
        core::iter::once(self.terrain.height_at(at)).chain(floors)
    }

    /// The highest surface at a point, whatever the height.
    pub fn top_support(&self, at: Vec2) -> Support {
        self.support(at, f32::MAX)
    }

    /// The nearest place to `at` where a body does not touch what stops it.
    pub fn push_out(&self, mut at: Vec2, body: Stature) -> Vec2 {
        let ground = self.terrain.height_at(at);
        for _ in 0..4 {
            let mut moved = false;
            let near = Area::square(at, body.radius + self.rescue);
            for index in self.obstacle_grid.near(near) {
                let obstacle = &self.obstacles[index];
                if obstacle.stops(body, ground)
                    && let Some(freed) = obstacle.free_of(at, body.radius, self.rescue)
                {
                    at = freed;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        at
    }

    /// Everything that pushes a round thing away, each on its own: for what
    /// is not a body and must know where it is hit.
    pub fn pushes(&self, at: Vec2, thing: Stature, mut tell: impl FnMut(Vec2)) {
        let ground = self.terrain.height_at(at);
        let near = Area::square(at, thing.radius + self.rescue);
        for index in self.obstacle_grid.near(near) {
            let obstacle = &self.obstacles[index];
            if obstacle.stops(thing, ground)
                && let Some(freed) = obstacle.free_of(at, thing.radius, self.rescue)
            {
                tell(freed - at);
            }
        }
    }

    /// What stands upright in an area, always in the same order; not what
    /// gives way.
    pub fn walls(&self, area: Area) -> impl Iterator<Item = Wall> + '_ {
        let touches = move |one: &Obstacle| {
            let (low, high) = (one.a.min(one.b), one.a.max(one.b));
            low.cmple(area.max).all() && high.cmpge(area.min).all()
        };
        // A long one is in many cells: told once.
        let mut near: Vec<usize> = self.obstacle_grid.near(area).collect();
        near.sort_unstable();
        near.dedup();
        near.into_iter()
            .map(|index| &self.obstacles[index])
            .filter(move |one| one.against != Against::Nothing && touches(one))
            .map(|one| {
                let ground = self.terrain.height_at(one.a);
                let ground = ground.min(self.terrain.height_at(one.b));
                let from = match one.datum {
                    Datum::Ground => ground,
                    Datum::Sea => 0.0,
                };
                Wall {
                    a: one.a,
                    b: one.b,
                    normal: one.normal,
                    sides: one.sides,
                    foot: one.foot + from,
                    top: one.top + from,
                    ground,
                }
            })
    }

    /// Whether a thing here brushes against a hedge.
    pub fn is_in_leaves(&self, at: Vec2, thing: Stature) -> bool {
        let ground = self.terrain.height_at(at);
        self.obstacle_grid
            .near(Area::square(at, thing.radius))
            .any(|index| {
                let one = &self.obstacles[index];
                one.against == Against::Nothing
                    && thing.feet - ground < one.top
                    && closest_on_segment(at, one.a, one.b).distance(at) < thing.radius
            })
    }

    /// Whether a body can be here without touching anything.
    pub fn has_room(&self, at: Vec2, body: Stature) -> bool {
        self.push_out(at, body).distance_squared(at) < 1e-6
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    const BODY: Stature = Stature {
        radius: 0.32,
        feet: 0.0,
        tall: 1.8,
    };

    #[test]
    fn the_ground_is_cut_from_south_east_to_north_west() {
        // Only the north-east corner is high: the south-west half is flat.
        let ground =
            Terrain::new(Vec2::ZERO, 10.0, 2, 2, vec![0.0, 0.0, 0.0, 4.0]).expect("ground");
        assert_eq!(ground.height_at(Vec2::new(3.0, 3.0)), 0.0);
        assert_eq!(ground.height_at(Vec2::new(5.0, 5.0)), 0.0);
        assert!((ground.height_at(Vec2::new(7.5, 7.5)) - 2.0).abs() < 1e-5);
        assert_eq!(ground.height_at(Vec2::new(99.0, 99.0)), 4.0);
        assert_eq!(ground.height_at(Vec2::new(-9.0, 0.0)), 0.0);
    }

    #[test]
    fn one_goes_through_a_hedge_and_not_through_a_fence() {
        let yard = fixtures::yard();
        assert!(yard.has_room(fixtures::HEDGE_AT, BODY));
        assert!(yard.is_in_leaves(fixtures::HEDGE_AT, BODY));
        assert!(!yard.has_room(fixtures::FENCE_AT, BODY));
        assert!(!yard.is_in_leaves(fixtures::FENCE_AT, BODY));
    }

    #[test]
    fn a_quay_is_lower_than_the_lattice() {
        let quay = vec![[
            (Vec2::new(1.0, 1.0), -3.0),
            (Vec2::new(5.0, 1.0), -3.0),
            (Vec2::new(1.0, 5.0), -3.0),
        ]];
        let ground = Terrain::new(Vec2::ZERO, 10.0, 2, 2, vec![1.0; 4])
            .expect("ground")
            .with_quays(vec![quay]);
        assert_eq!(ground.height_at(Vec2::new(2.0, 2.0)), -3.0);
        assert_eq!(ground.height_at(Vec2::new(4.5, 4.5)), 1.0);
    }

    #[test]
    fn a_broken_ground_is_refused() {
        let ground = |heights| Terrain::new(Vec2::ZERO, 10.0, 2, 2, heights).err();
        assert_eq!(
            ground(vec![0.0; 3]),
            Some(WalkableError::Lattice {
                found: 3,
                needed: 4
            })
        );
        assert_eq!(ground(vec![f32::NAN; 4]), Some(WalkableError::NotASurface));
    }

    #[test]
    fn one_stands_on_the_highest_floor_a_step_reaches() {
        let yard = fixtures::yard();
        let steps = fixtures::STEPS_AT;
        assert_eq!(yard.support(steps, 0.0).height(), 0.25);
        assert_eq!(yard.support(steps + Vec2::X, 0.0).height(), 0.0);
        assert_eq!(yard.support(steps + Vec2::X, 0.25).height(), 0.5);
        assert_eq!(yard.top_support(steps + Vec2::X).height(), 0.5);
    }

    #[test]
    fn a_wall_pushes_out_an_arch_lets_through_and_a_low_wall_is_jumped() {
        let yard = fixtures::yard();
        // The house: one side only.
        let out = yard.push_out(Vec2::new(9.9, 0.0), BODY);
        assert!((out.x - (10.0 - BODY.radius)).abs() < 1e-4, "{out}");
        // Under the lintel, but not for somebody three metres tall.
        let arch = fixtures::ARCH_AT;
        assert!(yard.has_room(arch, BODY));
        assert!(!yard.has_room(arch, Stature { tall: 3.0, ..BODY }));
        // The parapet stops who walks, not who is above it.
        let parapet = fixtures::PARAPET_AT;
        assert!(!yard.has_room(parapet, BODY));
        assert!(yard.has_room(parapet, Stature { feet: 0.8, ..BODY }));
    }

    #[test]
    fn walls_are_told_as_they_stand_in_the_world() {
        let yard = fixtures::yard();
        let around = |at: Vec2| yard.walls(Area::square(at, 1.0)).collect::<Vec<_>>();
        let fence = around(fixtures::FENCE_AT);
        assert_eq!((fence.len(), fence[0].top, fence[0].ground), (1, 2.5, 0.0));
        assert_eq!(around(fixtures::ARCH_AT)[0].foot, 2.4);
        assert_eq!(around(fixtures::HEDGE_AT), [], "a hedge gives way");
        assert_eq!(around(Vec2::new(4.0, 0.0)), []);
    }

    #[test]
    fn free_places_are_squares() {
        let free =
            FreePlaces::new(Vec2::ZERO, 2.0, &[vec![true, false], vec![true, true]]).expect("free");
        assert!(free.holds(Vec2::new(1.0, 1.0)) && !free.holds(Vec2::new(3.0, 1.0)));
        assert!(!free.holds(Vec2::new(-1.0, 1.0)) && !free.holds(Vec2::new(1.0, 99.0)));
        assert_eq!(free.near(Vec2::new(2.0, 2.0), 50.0).count(), 3);
        assert_eq!(
            free.near(Vec2::new(1.0, 1.0), 0.5).collect::<Vec<_>>(),
            [Vec2::ONE]
        );
        assert!(FreePlaces::new(Vec2::ZERO, 2.0, &[vec![true], vec![]]).is_err());
    }
}
