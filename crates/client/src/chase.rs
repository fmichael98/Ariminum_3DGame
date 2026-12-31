//! The eyes of who drives: behind the car, farther behind, on the bonnet, at
//! the wheel. They follow softly, and never from inside a wall.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use game_app::domain::car::{Car, Pose, TALL};
use game_app::domain::math::wrap_angle;
use game_app::domain::solid::{Ray, Solid};
use game_app::settings::next_of;

use crate::car::{self, is_driving};
use crate::config::Choices;
use crate::flow::{Paused, Screen, Seen, Session, Step};
use crate::pad;
use crate::scene::{self, field_of_view};

/// Radians for a pixel of the mouse.
const MOUSE: f32 = 0.0026;
/// How far one looks with the stick at its end: to the side, up and down.
const AROUND: Vec2 = Vec2::new(2.6, 0.6);
/// How long one looks aside before the eyes go back ahead, in seconds.
const PATIENCE: f32 = 0.9;
/// At this speed one sees the widest, in metres per second, and how much wider.
const FAST: f32 = 42.0;
const WIDER: f32 = 0.22;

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

/// How the eyes are now.
#[derive(Resource, Debug, Default)]
struct Eyes {
    view: View,
    /// Where one looks besides ahead: to the left and down.
    aside: Vec2,
    /// Seconds since that was last changed by hand.
    still: f32,
    /// Which way the eyes behind the car look: it comes after the car.
    yaw: Option<f32>,
    /// How steep the road is, as they feel it.
    slope: f32,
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
        still: PATIENCE,
        near: 1.0,
        ..default()
    };
}

/// Mouse and right stick turn the eyes; C, or Y on the pad, moves them.
fn look_around(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    motion: Res<AccumulatedMouseMotion>,
    choices: Res<Choices>,
    paused: Res<Paused>,
    time: Res<Time>,
    mut eyes: ResMut<Eyes>,
) {
    if paused.0 {
        return;
    }
    if keys.just_pressed(KeyCode::KeyC) || pad::pressed(&pads, GamepadButton::North) {
        eyes.view = next_of(&View::ALL, eyes.view, 1);
        eyes.aside = Vec2::ZERO;
    }
    // The stick says where to look, and let go it looks ahead again.
    let stick = pad::driving(&pads).look;
    if stick != Vec2::ZERO {
        eyes.aside = Vec2::new(-stick.x * AROUND.x, -stick.y * AROUND.y);
        eyes.still = PATIENCE;
        return;
    }
    let turned = motion.delta * MOUSE * choices.0.mouse.get();
    // A desk that shakes is not a hand that looks around.
    if turned.length() < 0.004 {
        eyes.still += time.delta_secs();
    } else {
        eyes.still = 0.0;
        eyes.aside.x = wrap_angle(eyes.aside.x - turned.x);
        eyes.aside.y = (eyes.aside.y + turned.y).clamp(-0.35, 0.9);
    }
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
    let speed = drive.car().speed();
    let soft = |pace: f32| 1.0 - (-pace * time.delta_secs()).exp();
    if eyes.still > PATIENCE {
        let back = 1.0 - soft(5.0);
        eyes.aside *= back;
    }
    let body = car::place_of(&pose);
    let (mut place, mut lens) = camera.into_inner();
    *place = if let Some(perch) = eyes.view.perch() {
        let wanted = heading(&pose, drive.car());
        let before = eyes.yaw.unwrap_or(wanted);
        // Close enough behind to be always behind, far enough to see it turn.
        let yaw = wrap_angle(before + wrap_angle(wanted - before) * soft(5.5));
        let slope = pose.pitch.clamp(-0.25, 0.25);
        let slope = eyes.slope + (slope - eyes.slope) * soft(3.0);
        (eyes.yaw, eyes.slope) = (Some(yaw), slope);
        let aside = eyes.aside + Vec2::new(0.0, -slope * 0.8);
        let whole = perch.seat(body.translation, yaw, aside, speed, 1.0);
        let room = clear_part(
            session.0.world().solid(),
            body.translation,
            whole.translation,
        );
        // In at once, out softly: a pillar that goes by does not make it jump.
        eyes.near = if room < eyes.near {
            room
        } else {
            eyes.near + (room - eyes.near) * soft(3.0)
        };
        perch.seat(body.translation, yaw, aside, speed, eyes.near)
    } else {
        eyes.yaw = None;
        let (ahead, aside, up) = if eyes.view == View::Wheel {
            Car::EYES
        } else {
            (0.75, 0.0, 1.22)
        };
        let from = body.transform_point(Vec3::new(aside, up, -ahead));
        let turn = Quat::from_rotation_y(eyes.aside.x) * Quat::from_rotation_x(-eyes.aside.y);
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

/// Which part of the way from the roof of the car to the eyes is free of
/// walls. Leaves are not walls.
fn clear_part(solid: &Solid, car: Vec3, eyes: Vec3) -> f32 {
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
/// a slide the street stays in the picture.
fn heading(pose: &Pose, car: &Car) -> f32 {
    if car.speed() < 5.0 {
        return pose.yaw;
    }
    let going = game_app::domain::math::yaw_towards(car.velocity());
    let part = ((car.speed() - 5.0) / 10.0).clamp(0.0, 1.0) * 0.35;
    wrap_angle(pose.yaw + wrap_angle(going - pose.yaw) * part)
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
}
