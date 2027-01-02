//! Who drives with nobody there: hands like those of a person, with keys or
//! with a stick, that see late, press too long and correct; and what one
//! would feel of it, in numbers. For the tests, and to choose a tuning.
//!
//! A person does two things at once: is ready for the bend that has been
//! coming for a while, and corrects where the car is, seen a quarter of a
//! second late. On keys there is only all or nothing: one presses when the car
//! turns less than it should, and lets go when it is enough.

use std::collections::VecDeque;

use game_domain::around::Around;
use game_domain::car::tuning::{Knob, Tuning};
use game_domain::car::{By, Car, HEAVY, Pedals, TALL, WIDE};
use game_domain::math::{atan2, facing, lerp, right_of, to_world, wrap_angle, yaw_towards};
use game_domain::rng::DetRng;
use game_domain::units::{Axis, DT, TICK_RATE};
use game_domain::world::World;
use glam::{Vec2, Vec3};

use crate::chase::{Chase, Hands, Shot};

/// How long a person takes to see and to move a finger, in steps.
const LATE: usize = 15;
/// On keys: how much less than it should the car turns before one presses,
/// and lets go, over the most it can turn; and the shortest a finger can do,
/// in steps.
const PRESSES: f32 = 0.11;
const LETS_GO: f32 = 0.03;
const QUICKEST: u32 = 5;
/// How long before a bend the hands begin, in seconds.
const READY: f32 = 0.18;
/// How much a thumb trembles.
const TREMBLES: f32 = 0.12;
/// How soon a thumb gets where it wants to be, per second.
const THUMB: f32 = 9.0;
/// How far ahead one looks, in seconds and metres at the least.
const LOOKS: (f32, f32) = (0.55, 6.0);
/// Of what the tyres hold, what one dares to use in a bend.
const DARES: f32 = 0.6;

/// A way to follow: its middle line, a point every metre.
#[derive(Debug, Clone, PartialEq)]
pub struct Route(Vec<Vec2>);

impl Route {
    /// Through some points.
    pub fn through(corners: &[Vec2]) -> Self {
        let mut points = Vec::new();
        for ends in corners.windows(2) {
            let steps = ends[0].distance(ends[1]).ceil().max(1.0) as usize;
            let along = (0..steps).map(|step| ends[0].lerp(ends[1], step as f32 / steps as f32));
            points.extend(along);
        }
        points.extend(corners.last());
        Self(points)
    }

    /// From a point towards the north: stretches, each so many metres long
    /// and turning to the right by so many degrees in all.
    pub fn of_bends(from: Vec2, bends: &[(f32, f32)]) -> Self {
        let (mut at, mut yaw, mut points) = (from, 0.0_f32, vec![from]);
        for (long, turns) in bends {
            let steps = long.ceil().max(1.0) as usize;
            for _ in 0..steps {
                yaw -= turns.to_radians() / steps as f32;
                at += facing(yaw) * (long / steps as f32);
                points.push(at);
            }
        }
        Self(points)
    }

    /// Straight on along the streets of a city.
    pub fn along(world: &World, at: Vec2, yaw: f32, metres: usize) -> Self {
        let (mut points, mut at, mut way) = (Vec::new(), at, facing(yaw));
        while points.len() * 4 < metres {
            let Some(spot) = world.streets().near(at + way * 4.0, 12.0, true) else {
                break;
            };
            let along = spot.along * spot.along.dot(way).signum();
            let next = spot.at;
            let gone = next - at;
            if gone.length() < 1.0 || gone.dot(way) < 0.0 {
                break;
            }
            points.push(at);
            (at, way) = (next, (way + along * 0.7).normalize_or(along));
        }
        // Nobody drives by the very line of the map: its corners are cut.
        for _ in 0..3 {
            points = (0..points.len())
                .map(|index| {
                    let near = |at: usize| points[at.min(points.len() - 1)];
                    (near(index.saturating_sub(1)) + near(index) + near(index + 1)) / 3.0
                })
                .collect();
        }
        Self::through(&points)
    }

    /// Where it begins, and which way it goes there.
    pub fn start(&self) -> (Vec2, f32) {
        let at = self.point(0);
        (at, yaw_towards(self.point(3) - at))
    }

    /// How long it is, in metres.
    pub fn long(&self) -> usize {
        self.0.len()
    }

    fn point(&self, index: usize) -> Vec2 {
        let last = self.0.len().saturating_sub(1);
        self.0.get(index.min(last)).copied().unwrap_or_default()
    }

    /// The nearest point from one on, and how far to its right one is.
    fn nearest(&self, at: Vec2, from: usize) -> (usize, f32) {
        let near = (from..(from + 25).min(self.0.len().max(from + 1)))
            .min_by(|one, other| {
                let far = |index: &usize| self.point(*index).distance_squared(at);
                far(one).total_cmp(&far(other))
            })
            .unwrap_or(from);
        let way = self.way(near);
        (near, (at - self.point(near)).dot(right_of(way)))
    }

    fn way(&self, index: usize) -> Vec2 {
        let (before, after) = (self.point(index.saturating_sub(1)), self.point(index + 1));
        (after - before).normalize_or(Vec2::Y)
    }

    /// How tightly it turns to the right somewhere, per metre.
    fn turns(&self, index: usize) -> f32 {
        let (one, other) = (self.way(index.saturating_sub(2)), self.way(index + 2));
        wrap_angle(yaw_towards(one) - yaw_towards(other)) / 4.0
    }
}

/// See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Driver {
    by: By,
    /// How fast one would like to go, in metres per second.
    pace: f32,
    gone: usize,
    /// What one sees, and will act on in a moment: how much the car should
    /// turn to get back to the line, and how much faster it should go.
    seen: VecDeque<[f32; 2]>,
    hand: DetRng,
    steer: f32,
    /// How long the finger still stays as it is, in steps.
    holds: u32,
    /// How many times a key was pressed.
    presses: u32,
}

/// How tightly a car can turn at a speed at the most, per metre.
fn tightest(tuning: &Tuning, speed: f32) -> f32 {
    (tuning.get(Knob::Grip) * HEAVY / (speed * speed).max(1.0)).min(0.3)
}

impl Driver {
    /// Somebody at the beginning of a route.
    pub fn new(by: By, pace: f32) -> Self {
        Self {
            by,
            pace,
            gone: 0,
            seen: VecDeque::new(),
            steer: 0.0,
            holds: 0,
            hand: DetRng::new(7),
            presses: 0,
        }
    }

    /// What one does now.
    pub fn drive(&mut self, car: &Car, route: &Route) -> Pedals {
        let aside;
        (self.gone, aside) = route.nearest(car.at(), self.gone);
        let speed = car.velocity().length().max(1.0);
        let most = tightest(car.tuning(), speed);
        let sees = (speed * 1.7) as usize + 8;
        let bend = (self.gone..self.gone + sees)
            .map(|index| route.turns(index).abs())
            .fold(0.0, f32::max);
        let dares = (DARES * car.tuning().get(Knob::Grip) * HEAVY / bend.max(1e-3)).sqrt();
        // How far one is from the line, and how askew, is seen late.
        let askew = wrap_angle(yaw_towards(route.way(self.gone)) - car.yaw());
        let looks = (speed * LOOKS.0).max(LOOKS.1);
        let corrects = -aside / (looks * looks) - askew * 1.6 / looks;
        self.seen
            .push_back([corrects, self.pace.min(dares) - car.speed()]);
        if self.seen.len() <= LATE {
            return Pedals::foot(1.0);
        }
        let [corrects, faster] = self.seen.pop_front().unwrap_or_default();
        // The bend has been coming for a while: hands are ready for it.
        let comes = route.turns(self.gone + (speed * READY) as usize);
        let wants = ((comes + corrects) / most).clamp(-1.2, 1.2);
        let before = self.steer;
        match self.by {
            By::Keys => {
                let less = wants - car.turning() / speed / most;
                let goes_on = before != 0.0 && less * before > LETS_GO;
                if less.abs() > PRESSES {
                    self.steer = less.signum();
                } else if !goes_on {
                    self.steer = 0.0;
                }
                // A finger is not quicker than that.
                if self.steer != before {
                    if self.holds > 0 {
                        self.steer = before;
                    } else {
                        self.holds = QUICKEST;
                    }
                }
                self.holds = self.holds.saturating_sub(1);
                self.presses += u32::from(self.steer != 0.0 && self.steer != before);
            }
            By::Stick => {
                let tremor = self.hand.between(-TREMBLES, TREMBLES);
                // Who has driven for a while knows that the first part of the
                // stick does more than the last.
                let knows = wants * lerp(0.6, 1.0, wants.abs().min(1.0));
                self.steer += (knows + tremor - before) * (THUMB * DT).min(1.0);
            }
        }
        let foot = match (self.by, faster) {
            (By::Keys, ..-2.0) => -1.0,
            (By::Keys, ..0.3) => 0.0,
            (By::Keys, _) => 1.0,
            (By::Stick, faster) => (faster * 0.35).clamp(-1.0, 1.0),
        };
        Pedals {
            steer: Axis::clamped(self.steer),
            by: self.by,
            ..Pedals::foot(foot)
        }
    }

    /// Whether the route is over.
    pub fn is_there(&self, route: &Route) -> bool {
        self.gone + 12 >= route.long()
    }
}

/// A moment of a drive.
#[derive(Debug, Clone)]
pub struct Moment {
    /// What hands and feet did.
    pub pedals: Pedals,
    /// The car, after it.
    pub car: Car,
    /// What was seen.
    pub shot: Shot,
    /// How far to the right of the route.
    pub aside: f32,
}

/// Drives for some steps, filmed at sixty frames a second.
pub fn film(
    world: &World,
    mut car: Car,
    steps: u32,
    mut hands: impl FnMut(u32, &Car) -> Option<Pedals>,
) -> Vec<Moment> {
    let (mut around, mut eyes) = (Around::default(), Chase::default());
    let mut film = Vec::new();
    for step in 0..steps {
        let Some(pedals) = hands(step, &car) else {
            break;
        };
        car.step(world, &mut around, &pedals, &mut Vec::new());
        let pose = car.towards(&car, 1.0);
        let shot = eyes.step(world, &car, &pose, &Hands::default(), DT);
        film.push(Moment {
            pedals,
            car: car.clone(),
            shot,
            aside: 0.0,
        });
    }
    film
}

/// Somebody follows a route, and it is filmed.
pub fn follow(
    world: &World,
    tuning: &Tuning,
    route: &Route,
    by: By,
    kmh: f32,
) -> (Vec<Moment>, Feel) {
    let (at, yaw) = route.start();
    let mut car = Car::parked(world, at, yaw);
    car.fit(*tuning);
    let mut driver = Driver::new(by, kmh / 3.6);
    let longest = 30 * TICK_RATE + (route.long() as f32 / (kmh / 3.6) * 3.0) as u32 * TICK_RATE;
    let mut still = 0;
    let mut film = film(world, car, longest, |step, car| {
        let pedals = driver.drive(car, route);
        // Against a wall for that long, one has lost the road.
        let stuck = step > 2 * TICK_RATE && car.velocity().length() < 1.0;
        still = if stuck { still + 1 } else { 0 };
        (!driver.is_there(route) && still < 2 * TICK_RATE).then_some(pedals)
    });
    let mut gone = 0;
    for moment in &mut film {
        (gone, moment.aside) = route.nearest(moment.car.at(), gone);
    }
    let feel = Feel::of(&film, driver.presses);
    (film, feel)
}

/// What one would feel of a drive.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Feel {
    /// How long it took, in seconds, and how fast it went, in km/h.
    pub seconds: f32,
    /// See `seconds`.
    pub kmh: f32,
    /// How far from the middle of the route, in metres: as a rule, and at the
    /// worst.
    pub aside: f32,
    /// See `aside`.
    pub most_aside: f32,
    /// How many times every ten seconds a key was pressed.
    pub presses: f32,
    /// How many times every ten seconds the car swung to the other side.
    pub zigzags: f32,
    /// The widest the car slid sideways, in degrees.
    pub slid: f32,
    /// How fast the turning of the eyes changes, in radians per second²:
    /// ninety-nine times in a hundred less than this.
    pub jerks: f32,
    /// How many times a minute the eyes went to and fro from the car, by more
    /// than a third of a metre.
    pub pumps: f32,
    /// How far from the middle of the picture the car gets, over half of it.
    pub off_middle: f32,
}

impl Feel {
    fn of(film: &[Moment], presses: u32) -> Self {
        // The first seconds are for setting off.
        let film = film.get(2 * TICK_RATE as usize..).unwrap_or_default();
        let many = film.len().max(1) as f32;
        let seconds = many * DT;
        let mean = |of: &dyn Fn(&Moment) -> f32| film.iter().map(of).sum::<f32>() / many;
        let most = |of: &dyn Fn(&Moment) -> f32| film.iter().map(of).fold(0.0, f32::max);
        let far = |moment: &Moment| {
            let car = to_world(moment.car.at(), moment.car.height());
            moment.shot.eyes.distance(car)
        };
        Self {
            seconds,
            kmh: mean(&|one| one.car.speed()) * 3.6,
            aside: mean(&|one| one.aside * one.aside).sqrt(),
            most_aside: most(&|one| one.aside.abs()),
            presses: presses as f32 / seconds * 10.0,
            zigzags: swings(film.iter().map(|one| one.car.turning()), 0.3) / seconds * 10.0,
            slid: most(&|one| slides(&one.car).abs()).to_degrees(),
            jerks: jerks(film),
            pumps: swings(film.iter().map(far), 0.35) / seconds * 60.0,
            off_middle: most(&|one| on_screen(one).abs()),
        }
    }
}

/// How many times something changes its mind, by more than so much.
fn swings(of: impl Iterator<Item = f32>, by: f32) -> f32 {
    let (mut low, mut high, mut way, mut count) = (f32::MAX, f32::MIN, 0.0, 0);
    for now in of {
        (low, high) = (low.min(now), high.max(now));
        if way >= 0.0 && now < high - by {
            count += u32::from(way > 0.0);
            (way, low) = (-1.0, now);
        } else if way <= 0.0 && now > low + by {
            count += u32::from(way < 0.0);
            (way, high) = (1.0, now);
        }
    }
    count as f32
}

/// How far sideways a car goes, in radians: to the right (+).
pub fn slides(car: &Car) -> f32 {
    let ahead = facing(car.yaw());
    let go = car.velocity();
    if go.length() < 2.0 {
        return 0.0;
    }
    atan2(go.dot(right_of(ahead)), go.dot(ahead).abs())
}

/// Which way the eyes look.
pub fn looks(shot: &Shot) -> f32 {
    atan2(-shot.ahead.x, -shot.ahead.z)
}

/// Where the middle of the car is in the picture from side to side, over
/// half of it, with ninety degrees of view.
pub fn on_screen(moment: &Moment) -> f32 {
    let Shot {
        eyes, ahead, up, ..
    } = moment.shot;
    let right = ahead.cross(up).normalize_or(Vec3::X);
    let body = to_world(moment.car.at(), moment.car.height() + TALL / 2.0) - eyes;
    body.dot(right) / body.dot(ahead).max(WIDE / 2.0) / moment.shot.wide
}

fn jerks(film: &[Moment]) -> f32 {
    let turns: Vec<f32> = film
        .windows(2)
        .map(|two| wrap_angle(looks(&two[1].shot) - looks(&two[0].shot)) / DT)
        .collect();
    let mut changes: Vec<f32> = turns
        .windows(2)
        .map(|two| (two[1] - two[0]).abs() / DT)
        .collect();
    changes.sort_by(f32::total_cmp);
    let at = changes.len() * 99 / 100;
    changes.get(at).copied().unwrap_or_default()
}

/// What hands do in a manoeuvre that is the same for everybody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trick {
    /// A key touched for a tenth of a second.
    Touch,
    /// A key held for a second and a half, and let go.
    Hold,
    /// From side to side.
    Slalom,
    /// The hand brake for a moment in a bend, then the gas, and keys against
    /// the slide.
    Slide,
    /// The hand brake until it has turned round.
    Round,
    /// All the gas, then the brake.
    Stop,
    /// Backwards for five seconds, and ahead again.
    Back,
}

impl Trick {
    /// Every one.
    pub const ALL: [Self; 7] = [
        Self::Touch,
        Self::Hold,
        Self::Slalom,
        Self::Slide,
        Self::Round,
        Self::Stop,
        Self::Back,
    ];

    /// What hands and feet do, so many seconds after it began; `None` when it
    /// is over.
    pub fn pedals(self, time: f32, car: &Car) -> Option<Pedals> {
        let keys = |steer: f32, foot: f32, hand_brake: bool| {
            Some(Pedals {
                steer: Axis::clamped(steer),
                by: By::Keys,
                hand_brake,
                ..Pedals::foot(foot)
            })
        };
        match self {
            Self::Touch => match time {
                ..0.1 => keys(1.0, 0.0, false),
                ..2.0 => keys(0.0, 0.0, false),
                _ => None,
            },
            Self::Hold => match time {
                ..1.5 => keys(1.0, 0.0, false),
                ..3.0 => keys(0.0, 0.0, false),
                _ => None,
            },
            Self::Slalom => {
                let side = if ((time / 0.9) as u32).is_multiple_of(2) {
                    1.0
                } else {
                    -1.0
                };
                (time < 7.2).then_some(())?;
                keys(
                    side,
                    0.0_f32.max(f32::from(u8::from(time % 1.0 < 0.5))),
                    false,
                )
            }
            Self::Slide => {
                // Keys against the slide when it is too wide, into the bend
                // when it is ending.
                let wide = -slides(car).to_degrees();
                let steer = match wide {
                    ..34.0 => 1.0,
                    ..44.0 => 0.0,
                    _ => -1.0,
                };
                match time {
                    ..0.7 => keys(1.0, 0.0, true),
                    ..3.7 => keys(steer, 1.0, false),
                    ..5.5 => keys(0.0, 1.0, false),
                    _ => None,
                }
            }
            Self::Round => match time {
                ..1.6 => keys(1.0, 0.0, true),
                ..4.0 => keys(0.0, 1.0, false),
                _ => None,
            },
            Self::Stop => match time {
                ..4.0 => keys(0.0, -1.0, false),
                _ => None,
            },
            Self::Back => match time {
                ..5.0 => keys(if time > 2.0 { 1.0 } else { 0.0 }, -1.0, false),
                ..9.0 => keys(0.0, 1.0, false),
                _ => None,
            },
        }
    }

    /// Does it on an open ground, from a speed.
    pub fn film(self, world: &World, tuning: &Tuning, kmh: f32) -> Vec<Moment> {
        let mut car = Car::parked(world, Vec2::new(0.0, -1700.0), 0.0);
        car.fit(*tuning);
        let mut around = Around::default();
        while self != Self::Back && car.speed() < kmh / 3.6 {
            car.step(world, &mut around, &Pedals::foot(1.0), &mut Vec::new());
        }
        film(world, car, 20 * TICK_RATE, |step, car| {
            self.pedals(step as f32 * DT, car)
        })
    }
}

#[cfg(test)]
mod tests;
