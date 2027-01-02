//! The things of the street in the solver: those that stand are walls until a
//! blow tears them away, the others are bodies that sleep until something
//! touches them.

use glam::Vec3;
use rapier3d::parry::bounding_volume::BoundingVolume as _;
use rapier3d::parry::query::contact;
use rapier3d::prelude::{
    CoefficientCombineRule, Collider, ColliderBuilder, ColliderHandle, Group, Pose,
    RigidBodyBuilder, RigidBodyHandle,
};

use super::{
    BOUNCES, CAR, CITY, LOOSE, Mass, Push, Ride, SCRAPES, SWEEPER, Solids, pose_of, touches,
};
use crate::around::reached;
use crate::car::HEAVY;
use crate::rng::DetRng;
use crate::things::manners::{BENDS_FROM, CAR_WEIGHS, Gives, MOST_BENT, SHATTERS_AT};
use crate::things::shape::{Lump, Outline};
use crate::things::{Apart, Frame, Model, Role, Thing, Which};
use crate::turn::Turn;
use crate::walkable::{Datum, Obstacle};

/// How things bounce.
const SPRINGS_BACK: f32 = 0.12;
/// What of their turning and going they lose every second.
const STILLS: (f32, f32) = (0.3, 0.7);
/// Lighter than this, in kilogrammes, a thing is kicked and not only pushed.
const KICKED: f32 = 35.0;
/// Nothing goes faster than this, nor turns faster.
const FASTEST: (f32, f32) = (26.0, 16.0);
/// A car that pushes and is slower than this is held by something; having
/// been held this long (seconds) it goes through what is loose and holds it,
/// for this many steps.
const HELD_BELOW: f32 = 0.7;
const HELD_FOR: f32 = 0.7;
const PASSES_FOR: u32 = 150;
/// More things than this are a crowd.
const MANY: usize = 10;
/// The thinnest wall a thing that is no closed ring is made of.
const THIN: f32 = 0.05;

/// A loose body: some pieces of a thing, that go together.
#[derive(Debug)]
pub(in crate::around) struct Moving {
    body: RigidBodyHandle,
    shells: Vec<ColliderHandle>,
    /// For how many steps the car still goes through it.
    passes: u32,
    /// Nothing has knocked it yet.
    fresh: bool,
}

/// What of a thing is in the solver.
#[derive(Debug, Default)]
pub(in crate::around) struct Kept {
    /// What is a wall.
    standing: Vec<ColliderHandle>,
    /// What is loose, by the number of the part.
    pub(in crate::around) parts: Vec<Option<Moving>>,
    /// How far it is bent.
    bent: f32,
}

impl Kept {
    /// Whether nothing of it is here any more.
    pub(in crate::around) fn is_empty(&self) -> bool {
        self.standing.is_empty() && self.parts.iter().all(Option::is_none)
    }
}

/// What a blow did.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::around) enum Deed {
    /// It was knocked, this hard: it stays as it is.
    Knocked {
        /// Where.
        at: Vec3,
        /// In metres per second.
        hard: f32,
    },
    /// It is bent, and stays so.
    Bent {
        /// Where.
        at: Vec3,
        /// How the whole is turned now.
        turn: Turn,
    },
    /// It has left its place, or gone to pieces.
    Torn {
        /// Where.
        at: Vec3,
        /// What is left.
        apart: Apart,
    },
}

/// A lump as the solver wants it.
fn shell(lump: &Lump) -> Option<ColliderBuilder> {
    ColliderBuilder::convex_hull(lump).or_else(|| {
        let low = lump.iter().copied().reduce(Vec3::min)?;
        let high = lump.iter().copied().reduce(Vec3::max)?;
        let half = ((high - low) / 2.0).max(Vec3::splat(0.02));
        let middle = (low + high) / 2.0;
        Some(ColliderBuilder::cuboid(half.x, half.y, half.z).translation(middle))
    })
}

/// The walls of a thing that stands: a prism for each closed ring of its
/// sides, a thin slab for the others.
fn walls(sides: &[Obstacle], ground: f32) -> Vec<ColliderBuilder> {
    let mut made = Vec::new();
    let mut ring: Vec<&Obstacle> = Vec::new();
    let heights = |one: &Obstacle| {
        let from = match one.datum {
            Datum::Ground => ground,
            Datum::Sea => 0.0,
        };
        reached(from + one.foot, from + one.top, ground)
    };
    for (at, side) in sides.iter().enumerate() {
        let goes_on = ring
            .last()
            .is_some_and(|last| last.b.distance(side.a) < 0.01);
        if !goes_on {
            ring.clear();
        }
        ring.push(side);
        let closes = ring.len() >= 3 && side.b.distance(ring[0].a) < 0.01;
        let next = sides.get(at + 1);
        let ends = closes || next.is_none_or(|next| side.b.distance(next.a) >= 0.01);
        if !ends {
            continue;
        }
        let Some((low, high)) = heights(ring[0]) else {
            continue;
        };
        if closes {
            let corners = ring
                .iter()
                .flat_map(|one| [low, high].map(|height| crate::math::to_world(one.a, height)));
            made.extend(ColliderBuilder::convex_hull(&corners.collect::<Vec<_>>()));
        } else {
            for one in &ring {
                let along = (one.b - one.a).normalize_or_zero().perp() * (THIN / 2.0);
                let corners = [one.a - along, one.a + along, one.b - along, one.b + along];
                let corners = corners
                    .iter()
                    .flat_map(|at| [low, high].map(|height| crate::math::to_world(*at, height)));
                made.extend(ColliderBuilder::convex_hull(&corners.collect::<Vec<_>>()));
            }
        }
        ring.clear();
    }
    made
}

impl Solids {
    /// From now on the things are these.
    pub(in crate::around) fn know(&mut self, home: &alloc::sync::Arc<crate::things::Home>) {
        if !alloc::sync::Arc::ptr_eq(&self.home, home) {
            self.home = alloc::sync::Arc::clone(home);
        }
    }

    /// The things that have something here.
    pub(in crate::around) fn kept(&self) -> &alloc::collections::BTreeMap<Which, Kept> {
        &self.kept
    }

    /// What was done to the things since the last time.
    pub(in crate::around) fn deeds(&mut self) -> Vec<(Which, Deed)> {
        core::mem::take(&mut self.deeds)
    }

    /// A thing that stands where the map has put it is here as a wall.
    pub(in crate::around) fn stand(&mut self, which: Which, ground: f32, bent: f32) {
        let Some(thing) = self.home.thing(which) else {
            return;
        };
        let inside = self.inside.get_or_insert_with(super::Inside::new);
        let standing = walls(&thing.facts().sides, ground)
            .into_iter()
            .map(|one| {
                let one = one.friction(SCRAPES).restitution(BOUNCES);
                let one = one.collision_groups(touches(CITY, Group::ALL));
                inside.world.insert_collider(one, None)
            })
            .collect();
        let kept = self.kept.entry(which).or_default();
        kept.standing = standing;
        kept.bent = bent;
    }

    /// Some pieces of a thing are here, loose: at rest, unless they move.
    pub(in crate::around) fn lay(
        &mut self,
        which: Which,
        part: usize,
        pieces: u32,
        frame: &Frame,
        (velocity, spin): (Vec3, Vec3),
        rests: bool,
    ) {
        let (Some(thing), Some(model)) = (self.home.thing(which), self.home.model(which)) else {
            return;
        };
        let lumps = lumps(thing, model, pieces);
        let weight: f32 = lumps.iter().map(|(_, weight)| weight).sum();
        let body = RigidBodyBuilder::dynamic()
            .pose(pose_of(frame))
            .linvel(velocity)
            .angvel(spin)
            .linear_damping(STILLS.0)
            .angular_damping(STILLS.1)
            .soft_ccd_prediction(0.25)
            .sleeping(rests)
            // What is light is moved by all the rest and moves none of it: a
            // chair between a car and a wall does not hold the car.
            .dominance_group(if weight * CAR_WEIGHS < KICKED { -1 } else { 0 });
        let inside = self.inside.get_or_insert_with(super::Inside::new);
        inside.expect_loose();
        let body = inside.world.insert_body(body);
        let mut shells = Vec::new();
        for (lump, weight) in lumps {
            let Some(shell) = shell(lump) else { continue };
            let shell = shell
                .mass(weight)
                .friction(thing.manner().slides)
                .friction_combine_rule(CoefficientCombineRule::Min)
                .restitution(SPRINGS_BACK)
                .collision_groups(touches(LOOSE, Group::ALL))
                .user_data(u128::from(which) + 1);
            shells.push(inside.world.insert_collider(shell, Some(body)));
        }
        let kept = self.kept.entry(which).or_default();
        while kept.parts.len() <= part {
            kept.parts.push(None);
        }
        kept.parts[part] = Some(Moving {
            body,
            shells,
            passes: 0,
            fresh: rests,
        });
    }

    /// Nothing of a thing that stands is here any more.
    pub(in crate::around) fn lift_standing(&mut self, which: Which) {
        let Some(kept) = self.kept.get_mut(&which) else {
            return;
        };
        let standing = core::mem::take(&mut kept.standing);
        if let Some(inside) = &mut self.inside {
            for one in standing {
                inside.world.remove_collider(one);
            }
        }
        if kept.is_empty() {
            self.kept.remove(&which);
        }
    }

    /// A loose part is here no more.
    pub(in crate::around) fn lift(&mut self, which: Which, part: usize) {
        let Some(kept) = self.kept.get_mut(&which) else {
            return;
        };
        let moving = kept.parts.get_mut(part).and_then(Option::take);
        if let (Some(moving), Some(inside)) = (moving, &mut self.inside) {
            inside.world.remove_body(moving.body);
        }
        if kept.is_empty() {
            self.kept.remove(&which);
        }
    }

    /// Nothing of a thing is here any more.
    pub(in crate::around) fn lift_all(&mut self, which: Which) {
        for part in 0..self.kept.get(&which).map_or(0, |kept| kept.parts.len()) {
            self.lift(which, part);
        }
        self.lift_standing(which);
    }

    /// Where a loose part is, how it moves, and whether it sleeps.
    pub(in crate::around) fn look(
        &self,
        which: Which,
        part: usize,
    ) -> Option<(Frame, Vec3, Vec3, bool)> {
        let moving = self.kept.get(&which)?.parts.get(part)?.as_ref()?;
        let body = self.inside.as_ref()?.world.bodies.get(moving.body)?;
        let frame = Frame {
            place: body.translation(),
            turn: Turn::from_xyzw(body.rotation().to_array()),
        };
        Some((frame, body.linvel(), body.angvel(), body.is_sleeping()))
    }

    fn moving(&mut self, which: Which, part: usize) -> Option<&mut rapier3d::prelude::RigidBody> {
        let body = self.kept.get(&which)?.parts.get(part)?.as_ref()?.body;
        self.inside.as_mut()?.world.bodies.get_mut(body)
    }

    /// A part lies still again: the next blow is a first one.
    pub(in crate::around) fn freshen(&mut self, which: Which, part: usize) {
        let kept = self.kept.get_mut(&which);
        if let Some(Some(moving)) = kept.and_then(|kept| kept.parts.get_mut(part)) {
            moving.fresh = true;
        }
    }

    /// Puts a loose part to sleep where it is.
    pub(in crate::around) fn lull(&mut self, which: Which, part: usize) {
        if let Some(body) = self.moving(which, part) {
            body.set_linvel(Vec3::ZERO, false);
            body.set_angvel(Vec3::ZERO, false);
            body.sleep();
        }
    }

    /// Nothing goes faster than it should.
    pub(in crate::around) fn hold_back(&mut self, which: Which, part: usize) {
        if let Some(body) = self.moving(which, part) {
            let (velocity, spin) = (body.linvel(), body.angvel());
            if velocity.length() > FASTEST.0 {
                body.set_linvel(velocity.clamp_length_max(FASTEST.0), true);
            }
            if spin.length() > FASTEST.1 {
                body.set_angvel(spin.clamp_length_max(FASTEST.1), true);
            }
        }
    }

    /// Puts a part that has gone where it should not somewhere else, still.
    pub(in crate::around) fn place(&mut self, which: Which, part: usize, at: Vec3) {
        if let Some(body) = self.moving(which, part) {
            body.set_translation(at, true);
            body.set_linvel(Vec3::ZERO, true);
            body.set_angvel(Vec3::ZERO, true);
        }
    }

    /// Knocks a part: so many newtons for a second, over the weight of a car.
    pub(in crate::around) fn knock(&mut self, which: Which, part: usize, at: Vec3, by: Vec3) {
        if let Some(body) = self.moving(which, part) {
            body.apply_impulse_at_point(by, at, true);
        }
    }

    /// Pushes a part at a point until it goes this way at a pace, with no
    /// more than this impulse.
    pub(in crate::around) fn push(
        &mut self,
        which: Which,
        part: usize,
        at: Vec3,
        way: Vec3,
        (pace, most): (f32, f32),
    ) {
        if let Some(body) = self.moving(which, part) {
            let lacks = pace - body.velocity_at_point(at).dot(way);
            let asks = (lacks * body.mass()).clamp(0.0, most);
            if asks > 0.0 {
                body.apply_impulse_at_point(way * asks, at, true);
            }
        }
    }

    /// What weighs a part, in cars, and where its middle is.
    pub(in crate::around) fn weight(&self, which: Which, part: usize) -> Option<(f32, Vec3)> {
        let moving = self.kept.get(&which)?.parts.get(part)?.as_ref()?;
        let body = self.inside.as_ref()?.world.bodies.get(moving.body)?;
        Some((body.mass(), body.center_of_mass()))
    }

    /// The pieces of a thing leave their place: what stood is a wall no more,
    /// and every part goes on its own, `thrown` like this.
    pub(in crate::around) fn tear(
        &mut self,
        which: Which,
        at: Vec3,
        breaks: bool,
        from: &Frame,
        thrown: impl Fn(u32, usize) -> (Vec3, Vec3),
    ) {
        let Some(model) = self.home.model(which) else {
            return;
        };
        let apart = model.apart(breaks);
        self.lift_all(which);
        for (part, pieces) in apart.parts.iter().enumerate() {
            self.lay(which, part, *pieces, from, thrown(*pieces, part), false);
        }
        self.deeds.push((which, Deed::Torn { at, apart }));
    }

    /// Before an instant of the car: what is about to be hit hard enough gives
    /// way at once, and takes its part of the speed.
    pub(super) fn strike(&mut self, mass: &mut Mass, seconds: f32) {
        let reach = mass.speed_at(mass.turn.ahead() * 2.2).length() * seconds * 1.5 + 0.03;
        let Some(ride) = self.inside.as_mut().and_then(|inside| inside.ride()) else {
            return;
        };
        let near: Vec<Which> = self
            .kept
            .iter()
            .filter(|(which, kept)| {
                let fresh = kept.parts.iter().flatten().any(|one| one.fresh);
                (fresh || !kept.standing.is_empty())
                    && self.home.thing(**which).is_some_and(|thing| {
                        let sides = thing.facts().sides.iter();
                        let wide = sides.map(|one| (one.a, one.b)).any(|(a, b)| {
                            let at = crate::math::to_plan(mass.place);
                            crate::math::closest_on_segment(at, a, b).distance(at) < 2.9 + reach
                        });
                        wide || thing.home().place.distance(mass.place) < 3.5 + reach
                    })
            })
            .map(|(which, _)| *which)
            .collect();
        for which in near {
            if let Some((point, normal)) = self.about_to_touch(which, ride.shell, mass, reach) {
                self.hit(which, mass, point, normal);
            }
        }
        for (which, point, normal) in self.about_to_press(&ride, mass, reach) {
            self.hit(which, mass, point, normal);
        }
    }

    /// The things that stand in the way of something heavy the car has before
    /// it: the blow goes through, and a bin does not stop a car because there
    /// is a rack between them.
    fn about_to_press(&self, ride: &Ride, mass: &Mass, reach: f32) -> Vec<(Which, Vec3, Vec3)> {
        let Some(world) = self.inside.as_ref().map(|inside| &inside.world) else {
            return Vec::new();
        };
        let pose: Pose = pose_of(&Frame {
            place: mass.place,
            turn: mass.turn,
        });
        let fronts: Vec<&Collider> = [Some(ride.shell), ride.sweeper]
            .into_iter()
            .flatten()
            .filter_map(|one| world.colliders.get(one))
            .collect();
        let mut pressed: Vec<(Which, Vec3, Vec3)> = Vec::new();
        for (loose, kept) in &self.kept {
            let wide = self.home.model(*loose).map_or(0.0, Model::reach);
            for moving in kept.parts.iter().flatten() {
                // What is light never holds the car.
                let heavy = world.bodies.get(moving.body).is_some_and(|body| {
                    body.dominance_group() == 0
                        && body.center_of_mass().distance(mass.place) < 3.0 + wide + reach
                });
                if !heavy || moving.passes > 0 {
                    continue;
                }
                let shells = || {
                    let shells = moving.shells.iter();
                    shells.filter_map(|one| world.colliders.get(*one))
                };
                let pushed = shells().find_map(|one| {
                    fronts.iter().find_map(|front| {
                        contact(&pose, front.shape(), one.position(), one.shape(), reach)
                            .ok()
                            .flatten()
                    })
                });
                let Some(pushed) = pushed else { continue };
                for (which, kept) in &self.kept {
                    let met = kept
                        .standing
                        .iter()
                        .filter_map(|one| world.colliders.get(*one))
                        .filter_map(|wall| {
                            let near = wall.compute_aabb().loosened(reach);
                            shells()
                                .filter(|one| near.intersects(&one.compute_aabb()))
                                .find_map(|one| {
                                    contact(
                                        one.position(),
                                        one.shape(),
                                        wall.position(),
                                        wall.shape(),
                                        reach,
                                    )
                                    .ok()
                                    .flatten()
                                })
                        })
                        .find(|met| met.normal1.dot(pushed.normal1) > 0.3);
                    if let Some(met) = met
                        && !pressed.iter().any(|(one, ..)| one == which)
                    {
                        pressed.push((*which, met.point1, met.normal1));
                    }
                }
            }
        }
        pressed
    }

    /// Where the car is about to touch a thing, and which way it is from there.
    fn about_to_touch(
        &self,
        which: Which,
        shell: ColliderHandle,
        mass: &Mass,
        reach: f32,
    ) -> Option<(Vec3, Vec3)> {
        let world = &self.inside.as_ref()?.world;
        let kept = self.kept.get(&which)?;
        let shell = world.colliders.get(shell)?;
        let pose: Pose = pose_of(&Frame {
            place: mass.place,
            turn: mass.turn,
        });
        let fresh = kept.parts.iter().flatten().filter(|one| one.fresh);
        kept.standing
            .iter()
            .chain(fresh.flat_map(|one| &one.shells))
            .filter_map(|one| world.colliders.get(*one))
            .filter_map(|one| {
                contact(&pose, shell.shape(), one.position(), one.shape(), reach)
                    .ok()
                    .flatten()
            })
            .min_by(|one, other| one.dist.total_cmp(&other.dist))
            .map(|contact| (contact.point1, contact.normal1))
    }

    /// The car hits a thing that is still in its place.
    fn hit(&mut self, which: Which, mass: &mut Mass, at: Vec3, normal: Vec3) {
        let (Some(thing), Some(model)) = (self.home.thing(which), self.home.model(which)) else {
            return;
        };
        let (manner, home, tall) = (*thing.manner(), thing.home(), model.tall());
        let weight: f32 = model.pieces().iter().map(|one| thing.weight(one)).sum();
        let arm = at - mass.place;
        let hard = mass.speed_at(arm).dot(normal);
        if hard < 0.3 {
            return;
        }
        let way = normal.with_y(0.0).normalize_or(mass.turn.ahead());
        let bent = self.kept.get(&which).map_or(0.0, |kept| kept.bent);
        let leant = |angle: f32| Turn::about(Vec3::Y.cross(way), angle).then(home.turn);
        match manner.gives {
            Gives::At(_) => {
                let Some(torn_at) = manner.torn_at() else {
                    return;
                };
                if hard >= torn_at {
                    mass.slow_at(arm, -normal, manner.takes);
                    let from = Frame {
                        turn: if bent > 0.0 { leant(bent) } else { home.turn },
                        place: home.place,
                    };
                    let light = weight * CAR_WEIGHS < KICKED;
                    let goes = hard * (1.0 - manner.takes);
                    // It falls ahead and to the side it was hit on: what is
                    // tall clears the car, and does not ride on its roof.
                    let right = way.cross(Vec3::Y);
                    let off = arm.dot(right);
                    let side = if off.abs() > 0.05 {
                        off.signum()
                    } else if which.is_multiple_of(2) {
                        1.0
                    } else {
                        -1.0
                    };
                    let aside = right * side;
                    self.tear(which, at, false, &from, |_, part| {
                        let (speed, lift, leans) = if light {
                            (goes * 0.95, 0.6 + hard * 0.1, 0.9)
                        } else {
                            (goes * 1.05, 0.9, 0.35)
                        };
                        // The cloth of an umbrella is lighter still.
                        let lift = if part == 0 { lift } else { lift + 1.2 };
                        let over = (way * leans + aside * (1.2 - leans)).normalize_or(way);
                        let turns = (goes * 0.5).clamp(1.5, 7.0) / (tall * 0.5).max(0.8);
                        let velocity = way * speed + aside * (1.0 + goes * 0.12) + Vec3::Y * lift;
                        (velocity, Vec3::Y.cross(over) * turns)
                    });
                } else if hard >= torn_at * BENDS_FROM {
                    let part = (hard / torn_at - BENDS_FROM) / (1.0 - BENDS_FROM);
                    let angle = MOST_BENT * (0.25 + 0.75 * part);
                    if angle > bent + 0.02 {
                        if let Some(kept) = self.kept.get_mut(&which) {
                            kept.bent = angle;
                        }
                        let turn = leant(angle);
                        self.deeds.push((which, Deed::Bent { at, turn }));
                    }
                }
            }
            Gives::Free => {
                let brittle = model.pieces().iter().any(|one| one.role == Role::Pot);
                let heavy = weight / (1.0 + weight);
                if brittle && hard > SHATTERS_AT {
                    mass.slow_at(arm, -normal, (heavy * 1.2 + manner.takes).min(0.5));
                    let goes = way * hard * 0.5 + Vec3::Y * 1.5;
                    let over = Vec3::Y.cross(way) * 2.0;
                    self.tear(which, at, true, &home, |_, _| (goes, over));
                } else if hard > 1.5 {
                    mass.slow_at(arm, -normal, manner.takes);
                    self.kick(which, mass, (at, way), hard, weight);
                    self.deeds.push((which, Deed::Knocked { at, hard }));
                }
            }
            Gives::Never | Gives::Yields => {}
        }
    }

    /// A light thing that is hit flies: away, up, and to the side it is on.
    fn kick(&mut self, which: Which, mass: &Mass, (at, way): (Vec3, Vec3), hard: f32, weight: f32) {
        let mut rng = DetRng::new(u64::from(which) ^ u64::from(hard.to_bits()));
        let light = weight * CAR_WEIGHS < KICKED;
        let aside = mass.turn.right() * (at - mass.place).dot(mass.turn.right());
        let Some(kept) = self.kept.get_mut(&which) else {
            return;
        };
        let mut bodies = Vec::new();
        for one in kept.parts.iter_mut().flatten() {
            one.fresh = false;
            bodies.push(one.body);
        }
        if !light {
            return;
        }
        let Some(inside) = &mut self.inside else {
            return;
        };
        for body in bodies {
            let Some(body) = inside.world.bodies.get_mut(body) else {
                continue;
            };
            let up = Vec3::Y * (0.5 + hard * rng.between(0.08, 0.2));
            let out = aside * hard * rng.between(0.1, 0.3);
            body.set_linvel(way * hard * rng.between(0.95, 1.1) + up + out, true);
            let turns = Vec3::new(
                rng.between(-1.0, 1.0),
                rng.between(-0.6, 0.6),
                rng.between(-1.0, 1.0),
            );
            body.set_angvel(turns * (hard * 0.7).min(FASTEST.1), true);
        }
    }

    /// A car that pushes and does not go on, with something loose against it,
    /// goes through that for a while: nobody is ever held by a chair.
    pub(super) fn get_unstuck(&mut self, mass: &Mass, push: &Push, loose: bool, seconds: f32) {
        let held = loose && mass.velocity.length() < HELD_BELOW;
        // It pushes, or lies on that thing with its wheels in the air.
        let pushes = push.force.with_y(0.0).length() > 1.0 || push.force.y < -HEAVY * 0.6;
        self.jammed = if held && pushes { self.jammed + 1 } else { 0 };
        if (self.jammed as f32) * seconds < HELD_FOR {
            return;
        }
        self.jammed = 0;
        let Some(inside) = &mut self.inside else {
            return;
        };
        let Some(ride) = inside.ride else { return };
        let mut holding: Vec<u128> = Vec::new();
        for part in ride.parts() {
            for pair in inside.world.contact_pairs_with(part) {
                if pair.has_any_active_contact() {
                    for one in [pair.collider1, pair.collider2] {
                        let named = inside
                            .world
                            .colliders
                            .get(one)
                            .map_or(0, |one| one.user_data);
                        holding.push(named);
                    }
                }
            }
        }
        for (which, kept) in &mut self.kept {
            if !holding.contains(&(u128::from(*which) + 1)) {
                continue;
            }
            for moving in kept.parts.iter_mut().flatten() {
                moving.passes = PASSES_FOR;
                let_through(&mut inside.world, moving, true);
            }
        }
    }

    /// So many things are moving: when they are many each is worked out with
    /// less care, and nobody sees it; the car alone is never one of many.
    pub(in crate::around) fn crowd(&mut self, moving: usize) {
        if let Some(inside) = &mut self.inside {
            inside.world.integration_parameters.num_solver_iterations =
                if moving > MANY { 2 } else { 4 };
        }
    }

    /// A step has gone by: what the car was going through is there again.
    pub(in crate::around) fn close_again(&mut self) {
        let Some(inside) = &mut self.inside else {
            return;
        };
        for moving in self.kept.values_mut().flat_map(|kept| &mut kept.parts) {
            if let Some(moving) = moving
                && moving.passes > 0
            {
                moving.passes -= 1;
                if moving.passes == 0 {
                    let_through(&mut inside.world, moving, false);
                }
            }
        }
    }
}

fn let_through(world: &mut rapier3d::prelude::PhysicsWorld, moving: &Moving, through: bool) {
    let whom = if through {
        Group::ALL.difference(CAR.union(SWEEPER))
    } else {
        Group::ALL
    };
    for shell in &moving.shells {
        if let Some(shell) = world.colliders.get_mut(*shell) {
            shell.set_collision_groups(touches(LOOSE, whom));
        }
    }
}

/// The lumps of some pieces with what each weighs; leaves weigh but are not
/// there, unless there is nothing else.
fn lumps<'a>(thing: &Thing, model: &'a Model, pieces: u32) -> Vec<(&'a Lump, f32)> {
    let some = || {
        let all = model.pieces().iter().enumerate();
        all.filter(|(at, _)| pieces & (1 << at) != 0)
            .map(|(_, piece)| piece)
    };
    let hard = some().any(|piece| piece.role != Role::Plant);
    some()
        .filter(|piece| !hard || piece.role != Role::Plant)
        .flat_map(|piece| {
            let lumps = piece.lumps();
            let weight = thing.weight(piece) / lumps.len().max(1) as f32;
            lumps.iter().map(move |lump| (lump, weight))
        })
        .collect()
}

/// What a part stands on: the lowest of its points, as an outline on the plan.
pub(in crate::around) fn base_of(model: &Model, pieces: u32, frame: &Frame) -> Option<Outline> {
    let all = model.pieces().iter().enumerate();
    let points = all
        .filter(|(at, piece)| pieces & (1 << at) != 0 && piece.role != Role::Plant)
        .flat_map(|(_, piece)| piece.lumps().iter().flatten())
        .filter(|point| point.y < 0.08)
        .map(|point| frame.out(*point));
    Outline::around(points)
}
