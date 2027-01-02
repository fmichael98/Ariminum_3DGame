//! The eyes of who drives, filmed: a car really driven, a frame after the
//! other at several paces, and what is measured of every picture.

use game_domain::around::Around;
use game_domain::car::{Pedals, WIDE};
use game_domain::fixtures;
use game_domain::matter::Matter;
use game_domain::solid::{Block, Solid};
use game_domain::units::{Axis, DT};

use super::*;
use crate::parallel;

/// The vertical field of view with ninety degrees from side to side, 16:9.
const LENS: f32 = 1.02;
const SHAPE: f32 = 16.0 / 9.0;
const KMH: f32 = 1.0 / 3.6;

/// How long frames last.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Frames {
    Even(f32),
    /// Sixty a second, and now and then one of a tenth of a second.
    Uneven,
}

impl Frames {
    const ALL: [Self; 4] = [
        Self::Even(30.0),
        Self::Even(60.0),
        Self::Even(144.0),
        Self::Uneven,
    ];

    fn last(self, frame: usize) -> f32 {
        match self {
            Self::Even(many) => 1.0 / many,
            Self::Uneven if frame % 23 == 11 => 0.1,
            Self::Uneven => 1.0 / 60.0,
        }
    }
}

/// A picture, measured.
#[derive(Debug, Clone, Copy)]
struct Frame {
    time: f32,
    lasts: f32,
    shot: Shot,
    /// The middle of the body of the car on the screen, from −1 to 1: right
    /// and up.
    at: Vec2,
    /// The box around it: its left and bottom, its right and top.
    low: Vec2,
    high: Vec2,
    /// The eyes, from the middle of the body.
    off: Vec3,
    /// Which way they look.
    yaw: f32,
    car_yaw: f32,
    /// Whether something stands between the car and the eyes.
    hidden: bool,
    /// How high the eyes are over the ground.
    over: f32,
}

impl Frame {
    /// The part of the width of the screen the car takes.
    fn size(&self) -> f32 {
        (self.high.x - self.low.x) / 2.0
    }

    /// The middle of what is seen of it, from side to side.
    fn aside(&self) -> f32 {
        f32::midpoint(self.low.x, self.high.x)
    }

    fn lag(&self) -> f32 {
        wrap_angle(self.yaw - self.car_yaw)
    }
}

fn on_screen(shot: &Shot, point: Vec3) -> Vec2 {
    let ahead = shot.ahead.normalize_or(Vec3::NEG_Z);
    let right = ahead.cross(shot.up).normalize_or(Vec3::X);
    let up = right.cross(ahead);
    let from = point - shot.eyes;
    let deep = from.dot(ahead).max(0.05);
    let (sin, cos) = sin_cos(LENS * shot.wide / 2.0);
    let tall = sin / cos;
    Vec2::new(
        from.dot(right) / (deep * tall * SHAPE),
        from.dot(up) / (deep * tall),
    )
}

/// What hands and feet do at a moment.
#[derive(Debug, Clone, Copy, Default)]
struct Do {
    pedals: Pedals,
    hands: Hands,
}

type See<'a> = &'a mut dyn FnMut(&World, &Car, &Pose, &Hands, f32) -> Shot;

/// Drives, and films it with some eyes.
fn film(
    world: &World,
    mut car: Car,
    frames: Frames,
    seconds: f32,
    see: See<'_>,
    act: impl Fn(f32, &Car) -> Do,
) -> Vec<Frame> {
    let (mut before, mut around) = (car.clone(), Around::default());
    let (mut time, mut owed, mut film) = (0.0, 0.0, Vec::new());
    while time < seconds {
        let lasts = frames.last(film.len());
        (time, owed) = (time + lasts, owed + lasts);
        let doing = act(time, &car);
        while owed >= DT {
            before = car.clone();
            car.step(world, &mut around, &doing.pedals, &mut Vec::new());
            owed -= DT;
        }
        let pose = before.towards(&car, owed / DT);
        let mut hands = doing.hands;
        hands.mouse *= lasts;
        let shot = see(world, &car, &pose, &hands, lasts);
        film.push(measured(world, shot, &pose, time, lasts));
    }
    film
}

fn measured(world: &World, shot: Shot, pose: &Pose, time: f32, lasts: f32) -> Frame {
    let foot = to_world(pose.at, pose.height);
    let body = foot
        + pose
            .turn
            .out(Vec3::new(0.0, TALL * 0.5, (TAIL - NOSE) / 2.0));
    let corners = [-0.5, 0.5].into_iter().flat_map(|x| {
        [0.25, TALL]
            .into_iter()
            .flat_map(move |y| [-NOSE, TAIL].map(|z| Vec3::new(x * WIDE, y, z)))
    });
    let corners = corners.map(|corner| on_screen(&shot, foot + pose.turn.out(corner)));
    let (low, high) = corners.fold((Vec2::MAX, Vec2::MIN), |(low, high), at| {
        (low.min(at), high.max(at))
    });
    let roof = foot + pose.turn.up() * (TALL + 0.1);
    let sees = clear_line(world, roof, shot.eyes - roof, 0.0);
    let ground = world.walkable().terrain().height_at(to_plan(shot.eyes));
    Frame {
        time,
        lasts,
        shot,
        at: on_screen(&shot, body),
        low,
        high,
        off: shot.eyes - body,
        yaw: atan2(-shot.ahead.x, -shot.ahead.z),
        car_yaw: pose.yaw,
        hidden: sees < 0.99,
        over: shot.eyes.y - ground,
    }
}

/// What is wrong in a film, in numbers.
#[derive(Debug, Clone, Copy, Default)]
struct Faults {
    /// How far from the middle the car gets, and is at the end.
    aside: f32,
    at_last: f32,
    /// The narrowest and the widest it is, over the screen.
    least: f32,
    most: f32,
    /// How near the bottom of the screen its lowest part gets: 1 is out.
    down: f32,
    /// The fastest the eyes turn, in radians per second, and go to and fro
    /// from the car, in metres per second.
    turns: f32,
    runs: f32,
    /// How much the pace of the turning changes from a frame to the next.
    jerks: f32,
    /// How many times a second they change their mind, by more than a
    /// little.
    shakes: f32,
    /// How fast the field of view changes, per second.
    breathes: f32,
    /// The part of the frames with something in between.
    hidden: f32,
    /// The least over the ground.
    over: f32,
    /// How far behind the car they lag at the most, and at the end.
    lags: f32,
    behind: f32,
}

fn faults(film: &[Frame]) -> Faults {
    let most = |of: &dyn Fn(&Frame) -> f32| film.iter().map(of).fold(f32::MIN, f32::max);
    let pairs = || film.windows(2).map(|two| (two[0], two[1]));
    let rate = |(a, b): (Frame, Frame)| wrap_angle(b.yaw - a.yaw) / b.lasts;
    let rates: Vec<f32> = pairs().map(rate).collect();
    let far: Vec<f32> = film.iter().map(|frame| frame.off.length()).collect();
    let mut turned = 0;
    for three in far.windows(3) {
        let (one, other) = (three[1] - three[0], three[2] - three[1]);
        turned += usize::from(one * other < 0.0 && one.abs().min(other.abs()) > 0.004);
    }
    let last = film.last().expect("a film");
    Faults {
        aside: most(&|frame| frame.aside().abs()),
        at_last: last.aside().abs(),
        least: -most(&|frame| -frame.size()),
        most: most(&Frame::size),
        down: most(&|frame| -frame.low.y),
        turns: rates.iter().copied().map(f32::abs).fold(0.0, f32::max),
        runs: pairs()
            .map(|(a, b)| (b.off.length() - a.off.length()).abs() / b.lasts)
            .fold(0.0, f32::max),
        jerks: rates
            .windows(2)
            .map(|two| (two[1] - two[0]).abs())
            .fold(0.0, f32::max),
        shakes: turned as f32 / last.time,
        breathes: pairs()
            .map(|(a, b)| (b.shot.wide - a.shot.wide).abs() / b.lasts)
            .fold(0.0, f32::max),
        hidden: film.iter().filter(|frame| frame.hidden).count() as f32 / film.len() as f32,
        over: -most(&|frame| -frame.over),
        lags: most(&|frame| frame.lag().abs()),
        behind: last.lag().abs(),
    }
}

fn foot(asked: f32, steer: f32) -> Do {
    Do {
        pedals: Pedals {
            steer: Axis::clamped(steer),
            ..Pedals::foot(asked)
        },
        ..Do::default()
    }
}

fn to_speed(car: &Car, kmh: f32, steer: f32) -> Do {
    let gas = if car.speed() < kmh * KMH { 0.8 } else { 0.1 };
    foot(gas, steer)
}

/// Keeps to the middle of a street that runs north, more or less.
fn along(car: &Car, kmh: f32, aside: f32) -> Do {
    let off = (car.at().x - aside) * 0.12 + wrap_angle(-car.yaw()) * 1.2;
    to_speed(car, kmh, -off)
}

/// Ground with walls and poles on it: pairs of points, how high they begin
/// and end.
fn built(walls: &[(Vec2, Vec2, f32, f32)]) -> World {
    let ground = fixtures::plain();
    let (mut corners, mut names) = (Vec::new(), Vec::new());
    for (a, b, low, high) in walls {
        let first = corners.len() as u32;
        corners.extend([
            to_world(*a, *low),
            to_world(*b, *low),
            to_world(*b, *high),
            to_world(*a, *high),
        ]);
        // Seen from both sides.
        for name in [[0, 1, 2], [0, 2, 3], [2, 1, 0], [3, 2, 0]] {
            names.push((name.map(|corner| first + corner), Matter::Plaster));
        }
    }
    let block = Block::new(corners, names).expect("walls");
    World::new(
        ground.walkable().clone(),
        Solid::new(vec![block]),
        Vec::new(),
        Vec2::ZERO,
    )
}

fn pole(at: Vec2, half: f32, high: f32) -> [(Vec2, Vec2, f32, f32); 2] {
    let (x, y) = (Vec2::X * half, Vec2::Y * half);
    [(at - x, at + x, 0.0, high), (at - y, at + y, 0.0, high)]
}

/// A street six metres wide that runs north, its fronts cut by alleys and
/// doorways, with poles along it, a cross street and an arch.
fn street() -> World {
    let mut walls = Vec::new();
    for side in [-3.0_f32, 3.0] {
        let mut south = -40.0;
        while south < 120.0 {
            let (from, to) = (Vec2::new(side, south), Vec2::new(side, south + 9.0));
            walls.push((from, to, 0.0, 9.0));
            let deep = Vec2::X * side.signum() * 5.0;
            walls.push((to, to + deep, 0.0, 9.0));
            let next = Vec2::new(side, south + 11.5);
            walls.push((next, next + deep, 0.0, 9.0));
            south += 11.5;
        }
        for along in [8.0, 21.0, 47.0, 70.0] {
            walls.extend(pole(Vec2::new(side * 0.78, along), 0.07, 5.0));
        }
    }
    for along in [55.0, 58.0] {
        walls.push((Vec2::new(-3.0, along), Vec2::new(3.0, along), 3.4, 9.0));
    }
    built(&walls)
}

fn parked(world: &World, north: f32) -> Car {
    Car::parked(world, Vec2::new(0.0, north), 0.0)
}

type Act = Box<dyn Fn(f32, &Car) -> Do + Sync>;

struct Case {
    name: &'static str,
    world: World,
    from: f32,
    seconds: f32,
    act: Act,
}

#[expect(clippy::too_many_lines, reason = "a list of roads")]
fn cases() -> Vec<Case> {
    let case = |name, world, from, seconds, act: Act| Case {
        name,
        world,
        from,
        seconds,
        act,
    };
    let hand = |asked: f32, steer: f32| {
        let mut doing = foot(asked, steer);
        doing.pedals.hand_brake = true;
        doing
    };
    let burn = move |steer: f32| {
        let mut doing = foot(1.0, steer);
        doing.pedals.brake = Axis::clamped(1.0);
        doing
    };
    vec![
        case(
            "parte frena sosta",
            fixtures::plain(),
            0.0,
            12.0,
            Box::new(|time, _| match time {
                ..5.0 => foot(1.0, 0.0),
                ..8.5 => foot(if time < 7.6 { -1.0 } else { 0.0 }, 0.0),
                _ => foot(0.0, 0.0),
            }),
        ),
        case(
            "slalom a 70",
            fixtures::plain(),
            0.0,
            14.0,
            Box::new(|time, car| {
                let side = if time < 4.0 || time > 12.0 {
                    0.0
                } else if (((time - 4.0) / 1.1) as u32).is_multiple_of(2) {
                    0.5
                } else {
                    -0.5
                };
                to_speed(car, 70.0, side)
            }),
        ),
        case(
            "curva lunga a 60",
            fixtures::plain(),
            0.0,
            14.0,
            Box::new(|time, car| {
                to_speed(
                    car,
                    60.0,
                    if time < 4.0 || time > 11.0 { 0.0 } else { 0.35 },
                )
            }),
        ),
        case(
            "inversione",
            fixtures::plain(),
            0.0,
            9.0,
            Box::new(move |time, _| match time {
                ..3.0 => foot(1.0, 0.0),
                ..4.3 => hand(0.0, 1.0),
                _ => foot(1.0, 0.0),
            }),
        ),
        case(
            "derapata",
            fixtures::plain(),
            0.0,
            10.0,
            Box::new(move |time, _| match time {
                ..3.0 => foot(1.0, 0.0),
                ..3.5 => hand(0.3, 1.0),
                ..6.5 => foot(1.0, 0.5),
                _ => foot(0.5, 0.0),
            }),
        ),
        case(
            "testacoda",
            fixtures::plain(),
            0.0,
            10.0,
            Box::new(move |time, _| match time {
                ..4.0 => foot(1.0, 0.0),
                ..7.5 => hand(0.0, 1.0),
                _ => foot(0.6, 0.0),
            }),
        ),
        case(
            "sgommata destra",
            fixtures::plain(),
            0.0,
            11.0,
            Box::new(move |time, _| match time {
                ..1.0 => foot(0.0, 0.0),
                ..8.0 => burn(1.0),
                _ => foot(0.7, 0.0),
            }),
        ),
        case(
            "sgommata sinistra",
            fixtures::plain(),
            0.0,
            11.0,
            Box::new(move |time, _| match time {
                ..1.0 => foot(0.0, 0.0),
                ..8.0 => burn(-1.0),
                _ => foot(0.7, 0.0),
            }),
        ),
        case(
            "retro breve",
            fixtures::plain(),
            0.0,
            6.0,
            Box::new(|time, _| {
                foot(
                    if (1.0..2.0).contains(&time) {
                        -1.0
                    } else {
                        0.0
                    },
                    0.3,
                )
            }),
        ),
        case(
            "retro lunga",
            fixtures::plain(),
            0.0,
            10.0,
            Box::new(|time, _| {
                foot(
                    if (1.0..5.0).contains(&time) {
                        -0.7
                    } else if time > 6.5 {
                        0.8
                    } else {
                        0.0
                    },
                    0.0,
                )
            }),
        ),
        case(
            "avanti e indietro",
            fixtures::plain(),
            0.0,
            14.0,
            Box::new(|time, _| {
                let back = (time / 1.3) as u32 % 2 == 1;
                foot(if back { -0.8 } else { 0.7 }, if back { -1.0 } else { 1.0 })
            }),
        ),
        case(
            "contro un muro",
            fixtures::world(),
            0.0,
            8.0,
            Box::new(|time, _| foot(if time < 5.0 { 1.0 } else { -0.6 }, 0.0)),
        ),
        case(
            "strada stretta",
            street(),
            -25.0,
            13.0,
            Box::new(|time, car| along(car, 40.0, (time * 0.9).sin())),
        ),
        case(
            "girando per i vicoli",
            street(),
            2.0,
            12.0,
            Box::new(|time, car| {
                let mut doing = along(car, 12.0, 0.0);
                doing.hands.stick = Vec2::X * if time > 2.0 { 0.55 } else { 0.0 };
                doing
            }),
        ),
        case(
            "marciapiede",
            fixtures::kerb(0.0, 0.18),
            -60.0,
            10.0,
            Box::new(|_, car| to_speed(car, 45.0, 0.0)),
        ),
        case(
            "dossi",
            fixtures::road(|at| (at.y * 0.35).sin() * 0.22),
            -150.0,
            14.0,
            Box::new(|_, car| to_speed(car, 60.0, 0.0)),
        ),
        case(
            "salita e discesa",
            fixtures::road(|at| ((at.y * 0.04).sin()) * 6.0),
            -150.0,
            16.0,
            Box::new(|_, car| to_speed(car, 70.0, 0.0)),
        ),
        case(
            "salto",
            fixtures::road(|at| {
                if (0.0..=10.0).contains(&at.y) {
                    at.y * 0.15
                } else {
                    0.0
                }
            }),
            -100.0,
            11.0,
            Box::new(|_, car| to_speed(car, 80.0, 0.0)),
        ),
        case(
            "ribaltamento",
            fixtures::road(|at| {
                if at.x > 0.0 && (0.0..=12.0).contains(&at.y) {
                    at.y * 0.2
                } else {
                    0.0
                }
            }),
            -100.0,
            13.0,
            Box::new(|time, car| {
                if time < 6.0 && car.at().y < 0.0 {
                    to_speed(car, 75.0, 0.0)
                } else {
                    foot(0.0, 0.0)
                }
            }),
        ),
    ]
}

/// Films a road with the eyes there are.
fn filmed(case: &Case, frames: Frames) -> Vec<Frame> {
    let mut eyes = Chase::default();
    let mut see = |world: &World, car: &Car, pose: &Pose, hands: &Hands, seconds: f32| {
        eyes.step(world, car, pose, hands, seconds)
    };
    let car = parked(&case.world, case.from);
    film(&case.world, car, frames, case.seconds, &mut see, &case.act)
}

/// What is accepted, on every road and however long the frames are.
#[test]
fn on_every_road_the_picture_is_steady_and_the_car_is_in_it() {
    parallel::each(&cases(), |case| {
        let name = case.name;
        let (turns_by_hand, burns) = (name.contains("vicoli"), name.contains("sgommata"));
        let rolls = name == "ribaltamento";
        for frames in Frames::ALL {
            let film = filmed(case, frames);
            let f = faults(&film);
            let tell = || format!("{name}, {frames:?}: {f:?}");
            assert!(film.iter().all(|one| one.shot.eyes.is_finite()), "{name}");
            // Never through a wall nor under the ground; no wide and narrow.
            assert!(f.hidden < 0.005 && f.over > 1.2, "{}", tell());
            assert!(f.breathes < 0.06 && f.shakes < 1.0, "{}", tell());
            // It turns no faster than one can look, and never at once.
            assert!(f.turns < 3.7, "{}", tell());
            if let Frames::Even(many) = frames {
                let blow = name == "contro un muro";
                assert!(f.jerks * many < 35.0 || blow, "{}", tell());
            }
            // A blow is felt: the eyes go on for a moment.
            let runs = match name {
                "girando per i vicoli" => 12.0,
                "contro un muro" => 6.0,
                _ if burns => 4.5,
                _ => 3.0,
            };
            assert!(f.runs < runs, "{}", tell());
            if turns_by_hand {
                continue;
            }
            // All of the car is in the picture, and near the middle of it.
            // Lying on its side at the end, it is as it fell.
            let at_last = if rolls { 0.25 } else { 0.16 };
            assert!(f.aside < 0.25 && f.at_last < at_last, "{}", tell());
            assert!(f.least > 0.12 && f.most < 0.5, "{}", tell());
            assert!(f.down < if rolls { 1.25 } else { 1.0 }, "{}", tell());
        }
    });
}

fn road(name: &str) -> Case {
    let found = cases().into_iter().find(|case| case.name == name);
    found.expect("a road")
}

#[test]
fn standing_and_straight_ahead_the_car_is_in_the_middle_and_large_enough() {
    let film = filmed(&road("parte frena sosta"), Frames::Even(60.0));
    for frame in &film {
        assert!(frame.aside().abs() < 0.005 && frame.at.x.abs() < 0.005);
        assert!((0.20..0.275).contains(&frame.size()), "{}", frame.size());
        // Its middle under that of the picture, its wheels well in it.
        assert!((-0.45..-0.15).contains(&frame.at.y), "{}", frame.at.y);
        assert!(frame.low.y > -0.93, "{}", frame.low.y);
    }
    // In a bend it is a little aside, and after it is not.
    for name in ["slalom a 70", "curva lunga a 60"] {
        let film = filmed(&road(name), Frames::Even(60.0));
        let f = faults(&film);
        assert!(f.aside < 0.06 && f.at_last < 0.005, "{name}: {f:?}");
        assert!(f.lags < 0.35 && f.behind < 0.01, "{name}: {f:?}");
    }
}

#[test]
fn on_the_spot_it_is_the_car_that_turns_round_its_front_wheels() {
    for name in ["sgommata destra", "sgommata sinistra"] {
        let film = filmed(&road(name), Frames::Even(60.0));
        let axle = |frame: &Frame| {
            let ahead = Vec3::new(-frame.car_yaw.sin(), 0.0, -frame.car_yaw.cos());
            let body = frame.shot.eyes - frame.off;
            let to_axle = (TAIL - NOSE) / 2.0 + WHEELBASE / 2.0;
            on_screen(&frame.shot, body + ahead * to_axle).x
        };
        let burns: Vec<&Frame> = film
            .iter()
            .filter(|frame| (2.0..7.9).contains(&frame.time))
            .collect();
        let first = burns[0].yaw;
        let turned = film
            .windows(2)
            .map(|two| wrap_angle(two[1].car_yaw - two[0].car_yaw))
            .sum::<f32>();
        assert!(turned.abs() > 4.0 * PI, "{name}: it turned {turned}");
        for frame in burns {
            assert!(wrap_angle(frame.yaw - first).abs() < 0.02, "{name}");
            assert!(axle(frame).abs() < 0.03, "{name}: {}", axle(frame));
        }
        // And driving on they are behind it again.
        assert!(faults(&film).behind < 0.03, "{name}");
    }
}

/// Backwards they stay behind the car: a key looks the other way.
#[test]
fn backwards_the_eyes_stay_where_they_are() {
    for name in ["retro breve", "retro lunga", "avanti e indietro"] {
        let film = filmed(&road(name), Frames::Even(60.0));
        assert!(faults(&film).lags < 0.5, "{name}: {:?}", faults(&film));
    }
    let film = filmed(&road("retro lunga"), Frames::Even(60.0));
    assert!(faults(&film).lags < 0.05, "{:?}", faults(&film));
}

/// How far the eyes are from the car at a moment.
fn far_at(film: &[Frame], time: f32) -> f32 {
    let frame = film.iter().find(|frame| frame.time >= time);
    frame.map_or(0.0, |frame| frame.off.length())
}

#[test]
fn pushed_the_car_goes_ahead_of_the_eyes_and_braked_it_comes_nearer() {
    let film = filmed(&road("parte frena sosta"), Frames::Even(60.0));
    let (still, pushed) = (film[0].off.length(), far_at(&film, 1.2));
    let (fast, braked) = (far_at(&film, 4.9), far_at(&film, 6.0));
    assert!((0.35..1.0).contains(&(pushed - still)), "{still} {pushed}");
    assert!((0.3..1.2).contains(&(fast - braked)), "{fast} {braked}");
    let last = far_at(&film, 11.9);
    assert!((last - still).abs() < 0.03, "{still} {last}");
}

#[test]
fn in_a_bend_one_sees_the_car_turn_before_the_eyes_do() {
    let film = filmed(&road("curva lunga a 60"), Frames::Even(60.0));
    let lags = faults(&film).lags;
    assert!((0.12..0.5).contains(&lags), "{lags}");
    assert!(faults(&film).behind < 0.01);
}

/// The eyes with hands on them, in a car that goes at some speed: how far
/// aside they look at every frame.
fn handled(speed: f32, seconds: f32, hands: impl Fn(f32, usize) -> Hands) -> Vec<f32> {
    let world = fixtures::plain();
    let (mut eyes, mut count) = (Chase::default(), 0);
    let (mut car, mut around) = (parked(&world, 0.0), Around::default());
    while car.speed() < speed * KMH {
        car.step(&world, &mut around, &Pedals::foot(1.0), &mut Vec::new());
    }
    let mut see = |world: &World, car: &Car, pose: &Pose, _: &Hands, seconds: f32| {
        count += 1;
        let hands = hands(count as f32 * seconds, count);
        eyes.step(world, car, pose, &hands, seconds)
    };
    let act = |_: f32, car: &Car| {
        if speed > 0.0 {
            to_speed(car, speed, 0.0)
        } else {
            Do::default()
        }
    };
    film(&world, car, Frames::Even(60.0), seconds, &mut see, act)
        .iter()
        .map(Frame::lag)
        .collect()
}

#[test]
fn what_nobody_touches_does_not_turn_the_eyes() {
    let worn = |_: f32, _: usize| Hands {
        stick: Vec2::new(0.19, 0.04),
        ..Hands::default()
    };
    let shaken = |_: f32, frame: usize| Hands {
        mouse: Vec2::new(
            if frame.is_multiple_of(2) {
                0.006
            } else {
                -0.006
            },
            0.0,
        ),
        ..Hands::default()
    };
    for speed in [0.0, 50.0] {
        for (name, film) in [
            ("a worn stick", handled(speed, 20.0, worn)),
            ("a desk that shakes", handled(speed, 20.0, shaken)),
        ] {
            let far = film.iter().map(|lag| lag.abs()).fold(0.0, f32::max);
            assert!(far < 0.01, "{name} at {speed}: {far}");
        }
    }
    // Let go it does not stay a hand for ever, worn as it may be.
    let film = handled(30.0, 12.0, |time, _| Hands {
        stick: Vec2::X * if time < 1.0 { 1.0 } else { 0.19 },
        ..Hands::default()
    });
    assert!(film[60].abs() > 1.5 && film[film.len() - 1].abs() < 0.03);
}

#[test]
fn moved_by_hand_they_come_back_when_one_drives_and_stay_when_one_stands() {
    let push = |time: f32, _: usize| Hands {
        mouse: Vec2::X * if time < 0.5 { 1.5 / 30.0 } else { 0.0 },
        ..Hands::default()
    };
    for (speed, back) in [(20.0, 5.0), (50.0, 4.0), (130.0, 3.8)] {
        let film = handled(speed, 8.0, push);
        assert!(film[40].abs() > 1.0, "{speed}: {}", film[40]);
        let late = film[(back * 60.0) as usize].abs();
        assert!(late < 0.1, "{speed} km/h: {late} after {back} s");
        // By the shorter way, and not past it.
        assert!(film.iter().all(|lag| *lag < 0.02), "{speed}");
    }
    let still = handled(0.0, 15.0, push);
    assert!((still[still.len() - 1] - still[120]).abs() < 0.01, "parked");
    // Parked, then off: behind in a moment.
    let world = fixtures::plain();
    let mut eyes = Chase::default();
    let mut see = |world: &World, car: &Car, pose: &Pose, hands: &Hands, seconds: f32| {
        eyes.step(world, car, pose, hands, seconds)
    };
    let film = film(
        &world,
        parked(&world, 0.0),
        Frames::Even(60.0),
        9.0,
        &mut see,
        |time, _| {
            let mut doing = foot(if time > 5.0 { 0.5 } else { 0.0 }, 0.0);
            doing.hands.mouse = Vec2::X * if time < 0.5 { 4.0 } else { 0.0 };
            doing
        },
    );
    let lag = |time: f32| film[(time * 60.0) as usize].lag().abs();
    assert!(
        lag(4.9) > 1.5 && lag(7.5) < 0.12,
        "{} {}",
        lag(4.9),
        lag(7.5)
    );
}

#[test]
fn all_the_way_round_by_hand_they_go_back_by_the_shorter_way() {
    let film = handled(50.0, 9.0, |time, _| Hands {
        stick: Vec2::X * if time < 1.65 { 1.0 } else { 0.0 },
        ..Hands::default()
    });
    let pairs = film.windows(2).skip(140);
    let gone: f32 = pairs.map(|two| wrap_angle(two[1] - two[0]).abs()).sum();
    assert!(gone < PI, "{gone} rad to go back");
    assert!(film[film.len() - 1].abs() < 0.03);
}

#[test]
fn a_look_behind_is_at_once_and_let_go_it_is_as_before() {
    let world = fixtures::plain();
    let (car, mut eyes) = (parked(&world, 0.0), Chase::default());
    let pose = car.towards(&car, 0.0);
    let mut see = |behind: bool, mouse: f32| {
        let hands = Hands {
            behind,
            mouse: Vec2::X * mouse,
            ..Hands::default()
        };
        eyes.step(&world, &car, &pose, &hands, 1.0 / 60.0)
    };
    let (ahead, back) = (see(false, 0.0), see(true, 0.0));
    assert!(ahead.eyes.z > 3.0 && ahead.ahead.z < -0.9);
    assert!(back.eyes.z < -3.0 && back.ahead.z > 0.9);
    assert!(see(false, 0.0).eyes.distance(ahead.eyes) < 1e-3);
    // Seen from somewhere else one looks ahead, wherever one looked before.
    let mut eyes = Chase::default();
    let hands = Hands {
        mouse: Vec2::X,
        ..Hands::default()
    };
    eyes.step(&world, &car, &pose, &hands, 0.5);
    for view in View::ALL {
        eyes.look_from(view);
        let shot = eyes.step(&world, &car, &pose, &Hands::default(), 1.0 / 60.0);
        assert!(shot.ahead.z < -0.9 && shot.ahead.x.abs() < 1e-3, "{view:?}");
        // While the game waits nothing moves.
        let again = eyes.step(&world, &car, &pose, &Hands::default(), 0.0);
        assert!(shot.eyes.distance(again.eyes) < 1e-4, "{view:?}");
    }
}

#[test]
fn put_back_on_the_road_they_are_there_at_once() {
    let world = fixtures::plain();
    let (car, mut eyes) = (parked(&world, 0.0), Chase::default());
    let other = Car::parked(&world, Vec2::new(60.0, 10.0), 2.5);
    for car in [&car, &other] {
        let pose = car.towards(car, 0.0);
        let shot = eyes.step(&world, car, &pose, &Hands::default(), 1.0 / 60.0);
        let yaw = atan2(-shot.ahead.x, -shot.ahead.z);
        assert!(wrap_angle(yaw - car.yaw()).abs() < 1e-3);
        assert!(to_plan(shot.eyes).distance(car.at()) < 8.0);
    }
}

#[test]
fn the_road_is_seen_over_the_roof() {
    // How high over the ground one sees, this far ahead of the middle of the
    // car, looking at the ground `there` metres ahead.
    let sight = |eyes: Vec3, there: f32, ahead: f32| eyes.y * (there - ahead) / (there + eyes.z);
    for view in [View::Behind, View::Far] {
        let perch = view.perch(&Tuning::default()).expect("behind");
        for pace in [0.0, 15.0, 40.0] {
            let (eyes, there) = perch.seat(Vec3::ZERO, 0.0, 0.0, pace, 1.0);
            assert!(eyes.y > TALL + 1.0 && eyes.z > NOSE, "{eyes}");
            // The windscreen begins under the front of the roof.
            assert!(sight(eyes, 11.0, 0.6) > TALL, "{view:?} at {pace}");
            assert!(there.y < eyes.y - 1.0, "it looks down");
        }
    }
}

#[test]
fn a_pole_passes_and_a_wall_does_not() {
    let eyes = |walls: &[(Vec2, Vec2, f32, f32)]| {
        let world = built(walls);
        let car = parked(&world, 0.0);
        let pose = car.towards(&car, 0.0);
        let mut eyes = Chase::default();
        eyes.step(&world, &car, &pose, &Hands::default(), 1.0 / 60.0)
            .eyes
    };
    let free = eyes(&pole(Vec2::new(30.0, 30.0), 0.1, 5.0));
    let behind = eyes(&pole(Vec2::new(0.0, -4.0), 0.08, 5.0));
    assert!(free.distance(behind) < 0.01, "{free} {behind}");
    let wall = [(Vec2::new(-9.0, -4.0), Vec2::new(9.0, -4.0), 0.0, 9.0)];
    let near = eyes(&wall);
    assert!(near.z < 3.7 && near.y > TALL + 0.5, "{near}");
}

/// The eyes of who pushes the stick all at once for a while, then lets go:
/// where they are at every frame.
fn swept(frames: f32, pushed: f32, seconds: f32) -> Vec<Vec2> {
    let mut aside = Aside::default();
    (0..(frames * seconds) as u32)
        .map(|frame| {
            let held = (frame as f32) < pushed * frames;
            let hands = Hands {
                stick: if held { Vec2::X } else { Vec2::ZERO },
                ..Hands::default()
            };
            aside.turn(&hands, 1.0 / frames);
            aside.come(15.0, 1.0 / frames);
            aside.now
        })
        .collect()
}

#[test]
fn a_stick_pushed_at_once_turns_the_eyes_without_a_jerk() {
    for frames in [30.0, 60.0, 144.0] {
        let path = swept(frames, 0.8, 6.0);
        let paces: Vec<f32> = core::iter::once(&Vec2::ZERO)
            .chain(&path)
            .zip(&path)
            .map(|(before, now)| now.distance(*before) * frames)
            .collect();
        // Never faster than the hand, and it gets there little by little.
        let most = TURNS.x * 1.02;
        assert!(paces.iter().all(|pace| *pace < most), "{frames}");
        assert!(paces[0] < TURNS.x * 0.45, "{frames}: {}", paces[0]);
        let jump = paces.windows(2).map(|two| (two[1] - two[0]).abs());
        let jump = jump.fold(0.0, f32::max);
        assert!(jump < TURNS.x * 0.45, "{frames}: {jump}");
        let far = path.iter().map(|at| at.x.abs()).fold(0.0, f32::max);
        assert!((2.4..3.0).contains(&far), "{frames}: {far}");
        assert!(path.last().is_some_and(|at| at.length() < 0.05), "back");
    }
    let at = |frames: f32| swept(frames, 0.5, 0.5).last().copied().unwrap_or_default();
    assert!(
        at(30.0).distance(at(144.0)) < 0.08,
        "{} {}",
        at(30.0),
        at(144.0)
    );
}
