//! How the client was asked to run.

use std::path::PathBuf;

use bevy::prelude::Resource;
use game_app::ports::Version;
use game_app::reel::Tape;
pub use game_app::settings::{Hour, Play, Quality, Settings};

/// Where the game is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowChoice {
    /// Borderless full screen on the current monitor.
    Fullscreen,
    /// A window of the given size in logical pixels.
    Windowed {
        /// Width.
        width: u32,
        /// Height.
        height: u32,
    },
}

/// Where to stand and where to look, for pictures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewpoint {
    /// Metres east of the origin of the map.
    pub east: f32,
    /// Metres north of it.
    pub north: f32,
    /// Compass bearing faced, in degrees.
    pub bearing: f32,
    /// Degrees looking up (+) or down (−).
    pub pitch: f32,
    /// Only for pictures: the eyes stay still this many metres over the
    /// ground, with nothing in the hands and nothing written.
    pub above: Option<f32>,
}

/// Pictures taken without a person: the game draws a fixed number of frames
/// per second of game time, however slow the machine, plays a small script,
/// saves a picture at each requested moment and quits.
#[derive(Debug, Clone, PartialEq)]
pub struct Capture {
    /// Folder the pictures are written to (created if missing).
    pub folder: PathBuf,
    /// Moments to capture, in seconds since the city appeared, ascending.
    pub at_seconds: Vec<f32>,
    /// Frames drawn per second of game time.
    pub frames_per_second: u32,
    /// What the hands do meanwhile.
    pub script: Script,
    /// The page that is open, if one is.
    pub page: Option<Leaf>,
}

/// A page to take a picture of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leaf {
    /// The menu, or the pause while one plays.
    First,
    /// The sounds.
    Sound,
    /// The picture.
    Picture,
    /// Hands and car.
    Hands,
    /// The places of one's own.
    Places,
    /// The name of a new one.
    Name,
    /// The large map.
    Map,
    /// The same, from as high as one goes.
    WholeMap,
    /// The sources.
    Credits,
}

/// What somebody does while pictures are taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Script {
    /// Stands still.
    #[default]
    Look,
    /// Fires from the hip.
    Fire,
    /// Aims and fires.
    Aim,
    /// Fires a dozen rounds and waits: the marks are left to look at.
    Burst,
    /// Takes the pistol and aims.
    Pistol,
    /// Fires once and changes the magazine.
    Reload,
    /// Starts a run at the range and looks at it.
    Run,
    /// Walks around, looks for somebody and shoots: a match with nobody at
    /// the keys.
    Bot,
    /// Looks at the first opponent from near by, all the time.
    Watch,
    /// Drives along the streets.
    Drive,
    /// Brake and gas together, the wheel all over: round the front wheels.
    Burn,
    /// At full speed, whatever there is ahead.
    Crash,
    /// Round a bend.
    Bend,
    /// A bend taken with the hand brake, and the slide held with the gas.
    Slide,
    /// Backwards for a while, then ahead again.
    Back,
    /// Along the streets, looking behind.
    Behind,
    /// Thrown over at the start: how it rolls and lies there.
    Over,
    /// Drives along the streets with the panel of the tuning open, and then
    /// keeps the last moments.
    Tune,
    /// On foot straight ahead, whatever there is.
    Walk,
    /// A long jump ahead, on what is there, and a few steps on it.
    Climb,
    /// Flies ahead and up, faster than usual.
    Fly,
}

/// What the player chose, while the game runs.
#[derive(Debug, Clone, PartialEq, Resource)]
pub struct Choices(pub Settings);

/// Everything the composition root decides for the client.
#[derive(Debug, Clone, PartialEq, Resource)]
pub struct ClientConfig {
    /// Folder with `fonts/`.
    pub assets_dir: PathBuf,
    /// Window or full screen.
    pub window: WindowChoice,
    /// Which version of the game this is.
    pub version: Version,
    /// What the player chose the last time, or on the command line.
    pub settings: Settings,
    /// Start playing at once, without the menu.
    pub straight_in: bool,
    /// Let the card skip what is behind a house.
    pub skip_hidden: bool,
    /// The seed of the game.
    pub seed: u64,
    /// Where to stand at the start; default: where the range is shot from.
    pub viewpoint: Option<Viewpoint>,
    /// Automated pictures.
    pub capture: Option<Capture>,
    /// A drive to be made again, instead of playing.
    pub replay: Option<Tape>,
}
