//! What becomes of the things of the street: who pushes them, how they fall,
//! where they lie, and when they go back to their place.
//!
//! In the solver there is only what is near who plays, or moves. What a step
//! has done to them is written in the [`World`] by [`Around::settle`], and from
//! then on it is there for everybody: for who walks, for the shots, for the
//! eyes.

use glam::{Vec2, Vec3};

use super::solids::things::{Deed, base_of};
use super::{Around, SIDE, Square, TOUCHES, far, near};
use crate::body::Body;
use crate::car::HEAVY;
use crate::event::ThingEvent;
use crate::grid::Area;
use crate::math::{to_plan, to_world};
use crate::matter::Matter;
use crate::solid::{Hit, Ray};
use crate::things::manners::{ARMS_PUSH, CAR_WEIGHS, Gives, Kind, SHOT_KNOCKS, SOMEBODY_WEIGHS};
use crate::things::shape::Outline;
use crate::things::{Away, Frame, Model, Part, Role, Things, Which, outline_of};
use crate::units::{DT, TICK_RATE};
use crate::world::World;

#[cfg(test)]
mod tests;

/// Parts of a step in which loose things go on when nobody drives.
const PARTS: u8 = 3;
/// Squares nearer than this to something that moves must be there.
const AT_HAND: f32 = 2.0;
/// Who walks pushes things on at this pace at most, and at the height of the
/// hands.
const SHOVES: f32 = 2.4;
const HANDS: f32 = 0.95;
/// A lean weaker than this only brushes.
const LEANS: f32 = 0.4;
/// Something that has been moving for this long is slowed down; for this long,
/// it is put to rest wherever it is.
const TIRED: u32 = 7 * TICK_RATE;
const WORN_OUT: u32 = 12 * TICK_RATE;
/// What is so much under the ground may have gone through it; a floor is
/// looked for as far down as this.
const SUNK: f32 = 0.5;
const DEEPEST: f32 = 30.0;
/// A change of speed that is heard, in m/s, and how long before the next one.
const HEARD: f32 = 1.6;
const AGAIN: u32 = 9;
/// At most so many parts move at once.
const MOST_AWAKE: usize = 120;

/// Nothing goes home before this long, nor nearer to somebody than this.
const QUIET: u32 = 12 * TICK_RATE;
const APART: f32 = 4.0;
/// Hidden by the houses, from this far; in full view, from this far, or from
/// this many times as far as it is tall.
const HIDDEN_FROM: f32 = 38.0;
const OPEN_FROM: f32 = 130.0;
const TALL_FROM: f32 = 75.0;

/// What one remembers of a loose part while it moves.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Trip {
    which: Which,
    part: usize,
    /// How it moved at the last step.
    velocity: Vec3,
    /// For how many steps it has been moving.
    steps: u32,
    /// Steps until it may be heard again.
    hush: u32,
}

/// See the [module docs](self).
#[derive(Debug, Default)]
pub(super) struct Stir {
    trips: Vec<Trip>,
    /// The last thing that was looked at, to see if it could go home.
    last: Which,
    /// The most that have moved at once.
    most: usize,
    /// Lamps that a shot has just put out, and where.
    broken: Vec<(Which, Vec3)>,
}

/// The middle of what some pieces are, where they are now, on the plan.
fn spot(model: &Model, frame: &Frame) -> Vec2 {
    to_plan(frame.out(model.middle()))
}

fn square_of(at: Vec2) -> Square {
    let cell = (at / SIDE).floor();
    (cell.x as i32, cell.y as i32)
}

impl Around {
    /// Where things are moving.
    pub(super) fn awake(&self, world: &World) -> Vec<Vec2> {
        let things = world.things();
        let trips = self.stir.trips.iter();
        trips
            .filter_map(|trip| {
                let model = things.model(trip.which)?;
                let (frame, ..) = self.solids.look(trip.which, trip.part)?;
                Some(spot(model, &frame))
            })
            .collect()
    }

    /// The ground is there for what moves.
    pub(super) fn follow(&mut self, world: &World, others: &[Vec2]) {
        for at in others {
            for square in self.missing(near(*at, *at, AT_HAND)) {
                self.bring(world, square);
            }
        }
    }

    /// The things of a square that has just come are in the solver too.
    pub(super) fn set_out(&mut self, world: &World, square: Square) {
        self.set_out_some(world, square, |_| true);
    }

    fn set_out_some(&mut self, world: &World, square: Square, wanted: impl Fn(Which) -> bool) {
        let things = world.things();
        if things.is_empty() {
            return;
        }
        self.solids.know(things.home());
        let low = Vec2::new(square.0 as f32, square.1 as f32) * SIDE;
        let area = Area {
            min: low,
            max: low + SIDE,
        };
        let mut here: Vec<Which> = things.home().near(area).collect();
        here.retain(|which| wanted(*which));
        here.sort_unstable();
        here.dedup();
        for which in here {
            let Some((thing, model)) = things.thing(which).zip(things.model(which)) else {
                continue;
            };
            let away = things.is_away(which);
            let at = spot(model, &thing.home());
            if away.is_some_and(|away| away.torn) || square_of(at) != square {
                continue;
            }
            match thing.manner().gives {
                Gives::Free => {
                    let every = (1_u64 << model.pieces().len()) - 1;
                    let still = (Vec3::ZERO, Vec3::ZERO);
                    self.solids
                        .lay(which, 0, every as u32, &thing.home(), still, true);
                }
                Gives::At(_) | Gives::Never => {
                    let ground = world.walkable().terrain().height_at(at);
                    let bent = away.and_then(|away| away.bent);
                    let bent =
                        bent.map_or(0.0, |turn| crate::math::acos(turn.up().y.clamp(-1.0, 1.0)));
                    self.solids.stand(which, ground, bent);
                }
                Gives::Yields => {}
            }
        }
        for (which, away) in things.away().iter().filter(|(which, _)| wanted(**which)) {
            let Some(model) = things.model(*which) else {
                continue;
            };
            for (at, part) in away.parts.iter().enumerate() {
                let here = square_of(spot(model, &part.frame)) == square;
                if here && self.solids.look(*which, at).is_none() {
                    let goes = (part.velocity, part.spin);
                    self.solids
                        .lay(*which, at, part.pieces, &part.frame, goes, part.rests);
                }
            }
        }
    }

    /// A square goes, and with it the things that are in it.
    pub(super) fn leave(&mut self, world: &World, square: Square) {
        self.squares.remove(&square);
        self.solids.take(square);
        let things = world.things();
        let here: Vec<Which> = self.solids.kept().keys().copied().collect();
        for which in here {
            let Some((thing, model)) = things.thing(which).zip(things.model(which)) else {
                continue;
            };
            let parts = self
                .solids
                .kept()
                .get(&which)
                .map_or(0, |kept| kept.parts.len());
            for part in 0..parts {
                let gone = self
                    .solids
                    .look(which, part)
                    .is_some_and(|(frame, ..)| square_of(spot(model, &frame)) == square);
                if gone {
                    self.solids.lift(which, part);
                    let of = |trip: &Trip| trip.which == which && trip.part == part;
                    self.stir.trips.retain(|trip| !of(trip));
                }
            }
            if square_of(spot(model, &thing.home())) == square {
                self.solids.lift_standing(which);
            }
        }
    }

    /// A thing is about to be touched: it is in the solver, and what is around
    /// it too.
    fn summon(&mut self, at: Vec2, world: &World) {
        for square in self.missing(near(at, at, AT_HAND)) {
            self.bring(world, square);
        }
    }

    /// Lets a step go by with nobody driving: those who walk push what they
    /// lean on, and weigh on what they stand on.
    pub fn stroll<'a>(&mut self, world: &World, walkers: impl IntoIterator<Item = &'a Body>) {
        let things = world.things();
        if things.is_empty() {
            return;
        }
        for body in walkers {
            self.shove(world, things, body);
            self.weigh(world, things, body);
        }
        let others = self.awake(world);
        let left = |square: &&Square| {
            others
                .iter()
                .all(|one| far(**square, *one, *one) > TOUCHES * 2.0)
        };
        let gone: Vec<Square> = self.squares.iter().filter(left).copied().collect();
        // A few at a time: one comes back to what one has just pushed.
        for square in gone.into_iter().take(1) {
            self.leave(world, square);
        }
        self.follow(world, &others);
        if !others.is_empty() {
            for _ in 0..PARTS {
                self.solids.go_on(DT / f32::from(PARTS));
            }
        }
    }

    /// Who walks against a thing pushes it on, as hard as arms can.
    fn shove(&mut self, world: &World, things: &Things, body: &Body) {
        let lean = body.lean();
        if lean.length() < LEANS || body.is_ghost() {
            return;
        }
        let way = lean.normalize_or_zero();
        let ground = world.walkable().terrain().height_at(body.at());
        for which in things.leant_on(body.at(), body.room(), ground) {
            self.summon(body.at(), world);
            for part in self.parts_of(which) {
                let Some((_, middle)) = self.solids.weight(which, part) else {
                    continue;
                };
                if (to_plan(middle) - body.at()).dot(way) < 0.0 {
                    continue;
                }
                let high = (body.feet() + HANDS).min(middle.y + 0.05);
                let at = to_world(body.at() + way * body.room().radius, high);
                let most = ARMS_PUSH / CAR_WEIGHS * DT;
                let pace = lean.length().min(SHOVES);
                self.solids
                    .push(which, part, at, to_world(way, 0.0), (pace, most));
                self.set_going(which, part);
            }
        }
    }

    /// Who stands on a light thing and not over its foot turns it over.
    fn weigh(&mut self, world: &World, things: &Things, body: &Body) {
        if body.is_airborne() || body.is_ghost() {
            return;
        }
        let Some((high, _, which)) = things.top_at(body.at(), body.feet() + 0.05) else {
            return;
        };
        let loose = things
            .thing(which)
            .is_some_and(|thing| thing.manner().gives == Gives::Free);
        if !loose || body.feet() - high > 0.05 {
            return;
        }
        self.summon(body.at(), world);
        let Some(model) = things.model(which) else {
            return;
        };
        for part in self.parts_of(which) {
            let Some((weight, middle)) = self.solids.weight(which, part) else {
                continue;
            };
            let Some((frame, ..)) = self.solids.look(which, part) else {
                continue;
            };
            let Some(base) = base_of(model, u32::MAX, &frame) else {
                continue;
            };
            let somebody = SOMEBODY_WEIGHS / CAR_WEIGHS;
            let both = (to_plan(middle) * weight + body.at() * somebody) / (weight + somebody);
            if base.depth(both).0 < 0.0 {
                let down = Vec3::NEG_Y * somebody * HEAVY * DT;
                self.solids
                    .knock(which, part, to_world(body.at(), high), down);
                self.set_going(which, part);
            }
        }
    }

    fn parts_of(&self, which: Which) -> Vec<usize> {
        let kept = self.solids.kept().get(&which);
        kept.map_or_else(Vec::new, |kept| {
            let parts = kept.parts.iter().enumerate();
            parts
                .filter(|(_, part)| part.is_some())
                .map(|(at, _)| at)
                .collect()
        })
    }

    /// A part has just been set moving.
    fn set_going(&mut self, which: Which, part: usize) {
        let mut trips = self.stir.trips.iter_mut();
        if let Some(trip) = trips.find(|trip| trip.which == which && trip.part == part) {
            // Whoever goes on pushing it does not tire it.
            trip.steps = 0;
        } else {
            self.stir.trips.push(Trip {
                which,
                part,
                ..Trip::default()
            });
        }
    }

    /// A shot has met a thing of the street: it knocks it, or breaks what is
    /// fragile of it.
    pub fn shot(&mut self, world: &mut World, ray: &Ray, hit: &Hit) {
        let Some(of) = hit.of else { return };
        let (which, piece) = (of.thing, usize::from(of.piece));
        let things = world.things();
        let Some((thing, model)) = things.thing(which).zip(things.model(which)) else {
            return;
        };
        let manner = *thing.manner();
        let role = model.pieces().get(piece).map_or(Role::Body, |one| one.role);
        let fragile = matches!(role, Role::Lamp | Role::Pot | Role::Pane);
        let loose =
            manner.gives == Gives::Free || things.is_away(which).is_some_and(|one| one.torn);
        let home = thing.home();
        let at = to_plan(hit.point);
        if fragile && manner.shots > 0 && world.things_mut().hurt(which) >= manner.shots {
            if role == Role::Lamp {
                // Only the glass breaks; what holds it stays up.
                let away = world.things_mut().away_mut().entry(which).or_default();
                away.quiet = 0;
                if !core::mem::replace(&mut away.dark, true) {
                    self.stir.broken.push((which, hit.point));
                }
                return;
            }
            self.summon(at, world);
            let goes = ray.towards() * 0.8 + Vec3::Y * 0.5;
            let frame = world.things().frame(which, piece).unwrap_or(home);
            self.solids
                .tear(which, hit.point, true, &frame, |_, _| (goes, Vec3::ZERO));
            return;
        }
        if !loose {
            return;
        }
        self.summon(at, world);
        let part = world.things().is_away(which).map_or(0, |away| {
            let bit = 1 << piece;
            let holds = away.parts.iter().position(|part| part.pieces & bit != 0);
            holds.unwrap_or(0)
        });
        self.solids.knock(
            which,
            part,
            hit.point,
            ray.towards() * (SHOT_KNOCKS / CAR_WEIGHS),
        );
        self.set_going(which, part);
    }

    /// The street after a step of a game on foot: what the shots met, whoever
    /// leans on something, and what comes of it. Of the walkers the first is
    /// who plays: nothing goes back to its place under those eyes.
    pub fn live(
        &mut self,
        world: &mut World,
        walkers: &[&Body],
        shots: &[(Ray, Hit)],
        events: &mut Vec<ThingEvent>,
    ) {
        for (ray, hit) in shots {
            self.shot(world, ray, hit);
        }
        self.stroll(world, walkers.iter().copied());
        let people: Vec<Vec2> = walkers.iter().map(|one| one.at()).collect();
        let eyes: Vec<Vec3> = walkers.iter().take(1).map(|one| one.eye()).collect();
        self.settle(world, &people, &eyes, events);
    }

    /// What the last step has done to the things is written in the world, and
    /// told. Nothing goes back to its place near somebody, nor where one of
    /// the eyes would see it.
    pub fn settle(
        &mut self,
        world: &mut World,
        people: &[Vec2],
        eyes: &[Vec3],
        events: &mut Vec<ThingEvent>,
    ) {
        if world.things().is_empty() {
            return;
        }
        self.solids.close_again();
        for (which, at) in core::mem::take(&mut self.stir.broken) {
            events.push(ThingEvent::Shattered {
                thing: which,
                at,
                matter: Matter::Glass,
                size: 0.3,
            });
        }
        self.write_deeds(world, events);
        self.write_moves(world, events);
        for away in world.things_mut().away_mut().values_mut() {
            away.quiet = if away.moves() {
                0
            } else {
                away.quiet.saturating_add(1)
            };
        }
        self.send_home(world, people, eyes, events);
    }

    fn write_deeds(&mut self, world: &mut World, events: &mut Vec<ThingEvent>) {
        let mut deeds = self.solids.deeds();
        while !deeds.is_empty() {
            for (which, deed) in core::mem::take(&mut deeds) {
                let things = world.things();
                let Some((thing, model)) = things.thing(which).zip(things.model(which)) else {
                    continue;
                };
                let (home, tall) = (thing.home(), model.tall());
                let matter = |gone: u32| {
                    let pieces = model.pieces().iter().enumerate();
                    let mut of = pieces.filter(|(at, _)| gone & (1 << at) != 0);
                    of.next().map(|(_, piece)| piece.matter)
                };
                let whole = matter(u32::MAX).unwrap_or(Matter::Other);
                match deed {
                    Deed::Knocked { at, hard } => events.push(ThingEvent::Knocked {
                        thing: which,
                        at,
                        matter: whole,
                        hard,
                    }),
                    Deed::Bent { at, turn } => {
                        events.push(ThingEvent::Bent {
                            thing: which,
                            at,
                            matter: whole,
                        });
                        let away = world.things_mut().away_mut().entry(which).or_default();
                        away.bent = Some(turn);
                        away.quiet = 0;
                    }
                    Deed::Torn { at, apart } => {
                        let lamp = model.pieces().iter().position(|one| one.role == Role::Lamp);
                        let was_lit = things.is_away(which).is_none_or(|away| !away.dark);
                        if let Some(lamp) = lamp.filter(|_| was_lit) {
                            let piece = &model.pieces()[lamp];
                            events.push(ThingEvent::Shattered {
                                thing: which,
                                at: home.out(piece.middle()),
                                matter: piece.matter,
                                size: 0.3,
                            });
                        }
                        if let Some(matter) = matter(apart.gone) {
                            events.push(ThingEvent::Shattered {
                                thing: which,
                                at,
                                matter,
                                size: tall.min(1.6),
                            });
                        }
                        if !apart.parts.is_empty() {
                            events.push(ThingEvent::Torn {
                                thing: which,
                                at,
                                matter: whole,
                            });
                        }
                        // What hung from it comes down with it.
                        let chains: Vec<(Which, Frame)> = thing
                            .tied()
                            .iter()
                            .filter(|other| things.is_away(**other).is_none_or(|one| !one.torn))
                            .filter_map(|other| Some((*other, things.thing(*other)?)))
                            .filter(|(_, other)| other.facts().kind == Kind::Chain)
                            .map(|(other, thing)| (other, thing.home()))
                            .collect();
                        let parts = apart.parts.iter().map(|pieces| Part {
                            pieces: *pieces,
                            frame: home,
                            velocity: Vec3::ZERO,
                            spin: Vec3::ZERO,
                            rests: false,
                            outline: None,
                        });
                        let parts: Vec<Part> = parts.collect();
                        let count = parts.len();
                        let away = world.things_mut().away_mut().entry(which).or_default();
                        *away = Away {
                            torn: true,
                            gone: away.gone | apart.gone,
                            dark: true,
                            bent: away.bent,
                            parts,
                            quiet: 0,
                        };
                        self.stir.trips.retain(|trip| trip.which != which);
                        for part in 0..count {
                            self.set_going(which, part);
                        }
                        for (chain, frame) in chains {
                            self.summon(to_plan(frame.place), world);
                            let falls = (Vec3::ZERO, Vec3::ZERO);
                            self.solids
                                .tear(chain, frame.place, false, &frame, |_, _| falls);
                        }
                    }
                }
            }
            deeds = self.solids.deeds();
        }
    }

    /// Every loose part is in the world where the solver has put it.
    fn write_moves(&mut self, world: &mut World, events: &mut Vec<ThingEvent>) {
        // Whatever something has touched is awake without having been told.
        let mut found: Vec<(Which, usize)> = Vec::new();
        for (which, kept) in self.solids.kept() {
            for part in 0..kept.parts.len() {
                if let Some((.., sleeps)) = self.solids.look(*which, part)
                    && !sleeps
                {
                    found.push((*which, part));
                }
            }
        }
        for (which, part) in &found {
            let mut trips = self.stir.trips.iter();
            if !trips.any(|trip| trip.which == *which && trip.part == *part) {
                self.stir.trips.push(Trip {
                    which: *which,
                    part: *part,
                    ..Trip::default()
                });
            }
        }
        self.stir.most = self.stir.most.max(self.stir.trips.len());
        let crowd = self.stir.trips.len() > MOST_AWAKE;
        let mut trips = core::mem::take(&mut self.stir.trips);
        trips.retain_mut(|trip| {
            let goes_on = self.write_move(world, trip, crowd, events);
            if !goes_on {
                self.solids.freshen(trip.which, trip.part);
            }
            goes_on
        });
        self.solids.crowd(trips.len());
        self.stir.trips = trips;
    }

    /// One of them; `false` when it has come to rest.
    fn write_move(
        &mut self,
        world: &mut World,
        trip: &mut Trip,
        crowd: bool,
        events: &mut Vec<ThingEvent>,
    ) -> bool {
        let (which, part) = (trip.which, trip.part);
        self.solids.hold_back(which, part);
        let Some((mut frame, velocity, spin, mut sleeps)) = self.solids.look(which, part) else {
            return false;
        };
        let things = world.things();
        let Some((thing, model)) = things.thing(which).zip(things.model(which)) else {
            return false;
        };
        trip.steps += 1;
        trip.hush = trip.hush.saturating_sub(1);
        let middle = frame.out(model.middle());
        let every = ((1_u64 << model.pieces().len()) - 1) as u32;
        let pieces = things
            .is_away(which)
            .and_then(|away| away.parts.get(part))
            .map_or(every, |part| part.pieces);
        let mut outline = outline_of(model, pieces, &frame);
        if let Some(line) = &mut outline
            && let Some(up) = sunk(world, line)
        {
            frame.place.y += up;
            (line.low, line.high) = (line.low + up, line.high + up);
            self.solids.place(which, part, frame.place);
        }
        let slow = velocity.length() < 0.35 && spin.length() < 0.9;
        let worn = trip.steps > WORN_OUT || (trip.steps > TIRED || crowd) && slow;
        if worn && !sleeps {
            self.solids.lull(which, part);
            sleeps = true;
        }
        // What stops it at once is heard; its own weight does not count.
        let change = velocity - trip.velocity + Vec3::Y * HEAVY * DT;
        if trip.steps > 1 && trip.hush == 0 && change.length() > HEARD {
            trip.hush = AGAIN;
            let pieces = model.pieces().iter();
            let matter = pieces.map(|one| one.matter).next();
            events.push(ThingEvent::Knocked {
                thing: which,
                at: middle,
                matter: matter.unwrap_or(Matter::Other),
                hard: change.length(),
            });
        }
        trip.velocity = velocity;
        let now = Part {
            pieces,
            frame,
            velocity,
            spin,
            rests: sleeps,
            outline,
        };
        let rooted = thing.manner().gives;
        let away = world.things_mut().away_mut().entry(which).or_default();
        if let Some(part) = away.parts.get_mut(part) {
            *part = now;
        } else if away.parts.is_empty() && rooted == Gives::Free {
            (away.torn, away.parts) = (true, vec![now]);
        }
        !sleeps
    }

    /// Of what has moved, one thing at a time is looked at: if nobody can see
    /// it, nor where it was, it is there again as the map has it.
    fn send_home(
        &mut self,
        world: &mut World,
        people: &[Vec2],
        eyes: &[Vec3],
        events: &mut Vec<ThingEvent>,
    ) {
        let away = world.things().away();
        let next = away.range(self.stir.last + 1..).next();
        let Some((which, away)) = next.or_else(|| away.iter().next()) else {
            return;
        };
        let (which, things) = (*which, world.things());
        self.stir.last = which;
        let Some((thing, model)) = things.thing(which).zip(things.model(which)) else {
            return;
        };
        if away.quiet < QUIET || away.moves() {
            return;
        }
        let home = thing.home();
        let mut places = vec![home];
        places.extend(away.parts.iter().map(|part| part.frame));
        let (reach, tall) = (model.reach(), model.tall());
        let near_by = people
            .iter()
            .any(|one| one.distance(to_plan(home.out(model.middle()))) < APART + reach);
        let unseen = || {
            places.iter().all(|place| {
                let middle = place.out(model.middle());
                eyes.iter()
                    .all(|eye| is_unseen(world, *eye, middle, reach, tall))
            })
        };
        // Something else may be lying where it was.
        let taken = || {
            let middle = to_plan(home.out(model.middle()));
            things.away().iter().any(|(other, away)| {
                *other != which
                    && away.parts.iter().any(|part| {
                        let outline = part.outline.as_ref();
                        outline.is_some_and(|one| one.free_of(middle, reach.min(0.6)).is_some())
                    })
            })
        };
        if near_by || taken() || !unseen() {
            return;
        }
        self.solids.lift_all(which);
        self.stir.trips.retain(|trip| trip.which != which);
        world.things_mut().put_back(which);
        events.push(ThingEvent::Back { thing: which });
        let square = square_of(to_plan(
            home.out(
                world
                    .things()
                    .model(which)
                    .map_or(Vec3::ZERO, Model::middle),
            ),
        ));
        if self.squares.contains(&square) {
            self.set_out_one(world, square, which);
        }
    }

    /// Only one thing of a square that is already here.
    fn set_out_one(&mut self, world: &World, square: Square, which: Which) {
        if !self.solids.kept().contains_key(&which) {
            self.set_out_some(world, square, |one| one == which);
        }
    }

    /// How many parts are moving, and the most that ever were at once.
    pub fn moving(&self) -> (usize, usize) {
        (self.stir.trips.len(), self.stir.most)
    }
}

/// Whether from here something would not be seen to change: it is far, or
/// the houses hide it, its foot, its middle and its top.
fn is_unseen(world: &World, eye: Vec3, middle: Vec3, reach: f32, tall: f32) -> bool {
    let far = eye.distance(middle) - reach;
    if far > OPEN_FROM.max(tall * TALL_FROM) {
        return true;
    }
    far > HIDDEN_FROM
        && [-0.8, 0.0, 0.9].iter().all(|part| {
            let point = middle + Vec3::Y * reach * part;
            !world.solid().is_clear(eye, point)
        })
}

/// How far up something has to go that has ended under the city, pressed down
/// by a car: where it is lowest the ground is over it.
fn sunk(world: &World, line: &Outline) -> Option<f32> {
    let ground = world.walkable().terrain().height_at(line.foot);
    if line.low > ground - SUNK {
        return None;
    }
    // In a dig, or at the bottom of a river, the floor is lower.
    let down = Ray::new(to_world(line.foot, line.high + 0.3), Vec3::NEG_Y)?;
    let floor = world.solid().first_hit(&down, DEEPEST);
    let floor = floor.map_or(ground, |hit| hit.point.y);
    (line.low < floor - SUNK).then_some(floor - line.low + 0.02)
}
