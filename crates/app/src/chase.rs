//! The eyes of who drives: behind the car, farther behind, on the bonnet, at
//! the wheel. Where they are at every frame, whatever draws it.
//!
//! They hang behind the **car as it goes**: slowly they come after it
//! lazily, fast they are always there; where the car only turns on itself
//! they stay, and it is the car that is seen turning. Hands move them aside,
//! and left alone they come back as soon as one drives on. A wall in between
//! brings them nearer, never through it. `docs/GUIDA.md` says why.

use game_domain::car::{Car, NOSE, Pose, TAIL, TALL, WEIGHT_AT, WHEELBASE};
use game_domain::math::{PI, atan2, lerp, sin_cos, to_plan, to_world, wrap_angle, yaw_towards};
use game_domain::solid::{Ray, Solid};
use game_domain::world::World;
use glam::{Vec2, Vec3};

#[cfg(test)]
mod tests;

/// How fast the stick at its end turns the eyes: round and up, in radians
/// per second; and how much softer it is near its middle.
const TURNS: Vec2 = Vec2::new(3.4, 1.7);
const CURVE: f32 = 1.7;
/// A stick pushed less than this has not been touched: worn ones rest there.
/// Once it has, every little counts, for this long after.
const TOUCHED: f32 = 0.2;
/// The same for the mouse: it has to go this far, in radians, in a moment. A
/// desk that shakes goes back and forth, and nowhere.
const MOVED: f32 = 0.02;
const MOMENT: f32 = 0.25;
const HELD_FOR: f32 = 0.3;
/// How quickly the eyes come where hands want them, per second.
const FOLLOWS: f32 = 13.0;
/// How far up and down one looks, in radians down.
const DOWN: (f32, f32) = (-0.35, 0.9);
/// How long one looks aside before the eyes go back, setting off and fast, in
/// seconds; how quickly they do at the most, per second, and from about which
/// speed on.
const PATIENCE: [f32; 2] = [1.5, 0.9];
const COMES_BACK: f32 = 3.2;
const COMES_BACK_AT: f32 = 4.0;
/// And never faster than this, in radians per second.
const COMES_BACK_BY: f32 = 2.6;

/// How quickly the eyes come round behind the car at the most, per second;
/// from about which speed on; and never faster than this, in radians per
/// second.
const TRAILS: f32 = 5.5;
const TRAILS_AT: f32 = 3.2;
const SWINGS: f32 = 3.2;
/// How quickly their turning changes, per second: nothing starts at once.
const GIVES: f32 = 16.0;
/// The part of the way from where the car points to where it goes one looks
/// at: in a bend, and all in a slide.
const GOING: [f32; 2] = [0.3, 0.7];
/// In a slide as wide as this the car is turning round: then it is again
/// where it points that counts.
const TURNS_ROUND: (f32, f32) = (1.6, 2.6);
/// Driven backwards faster than this for so long, one looks where the car
/// goes; the eyes go round and back this quickly, per second. A short
/// manoeuvre leaves them where they are.
const BACKS: f32 = 2.5;
const BACKS_FOR: f32 = 1.5;
const COMES_ROUND: f32 = 3.0;
/// Stopped again for this long, one looks ahead.
const STOPS_FOR: f32 = 0.35;

/// How quickly one feels the speed: slowly, or the picture would breathe with
/// the pedals.
const FEELS: f32 = 1.5;
/// At this speed one sees the widest, in metres per second, and how much
/// wider; and how much farther behind the eyes are, for every metre per second.
const FAST: f32 = 45.0;
const WIDER: f32 = 0.10;
const FARTHER: f32 = 0.012;
/// Out of a narrow place the eyes wait a moment, in seconds, and then go back
/// at this pace, per second: gaps between two walls do not pull them.
const WAITS: f32 = 0.45;
const COMES_OUT: f32 = 1.6;
/// What is about to be in the way is felt this soon, per second.
const FORESEES: f32 = 9.0;
/// How far to the sides of the way to the eyes it is felt, in metres: what is
/// thinner, a pole or a trunk, passes in front of them. Where they turn it is
/// farther, as much as they go in this part of a second, up to so much.
const ASIDE: f32 = 0.35;
const SOON: f32 = 0.3;
const FARTHEST: f32 = 2.0;
/// The eyes keep this far from walls and from the ground.
const KEEPS: f32 = 0.4;
/// The eyes do not nod with the brakes: less than this is no slope.
const NODS: f32 = 0.04;
/// Turning round its front wheels the car comes towards the eyes and goes
/// away: they stand back this much, and as much higher.
const STANDS_BACK: (f32, f32) = (1.7, 0.6);
/// How far behind the middle of the car they look at it, right behind it.
const TAIL_COUNTS: f32 = 1.1;
/// Leaning more than this (how much its roof looks up) a car no longer says
/// where to look: where it goes does.
const UPRIGHT: f32 = 0.55;
/// Farther than this in an instant it has not driven there: it was put there.
const PUT: f32 = 3.0;

/// From where one looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    /// Behind it.
    #[default]
    Behind,
    /// Farther and higher.
    Far,
    /// On the bonnet.
    Bonnet,
    /// At the wheel.
    Wheel,
}

impl View {
    /// Every one, in the order they come.
    pub const ALL: [Self; 4] = [Self::Behind, Self::Far, Self::Bonnet, Self::Wheel];

    /// Metres behind the middle of the car and over the ground, for the first
    /// two.
    fn perch(self) -> Option<Perch> {
        match self {
            Self::Behind => Some(Perch {
                far: 5.5,
                high: 2.8,
            }),
            Self::Far => Some(Perch {
                far: 8.4,
                high: 3.9,
            }),
            Self::Bonnet | Self::Wheel => None,
        }
    }
}

/// What hands ask of the eyes in a frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Hands {
    /// The stick: right and up, each up to 1.
    pub stick: Vec2,
    /// How far the mouse turns them: right and down, in radians.
    pub mouse: Vec2,
    /// One looks behind, as long as it is held.
    pub behind: bool,
}

/// What is seen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    /// Where the eyes are.
    pub eyes: Vec3,
    /// Where they look.
    pub ahead: Vec3,
    /// What is up for them.
    pub up: Vec3,
    /// How many times as wide as usual they see.
    pub wide: f32,
}

#[derive(Debug, Clone, Copy)]
struct Perch {
    far: f32,
    high: f32,
}

impl Perch {
    /// The eyes there, a part `near` of the way out from the roof: `round` is
    /// which way they look, `down` how much more than usual.
    fn seat(self, car: Vec3, round: f32, down: f32, pace: f32, near: f32) -> (Vec3, Vec3) {
        let (sin, cos) = sin_cos(round);
        let ahead = Vec3::new(-sin, 0.0, -cos);
        let roof = roof(car);
        // They go round the car on a sphere, never under its roof.
        let (far, high) = (self.far + pace * FARTHER, self.high - (roof.y - car.y));
        let rise = (atan2(high, far) + down).clamp(0.06, 1.3);
        let (up, back) = sin_cos(rise);
        let out = Vec2::new(far, high).length() * near;
        let eyes = roof + (Vec3::Y * up - ahead * back) * out;
        // Towards the road ahead, the farther the faster.
        let there = car + ahead * (4.2 + pace * 0.12) + Vec3::Y * 0.7;
        (eyes, there)
    }
}

fn roof(car: Vec3) -> Vec3 {
    car + Vec3::Y * (TALL + 0.15)
}

/// How quickly something that goes a part of its way each instant has gone in
/// some seconds: the same whatever the frames.
fn soft(pace: f32, seconds: f32) -> f32 {
    1.0 - (-pace * seconds).exp()
}

/// From 0 at rest to 1, most of it already at `at`.
fn rising(speed: f32, at: f32) -> f32 {
    1.0 - (-speed.max(0.0) / at).exp()
}

/// Something that goes from where it is, as fast as it goes, to somewhere
/// else, without going past it and without a jerk; exact for any frame.
fn glide((at, pace): (f32, f32), to: f32, quick: f32, seconds: f32) -> (f32, f32) {
    let off = at - to;
    let push = pace + quick * off;
    let fades = (-quick * seconds).exp();
    (
        to + (off + push * seconds) * fades,
        (pace - quick * push * seconds) * fades,
    )
}

/// From 0 to 1 without a corner.
fn eased(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Where one looks besides ahead: to the left and down, in radians. Hands
/// say where to go, and the eyes come after them: a stick pushed all at once
/// is not a jerk of the picture.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Aside {
    now: Vec2,
    wanted: Vec2,
    /// How far the mouse has gone in the last moment.
    moved: Vec2,
    /// How long hands still count as being there.
    held: f32,
    /// Seconds since they last were.
    still: f32,
}

impl Aside {
    /// The stick turns the eyes, the farther the faster; the mouse moves
    /// them. What nobody has touched does nothing.
    fn turn(&mut self, hands: &Hands, seconds: f32) {
        let far = hands.stick.length().min(1.0);
        let before = self.moved;
        self.moved = self.moved * (1.0 - soft(1.0 / MOMENT, seconds)) + hands.mouse;
        if far > TOUCHED || self.moved.length() > MOVED {
            if self.held <= 0.0 {
                // What it took to understand it was a hand.
                self.look(Vec2::ZERO, before);
            }
            self.held = HELD_FOR;
        }
        if self.held <= 0.0 {
            self.still += seconds;
            return;
        }
        self.held -= seconds;
        self.still = 0.0;
        let push = hands.stick.normalize_or_zero() * far.powf(CURVE);
        self.look(push * TURNS * seconds, hands.mouse);
    }

    fn look(&mut self, stick: Vec2, mouse: Vec2) {
        self.wanted += Vec2::new(-mouse.x, mouse.y) - stick;
        self.wanted.y = self.wanted.y.clamp(DOWN.0, DOWN.1);
        // All the way round is where one was.
        let over = self.wanted.x - wrap_angle(self.wanted.x);
        self.wanted.x -= over;
        self.now.x -= over;
    }

    /// The eyes come where they are wanted; left alone while one drives, they
    /// look at the road again.
    fn come(&mut self, driven: f32, seconds: f32) {
        let patience = lerp(PATIENCE[0], PATIENCE[1], (driven / 15.0).min(1.0));
        if self.still > patience {
            let eager = ((self.still - patience) * 2.0).min(1.0);
            let back = COMES_BACK * rising(driven, COMES_BACK_AT) * eager;
            let gone = self.wanted * soft(back, seconds);
            self.wanted -= gone.clamp_length_max(COMES_BACK_BY * seconds);
        }
        self.now += (self.wanted - self.now) * soft(FOLLOWS, seconds);
    }
}

/// What the eyes have seen of the car up to now.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Trail {
    at: Vec2,
    /// Which way they look, hands apart: it comes after the car.
    yaw: f32,
    /// How fast they turn, and the side they were last going round.
    turning: f32,
    side: f32,
    /// How steep the road is, and how fast one goes, as they feel it.
    slope: f32,
    pace: f32,
    /// How high the car is: they do not shake with its springs.
    height: f32,
    /// How much the car turns round its front wheels: then those are the
    /// middle of the picture.
    pivot: f32,
    /// How long it has been going backwards, or has stopped doing it.
    backs: f32,
    stopped: f32,
    /// How far they have come round to look backwards, how fast, and by which
    /// side.
    round: (f32, f32),
    by: f32,
    /// Which part of their way from the car is free, and how long nothing has
    /// been in it.
    near: f32,
    free: f32,
    behind: bool,
    /// Which way they looked at the last frame, hands and all.
    looked: f32,
}

/// See the [module docs](self).
#[derive(Debug, Clone, Default)]
pub struct Chase {
    view: View,
    aside: Aside,
    trail: Option<Trail>,
}

impl Chase {
    /// At the beginning of a game, from where one liked to look.
    pub fn from(view: View) -> Self {
        Self {
            view,
            ..Self::default()
        }
    }

    /// From where one looks.
    pub fn view(&self) -> View {
        self.view
    }

    /// Looks from somewhere else, straight ahead.
    pub fn look_from(&mut self, view: View) {
        *self = Self {
            view,
            aside: Aside::default(),
            trail: self.trail,
        };
        if let Some(trail) = &mut self.trail {
            trail.near = 1.0;
        }
    }

    /// A frame: the car as it is drawn, what hands ask, and how long it is
    /// since the last one.
    pub fn step(
        &mut self,
        world: &World,
        car: &Car,
        pose: &Pose,
        hands: &Hands,
        seconds: f32,
    ) -> Shot {
        let speed = car.velocity().length();
        let put = |trail: &Trail| trail.at.distance(pose.at) > PUT + speed * seconds * 1.5;
        if self.trail.as_ref().is_some_and(put) {
            (self.trail, self.aside) = (None, Aside::default());
        }
        let cut = self.trail.is_none();
        let mut trail = self.trail.unwrap_or_else(|| Trail::behind(car, pose));
        // Turning on itself it goes nowhere, and who pushes against a wall
        // would like to.
        let driven = if car.burning() > 0.0 {
            0.0
        } else {
            speed.max(car.gas() * 2.0)
        };
        self.aside.turn(hands, seconds);
        self.aside.come(driven, seconds);
        trail.come_after(car, pose, driven, seconds);
        let cut = cut || trail.behind != hands.behind;
        trail.behind = hands.behind;
        let shot = match self.view.perch() {
            Some(perch) => {
                let aside = if hands.behind {
                    Vec2::ZERO
                } else {
                    self.aside.now
                };
                trail.hang(perch, world, pose, aside, cut, seconds)
            }
            None => self.sit(pose, hands.behind),
        };
        self.trail = Some(trail);
        Shot {
            wide: 1.0 + WIDER * eased(trail.pace / FAST),
            ..shot
        }
    }

    /// The eyes that are fixed to the car.
    fn sit(&self, pose: &Pose, behind: bool) -> Shot {
        let (ahead, aside, up) = match self.view {
            _ if behind => (-1.9, 0.0, 1.2),
            View::Wheel => Car::EYES,
            _ => (0.75, 0.0, 1.27),
        };
        let foot = to_world(pose.at, pose.height);
        let look = if behind {
            Vec3::Z
        } else {
            let (left, along) = sin_cos(self.aside.now.x);
            let (down, level) = sin_cos(self.aside.now.y);
            Vec3::new(-left * level, -down, -along * level)
        };
        Shot {
            eyes: foot + pose.turn.out(Vec3::new(aside, up, -ahead)),
            ahead: pose.turn.out(look),
            up: pose.turn.up(),
            wide: 1.0,
        }
    }
}

/// Where the car is for who looks at it: the middle of its body, or its front
/// axle, and the ground under it, whichever way up it is.
fn middle_of(pose: &Pose, pivot: f32) -> Vec3 {
    let along = lerp((NOSE - TAIL) / 2.0, WHEELBASE / 2.0, pivot);
    let weight = Vec3::new(0.0, WEIGHT_AT, 0.0);
    let foot = to_world(pose.at, pose.height);
    foot + pose.turn.out(weight) - weight + pose.turn.ahead() * along
}

impl Trail {
    fn behind(car: &Car, pose: &Pose) -> Self {
        Self {
            at: pose.at,
            yaw: pose.yaw,
            turning: 0.0,
            side: 1.0,
            slope: 0.0,
            pace: car.velocity().length(),
            height: middle_of(pose, 0.0).y,
            pivot: 0.0,
            backs: 0.0,
            stopped: 0.0,
            round: (0.0, 0.0),
            by: 1.0,
            near: 1.0,
            free: 0.0,
            behind: false,
            looked: pose.yaw,
        }
    }

    fn come_after(&mut self, car: &Car, pose: &Pose, driven: f32, seconds: f32) {
        let speed = car.velocity().length();
        self.at = pose.at;
        self.pace += (speed - self.pace) * soft(FEELS, seconds);
        self.pivot += (car.burning() - self.pivot) * soft(5.0, seconds);

        let wanted = heading(car, pose).unwrap_or(self.yaw);
        let mut left = wrap_angle(wanted - self.yaw);
        // Right behind it, both ways are as long: it goes on by the same side.
        if left.abs() > PI - 0.5 && left * self.side < 0.0 {
            left += self.side * 2.0 * PI;
        }
        if left.abs() > 0.2 {
            self.side = left.signum();
        }
        let eager = TRAILS * rising(driven, TRAILS_AT);
        // A long frame is many short ones: fast turns would go too far.
        let parts = (seconds * 120.0).ceil().max(1.0);
        for _ in 0..parts as u32 {
            let wanted = (left * eager).clamp(-SWINGS, SWINGS);
            self.turning += (wanted - self.turning) * soft(GIVES, seconds / parts);
            let gone = self.turning * seconds / parts;
            left -= gone;
            self.yaw += gone;
        }
        self.yaw = wrap_angle(self.yaw);

        let upright = pose.turn.up().y > UPRIGHT;
        let pitch = if upright { pose.turn.pitch() } else { 0.0 };
        let slope = pitch.signum() * (pitch.abs() - NODS).clamp(0.0, 0.25);
        self.slope += (slope - self.slope) * soft(2.0, seconds);

        // In a fall it would be left behind.
        let height = middle_of(pose, self.pivot).y;
        self.height += (height - self.height) * soft(14.0, seconds);
        self.height = self.height.clamp(height - 0.6, height + 0.6);

        self.look_backwards(car, upright, seconds);
    }

    /// Who goes backwards for a while looks there; who only makes room does
    /// not.
    fn look_backwards(&mut self, car: &Car, upright: bool, seconds: f32) {
        if upright && car.speed() < -BACKS {
            self.stopped = 0.0;
            self.backs += if car.gas() > 0.0 { seconds } else { 0.0 };
        } else {
            self.stopped += seconds;
            if self.stopped > STOPS_FOR || car.speed() > 0.5 {
                self.backs = 0.0;
            }
        }
        if self.round.0 < 0.01 {
            self.by = self.side;
        }
        let wanted = f32::from(u8::from(self.backs > BACKS_FOR));
        self.round = glide(self.round, wanted, COMES_ROUND, seconds);
    }

    /// The eyes behind the car, as near as walls let them.
    fn hang(
        &mut self,
        perch: Perch,
        world: &World,
        pose: &Pose,
        aside: Vec2,
        cut: bool,
        seconds: f32,
    ) -> Shot {
        let over = if self.behind { PI } else { 0.0 };
        let round = self.yaw + aside.x + over + self.by * PI * self.round.0;
        let down = aside.y - self.slope * 0.8;
        // From behind it is mostly its tail that one sees: in a bend, seen
        // askew, the car would be at a side of the picture.
        let (_, along) = sin_cos(round - pose.yaw);
        let tail = TAIL_COUNTS * along.max(0.0) * (1.0 - self.pivot);
        let middle = middle_of(pose, self.pivot) - pose.turn.ahead() * tail;
        let middle = Vec3::new(middle.x, self.height, middle.z);
        let perch = Perch {
            far: perch.far - tail + STANDS_BACK.0 * self.pivot,
            high: perch.high + STANDS_BACK.1 * self.pivot,
        };
        let seat = |near: f32| perch.seat(middle, round, down, self.pace, near);
        let (whole, there) = seat(1.0);
        let turned = wrap_angle(round - self.looked).abs() / seconds.max(0.001);
        self.looked = round;
        let sweeps = if cut { 0.0 } else { turned * perch.far * SOON };
        let aside = (ASIDE + sweeps).min(FARTHEST);
        let (free, soon) = clear_part(world.solid(), roof(middle), whole, aside);
        if cut {
            (self.near, self.free) = (soon, 0.0);
        } else if soon < self.near {
            self.near += (soon - self.near) * soft(FORESEES, seconds);
            self.free = 0.0;
        } else if soon > self.near + 0.02 {
            self.free += seconds;
            if self.free > WAITS {
                self.near += (soon - self.near) * soft(COMES_OUT, seconds);
            }
        }
        // Through a wall, never.
        self.near = self.near.min(free);
        let (mut eyes, _) = seat(self.near);
        // Near a wall there is no way back: up, then, as far as there is air.
        let up = (1.0 - self.near) * 1.5;
        let air = clear_line(world.solid(), eyes, Vec3::Y * up, 0.3);
        eyes.y += up * air;
        let ground = world.walkable().terrain().height_at(to_plan(eyes));
        eyes.y = eyes.y.max(ground + KEEPS);
        Shot {
            eyes,
            ahead: (there - eyes).normalize_or(Vec3::NEG_Z),
            up: Vec3::Y,
            wide: 1.0,
        }
    }
}

/// Which part of the way from the roof of the car to the eyes is free of
/// walls: where they can be now, and where it is better to go, for what is at
/// the sides is about to be in the middle.
fn clear_part(solid: &Solid, roof: Vec3, eyes: Vec3, far: f32) -> (f32, f32) {
    let way = eyes - roof;
    let aside = way.cross(Vec3::Y).normalize_or_zero();
    let line = |off: f32| clear_line(solid, roof, way + aside * off, KEEPS);
    let [left, middle, right] = [line(-ASIDE), line(0.0), line(ASIDE)];
    // Something thin: the way is free on both sides of it. Only with the eyes
    // in it there is nothing to see.
    let sides = left.min(right);
    let thin = middle < sides - 0.05;
    let free = if thin && middle * way.length() < way.length() - 2.0 * KEEPS {
        sides
    } else {
        middle
    };
    // The same at the sides: what ends a little farther is thin.
    let wide = |way: f32| {
        let (side, beyond) = (line(way * far), line(way * (far + 2.0 * ASIDE)));
        let passes = side < free - 0.05 && beyond > side + 0.05;
        if passes { free } else { side }
    };
    (free, free.min(wide(-1.0)).min(wide(1.0)))
}

/// How much of a way is free, from 0.12 to 1. Leaves are not walls.
fn clear_line(solid: &Solid, from: Vec3, way: Vec3, keeps: f32) -> f32 {
    let whole = way.length();
    if whole < 0.01 {
        return 1.0;
    }
    let mut gone = 0.0;
    for _ in 0..6 {
        let Some(ray) = Ray::new(from + way * (gone / whole), way) else {
            break;
        };
        match solid.first_hit(&ray, whole + keeps - gone) {
            Some(hit) if hit.matter.lets_shots_through() => gone += hit.distance + 0.05,
            Some(hit) => return ((gone + hit.distance - keeps) / whole).clamp(0.12, 1.0),
            None => break,
        }
    }
    1.0
}

/// Behind the car one looks where it points, and a little where it goes: in a
/// slide much more, and the street stays in the picture. Where it has turned
/// all the way round it is a car that goes backwards, and it points again.
/// Rolling over it says nothing of where to look, but where it goes still
/// does: `None` is «as before».
fn heading(car: &Car, pose: &Pose) -> Option<f32> {
    let speed = car.velocity().length();
    let going = (speed > 2.0).then(|| yaw_towards(car.velocity()));
    if pose.turn.up().y < UPRIGHT {
        return going;
    }
    let aside = going.map_or(0.0, |going| wrap_angle(going - pose.yaw));
    let wide = aside.abs();
    let (from, to) = TURNS_ROUND;
    let part = lerp(GOING[0], GOING[1], eased((wide - 0.12) / 0.4));
    let part = part * (1.0 - eased((wide - from) / (to - from)));
    let fast = ((speed - 4.0) / 8.0).clamp(0.0, 1.0);
    Some(wrap_angle(pose.yaw + aside * part * fast))
}
