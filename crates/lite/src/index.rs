//! The sheet of the light city: which files there are, and what one needs to
//! know before asking for them.

use serde::{Deserialize, Serialize};

/// The version of the sheet: page and data travel together, and a browser
/// may still have one of the two from before.
pub const VERSION: u32 = 1;

fn first() -> u32 {
    1
}

/// A file, by the name it is asked for with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    /// Its name: it changes with what is inside, so that it is kept for good.
    pub name: String,
    /// Its length in bytes, as it is used.
    pub bytes: usize,
}

/// How a surface looks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Look {
    /// Its name.
    pub name: String,
    /// Multiplies the picture (linear).
    pub base: [f32; 4],
    /// Its colour from afar, `base` included (linear).
    pub mean: [f32; 3],
    /// How rough it is.
    pub roughness: f32,
    /// `whole`, `cut` (leaves) or `film` (dirt on a wall).
    pub cover: String,
    /// The picture.
    pub picture: Option<File>,
}

/// A part of the city.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    /// Its name in the package of the map.
    pub name: String,
    /// Its file.
    pub file: File,
    /// The box around it, in the world.
    pub low: [f32; 3],
    /// The opposite corner.
    pub high: [f32; 3],
    /// Its triangles.
    pub triangles: usize,
    /// Which trees of the table are its own: the first, and how many.
    pub trees: [usize; 2],
}

/// A place one can begin from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    /// Its name.
    pub name: String,
    /// Where it is, on the plan.
    pub at: [f32; 2],
    /// Where one appears, on the plan.
    pub from: [f32; 2],
    /// Whether there is room for targets.
    pub range: bool,
    /// Whether there is a street for the car.
    pub street: bool,
    /// Whether there is room for a match.
    pub arena: bool,
}

/// The city from above.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    /// The picture.
    pub file: File,
    /// Its north-west corner, on the plan.
    pub corner: [f32; 2],
    /// How much it covers, in metres.
    pub metres: [f32; 2],
}

/// See the [module docs](self).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Index {
    /// [`VERSION`].
    pub version: u32,
    /// The commit of the map.
    pub commit: String,
    /// When the package of the map was made.
    pub date: String,
    /// The version of that package: a game that reads another does not open
    /// it. Sheets made before this was written are of the first.
    #[serde(default = "first")]
    pub package: u32,
    /// The credits of the map, whole.
    pub credits: String,
    /// Unit direction towards the sun.
    pub sun: [f32; 3],
    /// How things look.
    pub looks: Vec<Look>,
    /// The parts of the city.
    pub zones: Vec<Zone>,
    /// All of them from some way off, two skins each: the ground first, then
    /// the rest. Both have the name of the zone.
    pub middle: File,
    /// All of them from afar: a skin each, with the name of the zone.
    pub far: File,
    /// The lawn up to the horizon.
    pub horizon: File,
    /// The crowns of the trees: near and far, in turns.
    pub crowns: File,
    /// The look of the crowns.
    pub leaves: Option<usize>,
    /// The table of the trees: eleven f32 each, crown, place (3), turn (4)
    /// and size (3).
    pub trees: File,
    /// What one walks on and bumps into, as the map gives it.
    pub walk: File,
    /// Places and streets, as the map gives them.
    pub places: File,
    /// Where one begins from.
    pub spots: Vec<Spot>,
    /// The city from above.
    pub plan: Plan,
}
