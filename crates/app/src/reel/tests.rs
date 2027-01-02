//! A tape drives the very same road.

use std::sync::Arc;

use game_domain::car::tuning::{Knob, Preset};
use game_domain::fixtures::{self, sample};
use glam::Vec2;

use super::*;
use crate::session::{Input, Mode, Session};

/// Drives about the yard for some seconds, against walls and chairs too, and
/// changes how it drives half way.
fn driven(seconds: u32) -> (Arc<World>, Session) {
    let chairs: Vec<_> = (0..4)
        .map(|at| sample("sedia", fixtures::ROAD_AT + Vec2::new(6.0 + at as f32, 0.2)))
        .collect();
    let world = Arc::new(fixtures::furnished(fixtures::world(), &chairs));
    let mut game =
        Session::begin(Arc::clone(&world), "Piazza di prova", Mode::Drive, 1).expect("a street");
    for step in 0..seconds * TICK_RATE {
        let slow = step / 47;
        let steer = [0.0, 1.0, -1.0, 0.37, 0.0][slow as usize % 5];
        let pedals = Pedals {
            steer: Axis::clamped(steer),
            by: if slow.is_multiple_of(2) {
                By::Keys
            } else {
                By::Stick
            },
            hand_brake: step % 211 < 12,
            ..Pedals::foot([1.0, 0.6, -1.0][(step / 130) as usize % 3])
        };
        if step == seconds * TICK_RATE / 2 {
            let mut tuning = Tuning::of(Preset::Real);
            tuning.turn(Knob::Grip, 3);
            game.fit(tuning);
        }
        game.step(&Input {
            pedals,
            back: step % 997 == 996,
            ..Input::default()
        });
    }
    (world, game)
}

#[test]
fn what_is_written_is_driven_again_bit_for_bit() {
    for seconds in [4, 31, 70] {
        let (world, game) = driven(seconds);
        let tape = game.tape().expect("somebody drove");
        assert!(
            tape.steps() >= KEPT.min(seconds * TICK_RATE),
            "{}",
            tape.steps()
        );
        let facts = Facts {
            game: "abc".to_owned(),
            map: "def".to_owned(),
        };
        let frame = Glance {
            step: game.now(),
            lasted: 16.7,
            eyes: [1.0, 2.5, -3.0],
            ahead: [0.0, 0.0, -1.0],
            wide: 1.05,
        };
        let text = tape.write(&facts, game.now(), &[frame]);
        let (read, frames) = Tape::read(&text).expect("a tape");
        assert_eq!(read, tape);
        assert_eq!(frames[0].step, u64::from(tape.steps()));
        assert!((frames[0].lasted - 16.7).abs() < 1e-3);
        let mut again = Session::of_a_tape(world, &read).expect("a drive");
        for act in read.acts() {
            again.act(act);
        }
        let car = |game: &Session| game.drive().expect("a drive").car().clone();
        assert_eq!(car(&again), car(&game), "{seconds} s");
        let away = |game: &Session| format!("{:?}", game.world().things().away());
        assert_eq!(away(&again), away(&game));
    }
}

#[test]
fn a_tape_is_small_and_says_nothing_of_who_plays() {
    let (_, game) = driven(60);
    let tape = game.tape().expect("somebody drove");
    let text = tape.write(&Facts::default(), game.now(), &[]);
    assert!(text.len() < 20_000, "{}", text.len());
}

#[test]
fn what_is_no_tape_is_told() {
    assert_eq!(Tape::read("ciao"), Err(TapeError::Another));
    assert_eq!(Tape::read(HEAD), Err(TapeError::Another));
    let (_, game) = driven(3);
    let text = game
        .tape()
        .expect("a tape")
        .write(&Facts::default(), 0, &[]);
    let broken = text.replace("\np ", "\np x ");
    assert!(matches!(Tape::read(&broken), Err(TapeError::Line(_))));
}
