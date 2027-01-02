//! Keys and mouse: from the player's hands to what the game is asked for.

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use game_app::domain::car::{By, Pedals};
use game_app::domain::math::lerp;
use game_app::domain::units::Axis;
use game_app::domain::weapon::Gun;
use game_app::session::Input;

use crate::config::{Choices, ClientConfig};
use crate::flow::{Asked, Paused, Screen, Session, Step};
use crate::menu;
use crate::night::Torch;
use crate::pad;
use crate::spyglass::Spyglass;
use crate::tuner::Panel;

/// Radians turned per pixel the mouse moves.
const MOUSE_TURN: f32 = 0.0019;
/// What is left of it with the sights at the eye.
const AIMED_TURN: f32 = 0.62;

/// Whether the numbers for who measures are shown.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Numbers(pub bool);

/// See the [module docs](self).
#[derive(Debug)]
pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Numbers>()
            .add_systems(OnEnter(Screen::Playing), hold_mouse)
            .add_systems(OnExit(Screen::Playing), free_mouse)
            .add_systems(
                Update,
                (
                    play.run_if(|config: Res<ClientConfig>| config.capture.is_none()),
                    hold_mouse
                        .run_if(resource_changed::<Paused>.or_else(resource_changed::<Panel>)),
                )
                    .chain()
                    .in_set(Step::Input)
                    .after(menu::MenuSet)
                    .run_if(in_state(Screen::Playing)),
            )
            .add_systems(Update, count.run_if(not(in_state(Screen::Loading))))
            .add_systems(Update, leave.run_if(in_state(Screen::Failed)));
    }
}

fn count(keys: Res<ButtonInput<KeyCode>>, mut numbers: ResMut<Numbers>) {
    if keys.just_pressed(KeyCode::F3) {
        numbers.0 = !numbers.0;
    }
}

fn play(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    (motion, wheel): (Res<AccumulatedMouseMotion>, Res<AccumulatedMouseScroll>),
    (paused, panel): (Res<Paused>, Res<Panel>),
    session: Res<Session>,
    choices: Res<Choices>,
    spyglass: Res<Spyglass>,
    pads: Query<&Gamepad>,
    mut asked: ResMut<Asked>,
    mut torch: ResMut<Torch>,
    mut turned: Local<f32>,
) {
    if paused.is_changed() || paused.0 {
        // The click that ends a pause is not a shot.
        *asked = Asked::default();
        return;
    }
    if session.0.drive().is_some() {
        drive(&keys, &pads, &panel, &mut asked);
        return;
    }
    let push = |more: KeyCode, less: KeyCode| {
        let one = |key| f32::from(u8::from(keys.pressed(key)));
        Axis::clamped(one(more) - one(less))
    };
    let held = &mut asked.held;
    held.moves.forward = push(KeyCode::KeyW, KeyCode::KeyS);
    held.moves.strafe = push(KeyCode::KeyD, KeyCode::KeyA);
    held.moves.sprint = keys.pressed(KeyCode::ShiftLeft);
    held.moves.boost = keys.pressed(KeyCode::Space);
    held.moves.crouch = keys.pressed(KeyCode::ControlLeft);
    held.hands.trigger = mouse.pressed(MouseButton::Left);
    held.hands.aim = mouse.pressed(MouseButton::Right);

    let slower = lerp(1.0, AIMED_TURN, session.0.arms().aim()) * choices.0.mouse.get()
        / spyglass.magnifies();
    let pressed = &mut asked.pressed;
    pressed.moves.turn -= motion.delta.x * MOUSE_TURN * slower;
    pressed.moves.tilt -= motion.delta.y * MOUSE_TURN * slower;
    pressed.moves.jump |= keys.just_pressed(KeyCode::Space);
    // Pressed twice before a step, it is as if it were not.
    pressed.moves.ghost ^= keys.just_pressed(KeyCode::KeyV);
    // With the spyglass at the eye the wheel is for that.
    if session.0.body().is_ghost() && !keys.pressed(KeyCode::KeyC) {
        pressed.moves.faster += notches(&mut turned, wheel.delta.y);
    } else {
        *turned = 0.0;
    }
    pressed.hands.trigger |= mouse.just_pressed(MouseButton::Left);
    pressed.hands.reload |= keys.just_pressed(KeyCode::KeyR);
    pressed.start |= keys.just_pressed(KeyCode::KeyE);
    pressed.back |= keys.just_pressed(KeyCode::KeyT);
    if keys.just_pressed(KeyCode::KeyF) {
        torch.0 = !torch.0;
    }
    if keys.just_pressed(KeyCode::Digit1) {
        pressed.hands.take = Some(Gun::Corso);
    } else if keys.just_pressed(KeyCode::Digit2) {
        pressed.hands.take = Some(Gun::Pigna);
    } else if keys.just_pressed(KeyCode::KeyQ) {
        pressed.hands.take = Some(session.0.other_gun());
    }
}

/// The whole notches a wheel has turned: a touchpad gives many small parts of
/// one, and what is left of them counts for the next.
fn notches(turned: &mut f32, by: f32) -> i32 {
    *turned += by.clamp(-3.0, 3.0);
    let whole = turned.trunc();
    *turned -= whole;
    whole as i32
}

/// Hands and feet of who drives: keys, or a pad, or both.
fn drive(keys: &ButtonInput<KeyCode>, pads: &Query<&Gamepad>, panel: &Panel, asked: &mut Asked) {
    if panel.is_typing() {
        // The keys write a name.
        *asked = Asked::default();
        return;
    }
    let one = |key: KeyCode| f32::from(u8::from(keys.pressed(key)));
    let either = |[letter, other]: [KeyCode; 2]| {
        // With the panel open the arrows are for that.
        let arrow = matches!(
            other,
            KeyCode::ArrowRight | KeyCode::ArrowLeft | KeyCode::ArrowUp | KeyCode::ArrowDown
        );
        let other = if arrow && panel.is_open() {
            0.0
        } else {
            one(other)
        };
        one(letter).max(other)
    };
    let pad = pad::driving(pads, panel.is_open());
    let right = either([KeyCode::KeyD, KeyCode::ArrowRight]);
    let left = either([KeyCode::KeyA, KeyCode::ArrowLeft]);
    let ahead = either([KeyCode::KeyW, KeyCode::ArrowUp]);
    let back = either([KeyCode::KeyS, KeyCode::ArrowDown]);
    let lean = either([KeyCode::ShiftLeft, KeyCode::ShiftRight])
        - either([KeyCode::ControlLeft, KeyCode::ControlRight]);
    asked.held = Input {
        pedals: Pedals {
            steer: Axis::clamped(right - left + pad.steer),
            by: if right != left || pad.by_cross {
                By::Keys
            } else {
                By::Stick
            },
            gas: Axis::clamped(ahead + pad.gas),
            brake: Axis::clamped(back + pad.brake),
            hand_brake: keys.pressed(KeyCode::Space) || pad.hand_brake,
            lean: Axis::clamped(lean + pad.lean),
        },
        ..Input::default()
    };
    asked.pressed.back |=
        keys.just_pressed(KeyCode::KeyR) || pad::pressed(pads, GamepadButton::East);
}

/// Keeps the mouse in the window while playing, frees it while waiting.
fn hold_mouse(
    (paused, panel): (Res<Paused>, Res<Panel>),
    config: Res<ClientConfig>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let hold = !paused.0 && !panel.is_open() && config.capture.is_none();
    cursor.grab_mode = if hold {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
    cursor.visible = !hold;
}

fn free_mouse(mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>) {
    cursor.grab_mode = CursorGrabMode::None;
    cursor.visible = true;
}

fn leave(keys: Res<ButtonInput<KeyCode>>, mut exit: MessageWriter<AppExit>) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_touchpad_turns_the_wheel_a_little_at_a_time() {
        let mut turned = 0.0;
        let whole: i32 = (0..10).map(|_| notches(&mut turned, 0.25)).sum();
        assert_eq!((whole, turned), (2, 0.5));
        assert_eq!(notches(&mut turned, -1.5), -1);
        assert_eq!(notches(&mut 0.0, 900.0), 3, "no more in a frame");
    }
}
