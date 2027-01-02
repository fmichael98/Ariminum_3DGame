//! Four wheels that follow the ground, and the springs the body sits on.
//!
//! A wheel does not see a kerb as a wall: it is round, and feels what is
//! ahead before it is under it. Springs are stiff; they go in against a
//! damper that lets them, and come out against one that hardly does: what a
//! landing presses stays pressed, and the body does not hop.

use glam::{Vec2, Vec3};

use super::{CLIMB, Car, HEAVY, LIES};
use crate::around::Push;
use crate::math::{facing, lerp, to_plan, to_world};
use crate::units::DT;
use crate::world::World;

/// Stiffness of a spring over the mass it carries: two nods a second.
const SPRING: f32 = 170.0;
/// Its dampers: going in, past how quickly the one that goes in gives way and
/// how much of it is left then, and coming out. Critical would be 26.
const GOES_IN: f32 = 11.0;
const GIVES_FROM: f32 = 1.2;
const GIVES: f32 = 0.3;
const COMES_OUT: f32 = 24.0;
/// How far a spring gives before the stop, from where it rests, and how far
/// the stop does.
const TRAVEL: f32 = 0.14;
const STOP: f32 = 0.08;
/// How many times stiffer the stop is; it gives back little of it.
const STOP_STIFF: f32 = 9.0;
const GIVES_BACK: f32 = 0.15;
/// The most a spring ever pushes, over its share of the weight.
const MOST: f32 = 6.0;
/// A kerb taken fast comes up at once: past this, in metres per second, it is
/// the tyre that gives and not the damper that feels it.
const FELT_UP_TO: f32 = 2.5;
/// The bar between the two wheels of an axle: a part of a spring.
const BAR: f32 = 0.45;
/// The tyre, as it rolls over an edge: rounder than it is, so that it gets on
/// what is higher than its middle; and where under it the ground is felt.
const ROUND: f32 = 0.44;
const FEELS: [f32; 9] = [0.0, 0.12, 0.22, 0.30, 0.36, 0.41, -0.12, -0.22, -0.30];
/// How much speed a metre climbed by one wheel takes off.
const CLIMB_COSTS: f32 = 0.11;
/// Dragged sideways faster than this, a wheel that in a step would climb more
/// than this trips on it, and on this much it stops there.
const TRIPS_FROM: f32 = 2.5;
const TRIPS_OVER: f32 = 0.03;
const TRIPS_ALL: f32 = 0.12;
/// A wheel this near the ground, in a bend taken braking, still counts as if
/// it touched: in the air is after a jump, not when the body leans.
const NEARLY: f32 = 0.09;
/// Just off the ground, nearer than this, it is pulled back to it, this hard:
/// wheels keep to the road over a hump, and leave it only from a real ramp.
const HUGS_WITHIN: f32 = 0.22;
const HUGS: f32 = 9.0;

/// What is under a wheel: the bare ground as a plane, and how much higher
/// what lies on it is, at the last step and at this one.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Ground {
    at: Vec2,
    height: f32,
    slope: Vec2,
    lumps: [f32; 2],
}

impl Ground {
    pub(super) fn under(world: &World, at: Vec2, height: f32) -> Self {
        let bare = world.walkable().terrain().height_at(at);
        Self {
            at,
            height: bare,
            slope: slope(world, at),
            lumps: [height - bare; 2],
        }
    }

    pub(super) fn words(&self) -> [f32; 7] {
        let Self {
            at,
            height,
            slope,
            lumps,
        } = self;
        [at.x, at.y, *height, slope.x, slope.y, lumps[0], lumps[1]]
    }

    pub(super) fn from_words(words: [f32; 7]) -> Self {
        let [x, y, height, east, north, before, now] = words;
        Self {
            at: Vec2::new(x, y),
            height,
            slope: Vec2::new(east, north),
            lumps: [before, now],
        }
    }

    /// How high it is at a point, this part of the step gone.
    fn height(&self, at: Vec2, part: f32) -> f32 {
        let lump = lerp(self.lumps[0], self.lumps[1], part);
        self.height + self.slope.dot(at - self.at) + lump
    }

    fn normal(&self) -> Vec3 {
        to_world(-self.slope, 1.0).normalize_or(Vec3::Y)
    }
}

fn slope(world: &World, at: Vec2) -> Vec2 {
    let ground = world.walkable().terrain();
    let along = |way: Vec2| (ground.height_at(at + way) - ground.height_at(at - way)) * 2.0;
    Vec2::new(along(Vec2::X * 0.25), along(Vec2::Y * 0.25))
}

impl Car {
    /// What is under each wheel now.
    pub(super) fn feel_the_ground(&mut self, world: &World) {
        let velocity = self.velocity();
        let along = if velocity.length() > 1.0 {
            velocity.normalize_or_zero()
        } else {
            facing(self.yaw)
        };
        let bare = world.walkable().terrain();
        for index in 0..4 {
            let foot = self.wheel_foot(index);
            let at = to_plan(foot);
            let wheel = &mut self.wheels[index];
            // A wheel in the air looks for the ground from where it is.
            let stands = if wheel.is_down() {
                wheel.ground.height(at, 1.0).max(foot.y)
            } else {
                foot.y
            };
            let middle = world.rolled(at, stands, CLIMB);
            wheel.matter = Some(middle.matter);
            let mut lump = f32::NEG_INFINITY;
            for ahead in FEELS {
                let point = at + along * ahead;
                let under = if ahead == 0.0 {
                    middle
                } else {
                    world.rolled(point, stands, CLIMB)
                };
                let drop = ROUND - (ROUND * ROUND - ahead * ahead).max(0.0).sqrt();
                lump = lump.max(under.height - bare.height_at(point) - drop);
            }
            let before = if wheel.is_down() {
                wheel.ground.lumps[1]
            } else {
                lump
            };
            let climbed = (lump - before).max(0.0);
            self.mass.velocity *= 1.0 - (climbed * CLIMB_COSTS).min(0.2);
            self.trip(foot, climbed);
            self.wheels[index].ground = Ground {
                at,
                height: bare.height_at(at),
                slope: slope(world, at),
                lumps: [before, lump],
            };
        }
    }

    /// A wheel rolls up a kerb, but dragged sideways against one it stops
    /// there, low down, and the rest goes on: it is how cars turn over.
    fn trip(&mut self, foot: Vec3, climbed: f32) {
        if climbed < TRIPS_OVER {
            return;
        }
        let arm = foot - self.mass.place;
        let right = self.mass.turn.right();
        let aside = self.mass.speed_at(arm).dot(right);
        if aside.abs() > TRIPS_FROM {
            let part = (climbed / TRIPS_ALL).min(1.0);
            self.mass.slow_at(arm, right * -aside.signum(), part);
        }
    }

    /// The springs push the body up, this part of the step gone; says how
    /// fast one of them hit its stop.
    pub(super) fn press(&mut self, part: f32, push: &mut Push) -> f32 {
        let up = self.mass.turn.up();
        let rest = HEAVY / SPRING;
        let (mut hardest, mut nearest) = (0.0_f32, f32::MAX);
        let mut forces = [0.0_f32; 4];
        for (index, force) in forces.iter_mut().enumerate() {
            let foot = self.wheel_foot(index);
            let wheel = &mut self.wheels[index];
            let ground = wheel.ground;
            let normal = ground.normal();
            let stands = up.dot(normal);
            if stands < LIES {
                (wheel.load, wheel.pressed, wheel.grips) = (0.0, -rest, false);
                continue;
            }
            let over = (ground.height(to_plan(foot), part) - foot.y) * normal.y / stands;
            let arm = foot - self.mass.place;
            let rises = (ground.lumps[1] - ground.lumps[0]) / DT;
            let falls = -self.mass.speed_at(arm).dot(normal) / stands;
            nearest = nearest.min(-over);
            *force = spring(over, falls + rises.clamp(-FELT_UP_TO, FELT_UP_TO));
            if over > TRAVEL {
                hardest = hardest.max(falls);
            }
            if over > TRAVEL + STOP {
                // All the way in: now it is the body that is on the ground.
                self.mass.place += normal * (over - TRAVEL - STOP) * stands;
                self.mass.stop_at(arm, normal);
            }
            wheel.grips = over > -rest - NEARLY;
            wheel.pressed = over.clamp(-rest, TRAVEL + STOP);
        }
        for [left, right] in [[0, 1], [2, 3]] {
            let lean = self.wheels[left].pressed - self.wheels[right].pressed;
            let bar = lean * SPRING * BAR;
            if forces[left] > 0.0 && forces[right] > 0.0 {
                forces[left] = (forces[left] + bar).max(0.0);
                forces[right] = (forces[right] - bar).max(0.0);
            }
        }
        for (index, force) in forces.into_iter().enumerate() {
            let arm = self.wheel_foot(index) - self.mass.place;
            let wheel = &mut self.wheels[index];
            wheel.load = force / HEAVY;
            push.at(arm, wheel.ground.normal() * force / 4.0);
        }
        let flies = forces.iter().all(|force| *force <= 0.0);
        if flies && up.y > 0.85 && (rest..rest + HUGS_WITHIN).contains(&nearest) {
            push.force.y -= HUGS;
        }
        hardest
    }

    /// The slope of the ground as the wheels feel it all together.
    pub(super) fn under(&self) -> Vec3 {
        let all = self.wheels.iter().map(|wheel| wheel.ground.normal());
        all.sum::<Vec3>().normalize_or(Vec3::Y)
    }
}

/// How hard a spring pushes, pressed this much from where it rests and going
/// in this fast.
fn spring(pressed: f32, speed: f32) -> f32 {
    let rest = HEAVY / SPRING;
    if pressed < -rest {
        return 0.0;
    }
    let damped = if speed > 0.0 {
        let quick = speed.min(GIVES_FROM) + (speed - GIVES_FROM).max(0.0) * GIVES;
        quick * GOES_IN
    } else {
        speed * COMES_OUT
    };
    let past = (pressed - TRAVEL).max(0.0);
    let stop = past * SPRING * STOP_STIFF * if speed > 0.0 { 1.0 } else { GIVES_BACK };
    (SPRING * (pressed + rest) + damped + stop).clamp(0.0, MOST * HEAVY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spring_goes_in_and_hardly_comes_out() {
        assert!(
            (spring(0.0, 0.0) - HEAVY).abs() < 1e-3,
            "at rest it carries"
        );
        assert_eq!(spring(-0.2, 3.0), 0.0, "in the air it does nothing");
        assert!(spring(0.1, 2.0) > spring(0.1, 0.0));
        // Pressed to the stop, this is the most it gives back.
        assert_eq!(spring(TRAVEL, -1.7), 0.0);
        let (goes_in, comes_out) = (spring(TRAVEL + 0.04, 1.0), spring(TRAVEL + 0.04, -1.0));
        assert!(goes_in > 2.5 * comes_out, "{goes_in} and {comes_out}");
    }
}
