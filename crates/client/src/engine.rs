//! The voice of the car: the engine, the tyres on the ground and when they
//! slide. Loops, bent as the car goes.
//!
//! The loops of the engine are files (`scripts/suoni_motore.py` makes them):
//! some voices to choose from, each with a loop for every few hundred revs,
//! so that none is bent farther than the next.

use bevy::audio::{AudioSource, Volume};
use bevy::prelude::*;
use game_app::domain::matter::Matter;
use game_app::domain::rng::DetRng;
use game_app::settings::{Motor, Sound, next_of};

use crate::car::is_driving;
use crate::config::Choices;
use crate::flow::{Paused, Screen, Session, Step};
use crate::pad;
use crate::sound::{RATE, Wave};
use crate::tuner::Panel;

/// The revs of an engine that nobody asks anything, and the most one hears.
const IDLE: f32 = 800.0;
const MOST: f32 = 3400.0;
/// How loud the engine is: always, with the accelerator down, at the most
/// revs. It is there under the rest, it does not cover it.
const LOUD: [f32; 3] = [0.30, 0.22, 0.08];

/// The files of a voice, and the revs each was made at.
fn voice(motor: Motor) -> (&'static str, &'static [f32]) {
    match motor {
        Motor::Rumble => ("rombo", &[800.0, 1250.0, 1900.0, 2700.0, 3700.0]),
        Motor::Recorded => ("registrato", &[2520.0]),
        Motor::Boxer => ("boxer", &[1000.0, 1500.0, 2000.0, 3000.0, 4000.0]),
        Motor::Six => ("sei", &[1000.0, 1500.0, 2000.0, 3000.0, 3500.0]),
    }
}

/// How far a loop is bent for these revs. One alone does not follow them all
/// the way: too slow it is no engine any more.
fn bend_of(revs: f32, made: f32, alone: bool) -> f32 {
    let whole = revs / made;
    if alone { whole.powf(0.8) } else { whole }
}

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
    /// Which engine is running.
    motor: Option<Motor>,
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
                (
                    choose.in_set(Step::Input),
                    (run, bend).chain().in_set(Step::View),
                )
                    .run_if(in_state(Screen::Playing))
                    .run_if(is_driving),
            );
    }
}

/// How loud a loop of the engine is at these revs: two at a time.
fn share(made: &[f32], index: usize, revs: f32) -> f32 {
    let over = made.iter().rposition(|one| *one <= revs).unwrap_or(0);
    let Some((from, to)) = made.get(over).zip(made.get(over + 1)) else {
        return if index == over { 1.0 } else { 0.0 };
    };
    let part = (revs / from).ln() / (to / from).ln();
    let part = part.clamp(0.0, 1.0) * core::f32::consts::FRAC_PI_2;
    match index {
        _ if index == over => part.cos(),
        _ if index == over + 1 => part.sin(),
        _ => 0.0,
    }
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
    let loops = vec![
        (Loop::Road, sources.add(road)),
        (Loop::Skid, sources.add(skid)),
        (Loop::Leaves, sources.add(leaves)),
    ];
    commands.insert_resource(Loops(loops));
}

fn start(mut commands: Commands, loops: Res<Loops>, mut heard: ResMut<Heard>) {
    *heard = Heard {
        revs: IDLE,
        ..default()
    };
    for (of, sound) in &loops.0 {
        commands.spawn(silent(*of, sound.clone()));
    }
}

/// A loop that goes on, and is not heard until somebody turns it up.
fn silent(of: Loop, sound: Handle<AudioSource>) -> impl Bundle {
    (
        of,
        DespawnOnExit(Screen::Playing),
        AudioPlayer(sound),
        PlaybackSettings {
            volume: Volume::SILENT,
            ..PlaybackSettings::LOOP
        },
    )
}

/// N, or up on the cross of the pad: the next voice.
fn choose(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    (paused, panel): (Res<Paused>, Res<Panel>),
    mut choices: ResMut<Choices>,
) {
    // With the panel open the cross is for that, and the letters may be a name.
    let cross = !panel.is_open() && pad::pressed(&pads, GamepadButton::DPadUp);
    let asked = keys.just_pressed(KeyCode::KeyN) && !panel.is_typing() || cross;
    if asked && !paused.0 {
        choices.0.motor = next_of(&Motor::ALL, choices.0.motor, 1);
    }
}

/// The engine that was chosen is the one that runs.
fn run(
    choices: Res<Choices>,
    assets: Res<AssetServer>,
    running: Query<(Entity, &Loop)>,
    mut heard: ResMut<Heard>,
    mut commands: Commands,
) {
    let motor = choices.0.motor;
    if heard.motor == Some(motor) {
        return;
    }
    heard.motor = Some(motor);
    for (entity, of) in &running {
        if matches!(of, Loop::Engine(_)) {
            commands.entity(entity).despawn();
        }
    }
    let (name, made) = voice(motor);
    for index in 0..made.len() {
        let sound = assets.load(format!("suoni/motore/{name}_{}.wav", index + 1));
        commands.spawn(silent(Loop::Engine(index), sound));
    }
}

fn bend(
    session: Res<Session>,
    paused: Res<Paused>,
    time: Res<Time>,
    (global, choices): (Res<GlobalVolume>, Res<Choices>),
    mut heard: ResMut<Heard>,
    mut loops: Query<(&Loop, &mut AudioSink)>,
) {
    let Some(drive) = session.0.drive() else {
        return;
    };
    let car = drive.car();
    let soft = |pace: f32| 1.0 - (-pace * time.delta_secs()).exp();
    let Some((_, made)) = heard.motor.map(voice) else {
        return;
    };
    let revs = (IDLE + (MOST - IDLE) * car.gear().1).max(IDLE + 550.0 * car.gas());
    heard.revs += (revs - heard.revs) * soft(7.0);
    let gas = if car.is_changing() { 0.0 } else { car.gas() };
    heard.gas += (gas - heard.gas) * soft(6.0);
    // No engine turns as evenly as a clock.
    let now = time.elapsed_secs();
    let uneven = 1.0 + 0.004 * (now * 5.3).sin() + 0.003 * (now * 12.7 + 1.0).sin();
    let fast = (car.velocity().length() / 40.0).min(1.0);
    let knob = choices.0.loudness(Sound::Engine);
    let dry = car.wheels()[0].matter() != Some(Matter::Water);
    for (of, mut sink) in &mut loops {
        let (loud, pitch) = match of {
            _ if paused.0 => (0.0, 1.0),
            Loop::Engine(index) => {
                let [always, pushed, high] = LOUD;
                let loud = always + pushed * heard.gas + high * heard.revs / MOST;
                let at = made.get(*index).copied().unwrap_or(IDLE);
                let pitch = bend_of(heard.revs, at, made.len() == 1);
                (loud * share(made, *index, heard.revs), pitch * uneven)
            }
            Loop::Road => (0.42 * fast.sqrt() * fast.min(1.0), 0.8 + 0.7 * fast),
            Loop::Skid if dry => (0.34 * car.sliding(), 0.85 + 0.35 * fast),
            Loop::Leaves if car.is_in_leaves() => (0.5 * (fast * 4.0).min(1.0), 0.8 + 0.4 * fast),
            Loop::Skid | Loop::Leaves => (0.0, 1.0),
        };
        sink.set_volume(Volume::Linear(loud * knob) * global.volume);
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
    fn the_loops_of_the_engine_take_turns() {
        for motor in Motor::ALL {
            let (_, made) = voice(motor);
            assert!(made.is_sorted());
            for revs in [600.0, IDLE, 1000.0, 1900.0, 2600.0, MOST, 4300.0] {
                let shares: Vec<f32> = (0..made.len())
                    .map(|index| share(made, index, revs))
                    .collect();
                let power: f32 = shares.iter().map(|share| share * share).sum();
                assert!((power - 1.0).abs() < 1e-4, "{motor:?} {revs}: {shares:?}");
                assert!(shares.iter().filter(|share| **share > 0.0).count() <= 2);
            }
        }
    }

    #[test]
    fn no_loop_is_bent_until_it_is_something_else() {
        for motor in Motor::ALL {
            let (name, made) = voice(motor);
            for step in 0..=20 {
                let revs = IDLE + (MOST - IDLE) * step as f32 / 20.0;
                for (index, at) in made.iter().enumerate() {
                    if share(made, index, revs) > 0.02 {
                        let bent = bend_of(revs, *at, made.len() == 1);
                        assert!((0.38..1.7).contains(&bent), "{name} {revs}: {bent}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_voice_has_its_files() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let folder = folder.join("../../assets/suoni/motore");
        for motor in Motor::ALL {
            let (name, made) = voice(motor);
            for index in 1..=made.len() {
                let file = folder.join(format!("{name}_{index}.wav"));
                assert!(file.is_file(), "{}", file.display());
            }
        }
    }
}
