//! The eyes of who drives: behind the car, farther behind, on the bonnet, at
//! the wheel. They follow softly, and never from inside a wall.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use game_app::domain::car::{Car, Pose, TALL};
use game_app::domain::math::{wrap_angle, yaw_towards};
use game_app::domain::solid::{Ray, Solid};
use game_app::settings::next_of;

use crate::car::{self, is_driving};
use crate::config::{Choices, ClientConfig, Script};
use crate::flow::{Paused, Screen, Seen, Session, Step};
use crate::pad;
use crate::scene::{self, field_of_view};

/// Radians for a pixel of the mouse.
const MOUSE: f32 = 0.0026;
/// How fast the stick at its end turns the eyes: round and up, in radians
/// per second.
const TURNS: Vec2 = Vec2::new(3.4, 1.7);
/// How much softer the stick is near its middle.
const CURVE: f32 = 1.7;
/// How quickly the eyes come where hands want them, per second.
const FOLLOWS: f32 = 13.0;
/// How far up and down one looks, in radians down.
const DOWN: (f32, f32) = (-0.35, 0.9);
/// How long one looks aside before the eyes go back ahead, in seconds; then
/// how quickly, per second, and only from this speed on.
const PATIENCE: f32 = 1.3;
const COMES_BACK: f32 = 1.5;
const COMES_BACK_FROM: f32 = 3.0;
/// At this speed one sees the widest, in metres per second, and how much wider.
const FAST: f32 = 42.0;
const WIDER: f32 = 0.22;
/// Nearer a wall the eyes go in quickly, and out softly: both per second.
const GOES_IN: f32 = 16.0;
const COMES_OUT: f32 = 2.5;
/// Leaning more than this (how much its roof looks up) a car no longer says
/// where to look: where it goes does.
const UPRIGHT: f32 = 0.55;

/// From where one looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum View {
    #[default]
    Behind,
    Far,
    Bonnet,
    Wheel,
}

impl View {
    const ALL: [Self; 4] = [Self::Behind, Self::Far, Self::Bonnet, Self::Wheel];

    /// Where the eyes are behind the car, for the first two.
    fn perch(self) -> Option<Perch> {
        match self {
            Self::Behind => Some(Perch {
                far: 6.6,
                high: 3.1,
            }),
            Self::Far => Some(Perch {
                far: 10.5,
                high: 4.9,
            }),
            Self::Bonnet | Self::Wheel => None,
        }
    }
}

/// A place behind the car and over it, that goes with it as if on a pole.
#[derive(Debug, Clone, Copy)]
struct Perch {
    /// Metres behind its middle.
    far: f32,
    /// Metres over the ground.
    high: f32,
}

impl Perch {
    /// The eyes there: `aside` to the left and down from straight ahead,
    /// `near` the part of the way out from the roof that is free.
    fn seat(self, car: Vec3, yaw: f32, aside: Vec2, speed: f32, near: f32) -> Transform {
        let roof = car + Vec3::Y * (TALL + 0.15);
        let quick = speed.max(0.0);
        let around = Quat::from_rotation_y(yaw + aside.x);
        // The eyes go round the car on a sphere, never under its roof.
        let (far, high) = (self.far + quick * 0.02, self.high - roof.y + car.y);
        let rise = (high.atan2(far) + aside.y).clamp(0.06, 1.3);
        let out = far.hypot(high) * near;
        // Near a wall there is no way back: up, then.
        let up = Vec3::Y * (1.0 - near) * 1.1;
        let back = around * Quat::from_rotation_x(-rise) * Vec3::Z;
        let eyes = roof + back * out + up;
        // Towards the road ahead, the farther the faster.
        let ahead = around * Vec3::NEG_Z * (6.0 + quick * 0.18);
        Transform::from_translation(eyes).looking_at(car + ahead + Vec3::Y * 0.9, Vec3::Y)
    }
}

/// How quickly something that goes a part of its way each instant has gone in
/// some seconds: the same whatever the frames.
fn soft(pace: f32, seconds: f32) -> f32 {
    1.0 - (-pace * seconds).exp()
}

/// Where one looks besides ahead: to the left and down, in radians. Hands
/// say where to go, and the eyes come after them: a stick pushed all at once
/// is not a jerk of the picture.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Aside {
    now: Vec2,
    wanted: Vec2,
    /// Seconds since hands last touched it.
    still: f32,
}

impl Aside {
    /// The stick turns the eyes, the farther the faster; the mouse moves them.
    fn turn(&mut self, stick: Vec2, mouse: Vec2, seconds: f32) {
        let far = stick.length().min(1.0);
        let push = stick.normalize_or_zero() * far.powf(CURVE);
        // A desk that shakes is not a hand that looks around.
        let moved = mouse.length() > 0.003;
        if far > 0.0 || moved {
            self.still = 0.0;
        } else {
            self.still += seconds;
        }
        self.wanted -= push * TURNS * seconds;
        if moved {
            self.wanted += Vec2::new(-mouse.x, mouse.y);
        }
        self.wanted.y = self.wanted.y.clamp(DOWN.0, DOWN.1);
    }

    /// The eyes come where they are wanted; left alone on the way, they look
    /// at the road again.
    fn come(&mut self, speed: f32, seconds: f32) {
        if self.still > PATIENCE && speed.abs() > COMES_BACK_FROM {
            self.round();
            let eager = ((self.still - PATIENCE) * 1.5).min(1.0);
            self.wanted *= 1.0 - soft(COMES_BACK * eager, seconds);
        }
        let part = soft(FOLLOWS, seconds);
        self.now += (self.wanted - self.now) * part;
    }

    /// Who has gone all the way round goes back the shorter way.
    fn round(&mut self) {
        let over = self.wanted.x - wrap_angle(self.wanted.x);
        self.wanted.x -= over;
        self.now.x -= over;
    }
}

/// How the eyes are now.
#[derive(Resource, Debug, Default)]
struct Eyes {
    view: View,
    aside: Aside,
    /// One looks behind, as long as it is held.
    behind: bool,
    /// Which way the eyes behind the car look: it comes after the car.
    yaw: Option<f32>,
    /// How steep the road is, and how fast one goes, as they feel it.
    slope: f32,
    speed: f32,
    /// How high the car is: the eyes do not shake with its springs.
    height: Option<f32>,
    /// Which part of their way from the car is free: near a wall, less.
    near: f32,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct ChasePlugin;

impl Plugin for ChasePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Eyes>()
            .add_systems(OnEnter(Screen::Playing), settle)
            .add_systems(
                Update,
                (
                    look_around.in_set(Step::Input),
                    follow.in_set(Step::View).after(scene::look),
                )
                    .run_if(in_state(Screen::Playing))
                    .run_if(is_driving),
            );
    }
}

fn settle(mut eyes: ResMut<Eyes>) {
    // The view one likes stays from a game to the next.
    *eyes = Eyes {
        view: eyes.view,
        near: 1.0,
        ..default()
    };
}

/// Mouse and right stick turn the eyes; C, or Y on the pad, moves them; X,
/// or the right stick pressed, looks behind.
fn look_around(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    motion: Res<AccumulatedMouseMotion>,
    (choices, config): (Res<Choices>, Res<ClientConfig>),
    paused: Res<Paused>,
    time: Res<Time>,
    mut eyes: ResMut<Eyes>,
) {
    if paused.0 {
        return;
    }
    if keys.just_pressed(KeyCode::KeyC) || pad::pressed(&pads, GamepadButton::North) {
        eyes.view = next_of(&View::ALL, eyes.view, 1);
        eyes.aside = Aside::default();
    }
    let plan = config.capture.as_ref();
    eyes.behind = keys.pressed(KeyCode::KeyX)
        || pad::held(&pads, GamepadButton::RightThumb)
        || plan.is_some_and(|plan| plan.script == Script::Behind);
    let stick = pad::driving(&pads).look;
    let mouse = motion.delta * MOUSE * choices.0.mouse.get();
    eyes.aside.turn(stick, mouse, time.delta_secs());
}

fn follow(
    session: Res<Session>,
    seen: Res<Seen>,
    choices: Res<Choices>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time>,
    mut eyes: ResMut<Eyes>,
    camera: Single<(&mut Transform, &mut Projection), With<scene::Camera>>,
) {
    let (Some(drive), Some(pose)) = (session.0.drive(), seen.car(fixed.overstep_fraction())) else {
        return;
    };
    let seconds = time.delta_secs();
    let now = drive.car().speed();
    eyes.speed += (now - eyes.speed) * soft(8.0, seconds);
    let speed = eyes.speed;
    eyes.aside.come(speed, seconds);
    let body = car::place_of(&pose);
    let (mut place, mut lens) = camera.into_inner();
    *place = if let Some(perch) = eyes.view.perch() {
        let solid = session.0.world().solid();
        eyes.behind_the_car(perch, &pose, drive.car(), solid, seconds)
    } else {
        eyes.yaw = None;
        let (ahead, aside, up) = match eyes.view {
            _ if eyes.behind => (-1.9, 0.0, 1.15),
            View::Wheel => Car::EYES,
            _ => (0.75, 0.0, 1.22),
        };
        let from = body.transform_point(Vec3::new(aside, up, -ahead));
        let turn = if eyes.behind {
            Quat::from_rotation_y(core::f32::consts::PI)
        } else {
            let aside = eyes.aside.now;
            Quat::from_rotation_y(aside.x) * Quat::from_rotation_x(-aside.y)
        };
        Transform {
            translation: from,
            rotation: body.rotation * turn,
            scale: Vec3::ONE,
        }
    };
    if let Projection::Perspective(lens) = &mut *lens {
        let fast = (speed.abs() / FAST).min(1.0);
        lens.fov = field_of_view(&choices) * (1.0 + WIDER * fast * fast);
    }
}

impl Eyes {
    /// Where the eyes that hang behind the car are now.
    fn behind_the_car(
        &mut self,
        perch: Perch,
        pose: &Pose,
        car: &Car,
        solid: &Solid,
        seconds: f32,
    ) -> Transform {
        let before = self.yaw.unwrap_or(pose.yaw);
        let wanted = heading(pose, car).unwrap_or(before);
        // Close enough behind to be always behind, far enough to see it turn.
        let yaw = wrap_angle(before + wrap_angle(wanted - before) * soft(5.5, seconds));
        let slope = if pose.turn.up().y > UPRIGHT {
            pose.turn.pitch().clamp(-0.25, 0.25)
        } else {
            0.0
        };
        self.slope += (slope - self.slope) * soft(3.0, seconds);
        self.yaw = Some(yaw);
        let middle = middle_of(pose);
        let height = self.height.unwrap_or(middle.y);
        let height = height + (middle.y - height) * soft(14.0, seconds);
        // In a fall it would be left behind.
        let height = height.clamp(middle.y - 0.6, middle.y + 0.6);
        self.height = Some(height);
        let middle = Vec3::new(middle.x, height, middle.z);
        let (yaw, aside) = if self.behind {
            (yaw + core::f32::consts::PI, Vec2::ZERO)
        } else {
            (yaw, self.aside.now)
        };
        let aside = aside + Vec2::new(0.0, -self.slope * 0.8);
        let speed = if self.behind { 0.0 } else { self.speed };
        let whole = perch.seat(middle, yaw, aside, speed, 1.0);
        let room = clear_part(solid, middle, whole.translation);
        let pace = if room < self.near { GOES_IN } else { COMES_OUT };
        self.near += (room - self.near) * soft(pace, seconds);
        perch.seat(middle, yaw, aside, speed, self.near)
    }
}

/// Where the car is for who looks at it: under the middle of its weight,
/// whichever way up it is.
fn middle_of(pose: &Pose) -> Vec3 {
    let weight = Vec3::Y * game_app::domain::car::WEIGHT_AT;
    car::place_of(pose).transform_point(weight) - weight
}

/// Which part of the way from the roof of the car to the eyes is free of
/// walls, a little on each side too: so a wall is felt before it is there.
fn clear_part(solid: &Solid, car: Vec3, eyes: Vec3) -> f32 {
    let aside = (eyes - car).cross(Vec3::Y).normalize_or_zero() * 0.35;
    [Vec3::ZERO, aside, -aside]
        .into_iter()
        .map(|off| clear_line(solid, car, eyes + off))
        .fold(1.0, f32::min)
}

/// The same along one line. Leaves are not walls.
fn clear_line(solid: &Solid, car: Vec3, eyes: Vec3) -> f32 {
    let roof = car + Vec3::Y * (TALL + 0.15);
    let way = eyes - roof;
    let whole = way.length();
    let mut from = 0.0;
    for _ in 0..6 {
        let Some(ray) = Ray::new(roof + way * (from / whole.max(0.01)), way) else {
            break;
        };
        match solid.first_hit(&ray, whole + 0.4 - from) {
            Some(hit) if hit.matter.lets_shots_through() => from += hit.distance + 0.05,
            Some(hit) => return ((from + hit.distance - 0.4) / whole).clamp(0.15, 1.0),
            None => break,
        }
    }
    1.0
}

/// Behind the car one looks where it points, and a little where it goes: in
/// a slide the street stays in the picture. Rolling over it says nothing of
/// where to look, but where it goes still does: `None` is «as before».
fn heading(pose: &Pose, car: &Car) -> Option<f32> {
    let fast = car.velocity().length();
    let going = (fast > 2.0).then(|| yaw_towards(car.velocity()));
    if pose.turn.up().y < UPRIGHT {
        return going;
    }
    let Some(going) = going.filter(|_| car.speed() > 5.0) else {
        return Some(pose.yaw);
    };
    let part = ((car.speed() - 5.0) / 10.0).clamp(0.0, 1.0) * 0.35;
    Some(wrap_angle(pose.yaw + wrap_angle(going - pose.yaw) * part))
}

#[cfg(test)]
mod tests {
    use game_app::domain::car::NOSE;

    use super::*;

    /// How high over the ground one sees, this far ahead of the middle of
    /// the car, looking at the ground `there` metres ahead.
    fn sight(eyes: Vec3, there: f32, ahead: f32) -> f32 {
        // North is −z.
        eyes.y * (there - ahead) / (there + eyes.z)
    }

    #[test]
    fn the_road_is_seen_over_the_roof() {
        for view in [View::Behind, View::Far] {
            let perch = view.perch().expect("behind");
            for speed in [0.0, 15.0, 40.0] {
                let seat = perch.seat(Vec3::ZERO, 0.0, Vec2::ZERO, speed, 1.0);
                let eyes = seat.translation;
                assert!(eyes.y > TALL + 1.0 && eyes.z > NOSE, "{eyes}");
                // The windscreen begins under the front of the roof.
                assert!(sight(eyes, 11.0, 0.6) > TALL, "{view:?} at {speed}");
                assert!(seat.forward().y < -0.05, "it looks down");
            }
        }
    }

    #[test]
    fn near_a_wall_the_eyes_go_up_and_not_into_the_boot() {
        let perch = View::Behind.perch().expect("behind");
        let near = perch.seat(Vec3::ZERO, 0.0, Vec2::ZERO, 0.0, 0.2);
        assert!(near.translation.y > TALL + 0.5, "{}", near.translation);
        assert!(near.forward().y < 0.0);
    }

    /// The eyes of who pushes the stick all at once for a while, then lets
    /// go: where they are at every frame.
    fn swept(frames: f32, pushed: f32, seconds: f32) -> Vec<Vec2> {
        let mut aside = Aside::default();
        (0..(frames * seconds) as u32)
            .map(|frame| {
                let held = (frame as f32) < pushed * frames;
                let stick = if held { Vec2::X } else { Vec2::ZERO };
                aside.turn(stick, Vec2::ZERO, 1.0 / frames);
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
    }

    #[test]
    fn the_eyes_go_as_far_whatever_the_frames_and_wait_where_one_is_still() {
        let at = |frames: f32| swept(frames, 0.5, 0.5).last().copied().unwrap_or_default();
        assert!(
            at(30.0).distance(at(144.0)) < 0.08,
            "{} {}",
            at(30.0),
            at(144.0)
        );
        let mut aside = Aside::default();
        aside.turn(Vec2::ZERO, Vec2::new(0.8, 0.1), 0.016);
        for _ in 0..600 {
            aside.turn(Vec2::ZERO, Vec2::ZERO, 0.016);
            aside.come(0.0, 0.016);
        }
        assert!((aside.now.x + 0.8).abs() < 1e-3, "parked one looks around");
    }

    fn upright() -> Pose {
        Pose {
            height: 2.0,
            ..Pose::default()
        }
    }

    fn eyes(view: View) -> Eyes {
        Eyes {
            view,
            near: 1.0,
            ..Eyes::default()
        }
    }

    #[test]
    fn looking_behind_is_at_once_and_let_go_it_is_as_before() {
        let world = game_app::domain::fixtures::plain();
        let car = Car::parked(&world, Vec2::ZERO, 0.0);
        let perch = View::Behind.perch().expect("behind");
        let mut eyes = eyes(View::Behind);
        let solid = Solid::default();
        let mut see = |behind: bool| {
            eyes.behind = behind;
            eyes.behind_the_car(perch, &upright(), &car, &solid, 1.0 / 60.0)
        };
        let ahead = see(false);
        let back = see(true);
        assert!(ahead.translation.z > 3.0 && ahead.forward().z < -0.9);
        assert!(back.translation.z < -3.0 && back.forward().z > 0.9);
        assert!(see(false).translation.distance(ahead.translation) < 1e-3);
    }

    #[test]
    fn the_eyes_stay_calm_while_the_car_rolls_over() {
        let world = game_app::domain::fixtures::plain();
        let car = Car::parked(&world, Vec2::ZERO, 0.0);
        let perch = View::Behind.perch().expect("behind");
        let mut eyes = eyes(View::Behind);
        let mut last: Option<Transform> = None;
        for frame in 0..180 {
            // Three turns on itself in three seconds.
            let roll = frame as f32 / 60.0 * core::f32::consts::TAU;
            let turn = game_app::domain::turn::Turn::looking(0.0, 0.0, roll);
            let pose = Pose { turn, ..upright() };
            let now = eyes.behind_the_car(perch, &pose, &car, &Solid::default(), 1.0 / 60.0);
            if let Some(last) = last {
                let (moved, turned) = (
                    now.translation.distance(last.translation),
                    now.rotation.angle_between(last.rotation),
                );
                assert!(moved < 0.08 && turned < 0.02, "{frame}: {moved} {turned}");
            }
            last = Some(now);
        }
    }
}
