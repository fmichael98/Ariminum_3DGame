//! The folder of the package, and how its files come together.

use std::path::{Path, PathBuf};

use game_app::ports::{City, CitySource, Origin, SourceError, Stage};
use game_app::scenery::Scenery;
use game_domain::solid::Solid;
use game_domain::world::World;
use serde::Deserialize;

use crate::glb::{self, Glb, GlbError};
use crate::walk::{self, WalkError};
use crate::{lights, places};

/// The version of the format we read. A larger one may mean other things
/// with the same names: it is refused, not guessed.
pub const FORMAT: u32 = 1;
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
        folder.join("pacchetto.json").is_file()
    }

    fn file(&self, name: &str) -> Result<Vec<u8>, PackageError> {
        let file = self.0.join(name);
        std::fs::read(&file).map_err(|problem| PackageError::File { file, problem })
    }

    fn drawn(&self, file: &'static str) -> Result<Glb, PackageError> {
        Glb::open(self.file(file)?).map_err(|problem| PackageError::Drawn { file, problem })
    }

    /// Reads everything.
    pub fn read(&self, say: &mut dyn FnMut(Stage)) -> Result<City, PackageError> {
        const CITY: &str = "citta.glb";
        let table = |file| move |problem| PackageError::Table { file, problem };
        let drawn = |problem| PackageError::Drawn {
            file: CITY,
            problem,
        };

        say(Stage::Reading);
        let sheet: Sheet = serde_json::from_slice(&self.file("pacchetto.json")?)
            .map_err(table("pacchetto.json"))?;
        if sheet.formato != FORMAT {
            return Err(PackageError::Format(sheet.formato));
        }
        let told = places::read(&self.file("luoghi.json")?).map_err(table("luoghi.json"))?;
        let walkable = walk::read(&self.file("camminabile.json")?)?;
        let city = self.drawn(CITY)?;
        // The far crowns are a help, not a need.
        let far = self.drawn("alberi_lontani.glb").ok();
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
        let pieces = city.pieces().map_err(drawn)?;
        let (crowns, trees) = glb::crowns(&city, far.as_ref()).map_err(drawn)?;

        say(Stage::Pictures);
        let surfaces = city.surfaces();
        let pictures = city.pictures(&surfaces).map_err(drawn)?;

        say(Stage::Sorting);
        let solid = Solid::new(glb::blocks(&pieces, &surfaces, told.bounds).map_err(drawn)?);
        let credits = String::from_utf8_lossy(&self.file("CREDITI.md")?).into_owned();
        Ok(City {
            world: World::new(walkable, solid, told.places, told.start).with_streets(told.streets),
            scenery: Scenery {
                pieces: pieces.into_iter().map(|(_, piece)| piece).collect(),
                leaves: city.leaves(),
                surfaces,
                pictures,
                crowns,
                trees,
                far_from,
                lamps,
                towards_sun: told.towards_sun,
            },
            origin: Origin {
                commit: sheet.commit,
                date: sheet.data,
                credits,
            },
        })
    }
}

impl CitySource for Package {
    fn load(&self, say: &mut dyn FnMut(Stage)) -> Result<City, SourceError> {
        self.read(say)
            .map_err(|problem| SourceError(problem.to_string()))
    }
}
