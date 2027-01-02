//! What the player chose: how the game feels and looks, and what was played
//! last. Kept as lines `name = value` that a person can read; what is not
//! understood is left at its usual value, never an error.

use game_domain::car::tuning::Tuning;
use game_domain::mind::Level;
use game_domain::skirmish::{Format, Rules};

use crate::atlas::Atlas;
use crate::handling;
use crate::session::{Mode, Whence};

/// How the file says that one plays in the whole city.
const EVERYWHERE: &str = "*";
/// What comes, in the file, before the name of a place of one's own.
const MINE: &str = "mio: ";

/// Where one plays, by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Somewhere {
    /// A place of the map.
    Place(String),
    /// The whole city.
    Everywhere,
    /// A place of one's own.
    Mine(String),
}

impl Default for Somewhere {
    fn default() -> Self {
        Self::Place(String::new())
    }
}

impl Somewhere {
    fn read(text: &str) -> Self {
        if text == EVERYWHERE {
            Self::Everywhere
        } else if let Some(name) = text.strip_prefix(MINE) {
            Self::Mine(name.to_owned())
        } else {
            Self::Place(text.to_owned())
        }
    }

    fn write(&self) -> String {
        match self {
            Self::Place(name) => name.clone(),
            Self::Everywhere => EVERYWHERE.to_owned(),
            Self::Mine(name) => format!("{MINE}{name}"),
        }
    }

    /// Where that is; a place of one's own that is no more is looked for in
    /// the map, where it will not be found either.
    pub fn whence(&self, atlas: &Atlas) -> Whence {
        match self {
            Self::Place(name) => Whence::Place(name.clone()),
            Self::Everywhere => Whence::Everywhere,
            Self::Mine(name) => atlas.berth(name).map_or_else(
                || Whence::Place(name.clone()),
                |one| Whence::Mine(one.clone()),
            ),
        }
    }
}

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

/// How many pixels the picture has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Resolution {
    /// As many as the screen.
    #[default]
    Screen,
    /// So many across and down.
    Of(u32, u32),
}

/// The heights one chooses from, when the screen is taller.
const HEIGHTS: [u32; 6] = [720, 900, 1080, 1440, 1800, 2160];

impl Resolution {
    /// What one chooses from on a screen: the usual ones that fit in it, as
    /// wide as it is for their height, and its own. Of a screen nobody knows,
    /// those of a common one.
    pub fn choices(screen: (u32, u32)) -> Vec<Self> {
        let (wide, tall) = if screen.0 < 320 || screen.1 < 200 {
            (1920, 1080)
        } else {
            screen
        };
        let of = |height: &u32| {
            let width = (f64::from(*height) * f64::from(wide) / f64::from(tall)).round() as u32;
            // An odd number of pixels is nobody's.
            Self::Of(width + width % 2, *height)
        };
        let lower = HEIGHTS.iter().filter(|height| **height < tall);
        lower.map(of).chain([Self::Screen]).collect()
    }

    /// Which part of a screen this tall is drawn: a picture larger than it
    /// is of no use.
    pub fn part_of(self, tall: u32) -> f32 {
        match self {
            Self::Screen => 1.0,
            Self::Of(_, height) => (height as f32 / tall.max(1) as f32).min(1.0),
        }
    }

    fn read(text: &str) -> Option<Self> {
        if text == "schermo" {
            return Some(Self::Screen);
        }
        let (wide, tall) = text.split_once('x')?;
        let (wide, tall) = (wide.trim().parse().ok()?, tall.trim().parse().ok()?);
        let sound = (320..=16_384).contains(&wide) && (200..=16_384).contains(&tall);
        sound.then_some(Self::Of(wide, tall))
    }

    fn write(self) -> String {
        match self {
            Self::Screen => "schermo".to_owned(),
            Self::Of(wide, tall) => format!("{wide}x{tall}"),
        }
    }
}

/// How many of the pixels of the picture are drawn, for who wants to go
/// faster than it allows: the rest is made up.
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
    /// Around the city in a car.
    Drive,
    /// With a gun, against somebody.
    #[default]
    Shooter,
    /// Around the city on foot.
    Explore,
}

/// Against whom one shoots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foes {
    /// Silhouettes that stand still.
    Targets,
    /// Fighters, this good.
    Fighters(Level),
}

impl Default for Foes {
    fn default() -> Self {
        Self::Fighters(Level::default())
    }
}

impl Foes {
    /// From the easiest.
    pub const ALL: [Self; 4] = [
        Self::Targets,
        Self::Fighters(Level::Easy),
        Self::Fighters(Level::Normal),
        Self::Fighters(Level::Hard),
    ];
}

/// What one hears, in groups that each have a knob.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    /// The engine of the car, its tyres, the road.
    Engine,
    /// Shots, what they hit, the hands on the guns.
    Guns,
    /// Steps, bumps, things that fall, the bells of a match.
    Around,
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
    pub const ALL: [Self; 3] = [Self::Drive, Self::Shooter, Self::Explore];
}

/// Every way to fight.
pub const FORMATS: [Format; 2] = [Format::Everyone, Format::Sides];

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

    /// Turns it so far: from 0 to 1.
    pub fn set_part(&mut self, part: f32) {
        self.set(self.least + (self.most - self.least) * part.clamp(0.0, 1.0));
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
    /// How loud everything is, from 0 to 1.
    pub volume: Dial,
    /// How loud each group of sounds is, of that: engine, guns, the rest.
    pub engine: Dial,
    /// See `engine`.
    pub guns: Dial,
    /// See `engine`.
    pub around: Dial,
    /// Rendering quality.
    pub quality: Quality,
    /// How many pixels the picture has.
    pub resolution: Resolution,
    /// How many of them are drawn.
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
    /// Against whom one shoots.
    pub foes: Foes,
    /// Who fights whom.
    pub format: Format,
    /// Where one plays.
    pub place: Somewhere,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mouse: Dial::new(1.0, 0.2, 4.0, 0.1),
            view: Dial::new(90.0, 70.0, 110.0, 2.0),
            volume: Dial::new(0.8, 0.0, 1.0, 0.05),
            engine: Dial::new(1.0, 0.0, 1.0, 0.05),
            guns: Dial::new(1.0, 0.0, 1.0, 0.05),
            around: Dial::new(1.0, 0.0, 1.0, 0.05),
            quality: Quality::default(),
            resolution: Resolution::default(),
            pixels: Pixels::default(),
            vsync: true,
            fullscreen: true,
            hour: Hour::default(),
            motor: Motor::default(),
            tuning: Tuning::default(),
            play: Play::default(),
            foes: Foes::default(),
            format: Format::default(),
            place: Somewhere::default(),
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
const PLAYS: [&str; 3] = ["guida", "sparatutto", "esplora"];
const FOES: [&str; 4] = ["bersagli", "facili", "normali", "difficili"];
const FORMAT_NAMES: [&str; 2] = ["tutti", "squadre"];

fn named<T: Copy>(all: &[T], names: &[&str], name: &str) -> Option<T> {
    let place = names.iter().position(|one| *one == name)?;
    all.get(place).copied()
}

impl Settings {
    /// What used to be a mode is now a choice of the shooter; `false` for a
    /// name that was none.
    fn read_old_play(&mut self, name: &str) -> bool {
        match name {
            "tutti" => self.format = Format::Everyone,
            "squadre" => self.format = Format::Sides,
            "poligono" => self.foes = Foes::Targets,
            _ => return false,
        }
        self.play = Play::Shooter;
        true
    }

    /// Reads what [`write`](Self::write) wrote, or what a person changed of it.
    pub fn read(text: &str) -> Self {
        let mut read = Self::default();
        let mut old_play = None;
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
                "volume_motore" => read.engine.set(number()),
                "volume_armi" => read.guns.set(number()),
                "volume_ambiente" => read.around.set(number()),
                "grafica" => {
                    read.quality = named(&Quality::ALL, &QUALITIES, value).unwrap_or_default();
                }
                // It used to be what is now `scala`.
                "risoluzione" => match Resolution::read(value) {
                    Some(resolution) => read.resolution = resolution,
                    None => read.pixels = Pixels::read(value).unwrap_or(read.pixels),
                },
                "scala" => read.pixels = Pixels::read(value).unwrap_or_default(),
                // It was called `vsync`, and was off for everybody.
                "sincronia" => read.vsync = yes.unwrap_or(read.vsync),
                "schermo_intero" => read.fullscreen = yes.unwrap_or(read.fullscreen),
                "ora" => read.hour = named(&Hour::ALL, &HOURS, value).unwrap_or_default(),
                "motore" => {
                    read.motor = named(&Motor::ALL, &MOTORS, value).unwrap_or_default();
                }
                "gioco" => match named(&Play::ALL, &PLAYS, value) {
                    Some(play) => read.play = play,
                    None => old_play = Some(value),
                },
                "avversari" => {
                    read.foes = named(&Foes::ALL, &FOES, value).unwrap_or_default();
                }
                "scontro" => {
                    read.format = named(&FORMATS, &FORMAT_NAMES, value).unwrap_or_default();
                }
                "luogo" => read.place = Somewhere::read(value),
                // How the car drives is among the others, a line for every knob.
                _ => {
                    handling::read_line(line, &mut read.tuning);
                }
            }
        }
        // Last: the other lines of an old file do not know of it.
        if let Some(name) = old_play {
            read.read_old_play(name);
        }
        read
    }

    /// How loud a group of sounds is, before the knob of all of them. As
    /// ears hear it: half the way is half as loud.
    pub fn loudness(&self, of: Sound) -> f32 {
        let dial = match of {
            Sound::Engine => &self.engine,
            Sound::Guns => &self.guns,
            Sound::Around => &self.around,
        };
        dial.get() * dial.get()
    }

    /// Lines to keep.
    pub fn write(&self) -> String {
        let yes = |value| if value { "si" } else { "no" };
        format!(
            "mouse = {:.1}\nvisuale = {:.0}\nvolume = {:.2}\nvolume_motore = {:.2}\nvolume_armi = {:.2}\n\
             volume_ambiente = {:.2}\ngrafica = {}\nrisoluzione = {}\nscala = {}\nsincronia = {}\n\
             schermo_intero = {}\nora = {}\nmotore = {}\ngioco = {}\navversari = {}\nscontro = {}\n\
             luogo = {}\n{}",
            self.mouse.get(),
            self.view.get(),
            self.volume.get(),
            self.engine.get(),
            self.guns.get(),
            self.around.get(),
            QUALITIES[index_in(&Quality::ALL, &self.quality)],
            self.resolution.write(),
            self.pixels.write(),
            yes(self.vsync),
            yes(self.fullscreen),
            HOURS[index_in(&Hour::ALL, &self.hour)],
            MOTORS[index_in(&Motor::ALL, &self.motor)],
            PLAYS[index_in(&Play::ALL, &self.play)],
            FOES[index_in(&Foes::ALL, &self.foes)],
            FORMAT_NAMES[index_in(&FORMATS, &self.format)],
            self.place.write(),
            handling::lines(&self.tuning),
        )
    }

    /// The mode these choices ask for.
    pub fn mode(&self) -> Mode {
        match (self.play, self.foes) {
            (Play::Drive, _) => Mode::Drive,
            (Play::Explore, _) => Mode::Walk,
            (Play::Shooter, Foes::Targets) => Mode::Range,
            (Play::Shooter, Foes::Fighters(level)) => {
                Mode::Skirmish(if self.place == Somewhere::Everywhere {
                    Rules::across(self.format, level)
                } else {
                    Rules::usual(self.format, level)
                })
            }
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
            play: Play::Explore,
            foes: Foes::Targets,
            format: Format::Sides,
            resolution: Resolution::Of(2560, 1440),
            pixels: Pixels::Part(75),
            place: Somewhere::Mine("Arco d'Augusto".to_owned()),
            ..Settings::default()
        };
        settings.mouse.turn(5);
        settings.view.turn(-3);
        settings.volume.set(0.31);
        settings.engine.set(0.5);
        settings.guns.set(0.0);
        settings.around.set(0.75);
        let back = Settings::read(&settings.write());
        assert_eq!(back.write(), settings.write());
        assert_eq!((back.quality, back.place), (Quality::Low, settings.place));
        assert_eq!(back.motor, Motor::Boxer);
        assert_eq!((back.play, back.foes), (Play::Explore, Foes::Targets));
        assert_eq!(
            (back.format, back.pixels),
            (Format::Sides, Pixels::Part(75))
        );
        assert_eq!(back.resolution, Resolution::Of(2560, 1440));
        assert_eq!(back.around, settings.around);
        assert_eq!(back.guns.get(), 0.0);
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
        assert_eq!(next_of(&Play::ALL, Play::Drive, -1), Play::Explore);
    }

    #[test]
    fn the_choices_of_older_games_are_still_understood() {
        let old = |play: &str| {
            let text = format!(
                "mouse = 1.5\nvolume = 0.60\nrisoluzione = 85\nmotore = sei\ngioco = {play}\n\
                 avversari = facili\nluogo = Piazza Cavour\n"
            );
            Settings::read(&text)
        };
        let easy = Foes::Fighters(Level::Easy);
        for (name, play, foes, format) in [
            ("tutti", Play::Shooter, easy, Format::Everyone),
            ("squadre", Play::Shooter, easy, Format::Sides),
            ("poligono", Play::Shooter, Foes::Targets, Format::Everyone),
            ("guida", Play::Drive, easy, Format::Everyone),
            ("scacchi", Play::default(), easy, Format::Everyone),
        ] {
            let read = old(name);
            assert_eq!((read.play, read.foes, read.format), (play, foes, format));
            assert_eq!(read.place, Somewhere::Place("Piazza Cavour".to_owned()));
            assert_eq!(read.pixels, Pixels::Part(85), "it was a percentage");
            assert_eq!(read.resolution, Resolution::Screen);
            assert_eq!((read.volume.get(), read.engine.get()), (0.6, 1.0));
            assert_eq!(Settings::read(&read.write()), read);
        }
        assert_eq!(
            Settings::read("luogo = *").place,
            Somewhere::Everywhere,
            "as it always was"
        );
        assert_eq!(Settings::read("risoluzione = auto").pixels, Pixels::Auto);
    }

    #[test]
    fn opponents_are_only_in_the_shooter() {
        let mut settings = Settings::default();
        for (play, foes) in Play::ALL
            .into_iter()
            .flat_map(|play| Foes::ALL.map(|foes| (play, foes)))
        {
            (settings.play, settings.foes) = (play, foes);
            let armed = matches!(settings.mode(), Mode::Skirmish(_) | Mode::Range);
            assert_eq!(armed, play == Play::Shooter);
        }
        (settings.play, settings.foes) = (Play::Shooter, Foes::Targets);
        assert_eq!(settings.mode(), Mode::Range);
        settings.foes = Foes::Fighters(Level::Hard);
        settings.format = Format::Sides;
        settings.place = Somewhere::Everywhere;
        let Mode::Skirmish(rules) = settings.mode() else {
            panic!("a match")
        };
        assert_eq!(rules, Rules::across(Format::Sides, Level::Hard));
    }

    #[test]
    fn resolutions_are_those_that_fit_in_the_screen() {
        let of = |wide, tall| Resolution::Of(wide, tall);
        let usual = [of(1280, 720), of(1600, 900), of(1920, 1080)];
        let screen = Resolution::Screen;
        assert_eq!(
            Resolution::choices((2560, 1440)),
            [&usual[..], &[screen]].concat()
        );
        assert_eq!(Resolution::choices((1920, 1080)).len(), 3);
        assert_eq!(Resolution::choices((3840, 2160))[4], of(3200, 1800));
        // As wide as the screen, or the picture would be squeezed.
        assert_eq!(Resolution::choices((3440, 1440))[2], of(2580, 1080));
        assert_eq!(Resolution::choices((0, 0)).len(), 3, "nobody knows it");
        assert_eq!(Resolution::choices((1024, 600)), [screen]);
        assert_eq!(of(1920, 1080).part_of(1440), 0.75);
        assert_eq!(
            (of(3840, 2160).part_of(1080), screen.part_of(0)),
            (1.0, 1.0)
        );
        assert_eq!(Resolution::read("12x9"), None);
    }

    #[test]
    fn a_place_of_ones_own_is_found_in_the_atlas() {
        use crate::atlas::{Berth, Stand};
        let stand = Stand {
            at: glam::Vec2::ONE,
            height: 0.0,
            yaw: 0.0,
        };
        let berth = Berth::new("Casa", stand).expect("a place");
        let mut atlas = Atlas::default();
        atlas.add(&berth);
        let mine = |name: &str| Somewhere::Mine(name.to_owned()).whence(&atlas);
        assert_eq!(mine("Casa"), Whence::Mine(berth));
        assert_eq!(mine("Mare"), Whence::from("Mare"));
        assert_eq!(Somewhere::Everywhere.whence(&atlas), Whence::Everywhere);
    }

    #[test]
    fn half_a_knob_is_half_as_loud_for_the_ears() {
        let mut settings = Settings::default();
        assert_eq!(settings.loudness(Sound::Engine), 1.0);
        settings.guns.set(0.5);
        assert_eq!(settings.loudness(Sound::Guns), 0.25);
        settings.around.set(0.0);
        assert_eq!(settings.loudness(Sound::Around), 0.0);
    }
}
