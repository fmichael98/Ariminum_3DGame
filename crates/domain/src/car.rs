//! A car: a body with a weight, on four springs, pushed by its tyres.
//!
//! The body is a real one ([`Mass`]): it goes anywhere and turns any way
//! around, and what moves it among the things of the city is
//! [`Around`](crate::around::Around). Here is what pushes it: four wheels that
//! follow the ground ([`springs`]), tyres, engine and brakes ([`tyres`]), and
//! the hands of who drives, in the air and lying on the roof too.
//!
//! On top of it there are the helps of an arcade game, or it is hard work on
//! a keyboard: hands that take their time, a wheel that never asks the tyres
//! for much more than they have, and that turns into a slide by itself. How
//! much of each is a [`Tuning`]. `docs/GUIDA.md` says why every number is what
//! it is. Measures are those of
//! a compact off-roader of the early 2000s, the same as
//! `assets/veicoli/rav4.glb`.

use glam::{Vec2, Vec3};

use crate::around::{Around, Mass, Push};
use crate::math::{facing, lerp, right_of, to_plan, to_world, wrap_angle, yaw_towards};
use crate::matter::Matter;
use crate::turn::Turn;
use crate::units::{Axis, DT, TICK_RATE};
use crate::walkable::{STEP_RISE, Stature};
use crate::world::World;

mod springs;
pub mod state;
pub mod tuning;
mod tyres;

use tuning::{Knob, Tuning};

#[cfg(test)]
mod measures;
#[cfg(test)]
mod tests;

/// From the middle, between the axles, to the front bumper and to the spare
/// wheel behind.
pub const NOSE: f32 = 2.046;
/// See [`NOSE`].
pub const TAIL: f32 = 2.204;
/// From side to side, and from the ground to the roof.
pub const WIDE: f32 = 1.785;
/// See [`WIDE`].
pub const TALL: f32 = 1.71;
/// From the front axle to the rear one, and between two wheels of an axle.
pub const WHEELBASE: f32 = 2.49;
/// See [`WHEELBASE`].
pub const TRACK: f32 = 1.51;
/// Of a wheel with its tyre.
pub const WHEEL_RADIUS: f32 = 0.35;
/// How high the weight is: lower than in the real one (0.61), as much as
/// these tyres hold better than real ones. On its side it falls back on its
/// wheels from as far as 62 degrees: half the track over this.
pub const WEIGHT_AT: f32 = 0.40;
/// Where the wheels are, from the middle: ahead and to the right; front
/// left, front right, rear left, rear right.
pub const WHEELS: [Vec2; 4] = [
    Vec2::new(WHEELBASE / 2.0, -TRACK / 2.0),
    Vec2::new(WHEELBASE / 2.0, TRACK / 2.0),
    Vec2::new(-WHEELBASE / 2.0, -TRACK / 2.0),
    Vec2::new(-WHEELBASE / 2.0, TRACK / 2.0),
];

/// Across, around the vertical and along, over the mass: how hard it is to
/// make it nod, turn and roll.
pub const INERTIA: Vec3 = Vec3::new(1.5, 1.75, 0.46);
/// What pulls it down, in m/s²: with the real gravity a car of a game floats
/// over every hump, because one drives it twice as fast.
pub const HEAVY: f32 = 14.0;
/// The highest thing a wheel gets on, in metres: kerbs, steps, edges of
/// flower beds. Higher, it is a wall.
pub const CLIMB: f32 = 0.4;
/// Parts of a step the movement is worked out in.
const PARTS: u8 = 4;
/// Of every round thing its room on the plan is made of.
const EDGE: f32 = 0.3;
/// Leaves and twigs: the part of the speed they take off every second.
const LEAVES: f32 = 0.55;

/// In the air the hands still do something: how quickly they make it nod and
/// roll, in rad/s², and up to which pace, in rad/s.
const FLIES: Vec2 = Vec2::new(2.0, 1.2);
const FLIES_UP_TO: f32 = 1.2;
/// Nearly upright in the air it comes level by itself, this eagerly.
const LEVELS: f32 = 2.4;
/// What the air takes off its turning, per second.
const AIR_STILLS: f32 = 0.35;
/// Lying on a side or on the roof, how hard the hands rock it, in rad/s²; only
/// once it has nearly stopped, slower than this moving and turning: while it
/// tumbles nobody has a say in where it goes.
const ROCKS: Vec2 = Vec2::new(9.0, 24.0);
const ROCKS_BELOW: (f32, f32) = (1.5, 1.2);
/// What bending metal takes off its turning while it scrapes along, per
/// second.
const CRUMPLES: f32 = 0.9;
/// Its roof looks up less than this: it lies. At sixty-two degrees its weight
/// is over the wheels of one side, and it does not come back by itself.
pub const LIES: f32 = 0.47;
/// Slower than this, moving and turning, it is still.
const STILL: (f32, f32) = (0.3, 0.3);
/// Having lain still for so many steps it sleeps, until a hand moves it. Much
/// stiller: leaning on an edge it takes its time before it falls.
const SLEEPS: u32 = TICK_RATE / 2;
const STILLER: f32 = 0.05;
/// Slower than this, in metres per second, a wall does not throw it back.
const BOUNCES_FROM: f32 = 1.5;
/// How quickly a blow is forgotten, per second.
const SHOCK_FADES: f32 = 5.0;
/// The body as one sees it on its springs: how quickly it goes to and fro, in
/// radians per second, how soon it settles (1: never past it), and how much
/// more than its own weight can push it.
const SWAYS: f32 = 10.0;
const SETTLES: f32 = 0.6;
const LURCHES: f32 = 2.2;
/// How long it lies still before somebody puts it back on its wheels.
pub const PUT_BACK_AFTER: u32 = 3 * TICK_RATE;

/// What the hands steer with. A key is all or nothing, and it is the wheel
/// that takes its time; a stick already says how much.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum By {
    /// A stick, or whoever knows how much to steer.
    #[default]
    Stick,
    /// Keys.
    Keys,
}

/// What hands and feet ask of the car.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pedals {
    /// To the right (+) or to the left (−).
    pub steer: Axis,
    /// With what.
    pub by: By,
    /// The accelerator: from 0 to 1.
    pub gas: Axis,
    /// The brake, from 0 to 1; standing, it goes backwards. With the
    /// accelerator it holds the front wheels and the rear ones spin.
    pub brake: Axis,
    /// The hand brake: the rear wheels only.
    pub hand_brake: bool,
    /// The body forwards (+) or backwards (−): in the air the nose goes down
    /// or up.
    pub lean: Axis,
}

impl Pedals {
    /// One foot: ahead (+), or on the brake and then backwards (−).
    pub fn foot(asked: f32) -> Self {
        Self {
            gas: Axis::clamped(asked.max(0.0)),
            brake: Axis::clamped((-asked).max(0.0)),
            ..Self::default()
        }
    }

    fn gas(&self) -> f32 {
        self.gas.get().max(0.0)
    }

    fn brake(&self) -> f32 {
        self.brake.get().max(0.0)
    }

    fn is_idle(&self) -> bool {
        self.gas() == 0.0 && self.brake() == 0.0
    }
}

/// A wheel.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Wheel {
    ground: springs::Ground,
    /// What it stands on.
    matter: Option<Matter>,
    /// How far it has turned.
    turn: f32,
    /// What it carries, over its share at rest: 0 in the air.
    load: f32,
    /// The same as its tyre feels it, a little later.
    carries: f32,
    /// How much its spring is pressed, from where it rests.
    pressed: f32,
    /// Whether the tyre pushes on the ground, or is about to.
    grips: bool,
    /// How much its tyre slides or spins, from 0 to 1.
    slips: f32,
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

    /// How much its tyre slides or spins on the ground, from 0 to 1: it
    /// smokes.
    pub fn slips(&self) -> f32 {
        if self.is_down() { self.slips } else { 0.0 }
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
    mass: Mass,
    /// Which way it looked when that last made sense.
    yaw: f32,
    /// How far the hands have got to the right, from −1 to 1, and how much of
    /// it the wheel turns: a short touch of a key is little.
    hands: f32,
    helm: f32,
    /// How far the front wheels are turned to the right.
    steer: f32,
    /// The gear, from 0, and how long it is still being changed.
    gear: usize,
    changing: f32,
    /// How much of a hurry whoever drives has been in lately, from 0 to 1.
    hurry: f32,
    wheels: [Wheel; 4],
    /// How much the tyres slide, from 0 to 1.
    sliding: f32,
    gas: f32,
    /// How much of the push the engine has come to give, from 0 to 1.
    answers: f32,
    /// The pressure in the brakes, from 0 to 1.
    brake: f32,
    braking: bool,
    /// Where in one of its pulses the pressure is, when the wheels would lock.
    pulse: f32,
    tuning: Tuning,
    /// How much the tail slides because one wants it to, from −1, round a bend
    /// to the left, to 1, to the right.
    skid: f32,
    /// How the body is seen leaning, to the right and nose up, over what its
    /// springs do, and how quickly that changes.
    leans: [Vec2; 2],
    /// What is left of the last blow, in metres per second.
    shock: f32,
    /// The front wheels are held and the rear ones spin: how much, from 0 to 1.
    burning: f32,
    /// Some of it is in a hedge.
    in_leaves: bool,
    /// Its body touches something.
    scrapes: bool,
    /// How many steps it has been lying still.
    lying: u32,
}

/// What happened to it in a step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Bump {
    /// The body against something, this fast (metres per second).
    Wall(f32),
    /// The springs hit their stops, this fast.
    Ground(f32),
}

impl Car {
    /// A car at rest somewhere.
    pub fn parked(world: &World, at: Vec2, yaw: f32) -> Self {
        let yaw = wrap_angle(yaw);
        let high = world.walkable().top_support(at).height();
        let (ahead, right) = (facing(yaw), right_of(facing(yaw)));
        let under = WHEELS.map(|wheel| {
            let at = at + ahead * wheel.x + right * wheel.y;
            world.footing(at, high + STEP_RISE)
        });
        let mean = |a: usize, b: usize| f32::midpoint(under[a].height, under[b].height);
        let pitch = crate::math::atan2(mean(0, 1) - mean(2, 3), WHEELBASE);
        let roll = crate::math::atan2(mean(0, 2) - mean(1, 3), TRACK);
        let turn = Turn::looking(yaw, pitch, roll);
        let height = f32::midpoint(mean(0, 1), mean(2, 3));
        let mut car = Self {
            mass: Mass::still(to_world(at, height) + turn.up() * WEIGHT_AT, turn),
            yaw,
            hands: 0.0,
            helm: 0.0,
            steer: 0.0,
            gear: 0,
            changing: 0.0,
            hurry: 0.0,
            wheels: [Wheel::default(); 4],
            sliding: 0.0,
            gas: 0.0,
            answers: 0.0,
            brake: 0.0,
            braking: false,
            pulse: 0.0,
            tuning: Tuning::default(),
            skid: 0.0,
            leans: [Vec2::ZERO; 2],
            shock: 0.0,
            burning: 0.0,
            in_leaves: false,
            scrapes: false,
            lying: 0,
        };
        for (index, under) in under.into_iter().enumerate() {
            let at = car.wheel_at(index);
            car.wheels[index] = Wheel {
                ground: springs::Ground::under(world, at, under.height),
                matter: Some(under.matter),
                load: 1.0,
                carries: 1.0,
                grips: true,
                ..Wheel::default()
            };
        }
        car
    }

    /// Makes it drive in another way.
    pub fn fit(&mut self, tuning: Tuning) {
        self.tuning = tuning;
    }

    /// How it drives.
    pub fn tuning(&self) -> &Tuning {
        &self.tuning
    }

    /// What is left of the last blow: how fast it went against something, in
    /// metres per second, fading in a moment.
    pub fn shock(&self) -> f32 {
        self.shock
    }

    /// How much the tail slides because one wants it to, from 0 to 1.
    pub fn skid(&self) -> f32 {
        self.skid.abs()
    }

    /// Turned on its roof, a little over the ground.
    #[cfg(test)]
    pub(crate) fn lay_over(&mut self) {
        self.mass.turn = Turn::looking(self.yaw, 0.0, 3.0);
        self.mass.place.y += 0.9;
    }

    /// Going this fast where it looks.
    #[cfg(test)]
    pub(crate) fn launch(&mut self, speed: f32) {
        self.mass.velocity = to_world(facing(self.yaw), 0.0) * speed;
    }

    /// Thrown over, as after a bad jump: for who tries or pictures it.
    pub(crate) fn throw_over(&mut self) {
        let ahead = self.mass.turn.ahead();
        self.mass.place.y += 1.3;
        self.mass.velocity = ahead * 9.0;
        self.mass.spin = ahead * 6.5;
    }

    /// The middle of the bottom of its wheels, in the world.
    fn foot(&self) -> Vec3 {
        self.mass.place - self.mass.turn.up() * WEIGHT_AT
    }

    /// Its middle, on the plan.
    pub fn at(&self) -> Vec2 {
        to_plan(self.foot())
    }

    /// How high the bottom of its wheels is above the sea.
    pub fn height(&self) -> f32 {
        self.foot().y
    }

    /// Where it looks: 0 = north, growing towards west.
    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    /// How it is turned, whichever way up it is.
    pub fn turn(&self) -> Turn {
        self.mass.turn
    }

    /// Nose up (+), in radians.
    pub fn pitch(&self) -> f32 {
        self.mass.turn.pitch()
    }

    /// Leaning to the right (+), in radians.
    pub fn roll(&self) -> f32 {
        self.mass.turn.roll()
    }

    /// How it moves on the plan.
    pub fn velocity(&self) -> Vec2 {
        to_plan(self.mass.velocity)
    }

    /// How fast it goes ahead; negative backwards.
    pub fn speed(&self) -> f32 {
        self.velocity().dot(facing(self.yaw))
    }

    /// How fast it turns to the right, in radians per second.
    pub fn turning(&self) -> f32 {
        -self.mass.spin.y
    }

    /// How far the front wheels are turned to the right, in radians.
    pub fn steer(&self) -> f32 {
        self.steer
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

    /// Whether its body, and not its wheels, touches something.
    pub fn scrapes(&self) -> bool {
        self.scrapes
    }

    /// Whether it lies on a side or on the roof.
    pub fn is_over(&self) -> bool {
        self.mass.turn.up().y < LIES
    }

    /// Whether it is in the water, whichever way up.
    pub fn is_afloat(&self) -> bool {
        let wet = |wheel: &&Wheel| {
            wheel.matter == Some(Matter::Water) && (wheel.is_down() || self.scrapes)
        };
        self.wheels.iter().filter(wet).count() >= 3
    }

    /// How many steps it has been lying still: see [`PUT_BACK_AFTER`].
    pub fn lying(&self) -> u32 {
        self.lying
    }

    /// How far the accelerator is down, from 0 to 1.
    pub fn gas(&self) -> f32 {
        self.gas
    }

    /// How much the rear wheels spin with the front ones held, from 0 to 1.
    pub fn burning(&self) -> f32 {
        self.burning
    }

    /// Whether the brake lights are on.
    pub fn is_braking(&self) -> bool {
        self.braking
    }

    /// Whether the pressure of the brakes is being let out and back, for the
    /// wheels not to lock.
    pub fn is_pulsing(&self) -> bool {
        self.pulse > 0.0
    }

    /// Whether it goes backwards, or is about to.
    pub fn is_reversing(&self) -> bool {
        self.speed() < -0.2 && self.burning < 0.1
    }

    /// Where a wheel is on the plan.
    pub fn wheel_at(&self, index: usize) -> Vec2 {
        to_plan(self.wheel_foot(index))
    }

    /// Where the bottom of a wheel would be with its spring at rest.
    fn wheel_foot(&self, index: usize) -> Vec3 {
        let wheel = WHEELS[index];
        let inside = Vec3::new(wheel.y, -WEIGHT_AT, -wheel.x);
        self.mass.place + self.mass.turn.out(inside)
    }

    /// The room it takes, round thing by round thing along its edge.
    fn edge() -> impl Iterator<Item = Vec2> {
        let (nose, tail) = (NOSE - EDGE, TAIL - EDGE);
        let y = WIDE / 2.0 - EDGE;
        let across = [-1.0, -0.34, 0.34, 1.0];
        let front = across.map(|part| Vec2::new(nose, y * part));
        let rear = across.map(|part| Vec2::new(-tail, y * part));
        let along = [-1.27, -0.6, 0.0, 0.59, 1.17];
        let left = along.map(|part| Vec2::new(part, -y));
        let right = along.map(|part| Vec2::new(part, y));
        front.into_iter().chain(rear).chain(left).chain(right)
    }

    /// The same on the plan, where it is now.
    fn room(&self) -> impl Iterator<Item = Vec2> {
        let (at, ahead) = (self.at(), facing(self.yaw));
        Self::edge().map(move |from| at + ahead * from.x + right_of(ahead) * from.y)
    }

    fn stature(&self) -> Stature {
        Stature {
            radius: EDGE,
            feet: self.height() + CLIMB - STEP_RISE,
            tall: TALL - CLIMB,
        }
    }

    /// Whether nothing is in the way where it is.
    pub fn has_room(&self, world: &World) -> bool {
        self.room().all(|at| {
            let mut free = true;
            world
                .walkable()
                .pushes(at, self.stature(), |push| free &= push.length() < 0.02);
            free && world.things().leaves_room(world, at, self.stature())
        })
    }

    /// Advances by one step, among the things of the city.
    pub fn step(
        &mut self,
        world: &World,
        around: &mut Around,
        pedals: &Pedals,
        bumps: &mut Vec<Bump>,
    ) {
        around.gather(world, &self.mass);
        self.feel_the_ground(world);
        self.brush_the_leaves(world);
        self.sliding *= 0.8;
        for wheel in &mut self.wheels {
            wheel.slips *= 0.8;
        }
        self.change_gear();
        let moves = self.mass.velocity.length().max(self.mass.spin.length());
        if self.lying > SLEEPS && moves < STILLER && *pedals == Pedals::default() {
            // Nobody touches it: no trembling, and nothing to work out.
            (self.mass.velocity, self.mass.spin) = (Vec3::ZERO, Vec3::ZERO);
            self.lying += 1;
            return;
        }
        let went = self.mass.velocity;
        let (mut stopped, mut struck) = (0.0_f32, 0.0_f32);
        self.scrapes = false;
        for part in 1..=PARTS {
            let seconds = DT / f32::from(PARTS);
            let mut push = Push::default();
            let down = f32::from(part) / f32::from(PARTS);
            stopped = stopped.max(self.press(down, &mut push));
            self.turn_the_wheel(pedals, seconds);
            self.roll_on(pedals, seconds, &mut push);
            self.fly(pedals, &mut push);
            push.force.y -= HEAVY;
            let free = self.mass.velocity + push.force * seconds;
            let met = around.advance(&mut self.mass, &push, seconds);
            if met.walls && met.speed > BOUNCES_FROM {
                // It springs back a little, as sheet metal does.
                let blow = (self.mass.velocity - free).with_y(0.0);
                self.mass.velocity += blow * self.tuning.get(Knob::Bounces);
            }
            struck = struck.max(met.speed);
            self.scrapes |= met.touches;
        }
        let ahead = to_plan(self.mass.turn.ahead());
        if ahead.length() > 0.3 {
            self.yaw = yaw_towards(ahead);
        }
        self.rest(pedals);
        self.lean(went, struck);
        if struck > 1.0 {
            bumps.push(Bump::Wall(struck));
        }
        if stopped > 1.6 {
            bumps.push(Bump::Ground(stopped));
        }
    }

    fn brush_the_leaves(&mut self, world: &World) {
        let stature = self.stature();
        let brushes = self.room().any(|at| world.is_in_leaves(at, stature));
        self.in_leaves = brushes;
        if brushes {
            self.mass.velocity *= 1.0 - LEAVES * DT;
        }
    }

    /// With no wheel on the ground hands and feet make it nod and roll: a
    /// little in flight, by jerks when it lies there.
    fn fly(&mut self, pedals: &Pedals, push: &mut Push) {
        if self.wheels.iter().any(Wheel::is_down) {
            return;
        }
        let Mass {
            turn,
            spin,
            velocity,
            ..
        } = self.mass;
        let hands = Vec2::new(-pedals.lean.get(), pedals.steer.get());
        let (right, ahead) = (turn.right(), turn.ahead());
        if self.scrapes || self.is_over() {
            let foot = pedals.gas() - pedals.brake();
            let rock = ahead * hands.y * ROCKS.y * INERTIA.z
                + right * (hands.x - foot).clamp(-1.0, 1.0) * ROCKS.x * INERTIA.x;
            // Who already turns that way is not pushed on for ever.
            let slow = velocity.length() < ROCKS_BELOW.0;
            if slow && (spin.length() < ROCKS_BELOW.1 || spin.dot(rock) < 0.0) {
                push.torque += rock;
            }
            if self.scrapes {
                let bent = turn.back(spin) * INERTIA;
                push.torque -= turn.out(bent) * CRUMPLES;
            }
            return;
        }
        for (axis, hand, most, inertia) in [
            (right, hands.x, FLIES.x, INERTIA.x),
            (ahead, hands.y, FLIES.y, INERTIA.z),
        ] {
            if spin.dot(axis) * hand.signum() < FLIES_UP_TO {
                push.torque += axis * hand * most * inertia;
            }
        }
        push.torque -= spin * AIR_STILLS;
        // Thrown over, it rolls on; only leaning, it comes down on its wheels.
        let up = turn.up();
        if up.y > 0.75 && spin.length() < 1.5 {
            push.torque += up.cross(Vec3::Y) * LEVELS;
        }
    }

    /// How the body is seen leaning: out of a bend, back when it pushes, down
    /// on its nose when it brakes or hits something. Only seen: what it does
    /// to the wheels is already in their springs.
    fn lean(&mut self, went: Vec3, struck: f32) {
        self.shock = (self.shock * (1.0 - SHOCK_FADES * DT)).max(struck);
        let pushed = (self.mass.velocity - went) / DT;
        let down = self.wheels.iter().filter(|wheel| wheel.is_down()).count();
        let turn = self.mass.turn;
        let wanted = if down < 3 || self.is_over() {
            Vec2::ZERO
        } else {
            let most = self.tuning.get(Knob::Grip) * HEAVY;
            let aside = (pushed.dot(turn.right()) / most).clamp(-1.3, 1.3);
            let along = (pushed.dot(turn.ahead()) / HEAVY).clamp(-LURCHES, LURCHES);
            Vec2::new(
                -aside * self.tuning.get(Knob::Leans).to_radians(),
                along * self.tuning.get(Knob::Nods).to_radians(),
            )
        };
        let [at, pace] = &mut self.leans;
        *pace += ((wanted - *at) * SWAYS * SWAYS - *pace * 2.0 * SETTLES * SWAYS) * DT;
        *at += *pace * DT;
    }

    /// Left alone and nearly still it stops, on a slope too; lying, it is
    /// known how long it has been.
    fn rest(&mut self, pedals: &Pedals) {
        let Mass { velocity, spin, .. } = self.mass;
        let idle = pedals.is_idle() || pedals.hand_brake && self.burning == 0.0;
        let all_down = self.wheels.iter().all(Wheel::is_down);
        if idle && all_down && self.velocity().length() < 0.35 {
            self.mass.velocity = Vec3::new(0.0, velocity.y, 0.0);
            self.mass.spin = spin - Vec3::Y * spin.y;
        }
        let still = velocity.length() < STILL.0 && spin.length() < STILL.1;
        self.lying = if self.is_over() && still {
            self.lying + 1
        } else {
            0
        };
    }

    /// Where the eyes of who drives are, ahead, to the right and up from the
    /// bottom of the wheels.
    pub const EYES: (f32, f32, f32) = (-0.12, -0.37, 1.30);

    /// How far this part of the way to another state of the same car: for who
    /// draws between two steps.
    #[must_use]
    pub fn towards(&self, next: &Self, part: f32) -> Pose {
        let turned = |a: f32, b: f32| a + wrap_angle(b - a) * part;
        let of = |index: usize| WheelPose {
            turn: turned(self.wheels[index].turn, next.wheels[index].turn),
            pressed: lerp(self.wheels[index].pressed, next.wheels[index].pressed, part),
        };
        let turn = self.mass.turn.towards(next.mass.turn, part);
        let weight = self.mass.place.lerp(next.mass.place, part);
        let foot = weight - turn.up() * WEIGHT_AT;
        Pose {
            at: to_plan(foot),
            height: foot.y,
            yaw: turned(self.yaw, next.yaw),
            turn,
            lean: self.leans[0].lerp(next.leans[0], part),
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
    /// How it is turned, whichever way up it is.
    pub turn: Turn,
    /// How much more the body is seen leaning: to the right and nose up, in
    /// radians. The wheels do not.
    pub lean: Vec2,
    /// How far the front wheels are turned to the right.
    pub steer: f32,
    /// The wheels, in the order of [`WHEELS`].
    pub wheels: [WheelPose; 4],
}

impl Pose {
    /// How much higher than its middle the body is over a wheel.
    pub fn lift(&self, index: usize) -> f32 {
        WHEELS.get(index).map_or(0.0, |place| {
            self.turn.out(Vec3::new(place.y, 0.0, -place.x)).y
        })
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
