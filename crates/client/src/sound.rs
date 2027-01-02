//! Every sound of the game. Each has a name: if `assets/suoni/<name>.wav`, or
//! `<name>_1.wav` and those that follow, are there it is one of them;
//! otherwise it is made from numbers when the game starts (noise, filters,
//! falling tones). So recordings can take their place one by one, and the
//! game is never silent without them.

use std::path::Path;

use bevy::audio::{AudioSource, PlaybackMode, Volume};
use bevy::prelude::*;
use game_app::domain::body::Stirred;
use game_app::domain::car::Bump;
use game_app::domain::drive::DriveEvent;
use game_app::domain::event::{MatchEvent, PLAYER, Who};
use game_app::domain::fighter::Zone;
use game_app::domain::matter::{Break, Matter};
use game_app::domain::range::RangeEvent;
use game_app::domain::rng::DetRng;
use game_app::domain::solid::Ray;
use game_app::domain::target::Part;
use game_app::domain::weapon::{Gun, Report};
use game_app::session::{Event, Struck, ThingEvent};
use game_app::settings::Sound as Group;

use crate::config::{Choices, ClientConfig};
use crate::flow::{Happened, Screen, Session, Step};

/// Samples per second.
pub(crate) const RATE: u32 = 44_100;

/// A sound in one or more takes: never twice the same.
type Takes = Vec<Handle<AudioSource>>;

/// The sounds, ready to play.
#[derive(Resource, Debug)]
struct Sounds {
    /// By gun: near by, and from the other side of the square.
    shots: Vec<[Takes; 2]>,
    empty: Takes,
    magazine_out: Takes,
    magazine_in: Takes,
    /// Another gun comes up.
    taken: Takes,
    /// By way of breaking.
    impacts: Vec<(Break, Takes)>,
    steel: Takes,
    /// Hard, soft, hollow.
    steps: [Takes; 3],
    slide: Takes,
    tick: Takes,
    bell: Takes,
    /// Somebody is hit; the player is; a shot passes by.
    body: Takes,
    hurt: Takes,
    whizz: Takes,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(Screen::Loading), make).add_systems(
            Update,
            play.in_set(Step::View).run_if(in_state(Screen::Playing)),
        );
    }
}

/// A sound being made: one number for each sample.
#[derive(Debug, Clone)]
pub(crate) struct Wave(pub(crate) Vec<f32>);

/// One of the two simplest filters: what passes is below or above a tone.
#[derive(Debug, Clone, Copy)]
enum Pass {
    Low(f32),
    High(f32),
}

impl Wave {
    fn silence(seconds: f32) -> Self {
        Self(vec![0.0; (seconds * RATE as f32) as usize])
    }

    /// Adds noise from `start` that dies away, through some filters.
    fn noise(
        mut self,
        rng: &mut DetRng,
        (start, fall): (f32, f32),
        loud: f32,
        filters: &[Pass],
    ) -> Self {
        let mut held = vec![0.0_f32; filters.len()];
        for (at, sample) in self.0.iter_mut().enumerate() {
            let time = at as f32 / RATE as f32 - start;
            if time < 0.0 {
                continue;
            }
            let mut value = rng.between(-1.0, 1.0);
            for (filter, held) in filters.iter().zip(&mut held) {
                let (Pass::Low(tone) | Pass::High(tone)) = *filter;
                let part = 1.0 - (-core::f32::consts::TAU * tone / RATE as f32).exp();
                *held += (value - *held) * part;
                value = if matches!(filter, Pass::Low(_)) {
                    *held
                } else {
                    value - *held
                };
            }
            *sample += value * loud * (-time / fall).exp() * (time * 3000.0).min(1.0);
        }
        self
    }

    /// Adds a tone that slides from one pitch to another and dies away.
    fn tone(mut self, (start, fall): (f32, f32), loud: f32, (from, to): (f32, f32)) -> Self {
        let mut turn = 0.0_f32;
        for (at, sample) in self.0.iter_mut().enumerate() {
            let time = at as f32 / RATE as f32 - start;
            if time < 0.0 {
                continue;
            }
            let pitch = to + (from - to) * (-time / (fall * 0.4)).exp();
            turn = (turn + pitch / RATE as f32).fract();
            let wave = (turn * core::f32::consts::TAU).sin();
            *sample += wave * loud * (-time / fall).exp() * (time * 2000.0).min(1.0);
        }
        self
    }

    /// As a WAV file, gently limited and as loud as asked.
    fn file(self, peak: f32) -> AudioSource {
        let count = self.0.len();
        // The last hundredth of a second closes softly: no click.
        self.written(peak, |at| ((count - at) as f32 / 441.0).min(1.0))
    }

    /// The same for what is played again and again: it does not close.
    pub(crate) fn looped(self, peak: f32) -> AudioSource {
        self.written(peak, |_| 1.0)
    }

    fn written(self, peak: f32, close: impl Fn(usize) -> f32) -> AudioSource {
        let squeezed: Vec<f32> = self.0.iter().map(|sample| sample.tanh()).collect();
        let highest = squeezed
            .iter()
            .fold(1e-6_f32, |high, sample| high.max(sample.abs()));
        let data: Vec<u8> = squeezed
            .iter()
            .enumerate()
            .flat_map(|(at, sample)| {
                let value = sample / highest * peak * close(at);
                ((value * f32::from(i16::MAX)) as i16).to_le_bytes()
            })
            .collect();
        let mut bytes = Vec::with_capacity(data.len() + 44);
        bytes.extend(b"RIFF");
        bytes.extend((data.len() as u32 + 36).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16u32.to_le_bytes());
        bytes.extend(1u16.to_le_bytes()); // plain samples
        bytes.extend(1u16.to_le_bytes()); // one channel
        bytes.extend(RATE.to_le_bytes());
        bytes.extend((RATE * 2).to_le_bytes());
        bytes.extend(2u16.to_le_bytes());
        bytes.extend(16u16.to_le_bytes());
        bytes.extend(b"data");
        bytes.extend((data.len() as u32).to_le_bytes());
        bytes.extend(data);
        AudioSource {
            bytes: bytes.into(),
        }
    }
}

/// A shot: a crack, a thump, and the street that answers.
fn shot(rng: &mut DetRng, gun: Gun) -> AudioSource {
    let (crack, thump, tail) = match gun {
        Gun::Corso => (1.7, (150.0, 48.0), 0.34),
        Gun::Pigna => (1.4, (190.0, 70.0), 0.24),
    };
    let mut wave = Wave::silence(1.1)
        .noise(rng, (0.0, 0.012), crack, &[Pass::High(900.0)])
        .noise(
            rng,
            (0.0, 0.055),
            1.8,
            &[Pass::Low(2600.0), Pass::High(120.0)],
        )
        .tone((0.0, 0.09), 1.5, thump)
        .noise(
            rng,
            (0.004, tail),
            0.42,
            &[Pass::Low(1100.0), Pass::High(90.0)],
        );
    // Echoes from the fronts of the houses.
    for (late, loud) in [(0.075, 0.3), (0.142, 0.2), (0.231, 0.13)] {
        wave = wave.noise(
            rng,
            (late, 0.09),
            loud,
            &[Pass::Low(1500.0), Pass::High(150.0)],
        );
    }
    wave.file(0.95)
}

/// The same shot from far away: the houses have eaten its crack.
fn far_shot(rng: &mut DetRng, gun: Gun) -> AudioSource {
    let (thump, tail) = match gun {
        Gun::Corso => ((110.0, 42.0), 0.42),
        Gun::Pigna => ((130.0, 55.0), 0.3),
    };
    let mut wave = Wave::silence(1.4)
        .noise(
            rng,
            (0.0, 0.07),
            1.3,
            &[Pass::Low(900.0), Pass::Low(1400.0), Pass::High(70.0)],
        )
        .tone((0.0, 0.12), 0.9, thump)
        .noise(
            rng,
            (0.02, tail),
            0.6,
            &[Pass::Low(520.0), Pass::High(60.0)],
        );
    for (late, loud) in [(0.12, 0.5), (0.26, 0.32), (0.43, 0.2)] {
        wave = wave.noise(rng, (late, 0.13), loud, &[Pass::Low(700.0)]);
    }
    wave.file(0.9)
}

fn click(rng: &mut DetRng, tone: f32, loud: f32) -> Wave {
    Wave::silence(0.16)
        .noise(rng, (0.0, 0.008), 0.9 * loud, &[Pass::High(1800.0)])
        .tone((0.0, 0.018), 0.5 * loud, (tone, tone * 0.8))
        .noise(
            rng,
            (0.035, 0.012),
            0.5 * loud,
            &[Pass::High(1200.0), Pass::Low(6000.0)],
        )
}

fn impact(rng: &mut DetRng, breaks: Break) -> AudioSource {
    let wave = Wave::silence(0.4);
    let wave = match breaks {
        Break::Crumbles => wave
            .noise(rng, (0.0, 0.03), 1.0, &[Pass::Low(1800.0)])
            .noise(
                rng,
                (0.03, 0.09),
                0.25,
                &[Pass::High(1500.0), Pass::Low(5000.0)],
            ),
        Break::Chips | Break::Yields => wave
            .noise(rng, (0.0, 0.012), 1.2, &[Pass::High(1200.0)])
            .noise(rng, (0.0, 0.04), 0.8, &[Pass::Low(2500.0)])
            .noise(rng, (0.05, 0.07), 0.2, &[Pass::High(3000.0)]),
        Break::Shatters => wave
            .noise(rng, (0.0, 0.02), 1.0, &[Pass::High(3500.0)])
            .tone((0.0, 0.06), 0.3, (3900.0, 3700.0))
            .tone((0.02, 0.09), 0.25, (5300.0, 5200.0))
            .noise(rng, (0.04, 0.11), 0.4, &[Pass::High(5000.0)]),
        Break::Splinters => wave.tone((0.0, 0.03), 1.0, (320.0, 180.0)).noise(
            rng,
            (0.0, 0.025),
            0.9,
            &[Pass::Low(3000.0), Pass::High(300.0)],
        ),
        Break::Dents => wave
            .noise(rng, (0.0, 0.006), 1.0, &[Pass::High(2500.0)])
            .tone((0.0, 0.12), 0.5, (1870.0, 1840.0))
            .tone((0.0, 0.08), 0.35, (3120.0, 3080.0)),
        Break::Scatters => wave
            .noise(rng, (0.0, 0.05), 1.0, &[Pass::Low(1300.0)])
            .noise(
                rng,
                (0.02, 0.08),
                0.3,
                &[Pass::High(900.0), Pass::Low(3500.0)],
            ),
    };
    wave.file(0.7)
}

fn footstep(rng: &mut DetRng, low: f32, high: f32, thud: f32) -> AudioSource {
    Wave::silence(0.2)
        .noise(rng, (0.0, 0.018), 0.8, &[Pass::Low(high), Pass::High(low)])
        .noise(
            rng,
            (0.045, 0.022),
            0.45,
            &[Pass::Low(high * 0.8), Pass::High(low)],
        )
        .tone((0.0, 0.03), thud, (120.0, 70.0))
        .file(0.5)
}

/// The recordings with this name, if there are any, or the sound made here.
fn recorded(folder: &Path, name: &str, made: AudioSource) -> Vec<AudioSource> {
    let read = |name: String| {
        let bytes = std::fs::read(folder.join(&name).with_extension("wav")).ok()?;
        // Anything else would silence the game when it is played.
        let sound = bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE");
        if !sound {
            warn!("{name}.wav is not a WAV file: it is left out");
        }
        sound.then(|| AudioSource {
            bytes: bytes.into(),
        })
    };
    let numbered = (1..).map_while(|take| {
        let name = format!("{name}_{take}");
        let there = folder.join(&name).with_extension("wav").is_file();
        there.then(|| read(name))
    });
    let mut takes: Vec<AudioSource> = read(name.to_owned())
        .into_iter()
        .chain(numbered.flatten())
        .collect();
    if takes.is_empty() {
        takes.push(made);
    }
    takes
}

/// The name of the recording of a shot against what breaks this way.
fn impact_name(breaks: Break) -> &'static str {
    match breaks {
        Break::Crumbles => "colpo_intonaco",
        Break::Chips => "colpo_pietra",
        Break::Shatters => "colpo_vetro",
        Break::Splinters => "colpo_legno",
        Break::Dents => "colpo_ferro",
        Break::Scatters => "colpo_terra",
        Break::Yields => "colpo_acqua",
    }
}

fn make(
    mut commands: Commands,
    config: Res<ClientConfig>,
    mut sources: ResMut<Assets<AudioSource>>,
) {
    let folder = config.assets_dir.join("suoni");
    let mut add = |name: &str, made: AudioSource| -> Takes {
        let takes = recorded(&folder, name, made).into_iter();
        takes.map(|take| sources.add(take)).collect()
    };
    let rng = &mut DetRng::new(0x50_4E_44);
    let breaks = [
        Break::Crumbles,
        Break::Chips,
        Break::Shatters,
        Break::Splinters,
        Break::Dents,
        Break::Scatters,
        Break::Yields,
    ];
    let steel = Wave::silence(0.9)
        .noise(rng, (0.0, 0.005), 1.0, &[Pass::High(2000.0)])
        .tone((0.0, 0.3), 0.6, (1240.0, 1230.0))
        .tone((0.0, 0.22), 0.4, (2710.0, 2700.0))
        .tone((0.0, 0.12), 0.3, (4180.0, 4170.0));
    let slide = Wave::silence(0.7).noise(
        rng,
        (0.0, 0.28),
        1.0,
        &[Pass::Low(2200.0), Pass::High(350.0)],
    );
    let bell = Wave::silence(1.4)
        .tone((0.0, 0.5), 0.6, (880.0, 880.0))
        .tone((0.0, 0.35), 0.35, (1760.0, 1760.0))
        .tone((0.0, 0.2), 0.2, (2640.0, 2640.0));
    let sounds = Sounds {
        shots: Gun::ALL
            .iter()
            .map(|gun| {
                let name = match gun {
                    Gun::Corso => "sparo_corso",
                    Gun::Pigna => "sparo_pigna",
                };
                let far = format!("{name}_lontano");
                [add(name, shot(rng, *gun)), add(&far, far_shot(rng, *gun))]
            })
            .collect(),
        empty: add("vuoto", click(rng, 2100.0, 0.6).file(0.5)),
        magazine_out: add("caricatore_fuori", click(rng, 1200.0, 1.0).file(0.6)),
        magazine_in: add("caricatore_dentro", click(rng, 800.0, 1.2).file(0.8)),
        taken: add("cambio_arma", click(rng, 600.0, 0.6).file(0.4)),
        impacts: breaks
            .iter()
            .map(|breaks| (*breaks, add(impact_name(*breaks), impact(rng, *breaks))))
            .collect(),
        steel: add("bersaglio", steel.file(0.8)),
        steps: [
            add("passo_pietra", footstep(rng, 350.0, 3200.0, 0.5)),
            add("passo_terra", footstep(rng, 120.0, 1300.0, 0.4)),
            add("passo_legno", footstep(rng, 160.0, 1800.0, 1.0)),
        ],
        slide: add("scivolata", slide.file(0.6)),
        tick: add(
            "battito",
            Wave::silence(0.12)
                .tone((0.0, 0.03), 1.0, (1500.0, 1500.0))
                .file(0.6),
        ),
        bell: add("campana", bell.file(0.7)),
        body: add(
            "corpo",
            Wave::silence(0.25)
                .tone((0.0, 0.05), 1.0, (170.0, 70.0))
                .noise(rng, (0.0, 0.03), 0.7, &[Pass::Low(1400.0)])
                .file(0.7),
        ),
        hurt: add(
            "ferito",
            Wave::silence(0.4)
                .tone((0.0, 0.1), 1.2, (120.0, 46.0))
                .noise(rng, (0.0, 0.05), 0.8, &[Pass::Low(700.0)])
                .file(0.9),
        ),
        whizz: add(
            "fischio",
            Wave::silence(0.22)
                .noise(
                    rng,
                    (0.0, 0.035),
                    1.0,
                    &[Pass::High(2200.0), Pass::Low(6500.0)],
                )
                .file(0.6),
        ),
    };
    commands.insert_resource(sounds);
}

/// From here on a shot is heard as from far away, in metres.
const FAR: f32 = 38.0;

/// Who plays the sounds of a step.
struct Voice<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    session: &'a Session,
    /// The ear of the player.
    ear: Vec3,
    /// How loud this group of sounds is.
    knob: f32,
    rng: DetRng,
}

/// Which knob a sound obeys.
fn group(event: &Event) -> Group {
    match event {
        Event::Shot { .. } | Event::Gun(..) => Group::Guns,
        // What a shot of one's own did is heard with the shot.
        Event::Range(RangeEvent::TargetHit { .. })
        | Event::Match(MatchEvent::Hurt { .. } | MatchEvent::Down { .. })
        | Event::Thing(ThingEvent::Pierced(_)) => Group::Guns,
        _ => Group::Around,
    }
}

impl Voice<'_, '_, '_> {
    /// How loud something is `far` metres away: half at `half` metres. The
    /// player underneath divides by the square of the distance, which is too
    /// much for a game: it is given back.
    fn carried(far: f32, half: f32) -> f32 {
        (far * far).max(1.0) / (1.0 + far / half).powi(2) * 2.0
    }

    fn play(&mut self, takes: &Takes, loud: f32, at: Option<Vec3>) {
        let Some(take) = self.rng.below(takes.len()).and_then(|pick| takes.get(pick)) else {
            return;
        };
        let settings = PlaybackSettings {
            mode: PlaybackMode::Despawn,
            volume: Volume::Linear(loud * self.knob),
            // Never twice exactly the same.
            speed: self.rng.between(0.94, 1.06),
            spatial: at.is_some(),
            ..default()
        };
        let place = Transform::from_translation(at.unwrap_or_default());
        self.commands
            .spawn((AudioPlayer(take.clone()), settings, place));
    }

    /// In the ears.
    fn near(&mut self, takes: &Takes, loud: f32) {
        self.play(takes, loud, None);
    }

    /// Somewhere in the city; `half` says how far it carries.
    fn there(&mut self, takes: &Takes, loud: f32, at: Vec3, half: f32) {
        let loud = loud * Self::carried(at.distance(self.ear), half);
        self.play(takes, loud, Some(at));
    }

    /// Of somebody: one's own sounds are in the ears.
    fn of(&mut self, who: Who, takes: &Takes, loud: f32, half: f32) {
        if who == PLAYER {
            self.near(takes, loud);
        } else if let Some(one) = self.session.0.fighters().get(who) {
            self.there(takes, loud, one.chest(), half);
        }
    }

    fn shot(&mut self, sounds: &Sounds, who: Who, ray: &Ray, end: Option<&Struck>) {
        let gun = self
            .session
            .0
            .fighters()
            .get(who)
            .map_or(0, |one| one.arms().held() as usize);
        if let Some([near, far]) = sounds.shots.get(gun) {
            let away = ray.from().distance(self.ear);
            let takes = if away > FAR { far } else { near };
            self.of(who, takes, 0.5, 26.0);
        }
        match end {
            Some(Struck::City(hit)) => {
                let breaks = hit.matter.breaks();
                let near = hit.point.distance(self.ear) < 40.0;
                if let Some((_, takes)) = sounds.impacts.iter().find(|(of, _)| *of == breaks)
                    && (who == PLAYER || near)
                {
                    self.there(takes, 0.4, hit.point, 14.0);
                }
                // One that passes near the head is heard.
                let gap = self.ear - ray.from();
                let along = gap.dot(ray.towards());
                let aside = (gap - ray.towards() * along).length();
                if who != PLAYER && aside < 2.2 && along > 3.0 && along < hit.distance {
                    self.near(&sounds.whizz, 0.5 - aside * 0.15);
                }
            }
            Some(Struck::Fighter { who: PLAYER, .. }) => self.near(&sounds.hurt, 0.6),
            Some(Struck::Fighter { at, .. }) => self.there(&sounds.body, 0.4, *at, 10.0),
            _ => {}
        }
    }

    fn body(&mut self, sounds: &Sounds, who: Who, stirred: Stirred) {
        match stirred {
            Stirred::Step(on) => {
                // Who creeps is not heard; who runs is heard more.
                let speed = self.session.0.fighters().get(who);
                let speed = speed.map_or(0.0, |one| one.body().speed());
                let loud = 0.03 + 0.03 * speed;
                self.of(who, &sounds.steps[footing(on)], loud, 7.0);
            }
            Stirred::Jumped => self.of(who, &sounds.steps[1], 0.12, 6.0),
            Stirred::Landed(on, speed) => {
                let loud = (speed * 0.07).min(0.6);
                self.of(who, &sounds.steps[footing(on)], loud, 7.0);
            }
            Stirred::Slid(_) => self.of(who, &sounds.slide, 0.3, 7.0),
            Stirred::Boosted => self.of(who, &sounds.slide, 0.16, 7.0),
        }
    }

    fn at_the_match(&mut self, sounds: &Sounds, event: MatchEvent) {
        match event {
            MatchEvent::Hurt {
                by: PLAYER, zone, ..
            } => {
                let loud = if zone == Zone::Head { 0.5 } else { 0.3 };
                self.near(&sounds.tick, loud);
            }
            MatchEvent::Down { who, by, .. } if by == PLAYER && who != by => {
                self.near(&sounds.steel, 0.4);
            }
            MatchEvent::Started | MatchEvent::Over => self.near(&sounds.bell, 0.5),
            _ => {}
        }
    }

    fn at_the_wheel(&mut self, sounds: &Sounds, event: DriveEvent) {
        let breaking = |wanted: Break| {
            let mut all = sounds.impacts.iter();
            all.find(|(of, _)| *of == wanted).map(|(_, takes)| takes)
        };
        match event {
            DriveEvent::Bump(Bump::Wall(speed)) => {
                let loud = (speed / 14.0).clamp(0.08, 0.9);
                self.near(&sounds.hurt, loud);
                self.near(&sounds.body, loud);
                if let Some(takes) = breaking(Break::Dents) {
                    self.near(takes, loud * 0.8);
                }
            }
            DriveEvent::Bump(Bump::Ground(speed)) => {
                self.near(&sounds.body, (speed / 9.0).clamp(0.05, 0.6));
            }
            DriveEvent::Splash => {
                self.near(&sounds.slide, 0.8);
                if let Some(takes) = breaking(Break::Yields) {
                    self.near(takes, 0.9);
                }
            }
            DriveEvent::Back | DriveEvent::Upright => self.near(&sounds.magazine_in, 0.3),
        }
    }

    /// A thing of the street is hit, falls, breaks: the sound of a shot on
    /// its matter for the crack, that of a body for the weight.
    fn in_the_street(&mut self, sounds: &Sounds, event: ThingEvent) {
        let of = |matter: Matter| {
            let mut all = sounds.impacts.iter();
            let found = all.find(|(of, _)| *of == matter.breaks());
            found.map(|(_, takes)| takes)
        };
        match event {
            ThingEvent::Knocked {
                at, matter, hard, ..
            } => {
                let loud = (hard / 16.0).clamp(0.06, 0.8);
                if let Some(takes) = of(matter) {
                    self.there(takes, loud * 0.7, at, 16.0);
                }
                if hard > 3.0 {
                    self.there(&sounds.body, loud * 0.6, at, 16.0);
                }
            }
            ThingEvent::Bent { at, matter, .. } => {
                if let Some(takes) = of(matter) {
                    self.there(takes, 0.5, at, 20.0);
                }
                self.there(&sounds.steel, 0.16, at, 20.0);
            }
            ThingEvent::Torn { at, matter, .. } => {
                if let Some(takes) = of(matter) {
                    self.there(takes, 0.7, at, 26.0);
                }
                self.there(&sounds.body, 0.7, at, 26.0);
                if matter == Matter::Iron {
                    self.there(&sounds.steel, 0.24, at, 26.0);
                }
            }
            ThingEvent::Shattered {
                at, matter, size, ..
            } => {
                // More than one piece falls.
                for late in 0..2 {
                    if let Some(takes) = of(matter) {
                        let loud = 0.35 + 0.3 * size.min(1.5) - 0.15 * late as f32;
                        self.there(takes, loud, at, 24.0);
                    }
                }
            }
            ThingEvent::Pierced(hit) => {
                if let Some(takes) = of(hit.matter) {
                    self.there(takes, 0.3, hit.point, 14.0);
                }
            }
            ThingEvent::Back { .. } => {}
        }
    }

    fn at_the_range(&mut self, sounds: &Sounds, event: RangeEvent) {
        match event {
            RangeEvent::TargetHit { part, down, .. } => {
                let loud = if part == Part::Head || down {
                    0.5
                } else {
                    0.28
                };
                self.near(&sounds.steel, loud);
            }
            RangeEvent::CountdownStarted => self.near(&sounds.tick, 0.4),
            RangeEvent::Started | RangeEvent::Ended(_) => self.near(&sounds.bell, 0.5),
        }
    }
}

fn play(
    mut commands: Commands,
    sounds: Option<Res<Sounds>>,
    (session, choices): (Res<Session>, Res<Choices>),
    mut happened: MessageReader<Happened>,
    mut chance: Local<u64>,
) {
    let Some(sounds) = sounds else { return };
    for Happened(event) in happened.read() {
        *chance += 1;
        let mut voice = Voice {
            commands: &mut commands,
            ear: session.0.body().eye(),
            session: &session,
            knob: choices.0.loudness(group(event)),
            rng: DetRng::new(*chance),
        };
        match event {
            Event::Shot { who, ray, end } => voice.shot(&sounds, *who, ray, end.as_ref()),
            Event::Gun(who, report) => {
                let takes = match report {
                    Report::Empty => &sounds.empty,
                    Report::ReloadStarted => &sounds.magazine_out,
                    Report::Reloaded => &sounds.magazine_in,
                    Report::Taken(_) => &sounds.taken,
                    Report::Fired(_) => continue,
                };
                voice.of(*who, takes, 0.45, 5.0);
            }
            Event::Body(who, stirred) => voice.body(&sounds, *who, *stirred),
            Event::Match(event) => voice.at_the_match(&sounds, *event),
            Event::Range(event) => voice.at_the_range(&sounds, *event),
            Event::Drive(event) => voice.at_the_wheel(&sounds, *event),
            Event::Thing(event) => voice.in_the_street(&sounds, *event),
        }
    }
}

/// Which footstep a matter gives: hard, soft or hollow.
fn footing(on: Matter) -> usize {
    match on {
        Matter::Earth | Matter::Gravel | Matter::Foliage | Matter::Water => 1,
        Matter::Wood | Matter::Iron | Matter::Bronze => 2,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_is_a_whole_wav_file_that_ends_in_silence() {
        let file = shot(&mut DetRng::new(1), Gun::Corso);
        let bytes: &[u8] = &file.bytes;
        assert_eq!((&bytes[..4], &bytes[8..12]), (&b"RIFF"[..], &b"WAVE"[..]));
        assert_eq!(bytes.len(), 44 + (1.1 * RATE as f32) as usize * 2);
        let samples: Vec<i16> = bytes[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|two| i16::from_le_bytes(*two))
            .collect();
        let loudest = samples
            .iter()
            .map(|sample| sample.unsigned_abs())
            .max()
            .unwrap_or(0);
        assert!(loudest > 30_000 && samples.last().is_some_and(|last| last.abs() < 60));
    }

    #[test]
    fn a_recording_takes_the_place_of_what_is_made_here() {
        let folder = std::env::temp_dir().join("3dgame-suoni-prova");
        std::fs::create_dir_all(&folder).expect("a folder");
        let made = || Wave::silence(0.1).file(1.0);
        let real = Wave::silence(0.2).file(1.0);
        std::fs::write(folder.join("vero.wav"), &real.bytes).expect("written");
        std::fs::write(folder.join("rotto.wav"), b"not a sound").expect("written");
        for take in 1..=3 {
            std::fs::write(folder.join(format!("tanti_{take}.wav")), &real.bytes).expect("written");
        }
        let found = |name| recorded(&folder, name, made());
        assert_eq!(found("vero")[0].bytes, real.bytes);
        assert_eq!(found("rotto")[0].bytes, made().bytes);
        assert_eq!(found("manca")[0].bytes, made().bytes);
        assert_eq!(found("tanti").len(), 3);
    }

    #[test]
    fn what_is_far_is_fainter_but_heard() {
        // What is left once the player underneath has divided.
        let heard = |far: f32| Voice::carried(far, 26.0) / (far * far).max(1.0);
        assert!(heard(5.0) > heard(20.0) && heard(20.0) > heard(80.0));
        assert!(heard(80.0) > 0.1, "{}", heard(80.0));
    }

    #[test]
    fn low_and_high_filters_do_what_they_say() {
        // How often neighbours differ in sign: more for higher sounds.
        let crossings = |filter| {
            let wave = Wave::silence(0.3).noise(&mut DetRng::new(5), (0.0, 9.0), 1.0, &[filter]);
            wave.0
                .windows(2)
                .filter(|pair| pair[0] * pair[1] < 0.0)
                .count()
        };
        assert!(crossings(Pass::Low(300.0)) * 3 < crossings(Pass::High(5000.0)));
    }
}
