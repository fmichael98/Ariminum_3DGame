//! What pushes the car along the ground: engine, brakes, and the tyres that
//! hold, slide and smoke.
//!
//! On the plane under the wheels it is the classic two-axle model: every axle
//! has a grip that depends on the weight it carries at that instant, on the
//! ground and on the speed, and spends it between going, braking and turning:
//! who asks for both has some of each. Sideways it has a peak at a few
//! degrees and less beyond it: a slide holds less than a bend.
//!
//! Grips are over the weight the car has here ([`HEAVY`]), so that stopping,
//! turning and tipping over stay in proportion, as in a real one. Where the
//! numbers come from is in `docs/GUIDA.md`.

use glam::{Vec2, Vec3};

use super::{Car, HEAVY, INERTIA, Pedals, TRACK, WEIGHT_AT, WHEEL_RADIUS, WHEELBASE, Wheel};
use crate::around::Push;
use crate::math::{atan2, facing, lerp, right_of, sin_cos, wrap_angle};
use crate::units::DT;

/// What its weight is when force and speed are what is given, in kilograms.
const MASS: f32 = 1450.0;
/// What the engine gives, in newton metres, every this much of its revs: a
/// small turbo, full from the middle on, that has no more breath at the end.
const TORQUE: [f32; 9] = [
    130.0, 175.0, 235.0, 295.0, 320.0, 322.0, 305.0, 268.0, 215.0,
];
/// The revs where it ends, in radians per second (6500 a minute), and what
/// of the torque gets to the wheels.
const REVS: f32 = 680.0;
const ARRIVES: f32 = 0.9;
/// Setting off, the clutch slips and the engine is kept up here.
const CLUTCH_AT: f32 = 0.5;
/// How long it takes to answer the pedal, in seconds.
const ANSWERS: f32 = 0.07;
/// Where the engine is held back, in metres per second, and where it gives
/// nothing any more: the top speed of the real car this one looks like, 185
/// an hour. With the engine of another it would go on well over 210, and no
/// street is for that.
const GOVERNED: [f32; 2] = [50.0, 52.0];
/// What it holds back when nobody accelerates: slowly turning, and how much
/// more at the end of its revs, in newton metres.
const HOLDS: [f32; 2] = [34.0, 66.0];
/// Backwards it has less: part of the first gear.
const BACK: f32 = 0.6;
/// How fast it goes backwards at the most.
pub(super) const BACKWARDS: f32 = 19.0;
/// The part of the push that goes to the front wheels.
const IN_FRONT: f32 = 0.4;
/// Air: newtons for every (m/s)²; and the rolling of the tyres, in newtons.
const DRAG: f32 = 0.54;
const ROLLING: f32 = 190.0;

/// How hard the brakes squeeze with the pedal all down, over the weight: a
/// little more than the tyres hold, and the front ones do most of it.
const BRAKES: f32 = 1.5;
const BRAKES_IN_FRONT: f32 = 0.66;
/// The pressure follows the foot: how late, in seconds, going down and up,
/// and how much of it can come in a second.
const SQUEEZES: f32 = 0.05;
const LETS_GO: f32 = 0.04;
const PRESSURE: f32 = 5.5;
/// Where the tyres would lock, the pressure is let out and comes back, so
/// many times a second, by this part.
const PULSES: f32 = 9.0;
const PULSE: f32 = 0.13;
/// The rear wheels are held farther from locking, or the tail comes round.
const SAFE_BEHIND: f32 = 0.8;
/// Nearly still the foot gives way, and it stops without a jerk: below this
/// speed, and what is left of the pressure at the end.
const EASES: f32 = 3.0;
const EASED: f32 = 0.35;

/// The most the front wheels turn.
const LOCK: f32 = 0.68;
/// How long the hands take to turn the wheel all the way, slowly and fast,
/// in seconds; and to bring it back, where the tyres hardly push it and where
/// they do all the work.
const HANDS: [f32; 2] = [0.10, 0.25];
const HANDS_BACK: [f32; 2] = [0.16, 0.10];
/// Sliding sideways more than this behind, the front wheels turn into the
/// slide by this part of it, and never farther than this.
const SLIDE_FROM: f32 = 0.14;
const INTO_SLIDE: f32 = 0.85;
const FARTHEST: f32 = 0.55;
/// What the brakes of a single wheel do to keep it on its way, as in every
/// car with a stability control: how eagerly, per second, and up to how much,
/// in radians per second.
const OBEYS: f32 = 9.0;
const HURRIED: f32 = 0.3;
/// The same when it turns more than that: the tail is coming round.
const HELD_BACK: f32 = 0.7;
/// With the brakes all on, the tail is light and the front tyres have other to
/// do: how much less it is asked to go round, and the front wheels to slide.
const LESS_BRAKING: f32 = 0.4;
/// With the hand brake the tail swings round at this pace and not much more,
/// in radians per second: the corner of a street, not a spinning top.
const SWINGS: f32 = 2.2;
/// How far one sees the front wheels turned with the wheel all over: standing,
/// and from this speed on. What makes the car turn there is a few degrees, and
/// it looks as if nothing happened.
const SEEN: [f32; 2] = [0.66, 0.42];
const SEEN_AT: f32 = 30.0;
/// The shape of the grip of a tyre against how much it slides sideways: the
/// peak is at eight degrees, and four fifths of it are left all across.
const STIFF: f32 = 14.0;
const SHAPE: f32 = 1.45;
/// Where that peak is, in radians: with the wheel all over the front tyres
/// slide a little beyond it, and the nose goes wide.
const PEAK: f32 = 0.135;
const BEYOND: f32 = 1.12;
/// The grip going and braking, over the weight on the tyre.
const BITE: f32 = 1.2;
/// The rear tyres hold a little more sideways than the front ones: at the
/// limit it is the nose that goes wide, not the tail that comes round.
const BEHIND: f32 = 1.085;
/// Of the grip of the rear tyres, what the gas can take from a bend: pushed
/// hard the tail comes out a little.
const LOOSE: f32 = 0.45;
/// A tyre holds less the faster it goes: standing, and at this speed.
const SLOWLY: f32 = 1.05;
const QUICKLY: f32 = 0.94;
const QUICK: f32 = 50.0;
/// With twice the weight on it a tyre holds a little less than twice.
const TIRED: f32 = 0.07;
/// How long a tyre takes to feel the weight that comes on it, in seconds.
const FEELS_IN: f32 = 0.04;
/// What is left of the grip of a wheel that slides or is locked.
const LOCKED: f32 = 0.95;
/// How much more the body dips, over what so low a weight would do: it shows
/// it, and the front tyres feel it, as in a car of this height.
const DIPS: f32 = 1.35;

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
const HELD: f32 = 2.5;
/// What the spinning wheels still push ahead, over their grip: less than the
/// front brakes hold.
const SMOKES: f32 = 0.2;

/// The gears: metres per second at the end of each.
const GEARS: [f32; 5] = [14.8, 23.9, 34.0, 45.5, 63.5];
/// How long a change of gear takes: nothing pushes meanwhile.
const CHANGE: f32 = 0.2;
/// Where in a gear one goes up, and where in the one below one goes down:
/// taking it easy, and in a hurry.
const UP: [f32; 2] = [0.62, 0.97];
const DOWN: [f32; 2] = [0.42, 0.78];
/// How quickly the gearbox understands which of the two it is, per second.
const UNDERSTANDS: f32 = 1.6;

/// How well the tyres hold sideways.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tyres {
    /// Much better than real ones: in streets five metres wide who plays has
    /// no fear and no time.
    #[default]
    Generous,
    /// As those of a good car on dry asphalt.
    Real,
}

impl Tyres {
    /// The grip sideways over the weight, standing and at speed [`QUICK`].
    pub(super) const fn aside(self) -> [f32; 2] {
        match self {
            // Hardly less when it goes fast: there one misses it most.
            Self::Generous => [1.70, 1.66],
            Self::Real => [1.0, 0.89],
        }
    }

    /// The same at a speed.
    pub(super) fn holds(self, speed: f32) -> f32 {
        let [slowly, quickly] = self.aside();
        lerp(slowly, quickly, (speed / QUICK).min(1.0))
    }
}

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
        // Setting off the clutch slips, and the engine turns faster than that.
        let revs = if self.gear == 0 && !self.is_changing() {
            revs.max(CLUTCH_AT * self.answers)
        } else {
            revs
        };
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

    /// How much of what the tyres can hold the brakes take, from 0 to 1.
    fn braked(&self) -> f32 {
        (self.brake * BRAKES / BITE).min(1.0)
    }

    /// What the speed leaves of the grip of a tyre.
    fn quickly(speed: f32) -> f32 {
        lerp(SLOWLY, QUICKLY, (speed / QUICK).min(1.0))
    }

    /// How hard the tyres can push it round at the most, in m/s².
    pub(super) fn roundest(&self, speed: f32) -> f32 {
        let holds = self.wheels.iter().map(Wheel::holds).sum::<f32>() / 4.0;
        let brakes = 1.0 - LESS_BRAKING * self.braked();
        self.tyres.holds(speed) * holds.min(1.0) * brakes * HEAVY
    }

    /// How fast it should turn to the right, for how the wheel is: never more
    /// than the tyres can do.
    fn wanted_spin(&self, go: f32) -> f32 {
        let round = atan2(self.roundest(go.abs()) * WHEELBASE, go * go);
        let (sin, cos) = sin_cos(self.helm * round.min(LOCK));
        go * sin / cos / WHEELBASE
    }

    /// The hands take their time, on a keyboard too. The wheel all over is as
    /// much as the front tyres can use at that speed, and a little more; let
    /// go, they bring it back by themselves, the harder they work the sooner.
    pub(super) fn turn_the_wheel(&mut self, asked: f32, part: f32) {
        let speed = self.velocity().length();
        let back = asked * self.helm < 0.0 || asked.abs() < self.helm.abs();
        let time = if back {
            let works = self.mass.spin.y.abs() * speed / self.roundest(speed).max(0.1);
            lerp(HANDS_BACK[0], HANDS_BACK[1], works.min(1.0))
        } else {
            lerp(HANDS[0], HANDS[1], (speed / 40.0).min(1.0))
        };
        self.helm += (asked - self.helm).clamp(-part / time, part / time);
        let round = atan2(self.roundest(speed) * WHEELBASE, speed * speed);
        let slides = PEAK * BEYOND * (1.0 - LESS_BRAKING * self.braked());
        let most = (round + slides * (speed / 16.0).min(1.0)).min(LOCK);
        self.steer = (self.helm * most + self.slide_angle()).clamp(-LOCK, LOCK);
    }

    /// When the tail comes out, the front wheels look where the car goes.
    fn slide_angle(&self) -> f32 {
        let ahead = facing(self.yaw);
        let go = self.velocity().dot(ahead);
        let speed = self.velocity().length();
        // Slowly the tail always goes in: it is no slide.
        if go < 1.0 || speed < 7.0 || self.is_over() {
            return 0.0;
        }
        let side = self.velocity().dot(right_of(ahead)) + self.mass.spin.y * WHEELBASE / 2.0;
        let slide = atan2(side, go);
        let over = (slide.abs() - SLIDE_FROM).max(0.0) * INTO_SLIDE;
        slide.signum() * over.min(FARTHEST) * ((speed - 7.0) / 5.0).min(1.0)
    }

    /// The tyres feel the weight that comes on them, a little late.
    fn feel_the_weight(&mut self, part: f32) {
        for wheel in &mut self.wheels {
            let now = if wheel.grips {
                wheel.load.min(2.6)
            } else {
                0.0
            };
            wheel.carries += (now - wheel.carries) * (part / FEELS_IN).min(1.0);
            if !wheel.grips {
                wheel.carries = 0.0;
            }
        }
    }

    /// What an axle would hold with a grip of one, in m/s²: for the weight it
    /// carries, the ground it stands on and the speed.
    fn grip(&self, wheels: [usize; 2]) -> f32 {
        let under = wheels.into_iter().map(|index| {
            let wheel = &self.wheels[index];
            let tired = 1.0 + TIRED - TIRED * wheel.carries;
            wheel.holds() * wheel.carries * tired / 4.0
        });
        under.sum::<f32>() * Self::quickly(self.velocity().length()) * HEAVY
    }

    /// What the engine pushes at the wheels with the pedal all down, over the
    /// mass.
    pub(super) fn pulls(&self, go: f32) -> f32 {
        let end = GEARS[self.gear.min(GEARS.len() - 1)];
        let revs = go.max(0.0) / end;
        // Past the end of its revs it gives nothing, until the gear changes.
        if revs > 1.02 {
            return 0.0;
        }
        let revs = if self.gear == 0 {
            revs.max(CLUTCH_AT)
        } else {
            revs.max(0.1)
        };
        let at = revs * (TORQUE.len() - 1) as f32;
        let low = (at as usize).min(TORQUE.len() - 2);
        let torque = lerp(TORQUE[low], TORQUE[low + 1], (at - low as f32).min(1.0));
        let [from, to] = GOVERNED;
        let left = ((to - go) / (to - from)).clamp(0.0, 1.0);
        torque * ARRIVES * REVS / end / MASS * left
    }

    /// What the engine holds back with nobody on the pedal, over the mass.
    fn holds_back(&self, go: f32) -> f32 {
        let end = GEARS[self.gear.min(GEARS.len() - 1)];
        let revs = (go.abs() / end).min(1.0);
        (HOLDS[0] + HOLDS[1] * revs) * REVS / end / MASS
    }

    /// What the feet ask, for how fast it goes ahead.
    fn feet(&mut self, pedals: &Pedals, go: f32, part: f32) -> Feet {
        let (gas, brake) = (pedals.gas(), pedals.brake());
        // With the hand brake too, for who has that habit: but only from a
        // standstill, or it would end every slide.
        let held = if pedals.hand_brake {
            self.burning > 0.0 || self.velocity().length() < 1.0
        } else {
            brake > 0.3
        };
        let burns = gas > 0.3 && held && go.abs() < BURNS_UP_TO;
        let pace = if burns { BURNS_IN } else { -BURNS_OUT };
        self.burning = (self.burning + pace * part).clamp(0.0, 1.0);
        // The same pedal brakes, and backs when it is still.
        self.braking = burns || brake > 0.0 && go > 0.6 || gas > 0.0 && go < -0.6;
        let foot = match (self.braking, brake > 0.0) {
            (false, _) => 0.0,
            (true, true) => brake,
            (true, false) => gas,
        };
        // Near the end the foot gives way a little.
        let eased = lerp(EASED, 1.0, (go.abs() / EASES).min(1.0));
        let foot = foot * if burns { 1.0 } else { eased };
        let late = if foot > self.brake { SQUEEZES } else { LETS_GO };
        let more = (foot - self.brake) * (part / late).min(1.0);
        self.brake += more.min(PRESSURE * part);
        self.gas = if self.braking && !burns {
            0.0
        } else {
            gas.max(brake)
        };
        let asks = if self.braking || self.is_changing() {
            0.0
        } else {
            gas.max(brake)
        };
        self.answers += (asks - self.answers) * (part / ANSWERS).min(1.0);
        let (mut drive, mut hold) = (0.0, self.brake * BRAKES * HEAVY);
        if self.braking || self.is_changing() {
            // The clutch is open at once; closing it takes its time.
            self.answers = 0.0;
        }
        if self.braking {
            // Nothing pushes.
        } else if gas > 0.0 {
            drive = self.answers * self.pulls(go);
        } else if brake > 0.0 {
            if go > -BACKWARDS {
                drive = -self.answers * self.pulls(0.0) * BACK;
            }
        } else if go.abs() < 0.6 {
            // Nearly still, one leaves it in gear: it does not roll away.
            hold = BRAKES * HEAVY;
        } else if !self.is_changing() {
            hold += self.holds_back(go);
        }
        Feet { drive, brake: hold }
    }

    /// Engine, brakes and tyres; everything over the mass.
    pub(super) fn roll_on(&mut self, pedals: &Pedals, part: f32, push: &mut Push) {
        self.feel_the_weight(part);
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
        let shown = going.ahead * force.x * DIPS + going.right * force.y;
        push.torque += going.up * torque + low.cross(shown);
    }

    /// What of the squeeze of the brakes gets to the ground: no more than the
    /// tyres hold, and then by pulses.
    fn unlocked(&mut self, squeezes: [f32; 2], grips: [f32; 2], part: f32) -> [f32; 2] {
        let most = [grips[0] * BITE, grips[1] * BITE * SAFE_BEHIND];
        let locks = squeezes[0] > most[0] && self.velocity().length() > EASES;
        self.pulse = if locks {
            (self.pulse + PULSES * part).fract()
        } else {
            0.0
        };
        // Let out at once, and back little by little.
        let out = if self.pulse < 0.25 {
            self.pulse / 0.25
        } else {
            (1.0 - self.pulse) / 0.75
        };
        let left = 1.0 - PULSE * out;
        [
            squeezes[0].min(most[0] * left),
            squeezes[1].min(most[1] * left),
        ]
    }

    /// The two axles, each with its grip: the push ahead and to the right,
    /// and how hard it turns the car to the left.
    fn hold_on(&mut self, pedals: &Pedals, going: &Going, feet: Feet, part: f32) -> (Vec2, f32) {
        let Going { go, slip, spin, .. } = *going;
        let half = WHEELBASE / 2.0;
        let (sin, cos) = sin_cos(self.steer);
        let (mut push, mut torque) = (Vec2::ZERO, 0.0);
        let grips = [self.grip([0, 1]), self.grip([2, 3])];
        let squeezes = [
            feet.brake * BRAKES_IN_FRONT,
            feet.brake * (1.0 - BRAKES_IN_FRONT),
        ];
        let brakes = self.unlocked(squeezes, grips, part);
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
            // Never more than what stops it in this instant.
            let stops = |speed: f32| speed.abs() * 0.5 / part;
            let force = if locked {
                // A wheel that does not turn is dragged, and holds against
                // wherever it goes.
                let goes = Vec2::new(along, across);
                let most = (grip * LOCKED).min(stops(goes.length()));
                -goes.normalize_or_zero() * most
            } else {
                let share = if front { IN_FRONT } else { 1.0 - IN_FRONT };
                let held = brakes[axle].min(stops(along));
                let long = (feet.drive * share - along.signum() * held) / (grip * BITE).max(0.01);
                let speed = self.velocity().length();
                // The speed is already in the grip: here, only how much less
                // these tyres mind it.
                let aside = self.tyres.holds(speed) / Self::quickly(speed);
                let aside = aside * if front { 1.0 } else { BEHIND };
                let angle = atan2(across, along.abs() + 0.5);
                let (holds, _) = sin_cos(SHAPE * atan2(STIFF * angle, 1.0));
                let given = if front {
                    // Asked for both, it gives some of each.
                    let asked = Vec2::new(long, -holds);
                    asked / asked.length().max(1.0)
                } else {
                    // Behind, the brakes leave the tyres what they need to
                    // stay on the line; the gas takes a little of it.
                    let left = (1.0 - holds * holds).max(0.0).sqrt();
                    let long = long.clamp(-left, left.max(LOOSE));
                    let aside = (1.0 - long * long).max(0.0).sqrt();
                    Vec2::new(long, -holds.clamp(-aside, aside))
                };
                let most = stops(across);
                Vec2::new(
                    given.x * grip * BITE,
                    (given.y * grip * aside).clamp(-most, most),
                )
            };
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
                Vec2::new(cos * force.x - sin * force.y, sin * force.x + cos * force.y)
            } else {
                force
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
            let wanted = -self.wanted_spin(go);
            let late = wanted - spin;
            let comes_round = late * spin < 0.0;
            let most = if comes_round { HELD_BACK } else { HURRIED };
            let late = late.clamp(-most, most);
            torque += late * OBEYS * INERTIA.y * (1.0 - self.burning);
        }
        if pedals.hand_brake && spin.abs() > SWINGS {
            torque -= (spin - SWINGS * spin.signum()) * OBEYS * INERTIA.y;
        }
        // A little is lost turning on the spot.
        torque -= spin * 0.6 * INERTIA.y;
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
        let swing = swing.clamp(-rear * 0.8, rear * 0.8);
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

/// On the flat it slides before it tips over, whatever the tyres; and the
/// brakes can lock the wheels.
const _: () = {
    let tips = TRACK / (2.0 * WEIGHT_AT);
    assert!(Tyres::Generous.aside()[0] * BEHIND < tips);
    assert!(Tyres::Real.aside()[0] < Tyres::Generous.aside()[1] && BRAKES > BITE);
};
