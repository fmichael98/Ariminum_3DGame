//! What the player chose: how the game feels and looks, and what was played
//! last. Kept as lines `name = value` that a person can read; what is not
//! understood is left at its usual value, never an error.

use game_domain::car::tuning::Tuning;
use game_domain::mind::Level;
use game_domain::skirmish::{Field, Format, Rules};

use crate::handling;
use crate::session::Mode;

/// The place that is every place: a match in the whole city.
pub const EVERYWHERE: &str = "*";

/// Rendering quality: a few presets instead of a dozen switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quality {
    /// For weak or software GPUs: a plain sky, no shadows.
    Low,
    /// A real sky, shadows.
    Medium,
    /// Everything: longer and sharper shadows, ambient occlusion, contact
    /// shadows, temporal anti-aliasing.
    #[default]
    High,
}

/// How many of the pixels of the screen are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pixels {
    /// As many as the card can, to be as quick as the screen.
    #[default]
    Auto,
    /// This part of each side, in hundredths.
    Part(u8),
}

impl Pixels {
    /// What one chooses from.
    pub const ALL: [Self; 6] = [
        Self::Auto,
        Self::Part(100),
        Self::Part(85),
        Self::Part(75),
        Self::Part(67),
        Self::Part(50),
    ];

    fn read(text: &str) -> Option<Self> {
        if text == "auto" {
            return Some(Self::Auto);
        }
        let part = text.parse().ok()?;
        (25..=100).contains(&part).then_some(Self::Part(part))
    }

    fn write(self) -> String {
        match self {
            Self::Auto => "auto".to_owned(),
            Self::Part(part) => part.to_string(),
        }
    }
}

/// The hour the game is played at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hour {
    /// Moon, lamps, lit windows.
    #[default]
    Night,
    /// A summer morning.
    Day,
}

/// The voice of the engine of the car: some to choose from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Motor {
    /// A light rumble.
    #[default]
    Rumble,
    /// A real car, recorded.
    Recorded,
    /// Four cylinders, two on each side.
    Boxer,
    /// Six in a row.
    Six,
}

impl Motor {
    /// Every one.
    pub const ALL: [Self; 4] = [Self::Rumble, Self::Recorded, Self::Boxer, Self::Six];
}

/// What is played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Play {
    /// A match, everybody for themselves.
    #[default]
    Everyone,
    /// A match, two sides.
    Sides,
    /// The shooting range.
    Range,
    /// Around the city in a car.
    Drive,
}

impl Quality {
    /// From the poorest to the best.
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];
}

impl Hour {
    /// Both.
    pub const ALL: [Self; 2] = [Self::Night, Self::Day];
}

impl Play {
    /// Every one.
    pub const ALL: [Self; 4] = [Self::Everyone, Self::Sides, Self::Range, Self::Drive];
}

/// The levels, from the easiest.
pub const LEVELS: [Level; 3] = [Level::Easy, Level::Normal, Level::Hard];

/// A number between two others, that moves by even steps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dial {
    value: f32,
    least: f32,
    most: f32,
    step: f32,
}

impl Dial {
    const fn new(value: f32, least: f32, most: f32, step: f32) -> Self {
        Self {
            value,
            least,
            most,
            step,
        }
    }

    /// Where it is.
    pub fn get(&self) -> f32 {
        self.value
    }

    /// Puts it as near as it goes; nonsense leaves it where it is.
    pub fn set(&mut self, value: f32) {
        if value.is_finite() {
            let steps = ((value - self.least) / self.step).round();
            self.value = (self.least + steps * self.step).clamp(self.least, self.most);
        }
    }

    /// Turns it by some steps.
    pub fn turn(&mut self, steps: i32) {
        self.set(self.value + self.step * steps as f32);
    }

    /// How far it is turned: from 0 to 1.
    pub fn part(&self) -> f32 {
        (self.value - self.least) / (self.most - self.least)
    }
}

/// See the [module docs](self).
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// How fast the mouse turns the view; 1 is the usual.
    pub mouse: Dial,
    /// How wide one sees from side to side, in degrees on a 16:9 screen.
    pub view: Dial,
    /// How loud, from 0 to 1.
    pub volume: Dial,
    /// Rendering quality.
    pub quality: Quality,
    /// How many pixels are drawn.
    pub pixels: Pixels,
    /// Wait for the screen before showing a frame.
    pub vsync: bool,
    /// The whole screen instead of a window.
    pub fullscreen: bool,
    /// The hour of the day.
    pub hour: Hour,
    /// The voice of the engine.
    pub motor: Motor,
    /// How the car drives.
    pub tuning: Tuning,
    /// What is played.
    pub play: Play,
    /// How good the opponents are.
    pub level: Level,
    /// The named place one plays at.
    pub place: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mouse: Dial::new(1.0, 0.2, 4.0, 0.1),
            view: Dial::new(90.0, 70.0, 110.0, 2.0),
            volume: Dial::new(0.8, 0.0, 1.0, 0.05),
            quality: Quality::default(),
            pixels: Pixels::default(),
            vsync: true,
            fullscreen: true,
            hour: Hour::default(),
            motor: Motor::default(),
            tuning: Tuning::default(),
            play: Play::default(),
            level: Level::default(),
            place: String::new(),
        }
    }
}

fn index_in<T: PartialEq>(all: &[T], one: &T) -> usize {
    all.iter().position(|other| other == one).unwrap_or(0)
}

/// The one after, or before, going around.
pub fn next_of<T: Copy + PartialEq>(all: &[T], now: T, steps: i32) -> T {
    let place = index_in(all, &now) as i32 + steps;
    all.get(place.rem_euclid(all.len().max(1) as i32) as usize)
        .copied()
        .unwrap_or(now)
}

const QUALITIES: [&str; 3] = ["bassa", "media", "alta"];
const HOURS: [&str; 2] = ["notte", "giorno"];
const MOTORS: [&str; 4] = ["rombo", "registrato", "boxer", "sei"];
const PLAYS: [&str; 4] = ["tutti", "squadre", "poligono", "guida"];
const LEVEL_NAMES: [&str; 3] = ["facili", "normali", "difficili"];

fn named<T: Copy>(all: &[T], names: &[&str], name: &str) -> Option<T> {
    let place = names.iter().position(|one| *one == name)?;
    all.get(place).copied()
}

impl Settings {
    /// Reads what [`write`](Self::write) wrote, or what a person changed of it.
    pub fn read(text: &str) -> Self {
        let mut read = Self::default();
        for line in text.lines() {
            let Some((name, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            let number = || value.parse::<f32>().unwrap_or(f32::NAN);
            let yes = match value {
                "si" | "sì" => Some(true),
                "no" => Some(false),
                _ => None,
            };
            match name.trim() {
                "mouse" => read.mouse.set(number()),
                "visuale" => read.view.set(number()),
                "volume" => read.volume.set(number()),
                "grafica" => {
                    read.quality = named(&Quality::ALL, &QUALITIES, value).unwrap_or_default();
                }
                "risoluzione" => read.pixels = Pixels::read(value).unwrap_or_default(),
                // It was called `vsync`, and was off for everybody.
                "sincronia" => read.vsync = yes.unwrap_or(read.vsync),
                "schermo_intero" => read.fullscreen = yes.unwrap_or(read.fullscreen),
                "ora" => read.hour = named(&Hour::ALL, &HOURS, value).unwrap_or_default(),
                "motore" => {
                    read.motor = named(&Motor::ALL, &MOTORS, value).unwrap_or_default();
                }
                "gioco" => read.play = named(&Play::ALL, &PLAYS, value).unwrap_or_default(),
                "avversari" => {
                    read.level = named(&LEVELS, &LEVEL_NAMES, value).unwrap_or_default();
                }
                "luogo" => value.clone_into(&mut read.place),
                // How the car drives is among the others, a line for every knob.
                _ => {
                    handling::read_line(line, &mut read.tuning);
                }
            }
        }
        read
    }

    /// Lines to keep.
    pub fn write(&self) -> String {
        let yes = |value| if value { "si" } else { "no" };
        format!(
            "mouse = {:.1}\nvisuale = {:.0}\nvolume = {:.2}\ngrafica = {}\nrisoluzione = {}\nsincronia = {}\n\
             schermo_intero = {}\nora = {}\nmotore = {}\ngioco = {}\navversari = {}\nluogo = {}\n{}",
            self.mouse.get(),
            self.view.get(),
            self.volume.get(),
            QUALITIES[index_in(&Quality::ALL, &self.quality)],
            self.pixels.write(),
            yes(self.vsync),
            yes(self.fullscreen),
            HOURS[index_in(&Hour::ALL, &self.hour)],
            MOTORS[index_in(&Motor::ALL, &self.motor)],
            PLAYS[index_in(&Play::ALL, &self.play)],
            LEVEL_NAMES[index_in(&LEVELS, &self.level)],
            self.place,
            handling::lines(&self.tuning),
        )
    }

    /// The mode these choices ask for.
    pub fn mode(&self) -> Mode {
        let field = if self.place == EVERYWHERE {
            Field::City
        } else {
            Field::Square
        };
        let rules = |format| Rules {
            field,
            ..Rules::usual(format, self.level)
        };
        match self.play {
            Play::Everyone => Mode::Skirmish(rules(Format::Everyone)),
            Play::Sides => Mode::Skirmish(rules(Format::Sides)),
            Play::Range => Mode::Range,
            Play::Drive => Mode::Drive,
        }
    }
}

#[cfg(test)]
mod tests {
    use game_domain::car::tuning::Preset;

    use super::*;

    #[test]
    fn what_is_written_is_read_back() {
        let mut settings = Settings {
            quality: Quality::Low,
            vsync: true,
            fullscreen: false,
            hour: Hour::Day,
            motor: Motor::Boxer,
            tuning: Tuning::of(Preset::Real),
            play: Play::Sides,
            level: Level::Hard,
            place: "Arco d'Augusto".to_owned(),
            ..Settings::default()
        };
        settings.mouse.turn(5);
        settings.view.turn(-3);
        settings.volume.set(0.31);
        let back = Settings::read(&settings.write());
        assert_eq!(back.write(), settings.write());
        assert_eq!((back.quality, back.place), (Quality::Low, settings.place));
        assert_eq!(back.motor, Motor::Boxer);
        assert_eq!(back.tuning.preset(), Some(Preset::Real));
        assert!((back.mouse.get() - 1.5).abs() < 1e-5);
    }

    #[test]
    fn nonsense_leaves_the_usual() {
        let odd = "mouse = veloce\nvolume = 900\ngrafica = stupenda\nche cosa?\nvsync = forse";
        let read = Settings::read(odd);
        let usual = Settings::default();
        assert_eq!(read.mouse, usual.mouse);
        assert_eq!(read.volume.get(), 1.0);
        assert_eq!((read.quality, read.vsync), (usual.quality, usual.vsync));
        assert_eq!(read.hour, Hour::Night, "it is played at night");
    }

    #[test]
    fn choices_go_around() {
        assert_eq!(next_of(&Hour::ALL, Hour::Day, 1), Hour::Night);
        assert_eq!(next_of(&Play::ALL, Play::Everyone, -1), Play::Drive);
    }
}
