//! What the page is told after every frame: where the eyes are, what is in
//! the hands or under the seat, what has just happened. The same names are
//! in `lite/pagina/src/game/core.ts`.

use game_app::chase::Shot;
use game_app::seen::Seen;
use game_app::session::{Event, Session, Struck};
use game_domain::body::{Gait, Stirred};
use game_domain::car::{Bump, Car, Pose, Wheel};
use game_domain::drive::{Drive, DriveEvent};
use game_domain::math::to_world;
use game_domain::matter::Matter;
use game_domain::range::{Phase, Range, RangeEvent, Score};
use game_domain::target::Part;
use game_domain::weapon::{Doing, Gun, Report};
use glam::Vec3;
use serde::Serialize;

/// A tyre that slides more than this smokes.
const SMOKES_FROM: f32 = 0.3;

/// The eyes.
#[derive(Debug, Clone, Serialize)]
pub struct Eyes {
    /// Where, in the world.
    pub at: [f32; 3],
    /// Which way, kicks included: 0 is north, growing towards west.
    pub yaw: f32,
    /// Up or down.
    pub pitch: f32,
    /// How near the sights are, from 0 to 1.
    pub aim: f32,
}

/// From where a car is seen.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Sight {
    /// Where the eyes are, in the world.
    pub at: [f32; 3],
    /// Where they look.
    pub ahead: [f32; 3],
    /// What is up for them.
    pub up: [f32; 3],
    /// How many times as wide as usual they see.
    pub wide: f32,
}

impl From<Shot> for Sight {
    fn from(shot: Shot) -> Self {
        Self {
            at: shot.eyes.to_array(),
            ahead: shot.ahead.to_array(),
            up: shot.up.to_array(),
            wide: shot.wide,
        }
    }
}

/// Who plays, on foot.
#[derive(Debug, Clone, Serialize)]
pub struct Me {
    /// Metres per second.
    pub speed: f32,
    /// Metres since the last footstep.
    pub stride: f32,
    /// Running flat out.
    pub sprinting: bool,
    /// Flying through everything.
    pub flying: bool,
}

/// What is in the hands.
#[derive(Debug, Clone, Serialize)]
pub struct InHand {
    /// Its name.
    pub gun: &'static str,
    /// Rounds left.
    pub rounds: u16,
    /// Rounds in a whole magazine.
    pub magazine: u16,
    /// How far the change of the magazine is, from 0 to 1, if it is going on.
    pub reloading: Option<f32>,
    /// Half angle of the cone the next shot falls in.
    pub spread: f32,
}

/// The car.
#[derive(Debug, Clone, Serialize)]
pub struct Ride {
    /// The bottom of its middle, in the world.
    pub at: [f32; 3],
    /// How it is turned: a quaternion, x y z w.
    pub turn: [f32; 4],
    /// Which way it looks.
    pub yaw: f32,
    /// How far the front wheels are turned to the right.
    pub steer: f32,
    /// How far each wheel has turned, and how much higher than at rest it is.
    pub wheels: [[f32; 2]; 4],
    /// Metres per second, negative backwards.
    pub speed: f32,
    /// The gear from 1; 0 in reverse.
    pub gear: usize,
    /// The tyres that smoke, if any.
    pub smoke: Vec<Smoke>,
    /// The brakes let go and take again: a hand on a pad feels it.
    pub pulsing: bool,
    /// It lies on a side or on its roof.
    pub over: bool,
    /// The stop lights.
    pub braking: bool,
    /// Kilometres driven.
    pub driven: f32,
}

/// A tyre that slides or spins, and what it raises.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Smoke {
    /// Which wheel.
    pub wheel: usize,
    /// How much, up to 1.
    pub much: f32,
    /// Earth or gravel, and not burnt rubber.
    pub dust: bool,
}

/// The range.
#[derive(Debug, Clone, Serialize)]
pub struct Targets {
    /// `practice`, `countdown`, `running` or `over`.
    pub phase: &'static str,
    /// Seconds left of it.
    pub left: f32,
    /// How it goes, or went.
    pub points: u32,
    /// Targets down.
    pub downed: u32,
    /// Shots that hit, in hundredths.
    pub accuracy: Option<u32>,
    /// Each target: its foot in the world, its yaw, how far up it is.
    pub targets: Vec<[f32; 5]>,
}

/// Something that has just happened.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "what", rename_all = "snake_case")]
pub enum Happened {
    /// A foot came down.
    Step {
        /// On what.
        on: &'static str,
    },
    /// Down from a jump.
    Landed {
        /// On what.
        on: &'static str,
    },
    /// A shot.
    Shot {
        /// Where from.
        from: [f32; 3],
        /// Where it ended, if anywhere.
        to: Option<[f32; 3]>,
        /// The normal of what it met, if it is of the city.
        normal: Option<[f32; 3]>,
        /// What it met: a matter, `target`, or nothing.
        on: Option<&'static str>,
    },
    /// The trigger was pulled on nothing.
    Empty,
    /// The magazine is out.
    Reload,
    /// Another gun is in the hands.
    Taken,
    /// A target was hit.
    Target {
        /// In the head.
        head: bool,
        /// And is down.
        down: bool,
    },
    /// The countdown, or the clock, started.
    Started {
        /// The clock.
        running: bool,
    },
    /// The run is over.
    Ended {
        /// The points.
        points: u32,
    },
    /// The car hit something.
    Bump {
        /// How fast, in metres per second.
        speed: f32,
        /// A wall, and not the ground.
        wall: bool,
    },
    /// The car is in the river.
    Splash,
    /// The car is back on the road.
    Back,
    /// It lay there, and is back on its wheels.
    Upright,
}

/// Everything the page is told.
#[derive(Debug, Clone, Serialize)]
pub struct Shown<'a> {
    /// Steps since the beginning of the game.
    pub now: u64,
    /// The eyes.
    pub eyes: Eyes,
    /// On foot.
    pub me: Me,
    /// In the hands; nothing in a car.
    pub hand: Option<InHand>,
    /// The car, in a car.
    pub car: Option<Ride>,
    /// From where it is seen.
    pub sight: Option<Sight>,
    /// The range, at the range.
    pub range: Option<Targets>,
    /// The street, or the nearest place.
    pub place: Option<&'a str>,
    /// What happened since the last time.
    pub happened: Vec<Happened>,
}

/// The matters by a name, for the sounds of the page.
fn name_of(matter: Matter) -> &'static str {
    match matter {
        Matter::Asphalt | Matter::Paving | Matter::Stone | Matter::Marble => "stone",
        Matter::Plaster | Matter::Brick | Matter::Terracotta => "wall",
        Matter::Glass => "glass",
        Matter::Wood => "wood",
        Matter::Iron | Matter::Bronze => "iron",
        Matter::Gravel | Matter::Earth | Matter::Foliage => "earth",
        Matter::Water => "water",
        Matter::Other => "other",
    }
}

/// An event, if the page has something to do with it.
pub fn happened(event: &Event) -> Option<Happened> {
    Some(match event {
        Event::Body(_, Stirred::Step(on)) => Happened::Step { on: name_of(*on) },
        Event::Body(_, Stirred::Landed(on, _)) => Happened::Landed { on: name_of(*on) },
        Event::Shot { ray, end, .. } => {
            let (to, normal, on) = match end {
                Some(Struck::City(hit)) => (
                    Some(hit.point),
                    Some(hit.normal.to_array()),
                    Some(name_of(hit.matter)),
                ),
                Some(Struck::Target(at)) => (Some(*at), None, Some("target")),
                Some(Struck::Fighter { at, .. }) => (Some(*at), None, Some("somebody")),
                None => (None, None, None),
            };
            Happened::Shot {
                from: ray.from().to_array(),
                to: to.map(|at| at.to_array()),
                normal,
                on,
            }
        }
        Event::Gun(_, Report::Empty) => Happened::Empty,
        Event::Gun(_, Report::ReloadStarted) => Happened::Reload,
        Event::Gun(_, Report::Taken(_)) => Happened::Taken,
        Event::Range(RangeEvent::TargetHit { part, down, .. }) => Happened::Target {
            head: *part == Part::Head,
            down: *down,
        },
        Event::Range(RangeEvent::CountdownStarted) => Happened::Started { running: false },
        Event::Range(RangeEvent::Started) => Happened::Started { running: true },
        Event::Range(RangeEvent::Ended(score)) => Happened::Ended {
            points: score.points,
        },
        Event::Drive(DriveEvent::Bump(Bump::Wall(speed))) => Happened::Bump {
            speed: *speed,
            wall: true,
        },
        Event::Drive(DriveEvent::Bump(Bump::Ground(speed))) => Happened::Bump {
            speed: *speed,
            wall: false,
        },
        Event::Drive(DriveEvent::Splash) => Happened::Splash,
        Event::Drive(DriveEvent::Back) => Happened::Back,
        Event::Drive(DriveEvent::Upright) => Happened::Upright,
        Event::Body(..) | Event::Gun(..) | Event::Match(_) => return None,
    })
}

/// The tyres that slide so much that one sees it.
fn smoke(car: &Car) -> Vec<Smoke> {
    let one = |(wheel, of): (usize, &Wheel)| {
        let matter = of.matter().filter(|matter| *matter != Matter::Water)?;
        let much = of.slips();
        (much >= SMOKES_FROM).then_some(Smoke {
            wheel,
            much,
            dust: matches!(matter, Matter::Earth | Matter::Gravel | Matter::Foliage),
        })
    };
    car.wheels().iter().enumerate().filter_map(one).collect()
}

fn ride(drive: &Drive, pose: &Pose) -> Ride {
    let car = drive.car();
    Ride {
        at: to_world(pose.at, pose.height).to_array(),
        turn: pose.turn.xyzw(),
        yaw: pose.yaw,
        steer: pose.steer,
        wheels: pose.wheels.map(|wheel| [wheel.turn, wheel.pressed]),
        speed: car.speed(),
        gear: if car.is_reversing() { 0 } else { car.gear().0 },
        smoke: smoke(car),
        pulsing: car.is_pulsing(),
        over: car.is_over(),
        braking: car.is_braking(),
        driven: drive.driven() / 1000.0,
    }
}

fn targets(range: &Range, now: u64) -> Targets {
    let (phase, left, score) = match range.phase() {
        Phase::Practice => ("practice", 0.0, Score::default()),
        Phase::Countdown(left) => ("countdown", left.seconds(), Score::default()),
        Phase::Running(left, score) => ("running", left.seconds(), score),
        Phase::Over(score) => ("over", 0.0, score),
    };
    let targets = range.targets().iter().map(|target| {
        let foot = to_world(target.post.foot(now), target.post.base);
        [foot.x, foot.y, foot.z, target.post.yaw, target.raised()]
    });
    Targets {
        phase,
        left,
        points: score.points,
        downed: score.downed,
        accuracy: score.accuracy(),
        targets: targets.collect(),
    }
}

fn in_hand(session: &Session) -> InHand {
    let arms = session.arms();
    let spec = arms.held().spec();
    InHand {
        gun: match arms.held() {
            Gun::Corso => "corso",
            Gun::Pigna => "pigna",
        },
        rounds: arms.rounds(),
        magazine: spec.magazine,
        reloading: match arms.doing() {
            Doing::Reloading(left) => Some(1.0 - left.seconds() / spec.reload.seconds()),
            Doing::Ready | Doing::Cycling(_) | Doing::Raising(_) => None,
        },
        spread: session.spread(),
    }
}

/// What there is to see this part of the way from a step to the next.
pub fn shown<'a>(
    session: &'a Session,
    seen: &Seen,
    part: f32,
    shot: Option<Shot>,
    happened: Vec<Happened>,
) -> Shown<'a> {
    let eyes = seen.between(part);
    let body = session.body();
    let drive = session.drive();
    Shown {
        now: session.now(),
        eyes: Eyes {
            at: Vec3::to_array(&eyes.at),
            yaw: body.yaw() + eyes.recoil.x,
            pitch: body.pitch() + eyes.recoil.y,
            aim: eyes.aim,
        },
        me: Me {
            speed: body.speed(),
            stride: body.stride(),
            sprinting: body.gait() == Gait::Sprinting,
            flying: body.is_ghost(),
        },
        hand: drive.is_none().then(|| in_hand(session)),
        car: drive.and_then(|drive| Some(ride(drive, &seen.car(part)?))),
        sight: shot.map(Sight::from),
        range: session.range().map(|range| targets(range, session.now())),
        place: drive
            .and_then(|drive| drive.street(session.world()))
            .or_else(|| session.nearest_place()),
        happened,
    }
}
