//! The eyes of who drives, put where [`game_app::chase`] says: here are the
//! hands that move them, and the camera.

use bevy::camera::primitives::Aabb;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use game_app::chase::{Chase, Hands, View};
use game_app::settings::next_of;

use crate::car::is_driving;
use crate::city::Crown;
use crate::config::{Choices, ClientConfig, Script};
use crate::flow::{Paused, Screen, Seen, Session, Step};
use crate::pad;
use crate::scene::{self, field_of_view};
use crate::tape::Film;
use crate::tuner::Panel;

/// Trees farther than this from the eyes are not in front of the car, in
/// metres; and how near their leaves may come to what one looks at.
const CROWNS: f32 = 30.0;
const CLEAR: f32 = 0.4;
/// Radians for a pixel of the mouse.
const MOUSE: f32 = 0.0026;

/// The eyes, and what hands have asked of them in this frame.
#[derive(Resource, Debug, Default)]
struct Eyes {
    chase: Chase,
    hands: Hands,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct ChasePlugin;

impl Plugin for ChasePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Eyes>()
            .add_systems(OnEnter(Screen::Playing), settle)
            .add_systems(OnExit(Screen::Playing), give_the_leaves_back)
            .add_systems(
                Update,
                (
                    look_around.in_set(Step::Input),
                    (follow, see_past_the_leaves)
                        .chain()
                        .in_set(Step::View)
                        .after(scene::look),
                )
                    .run_if(in_state(Screen::Playing))
                    .run_if(is_driving),
            );
    }
}

fn settle(mut eyes: ResMut<Eyes>) {
    // The view one likes stays from a game to the next.
    *eyes = Eyes {
        chase: Chase::from(eyes.chase.view()),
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
    (paused, panel): (Res<Paused>, Res<Panel>),
    mut eyes: ResMut<Eyes>,
) {
    eyes.hands = Hands::default();
    if paused.0 || panel.is_typing() {
        return;
    }
    if keys.just_pressed(KeyCode::KeyC) || pad::pressed(&pads, GamepadButton::North) {
        let next = next_of(&View::ALL, eyes.chase.view(), 1);
        eyes.chase.look_from(next);
    }
    let plan = config.capture.as_ref();
    eyes.hands = Hands {
        stick: pad::driving(&pads, panel.is_open()).look,
        // With the panel open the mouse is for that.
        mouse: if panel.is_open() {
            Vec2::ZERO
        } else {
            motion.delta * MOUSE * choices.0.mouse.get()
        },
        behind: keys.pressed(KeyCode::KeyX)
            || pad::held(&pads, GamepadButton::RightThumb)
            || plan.is_some_and(|plan| plan.script == Script::Behind),
    };
}

fn follow(
    session: Res<Session>,
    seen: Res<Seen>,
    choices: Res<Choices>,
    fixed: Res<Time<Fixed>>,
    (time, real): (Res<Time>, Res<Time<Real>>),
    (mut eyes, mut film): (ResMut<Eyes>, ResMut<Film>),
    camera: Single<(&mut Transform, &mut Projection), With<scene::Camera>>,
) {
    let (Some(drive), Some(pose)) = (session.0.drive(), seen.car(fixed.overstep_fraction())) else {
        return;
    };
    let hands = eyes.hands;
    let shot = eyes.chase.step(
        session.0.world(),
        drive.car(),
        &pose,
        &hands,
        time.delta_secs(),
    );
    film.saw(session.0.now(), real.delta(), &shot);
    let (mut place, mut lens) = camera.into_inner();
    *place = Transform::from_translation(shot.eyes).looking_to(shot.ahead, shot.up);
    if let Projection::Perspective(lens) = &mut *lens {
        lens.fov = field_of_view(&choices) * shot.wide;
    }
}

/// Nobody knows where the leaves of a tree are but who draws them: eyes may
/// end up in a crown, or have one between them and the car. That tree is not
/// drawn for as long.
fn see_past_the_leaves(
    seen: Res<Seen>,
    fixed: Res<Time<Fixed>>,
    camera: Single<&Transform, With<scene::Camera>>,
    mut crowns: Query<(&Transform, &Aabb, &mut Visibility), (With<Crown>, Without<scene::Camera>)>,
) {
    let Some(pose) = seen.car(fixed.overstep_fraction()) else {
        return;
    };
    let eyes = camera.translation;
    let car = game_app::domain::math::to_world(pose.at, pose.height + 1.0);
    for (place, room, mut shown) in &mut crowns {
        let near = place.translation.distance_squared(eyes) < CROWNS * CROWNS;
        let wanted = if near && is_between(eyes, car, place, room) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        shown.set_if_neq(wanted);
    }
}

/// Whether a stretch of sight goes through the room a crown takes.
fn is_between(eyes: Vec3, car: Vec3, place: &Transform, room: &Aabb) -> bool {
    let inside = place.compute_affine().inverse();
    let half = Vec3::from(room.half_extents) + CLEAR / place.scale.max_element().max(0.1);
    (0..=6).any(|step| {
        let point = inside.transform_point3(eyes.lerp(car, step as f32 / 6.0));
        (point - Vec3::from(room.center)).abs().cmple(half).all()
    })
}

fn give_the_leaves_back(mut crowns: Query<&mut Visibility, With<Crown>>) {
    for mut shown in &mut crowns {
        shown.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crown_in_front_of_the_car_is_found_and_one_aside_is_not() {
        let room = Aabb::from_min_max(Vec3::new(-2.0, 0.0, -2.0), Vec3::new(2.0, 4.0, 2.0));
        let (eyes, car) = (Vec3::new(0.0, 2.8, 5.5), Vec3::Y);
        let tree = |east: f32, south: f32| {
            Transform::from_xyz(east, 1.5, south).with_scale(Vec3::splat(0.5))
        };
        assert!(is_between(eyes, car, &tree(0.0, 5.0), &room), "in it");
        assert!(is_between(eyes, car, &tree(0.3, 2.5), &room), "between");
        assert!(!is_between(eyes, car, &tree(4.0, 3.0), &room), "aside");
        assert!(!is_between(eyes, car, &tree(0.0, -9.0), &room), "ahead");
    }
}
