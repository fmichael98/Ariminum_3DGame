//! What the game needs from outside.

use game_domain::world::{Place, World};
use glam::Vec2;
use thiserror::Error;

use crate::scenery::{Picture, Scenery};

/// What a source is busy with, for who waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Reading the files.
    Reading,
    /// Sorting the triangles for the shots.
    Sorting,
}

/// Why a city could not be had: words for the player.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0}")]
pub struct SourceError(pub String);

/// Which version of something one is looking at. What is not known is empty.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Version {
    /// The branch it was made from.
    pub branch: String,
    /// The commit.
    pub commit: String,
    /// When it was made.
    pub date: String,
}

/// Where a map comes from.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Origin {
    /// What it was made from, and when.
    pub version: Version,
    /// Sources and licences, as the package tells them.
    pub credits: String,
}

/// What is known of a city at once, before it is read.
#[derive(Debug, Clone, PartialEq)]
pub struct Glimpse {
    /// A short word that changes whenever anything of the map does; it can
    /// be the name of a folder.
    pub mark: String,
    /// The places with a name.
    pub places: Vec<Place>,
    /// A good place to begin.
    pub start: Vec2,
    /// Where it comes from.
    pub origin: Origin,
}

/// The pictures of the surfaces of a city. They come one at a time, to
/// whoever needs them, on any thread: decoding them all takes seconds.
pub trait Gallery: core::fmt::Debug + Send + Sync {
    /// How many there are.
    fn count(&self) -> usize;
    /// One of them, with its smaller copies. Slow.
    fn picture(&self, index: usize) -> Result<Picture, SourceError>;
}

/// A city ready to be played in and drawn.
#[derive(Debug)]
pub struct City {
    /// For the rules.
    pub world: World,
    /// For the eyes.
    pub scenery: Scenery,
    /// Its pictures.
    pub gallery: Box<dyn Gallery>,
}

/// Gives a city.
pub trait CitySource: Send + Sync {
    /// The little one can say of it at once.
    fn glimpse(&self) -> Result<Glimpse, SourceError>;
    /// Reads it. Slow: `say` is told what is being done.
    fn load(&self, say: &mut dyn FnMut(Stage)) -> Result<City, SourceError>;
}

/// Keeps a few lines of text between a game and the next.
pub trait Drawer: Send + Sync {
    /// What was kept, if anything.
    fn read(&self) -> Option<String>;
    /// Keeps this instead.
    fn write(&self, text: &str) -> Result<(), SourceError>;
}

/// A folder one can find, with small files to look at, change and send.
pub trait Folder: Send + Sync {
    /// Keeps a file on one of its shelves; says where it is, as one would
    /// write it.
    fn keep(&self, shelf: &str, name: &str, text: &str) -> Result<String, SourceError>;
    /// The names of what is on a shelf, in order.
    fn names(&self, shelf: &str) -> Vec<String>;
    /// What a file says.
    fn take(&self, shelf: &str, name: &str) -> Option<String>;
}

/// Shelves for what has been worked out and can be again. Nothing here is
/// precious: what cannot be read is not there.
pub trait Larder: Send + Sync {
    /// What was put on a shelf with a name.
    fn take(&self, shelf: &str, name: &str) -> Option<Vec<u8>>;
    /// Puts something there, whole or not at all.
    fn put(&self, shelf: &str, name: &str, bytes: &[u8]) -> Result<(), SourceError>;
    /// Throws away every other shelf.
    fn keep_only(&self, shelf: &str);
}
