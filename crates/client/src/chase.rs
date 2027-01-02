//! The eyes of who drives, put where [`game_app::chase`] says: here are the
//! hands that move them, and the camera.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use game_app::chase::{Chase, Hands, View};
use game_app::settings::next_of;

use crate::car::is_driving;
use crate::config::{Choices, ClientConfig, Script};
use crate::flow::{Paused, Screen, Seen, Session, Step};
use crate::pad;
use crate::scene::{self, field_of_view};
use crate::tape::Film;
use crate::tuner::Panel;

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
