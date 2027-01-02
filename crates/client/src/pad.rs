//! The game pad: what its sticks, triggers and buttons ask. For the car and
//! for the pages; on foot one plays with keys and mouse.

use core::time::Duration;

use bevy::input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest};
use bevy::prelude::*;
use game_app::domain::car::{Bump, Car};
use game_app::domain::drive::{Drive, DriveEvent};
use game_app::session::Event;

use crate::flow::{Happened, Paused, Screen, Session, Step};

/// How far a stick is moved before it counts in a page.
const FLICK: f32 = 0.6;

/// How far from the middle a stick may rest, once worn.
const REST: f32 = 0.20;

/// What the pads ask of the car, all together.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Driving {
    /// To the right (+) or to the left (−).
    pub steer: f32,
    /// It is the cross that steers: all or nothing, as keys do.
    pub by_cross: bool,
    /// The accelerator, and the brake: one can press both.
    pub gas: f32,
    /// See `gas`.
    pub brake: f32,
    /// The body forwards (+) or backwards (−): for the nose in the air.
    pub lean: f32,
    /// The hand brake is held.
    pub hand_brake: bool,
    /// Where one looks around: right and up.
    pub look: Vec2,
}

/// The same for the one that steers: less, or the first touch is lost; but
/// with nothing at all a worn one pulls the car to a side by itself. And from
/// here on it is all the way over: few sticks get to the very end.
const STEER_REST: f32 = 0.12;
const STEER_WHOLE: f32 = 0.92;

/// How much a stick steers: a little finer around its middle.
fn fine(pushed: f32) -> f32 {
    let far = (pushed.abs() - STEER_REST) / (STEER_WHOLE - STEER_REST);
    pushed.signum() * far.clamp(0.0, 1.0).powf(1.15)
}

/// A stick at rest is never quite in the middle: what is left there is not a
/// hand.
fn steady(stick: Vec2) -> Vec2 {
    let far = stick.length();
    if far < REST {
        Vec2::ZERO
    } else {
        stick / far * ((far - REST) / (1.0 - REST)).min(1.0)
    }
}

/// Reads every pad there is; while a page is open beside the road, the cross
/// is for that.
pub fn driving(pads: &Query<&Gamepad>, page: bool) -> Driving {
    let mut asked = Driving::default();
    for pad in pads {
        let trigger = |button: GamepadButton, axis: GamepadAxis| {
            let pulled = pad.get(button).unwrap_or(0.0);
            pulled.max(pad.get(axis).unwrap_or(0.0)).clamp(0.0, 1.0)
        };
        let cross = if page { 0.0 } else { pad.dpad().x };
        asked.steer += fine(pad.left_stick().x) + cross;
        asked.by_cross |= cross != 0.0;
        asked.gas += trigger(GamepadButton::RightTrigger2, GamepadAxis::RightZ);
        asked.brake += trigger(GamepadButton::LeftTrigger2, GamepadAxis::LeftZ);
        asked.lean += steady(pad.left_stick()).y;
        asked.hand_brake |= pad.any_pressed([GamepadButton::South, GamepadButton::RightTrigger]);
        asked.look += steady(pad.right_stick());
    }
    asked
}

/// Whether a button has just been pressed on any pad.
pub fn pressed(pads: &Query<&Gamepad>, button: GamepadButton) -> bool {
    pads.iter().any(|pad| pad.just_pressed(button))
}

/// Whether a button is held on any pad.
pub fn held(pads: &Query<&Gamepad>, button: GamepadButton) -> bool {
    pads.iter().any(|pad| pad.pressed(button))
}

/// Where the cross or a stick has just been flicked in a page: right and up.
/// `last` is where it was.
pub fn flicked(pads: &Query<&Gamepad>, last: &mut IVec2) -> IVec2 {
    let far = |value: f32| {
        if value.abs() < FLICK {
            0
        } else {
            value.signum() as i32
        }
    };
    let now = pads.iter().fold(IVec2::ZERO, |now, pad| {
        let stick = pad.left_stick() + pad.dpad();
        now + IVec2::new(far(stick.x), far(stick.y))
    });
    let now = now.signum();
    let fresh = |now: i32, last: i32| if now == last { 0 } else { now };
    let flick = IVec2::new(fresh(now.x, last.x), fresh(now.y, last.y));
    *last = now;
    flick
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct PadPlugin;

impl Plugin for PadPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (shake, pulse)
                .in_set(Step::View)
                .run_if(in_state(Screen::Playing)),
        );
    }
}

/// The hands feel what the car hits.
fn shake(
    pads: Query<Entity, With<Gamepad>>,
    mut happened: MessageReader<Happened>,
    mut rumble: MessageWriter<GamepadRumbleRequest>,
) {
    for Happened(event) in happened.read() {
        let (strong, millis) = match event {
            Event::Drive(DriveEvent::Bump(Bump::Wall(speed))) => (speed / 12.0, 260),
            Event::Drive(DriveEvent::Bump(Bump::Ground(speed))) => (speed / 9.0, 140),
            Event::Drive(DriveEvent::Splash) => (0.6, 400),
            _ => continue,
        };
        let strong = strong.clamp(0.0, 1.0);
        for gamepad in &pads {
            rumble.write(GamepadRumbleRequest::Add {
                duration: Duration::from_millis(millis),
                intensity: GamepadRumbleIntensity {
                    strong_motor: strong,
                    weak_motor: strong * 0.6,
                },
                gamepad,
            });
        }
    }
}

/// The foot feels the brakes that let go and take again.
fn pulse(
    pads: Query<Entity, With<Gamepad>>,
    session: Res<Session>,
    paused: Res<Paused>,
    time: Res<Time>,
    mut wait: Local<f32>,
    mut rumble: MessageWriter<GamepadRumbleRequest>,
) {
    *wait -= time.delta_secs();
    let car = session.0.drive().map(Drive::car);
    if paused.0 || *wait > 0.0 || !car.is_some_and(Car::is_pulsing) {
        return;
    }
    *wait = 0.11;
    for gamepad in &pads {
        rumble.write(GamepadRumbleRequest::Add {
            duration: Duration::from_millis(50),
            intensity: GamepadRumbleIntensity {
                strong_motor: 0.0,
                weak_motor: 0.3,
            },
            gamepad,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worn_stick_does_not_turn_the_eyes() {
        assert_eq!(steady(Vec2::new(0.15, -0.1)), Vec2::ZERO);
        assert!((steady(Vec2::X) - Vec2::X).length() < 1e-6);
        assert!(steady(Vec2::new(0.3, 0.0)).x < 0.15);
    }

    #[test]
    fn the_stick_is_finer_in_the_middle_and_whole_at_the_end() {
        assert_eq!((fine(0.0), fine(1.0), fine(-1.0)), (0.0, 1.0, -1.0));
        assert!(fine(0.5) < 0.47 && fine(-0.5) > -0.47);
        assert_eq!(fine(0.94), 1.0, "a stick that does not get to its end");
    }

    #[test]
    fn a_worn_stick_does_not_steer() {
        assert_eq!((fine(0.1), fine(-0.11)), (0.0, 0.0));
    }
}
