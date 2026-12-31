//! The voice of the car: the engine, the tyres on the ground and when they
//! slide. Loops made here from numbers, bent as the car goes.
//!
//! The engine is not a chord: every firing is a bang of its own, never quite
//! on time nor as strong as the one before, that goes through a pipe. The
//! pipe is as long at every speed, so there is a loop for every few hundred
//! revs, and each is bent only as far as the next.

use bevy::audio::{AudioSource, Volume};
use bevy::prelude::*;
use game_app::domain::matter::Matter;
use game_app::domain::rng::DetRng;

use crate::car::is_driving;
use crate::flow::{Paused, Screen, Session, Step};
use crate::sound::{RATE, Wave};

/// The revs the loops of the engine are made at, in turns a minute.
const MADE_AT: [f32; 5] = [850.0, 1350.0, 2050.0, 2950.0, 4100.0];
/// Those of an engine that nobody asks anything, and the most.
const IDLE: f32 = 850.0;
const MOST: f32 = 4300.0;

/// A loop, and what it is of.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Loop {
    /// One of the speeds it is made at.
    Engine(usize),
    Road,
    Skid,
    Leaves,
}

/// The loops, ready.
#[derive(Resource, Debug)]
struct Loops(Vec<(Loop, Handle<AudioSource>)>);

/// Revs and throttle as they are heard: they do not jump.
#[derive(Resource, Debug, Default)]
struct Heard {
    revs: f32,
    gas: f32,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct EnginePlugin;

impl Plugin for EnginePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Heard>()
            .add_systems(OnExit(Screen::Loading), make)
            .add_systems(OnEnter(Screen::Playing), start.run_if(is_driving))
            .add_systems(
                Update,
                bend.in_set(Step::View)
                    .run_if(in_state(Screen::Playing))
                    .run_if(is_driving),
            );
    }
}

/// The notes of the exhaust pipe: pitch, how long it rings (in turns of it)
/// and how loud. They stay where they are whatever the revs.
const PIPE: [(f32, f32, f32); 6] = [
    (74.0, 1.3, 1.0),
    (132.0, 1.6, 1.25),
    (235.0, 1.9, 1.35),
    (410.0, 2.2, 1.2),
    (720.0, 2.6, 0.9),
    (1250.0, 2.8, 0.6),
];

/// Something that rings at a pitch when it is struck.
#[derive(Debug, Clone, Copy)]
struct Ringing {
    /// What comes back of the last two samples, and what goes in.
    back: (f32, f32),
    into: f32,
    was: (f32, f32),
}

impl Ringing {
    fn new((pitch, turns, loud): (f32, f32, f32)) -> Self {
        let angle = core::f32::consts::TAU * pitch / RATE as f32;
        let keeps = (-angle / (2.0 * turns)).exp();
        Self {
            back: (2.0 * keeps * angle.cos(), -keeps * keeps),
            // As loud as it is said to be, struck at its own pitch.
            into: loud * (1.0 - keeps) * 2.0 * angle.sin(),
            was: (0.0, 0.0),
        }
    }

    fn hear(&mut self, struck: f32) -> f32 {
        let now = struck * self.into + self.was.0 * self.back.0 + self.was.1 * self.back.1;
        self.was = (now, self.was.0);
        now
    }
}

/// Four cylinders at these revs, for some whole turns: it closes on itself.
fn engine(revs: f32) -> Vec<f32> {
    let mut rng = DetRng::new(0xD_1E5E1 ^ u64::from(revs as u32));
    // Two firings a turn; three seconds or so of them, four by four.
    let gap = RATE as f32 * 30.0 / revs;
    let firings = ((RATE as f32 * 3.2 / gap / 4.0).round() * 4.0) as usize;
    let count = (gap * firings as f32) as usize;
    let quick = ((revs - IDLE) / (MOST - IDLE)).clamp(0.0, 1.0);
    // No two cylinders are alike: it is what makes it rumble.
    let habits: [(f32, f32); 4] =
        core::array::from_fn(|_| (rng.between(-0.05, 0.05), rng.between(0.62, 1.0)));
    let (mut bang, mut knock) = (vec![0.0_f32; count], vec![0.0_f32; count]);
    let rise = RATE as f32 * (0.0016 - 0.0009 * quick);
    let unsure = 0.03 + 0.025 * quick;
    for firing in 0..firings {
        let (late, strong) = habits[firing % 4];
        let at = (firing as f32 + late + rng.between(-unsure, unsure)) * gap;
        let strong = strong * rng.between(0.65, 1.12);
        let from = at.max(0.0) as usize;
        for step in 0..(rise * 9.0) as usize {
            let part = step as f32 / rise;
            bang[(from + step) % count] += strong * part * (1.0 - part).exp();
            knock[(from + step) % count] += strong * (-part * 1.3).exp();
        }
    }
    let hiss = even(rounded(&mut rng, count, 250.0, 2400.0));
    let clatter = even(rounded(&mut rng, count, 1500.0, 5200.0));
    let gas: Vec<f32> = (hiss.iter().zip(&bang))
        .map(|(hiss, bang)| hiss * (0.05 + 0.30 * bang) * (0.45 + 0.55 * quick))
        .collect();
    let mut pipe = PIPE.map(Ringing::new);
    let mut rung = vec![0.0_f32; count];
    // Twice round: the second time the pipe already rings from the first.
    for at in (0..count).chain(0..count) {
        // What one hears is how quickly the pressure changes, not how high
        // it is.
        let change = (bang[at] - bang[(at + count - 1) % count]) * rise * 0.55;
        let struck = change + gas[at] * 0.55;
        rung[at] = pipe.iter_mut().map(|one| one.hear(struck)).sum();
    }
    let rung = even(rung);
    (0..count)
        .map(|at| {
            // Hard pushed, it growls.
            let voice = (rung[at] * (0.5 + 0.2 * quick)).tanh();
            let block = clatter[at] * knock[at] * (0.10 - 0.05 * quick);
            voice + gas[at] * (0.45 + 0.35 * quick) + block
        })
        .collect()
}

/// The same sound, as strong as one on average.
fn even(mut sound: Vec<f32>) -> Vec<f32> {
    let whole: f32 = sound.iter().map(|sample| sample * sample).sum();
    let strong = (whole / sound.len().max(1) as f32).sqrt().max(1e-9);
    for sample in &mut sound {
        *sample /= strong;
    }
    sound
}

/// How loud each loop of the engine is at these revs: two at a time.
fn shares(revs: f32) -> [f32; MADE_AT.len()] {
    let mut shares = [0.0; MADE_AT.len()];
    let last = MADE_AT.len() - 1;
    let over = MADE_AT.iter().rposition(|made| *made <= revs).unwrap_or(0);
    if over == last {
        shares[last] = 1.0;
        return shares;
    }
    let part = (revs / MADE_AT[over]).ln() / (MADE_AT[over + 1] / MADE_AT[over]).ln();
    let part = part.clamp(0.0, 1.0) * core::f32::consts::FRAC_PI_2;
    (shares[over], shares[over + 1]) = (part.cos(), part.sin());
    shares
}

/// Noise between two pitches that ends where it begins.
fn rounded(rng: &mut DetRng, count: usize, low: f32, high: f32) -> Vec<f32> {
    let blend = RATE as usize / 5;
    let part = |tone: f32| 1.0 - (-core::f32::consts::TAU * tone / RATE as f32).exp();
    let (up, down) = (part(high), part(low));
    let (mut soft, mut slow) = (0.0, 0.0);
    let long: Vec<f32> = (0..count + blend)
        .map(|_| {
            soft += (rng.between(-1.0, 1.0) - soft) * up;
            slow += (soft - slow) * down;
            soft - slow
        })
        .collect();
    (0..count)
        .map(|at| {
            let in_the_end = at as f32 / blend as f32;
            if in_the_end < 1.0 {
                long[at] * in_the_end.sqrt() + long[count + at] * (1.0 - in_the_end).sqrt()
            } else {
                long[at]
            }
        })
        .collect()
}

fn make(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    let mut rng = DetRng::new(0x60_77A);
    let count = RATE as usize * 3;
    let road = Wave(rounded(&mut rng, count, 40.0, 420.0)).looped(0.8);
    // Twigs: a rustle that comes and goes.
    let rustle = rounded(&mut rng, count, 1800.0, 6500.0);
    let gusts = rounded(&mut rng, count, 4.0, 26.0);
    let leaves = rustle
        .iter()
        .zip(&gusts)
        .map(|(rustle, gust)| rustle * (0.25 + (gust * 14.0).abs().min(1.6)));
    let leaves = Wave(leaves.collect()).looped(0.8);
    let howl = rounded(&mut rng, count, 700.0, 1900.0);
    let skid = howl.into_iter().enumerate().map(|(at, noise)| {
        // A rubbery tone under the hiss: whole turns in three seconds.
        let time = at as f32 / RATE as f32;
        let tone = (time * 930.0 * core::f32::consts::TAU).sin();
        noise + tone * 0.05 * (1.0 + (time * 7.0 * core::f32::consts::TAU).sin() * 0.5)
    });
    let skid = Wave(skid.collect()).looped(0.8);
    let mut loops = vec![
        (Loop::Road, sources.add(road)),
        (Loop::Skid, sources.add(skid)),
        (Loop::Leaves, sources.add(leaves)),
    ];
    for (index, revs) in MADE_AT.into_iter().enumerate() {
        let sound = Wave(engine(revs)).looped(0.9);
        loops.push((Loop::Engine(index), sources.add(sound)));
    }
    commands.insert_resource(Loops(loops));
}

fn start(mut commands: Commands, loops: Res<Loops>, mut heard: ResMut<Heard>) {
    *heard = Heard {
        revs: IDLE,
        gas: 0.0,
    };
    for (of, sound) in &loops.0 {
        commands.spawn((
            *of,
            DespawnOnExit(Screen::Playing),
            AudioPlayer(sound.clone()),
            PlaybackSettings {
                volume: Volume::SILENT,
                ..PlaybackSettings::LOOP
            },
        ));
    }
}

fn bend(
    session: Res<Session>,
    paused: Res<Paused>,
    time: Res<Time>,
    global: Res<GlobalVolume>,
    mut heard: ResMut<Heard>,
    mut loops: Query<(&Loop, &mut AudioSink)>,
) {
    let Some(drive) = session.0.drive() else {
        return;
    };
    let car = drive.car();
    let soft = |pace: f32| 1.0 - (-pace * time.delta_secs()).exp();
    let revs = (IDLE + (MOST - IDLE) * car.gear().1).max(IDLE + 900.0 * car.gas());
    heard.revs += (revs - heard.revs) * soft(9.0);
    heard.gas += (car.gas() - heard.gas) * soft(8.0);
    let shares = shares(heard.revs);
    // No engine turns as evenly as a clock.
    let now = time.elapsed_secs();
    let uneven = 1.0 + 0.004 * (now * 5.3).sin() + 0.003 * (now * 12.7 + 1.0).sin();
    let fast = (car.velocity().length() / 40.0).min(1.0);
    let dry = car.wheels()[0].matter() != Some(Matter::Water);
    for (of, mut sink) in &mut loops {
        let (loud, pitch) = match of {
            _ if paused.0 => (0.0, 1.0),
            Loop::Engine(index) => {
                let high = heard.revs / MOST;
                let loud = 0.13 + 0.20 * heard.gas + 0.12 * high;
                let share = shares.get(*index).copied().unwrap_or(0.0);
                let made = MADE_AT.get(*index).copied().unwrap_or(IDLE);
                (loud * share, heard.revs / made * uneven)
            }
            Loop::Road => (0.42 * fast.sqrt() * fast.min(1.0), 0.8 + 0.7 * fast),
            Loop::Skid if dry => (0.34 * car.sliding(), 0.85 + 0.35 * fast),
            Loop::Leaves if car.is_in_leaves() => (0.5 * (fast * 4.0).min(1.0), 0.8 + 0.4 * fast),
            Loop::Skid | Loop::Leaves => (0.0, 1.0),
        };
        sink.set_volume(Volume::Linear(loud) * global.volume);
        sink.set_speed(pitch.clamp(0.3, 3.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loop_closes_on_itself() {
        let noise = rounded(&mut DetRng::new(3), 44_100, 200.0, 2000.0);
        let step = |a: f32, b: f32| (a - b).abs();
        let usual: f32 = noise
            .windows(2)
            .map(|pair| step(pair[0], pair[1]))
            .fold(0.0, f32::max);
        let seam = step(noise[0], noise[noise.len() - 1]);
        assert!(seam <= usual, "{seam} against {usual}");
    }

    #[test]
    fn the_engine_closes_on_itself_and_is_not_an_organ() {
        for revs in MADE_AT {
            let sound = engine(revs);
            assert!(sound.iter().all(|sample| sample.is_finite()));
            let step = |pair: &[f32]| (pair[0] - pair[1]).abs();
            let usual = sound.windows(2).map(step).fold(0.0, f32::max);
            let seam = step(&[sound[sound.len() - 1], sound[0]]);
            assert!(seam <= usual * 1.01, "{revs}: {seam} against {usual}");
            // A chord is the same every two turns; bangs are alike, no more.
            let turns = (RATE as f32 * 120.0 / revs).round() as usize;
            let (mut alike, mut whole) = (0.0_f64, 0.0_f64);
            for (one, other) in sound.iter().zip(&sound[turns..]) {
                alike += f64::from(one * other);
                whole += f64::from(one * one);
            }
            let alike = alike / whole;
            assert!((0.4..0.92).contains(&alike), "{revs}: {alike}");
        }
    }

    #[test]
    fn the_loops_of_the_engine_take_turns() {
        for revs in [700.0, 850.0, 1000.0, 2050.0, 3500.0, 4300.0] {
            let shares = shares(revs);
            let power: f32 = shares.iter().map(|share| share * share).sum();
            assert!((power - 1.0).abs() < 1e-4, "{revs}: {shares:?}");
            assert!(shares.iter().filter(|share| **share > 0.0).count() <= 2);
        }
        assert_eq!(shares(MADE_AT[2])[2], 1.0);
    }
}
