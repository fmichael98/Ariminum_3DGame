//! Somebody on foot: walking, sprinting, jumping, crouching, sliding.
//!
//! A body advances one step ([`DT`]) at a time. Where it can go is asked to
//! the [`World`]; the speeds are those of a fast shooter, the measures of
//! the body those the map was checked with.

use glam::{Vec2, Vec3};

use crate::math::{approach, facing, right_of, sin_cos, to_world, wrap_angle};
use crate::matter::Matter;
use crate::solid::Ray;
use crate::things::manners::THROUGH_LEAVES;
use crate::units::{Axis, DT, Ticks};
use crate::walkable::{STEP_RISE, Stature};
use crate::world::World;

/// Half the width of a body, in metres.
pub const RADIUS: f32 = 0.32;
/// A body standing, from the feet to the top of the head.
pub const TALL: f32 = 1.8;
/// The same crouched.
pub const CROUCHED: f32 = 1.2;
/// How far the eyes are below the top of the head.
const BROW: f32 = 0.12;
/// Metres per second, walking with a gun ready.
pub const WALK: f32 = 4.8;
/// Sprinting.
pub const SPRINT: f32 = 8.2;
/// Crouched.
pub const CREEP: f32 = 2.2;
/// How much of the pace is left while aiming.
const AIMING_PACE: f32 = 0.6;
/// Speed at the start of a slide.
const SLIDE: f32 = 9.6;
/// How long a slide lasts, and what of the speed is left at its end.
const SLIDE_TIME: Ticks = Ticks::from_centis(65);
const SLIDE_END: f32 = 3.0;
/// Below this speed a sprint is not one yet, and nobody slides.
const SLIDE_FROM: f32 = 6.4;
/// How quickly the legs change the speed, in m/s².
const GRIP: f32 = 45.0;
/// The same in the air.
const AIR_GRIP: f32 = 11.0;
/// Speed upwards of a jump, and gravity: about 85 cm high.
const JUMP: f32 = 4.7;
const GRAVITY: f32 = 13.0;
/// Holding the jump pushes upwards this hard, as long as there is some push
/// left: with all of it, a leap of five metres, six times as high.
const BOOST: f32 = 24.0;
const BOOST_TIME: Ticks = Ticks::from_centis(35);
/// On the ground it comes back, a step of push for every so many steps.
const BOOST_BACK: u16 = 4;
/// How quickly one gets down and up, in metres per second.
const BEND: f32 = 4.5;
/// How quickly the eyes catch up with the feet after a step (per second).
const SETTLE: f32 = 16.0;
/// How far up or down one looks, in radians.
pub const PITCH_LIMIT: f32 = 1.5;
/// Metres between two footsteps.
const STRIDE: f32 = 1.55;
/// Falls faster than this are heard.
const HEARD_FALL: f32 = 2.5;

/// What the legs and the neck are asked to do in one step.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a key, held or not, whatever the others"
)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Moves {
    /// Forwards (+) or backwards (−).
    pub forward: Axis,
    /// To the right (+) or to the left (−).
    pub strafe: Axis,
    /// Sprint, if going forwards.
    pub sprint: bool,
    /// Jump.
    pub jump: bool,
    /// The jump is held: in the air, a short push upwards.
    pub boost: bool,
    /// Begin, or stop, flying through everything.
    pub ghost: bool,
    /// Fly faster (+) or slower (−) from now on, by so many notches.
    pub faster: i32,
    /// Stay down; while sprinting, slide.
    pub crouch: bool,
    /// Radians to turn to the left.
    pub turn: f32,
    /// Radians to look further up.
    pub tilt: f32,
}

/// How fast one flies through things at first, in metres per second; the
/// least and the most it can be made.
const FLIGHT: f32 = 12.0;
const SLOWEST_FLIGHT: f32 = 2.0;
const FASTEST_FLIGHT: f32 = 120.0;
/// How many times faster a notch makes it, and a hurry.
const NOTCH: f32 = 1.25;
const HURRY: f32 = 2.0;
/// Farther than this in a step one goes a piece at a time: nothing is thin
/// enough to be jumped over.
const PIECE: f32 = RADIUS;
/// Nobody pushes harder than this on what is in the way, however fast.
const HARDEST: f32 = 12.0;

/// How a body goes about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gait {
    /// Standing, walking.
    Upright,
    /// Running flat out: no shooting.
    Sprinting,
    /// Down on the heels.
    Crouched,
    /// Sliding along the ground, for this long yet.
    Sliding(Ticks),
    /// Flying through everything.
    Ghost,
}

/// What a body did that can be heard or felt.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stirred {
    /// A foot came down on something.
    Step(Matter),
    /// It left the ground.
    Jumped,
    /// It pushed itself higher in the air.
    Boosted,
    /// It came down on something, this fast (m/s).
    Landed(Matter, f32),
    /// It started to slide on something.
    Slid(Matter),
}

/// See the [module docs](self).
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is true or not whatever the others: a push lasts in the air, a key stays down"
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    at: Vec2,
    /// Metres above the sea.
    feet: f32,
    velocity: Vec2,
    /// Upwards; only in the air.
    rise: f32,
    airborne: bool,
    /// It has just stopped flying, and still goes as fast as it flew.
    flung: bool,
    /// How fast it flies, when it does.
    flight: f32,
    gait: Gait,
    /// Height now: it changes little by little between standing and crouched.
    tall: f32,
    /// How far the eyes still are from where the feet have put them.
    lag: f32,
    yaw: f32,
    pitch: f32,
    /// Metres walked since the last footstep.
    stride: f32,
    crouch_held: bool,
    /// What is left of the push, and the steps on the ground since a part of
    /// it last came back.
    boost: Ticks,
    rested: u16,
    boosting: bool,
    /// The speed it lost against what is in the way.
    lean: Vec2,
    /// What of its pace is left where it is: leaves hold one back.
    eased: f32,
}

impl Body {
    /// Somebody standing on the highest surface at a point.
    pub fn standing(world: &World, at: Vec2, yaw: f32) -> Self {
        let top = world.walkable().top_support(at).height();
        Self {
            at,
            feet: world.footing(at, top).height,
            velocity: Vec2::ZERO,
            rise: 0.0,
            airborne: false,
            flung: false,
            flight: FLIGHT,
            gait: Gait::Upright,
            tall: TALL,
            lag: 0.0,
            yaw: wrap_angle(yaw),
            pitch: 0.0,
            stride: 0.0,
            crouch_held: false,
            boost: BOOST_TIME,
            rested: 0,
            boosting: false,
            lean: Vec2::ZERO,
            eased: 1.0,
        }
    }

    /// Somebody standing at a point on what is there at this height: under a
    /// vault, and not on it.
    pub fn standing_at(world: &World, at: Vec2, height: f32, yaw: f32) -> Self {
        Self {
            feet: world.stance(at, height).height,
            ..Self::standing(world, at, yaw)
        }
    }

    /// Where the feet are, on the plan.
    pub fn at(&self) -> Vec2 {
        self.at
    }

    /// How high the feet are above the sea.
    pub fn feet(&self) -> f32 {
        self.feet
    }

    /// Where the eyes are, in the world.
    pub fn eye(&self) -> Vec3 {
        to_world(self.at, self.feet + self.lag + self.tall - BROW)
    }

    /// Direction faced: 0 = north, growing towards west.
    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    /// Looking up (+) or down (−).
    pub fn pitch(&self) -> f32 {
        self.pitch
    }

    /// How it moves on the plan, in metres per second.
    pub fn velocity(&self) -> Vec2 {
        self.velocity
    }

    /// How it leans against what is in the way: the speed it lost there.
    pub fn lean(&self) -> Vec2 {
        self.lean
    }

    /// Whether it goes through leaves.
    pub fn is_in_leaves(&self) -> bool {
        self.eased < 1.0
    }

    /// How much room it takes now.
    pub(crate) fn room(&self) -> Stature {
        self.stature(self.tall)
    }

    /// How tall it is now, from the feet up.
    pub fn tall(&self) -> f32 {
        self.tall
    }

    /// Speed over the ground.
    pub fn speed(&self) -> f32 {
        self.velocity.length()
    }

    /// How it goes about.
    pub fn gait(&self) -> Gait {
        self.gait
    }

    /// Whether the feet are on nothing.
    pub fn is_airborne(&self) -> bool {
        self.airborne
    }

    /// Whether it flies through everything: nothing stops it, and it stops
    /// nothing.
    pub fn is_ghost(&self) -> bool {
        self.gait == Gait::Ghost
    }

    /// How fast it flies when it does, in metres per second.
    pub fn flight(&self) -> f32 {
        self.flight
    }

    /// Flies so fast from now on.
    pub(crate) fn fly_at(&mut self, pace: f32) {
        self.flight = pace;
    }

    /// How much of a stride has been walked, from 0 to 1.
    pub fn stride(&self) -> f32 {
        self.stride / STRIDE
    }

    fn stature(&self, tall: f32) -> Stature {
        Stature {
            radius: RADIUS,
            feet: self.feet,
            tall,
        }
    }

    /// Lets it fall from this high.
    #[cfg(test)]
    pub(crate) fn lift(&mut self, feet: f32) {
        (self.feet, self.airborne) = (feet, true);
    }

    /// Advances by one step. `aiming` slows down; `heard` collects what
    /// happened.
    pub fn step(&mut self, world: &World, moves: &Moves, aiming: bool, heard: &mut Vec<Stirred>) {
        let sane = |angle: f32| if angle.is_finite() { angle } else { 0.0 };
        self.yaw = wrap_angle(self.yaw + sane(moves.turn));
        self.pitch = (self.pitch + sane(moves.tilt)).clamp(-PITCH_LIMIT, PITCH_LIMIT);

        if moves.ghost {
            self.change_nature(world);
        }
        if self.is_ghost() {
            self.choose_flight(moves.faster);
            self.haunt(moves);
            return;
        }

        self.choose_gait(world, moves, aiming, heard);
        self.push(moves, aiming);
        if !self.airborne && moves.jump && self.can_be(world, TALL) {
            self.airborne = true;
            self.rise = JUMP;
            self.gait = Gait::Upright;
            heard.push(Stirred::Jumped);
        }
        self.leap(moves, heard);
        self.travel(world);
        if self.airborne {
            self.fall(world, heard);
        } else {
            self.stand(world, heard);
        }
        self.lag -= self.lag * (SETTLE * DT).min(1.0);
        if self.lag.abs() < 1e-4 {
            self.lag = 0.0;
        }
        self.crouch_held = moves.crouch;
    }

    /// The push that follows a jump while it is held, and how it comes back.
    fn leap(&mut self, moves: &Moves, heard: &mut Vec<Stirred>) {
        let pushes = self.airborne && moves.boost && self.rise > 0.0;
        if pushes && self.boost.0 > 0 {
            if !self.boosting {
                heard.push(Stirred::Boosted);
            }
            self.boosting = true;
            self.boost = Ticks(self.boost.0 - 1);
            self.rise += BOOST * DT;
            return;
        }
        self.boosting = false;
        if self.airborne || self.boost >= BOOST_TIME {
            self.rested = 0;
            return;
        }
        self.rested += 1;
        if self.rested >= BOOST_BACK {
            self.rested = 0;
            self.boost = Ticks(self.boost.0 + 1);
        }
    }

    /// How much of the push of a jump there is, from 0 to 1.
    pub fn spring(&self) -> f32 {
        self.boost.0 as f32 / BOOST_TIME.0 as f32
    }

    /// Becomes a ghost, or a body again: then it goes on from where it is as
    /// fast as it flew, and falls.
    fn change_nature(&mut self, world: &World) {
        (self.lag, self.tall) = (0.0, TALL);
        (self.airborne, self.boosting) = (true, false);
        if self.is_ghost() {
            self.gait = Gait::Upright;
            self.flung = true;
            // Not under the ground, or it would fall for ever.
            let ground = world.walkable().terrain().height_at(self.at);
            self.feet = self.feet.max(ground);
        } else {
            self.gait = Gait::Ghost;
        }
    }

    fn choose_flight(&mut self, notches: i32) {
        // From one end to the other there are fewer than twenty.
        for _ in 0..notches.unsigned_abs().min(20) {
            self.flight *= if notches > 0 { NOTCH } else { 1.0 / NOTCH };
        }
        self.flight = self.flight.clamp(SLOWEST_FLIGHT, FASTEST_FLIGHT);
    }

    /// Flies where it looks; the jump lifts it, the crouch lowers it.
    fn haunt(&mut self, moves: &Moves) {
        let (sin, cos) = sin_cos(self.pitch);
        let ahead = facing(self.yaw);
        let (forward, strafe) = (moves.forward.get(), moves.strafe.get());
        let plan = ahead * cos * forward + right_of(ahead) * strafe;
        let lift = f32::from(u8::from(moves.boost)) - f32::from(u8::from(moves.crouch));
        let wish = plan.extend(sin * forward + lift).clamp_length_max(1.0);
        let pace = self.flight * if moves.sprint { HURRY } else { 1.0 };
        (self.velocity, self.rise) = (wish.truncate() * pace, wish.z * pace);
        self.at += self.velocity * DT;
        self.feet = (self.feet + self.rise * DT).clamp(-50.0, 800.0);
        self.crouch_held = moves.crouch;
    }

    fn can_be(&self, world: &World, tall: f32) -> bool {
        tall <= self.tall || world.has_room(self.at, self.stature(tall))
    }

    fn choose_gait(
        &mut self,
        world: &World,
        moves: &Moves,
        aiming: bool,
        heard: &mut Vec<Stirred>,
    ) {
        let pressed = moves.crouch && !self.crouch_held;
        let fast = self.speed() > SLIDE_FROM && !self.airborne;
        let goes_forward = moves.forward.get() > 0.5;
        self.gait = match self.gait {
            Gait::Sliding(left) if moves.crouch && !self.airborne => {
                left.less_one().map_or(Gait::Crouched, Gait::Sliding)
            }
            Gait::Sprinting if pressed && fast => {
                self.velocity = self.velocity.normalize_or_zero() * SLIDE;
                heard.push(Stirred::Slid(world.stance(self.at, self.feet).matter));
                Gait::Sliding(SLIDE_TIME)
            }
            _ if moves.crouch => Gait::Crouched,
            // Something too low is overhead: one stays down.
            _ if !self.can_be(world, TALL) => Gait::Crouched,
            _ if moves.sprint && goes_forward && !aiming => Gait::Sprinting,
            _ => Gait::Upright,
        };
        let wanted = match self.gait {
            Gait::Upright | Gait::Sprinting | Gait::Ghost => TALL,
            Gait::Crouched | Gait::Sliding(_) => CROUCHED,
        };
        let change = (wanted - self.tall).clamp(-BEND * DT, BEND * DT);
        self.tall += change;
        // In the air it is the knees that come up, not the head that comes
        // down: so one gets over railings and high walls.
        if self.airborne {
            self.feet -= change;
        }
    }

    /// The legs change the speed.
    fn push(&mut self, moves: &Moves, aiming: bool) {
        if let Gait::Sliding(left) = self.gait {
            let part = left.0 as f32 / SLIDE_TIME.0 as f32;
            let speed = SLIDE_END + (SLIDE - SLIDE_END) * part;
            self.velocity = self.velocity.normalize_or_zero() * speed;
            return;
        }
        let forward = facing(self.yaw);
        let wish = forward * moves.forward.get() + right_of(forward) * moves.strafe.get();
        let wish = wish.clamp_length_max(1.0);
        let pace = match self.gait {
            Gait::Sprinting => SPRINT,
            // Knees up, one goes as fast as one jumped.
            Gait::Crouched if self.airborne => self.speed().max(WALK),
            Gait::Crouched => CREEP,
            Gait::Upright | Gait::Sliding(_) | Gait::Ghost => WALK,
        };
        let pace = if aiming { pace * AIMING_PACE } else { pace };
        let pace = pace * self.eased;
        if self.flung && self.airborne {
            // Legs that touch nothing turn a flight a little, and do not
            // stop it.
            let fast = self.speed().max(pace);
            self.velocity = (self.velocity + wish * AIR_GRIP * DT).clamp_length_max(fast);
            return;
        }
        let grip = if self.airborne { AIR_GRIP } else { GRIP };
        self.velocity = approach(self.velocity, wish * pace, grip * DT);
    }

    /// Goes where the speed leads for a step.
    fn travel(&mut self, world: &World) {
        let pieces = (self.speed() * DT / PIECE).ceil().max(1.0);
        self.lean = Vec2::ZERO;
        for _ in 0..pieces as u32 {
            self.advance(world, DT / pieces);
        }
    }

    /// Goes on for some seconds, sliding along what is in the way.
    fn advance(&mut self, world: &World, seconds: f32) {
        let wanted = self.at + self.velocity * seconds;
        let stature = self.stature(self.tall);
        let reached = world.push_out(wanted, stature);
        let reached = world.past_drawn_walls(self.at, reached, stature);
        self.eased = if world.is_in_leaves(reached, stature) {
            THROUGH_LEAVES
        } else {
            1.0
        };
        if reached.distance_squared(wanted) > 1e-10 {
            // Keep only the speed that was not lost against the wall.
            let kept = (reached - self.at) / seconds;
            self.lean = ((wanted - reached) / seconds).clamp_length_max(HARDEST);
            self.velocity = kept.clamp_length_max(self.speed());
        }
        self.at = reached;
    }

    fn fall(&mut self, world: &World, heard: &mut Vec<Stirred>) {
        self.rise -= GRAVITY * DT;
        if self.rise > 0.0 {
            // The head against a vault, a balcony, an arch.
            let reach = self.tall + self.rise * DT;
            let above = Ray::new(to_world(self.at, self.feet), Vec3::Y)
                .and_then(|up| world.solid().first_hit(&up, reach));
            let head = self.feet + self.tall;
            let cloth = world
                .things()
                .top_at(self.at, head + self.rise * DT + 0.02)
                .is_some_and(|(high, ..)| high > head - 0.02);
            if above.is_some() || cloth {
                self.rise = 0.0;
            }
        }
        let before = self.feet;
        self.feet += self.rise * DT;
        // Asked from where the feet were: a fast fall does not miss a floor.
        // What a step would climb is climbed in the air too, because its
        // side no longer stops who is that high: or one would end inside it.
        let under = world.stance(self.at, before.max(self.feet));
        if self.rise <= 0.0 && self.feet <= under.height {
            if -self.rise > HEARD_FALL {
                heard.push(Stirred::Landed(under.matter, -self.rise));
            }
            self.feet = under.height;
            (self.rise, self.airborne, self.stride) = (0.0, false, 0.0);
            self.flung = false;
        }
    }

    fn stand(&mut self, world: &World, heard: &mut Vec<Stirred>) {
        let under = world.stance(self.at, self.feet);
        let climbed = under.height - self.feet;
        if climbed < -STEP_RISE {
            // Nothing within a step: one falls.
            (self.airborne, self.rise) = (true, 0.0);
            return;
        }
        // A slope is followed; a step is taken at once and the eyes follow.
        if climbed.abs() > 0.03 {
            self.lag = (self.lag - climbed).clamp(-0.6, 0.6);
        }
        self.feet = under.height;
        if matches!(self.gait, Gait::Sliding(_)) {
            return;
        }
        self.stride += self.speed() * DT;
        if self.speed() < 0.3 {
            self.stride = 0.0;
        } else if self.stride >= STRIDE {
            self.stride -= STRIDE;
            heard.push(Stirred::Step(under.matter));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::math::{FRAC_PI_2, yaw_of_bearing};
    use crate::units::TICK_RATE;

    fn ahead() -> Moves {
        Moves {
            forward: Axis::clamped(1.0),
            ..Moves::default()
        }
    }

    fn run(world: &World, body: &mut Body, moves: Moves, seconds: f32) -> Vec<Stirred> {
        let mut heard = Vec::new();
        for _ in 0..(seconds * TICK_RATE as f32) as u32 {
            body.step(world, &moves, false, &mut heard);
        }
        heard
    }

    #[test]
    fn each_gait_has_its_pace_and_steps_are_heard() {
        let world = fixtures::world();
        let mut body = Body::standing(&world, Vec2::new(0.0, -14.0), 0.0);
        let heard = run(&world, &mut body, ahead(), 1.0);
        assert!((body.speed() - WALK).abs() < 0.01);
        assert!(
            body.at().x.abs() < 1e-3 && body.at().y > -10.2,
            "{}",
            body.at()
        );
        assert!(
            heard
                .iter()
                .all(|one| *one == Stirred::Step(Matter::Paving))
        );
        assert_eq!(heard.len(), 2);
        run(
            &world,
            &mut body,
            Moves {
                sprint: true,
                ..ahead()
            },
            1.0,
        );
        assert!((body.speed() - SPRINT).abs() < 0.01 && body.gait() == Gait::Sprinting);
        // Backwards nobody sprints.
        let back = Moves {
            forward: Axis::clamped(-1.0),
            sprint: true,
            ..Moves::default()
        };
        run(&world, &mut body, back, 1.0);
        assert!((body.speed() - WALK).abs() < 0.01);
    }

    #[test]
    fn a_wall_stops_and_lets_slide_along() {
        let world = fixtures::world();
        let mut body = Body::standing(&world, Vec2::new(8.0, -5.0), yaw_of_bearing(90.0));
        run(&world, &mut body, ahead(), 2.0);
        assert!((body.at().x - (10.0 - RADIUS)).abs() < 1e-3 && body.speed() < 0.05);
        let mut slider = Body::standing(&world, Vec2::new(8.0, -5.0), yaw_of_bearing(45.0));
        run(&world, &mut slider, ahead(), 2.0);
        assert!(
            slider.at().y > -1.0 && slider.at().x < 10.0,
            "{}",
            slider.at()
        );
    }

    #[test]
    fn steps_are_climbed_and_the_road_is_lower() {
        let world = fixtures::world();
        let start = fixtures::STEPS_AT - Vec2::new(2.0, 0.0);
        let mut body = Body::standing(&world, start, yaw_of_bearing(90.0));
        let mut highest = 0.0_f32;
        for _ in 0..TICK_RATE * 3 / 2 {
            let eye = body.eye().y;
            body.step(&world, &ahead(), false, &mut Vec::new());
            assert!((body.eye().y - eye).abs() < 0.09, "the eyes do not jump");
            highest = highest.max(body.feet());
        }
        assert_eq!(highest, 0.5);
        assert_eq!(body.feet(), 0.0);
        let mut driver = Body::standing(&world, Vec2::new(0.0, -14.0), yaw_of_bearing(180.0));
        run(&world, &mut driver, ahead(), 1.0);
        assert!((driver.feet() + 0.12).abs() < 1e-4, "{}", driver.feet());
        assert!(!driver.is_airborne());
    }

    #[test]
    fn knees_up_one_gets_over_what_a_jump_does_not() {
        let world = fixtures::world();
        let over = |boost: bool, crouch: bool, start: Vec2, wall: Vec2| {
            let mut body = Body::standing(&world, start, 0.0);
            run(&world, &mut body, ahead(), 1.0);
            let mut moves = Moves {
                jump: true,
                boost,
                ..ahead()
            };
            let mut heard = Vec::new();
            for step in 0..160 {
                body.step(&world, &moves, false, &mut heard);
                moves.jump = false;
                moves.crouch = crouch && step > 2;
            }
            assert!(!body.is_airborne());
            body.at().y > wall.y + 0.3
        };
        let fence = fixtures::FENCE_AT;
        let start = fence - Vec2::new(0.0, 3.0);
        assert!(over(true, false, start, fence), "the whole push");
        assert!(!over(false, true, start, fence), "without it, no");
        assert!(over(true, true, start, fence));
        // A railing: the knees are enough, without the push.
        let low = fixtures::PARAPET_AT;
        assert!(over(false, true, low - Vec2::new(0.0, 3.0), low));
    }

    #[test]
    fn a_ghost_goes_through_the_house_and_falls_when_it_stops() {
        let world = fixtures::world();
        let mut body = Body::standing(&world, Vec2::new(6.0, 0.0), yaw_of_bearing(90.0));
        let change = Moves {
            ghost: true,
            ..Moves::default()
        };
        body.step(&world, &change, false, &mut Vec::new());
        assert!(body.is_ghost());
        let up = Moves {
            boost: true,
            ..ahead()
        };
        run(&world, &mut body, up, 1.0);
        assert!(body.at().x > 13.0 && body.feet() > 5.0, "{}", body.at());
        run(&world, &mut body, Moves::default(), 0.02);
        body.step(&world, &change, false, &mut Vec::new());
        run(&world, &mut body, Moves::default(), 3.0);
        assert!(!body.is_ghost() && !body.is_airborne());
        assert_eq!(body.feet(), 0.0);
    }

    #[test]
    fn flight_is_as_fast_as_one_likes_and_a_hurry_doubles_it() {
        let world = fixtures::world();
        let far = |faster: i32, sprint: bool| {
            let mut body = Body::standing(&world, Vec2::ZERO, 0.0);
            let begin = Moves {
                ghost: true,
                ..Moves::default()
            };
            body.step(&world, &begin, false, &mut Vec::new());
            let choose = Moves {
                faster,
                ..Moves::default()
            };
            body.step(&world, &choose, false, &mut Vec::new());
            run(&world, &mut body, Moves { sprint, ..ahead() }, 1.0);
            body.at().y
        };
        let usual = far(0, false);
        assert!((usual - FLIGHT).abs() < 0.01, "{usual}");
        assert!((far(0, true) - usual * 2.0).abs() < 0.01);
        assert!((far(1, false) - usual * NOTCH).abs() < 0.01);
        assert!((far(-2, true) - usual * 2.0 / NOTCH / NOTCH).abs() < 0.01);
        assert!((far(900, false) - FASTEST_FLIGHT).abs() < 0.1);
        assert!((far(i32::MIN, false) - SLOWEST_FLIGHT).abs() < 0.01);
    }

    #[test]
    fn who_stops_flying_goes_on_as_fast_and_the_walls_still_stop() {
        let world = fixtures::world();
        let change = Moves {
            ghost: true,
            ..Moves::default()
        };
        // To the north, a little upwards, from where there is nothing ahead.
        let mut body = Body::standing(&world, Vec2::new(4.0, -14.0), 0.0);
        body.step(&world, &change, false, &mut Vec::new());
        let up = Moves {
            tilt: 0.5,
            ..ahead()
        };
        body.step(&world, &up, false, &mut Vec::new());
        run(&world, &mut body, ahead(), 0.3);
        let (flew, rose) = (body.velocity(), body.rise);
        assert!((flew.length() - FLIGHT * 0.877).abs() < 0.1 && rose > 5.0);
        body.step(&world, &change, false, &mut Vec::new());
        assert!(!body.is_ghost() && body.velocity().distance(flew) < 0.01);
        assert!((body.rise - (rose - GRAVITY * DT)).abs() < 0.01);
        // With no key held, it is the same until the ground.
        run(&world, &mut body, Moves::default(), 0.5);
        assert!(body.is_airborne() && body.velocity().distance(flew) < 0.01);
        run(&world, &mut body, Moves::default(), 3.0);
        assert!(!body.is_airborne() && body.speed() == 0.0);

        // Against the house at the greatest speed: it stays outside.
        let mut body = Body::standing(&world, Vec2::new(0.0, -5.0), yaw_of_bearing(90.0));
        body.step(&world, &change, false, &mut Vec::new());
        let fast = Moves {
            faster: 20,
            sprint: true,
            ..ahead()
        };
        body.at.x = -25.0;
        body.step(&world, &fast, false, &mut Vec::new());
        assert!(body.speed() > 200.0);
        body.step(&world, &change, false, &mut Vec::new());
        run(&world, &mut body, Moves::default(), 1.0);
        assert!(body.at().x < 10.0 - RADIUS + 1e-3, "{}", body.at());
        assert!(body.lean().length() <= HARDEST + 1e-3);
    }

    #[test]
    fn one_stands_under_a_vault_or_on_it() {
        let world = fixtures::world();
        let at = fixtures::STEPS_AT;
        let top = world.walkable().top_support(at).height();
        let on = Body::standing_at(&world, at, top, 1.0);
        assert_eq!((on.feet(), on.yaw()), (top, 1.0));
        let ground = Body::standing_at(&world, Vec2::ZERO, 30.0, 0.0);
        assert_eq!(ground.feet(), 0.0, "what is asked too high comes down");
        let roof = fixtures::ROOF_AT;
        let up = Body::standing_at(&world, roof, 10.0, 0.0);
        let down = Body::standing_at(&world, roof, 0.0, 0.0);
        assert!(up.feet() > 9.0 && down.feet() == 0.0);
    }

    #[test]
    fn a_held_jump_goes_much_higher_and_then_one_has_to_rest() {
        let world = fixtures::world();
        let top = |boost: bool| {
            let mut body = Body::standing(&world, Vec2::new(-6.0, -6.0), 0.0);
            let ground = body.feet();
            let mut heard = Vec::new();
            let mut moves = Moves {
                jump: true,
                boost,
                ..Moves::default()
            };
            let mut highest = 0.0_f32;
            for _ in 0..200 {
                body.step(&world, &moves, false, &mut heard);
                moves.jump = false;
                highest = highest.max(body.feet() - ground);
            }
            assert!(!body.is_airborne() && body.feet() == ground);
            assert_eq!(heard.contains(&Stirred::Boosted), boost);
            highest
        };
        let (plain, held) = (top(false), top(true));
        assert!((0.75..0.95).contains(&plain), "{plain}");
        assert!((4.6..5.6).contains(&held), "{held}");
        // Spent, it is a plain jump; after a few seconds it is whole again.
        let mut body = Body::standing(&world, Vec2::new(-6.0, -6.0), 0.0);
        assert_eq!(body.spring(), 1.0);
        let leap = |body: &mut Body| {
            let ground = body.feet();
            let mut moves = Moves {
                jump: true,
                boost: true,
                ..Moves::default()
            };
            let mut highest = 0.0_f32;
            loop {
                body.step(&world, &moves, false, &mut Vec::new());
                moves.jump = false;
                highest = highest.max(body.feet() - ground);
                if !body.is_airborne() {
                    return highest;
                }
            }
        };
        let first = leap(&mut body);
        assert!(body.spring() < 0.1);
        let second = leap(&mut body);
        assert!(
            second < first * 0.5 && second > 0.75,
            "{first}, then {second}"
        );
        run(&world, &mut body, Moves::default(), 2.0);
        assert_eq!(body.spring(), 1.0);
    }

    #[test]
    fn a_jump_goes_over_the_parapet_and_comes_down() {
        let world = fixtures::world();
        let start = fixtures::PARAPET_AT - Vec2::new(0.0, 4.0);
        let mut walker = Body::standing(&world, start, 0.0);
        run(&world, &mut walker, ahead(), 2.0);
        assert!(walker.at().y < fixtures::PARAPET_AT.y);
        let mut jumper = Body::standing(&world, start, 0.0);
        let sprint = Moves {
            sprint: true,
            ..ahead()
        };
        run(&world, &mut jumper, sprint, 0.3);
        let heard = run(
            &world,
            &mut jumper,
            Moves {
                jump: true,
                ..sprint
            },
            0.02,
        );
        assert_eq!(heard, [Stirred::Jumped]);
        let heard = run(&world, &mut jumper, sprint, 1.0);
        assert!(
            heard
                .iter()
                .any(|one| matches!(one, Stirred::Landed(Matter::Paving, _)))
        );
        assert!(
            jumper.at().y > fixtures::PARAPET_AT.y + 0.5,
            "{}",
            jumper.at()
        );
        assert!(!jumper.is_airborne() && jumper.feet() == 0.0);
    }

    #[test]
    fn who_jumps_against_a_floor_ends_on_it_and_never_inside() {
        let world = fixtures::world();
        // From the east the second step is half a metre high: too much to
        // climb, not to jump. At whatever moment one jumps.
        let start = fixtures::STEPS_AT + Vec2::new(4.0, 0.0);
        for wait in 0..40 {
            let mut body = Body::standing(&world, start, yaw_of_bearing(270.0));
            for step in 0..90 {
                let moves = Moves {
                    jump: step == wait,
                    ..ahead()
                };
                body.step(&world, &moves, false, &mut Vec::new());
                let top = world.walkable().top_support(body.at()).height();
                assert!(
                    body.is_airborne() || body.feet() > top - 0.01,
                    "jumped at {wait}: inside the step at {}",
                    body.at()
                );
            }
        }
    }

    #[test]
    fn one_jumps_on_a_block_walks_on_it_and_off() {
        let world = fixtures::world();
        let start = fixtures::BLOCK_AT - Vec2::new(0.0, 6.0);
        // Walking, it stops.
        let mut body = Body::standing(&world, start, 0.0);
        run(&world, &mut body, ahead(), 2.0);
        assert!(body.at().y < fixtures::BLOCK_AT.y - 2.0 && body.feet() == 0.0);
        let jump = Moves {
            jump: true,
            ..ahead()
        };
        run(&world, &mut body, jump, 0.02);
        let heard = run(&world, &mut body, ahead(), 0.75);
        assert!(heard.contains(&Stirred::Step(Matter::Stone)), "{heard:?}");
        assert_eq!(body.feet(), fixtures::BLOCK_TOP);
        run(&world, &mut body, ahead(), 1.5);
        assert!(body.at().y > fixtures::BLOCK_AT.y + 2.0 && body.feet() == 0.0);
    }

    #[test]
    fn one_walks_up_a_roof_and_falls_off_its_edge() {
        let world = fixtures::world();
        let mut body = Body::standing(&world, fixtures::ROOF_AT - Vec2::X, -FRAC_PI_2);
        let ghost = Moves {
            ghost: true,
            ..Moves::default()
        };
        let rise = Moves {
            boost: true,
            ..Moves::default()
        };
        run(&world, &mut body, ghost, 0.02);
        run(&world, &mut body, rise, 1.0);
        run(&world, &mut body, Moves::default(), 0.02);
        run(&world, &mut body, ghost, 0.02);
        run(&world, &mut body, Moves::default(), 1.0);
        let roof = |body: &Body| 9.0 + (body.at().x - 10.0) / 3.0;
        assert!(!body.is_airborne() && (body.feet() - roof(&body)).abs() < 1e-3);
        run(&world, &mut body, ahead(), 0.6);
        assert!(!body.is_airborne() && (body.feet() - roof(&body)).abs() < 1e-3);
        run(&world, &mut body, ahead(), 3.0);
        assert!(body.at().x > 16.0 && body.feet() == 0.0);
    }

    #[test]
    fn a_sprint_becomes_a_slide_that_ends_crouched() {
        let world = fixtures::world();
        let mut body = Body::standing(&world, Vec2::new(0.0, -14.0), 0.0);
        let sprint = Moves {
            sprint: true,
            ..ahead()
        };
        run(&world, &mut body, sprint, 0.6);
        let heard = run(
            &world,
            &mut body,
            Moves {
                crouch: true,
                ..sprint
            },
            0.05,
        );
        assert_eq!(heard, [Stirred::Slid(Matter::Paving)]);
        assert!(body.speed() > SPRINT);
        run(
            &world,
            &mut body,
            Moves {
                crouch: true,
                ..sprint
            },
            1.0,
        );
        assert_eq!(body.gait(), Gait::Crouched);
        assert!((body.eye().y - (CROUCHED - BROW)).abs() < 1e-4);
        // Up again, and crouching from standing is no slide.
        run(&world, &mut body, Moves::default(), 1.0);
        assert_eq!(body.gait(), Gait::Upright);
        let still = Moves {
            crouch: true,
            ..Moves::default()
        };
        assert_eq!(run(&world, &mut body, still, 0.5), []);
    }

    #[test]
    fn nonsense_does_not_turn_the_head_and_looking_has_a_limit() {
        let world = fixtures::world();
        let mut body = Body::standing(&world, Vec2::ZERO, 0.0);
        let nonsense = Moves {
            turn: f32::NAN,
            tilt: f32::INFINITY,
            ..Moves::default()
        };
        run(&world, &mut body, nonsense, 0.1);
        assert_eq!((body.yaw(), body.pitch()), (0.0, 0.0));
        run(
            &world,
            &mut body,
            Moves {
                tilt: 1.0,
                turn: FRAC_PI_2,
                ..Moves::default()
            },
            0.1,
        );
        assert_eq!(body.pitch(), PITCH_LIMIT);
    }
}
