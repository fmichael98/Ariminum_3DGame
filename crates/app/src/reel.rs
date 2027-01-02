//! The last moments of a drive, written down so that they can be driven
//! again, the very same: where the car was, and what hands and feet have
//! done at every step since.
//!
//! The game is deterministic, so that is enough. But what the car leans on,
//! and what it has thrown about, is not written: a [`Take`] begins only when
//! there is nothing of the kind, and there the game too finds again what is
//! around the car, as who plays the tape does ([`Act::Anew`]). If it has to
//! wait for that, the tape is longer.

use std::collections::VecDeque;
use std::fmt::Write as _;

use game_domain::car::tuning::Tuning;
use game_domain::car::{By, Pedals};
use game_domain::drive::Drive;
use game_domain::units::{Axis, TICK_RATE};
use game_domain::world::World;
use thiserror::Error;

use crate::handling;

/// How much is kept, before one says there was something: in steps.
pub const KEPT: u32 = 23 * TICK_RATE;
/// How long a take is before another one may begin.
const TAKE: u32 = 8 * TICK_RATE;

/// What happens to the car, one thing after the other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Act {
    /// It begins to drive in another way.
    Fit(Tuning),
    /// It finds again what is around it: see [`Drive::anew`].
    Anew,
    /// A step, with these pedals; `true` to be put back on the road.
    Step(Pedals, bool),
}

/// Acts, each so many times over.
type Acts = Vec<(Act, u32)>;

fn add(acts: &mut Acts, act: Act) {
    match acts.last_mut() {
        Some((last, times)) if *last == act => *times += 1,
        _ => acts.push((act, 1)),
    }
}

#[derive(Debug, Clone)]
struct Take {
    start: Vec<u32>,
    steps: u32,
    acts: Acts,
}

/// What is being written down while one drives.
#[derive(Debug, Clone, Default)]
pub struct Reel {
    takes: VecDeque<Take>,
}

impl Reel {
    /// A step is about to be made: says whether the car has to find again
    /// what is around it, for a new take begins here.
    pub fn is_next(&self, drive: &Drive, world: &World) -> bool {
        let long = self.takes.back().is_none_or(|take| take.steps >= TAKE);
        long && drive.is_calm(world)
    }

    /// Begins a take, from a drive that is calm and has just been made anew.
    pub fn begin(&mut self, drive: &Drive) {
        self.takes.push_back(Take {
            start: drive.words(),
            steps: 0,
            acts: Vec::new(),
        });
        // The first is no longer needed when what comes after is enough.
        while self
            .takes
            .iter()
            .skip(1)
            .map(|take| take.steps)
            .sum::<u32>()
            >= KEPT
        {
            self.takes.pop_front();
        }
    }

    /// Something happens.
    pub fn note(&mut self, act: Act) {
        if let Some(take) = self.takes.back_mut() {
            take.steps += u32::from(matches!(act, Act::Step(..)));
            add(&mut take.acts, act);
        }
    }

    /// All of it, as one tape: `None` if nobody has driven yet.
    pub fn tape(&self) -> Option<Tape> {
        let first = self.takes.front()?;
        let mut tape = Tape {
            start: first.start.clone(),
            acts: first.acts.clone(),
        };
        for take in self.takes.iter().skip(1) {
            tape.acts.push((Act::Anew, 1));
            tape.acts.extend(take.acts.iter().copied());
        }
        Some(tape)
    }
}

/// What the eyes saw at a frame, and how long it lasted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glance {
    /// The step of the game it was drawn at, from the beginning of the game.
    pub step: u64,
    /// How long the frame before it lasted, in milliseconds.
    pub lasted: f32,
    /// Where the eyes were, and where they looked.
    pub eyes: [f32; 3],
    /// See `eyes`.
    pub ahead: [f32; 3],
    /// How many times as wide as usual they saw.
    pub wide: f32,
}

/// What is known besides the drive itself: nothing of who plays.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Facts {
    /// The commit of the game, and of the map.
    pub game: String,
    /// See `game`.
    pub map: String,
}

/// A drive that can be made again.
#[derive(Debug, Clone, PartialEq)]
pub struct Tape {
    start: Vec<u32>,
    acts: Acts,
}

/// Why a file is no tape.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TapeError {
    /// It does not begin as one.
    #[error("non è una registrazione di Ariminum")]
    Another,
    /// A line makes no sense.
    #[error("la riga {0} della registrazione non si capisce")]
    Line(usize),
}

const HEAD: &str = "ariminum-registrazione 1";

impl Tape {
    /// The drive it begins from.
    pub fn start(&self) -> Option<Drive> {
        Drive::from_words(&self.start)
    }

    /// Everything that happens, one thing at a time.
    pub fn acts(&self) -> impl Iterator<Item = Act> + '_ {
        let times = |(act, times): &(Act, u32)| core::iter::repeat_n(*act, *times as usize);
        self.acts.iter().flat_map(times)
    }

    /// How many steps it is long.
    pub fn steps(&self) -> u32 {
        let steps = |(act, times): &(Act, u32)| match act {
            Act::Step(..) => *times,
            _ => 0,
        };
        self.acts.iter().map(steps).sum()
    }

    /// As a file: lines a person can look at. `now` is the step of the game
    /// it ends at, and the frames are those of its last part.
    pub fn write(&self, facts: &Facts, now: u64, frames: &[Glance]) -> String {
        let steps = self.steps();
        let mut text = format!(
            "{HEAD}\ngioco {}\nmappa {}\npassi {steps}\nguarda-dal {}\n",
            facts.game,
            facts.map,
            steps.saturating_sub(KEPT)
        );
        if let Some(drive) = self.start() {
            for line in handling::lines(drive.car().tuning()).lines() {
                let _ = writeln!(text, "# {line}");
            }
        }
        text += "partenza";
        for word in &self.start {
            let _ = write!(text, " {word:x}");
        }
        text += "\n# passi, sterzo, gas, freno, peso, freno a mano, tasti, rimessa in strada\n";
        for (act, times) in &self.acts {
            let _ = match act {
                Act::Anew => writeln!(text, "da-capo"),
                Act::Fit(tuning) => {
                    let mut words = Vec::new();
                    tuning.words(&mut words);
                    let words: Vec<String> = words.iter().map(|one| format!("{one:x}")).collect();
                    writeln!(text, "regola {}", words.join(" "))
                }
                Act::Step(pedals, back) => {
                    let axis = |axis: Axis| match axis.get() {
                        0.0 => "0".to_owned(),
                        value => format!("{:x}", value.to_bits()),
                    };
                    let yes = |value: bool| u8::from(value);
                    writeln!(
                        text,
                        "p {times} {} {} {} {} {} {} {}",
                        axis(pedals.steer),
                        axis(pedals.gas),
                        axis(pedals.brake),
                        axis(pedals.lean),
                        yes(pedals.hand_brake),
                        yes(pedals.by == By::Keys),
                        yes(*back)
                    )
                }
            };
        }
        text += "# fotogrammi: passo, millisecondi, occhi, sguardo, campo\n";
        let first = now.saturating_sub(u64::from(steps));
        for frame in frames.iter().filter(|frame| frame.step >= first) {
            let [x, y, z] = frame.eyes;
            let [a, b, c] = frame.ahead;
            let _ = writeln!(
                text,
                "f {} {:.2} {x:.3} {y:.3} {z:.3} {a:.4} {b:.4} {c:.4} {:.4}",
                frame.step - first,
                frame.lasted,
                frame.wide
            );
        }
        text
    }

    /// Reads what [`write`](Self::write) wrote: the tape, and the frames,
    /// their steps counted from its beginning.
    pub fn read(text: &str) -> Result<(Self, Vec<Glance>), TapeError> {
        let mut lines = text.lines().enumerate();
        if lines.next().map(|(_, line)| line.trim()) != Some(HEAD) {
            return Err(TapeError::Another);
        }
        let mut tape = Self {
            start: Vec::new(),
            acts: Vec::new(),
        };
        let mut frames = Vec::new();
        for (at, line) in lines {
            let mut parts = line.split_whitespace();
            let good = match parts.next() {
                Some("partenza") => hex(parts).map(|words| tape.start = words),
                Some("da-capo") => {
                    tape.acts.push((Act::Anew, 1));
                    Some(())
                }
                Some("regola") => hex(parts)
                    .and_then(|words| {
                        let mut words = game_domain::car::state::Words::of(&words);
                        Tuning::from_words(&mut words)
                    })
                    .map(|tuning| tape.acts.push((Act::Fit(tuning), 1))),
                Some("p") => read_step(parts).map(|act| tape.acts.push(act)),
                Some("f") => read_frame(parts).map(|frame| frames.push(frame)),
                _ => Some(()),
            };
            good.ok_or(TapeError::Line(at + 1))?;
        }
        if tape.start().is_none() {
            return Err(TapeError::Another);
        }
        Ok((tape, frames))
    }
}

fn hex<'a>(parts: impl Iterator<Item = &'a str>) -> Option<Vec<u32>> {
    parts.map(|one| u32::from_str_radix(one, 16).ok()).collect()
}

fn read_step<'a>(mut parts: impl Iterator<Item = &'a str>) -> Option<(Act, u32)> {
    let times = parts.next()?.parse().ok()?;
    let mut axis = || {
        let bits = u32::from_str_radix(parts.next()?, 16).ok()?;
        Some(Axis::clamped(f32::from_bits(bits)))
    };
    let (steer, gas, brake, lean) = (axis()?, axis()?, axis()?, axis()?);
    let mut yes = || parts.next().map(|one| one == "1");
    let (hand_brake, keys, back) = (yes()?, yes()?, yes()?);
    let pedals = Pedals {
        steer,
        by: if keys { By::Keys } else { By::Stick },
        gas,
        brake,
        hand_brake,
        lean,
    };
    Some((Act::Step(pedals, back), times))
}

fn read_frame<'a>(mut parts: impl Iterator<Item = &'a str>) -> Option<Glance> {
    let step = parts.next()?.parse().ok()?;
    let numbers: Option<Vec<f32>> = parts.map(|one| one.parse().ok()).collect();
    let [lasted, x, y, z, a, b, c, wide] = numbers?.try_into().ok()?;
    Some(Glance {
        step,
        lasted,
        eyes: [x, y, z],
        ahead: [a, b, c],
        wide,
    })
}

#[cfg(test)]
mod tests;
