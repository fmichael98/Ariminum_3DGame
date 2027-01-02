//! What the hands ask, as the page writes it: a row of numbers, without
//! names, sixty times a second or more.
//!
//! | place | what |
//! |---|---|
//! | 0, 1 | legs: forwards, to the right (−1…1) |
//! | 2 | car: wheel to the right (−1…1) |
//! | 3, 4 | car: accelerator, brake (0…1): one can press both |
//! | 5 | car: the body forwards (−1…1), for the nose in the air |
//! | 6, 7 | mouse: radians to turn to the left and up, since the last time |
//! | 8, 9 | car: the stick that looks around, to the right and up (−1…1) |
//! | 10 | what is held, a sum of: 1 sprint, 2 jump, 4 crouch, 8 trigger, 16 sights, 32 hand brake, 64 a look behind |
//! | 11 | what was pressed since the last time: 1 jump, 2 fly, 4 trigger, 8 reload, 16 start, 32 back, 64 the other gun, 128 another view |

use game_app::chase;
use game_app::seen::Asked;
use game_app::session::Input;
use game_domain::body::Moves;
use game_domain::car::Pedals;
use game_domain::units::Axis;
use game_domain::weapon::{Gun, Hands};
use glam::Vec2;
use thiserror::Error;

/// How many numbers there are.
pub const NUMBERS: usize = 12;

/// The row is not one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("i comandi sono {NUMBERS} numeri, non {0}")]
pub struct NotCommands(pub usize);

/// See the [module docs](self).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Commands([f32; NUMBERS]);

impl Commands {
    /// Reads the row. What is not a number counts as nothing.
    pub fn read(numbers: &[f32]) -> Result<Self, NotCommands> {
        let row: [f32; NUMBERS] = numbers.try_into().map_err(|_| NotCommands(numbers.len()))?;
        Ok(Self(row.map(|one| if one.is_finite() { one } else { 0.0 })))
    }

    /// What is asked of the eyes around a car.
    pub fn look(&self) -> chase::Hands {
        let [.., turn, tilt, right, up, held, _] = self.0;
        chase::Hands {
            stick: Vec2::new(right, up).clamp_length_max(1.0),
            mouse: Vec2::new(-turn, -tilt),
            behind: held as u32 & 64 != 0,
        }
    }

    /// Whether one wants to look from somewhere else.
    pub fn changes_view(&self) -> bool {
        self.0[11] as u32 & 128 != 0
    }

    /// Adds them to what is already asked, by who walks or `drives`. `other`
    /// is the gun that is not in the hands.
    pub fn ask(&self, asked: &mut Asked, other: Gun, drives: bool) {
        let [
            forward,
            strafe,
            steer,
            gas,
            brake,
            lean,
            turn,
            tilt,
            _,
            _,
            held,
            pressed,
        ] = self.0;
        let (held, pressed) = (held as u32, pressed as u32);
        let holds = |bit: u32| held & bit != 0;
        let presses = |bit: u32| pressed & bit != 0;
        asked.held = Input {
            moves: Moves {
                forward: Axis::clamped(forward),
                strafe: Axis::clamped(strafe),
                sprint: holds(1),
                boost: holds(2),
                crouch: holds(4),
                ..Moves::default()
            },
            hands: Hands {
                trigger: holds(8),
                aim: holds(16),
                ..Hands::default()
            },
            pedals: Pedals {
                steer: Axis::clamped(steer),
                gas: Axis::clamped(gas),
                brake: Axis::clamped(brake),
                hand_brake: holds(32),
                lean: Axis::clamped(lean),
            },
            ..Input::default()
        };
        let now = &mut asked.pressed;
        if !drives {
            now.moves.turn += turn;
            now.moves.tilt += tilt;
        }
        now.moves.jump |= presses(1);
        // Pressed twice before a step, it is as if it were not.
        now.moves.ghost ^= presses(2);
        now.hands.trigger |= presses(4);
        now.hands.reload |= presses(8);
        now.start |= presses(16);
        now.back |= presses(32);
        if presses(64) {
            now.hands.take = Some(other);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_becomes_what_was_asked() {
        let row = [
            0.5,
            -1.0,
            3.0,
            f32::NAN,
            0.5,
            -2.0,
            0.1,
            -0.2,
            0.0,
            0.0,
            9.0,
            69.0,
        ];
        let commands = Commands::read(&row).expect("a row");
        let mut asked = Asked::default();
        commands.ask(&mut asked, Gun::Pigna, false);
        commands.ask(&mut asked, Gun::Pigna, false);
        let input = asked.take();
        assert_eq!(input.moves.forward.get(), 0.5);
        assert_eq!(
            (input.pedals.steer.get(), input.pedals.gas.get()),
            (1.0, 0.0)
        );
        assert_eq!(
            (input.pedals.brake.get(), input.pedals.lean.get()),
            (0.5, -1.0)
        );
        assert!((input.moves.turn - 0.2).abs() < 1e-6, "movements add up");
        assert!(input.moves.sprint && input.hands.trigger && !input.moves.crouch);
        assert!(input.moves.jump && !input.moves.ghost);
        assert_eq!(input.hands.take, Some(Gun::Pigna));
        assert!(!asked.take().moves.jump, "pressed once, done once");
    }

    #[test]
    fn in_a_car_the_mouse_moves_the_eyes_and_not_the_driver() {
        let row = [
            0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.1, -0.2, 3.0, 4.0, 64.0, 128.0,
        ];
        let commands = Commands::read(&row).expect("a row");
        let mut asked = Asked::default();
        commands.ask(&mut asked, Gun::Pigna, true);
        let input = asked.take();
        assert_eq!((input.moves.turn, input.moves.tilt), (0.0, 0.0));
        let pedals = input.pedals;
        assert_eq!((pedals.gas.get(), pedals.brake.get()), (1.0, 1.0));
        let look = commands.look();
        assert_eq!(look.mouse, Vec2::new(-0.1, 0.2), "right and down");
        assert!((look.stick - Vec2::new(0.6, 0.8)).length() < 1e-6);
        assert!(look.behind && commands.changes_view());
        assert!(!Commands::default().look().behind && !Commands::default().changes_view());
    }

    #[test]
    fn fewer_numbers_are_an_error() {
        assert_eq!(Commands::read(&[0.0; 3]), Err(NotCommands(3)));
    }
}
