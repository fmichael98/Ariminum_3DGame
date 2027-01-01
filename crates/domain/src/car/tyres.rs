//! What pushes the car along the ground: engine, brakes, and the tyres that
//! hold, slide and smoke.
//!
//! On the plane under the wheels it is the classic two-axle model: every axle
//! has a grip that depends on the weight it carries and on the ground, spent
//! between going, braking and turning. The grip sideways has a peak at a few
//! degrees and less beyond it: a slide holds less than a bend.

use glam::{Vec2, Vec3};

use super::{Car, GRAVITY, HEAVY, INERTIA, Pedals, WEIGHT_AT, WHEEL_RADIUS, WHEELBASE, Wheel};
use crate::around::Push;
use crate::math::{atan2, facing, lerp, right_of, sin_cos, wrap_angle};
use crate::units::DT;

/// What its weight is when force and speed are what is given, in kilograms.
const MASS: f32 = 1400.0;
/// What reaches the wheels, in watts, and the most they push, in newtons:
/// twice the real engine, or streets are never long enough.
const POWER: f32 = 165_000.0;
const PUSH: f32 = 10_500.0;
/// The part of it that goes to the front wheels.
const IN_FRONT: f32 = 0.4;
/// Air: newtons for every (m/s)².
const DRAG: f32 = 0.52;
/// Rolling, and the engine that holds back when nobody accelerates.
const ROLLING: f32 = 180.0;
const HOLDING: f32 = 1600.0;
/// The brakes, over the weight: from a hundred an hour it stops in less than
/// thirty metres.
const BRAKES: f32 = 1.36;
/// Of the grip an axle has, the part that braking and going never take: it
/// is what keeps the tail behind and the wheel alive with the brakes on.
const KEPT: f32 = 0.7;
/// How fast it goes backwards at the most.
pub(super) const BACKWARDS: f32 = 19.0;
/// The most the front wheels turn.
const LOCK: f32 = 0.68;
/// How long the hands take to turn the wheel all the way, slowly and fast,
/// and to bring it back, in seconds.
const HANDS: [f32; 2] = [0.10, 0.18];
const HANDS_BACK: f32 = 0.08;
/// How hard it goes round with the wheel all over, over the weight: in the
/// streets, and at the speeds of a ring road.
const ROUND: [f32; 2] = [2.15, 1.45];
/// Between which speeds it goes from one to the other, in metres per second.
const ROUND_AT: [f32; 2] = [17.0, 48.0];
/// Sliding sideways more than this behind, the front wheels turn into the
/// slide by this part of it, and never farther than this.
const SLIDE_FROM: f32 = 0.12;
const INTO_SLIDE: f32 = 0.85;
const FARTHEST: f32 = 0.55;
/// How quickly it comes to turn as the wheel asks, besides what the tyres do,
/// per second; and the most it is hurried, in radians per second.
const OBEYS: f32 = 9.0;
const HURRIED: f32 = 1.4;
/// How far one sees the front wheels turned with the wheel all over: standing,
/// and from this speed on. What makes the car turn there is a few degrees, and
/// it looks as if nothing happened.
const SEEN: [f32; 2] = [0.66, 0.42];
const SEEN_AT: f32 = 30.0;
/// The shape of the grip of a tyre against how much it slides sideways: the
/// peak is at eight degrees, and three quarters of it are left all across.
const STIFF: f32 = 14.0;
const SHAPE: f32 = 1.45;
/// How much better than real ones these tyres hold sideways, in front and
/// behind: in streets five metres wide who plays has no fear and no time. A
/// little more behind, or it would spin; well over [`ROUND`], so that in a
/// bend there is always some left.
const HOLD: [f32; 2] = [2.8, 3.1];
/// The same going and braking.
const BITE: f32 = 1.6;
/// How far the front tyres slide sideways to go round like that.
const LEAD: f32 = 0.055;
/// Pushed hard from low speed in a bend the tail comes out a little: the
/// part of its hold that goes, and up to which speed.
const LOOSE: f32 = 0.12;
const LOOSE_UP_TO: f32 = 16.0;
/// What is left of the hold sideways of the rear wheels with the hand brake.
const LOCKED: f32 = 0.42;
/// How much the body leans and dips, over what the weight says: less in a
/// bend, where these tyres hold more than real ones and it must not lie down;
/// more braking and starting, where it shows the weight.
const LEANS: f32 = 0.6;
const DIPS: f32 = 1.4;
/// How much of the weight that moves between the wheels the tyres feel. All
/// of it and, braking hard, those behind hold nothing: the tail comes round.
const FELT: f32 = 0.35;
/// Braking hard it goes round this much less: the tyres do one thing or the
/// other.
const LESS_BRAKING: f32 = 0.3;

/// Brake and accelerator together, slower than this, hold the front wheels
/// and spin the rear ones.
const BURNS_UP_TO: f32 = 6.0;
/// How quickly they get to spin and stop spinning, per second, and how fast
/// they turn then, in radians per second.
const BURNS_IN: f32 = 6.0;
const BURNS_OUT: f32 = 3.0;
const SPINNING: f32 = 62.0;
/// Going round the front wheels like that, the wheel all over: how fast, in
/// radians per second, and how eagerly it gets there.
const PIVOTS: f32 = 2.9;
const PIVOTS_IN: f32 = 5.0;
/// How hard the held wheels stay where they are, over their grip: much more
/// than they would, or the car would wander off while it goes round.
const HELD: f32 = 3.6;
/// What the spinning wheels still push ahead, over their grip: less than the
/// front brakes hold.
const SMOKES: f32 = 0.3;

/// The gears: metres per second at the end of each.
const GEARS: [f32; 5] = [13.0, 23.0, 34.0, 46.0, 66.0];
/// How long a change of gear takes, and what of the push is left meanwhile.
const CHANGE: f32 = 0.16;
const MEANWHILE: f32 = 0.2;
/// Where in a gear one goes up, and where in the one below one goes down:
/// taking it easy, and in a hurry.
const UP: [f32; 2] = [0.62, 0.95];
const DOWN: [f32; 2] = [0.42, 0.78];
/// How quickly the gearbox understands which of the two it is, per second.
const UNDERSTANDS: f32 = 1.6;

/// How the car moves on the ground under its wheels.
#[derive(Debug, Clone, Copy)]
struct Going {
    /// Away from the ground.
    up: Vec3,
    ahead: Vec3,
    right: Vec3,
    /// Metres per second ahead, and to the right.
    go: f32,
    slip: f32,
    /// Turning to the left, in radians per second.
    spin: f32,
}

/// What feet ask of an axle, over the mass.
#[derive(Debug, Clone, Copy)]
struct Feet {
    drive: f32,
    brake: f32,
}

impl Car {
    /// The gear, from 1, and how far up its revs are, from 0 to 1.
    pub fn gear(&self) -> (usize, f32) {
        let end = GEARS.get(self.gear).copied().unwrap_or(GEARS[0]);
        let revs = (self.speed().abs() / end).min(1.0);
        (self.gear + 1, revs.max(self.burning * 0.93))
    }

    /// Whether the gear is being changed: the engine does not push.
    pub fn is_changing(&self) -> bool {
        self.changing > 0.0
    }

    /// In a hurry it goes up at the end of a gear; taking it easy much sooner,
    /// or it would scream along at the pace of a town.
    pub(super) fn change_gear(&mut self) {
        self.hurry += (self.gas - self.hurry) * UNDERSTANDS * DT;
        self.changing = (self.changing - DT).max(0.0);
        if self.is_changing() {
            return;
        }
        let speed = self.speed().max(0.0);
        let up = lerp(UP[0], UP[1], self.hurry) * GEARS[self.gear];
        let down = lerp(DOWN[0], DOWN[1], self.hurry);
        let over = speed > up && self.gear + 1 < GEARS.len();
        let under = self.gear > 0 && speed < GEARS[self.gear - 1] * down;
        if over {
            self.gear += 1;
            self.changing = CHANGE;
        } else if under {
            self.gear -= 1;
        }
    }

    /// How far the front wheels are turned, as it is drawn: see [`SEEN`].
    pub(super) fn seen_steer(&self) -> f32 {
        let part = (self.velocity().length() / SEEN_AT).min(1.0);
        let hands = self.helm * lerp(SEEN[0], SEEN[1], part);
        (hands + self.slide_angle()).clamp(-LOCK, LOCK)
    }

    fn going(&self) -> Going {
        let turn = self.mass.turn;
        let up = self.under();
        let ahead = (turn.ahead() - up * turn.ahead().dot(up)).normalize_or(turn.ahead());
        let right = ahead.cross(up);
        Going {
            up,
            ahead,
            right,
            go: self.mass.velocity.dot(ahead),
            slip: self.mass.velocity.dot(right),
            spin: self.mass.spin.dot(up),
        }
    }

    /// How hard the wheel all over asks it to go round, in m/s²: less on what
    /// holds less.
    fn roundest(&self, speed: f32) -> f32 {
        let [from, to] = ROUND_AT;
        let part = ((speed - from) / (to - from)).clamp(0.0, 1.0);
        let holds = self.wheels.iter().map(Wheel::holds).sum::<f32>() / 4.0;
        let brakes = 1.0 - LESS_BRAKING * self.brake;
        lerp(ROUND[0], ROUND[1], part) * holds.min(1.0) * brakes * GRAVITY
    }

    /// How fast it should turn to the right, for how the wheel is.
    fn wanted_spin(&self, go: f32) -> f32 {
        let round = atan2(self.roundest(go.abs()) * WHEELBASE, go * go);
        let (sin, cos) = sin_cos(self.helm * round.min(LOCK));
        go * sin / cos / WHEELBASE
    }

    /// The hands take their time, on a keyboard too; the wheel all over is as
    /// much as the tyres do well, at any speed.
    pub(super) fn turn_the_wheel(&mut self, asked: f32, part: f32) {
        let speed = self.velocity().length();
        let back = asked * self.helm < 0.0 || asked.abs() < self.helm.abs();
        let time = if back {
            HANDS_BACK
        } else {
            lerp(HANDS[0], HANDS[1], (speed / 35.0).min(1.0))
        };
        self.helm += (asked - self.helm).clamp(-part / time, part / time);
        let round = atan2(self.roundest(speed) * WHEELBASE, speed * speed);
        let most = (round + LEAD * (speed / 16.0).min(1.0)).min(LOCK);
        self.steer = (self.helm * most + self.slide_angle()).clamp(-LOCK, LOCK);
    }

    /// When the tail comes out, the front wheels look where the car goes.
    fn slide_angle(&self) -> f32 {
        let ahead = facing(self.yaw);
        let go = self.velocity().dot(ahead);
        // Slowly the tail always goes in: it is no slide.
        if go < 7.0 || self.is_over() {
            return 0.0;
        }
        let side = self.velocity().dot(right_of(ahead)) + self.mass.spin.y * WHEELBASE / 2.0;
        let slide = atan2(side, go);
        let over = (slide.abs() - SLIDE_FROM).max(0.0) * INTO_SLIDE;
        slide.signum() * over.min(FARTHEST) * ((go - 7.0) / 5.0).min(1.0)
    }

    /// The grip of the ground under an axle, for its weight.
    fn grip(&self, wheels: [usize; 2]) -> f32 {
        wheels
            .into_iter()
            .map(|index| {
                let wheel = &self.wheels[index];
                let load = if wheel.grips {
                    lerp(1.0, wheel.load.min(2.0), FELT)
                } else {
                    0.0
                };
                wheel.holds() * load * GRAVITY / 4.0
            })
            .sum()
    }

    /// What the feet ask, for how fast it goes ahead.
    fn feet(&mut self, pedals: &Pedals, go: f32, part: f32) -> Feet {
        let (gas, brake) = (pedals.gas(), pedals.brake());
        let burns = gas > 0.3 && brake > 0.3 && go.abs() < BURNS_UP_TO && !pedals.hand_brake;
        let pace = if burns { BURNS_IN } else { -BURNS_OUT };
        self.burning = (self.burning + pace * part).clamp(0.0, 1.0);
        // The same pedal brakes, and backs when it is still.
        self.braking = brake > 0.0 && (go > 0.6 || burns) || gas > 0.0 && go < -0.6;
        self.brake = match (self.braking, brake > 0.0) {
            (false, _) => 0.0,
            (true, true) => brake,
            (true, false) => gas,
        };
        self.gas = if self.braking && !burns {
            0.0
        } else {
            gas.max(brake)
        };
        let (mut drive, mut hold) = (0.0, 0.0);
        if self.braking {
            hold = self.brake * BRAKES * GRAVITY;
        } else if gas > 0.0 {
            drive = gas * (POWER / go.max(1.0)).min(PUSH) / MASS;
            if self.is_changing() {
                drive *= MEANWHILE;
            }
        } else if brake > 0.0 {
            if go > -BACKWARDS {
                drive = -brake * PUSH * 0.75 / MASS;
            }
        } else if go.abs() < 0.6 {
            // Nearly still, one leaves it in gear: it does not roll away.
            hold = BRAKES * GRAVITY;
        } else {
            hold = HOLDING / MASS;
        }
        Feet { drive, brake: hold }
    }

    /// Engine, brakes and tyres; everything over the mass.
    pub(super) fn roll_on(&mut self, pedals: &Pedals, part: f32, push: &mut Push) {
        let going = self.going();
        let feet = self.feet(pedals, going.go, part);
        let quick = self.mass.velocity.length();
        let air = (DRAG * quick * quick + ROLLING * (quick / 2.0).min(1.0)) / MASS;
        push.force -= self.mass.velocity.normalize_or_zero() * air;
        if self.is_over() {
            return;
        }
        let (force, torque) = if self.burning > 0.0 && self.braking {
            self.burn(pedals, &going, part)
        } else {
            self.hold_on(pedals, &going, feet, part)
        };
        push.force += going.ahead * force.x + going.right * force.y;
        // What the tyres do down there nods and leans the body up here.
        let low = -going.up * WEIGHT_AT;
        let shown = going.ahead * force.x * DIPS + going.right * force.y * LEANS;
        push.torque += going.up * torque + low.cross(shown);
    }

    /// The two axles, each with its grip: the push ahead and to the right,
    /// and how hard it turns the car to the left.
    fn hold_on(&mut self, pedals: &Pedals, going: &Going, feet: Feet, part: f32) -> (Vec2, f32) {
        let Going { go, slip, spin, .. } = *going;
        let half = WHEELBASE / 2.0;
        let (sin, cos) = sin_cos(self.steer);
        let slow = (1.0 - go.abs() / LOOSE_UP_TO).max(0.0);
        let loose = LOOSE * pedals.gas() * slow * self.helm.abs() + 0.5 * self.burning;
        let (mut push, mut torque) = (Vec2::ZERO, 0.0);
        // Each axle brakes for the weight it carries: braking the tail is
        // light, and with half of the brakes on it, it would come round.
        let grips = [self.grip([0, 1]), self.grip([2, 3])];
        let whole = (grips[0] + grips[1]).max(0.01);
        for (axle, wheels) in [[0, 1], [2, 3]].into_iter().enumerate() {
            let front = axle == 0;
            let grip = grips[axle];
            let reach = if front { half } else { -half };
            // How this axle moves, along its wheels and across them.
            let side = slip - spin * reach;
            let (along, across) = if front {
                (cos * go + sin * side, cos * side - sin * go)
            } else {
                (go, side)
            };
            let locked = !front && pedals.hand_brake;
            let hold = if locked {
                grip * 0.75
            } else {
                feet.brake * grip / whole
            };
            let share = if front { IN_FRONT } else { 1.0 - IN_FRONT };
            // A brake stops, it does not push back.
            let still = (along.abs() * 0.5 / part).min(hold);
            let long = feet.drive * share - along.signum() * still;
            let long = long.clamp(-grip * BITE, grip * BITE);
            // What is left of the grip goes sideways.
            let spent = long / BITE;
            let spare = (grip * grip - spent * spent).max(0.0);
            let spare = spare.sqrt().max(grip * KEPT) * HOLD[axle];
            let spare = match (front, locked) {
                (true, _) => spare,
                (false, true) => spare * LOCKED,
                (false, false) => spare * (1.0 - loose),
            };
            let angle = atan2(across, along.abs() + 0.5);
            let (hold, _) = sin_cos(SHAPE * atan2(STIFF * angle, 1.0));
            // Never more than what stops the sliding in this instant.
            let most = across.abs() * 0.5 / part;
            let lateral = -(hold * spare).clamp(-most, most);
            let slides = (across.abs() - 1.2).max(0.0) / 5.0;
            let slides = if locked {
                slides + along.abs() / 12.0
            } else {
                slides
            };
            let slides = slides.min(1.0);
            if grip > 0.0 {
                self.sliding = self.sliding.max(slides);
            }
            let force = if front {
                Vec2::new(cos * long - sin * lateral, sin * long + cos * lateral)
            } else {
                Vec2::new(long, lateral)
            };
            push += force;
            torque -= force.y * reach;
            let spinning = if front { 0.0 } else { self.burning };
            for index in wheels {
                let quick = if locked { 0.0 } else { along };
                let pace = lerp(quick / WHEEL_RADIUS, SPINNING, spinning);
                let wheel = &mut self.wheels[index];
                wheel.turn = wrap_angle(wheel.turn + pace * part);
                wheel.slips = wheel.slips.max(slides).max(spinning);
            }
        }
        let down = self.wheels.iter().filter(|wheel| wheel.grips).count();
        if down >= 3 && !pedals.hand_brake {
            // Not more than a car that slides can be asked.
            let late = (-self.wanted_spin(go) - spin).clamp(-HURRIED, HURRIED);
            torque += late * OBEYS * INERTIA.y * (1.0 - self.burning);
        }
        // A little is lost turning on the spot.
        torque -= spin * 0.35 * INERTIA.y;
        (push, torque)
    }

    /// Brake and accelerator together: the front wheels are held and stay
    /// where they are, the rear ones spin and smoke, and the wheel in the
    /// hands swings the tail around the front.
    fn burn(&mut self, pedals: &Pedals, going: &Going, part: f32) -> (Vec2, f32) {
        let Going { go, slip, spin, .. } = *going;
        let half = WHEELBASE / 2.0;
        let (front, rear) = (self.grip([0, 1]), self.grip([2, 3]));
        // A held wheel stops whichever way it is dragged.
        let drags = Vec2::new(go, slip - spin * half);
        let most = (drags.length() * 0.45 / part).min(front * HELD);
        let held = -drags.normalize_or_zero() * most;
        let wanted = -self.helm * PIVOTS * self.burning * pedals.gas();
        let swing = (wanted - spin) * PIVOTS_IN * (INERTIA.y + half * half) / WHEELBASE;
        let swing = swing.clamp(-rear * 1.1, rear * 1.1);
        let ahead = (rear * SMOKES * self.burning).min(front);
        self.sliding = self.sliding.max(self.burning);
        for index in [2, 3] {
            let wheel = &mut self.wheels[index];
            wheel.turn = wrap_angle(wheel.turn + SPINNING * self.burning * part);
            wheel.slips = wheel.slips.max(self.burning);
        }
        let push = Vec2::new(held.x + ahead, held.y + swing);
        (push, -held.y * half + swing * half)
    }
}

/// The heaviest it is, and the strongest it brakes: for who reads the numbers.
const _: () = assert!(BRAKES < BITE && HEAVY > GRAVITY);
