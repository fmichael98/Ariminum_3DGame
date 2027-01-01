//! Where one can go on foot, for who has no eyes on a screen.
//!
//! A lattice of points one metre apart over the whole city, walked with the
//! same rules a body obeys (a step at a time, with room for the shoulders).
//! It is walked by [`Tile`]s, only those around where somebody plays, and a
//! few more as they go on. What a tile holds depends on the map alone: it is
//! the same whenever, and in whatever order, it is walked. What is not
//! reached from the first point is not there: nobody is sent, or born, in a
//! courtyard without a door.

use alloc::collections::{BTreeMap, BinaryHeap};
use core::cmp::Reverse;

use glam::{Vec2, Vec3};

use crate::body::{RADIUS, TALL};
use crate::math::to_world;
use crate::rng::DetRng;
use crate::walkable::{STEP_RISE, Stature};
use crate::world::World;

/// Metres between two points.
const PACE: f32 = 1.0;
/// Points a side of a tile.
const SIDE: usize = 16;
/// How far around who plays a city is walked, in metres.
pub const WINDOW: f32 = 150.0;
/// A stride between two points is tried in so many parts.
const PARTS: usize = 4;
/// A little more than the shoulders, not to scrape along the walls.
const SHOULDERS: f32 = RADIUS + 0.06;
/// A floor this high above the feet cuts a body in two.
const BELLY: f32 = 1.3;
/// The eight ways out of a point; the opposite of `n` is `(n + 4) % 8`.
const WAYS: [(i32, i32); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];
/// What a stride costs, straight and across, and more along a wall.
const STRAIGHT: u32 = 10;
const ACROSS: u32 = 14;
const NARROW: u32 = 6;
/// How many triangles around a tile make it as long to walk as a step of the
/// game can bear.
const THINGS: usize = 400;
/// A way that takes more looking than this is not worth walking.
const MOST_LOOKED: u32 = 12_000;
/// Floors one over another at a point, at most: a bridge and what is under.
const LEVELS: usize = 4;
/// Bits for the column and for the row of a point.
const BITS: u32 = 14;
const MASK: u32 = (1 << BITS) - 1;

/// A point of the lattice, on one of the floors that are there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Spot(u32);

impl Spot {
    fn new(column: usize, row: usize, level: usize) -> Self {
        Self((level as u32) << (2 * BITS) | (row as u32) << BITS | column as u32)
    }

    fn column(self) -> usize {
        (self.0 & MASK) as usize
    }

    fn row(self) -> usize {
        (self.0 >> BITS & MASK) as usize
    }

    fn level(self) -> usize {
        (self.0 >> (2 * BITS)) as usize
    }
}

/// How high one stands at a point, and where one goes from there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stand {
    height: f32,
    /// Which ways are open, a bit each.
    open: u8,
    /// On which floor each of them arrives, two bits each.
    into: u16,
}

/// The heights one can stand at somewhere, from the lowest.
#[derive(Debug, Clone, Copy, Default)]
struct Heights {
    all: [f32; LEVELS],
    count: usize,
}

impl Heights {
    fn at(world: &World, at: Vec2) -> Self {
        let mut found = Self::default();
        if !is_open(world, at) {
            return found;
        }
        let walkable = world.walkable();
        for height in walkable.supports(at) {
            let stands = walkable.support(at, height).height() == height
                && !is_cut(world, at, height)
                && has_room(world, at, height);
            let known = found.iter().any(|one| one == height);
            if stands && !known && found.count < LEVELS {
                found.all[found.count] = height;
                found.count += 1;
            }
        }
        found.all[..found.count].sort_by(f32::total_cmp);
        found
    }

    fn iter(&self) -> impl Iterator<Item = f32> {
        self.all.into_iter().take(self.count)
    }
}

/// A square of the lattice. It depends on the map, and on nothing else.
#[derive(Debug, Clone, PartialEq)]
struct Tile {
    /// Where the floors of each point begin in `stands` (one more at the end).
    starts: Vec<u16>,
    stands: Vec<Stand>,
    /// Which of them one gets to.
    reached: Vec<bool>,
}

impl Tile {
    /// Walks it all, from its south-west corner.
    fn walked(world: &World, corner: Vec2) -> Self {
        let mut walking = Walking::new(corner);
        walking.go_on(world, SIDE * SIDE);
        walking.tile
    }

    fn range(&self, point: usize) -> core::ops::Range<usize> {
        usize::from(self.starts[point])..usize::from(self.starts[point + 1])
    }

    fn index(&self, spot: Spot) -> Option<usize> {
        let range = self.range(spot.row() % SIDE * SIDE + spot.column() % SIDE);
        let index = range.start + spot.level();
        (index < range.end).then_some(index)
    }
}

/// A row more on every side of a tile: where the strides out of it arrive.
const WIDE: usize = SIDE + 2;

/// A tile that is being walked, some points at a time.
#[derive(Debug, Clone)]
struct Walking {
    corner: Vec2,
    /// The heights of its points and of those around it, when one has looked.
    heights: Vec<Option<Heights>>,
    /// Has as many points as have been walked.
    tile: Tile,
}

impl Walking {
    fn new(corner: Vec2) -> Self {
        Self {
            corner,
            heights: vec![None; WIDE * WIDE],
            tile: Tile {
                starts: vec![0],
                stands: Vec::new(),
                reached: Vec::new(),
            },
        }
    }

    fn at(&self, (column, row): (usize, usize)) -> Vec2 {
        self.corner + (Vec2::new(column as f32, row as f32) - 1.0) * PACE
    }

    fn heights(&mut self, world: &World, point: (usize, usize)) -> Heights {
        let index = point.1 * WIDE + point.0;
        if let Some(known) = self.heights[index] {
            return known;
        }
        let found = Heights::at(world, self.at(point));
        self.heights[index] = Some(found);
        found
    }

    /// Walks some points more; whether it is done.
    fn go_on(&mut self, world: &World, points: usize) -> bool {
        let first = self.tile.starts.len() - 1;
        let last = (first + points).min(SIDE * SIDE);
        for index in first..last {
            let (column, row) = (index % SIDE + 1, index / SIDE + 1);
            for height in self.heights(world, (column, row)).iter() {
                let mut stand = Stand {
                    height,
                    open: 0,
                    into: 0,
                };
                for (way, (across, up)) in WAYS.iter().enumerate() {
                    let there = (
                        (column as i32 + across) as usize,
                        (row as i32 + up) as usize,
                    );
                    let arrives = self.heights(world, there);
                    if arrives.count == 0 {
                        continue;
                    }
                    let reached = walk(world, self.at((column, row)), height, self.at(there));
                    let level =
                        reached.and_then(|reached| arrives.iter().position(|h| h == reached));
                    if let Some(level) = level {
                        stand.open |= 1 << way;
                        stand.into |= (level as u16) << (2 * way);
                    }
                }
                self.tile.stands.push(stand);
                self.tile.reached.push(false);
            }
            let stands = self.tile.stands.len();
            self.tile.starts.push(stands as u16);
        }
        last == SIDE * SIDE
    }

    /// How many points can be walked in a step without anybody noticing:
    /// fewer where there is much to bump into.
    fn in_a_step(&self, world: &World) -> usize {
        let side = SIDE as f32 * PACE;
        let (low, high) = (self.corner - PACE, self.corner + side);
        let ground = world.walkable().terrain().height_at((low + high) / 2.0);
        let mut things = 0;
        world.solid().touching(
            Vec3::new(low.x, ground - 3.0, -high.y),
            Vec3::new(high.x, ground + 9.0, -low.y),
            |_, _| things += 1,
        );
        (SIDE * SIDE * THINGS / (things + 1)).clamp(8, SIDE * SIDE)
    }
}

/// See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Footpaths {
    corner: Vec2,
    /// Points from west to east, and from south to north.
    points: (usize, usize),
    /// Tiles from west to east; the tiles row by row, those that are walked.
    columns: usize,
    tiles: Vec<Option<Box<Tile>>>,
    /// Nobody goes farther than this from there.
    fence: Option<(Vec2, f32)>,
    /// The points one gets to.
    spots: Vec<Spot>,
    /// The points one would get to in tiles not walked yet, by tile.
    waiting: BTreeMap<usize, Vec<Spot>>,
    /// A tile that is being walked while one plays, and how many points of
    /// it in a step.
    now: Option<(usize, usize, Walking)>,
}

impl Footpaths {
    /// Walks everywhere within `reach` metres of a point, and never farther.
    pub fn around(world: &World, middle: Vec2, reach: f32) -> Self {
        let start = world.free_near(middle, RADIUS, TALL);
        let mut paths = Self::from(world, start, Some((start, reach)));
        while paths.bring_nearest(world, start, f32::INFINITY) {}
        paths
    }

    /// Begins to walk the city from a point: what is near is there at once,
    /// the rest comes as one goes on ([`follow`](Self::follow)).
    pub fn open(world: &World, from: Vec2) -> Self {
        let start = world.free_near(from, RADIUS, TALL);
        let mut paths = Self::from(world, start, None);
        while paths.bring_nearest(world, start, WINDOW) {}
        paths
    }

    /// Walks the whole city at once. Slow, and nobody needs it to play: it is
    /// what walking it little by little is checked against.
    pub fn everywhere(world: &World, from: Vec2) -> Self {
        let start = world.free_near(from, RADIUS, TALL);
        let mut paths = Self::from(world, start, None);
        while let Some(tile) = paths.waiting.keys().next().copied() {
            paths.bring(world, tile);
        }
        paths
    }

    /// Whether one gets to so many points around a place: as soon as it is
    /// known.
    pub fn has_so_many(world: &World, middle: Vec2, reach: f32, many: usize) -> bool {
        let start = world.free_near(middle, RADIUS, TALL);
        let mut paths = Self::from(world, start, Some((start, reach)));
        while paths.spots.len() < many {
            if !paths.bring_nearest(world, start, f32::INFINITY) {
                return false;
            }
        }
        true
    }

    /// Walks a little more of the city, if who plays is getting to its edge:
    /// at most a tile, and a part of one where it is long to walk.
    pub fn follow(&mut self, world: &World, at: Vec2, feet: f32) {
        if self.fence.is_some() {
            return;
        }
        if self.now.is_none() {
            self.now = self.nearest_waiting(at, WINDOW).map(|tile| {
                let walking = Walking::new(self.corner_of(tile));
                (tile, walking.in_a_step(world), walking)
            });
        }
        if let Some((tile, points, mut walking)) = self.now.take() {
            if walking.go_on(world, points) {
                // Somebody may have been faster, and already gone into it.
                self.tiles[tile].get_or_insert_with(|| Box::new(walking.tile));
                self.enter(tile);
            } else {
                self.now = Some((tile, points, walking));
            }
            return;
        }
        // Who has flown over the houses begins again from where they are.
        if self.near(at).is_none() {
            self.start_at(world, at, feet);
        }
    }

    fn from(world: &World, start: Vec2, fence: Option<(Vec2, f32)>) -> Self {
        let (low, high) = world.walkable().free_places().bounds();
        let size = ((high - low) / PACE).ceil();
        let most = 1 << BITS;
        let points = (
            (size.x as usize + 1).min(most),
            (size.y as usize + 1).min(most),
        );
        let (columns, rows) = (points.0.div_ceil(SIDE), points.1.div_ceil(SIDE));
        let mut paths = Self {
            corner: low,
            points,
            columns,
            tiles: vec![None; columns * rows],
            fence,
            spots: Vec::new(),
            waiting: BTreeMap::new(),
            now: None,
        };
        let feet = world.walkable().top_support(start).height();
        paths.start_at(world, start, feet);
        paths
    }

    /// One gets to the point nearest to a place, and to all that follows from
    /// there; `false` if nobody can stand near it.
    fn start_at(&mut self, world: &World, at: Vec2, feet: f32) -> bool {
        let Some((column, row)) = self.point_at(at) else {
            return false;
        };
        let around = (-1..=1).flat_map(|up| (-1..=1).map(move |across| (across, up)));
        let mut around: Vec<(i32, i32)> = around.collect();
        around.sort_by_key(|(across, up)| across.abs() + up.abs());
        for off in around {
            let Some((column, row)) = self.moved((column, row), off) else {
                continue;
            };
            let tile = row / SIDE * self.columns + column / SIDE;
            if self.tiles[tile].is_none() {
                self.bring(world, tile);
            }
            if let Some(spot) = self.level_near((column, row), feet) {
                self.flood(vec![spot]);
                return true;
            }
        }
        false
    }

    fn moved(
        &self,
        (column, row): (usize, usize),
        (across, up): (i32, i32),
    ) -> Option<(usize, usize)> {
        let (column, row) = (column as i32 + across, row as i32 + up);
        let inside =
            (0..self.points.0 as i32).contains(&column) && (0..self.points.1 as i32).contains(&row);
        inside.then_some((column as usize, row as usize))
    }

    fn point_at(&self, at: Vec2) -> Option<(usize, usize)> {
        let place = ((at - self.corner) / PACE).round();
        let inside = place.x >= 0.0
            && place.y >= 0.0
            && place.x < self.points.0 as f32
            && place.y < self.points.1 as f32;
        inside.then_some((place.x as usize, place.y as usize))
    }

    fn tile_of(&self, spot: Spot) -> usize {
        spot.row() / SIDE * self.columns + spot.column() / SIDE
    }

    fn corner_of(&self, tile: usize) -> Vec2 {
        let (column, row) = (tile % self.columns * SIDE, tile / self.columns * SIDE);
        self.corner + Vec2::new(column as f32, row as f32) * PACE
    }

    /// The nearest of the tiles that wait, within some metres of a point.
    fn nearest_waiting(&self, at: Vec2, within: f32) -> Option<usize> {
        let far = |tile: usize| {
            let middle = self.corner_of(tile) + SIDE as f32 * PACE / 2.0;
            middle.distance(at)
        };
        self.waiting
            .keys()
            .map(|tile| (far(*tile), *tile))
            .min_by(|one, other| one.0.total_cmp(&other.0).then(one.1.cmp(&other.1)))
            .filter(|(far, _)| *far <= within)
            .map(|(_, tile)| tile)
    }

    /// Walks it; `false` when there is none.
    fn bring_nearest(&mut self, world: &World, at: Vec2, within: f32) -> bool {
        let nearest = self.nearest_waiting(at, within);
        if let Some(tile) = nearest {
            self.bring(world, tile);
        }
        nearest.is_some()
    }

    fn bring(&mut self, world: &World, tile: usize) {
        if self.tiles[tile].is_none() {
            let walked = Tile::walked(world, self.corner_of(tile));
            self.tiles[tile] = Some(Box::new(walked));
        }
        self.enter(tile);
    }

    /// Goes on into a tile that has been walked, from where one had arrived.
    fn enter(&mut self, tile: usize) {
        let arrived = self.waiting.remove(&tile).unwrap_or_default();
        self.flood(arrived);
    }

    /// From some points, all those one gets to without leaving what is walked.
    fn flood(&mut self, from: Vec<Spot>) {
        let mut next = self.spots.len();
        for spot in from {
            self.reach(spot);
        }
        while let Some(&spot) = self.spots.get(next) {
            next += 1;
            let Some(stand) = self.stand(spot) else {
                continue;
            };
            for way in 0..WAYS.len() {
                if let Some(there) = self.beyond(spot, stand, way)
                    && self.is_inside(there)
                {
                    self.reach(there);
                }
            }
        }
    }

    fn reach(&mut self, spot: Spot) {
        let at = self.tile_of(spot);
        let Some(tile) = &mut self.tiles[at] else {
            let waiting = self.waiting.entry(at).or_default();
            if !waiting.contains(&spot) {
                waiting.push(spot);
            }
            return;
        };
        if let Some(index) = tile.index(spot)
            && !core::mem::replace(&mut tile.reached[index], true)
        {
            self.spots.push(spot);
        }
    }

    fn is_inside(&self, spot: Spot) -> bool {
        self.fence
            .is_none_or(|(middle, reach)| self.at(spot).distance_squared(middle) <= reach * reach)
    }

    fn stand(&self, spot: Spot) -> Option<Stand> {
        let tile = self.tiles.get(self.tile_of(spot))?.as_ref()?;
        tile.stands.get(tile.index(spot)?).copied()
    }

    fn is_reached(&self, spot: Spot) -> bool {
        let tile = self.tiles.get(self.tile_of(spot)).and_then(Option::as_ref);
        tile.is_some_and(|tile| tile.index(spot).is_some_and(|index| tile.reached[index]))
    }

    /// Every point one gets to, of what has been walked.
    pub fn spots(&self) -> &[Spot] {
        &self.spots
    }

    /// Where a point is, on the plan.
    pub fn at(&self, spot: Spot) -> Vec2 {
        self.corner + Vec2::new(spot.column() as f32, spot.row() as f32) * PACE
    }

    /// How high the feet are there.
    pub fn height(&self, spot: Spot) -> f32 {
        self.stand(spot).map_or(f32::NAN, |stand| stand.height)
    }

    /// The point in the world at a height above the feet.
    pub fn above(&self, spot: Spot, up: f32) -> Vec3 {
        to_world(self.at(spot), self.height(spot) + up)
    }

    fn beyond(&self, spot: Spot, stand: Stand, way: usize) -> Option<Spot> {
        if stand.open & (1 << way) == 0 {
            return None;
        }
        let level = stand.into >> (2 * way) & 3;
        let (column, row) = self.moved((spot.column(), spot.row()), WAYS[way])?;
        Some(Spot::new(column, row, usize::from(level)))
    }

    /// Where one goes from a point, of what one gets to.
    fn ways(&self, spot: Spot) -> impl Iterator<Item = (usize, Spot)> + '_ {
        let stand = self.stand(spot);
        (0..WAYS.len()).filter_map(move |way| {
            let there = self.beyond(spot, stand?, way)?;
            self.is_reached(there).then_some((way, there))
        })
    }

    /// Of the floors at a point, the one nearest to some feet, if it is walked.
    fn level_near(&self, (column, row): (usize, usize), feet: f32) -> Option<Spot> {
        let gap = |spot: &Spot| (self.height(*spot) - feet).abs();
        (0..LEVELS)
            .map(|level| Spot::new(column, row, level))
            .filter(|spot| self.stand(*spot).is_some())
            .min_by(|one, other| gap(one).total_cmp(&gap(other)))
    }

    /// The point one gets to that is nearest to a place, within three metres;
    /// of two floors, the lower.
    pub fn near(&self, at: Vec2) -> Option<Spot> {
        self.nearest(at, |_| 0.0)
    }

    /// The same for somebody whose feet are at this height.
    pub fn standing(&self, at: Vec2, feet: f32) -> Option<Spot> {
        self.nearest(at, |height| {
            let gap = height - feet;
            // Another floor is farther than any point of this one.
            if gap.abs() > 1.5 { 100.0 } else { 0.0 }
        })
    }

    fn nearest(&self, at: Vec2, more: impl Fn(f32) -> f32) -> Option<Spot> {
        let point = self.point_at(at)?;
        let mut best: Option<(f32, Spot)> = None;
        for up in -3..=3 {
            for across in -3..=3 {
                let Some((column, row)) = self.moved(point, (across, up)) else {
                    continue;
                };
                for level in 0..LEVELS {
                    let spot = Spot::new(column, row, level);
                    if !self.is_reached(spot) {
                        continue;
                    }
                    let far = self.at(spot).distance_squared(at) + more(self.height(spot));
                    if best.is_none_or(|(least, _)| far < least) {
                        best = Some((far, spot));
                    }
                }
            }
        }
        best.map(|(_, spot)| spot)
    }

    /// Any point one gets to.
    pub fn any(&self, rng: &mut DetRng) -> Option<Spot> {
        rng.below(self.spots.len()).map(|pick| self.spots[pick])
    }

    /// Whether somebody with the feet at this height goes straight from a
    /// place to another without leaving the lattice.
    pub fn is_straight(&self, from: Vec2, feet: f32, to: Vec2) -> bool {
        let steps = (from.distance(to) / (PACE * 0.5)).ceil().max(1.0);
        let mut last: Option<Spot> = None;
        for step in 0..=steps as u32 {
            let at = from.lerp(to, step as f32 / steps);
            let Some((column, row)) = self.point_at(at) else {
                return false;
            };
            let here = |spot: Spot| (spot.column(), spot.row()) == (column, row);
            last = match last {
                Some(last) if here(last) => Some(last),
                Some(last) => self
                    .ways(last)
                    .map(|(_, next)| next)
                    .find(|next| here(*next)),
                None => self
                    .level_near((column, row), feet)
                    .filter(|spot| self.is_reached(*spot)),
            };
            if last.is_none() {
                return false;
            }
        }
        true
    }

    /// The way from a point to another, both included; `None` if there is
    /// none, or none worth looking for. Always the same for the same two
    /// points.
    pub fn way(&self, from: Spot, to: Spot) -> Option<Vec<Spot>> {
        let guess = |spot: Spot| {
            let gap = (self.at(spot) - self.at(to)).abs() / PACE;
            let (long, short) = (gap.max_element() as u32, gap.min_element() as u32);
            long * STRAIGHT + short * (ACROSS - STRAIGHT)
        };
        // What it costs to get to a point, and from which.
        let mut known = Known::new();
        let mut open = BinaryHeap::new();
        known.set(from, (0, from));
        open.push(Reverse((guess(from), from)));
        let mut looked = 0;
        while let Some(Reverse((promised, spot))) = open.pop() {
            if spot == to {
                let mut way = vec![to];
                let mut last = to;
                while last != from {
                    last = known.get(last)?.1;
                    way.push(last);
                }
                way.reverse();
                return Some(way);
            }
            let spent = known.get(spot).map_or(u32::MAX, |(cost, _)| cost);
            if promised > spent.saturating_add(guess(spot)) {
                continue;
            }
            looked += 1;
            if looked > MOST_LOOKED {
                return None;
            }
            for (way, next) in self.ways(spot) {
                let stride = if way % 2 == 0 { STRAIGHT } else { ACROSS };
                let free = self.stand(next).is_some_and(|stand| stand.open == u8::MAX);
                let total = spent + stride + if free { 0 } else { NARROW };
                if known.get(next).is_none_or(|(cost, _)| total < cost) {
                    known.set(next, (total, spot));
                    open.push(Reverse((total + guess(next), next)));
                }
            }
        }
        None
    }
}

/// What it costs to get to a point, and from which, of the points looked at:
/// a table found by the number of the point, that grows with them.
struct Known {
    slots: Vec<Option<(Spot, u32, Spot)>>,
    count: usize,
}

impl Known {
    fn new() -> Self {
        Self {
            slots: vec![None; 1 << 10],
            count: 0,
        }
    }

    /// The slot of a point, its own or the free one it would take.
    fn slot(slots: &[Option<(Spot, u32, Spot)>], spot: Spot) -> usize {
        let last = slots.len() - 1;
        let mut at = (spot.0.wrapping_mul(0x9E37_79B1) >> 7) as usize & last;
        while slots[at].is_some_and(|(other, ..)| other != spot) {
            at = (at + 1) & last;
        }
        at
    }

    fn get(&self, spot: Spot) -> Option<(u32, Spot)> {
        self.slots[Self::slot(&self.slots, spot)].map(|(_, cost, from)| (cost, from))
    }

    fn set(&mut self, spot: Spot, (cost, from): (u32, Spot)) {
        if self.count * 2 >= self.slots.len() {
            let mut larger = vec![None; self.slots.len() * 4];
            for one in self.slots.iter().flatten() {
                let at = Self::slot(&larger, one.0);
                larger[at] = Some(*one);
            }
            self.slots = larger;
        }
        let at = Self::slot(&self.slots, spot);
        self.count += usize::from(self.slots[at].is_none());
        self.slots[at] = Some((spot, cost, from));
    }
}

/// Whether the map says that somebody can be about here: a square it calls
/// free is not farther than a stride. Not every wall is closed.
fn is_open(world: &World, at: Vec2) -> bool {
    let free = world.walkable().free_places();
    let around = [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y];
    around.into_iter().any(|off| free.holds(at + off * PACE))
}

/// Whether a floor at the height of the belly is there: one would be inside
/// a step.
fn is_cut(world: &World, at: Vec2, feet: f32) -> bool {
    world.walkable().support(at, feet + BELLY).height() > feet + STEP_RISE
}

fn has_room(world: &World, at: Vec2, feet: f32) -> bool {
    let body = Stature {
        radius: SHOULDERS,
        feet,
        tall: TALL,
    };
    world.walkable().has_room(at, body)
}

/// Walks from a point to one near by: how high the feet arrive, or `None`
/// if something is in the way.
fn walk(world: &World, from: Vec2, feet: f32, to: Vec2) -> Option<f32> {
    let mut feet = feet;
    for part in 1..=PARTS {
        let at = from.lerp(to, part as f32 / PARTS as f32);
        let height = world.walkable().support(at, feet).height();
        let climbs = (height - feet).abs() > STEP_RISE;
        if climbs || is_cut(world, at, height) || !has_room(world, at, height) {
            return None;
        }
        feet = height;
    }
    Some(feet)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    #[test]
    fn one_gets_everywhere_but_not_into_the_house() {
        let world = fixtures::world();
        let paths = Footpaths::around(&world, Vec2::ZERO, 25.0);
        assert!(paths.spots().len() > 1_500, "{}", paths.spots().len());
        assert!(paths.near(Vec2::new(5.0, 0.0)).is_some());
        for spot in paths.spots() {
            let at = paths.at(*spot);
            let inside = at.x > 11.5 && at.y.abs() < 6.5;
            assert!(
                !inside && (at.x < 9.7 || at.x > 10.2 || at.y.abs() > 7.9),
                "{at}"
            );
        }
        let step = paths.near(fixtures::STEPS_AT + Vec2::X).expect("a step");
        assert_eq!(paths.height(step), 0.5);
    }

    #[test]
    fn the_whole_yard_is_walked_from_any_point() {
        let world = fixtures::world();
        let whole = Footpaths::everywhere(&world, Vec2::new(-7.3, 4.6));
        let round = Footpaths::around(&world, Vec2::ZERO, 25.0);
        assert!(whole.spots().len() >= round.spots().len());
        let (one, other) = (Vec2::new(-12.0, -12.0), Vec2::new(5.0, 12.0));
        let from = whole.near(one).expect("a spot");
        let to = whole.near(other).expect("another");
        assert!(whole.way(from, to).is_some());
        assert!(whole.at(from).distance(one) < 0.8);
    }

    #[test]
    fn a_way_goes_around_the_parapet_one_stride_at_a_time() {
        let world = fixtures::world();
        let paths = Footpaths::around(&world, Vec2::ZERO, 25.0);
        let below = fixtures::PARAPET_AT - Vec2::new(0.0, 2.0);
        let above = fixtures::PARAPET_AT + Vec2::new(0.0, 2.0);
        assert!(!paths.is_straight(below, 0.0, above));
        assert!(paths.is_straight(below, 0.0, Vec2::ZERO));
        let (from, to) = (
            paths.near(below).expect("one"),
            paths.near(above).expect("two"),
        );
        let way = paths.way(from, to).expect("a way");
        assert_eq!((way.first(), way.last()), (Some(&from), Some(&to)));
        assert!(way.len() > 6, "it is not straight: {}", way.len());
        for pair in way.windows(2) {
            assert!(paths.at(pair[0]).distance(paths.at(pair[1])) < 1.5);
        }
        assert_eq!(paths.way(from, to), Some(way), "always the same");
    }

    #[test]
    fn walked_little_by_little_it_is_the_same_as_all_at_once() {
        let world = fixtures::world();
        let whole = Footpaths::everywhere(&world, Vec2::new(-7.3, 4.6));
        let sorted = |paths: &Footpaths| {
            let mut spots = paths.spots().to_vec();
            spots.sort_unstable();
            spots
        };
        // From the other end, a tile at a time, wherever one happens to be.
        let start = world.free_near(Vec2::new(-25.0, 25.0), RADIUS, TALL);
        let mut paths = Footpaths::from(&world, start, None);
        let mut rng = DetRng::new(5);
        for _ in 0..400 {
            let at = Vec2::new(rng.between(-30.0, 30.0), rng.between(-30.0, 30.0));
            paths.follow(&world, at, 0.0);
        }
        assert_eq!(sorted(&paths), sorted(&whole));
        assert!(paths.tiles == whole.tiles, "every tile, every way");
        for _ in 0..40 {
            let (one, other) = (whole.any(&mut rng), whole.any(&mut rng));
            let (one, other) = (one.expect("a spot"), other.expect("a spot"));
            assert_eq!(paths.way(one, other), whole.way(one, other));
        }
    }

    #[test]
    fn a_bridge_and_what_is_under_it_are_two_floors() {
        let world = fixtures::bridge();
        let paths = Footpaths::around(&world, Vec2::new(0.0, -15.0), 40.0);
        let under = paths.standing(Vec2::ZERO, 0.0).expect("under");
        let over = paths.standing(Vec2::ZERO, 3.0).expect("over");
        assert_eq!((paths.height(under), paths.height(over)), (0.0, 3.0));
        let way = paths.way(under, over).expect("up the ramp");
        assert!(way.len() > 20, "the long way round: {}", way.len());
        assert!(paths.is_straight(Vec2::new(0.0, -6.0), 0.0, Vec2::new(0.0, 6.0)));
        assert!(paths.is_straight(Vec2::new(-4.0, 0.0), 3.0, Vec2::new(4.0, 0.0)));
    }

    #[test]
    fn who_lands_far_away_begins_again_from_there() {
        let world = fixtures::road(|_| 0.0);
        let mut paths = Footpaths::open(&world, Vec2::new(0.0, -195.0));
        let far = Vec2::new(0.0, 190.0);
        assert!(paths.near(far).is_none());
        for _ in 0..30 {
            paths.follow(&world, far, 0.0);
        }
        assert!(paths.near(far).is_some() && paths.near(far - Vec2::Y * 30.0).is_some());
    }
}
