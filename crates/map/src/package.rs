//! The folder of the package, and how its files come together.

use std::path::{Path, PathBuf};

use game_app::kept;
use game_app::ports::{City, CitySource, Glimpse, Origin, SourceError, Stage};
use game_app::scenery::Scenery;
use game_domain::solid::{Block, Solid};
use game_domain::world::World;
use serde::Deserialize;

use crate::glb::{self, Glb, GlbError, Pictures};
use crate::lights;
use crate::places::{self, Places};
use crate::walk::{self, WalkError};

/// The version of the format we read. A larger one may mean other things
/// with the same names: it is refused, not guessed.
pub const FORMAT: u32 = 1;
/// The files that are named more than once.
const SHEET: &str = "pacchetto.json";
const PLACES: &str = "luoghi.json";
const CITY: &str = "citta.glb";
/// Where the far crowns take over, when the package does not say.
const FAR_FROM: f32 = 80.0;

/// Why a folder is not a package we can read.
#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    /// A file is missing or cannot be read.
    #[error("non riesco a leggere {}: {problem}", file.display())]
    File {
        /// Which.
        file: PathBuf,
        /// Why.
        problem: std::io::Error,
    },
    /// The package is of another version.
    #[error("il pacchetto ha il formato {0}, questo gioco legge il {FORMAT}")]
    Format(u32),
    /// A table is not what the contract says.
    #[error("{file}: {problem}")]
    Table {
        /// Which.
        file: &'static str,
        /// Why.
        problem: serde_json::Error,
    },
    /// The data for walking are not.
    #[error("camminabile.json: {0}")]
    Walk(#[from] WalkError),
    /// The drawn city is not.
    #[error("{file}: {problem}")]
    Drawn {
        /// Which.
        file: &'static str,
        /// Why.
        problem: GlbError,
    },
}

#[derive(Debug, Deserialize)]
struct Sheet {
    formato: u32,
    #[serde(default)]
    commit: String,
    #[serde(default)]
    data: String,
}

#[derive(Debug, Deserialize)]
struct Trees {
    #[serde(default)]
    lontano_da_metri: Option<f32>,
}

/// A folder with the package of the map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package(pub PathBuf);

impl Package {
    /// Whether a folder looks like a package: it has its sheet.
    pub fn is_in(folder: &Path) -> bool {
        folder.join(SHEET).is_file()
    }

    fn file(&self, name: &str) -> Result<Vec<u8>, PackageError> {
        let file = self.0.join(name);
        std::fs::read(&file).map_err(|problem| PackageError::File { file, problem })
    }

    fn sheet(&self) -> Result<(Sheet, Vec<u8>), PackageError> {
        let text = self.file(SHEET)?;
        let sheet: Sheet = serde_json::from_slice(&text).map_err(table(SHEET))?;
        if sheet.formato != FORMAT {
            return Err(PackageError::Format(sheet.formato));
        }
        Ok((sheet, text))
    }

    /// The little one can say at once.
    pub fn look(&self) -> Result<Glimpse, PackageError> {
        let (sheet, text) = self.sheet()?;
        let told = places::read(&self.file(PLACES)?).map_err(table(PLACES))?;
        // The sheet has the prints of every file; and how long the city is,
        // for who puts another in the folder and leaves the old sheet.
        let size = std::fs::metadata(self.0.join(CITY)).map_or(0, |about| about.len());
        let credits = String::from_utf8_lossy(&self.file("CREDITI.md")?).into_owned();
        Ok(Glimpse {
            mark: format!("{:016x}{size:x}", kept::sum(&text)),
            places: told.places,
            start: told.start,
            origin: Origin {
                commit: sheet.commit,
                date: sheet.data,
                credits,
            },
        })
    }

    /// Reads everything.
    pub fn read(&self, say: &mut dyn FnMut(Stage)) -> Result<City, PackageError> {
        say(Stage::Reading);
        self.sheet()?;
        // What does not depend on the rest is read meanwhile.
        std::thread::scope(|scope| {
            let walkable = scope.spawn(|| -> Result<_, PackageError> {
                Ok(walk::read(&self.file("camminabile.json")?)?)
            });
            let told = places::read(&self.file(PLACES)?).map_err(table(PLACES))?;
            let (scenery, blocks, gallery) = self.drawn(&told, say)?;
            let walkable = match walkable.join() {
                Ok(walkable) => walkable?,
                Err(panic) => std::panic::resume_unwind(panic),
            };
            let solid = Solid::new(blocks);
            Ok(City {
                world: World::new(walkable, solid, told.places, told.start)
                    .with_streets(told.streets),
                scenery,
                gallery: Box::new(gallery),
            })
        })
    }

    /// The city to be seen, and what of it stops a shot.
    fn drawn(
        &self,
        told: &Places,
        say: &mut dyn FnMut(Stage),
    ) -> Result<(Scenery, Vec<Block>, Pictures), PackageError> {
        let fault = |file| move |problem| PackageError::Drawn { file, problem };
        let bytes = self.file(CITY)?;
        let city = Glb::open(&bytes).map_err(fault(CITY))?;
        // The far crowns are a help, not a need.
        let far = self.file("alberi_lontani.glb").unwrap_or_default();
        let far = Glb::open(&far).ok();
        let far_from = self
            .file("alberi.json")
            .ok()
            .and_then(|text| serde_json::from_slice::<Trees>(&text).ok())
            .and_then(|trees| trees.lontano_da_metri)
            .unwrap_or(FAR_FROM);
        // Younger than the format: an older package is simply darker.
        let lamps = match self.file("luci.json") {
            Ok(text) => lights::read(&text).map_err(table("luci.json"))?,
            Err(_) => Vec::new(),
        };
        let pieces = city.pieces().map_err(fault(CITY))?;
        let (crowns, trees) = glb::crowns(&city, far.as_ref()).map_err(fault(CITY))?;
        let surfaces = city.surfaces();
        let gallery = city.pictures(&surfaces).map_err(fault(CITY))?;

        say(Stage::Sorting);
        let blocks = glb::blocks(&pieces, &surfaces, told.bounds).map_err(fault(CITY))?;
        let scenery = Scenery {
            pieces: pieces.into_iter().map(|(_, piece)| piece).collect(),
            leaves: city.leaves(),
            surfaces,
            crowns,
            trees,
            far_from,
            lamps,
            towards_sun: told.towards_sun,
        };
        Ok((scenery, blocks, gallery))
    }
}

/// How a table that cannot be read is told.
fn table(file: &'static str) -> impl Fn(serde_json::Error) -> PackageError {
    move |problem| PackageError::Table { file, problem }
}

impl CitySource for Package {
    fn glimpse(&self) -> Result<Glimpse, SourceError> {
        self.look()
            .map_err(|problem| SourceError(problem.to_string()))
    }

    fn load(&self, say: &mut dyn FnMut(Stage)) -> Result<City, SourceError> {
        self.read(say)
            .map_err(|problem| SourceError(problem.to_string()))
    }
}
