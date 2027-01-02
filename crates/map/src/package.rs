//! The folder of the package, and how its files come together.

use std::path::{Path, PathBuf};

use game_app::kept;
use game_app::ports::{City, CitySource, Glimpse, Origin, SourceError, Stage, Version};
use game_app::scenery::{Content, Lamp, Placed, Scenery, Surface};
use game_app::weave::Way;
use game_domain::solid::{Block, Solid};
use game_domain::things::Things;
use game_domain::walkable::Stature;
use game_domain::world::World;
use glam::Quat;
use serde::Deserialize;

use crate::glb::{self, Glb, GlbError, Pictures};
use crate::patterns::Patterns;
use crate::places::{self, Places};
use crate::things::{self, Stock};
use crate::walk::{self, Rows, WalkError};
use crate::{lights, panes};

/// The version of the format we read. A larger one may mean other things
/// with the same names: it is refused, not guessed.
pub const FORMAT: u32 = 1;
/// The files that are named more than once.
const SHEET: &str = "pacchetto.json";
const PLACES: &str = "luoghi.json";
const CITY: &str = "citta.glb";
/// Younger than the format, and not in any package yet.
const PATTERNS: &str = "ripetizioni.json";
/// On which cube of porphyry each point of its picture is.
const CUBES: &str = "porphyry_cubi.png";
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
    /// Younger than the format: the branch it was made from.
    #[serde(default)]
    ramo: Option<String>,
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
                version: Version {
                    branch: sheet.ramo.unwrap_or_default(),
                    commit: sheet.commit,
                    date: sheet.data,
                },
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
            let rows = || match walkable.join() {
                Ok(rows) => rows,
                Err(panic) => std::panic::resume_unwind(panic),
            };
            let Seen {
                mut scenery,
                blocks,
                gallery,
                mut stock,
                rows,
            } = self.drawn(&told, rows, say)?;
            stock.give(&rows.obstacles);
            let walkable = rows.without(&stock.taken, &stock.floors);
            stock.open(|at, radius, (low, high)| {
                let ground = walkable.terrain().height_at(at);
                let body = Stature {
                    radius,
                    feet: ground + low,
                    tall: high - low,
                };
                walkable.has_room(at, body)
            });
            let lit = stock.facts.iter().enumerate();
            let lit = lit.flat_map(|(which, one)| one.lamps.iter().map(move |row| (*row, which)));
            for (row, which) in lit {
                let mut lamps = scenery.lamps.iter_mut();
                if let Some((_, lamp)) = lamps.find(|(of, _)| *of == row) {
                    lamp.on = Some(which as u32);
                }
            }
            let Stock {
                models,
                shapes,
                facts,
                ..
            } = stock;
            let shape_of: Vec<usize> = facts.iter().map(|one| one.model).collect();
            let things = Things::new(models, facts);
            let world = World::new(walkable, Solid::new(blocks), told.places, told.start)
                .with_streets(told.streets)
                .with_things(things);
            let placed = (0..world.things().len() as u32).filter_map(|which| {
                let home = world.things().thing(which)?.home();
                Some(Placed {
                    shape: *shape_of.get(which as usize)?,
                    at: home.place,
                    turn: Quat::from_array(home.turn.xyzw()),
                })
            });
            let things = placed.collect();
            Ok(City {
                scenery: Scenery {
                    shapes,
                    things,
                    lamps: scenery.lamps.into_iter().map(|(_, lamp)| lamp).collect(),
                    ..scenery.rest
                },
                world,
                gallery: Box::new(gallery),
            })
        })
    }

    /// The things of the street, if the package has them one by one.
    fn things(&self, surfaces: &mut Vec<Surface>) -> Option<Stock> {
        // Younger than the format: an older package has them in the city, and
        // there they stay.
        let text = self.file("oggetti.json").ok()?;
        let bytes = self.file(things::FILE).ok()?;
        let drawn = Glb::open(&bytes).ok()?;
        things::read(&text, &drawn, surfaces).ok()
    }

    /// How the surfaces are kept from repeating: as the package says, if it
    /// does and we understand it, or as the game knows from the rule of the
    /// map. A city whose pictures come back is still a city.
    fn patterns(&self) -> Result<Patterns, PackageError> {
        let told = self.file(PATTERNS).ok();
        let told = told.and_then(|text| Patterns::read(&text).ok());
        told.map_or_else(Patterns::known, Ok)
            .map_err(table(PATTERNS))
    }

    /// The city to be seen, and what of it stops a shot.
    fn drawn(
        &self,
        told: &Places,
        rows: impl FnOnce() -> Result<Rows, PackageError>,
        say: &mut dyn FnMut(Stage),
    ) -> Result<Seen, PackageError> {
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
        let mut surfaces = city.surfaces();
        let mut gallery = city.pictures(&surfaces).map_err(fault(CITY))?;
        let stock = self.things(&mut surfaces);
        let patterns = self.patterns()?;
        // Younger than the format: an older package does not know its cubes.
        let cubes = self.file(CUBES).ok();
        let cubes = cubes.map(|bytes| gallery.add(bytes, Content::Data));
        weave(&mut surfaces, &patterns, cubes);
        let mut pieces = city.pieces(stock.is_none()).map_err(fault(CITY))?;
        let mut stock = stock.unwrap_or_default();
        let (crowns, trees) = glb::crowns(&city, far.as_ref()).map_err(fault(CITY))?;
        let rows = rows()?;
        panes::take_out(
            &mut pieces,
            &surfaces,
            &rows.obstacles,
            &rows.glass,
            &mut stock,
        );

        say(Stage::Sorting);
        let blocks = glb::blocks(&pieces, &surfaces, told.bounds).map_err(fault(CITY))?;
        let rest = Scenery {
            pieces: pieces.into_iter().map(|(_, piece)| piece).collect(),
            leaves: city.leaves(),
            surfaces,
            crowns,
            trees,
            far_from,
            towards_sun: told.towards_sun,
            ..Scenery::default()
        };
        Ok(Seen {
            scenery: Half { lamps, rest },
            blocks,
            gallery,
            stock,
            rows,
        })
    }
}

/// Says of each surface how it is kept from repeating, and of those made of
/// cubes where it is written on which cube one is.
fn weave(surfaces: &mut [Surface], patterns: &Patterns, cubes: Option<usize>) {
    for surface in surfaces {
        surface.weave = patterns.of(&surface.name);
        let way = surface.weave.as_ref().map(|weave| &weave.way);
        surface.cubes = cubes.filter(|_| matches!(way, Some(Way::Cubes { .. })));
    }
}

/// What is known once the drawn city has been read, and before its things
/// have been told from it.
struct Seen {
    scenery: Half,
    blocks: Vec<Block>,
    gallery: Pictures,
    stock: Stock,
    rows: Rows,
}

/// What is drawn, without its things, and with the rows of its lights.
struct Half {
    lamps: Vec<(u32, Lamp)>,
    rest: Scenery,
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

#[cfg(test)]
mod tests {
    use game_app::scenery::Cover;

    use super::*;

    #[test]
    fn only_what_is_made_of_cubes_asks_on_which_one_is() {
        let surface = |name: &str| Surface {
            name: name.to_owned(),
            base: [1.0; 4],
            roughness: 1.0,
            colour: None,
            relief: None,
            occlusion_roughness: None,
            cover: Cover::Whole,
            cubes: None,
            side: 6.4,
            weave: None,
        };
        let mut all = ["porphyry", "porphyry_painted", "slabs", "window"].map(surface);
        let patterns = Patterns::known().expect("the table of the game");
        weave(&mut all, &patterns, Some(7));
        let asked: Vec<Option<usize>> = all.iter().map(|one| one.cubes).collect();
        assert_eq!(asked, [Some(7), Some(7), None, None]);
        assert!(all[2].weave.is_some() && all[3].weave.is_none());
        // An older package does not say it.
        weave(&mut all, &patterns, None);
        assert!(all.iter().all(|one| one.cubes.is_none()));
    }
}
