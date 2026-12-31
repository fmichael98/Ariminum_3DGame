//! A car: a weight on four springs, pushed by its tyres.
//!
//! On the plan it is the classic two-axle model: every axle has a grip that
//! depends on the weight it carries and on the ground, spent between going,
//! braking and turning. Up and down every wheel has a spring that follows
//! the ground, so that kerbs, steps, slopes and jumps come by themselves.
//! On top of it there are the helps of an arcade game, or it is hard work on
//! a keyboard: hands that take their time, a wheel that never asks the tyres
//! for more than they have, and that turns into a slide by itself.
//! Measures are those of a compact off-roader of the early 2000s, the same as
//! `assets/veicoli/rav4.glb`.

use glam::Vec2;

use crate::math::{atan2, facing, lerp, right_of, sin_cos, wrap_angle};
use crate::matter::Matter;
use crate::units::{Axis, DT};
use crate::walkable::{STEP_RISE, Stature};
use crate::world::World;

/// From the middle, between the axles, to the front bumper and to the spare
/// wheel behind.
pub const NOSE: f32 = 2.03;
/// See [`NOSE`].
pub const TAIL: f32 = 2.19;
/// From side to side, and from the ground to the roof.
pub const WIDE: f32 = 1.75;
/// See [`WIDE`].
pub const TALL: f32 = 1.64;
/// From the front axle to the rear one, and between two wheels of an axle.
pub const WHEELBASE: f32 = 2.44;
/// See [`WHEELBASE`].
pub const TRACK: f32 = 1.48;
/// Of a wheel with its tyre.
pub const WHEEL_RADIUS: f32 = 0.331;
/// Where the wheels are, from the middle: ahead and to the right; front
/// left, front right, rear left, rear right.
pub const WHEELS: [Vec2; 4] = [
    Vec2::new(WHEELBASE / 2.0, -TRACK / 2.0),
    Vec2::new(WHEELBASE / 2.0, TRACK / 2.0),
    Vec2::new(-WHEELBASE / 2.0, -TRACK / 2.0),
    Vec2::new(-WHEELBASE / 2.0, TRACK / 2.0),
];

const MASS: f32 = 1400.0;
/// Around the vertical, across and along, over the mass.
const YAW_INERTIA: f32 = 1.75;
const PITCH_INERTIA: f32 = 1.5;
const ROLL_INERTIA: f32 = 0.42;
/// How high the weight is.
const WEIGHT_AT: f32 = 0.55;
const GRAVITY: f32 = 9.81;
/// What reaches the wheels, in watts, and the most they push, in newtons:
/// twice the real engine, or streets are never long enough.
const POWER: f32 = 165_000.0;
const PUSH: f32 = 10_500.0;
/// Air: newtons for every (m/s)².
const DRAG: f32 = 0.52;
/// Rolling, and the engine that holds back when nobody accelerates.
const ROLLING: f32 = 180.0;
const HOLDING: f32 = 1300.0;
/// The brakes, over the weight.
const BRAKES: f32 = 1.15;
/// Of the grip an axle has, the part that braking and going never take: it
/// is what keeps the tail behind and the wheel alive with the brakes on.
const KEPT: f32 = 0.7;
/// Leaves and twigs: the part of the speed they take off every second.
const LEAVES: f32 = 0.55;
/// How fast it goes backwards at the most.
const BACKWARDS: f32 = 19.0;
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
/// The shape of the grip of a tyre against how much it slides sideways.
const STIFF: f32 = 14.0;
const SHAPE: f32 = 1.45;
/// How much better than real ones these tyres hold sideways, in front and
/// behind: in streets five metres wide who plays has no fear and no time. A
/// little more behind, or it would spin; well over [`ROUND`], so that in a
/// bend there is always some left.
const HOLD: [f32; 2] = [2.8, 3.1];
/// The same going and braking.
const BITE: f32 = 1.4;
/// How far the front tyres slide sideways to go round like that.
const LEAD: f32 = 0.055;
/// Pushed hard from low speed in a bend the tail comes out a little: the
/// part of its hold that goes, and up to which speed.
const LOOSE: f32 = 0.12;
const LOOSE_UP_TO: f32 = 16.0;
/// How much the body leans and dips, over what the weight says: less in a
/// bend, where these tyres hold more than real ones and it must not stand on
/// two wheels; more braking and starting, where it shows the weight.
const LEANS: f32 = 0.38;
const DIPS: f32 = 1.15;
/// How much of the weight that moves between the wheels the tyres feel. All
/// of it and, braking hard, those behind hold nothing: the tail comes round.
const FELT: f32 = 0.35;
/// A wheel this near the ground, in a bend taken braking, still counts as if
/// it touched: in the air is after a jump, not when the body leans.
const NEARLY: f32 = 0.09;
/// Braking hard it goes round this much less: the tyres do one thing or the
/// other.
const LESS_BRAKING: f32 = 0.3;
/// Springs: stiffness and damping of one wheel over the mass it carries.
const SPRING: f32 = 95.0;
const DAMPER: f32 = 7.0;
/// How far a spring gives before the stop, from where it rests.
const TRAVEL: f32 = 0.16;
/// Parts of a step the movement on the plan is worked out in.
const PARTS: u8 = 4;
/// Of every round thing its edge is made of.
const EDGE: f32 = 0.3;
/// What is left of the speed against a wall.
const BOUNCE: f32 = 0.12;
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

/// What hands and feet ask of the car.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pedals {
    /// To the right (+) or to the left (−).
    pub steer: Axis,
    /// Ahead (+); braking, then backwards (−).
    pub gas: Axis,
    /// The hand brake.
    pub hand_brake: bool,
}

/// A wheel.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Wheel {
    /// How high the ground under it is, as the tyre feels it.
    ground: f32,
    /// What it stands on.
    matter: Option<Matter>,
    /// How far it has turned.
    turn: f32,
    /// What it carries, over its share at rest: 0 in the air.
    load: f32,
    /// How much its spring is pressed, from where it rests.
    pressed: f32,
    /// Whether the tyre pushes on the ground, or is about to.
    grips: bool,
}

impl Wheel {
    /// How far it has turned, in radians.
    pub fn turn(&self) -> f32 {
        self.turn
    }

    /// How much higher than at rest it is under the body.
    pub fn pressed(&self) -> f32 {
        self.pressed
    }

    /// How well a tyre holds on what is under it: 1 on asphalt.
    fn holds(&self) -> f32 {
        match self.matter {
            Some(Matter::Asphalt | Matter::Other) | None => 1.0,
            Some(Matter::Gravel) => 0.72,
            Some(Matter::Earth | Matter::Foliage) => 0.66,
            Some(Matter::Water) => 0.3,
            Some(_) => 0.96,
        }
    }

    /// Whether it touches the ground.
    pub fn is_down(&self) -> bool {
        self.load > 0.0
    }

    /// What it stands on.
    pub fn matter(&self) -> Option<Matter> {
        self.matter.filter(|_| self.is_down())
    }
}

/// See the [module docs](self).
#[derive(Debug, Clone, PartialEq)]
pub struct Car {
    at: Vec2,
    yaw: f32,
    velocity: Vec2,
    /// Turning towards the left, in radians a second.
    spin: f32,
    /// How high the bottom of the wheels would be at rest.
    height: f32,
    rise: f32,
    /// Nose up (+), and leaning to the right (+).
    pitch: f32,
    roll: f32,
    pitching: f32,
    rolling: f32,
    /// How far the wheel in the hands is turned to the right, from −1 to 1.
    helm: f32,
    /// How far the front wheels are turned to the right.
    steer: f32,
    /// The gear, from 0, and how long it is still being changed.
    gear: usize,
    changing: f32,
    /// How much of a hurry whoever drives has been in lately, from 0 to 1.
    hurry: f32,
    wheels: [Wheel; 4],
    /// The last push and its side, over the mass: ahead and to the right.
    pushed: Vec2,
    /// How much the tyres slide, from 0 to 1.
    sliding: f32,
    gas: f32,
    /// How far the brake is down, from 0 to 1.
    brake: f32,
    braking: bool,
    /// Some of it is in a hedge.
    in_leaves: bool,
}

/// What happened to it in a step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Bump {
    /// Against something, this fast (metres per second).
    Wall(f32),
    /// The springs hit their stops, this fast.
    Ground(f32),
}

impl Car {
    /// A car at rest somewhere.
    pub fn parked(world: &World, at: Vec2, yaw: f32) -> Self {
        let mut car = Self {
            at,
            yaw: wrap_angle(yaw),
            velocity: Vec2::ZERO,
            spin: 0.0,
            height: world.walkable().top_support(at).height(),
            rise: 0.0,
            pitch: 0.0,
            roll: 0.0,
            pitching: 0.0,
            rolling: 0.0,
            helm: 0.0,
            steer: 0.0,
            gear: 0,
            changing: 0.0,
            hurry: 0.0,
            wheels: [Wheel::default(); 4],
            pushed: Vec2::ZERO,
            sliding: 0.0,
            gas: 0.0,
            brake: 0.0,
            braking: false,
            in_leaves: false,
        };
        for index in 0..4 {
            let under = world.footing(car.wheel_at(index), car.height + STEP_RISE);
            car.wheels[index].ground = under.height;
            car.wheels[index].matter = Some(under.matter);
            car.wheels[index].load = 1.0;
            car.wheels[index].grips = true;
        }
        let ground = |of: [usize; 2]| of.map(|index| car.wheels[index].ground);
        let mean = |[a, b]: [f32; 2]| f32::midpoint(a, b);
        let (front, rear) = (mean(ground([0, 1])), mean(ground([2, 3])));
        let (left, right) = (mean(ground([0, 2])), mean(ground([1, 3])));
        car.height = f32::midpoint(front, rear);
        car.pitch = (front - rear) / WHEELBASE;
        car.roll = (left - right) / TRACK;
        car
    }

    /// Its middle, on the plan.
    pub fn at(&self) -> Vec2 {
        self.at
    }

    /// How high the bottom of its wheels is above the sea.
    pub fn height(&self) -> f32 {
        self.height
    }

    /// Where it looks: 0 = north, growing towards west.
    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    /// Nose up (+), in radians.
    pub fn pitch(&self) -> f32 {
        self.pitch
    }

    /// Leaning to the right (+), in radians.
    pub fn roll(&self) -> f32 {
        self.roll
    }

    /// How it moves on the plan.
    pub fn velocity(&self) -> Vec2 {
        self.velocity
    }

    /// How fast it goes ahead; negative backwards.
    pub fn speed(&self) -> f32 {
        self.velocity.dot(facing(self.yaw))
    }

    /// How far the front wheels are turned to the right, in radians.
    pub fn steer(&self) -> f32 {
        self.steer
    }

    /// The same, as it is drawn: see [`SEEN`].
    fn seen_steer(&self) -> f32 {
        let part = (self.velocity.length() / SEEN_AT).min(1.0);
        let hands = self.helm * lerp(SEEN[0], SEEN[1], part);
        (hands + self.slide_angle()).clamp(-LOCK, LOCK)
    }

    /// The wheels, in the order of [`WHEELS`].
    pub fn wheels(&self) -> &[Wheel; 4] {
        &self.wheels
    }

    /// How much the tyres slide on the ground, from 0 to 1.
    pub fn sliding(&self) -> f32 {
        self.sliding
    }

    /// Whether it goes through a hedge.
    pub fn is_in_leaves(&self) -> bool {
        self.in_leaves
    }

    /// How far the accelerator is down, from 0 to 1.
    pub fn gas(&self) -> f32 {
        self.gas
    }

    /// Whether the brake lights are on.
    pub fn is_braking(&self) -> bool {
        self.braking
    }

    /// Whether it goes backwards, or is about to.
    pub fn is_reversing(&self) -> bool {
        self.speed() < -0.2
    }

    /// The gear, from 1, and how far up its revs are, from 0 to 1.
    pub fn gear(&self) -> (usize, f32) {
        let end = GEARS.get(self.gear).copied().unwrap_or(GEARS[0]);
        (self.gear + 1, (self.speed().abs() / end).min(1.0))
    }

    /// Whether the gear is being changed: the engine does not push.
    pub fn is_changing(&self) -> bool {
        self.changing > 0.0
    }

    /// In a hurry it goes up at the end of a gear; taking it easy much sooner,
    /// or it would scream along at the pace of a town.
    fn change_gear(&mut self) {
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

    /// Where a wheel is on the plan.
    pub fn wheel_at(&self, index: usize) -> Vec2 {
        self.point(WHEELS[index])
    }

    /// A point of the car, given ahead and to the right of its middle.
    fn point(&self, from: Vec2) -> Vec2 {
        let ahead = facing(self.yaw);
        self.at + ahead * from.x + right_of(ahead) * from.y
    }

    /// The room it takes, round thing by round thing along its edge.
    fn edge() -> impl Iterator<Item = Vec2> {
        let (nose, tail) = (NOSE - EDGE, TAIL - EDGE);
        let y = WIDE / 2.0 - EDGE;
        let across = [-1.0, -0.34, 0.34, 1.0];
        let front = across.map(|part| Vec2::new(nose, y * part));
        let rear = across.map(|part| Vec2::new(-tail, y * part));
        let along = [-1.25, -0.6, 0.0, 0.58, 1.15];
        let left = along.map(|part| Vec2::new(part, -y));
        let right = along.map(|part| Vec2::new(part, y));
        front.into_iter().chain(rear).chain(left).chain(right)
    }

    fn stature(&self) -> Stature {
        Stature {
            radius: EDGE,
            feet: self.height,
            tall: TALL,
        }
    }

    /// Whether nothing is in the way where it is.
    pub fn has_room(&self, world: &World) -> bool {
        Self::edge().all(|from| {
            let mut free = true;
            let at = self.point(from);
            world
                .walkable()
                .pushes(at, self.stature(), |push| free &= push.length() < 0.02);
            free
        })
    }

    /// Advances by one step.
    pub fn step(&mut self, world: &World, pedals: &Pedals, bumps: &mut Vec<Bump>) {
        self.feel_the_ground(world);
        let part = DT / f32::from(PARTS);
        self.sliding *= 0.8;
        self.change_gear();
        let (stature, walkable) = (self.stature(), world.walkable());
        self.in_leaves = Self::edge().any(|from| walkable.is_in_leaves(self.point(from), stature));
        if self.in_leaves {
            self.velocity *= 1.0 - LEAVES * DT;
        }
        for _ in 0..PARTS {
            self.turn_the_wheel(pedals.steer.get(), part);
            self.roll_on(pedals, part);
            self.meet_walls(world, bumps);
            self.bounce(part, bumps);
        }
        self.rest(pedals);
    }

    /// The tyres climb a kerb the faster the faster they go.
    fn feel_the_ground(&mut self, world: &World) {
        let quick = (self.velocity.length() * 0.9 + 0.8) * DT;
        for index in 0..4 {
            let at = self.wheel_at(index);
            let wheel = &mut self.wheels[index];
            // A wheel in the air looks for the ground from where it is.
            let from = wheel.ground.max(self.height - 0.3);
            let under = world.footing(at, from);
            wheel.matter = Some(under.matter);
            let change = under.height - wheel.ground;
            // Up as fast as it can; down it falls, and the spring follows.
            wheel.ground += change.clamp(-(quick + 6.0 * DT), quick);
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
    fn wanted_spin(&self) -> f32 {
        let go = self.speed();
        let round = atan2(self.roundest(go.abs()) * WHEELBASE, go * go);
        let (sin, cos) = sin_cos(self.helm * round.min(LOCK));
        go * sin / cos / WHEELBASE
    }

    /// The hands take their time, on a keyboard too; the wheel all over is as
    /// much as the tyres do well, at any speed.
    fn turn_the_wheel(&mut self, asked: f32, part: f32) {
        let speed = self.velocity.length();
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
        let go = self.velocity.dot(ahead);
        // Slowly the tail always goes in: it is no slide.
        if go < 7.0 {
            return 0.0;
        }
        let side = self.velocity.dot(right_of(ahead)) + self.spin * WHEELBASE / 2.0;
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

    /// Engine, brakes and tyres; everything over the mass.
    fn roll_on(&mut self, pedals: &Pedals, part: f32) {
        let ahead = facing(self.yaw);
        let aside = right_of(ahead);
        let (go, slip) = (self.velocity.dot(ahead), self.velocity.dot(aside));
        let half = WHEELBASE / 2.0;
        let gas = pedals.gas.get();
        // The same pedal brakes, and backs when it is still.
        self.braking = gas < 0.0 && go > 0.6 || gas > 0.0 && go < -0.6;
        self.gas = if self.braking { 0.0 } else { gas.abs() };
        self.brake = if self.braking { gas.abs() } else { 0.0 };
        let (mut drive, mut brake) = (0.0, 0.0);
        if self.braking {
            brake = gas.abs() * BRAKES * GRAVITY;
        } else if gas > 0.0 {
            drive = gas * (POWER / go.max(1.0)).min(PUSH) / MASS;
            if self.is_changing() {
                drive *= MEANWHILE;
            }
        } else if gas < 0.0 && go > -BACKWARDS {
            drive = gas * PUSH * 0.75 / MASS;
        } else {
            brake = HOLDING / MASS * (go.abs() / 4.0).min(1.0);
        }
        let (sin, cos) = sin_cos(self.steer);
        let slow = (1.0 - go.abs() / LOOSE_UP_TO).max(0.0);
        let loose = LOOSE * gas.max(0.0) * slow * self.helm.abs();
        let mut push = Vec2::ZERO;
        let mut torque = 0.0;
        // Each axle brakes for the weight it carries: braking the tail is
        // light, and with half of the brakes on it, it would come round.
        let grips = [self.grip([0, 1]), self.grip([2, 3])];
        let whole = (grips[0] + grips[1]).max(0.01);
        for (axle, wheels) in [[0, 1], [2, 3]].into_iter().enumerate() {
            let front = axle == 0;
            let grip = grips[axle];
            let reach = if front { half } else { -half };
            // How this axle moves, along its wheels and across them.
            let side = slip - self.spin * reach;
            let (along, across) = if front {
                (cos * go + sin * side, cos * side - sin * go)
            } else {
                (go, side)
            };
            let locked = !front && pedals.hand_brake;
            let hold = if locked {
                grip * 0.75
            } else {
                brake * grip / whole
            };
            // A brake stops, it does not push back.
            let still = (along.abs() * 0.5 / part).min(hold);
            let long = (drive / 2.0 - along.signum() * still).clamp(-grip * BITE, grip * BITE);
            // What is left of the grip goes sideways.
            let spent = long / BITE;
            let spare = (grip * grip - spent * spent).max(0.0);
            let spare = spare.sqrt().max(grip * KEPT) * HOLD[axle];
            let spare = match (front, locked) {
                (true, _) => spare,
                (false, true) => spare * 0.34,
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
            if grip > 0.0 {
                self.sliding = self.sliding.max(slides.min(1.0));
            }
            let force = if front {
                Vec2::new(cos * long - sin * lateral, sin * long + cos * lateral)
            } else {
                Vec2::new(long, lateral)
            };
            push += force;
            torque -= force.y * reach;
            for index in wheels {
                let quick = if locked { 0.0 } else { along };
                let turn = self.wheels[index].turn + quick / WHEEL_RADIUS * part;
                self.wheels[index].turn = wrap_angle(turn);
            }
        }
        let quick = self.velocity.length();
        let air = (DRAG * quick * quick + ROLLING * (quick / 2.0).min(1.0)) / MASS;
        push -= Vec2::new(go, slip).normalize_or_zero() * air;
        self.pushed = push;
        self.velocity += (ahead * push.x + aside * push.y + self.downhill()) * part;
        let down = self.wheels.iter().filter(|wheel| wheel.grips).count();
        if down >= 3 && !pedals.hand_brake {
            // Not more than a car that slides can be asked.
            let late = (-self.wanted_spin() - self.spin).clamp(-HURRIED, HURRIED);
            self.spin += late * OBEYS * part;
        }
        // A little is lost turning on the spot.
        self.spin = (self.spin + torque / YAW_INERTIA * part) * (1.0 - 0.35 * part);
        self.at += self.velocity * part;
        self.yaw = wrap_angle(self.yaw + self.spin * part);
    }

    /// What the slope adds: nothing for wheels in the air.
    fn downhill(&self) -> Vec2 {
        let down = self.wheels.iter().filter(|wheel| wheel.is_down()).count();
        let mean = |of: [usize; 2]| {
            of.map(|index| self.wheels[index].ground)
                .iter()
                .sum::<f32>()
                / 2.0
        };
        let ahead = facing(self.yaw);
        let steep = (mean([0, 1]) - mean([2, 3])) / WHEELBASE;
        let lean = (mean([1, 3]) - mean([0, 2])) / TRACK;
        let slope = ahead * steep.clamp(-0.6, 0.6) + right_of(ahead) * lean.clamp(-0.6, 0.6);
        -slope * GRAVITY * down as f32 / 4.0
    }

    /// Out of what it is in, and turned by where it was hit.
    fn meet_walls(&mut self, world: &World, bumps: &mut Vec<Bump>) {
        let mut hardest = 0.0_f32;
        for from in Self::edge() {
            let at = self.point(from);
            let (mut deepest, mut far) = (Vec2::ZERO, 0.0);
            world.walkable().pushes(at, self.stature(), |push| {
                if push.length() > far {
                    (deepest, far) = (push, push.length());
                }
            });
            if far <= 1e-4 {
                continue;
            }
            let normal = deepest / far;
            self.at += deepest;
            let arm = at - normal * EDGE - self.at;
            // The point of the car that touches, going around with it.
            let here = self.velocity + Vec2::new(-arm.y, arm.x) * self.spin;
            let into = -here.dot(normal);
            if into <= 0.0 {
                continue;
            }
            hardest = hardest.max(into);
            let lever = arm.perp_dot(normal);
            let give = 1.0 + lever * lever / YAW_INERTIA;
            let bounce = if into > 1.5 { BOUNCE } else { 0.0 };
            let kick = (1.0 + bounce) * into / give;
            // Along the wall it scrapes.
            let slide = here + normal * into;
            let scrape = slide.normalize_or_zero() * (kick * 0.25).min(slide.length() * 0.5);
            let change = normal * kick - scrape;
            self.velocity += change;
            self.spin += arm.perp_dot(change) / YAW_INERTIA;
        }
        if hardest > 1.0 {
            bumps.push(Bump::Wall(hardest));
        }
    }

    /// The springs, and the body on them.
    fn bounce(&mut self, part: f32, bumps: &mut Vec<Bump>) {
        let (mut lift, mut nose, mut lean) = (-GRAVITY, 0.0, 0.0);
        let mut hardest = 0.0_f32;
        for (wheel, place) in self.wheels.iter_mut().zip(WHEELS) {
            let above = self.height + self.pitch * place.x - self.roll * place.y;
            let going = self.rise + self.pitching * place.x - self.rolling * place.y;
            wheel.pressed = wheel.ground - above;
            // At rest a quarter of the weight is on it.
            let rest = GRAVITY / SPRING;
            let force = if wheel.pressed < -rest {
                0.0
            } else {
                let mut force = SPRING * (wheel.pressed + rest) - DAMPER * going;
                if wheel.pressed > TRAVEL {
                    force +=
                        (wheel.pressed - TRAVEL) * SPRING * 8.0 - going.min(0.0) * DAMPER * 2.0;
                    hardest = hardest.max(-going);
                }
                force.clamp(0.0, 12.0 * GRAVITY)
            };
            wheel.grips = wheel.pressed > -rest - NEARLY;
            wheel.load = force / GRAVITY;
            wheel.pressed = wheel.pressed.clamp(-rest, TRAVEL + 0.06);
            lift += force / 4.0;
            nose += force / 4.0 * place.x;
            lean -= force / 4.0 * place.y;
        }
        // The weight is above the ground the tyres push on.
        nose += self.pushed.x * WEIGHT_AT * DIPS;
        lean -= self.pushed.y * WEIGHT_AT * LEANS;
        self.rise += lift * part;
        self.pitching += nose / PITCH_INERTIA * part;
        self.rolling += lean / ROLL_INERTIA * part;
        self.height += self.rise * part;
        self.pitch = (self.pitch + self.pitching * part).clamp(-0.7, 0.7);
        self.roll = (self.roll + self.rolling * part).clamp(-0.6, 0.6);
        // Nothing turns over, and nothing rocks for ever.
        self.pitching *= 1.0 - 1.2 * part;
        self.rolling *= 1.0 - 1.8 * part;
        if hardest > 1.6 {
            bumps.push(Bump::Ground(hardest));
        }
    }

    /// Left alone and nearly still it stops, on a slope too.
    fn rest(&mut self, pedals: &Pedals) {
        let idle = pedals.gas.get() == 0.0 || pedals.hand_brake;
        if idle && self.velocity.length() < 0.35 && self.wheels.iter().all(Wheel::is_down) {
            self.velocity = Vec2::ZERO;
            self.spin = 0.0;
        }
    }

    /// Where the eyes of who drives are, ahead, to the right and up from the
    /// bottom of the wheels.
    pub const EYES: (f32, f32, f32) = (-0.12, -0.36, 1.24);

    /// How far this part of the way to another state of the same car: for who
    /// draws between two steps.
    #[must_use]
    pub fn towards(&self, next: &Self, part: f32) -> Pose {
        let turned = |a: f32, b: f32| a + wrap_angle(b - a) * part;
        let of = |index: usize| WheelPose {
            turn: turned(self.wheels[index].turn, next.wheels[index].turn),
            pressed: lerp(self.wheels[index].pressed, next.wheels[index].pressed, part),
        };
        Pose {
            at: self.at.lerp(next.at, part),
            height: lerp(self.height, next.height, part),
            yaw: turned(self.yaw, next.yaw),
            pitch: lerp(self.pitch, next.pitch, part),
            roll: lerp(self.roll, next.roll, part),
            steer: lerp(self.seen_steer(), next.seen_steer(), part),
            wheels: [of(0), of(1), of(2), of(3)],
        }
    }
}

/// How a car is seen.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pose {
    /// Its middle, on the plan.
    pub at: Vec2,
    /// The bottom of its wheels, above the sea.
    pub height: f32,
    /// Where it looks.
    pub yaw: f32,
    /// Nose up.
    pub pitch: f32,
    /// Leaning to the right.
    pub roll: f32,
    /// How far the front wheels are turned to the right.
    pub steer: f32,
    /// The wheels, in the order of [`WHEELS`].
    pub wheels: [WheelPose; 4],
}

impl Pose {
    /// How much higher than its middle the body is over a wheel.
    pub fn lift(&self, index: usize) -> f32 {
        WHEELS
            .get(index)
            .map_or(0.0, |place| self.pitch * place.x - self.roll * place.y)
    }
}

/// How a wheel is seen.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WheelPose {
    /// How far it has turned.
    pub turn: f32,
    /// How much higher than at rest it is under the body.
    pub pressed: f32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::units::TICK_RATE;

    const KMH: f32 = 1.0 / 3.6;

    fn drive(world: &World, car: &mut Car, pedals: Pedals, seconds: f32) -> Vec<Bump> {
        let mut bumps = Vec::new();
        for _ in 0..(seconds * TICK_RATE as f32) as u32 {
            car.step(world, &pedals, &mut bumps);
        }
        bumps
    }

    fn gas(gas: f32) -> Pedals {
        Pedals {
            gas: Axis::clamped(gas),
            ..Pedals::default()
        }
    }

    fn steer(gas: f32, steer: f32) -> Pedals {
        Pedals {
            gas: Axis::clamped(gas),
            steer: Axis::clamped(steer),
            ..Pedals::default()
        }
    }

    /// Steps until something is true, in seconds.
    fn until(
        world: &World,
        car: &mut Car,
        pedals: Pedals,
        mut done: impl FnMut(&Car) -> bool,
    ) -> f32 {
        let mut steps = 0;
        while !done(car) && steps < 60 * TICK_RATE {
            car.step(world, &pedals, &mut Vec::new());
            steps += 1;
        }
        steps as f32 / TICK_RATE as f32
    }

    #[test]
    fn it_stands_still_until_somebody_drives() {
        let world = fixtures::plain();
        let mut car = Car::parked(&world, Vec2::ZERO, 0.0);
        let bumps = drive(&world, &mut car, Pedals::default(), 3.0);
        assert_eq!((car.at(), car.velocity()), (Vec2::ZERO, Vec2::ZERO));
        assert!(car.height().abs() < 0.01 && car.pitch().abs() < 0.005);
        assert!(bumps.is_empty() && car.wheels().iter().all(Wheel::is_down));
    }

    #[test]
    fn it_goes_and_stops_like_a_car() {
        let world = fixtures::plain();
        let mut car = Car::parked(&world, Vec2::new(0.0, -2000.0), 0.0);
        let hundred = until(&world, &mut car, gas(1.0), |car| car.speed() >= 100.0 * KMH);
        assert!((4.0..7.0).contains(&hundred), "0-100 in {hundred} s");
        let from = car.at();
        until(&world, &mut car, gas(-1.0), |car| car.speed() < 0.5);
        let braked = car.at().distance(from);
        assert!((28.0..42.0).contains(&braked), "100-0 in {braked} m");
        drive(&world, &mut car, gas(1.0), 45.0);
        let top = car.speed() / KMH;
        assert!((195.0..235.0).contains(&top), "{top} km/h");
        assert!(car.at().x.abs() < 0.5, "straight");
        assert_eq!(car.gear().0, 5);
    }

    #[test]
    fn it_backs_with_the_pedal_that_brakes() {
        let world = fixtures::plain();
        let mut car = Car::parked(&world, Vec2::ZERO, 0.0);
        drive(&world, &mut car, gas(-1.0), 5.0);
        assert!(car.is_reversing() && car.speed() > -BACKWARDS - 0.5);
        assert!(car.at().y < -15.0);
    }

    #[test]
    fn it_turns_in_a_street_and_does_not_spin() {
        let world = fixtures::plain();
        // Slowly, all the way round: a circle of seven metres or so.
        let mut car = Car::parked(&world, Vec2::ZERO, 0.0);
        let (mut low, mut high) = (Vec2::MAX, Vec2::MIN);
        for _ in 0..30 * TICK_RATE {
            let gas = if car.speed() < 2.5 { 0.3 } else { 0.0 };
            car.step(&world, &steer(gas, 1.0), &mut Vec::new());
            (low, high) = (low.min(car.at()), high.max(car.at()));
        }
        let wide = (high - low).max_element();
        assert!((6.0..9.0).contains(&wide), "{wide} m from side to side");
        assert!(high.x > 5.0, "to the right");
        // Fast, the wheel thrown to one side: it turns, and stays on its way.
        for speed in [50.0, 90.0, 130.0] {
            let mut car = Car::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
            until(&world, &mut car, gas(1.0), |car| car.speed() >= speed * KMH);
            let mut worst = 0.0_f32;
            for _ in 0..3 * TICK_RATE {
                car.step(&world, &steer(0.4, 1.0), &mut Vec::new());
                let aside = car.velocity().dot(right_of(facing(car.yaw())));
                worst = worst.max(atan2(aside.abs(), car.speed()));
            }
            assert!(worst < 0.35, "{speed} km/h: {worst} rad sideways");
            assert!(car.speed() > 8.0);
        }
    }

    /// The way it goes round with the wheel all over at a steady speed.
    fn bend(speed: f32) -> f32 {
        let world = fixtures::plain();
        let mut car = Car::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
        until(&world, &mut car, gas(1.0), |car| car.speed() >= speed * KMH);
        let (mut turned, mut gone) = (0.0, 0.0);
        for step in 0..2 * TICK_RATE {
            let (before, from) = (car.yaw(), car.at());
            let gas = if car.speed() < speed * KMH { 0.6 } else { 0.0 };
            car.step(&world, &steer(gas, 1.0), &mut Vec::new());
            if step > TICK_RATE / 2 {
                turned += wrap_angle(before - car.yaw());
                gone += car.at().distance(from);
            }
        }
        gone / turned
    }

    #[test]
    fn it_takes_the_corners_of_an_old_town() {
        for (speed, widest) in [(20.0, 4.5), (30.0, 6.5), (50.0, 16.0), (80.0, 41.0)] {
            let radius = bend(speed);
            assert!((3.0..widest).contains(&radius), "{speed} km/h: {radius} m");
        }
    }

    #[test]
    fn the_hand_brake_turns_it_round_and_let_go_it_drives_on() {
        let world = fixtures::plain();
        let mut car = Car::parked(&world, Vec2::ZERO, 0.0);
        until(&world, &mut car, gas(1.0), |car| car.speed() >= 60.0 * KMH);
        let pedals = Pedals {
            hand_brake: true,
            ..steer(0.0, 1.0)
        };
        let (mut slid, mut turned) = (0.0_f32, 0.0);
        let mut go = |car: &mut Car, pedals: &Pedals, steps: u32| {
            for _ in 0..steps {
                let before = car.yaw();
                car.step(&world, pedals, &mut Vec::new());
                turned -= wrap_angle(car.yaw() - before);
                slid = slid.max(car.sliding());
            }
            turned
        };
        // The corner of a street, to the right.
        let corner = go(&mut car, &pedals, TICK_RATE * 7 / 10);
        assert!((0.7..1.7).contains(&corner), "{corner}");
        let after = go(&mut car, &gas(1.0), TICK_RATE);
        assert!((1.0..2.0).contains(&after), "{after}");
        assert!(slid > 0.5);
        let aside = car.velocity().dot(right_of(facing(car.yaw())));
        assert!(aside.abs() < 0.5 && car.speed() > 30.0 * KMH, "{aside}");
    }

    /// How fast it turns to the right.
    fn turning(car: &Car) -> f32 {
        -car.spin
    }

    #[test]
    fn a_key_is_not_a_jerk_and_let_go_it_goes_straight() {
        let world = fixtures::plain();
        for speed in [30.0, 60.0, 90.0, 130.0] {
            let mut car = Car::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
            until(&world, &mut car, gas(1.0), |car| car.speed() >= speed * KMH);
            drive(&world, &mut car, steer(0.3, 1.0), 0.1);
            let early = turning(&car);
            drive(&world, &mut car, steer(0.3, 1.0), 0.6);
            let late = turning(&car);
            assert!(early < late * 0.6, "{speed} km/h: {early} of {late}");
            drive(&world, &mut car, steer(0.3, 0.0), 0.4);
            assert!(
                turning(&car).abs() < late * 0.12,
                "{speed} km/h: it goes on"
            );
        }
    }

    #[test]
    fn braking_it_keeps_its_line() {
        let world = fixtures::plain();
        for speed in [50.0, 90.0, 130.0] {
            // Just out of a bend, still leaning: the hands are straight.
            let mut car = Car::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
            until(&world, &mut car, gas(1.0), |car| car.speed() >= speed * KMH);
            drive(&world, &mut car, steer(0.0, 0.5), 0.3);
            drive(&world, &mut car, steer(0.0, 0.0), 0.15);
            let before = car.yaw();
            until(&world, &mut car, gas(-1.0), |car| car.speed() < 1.0);
            let turned = wrap_angle(car.yaw() - before);
            assert!(turned.abs() < 0.06, "{speed} km/h: {turned} rad");
        }
    }

    #[test]
    fn braking_in_a_bend_it_still_turns_and_the_tail_stays_behind() {
        let world = fixtures::plain();
        for speed in [50.0, 100.0, 140.0] {
            let mut car = Car::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
            until(&world, &mut car, gas(1.0), |car| car.speed() >= speed * KMH);
            let before = car.yaw();
            let mut worst = 0.0_f32;
            while car.speed() > 3.0 {
                car.step(&world, &steer(-1.0, 0.6), &mut Vec::new());
                let aside = car.velocity().dot(right_of(facing(car.yaw())));
                worst = worst.max(atan2(aside.abs(), car.speed()));
            }
            assert!(worst < 0.3, "{speed} km/h: {worst} rad sideways");
            assert!(wrap_angle(before - car.yaw()) > 0.5);
        }
    }

    #[test]
    fn a_street_corner_takes_little_more_than_a_second() {
        let world = fixtures::plain();
        let mut car = Car::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
        until(&world, &mut car, gas(1.0), |car| car.speed() >= 50.0 * KMH);
        let before = car.yaw();
        drive(&world, &mut car, steer(0.3, 1.0), 0.1);
        assert!(turning(&car) > 0.5, "it answers at once: {}", turning(&car));
        drive(&world, &mut car, steer(0.3, 1.0), 1.05);
        let turned = wrap_angle(before - car.yaw());
        assert!(turned > 1.55, "{turned} rad");
    }

    #[test]
    fn one_sees_the_wheels_turned() {
        let world = fixtures::plain();
        for (speed, least) in [(5.0, 0.6), (50.0, 0.5), (120.0, 0.4)] {
            let mut car = Car::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
            until(&world, &mut car, gas(1.0), |car| car.speed() >= speed * KMH);
            drive(&world, &mut car, steer(0.3, 1.0), 0.3);
            let seen = car.towards(&car, 0.0).steer;
            assert!(seen > least, "{speed} km/h: {seen}");
        }
    }

    #[test]
    fn from_side_to_side_it_does_not_swing_out() {
        let world = fixtures::plain();
        let mut car = Car::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
        until(&world, &mut car, gas(1.0), |car| car.speed() >= 80.0 * KMH);
        let mut worst = 0.0_f32;
        for step in 0..5 * TICK_RATE {
            let side = if step / 40 % 2 == 0 { 1.0 } else { -1.0 };
            car.step(&world, &steer(0.5, side), &mut Vec::new());
            let aside = car.velocity().dot(right_of(facing(car.yaw())));
            worst = worst.max(atan2(aside.abs(), car.speed()));
        }
        assert!(worst < 0.12, "{worst} rad sideways");
        assert!(car.speed() > 80.0 * KMH);
    }

    #[test]
    fn it_changes_gear_once_and_not_back_and_forth() {
        let world = fixtures::plain();
        let mut car = Car::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
        let (mut changes, mut before) = (0, car.gear().0);
        for _ in 0..12 * TICK_RATE {
            car.step(&world, &gas(1.0), &mut Vec::new());
            changes += usize::from(car.gear().0 != before);
            before = car.gear().0;
        }
        assert_eq!((changes, before), (4, 5));
        // At the pace of a town it does not stay in first.
        let mut calm = Car::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
        for _ in 0..20 * TICK_RATE {
            let foot = if calm.speed() < 40.0 * KMH { 0.4 } else { 0.0 };
            calm.step(&world, &gas(foot), &mut Vec::new());
        }
        assert!(
            calm.gear().0 >= 2 && calm.gear().1 < 0.7,
            "{:?}",
            calm.gear()
        );
        until(&world, &mut car, gas(-1.0), |car| car.speed() < 1.0);
        assert_eq!(car.gear().0, 1);
    }

    #[test]
    fn a_hedge_only_slows_it() {
        let world = fixtures::world();
        let from = fixtures::HEDGE_AT - Vec2::new(12.0, 0.0);
        let mut car = Car::parked(&world, from, -core::f32::consts::FRAC_PI_2);
        let mut brushed = false;
        let mut bumps = Vec::new();
        for _ in 0..3 * TICK_RATE {
            car.step(&world, &gas(0.8), &mut bumps);
            brushed |= car.is_in_leaves();
        }
        assert!(brushed && car.at().x > fixtures::HEDGE_AT.x, "{}", car.at());
        assert!(!bumps.iter().any(|bump| matches!(bump, Bump::Wall(_))));
    }

    #[test]
    fn walls_stop_it_and_are_heard() {
        let world = fixtures::world();
        // Towards the front of the house, from the west, head on and askew.
        for aside in [0.0, 0.5] {
            let yaw = -core::f32::consts::FRAC_PI_2 + aside;
            let mut car = Car::parked(&world, Vec2::new(-12.0, -4.0 - aside * 14.0), yaw);
            let mut bumps = Vec::new();
            for _ in 0..6 * TICK_RATE {
                car.step(&world, &gas(1.0), &mut bumps);
                let nose = car.point(Vec2::new(NOSE, 0.0));
                // Askew it scrapes along, up to where the house ends.
                if nose.y > 7.5 {
                    break;
                }
                assert!(nose.x < 10.15 && car.at().x < 10.0, "{nose}");
            }
            let hit = |bump: &Bump| matches!(bump, Bump::Wall(speed) if *speed > 4.0);
            assert!(bumps.iter().any(hit), "{bumps:?}");
        }
    }

    #[test]
    fn a_step_shakes_it_and_a_slope_does_not_move_it() {
        let world = fixtures::slope(0.12);
        let mut car = Car::parked(&world, Vec2::ZERO, 0.0);
        assert!(car.pitch() > 0.1);
        drive(&world, &mut car, Pedals::default(), 3.0);
        assert!(car.at().length() < 0.05, "{}", car.at());
        drive(&world, &mut car, gas(1.0), 3.0);
        assert!(car.at().y > 8.0 && car.height() > 0.9);
    }

    #[test]
    fn the_same_pedals_give_the_same_road() {
        let world = fixtures::world();
        let run = || {
            let mut car = Car::parked(&world, Vec2::new(-20.0, 0.0), 0.3);
            drive(&world, &mut car, steer(1.0, 0.4), 4.0);
            drive(&world, &mut car, steer(-1.0, -0.8), 2.0);
            car
        };
        assert_eq!(run(), run());
    }
}
