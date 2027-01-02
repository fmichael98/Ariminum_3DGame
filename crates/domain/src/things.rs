//! The things of the street, one by one: what can be pushed, bent, torn from
//! the ground or broken. Benches, tables, lamps, signs, umbrellas.
//!
//! The map gives the facts of each ([`Facts`]) and its shape ([`Model`]);
//! [`manners`] says how it takes a blow. Nearly all of them stay where the map
//! has put them ([`Home`]) and cost nothing: only of those that have moved is
//! there something to remember ([`Away`]). Moving them is the work of
//! [`Around`](crate::around::Around); here one asks where they are: for who
//! walks, for what a shot meets, for the eyes.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;

use glam::{Vec2, Vec3};

use crate::grid::{Area, Grid};
use crate::math::{closest_on_segment, to_plan};
use crate::matter::Matter;
use crate::solid::{Block, Hit, Ray, Solid, SolidError, Touched};
use crate::turn::Turn;
use crate::walkable::{Against, Obstacle, STEP_RISE, Stature};
use crate::world::World;

pub mod manners;
pub mod shape;

use manners::{Gives, Kind, Manner, Stands, manner};
use shape::{Lump, Outline, lumps};

/// A thing, by its place in the list of the map.
pub type Which = u32;

/// Side of the cells that file the things, in metres.
const CELL: f32 = 8.0;
/// A ray that covers less than this of the plan asks the grid.
const SHORT: f32 = 20.0;
/// Something that leans more than this is no floor any more.
const UPRIGHT: f32 = 0.94;
/// What lies on the street lower than this is stepped over.
const STEPPED_OVER: f32 = 0.45;

/// What a piece is to the whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// It goes with the rest.
    Body,
    /// The foot of an umbrella: screwed down, it stays.
    Foot,
    /// A lamp: when it goes, so does its light.
    Lamp,
    /// The earthenware of a pot.
    Pot,
    /// What grows in it.
    Plant,
    /// Cloth one can stand on, when it is open.
    Cloth,
    /// Glass.
    Pane,
}

/// A piece of a thing: its triangles, where the thing looks north and stands
/// on the origin.
#[derive(Debug, Clone)]
pub struct Piece {
    /// What it is made of.
    pub matter: Matter,
    /// What it is to the whole.
    pub role: Role,
    /// In kilogrammes, as the map guesses.
    pub mass: f32,
    /// What a shot meets; leaves have none.
    solid: Solid,
    lumps: Vec<Lump>,
    low: Vec3,
    high: Vec3,
}

impl Piece {
    /// A piece from its triangles.
    pub fn new(
        role: Role,
        matter: Matter,
        mass: f32,
        corners: Vec<Vec3>,
        triangles: Vec<([u32; 3], Matter)>,
    ) -> Result<Self, SolidError> {
        let names: Vec<[u32; 3]> = triangles.iter().map(|(names, _)| *names).collect();
        let edge = |pick: fn(Vec3, Vec3) -> Vec3| corners.iter().copied().reduce(pick);
        let (low, high) = (edge(Vec3::min), edge(Vec3::max));
        let leaves = matter == Matter::Foliage && role != Role::Cloth;
        let lumps = lumps(&corners, &names);
        let solid = if leaves {
            Solid::default()
        } else {
            Solid::new(vec![Block::new(corners, triangles)?])
        };
        Ok(Self {
            matter,
            role,
            mass: if mass.is_finite() { mass.max(0.1) } else { 1.0 },
            solid,
            lumps,
            low: low.unwrap_or_default(),
            high: high.unwrap_or_default(),
        })
    }

    /// The middle of it.
    pub(crate) fn middle(&self) -> Vec3 {
        (self.low + self.high) / 2.0
    }

    /// The points that wrap it, lump by lump.
    pub(crate) fn lumps(&self) -> &[Lump] {
        &self.lumps
    }
}

/// Somewhere flat of a thing where one can stand: a seat, the top of a table,
/// a side of an umbrella, that slopes.
#[derive(Debug, Clone, PartialEq)]
pub struct Top {
    /// Which piece it is of.
    pub piece: usize,
    /// Its corners, as the thing sees them.
    pub ring: Vec<Vec3>,
}

/// The shape of some things that are all the same.
#[derive(Debug, Clone)]
pub struct Model {
    pieces: Vec<Piece>,
    tops: Vec<Top>,
    /// A ball that holds it.
    middle: Vec3,
    reach: f32,
    tall: f32,
}

impl Model {
    /// From its pieces; `None` without any.
    pub fn new(pieces: Vec<Piece>, tops: Vec<Top>) -> Option<Self> {
        let low = pieces.iter().map(|one| one.low).reduce(Vec3::min)?;
        let high = pieces.iter().map(|one| one.high).reduce(Vec3::max)?;
        // Which piece is which is told by a bit of a number.
        (pieces.len() <= 32 && low.is_finite() && high.is_finite()).then(|| Self {
            tops: tops
                .into_iter()
                .filter(|top| top.ring.len() >= 3 && top.piece < pieces.len())
                .collect(),
            middle: (low + high) / 2.0,
            reach: (high - low).length() / 2.0,
            tall: high.y,
            pieces,
        })
    }

    /// Its pieces.
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// The pieces that are something to the whole, a bit each.
    fn all(&self, is: impl Fn(Role) -> bool) -> u32 {
        let pieces = self.pieces.iter().enumerate();
        pieces
            .filter(|(_, piece)| is(piece.role))
            .fold(0, |all, (at, _)| all | 1 << at)
    }

    /// How it comes apart when it is torn from the ground or goes to pieces:
    /// what is no more, and what lies loose, each on its own.
    pub(crate) fn apart(&self, breaks: bool) -> Apart {
        let gone = self.all(|role| match role {
            Role::Pane => true,
            Role::Pot => breaks,
            _ => false,
        });
        let cloth = self.all(|role| role == Role::Cloth);
        let foot = self.all(|role| role == Role::Foot);
        let rest = self.all(|_| true) & !(gone | cloth | foot);
        Apart {
            gone,
            parts: [rest, cloth].into_iter().filter(|one| *one != 0).collect(),
        }
    }

    /// The middle of the ball that holds it, as the thing sees it.
    pub fn middle(&self) -> Vec3 {
        self.middle
    }

    /// How far from there it reaches.
    pub fn reach(&self) -> f32 {
        self.reach
    }

    /// How tall it stands.
    pub fn tall(&self) -> f32 {
        self.tall
    }
}

/// What a thing becomes: see [`Model::apart`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Apart {
    /// The pieces that are no more.
    pub gone: u32,
    /// Those that lie loose, together or not.
    pub parts: Vec<u32>,
}

/// What the map says of a thing.
#[derive(Debug, Clone)]
pub struct Facts {
    /// The name that stays the same from a map to the next.
    pub id: String,
    /// What it is.
    pub kind: Kind,
    /// How it stands.
    pub stands: Stands,
    /// Which of the models it looks like.
    pub model: usize,
    /// Its foot, in the world.
    pub place: Vec3,
    /// Which way it looks.
    pub yaw: f32,
    /// In kilogrammes.
    pub mass: f32,
    /// What of it stops who walks, where the map has put it.
    pub sides: Vec<Obstacle>,
    /// Its lights, by their place in the list of the lights.
    pub lamps: Vec<u32>,
    /// The names of what hangs on it, and of what it hangs on.
    pub tied: Vec<String>,
}

/// Where something is, and how it is turned.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Frame {
    /// Its foot, in the world.
    pub place: Vec3,
    /// See [`Turn`].
    pub turn: Turn,
}

impl Frame {
    /// A point of the thing, in the world.
    pub fn out(&self, inside: Vec3) -> Vec3 {
        self.place + self.turn.out(inside)
    }

    /// A point of the world, as the thing sees it.
    pub fn back(&self, outside: Vec3) -> Vec3 {
        self.turn.back(outside - self.place)
    }

    /// This part of the way to another.
    #[must_use]
    pub fn towards(&self, other: &Self, part: f32) -> Self {
        Self {
            place: self.place.lerp(other.place, part),
            turn: self.turn.towards(other.turn, part),
        }
    }
}

/// A thing of the street, where the map has put it.
#[derive(Debug, Clone)]
pub struct Thing {
    facts: Facts,
    manner: Manner,
    home: Frame,
    /// What it is tied to, by number.
    tied: Vec<Which>,
}

impl Thing {
    /// What the map says of it.
    pub fn facts(&self) -> &Facts {
        &self.facts
    }

    /// How it takes a blow.
    pub fn manner(&self) -> &Manner {
        &self.manner
    }

    /// Where the map has put it.
    pub fn home(&self) -> Frame {
        self.home
    }

    /// What it is tied to.
    pub(crate) fn tied(&self) -> &[Which] {
        &self.tied
    }

    /// The mass the game gives to some of its pieces, in cars.
    pub(crate) fn weight(&self, piece: &Piece) -> f32 {
        piece.mass * self.manner.weighs / manners::CAR_WEIGHS
    }
}

/// The things of a city, where the map has put them: it never changes.
#[derive(Debug, Default)]
pub struct Home {
    models: Vec<Model>,
    things: Vec<Thing>,
    grid: Option<Grid>,
}

impl Home {
    /// A thing by its number.
    pub fn thing(&self, which: Which) -> Option<&Thing> {
        self.things.get(which as usize)
    }

    /// What a thing looks like.
    pub fn model(&self, which: Which) -> Option<&Model> {
        self.models.get(self.thing(which)?.facts.model)
    }

    /// The things whose sides, or whose shape, may touch an area; some may
    /// come twice.
    pub(crate) fn near(&self, area: Area) -> impl Iterator<Item = Which> + '_ {
        let grid = self.grid.iter();
        grid.flat_map(move |grid| grid.near(area))
            .map(|index| index as Which)
    }
}

/// A piece, or some that go together, loose on the street.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Which pieces, a bit each.
    pub pieces: u32,
    /// Where the foot of the thing would be, if it were whole.
    pub frame: Frame,
    /// How it moves.
    pub velocity: Vec3,
    /// How it turns.
    pub spin: Vec3,
    /// Nothing moves it: it costs nothing.
    pub rests: bool,
    /// Its outline, for who walks.
    pub outline: Option<Outline>,
}

/// A thing that is not as the map has left it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Away {
    /// It has left its place, or what is left of it stops nobody.
    pub torn: bool,
    /// The pieces that are no more, a bit each.
    pub gone: u32,
    /// Its lamp is broken. The glass is drawn all the same: in the models it
    /// holds up the lid.
    pub dark: bool,
    /// How far what is still in its place is bent, as a turn of the whole.
    pub bent: Option<Turn>,
    /// What lies loose.
    pub parts: Vec<Part>,
    /// Steps since something last happened to it.
    pub quiet: u32,
}

impl Away {
    /// Whether anything of it still moves.
    pub fn moves(&self) -> bool {
        self.parts.iter().any(|part| !part.rests)
    }
}

/// See the [module docs](self). To copy it costs as much as what has moved.
#[derive(Debug, Clone, Default)]
pub struct Things {
    home: Arc<Home>,
    away: BTreeMap<Which, Away>,
    /// Shots that what is fragile has taken.
    hurt: BTreeMap<Which, u8>,
}

/// Which things count, for who looks along a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sees {
    /// All that stops a shot.
    Shots,
    /// What stands where the map has put it: not what flies about.
    Standing,
    /// What is heavy and lies still: what a wheel climbs on.
    Wheels,
    /// Everything that can be touched.
    All,
}

impl Things {
    /// The things of a city. What has no model is left out.
    pub fn new(models: Vec<Model>, facts: Vec<Facts>) -> Self {
        let mut things: Vec<Thing> = facts
            .into_iter()
            .filter_map(|facts| {
                let model = models.get(facts.model)?;
                let sound = facts.place.is_finite() && facts.yaw.is_finite();
                sound.then(|| Thing {
                    manner: manner(facts.kind, facts.stands, facts.mass, model.tall),
                    home: Frame {
                        place: facts.place,
                        turn: Turn::looking(facts.yaw, 0.0, 0.0),
                    },
                    tied: Vec::new(),
                    facts,
                })
            })
            .collect();
        let names: BTreeMap<String, Which> = things
            .iter()
            .enumerate()
            .map(|(at, thing)| (thing.facts.id.clone(), at as Which))
            .collect();
        for thing in &mut things {
            let tied = thing.facts.tied.iter();
            thing.tied = tied.filter_map(|name| names.get(name).copied()).collect();
        }
        let areas: Vec<Area> = things
            .iter()
            .map(|thing| {
                let middle = models[thing.facts.model].middle;
                let reach = models[thing.facts.model].reach;
                let around = Area::square(to_plan(thing.home.out(middle)), reach);
                let sides = thing.facts.sides.iter().flat_map(|one| [one.a, one.b]);
                Area::around(sides.chain([around.min, around.max])).unwrap_or(around)
            })
            .collect();
        let grid = (!areas.is_empty()).then(|| Grid::new(&areas, CELL));
        Self {
            home: Arc::new(Home {
                models,
                things,
                grid,
            }),
            ..Self::default()
        }
    }

    /// The same, with what only rests let down on what is drawn under it:
    /// `under` says how high that is.
    #[must_use]
    pub fn let_down(mut self, under: impl Fn(Vec2, f32) -> f32) -> Self {
        if let Some(home) = Arc::get_mut(&mut self.home) {
            for thing in &mut home.things {
                if thing.manner.gives == Gives::Free {
                    let place = thing.home.place;
                    let high = under(to_plan(place), place.y);
                    if (high - place.y).abs() < 0.3 {
                        thing.home.place.y = high;
                    }
                }
            }
        }
        self
    }

    /// The same city with everything in its place.
    #[must_use]
    pub fn as_built(&self) -> Self {
        Self {
            home: Arc::clone(&self.home),
            ..Self::default()
        }
    }

    /// Where the map has put everything.
    pub fn home(&self) -> &Arc<Home> {
        &self.home
    }

    /// How many there are.
    pub fn len(&self) -> usize {
        self.home.things.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.home.things.is_empty()
    }

    /// A thing by its number.
    pub fn thing(&self, which: Which) -> Option<&Thing> {
        self.home.thing(which)
    }

    /// What a thing looks like.
    pub fn model(&self, which: Which) -> Option<&Model> {
        self.home.model(which)
    }

    /// What is not as the map has left it.
    pub fn away(&self) -> &BTreeMap<Which, Away> {
        &self.away
    }

    /// How this one is, if it is not as the map has left it.
    pub fn is_away(&self, which: Which) -> Option<&Away> {
        self.away.get(&which)
    }

    pub(crate) fn away_mut(&mut self) -> &mut BTreeMap<Which, Away> {
        &mut self.away
    }

    /// One shot more against something fragile: how many it has taken.
    pub(crate) fn hurt(&mut self, which: Which) -> u8 {
        let taken = self.hurt.entry(which).or_default();
        *taken = taken.saturating_add(1);
        *taken
    }

    /// Puts a thing back as the map has it.
    pub(crate) fn put_back(&mut self, which: Which) {
        self.away.remove(&which);
        self.hurt.remove(&which);
    }

    /// Where a piece of a thing is; `None` when it is no more.
    pub fn frame(&self, which: Which, piece: usize) -> Option<Frame> {
        let home = self.thing(which)?.home;
        let Some(away) = self.away.get(&which) else {
            return Some(home);
        };
        let bit = 1_u32 << piece;
        if away.gone & bit != 0 {
            return None;
        }
        let loose = away.parts.iter().find(|part| part.pieces & bit != 0);
        Some(loose.map_or_else(|| away.at_home(home), |part| part.frame))
    }

    /// Whether the lamps of a thing are still lit, and where its frame is.
    pub fn is_lit(&self, which: Which) -> bool {
        // Torn from its wires it is dark, whether its glass holds or not.
        let away = self.away.get(&which);
        away.is_none_or(|away| !away.dark && away.parts.is_empty())
    }

    // --- for what a line meets --------------------------------------------

    fn counts(&self, which: Which, sees: Sees) -> bool {
        let Some(thing) = self.thing(which) else {
            return false;
        };
        let away = self.away.get(&which);
        match sees {
            Sees::All => true,
            Sees::Shots => thing.manner.stops_shots,
            Sees::Standing => {
                thing.manner.stops_shots
                    && thing.manner.gives != Gives::Free
                    && away.is_none_or(|away| !away.torn)
            }
            Sees::Wheels => {
                let heavy = thing.facts.mass * thing.manner.weighs > 30.0;
                heavy && away.is_none_or(|away| !away.moves())
            }
        }
    }

    /// The things a line may meet, those in their place and the others.
    fn along(&self, ray: &Ray, reach: f32, mut tell: impl FnMut(Which)) {
        let (from, to) = (to_plan(ray.from()), to_plan(ray.at(reach)));
        let area = Area {
            min: from.min(to),
            max: from.max(to),
        };
        let mut look = |which: Which| {
            if self.away.contains_key(&which) {
                return;
            }
            let (Some(thing), Some(model)) = (self.thing(which), self.model(which)) else {
                return;
            };
            if passes(ray, reach, thing.home.out(model.middle), model.reach) {
                tell(which);
            }
        };
        if (area.max - area.min).max_element() < SHORT {
            self.home.near(area).for_each(&mut look);
        } else {
            (0..self.len() as Which).for_each(&mut look);
        }
        self.away.keys().copied().for_each(tell);
    }

    /// The first thing a ray meets within `reach` metres.
    pub fn first_hit(&self, ray: &Ray, reach: f32, sees: Sees) -> Option<Hit> {
        if self.is_empty() {
            return None;
        }
        let (mut best, mut reach) = (None, reach);
        self.along(ray, reach, |which| {
            if self.counts(which, sees)
                && let Some(hit) = self.met(which, ray, reach)
            {
                reach = hit.distance;
                best = Some(hit);
            }
        });
        best
    }

    /// Where a shot goes through something that does not stop it, once for
    /// each thing, from the nearest.
    pub fn pierced(&self, ray: &Ray, reach: f32) -> Vec<Hit> {
        let mut through: Vec<Hit> = Vec::new();
        if self.is_empty() {
            return through;
        }
        self.along(ray, reach, |which| {
            if !self.counts(which, Sees::Shots)
                && !through.iter().any(|hit| hit.is_of(which))
                && let Some(hit) = self.met(which, ray, reach)
            {
                through.push(hit);
            }
        });
        through.sort_by(|one, other| one.distance.total_cmp(&other.distance));
        through
    }

    /// Where a ray meets a thing, piece by piece.
    fn met(&self, which: Which, ray: &Ray, reach: f32) -> Option<Hit> {
        let model = self.model(which)?;
        let (mut best, mut reach) = (None, reach);
        for (at, piece) in model.pieces.iter().enumerate() {
            if piece.solid.triangles() == 0 {
                continue;
            }
            let Some(frame) = self.frame(which, at) else {
                continue;
            };
            let middle = frame.out((piece.low + piece.high) / 2.0);
            let wide = (piece.high - piece.low).length() / 2.0;
            if !passes(ray, reach, middle, wide) {
                continue;
            }
            let inside = Ray::new(frame.back(ray.from()), frame.turn.back(ray.towards()));
            let Some(hit) = inside.and_then(|inside| piece.solid.first_hit(&inside, reach)) else {
                continue;
            };
            reach = hit.distance;
            best = Some(Hit {
                point: ray.at(hit.distance),
                normal: frame.turn.out(hit.normal),
                of: Some(Touched {
                    thing: which,
                    piece: at as u8,
                }),
                ..hit
            });
        }
        best
    }

    // --- for who walks ----------------------------------------------------

    /// The highest top of a thing at a point, not higher than `most`.
    pub fn top_at(&self, at: Vec2, most: f32) -> Option<(f32, Matter, Which)> {
        let mut best: Option<(f32, Matter, Which)> = None;
        self.each_near(Area::square(at, 0.01), |which| {
            let Some(model) = self.model(which) else {
                return;
            };
            for top in &model.tops {
                let Some(frame) = self.frame(which, top.piece) else {
                    continue;
                };
                let high = height_on(top, &frame, at).filter(|high| *high <= most);
                if let Some(high) = high
                    && best.is_none_or(|(most, ..)| high > most)
                {
                    best = Some((high, model.pieces[top.piece].matter, which));
                }
            }
        });
        best
    }

    /// The things that may touch an area, in their place or not.
    fn each_near(&self, area: Area, mut act: impl FnMut(Which)) {
        for which in self.home.near(area) {
            if !self.away.contains_key(&which) {
                act(which);
            }
        }
        for (which, away) in &self.away {
            let near = away.parts.is_empty() || {
                let Some(model) = self.model(*which) else {
                    continue;
                };
                away.parts.iter().any(|part| {
                    let middle = to_plan(part.frame.out(model.middle));
                    let gap = middle - middle.clamp(area.min, area.max);
                    gap.length() <= model.reach
                }) || model.pieces.len() > 1
            };
            if near {
                act(*which);
            }
        }
    }

    /// Where a body goes to be free of the things: of the sides the map gives
    /// to those in their place, of the outline of the others.
    pub(crate) fn push_out(&self, mut at: Vec2, body: Stature, ground: f32, rescue: f32) -> Vec2 {
        if self.is_empty() {
            return at;
        }
        self.each_near(Area::square(at, body.radius + rescue), |which| {
            if let Some(freed) = self.free_of(which, at, body, ground, rescue) {
                at = freed;
            }
        });
        at
    }

    fn free_of(
        &self,
        which: Which,
        at: Vec2,
        body: Stature,
        ground: f32,
        rescue: f32,
    ) -> Option<Vec2> {
        let thing = self.thing(which)?;
        let away = self.away.get(&which);
        let mut freed: Option<Vec2> = None;
        if away.is_none_or(|away| !away.torn) {
            for side in &thing.facts.sides {
                let from = freed.unwrap_or(at);
                if side.stops(body, ground)
                    && let Some(free) = side.free_of(from, body.radius, rescue)
                {
                    freed = Some(free);
                }
            }
            return freed;
        }
        for part in &away?.parts {
            let Some(outline) = &part.outline else {
                continue;
            };
            let stops = body.feet + STEPPED_OVER.max(STEP_RISE) < outline.high
                && outline.low < body.feet + body.tall;
            if stops && let Some(free) = outline.free_of(freed.unwrap_or(at), body.radius) {
                freed = Some(free);
            }
        }
        freed
    }

    /// Whether nothing of the street is in the way of a round thing here.
    pub(crate) fn leaves_room(&self, world: &World, at: Vec2, body: Stature) -> bool {
        let ground = world.walkable().terrain().height_at(at);
        self.push_out(at, body, ground, 0.0).distance(at) < 0.02
    }

    /// The loose things a body leans on.
    pub(crate) fn leant_on(&self, at: Vec2, body: Stature, ground: f32) -> Vec<Which> {
        let mut found = Vec::new();
        let wide = Stature {
            radius: body.radius + 0.05,
            ..body
        };
        self.each_near(Area::square(at, wide.radius), |which| {
            let loose = self.thing(which).is_some_and(|thing| {
                thing.manner.gives == Gives::Free || self.away.contains_key(&which)
            });
            if loose
                && !found.contains(&which)
                && self.free_of(which, at, wide, ground, 0.0).is_some()
            {
                found.push(which);
            }
        });
        found
    }

    /// Whether something here brushes against a hedge.
    pub fn is_in_leaves(&self, at: Vec2, body: Stature, ground: f32) -> bool {
        let mut brushes = false;
        for which in self.home.near(Area::square(at, body.radius)) {
            let Some(thing) = self.thing(which) else {
                continue;
            };
            brushes |= thing.manner.gives == Gives::Yields
                && thing.facts.sides.iter().any(|one| {
                    one.against == Against::Nothing
                        && body.feet - ground < one.top
                        && closest_on_segment(at, one.a, one.b).distance(at) < body.radius
                });
        }
        brushes
    }
}

impl Away {
    /// Where what has not left its place is.
    fn at_home(&self, home: Frame) -> Frame {
        Frame {
            turn: self.bent.unwrap_or(home.turn),
            ..home
        }
    }
}

/// Whether a ray passes through a ball.
fn passes(ray: &Ray, reach: f32, middle: Vec3, radius: f32) -> bool {
    let along = (middle - ray.from()).dot(ray.towards()).clamp(0.0, reach);
    ray.at(along).distance_squared(middle) <= radius * radius
}

/// How high a top is over a point of the plan, if it is over it and level
/// enough to stand on.
fn height_on(top: &Top, frame: &Frame, at: Vec2) -> Option<f32> {
    if frame.turn.up().y < UPRIGHT {
        return None;
    }
    let ring: Vec<Vec3> = top.ring.iter().map(|corner| frame.out(*corner)).collect();
    let mut inside = false;
    let mut normal = Vec3::ZERO;
    let mut before = *ring.last()?;
    for corner in &ring {
        let (a, b) = (to_plan(before), to_plan(*corner));
        if (a.y > at.y) != (b.y > at.y) && at.x < a.x + (b.x - a.x) * (at.y - a.y) / (b.y - a.y) {
            inside = !inside;
        }
        normal += before.cross(*corner);
        before = *corner;
    }
    let first = ring[0];
    let from = Vec3::new(at.x, 0.0, -at.y) - first.with_y(0.0);
    (inside && normal.y.abs() > 1e-6)
        .then(|| first.y - (normal.x * from.x + normal.z * from.z) / normal.y)
}

/// The outline of some pieces of a model where they are now.
pub(crate) fn outline_of(model: &Model, pieces: u32, frame: &Frame) -> Option<Outline> {
    let whole = model.pieces.iter().enumerate();
    let some = whole.filter(|(at, _)| pieces & (1 << at) != 0);
    let hard = some.clone().any(|(_, piece)| piece.role != Role::Plant);
    let points = some
        // Leaves do not stop who walks, unless there is nothing else.
        .filter(|(_, piece)| !hard || piece.role != Role::Plant)
        .flat_map(|(_, piece)| piece.lumps.iter().flatten())
        .map(|point| frame.out(*point));
    Outline::around(points)
}
