//! Makes the light city from the package of the map.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fs::File as Disk;
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use game_app::chart::Chart;
use game_app::layers::{self, Layers};
use game_app::parallel;
use game_app::scenery::{Content, Cover, Crown, Mesh, Picture, Piece, Surface, Tree};
use game_app::session::{self, Mode, Session};
use game_app::whole;
use game_domain::grid::Area;
use game_domain::matter::Matter;
use game_domain::solid::{Block, Solid};
use game_domain::world::World;
use game_map::glb::{self, Glb, GlbError};
use game_map::walk::{self, WalkError};
use game_map::{patterns::Patterns, picture, places};
use glam::{Vec2, Vec3};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder};
use thiserror::Error;

use crate::far::{self, Grain, Seen};
use crate::index::{File, Index, Look, Plan, Spot, VERSION, Zone};
use crate::package::{Package, PackageError};
use crate::zone::{self, Skin, ZoneError};

/// The city from some way off, and from afar.
const MIDDLE: Grain = Grain {
    cell: 1.6,
    ground: 5.0,
    least: 0.1,
};
const FAR: Grain = Grain {
    cell: 3.0,
    ground: 10.0,
    least: 0.5,
};
/// What goes this far beyond the city is the lawn up to the horizon.
const OUTSKIRTS: f32 = 400.0;
/// How many metres a pixel of the plan covers, and how many pixels it has
/// along a side at most: of a wide city each covers more.
const PLAN_CELL: f32 = 2.0;
const PLAN_SIDE: f32 = 2000.0;
/// Pixels along the side of most pictures; a few cover more and have twice as
/// many. A package for the real game has larger ones: they are halved.
const PICTURE: u32 = 512;
/// How good the pictures that are written again are, out of a hundred.
const JPEG: u8 = 84;
/// Longest name of a file, without its print.
const LONGEST_NAME: usize = 40;
/// The colours of the plan: what is open, then building, road, green, water.
const PLAN_COLOURS: [[f32; 3]; 5] = [
    [214.0, 205.0, 188.0],
    [122.0, 104.0, 92.0],
    [246.0, 244.0, 238.0],
    [150.0, 176.0, 128.0],
    [110.0, 156.0, 184.0],
];

/// Why the city is not cooked.
#[derive(Debug, Error)]
pub enum CookError {
    /// The package is not one we take.
    #[error(transparent)]
    Package(#[from] PackageError),
    /// A file cannot be written.
    #[error("{}: {problem}", file.display())]
    File {
        /// Which.
        file: PathBuf,
        /// Why.
        problem: std::io::Error,
    },
    /// Nobody could play there.
    #[error("in questa città non c'è un posto da cui cominciare")]
    NowhereToBegin,
    /// The credits are what the licences ask for.
    #[error("nel pacchetto i crediti sono vuoti: senza non si può mostrare")]
    NoCredits,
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
    #[error(transparent)]
    Drawn(#[from] GlbError),
    /// A part cannot be written.
    #[error(transparent)]
    Zone(#[from] ZoneError),
    /// A picture cannot be read or written.
    #[error("immagine «{name}»: {problem}")]
    Picture {
        /// Which.
        name: String,
        /// Why.
        problem: String,
    },
}

/// The folder the files go in.
struct Shelf<'a> {
    folder: &'a Path,
}

impl Shelf<'_> {
    /// Keeps a file under a name that says what is inside it. What can be
    /// pressed is pressed once and for all: the server gives it as it is.
    fn put(&self, name: &str, kind: &str, bytes: &[u8]) -> Result<File, CookError> {
        // FNV-1a: not against anybody, only to tell one file from the next.
        let print = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |print, byte| {
            (print ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        });
        let name = format!("{}.{print:016x}.{kind}", plain(name));
        if matches!(kind, "jpg" | "png") {
            write(&self.folder.join(&name), bytes)?;
        } else {
            press(&self.folder.join(format!("{name}.gz")), bytes)?;
        }
        Ok(File {
            name,
            bytes: bytes.len(),
        })
    }

    /// What stops a shot in a zone that is already here, read as the browser
    /// will: the rules are tried on that, not on better.
    fn blocks(&self, zone: &Zone) -> Result<Vec<Block>, CookError> {
        let path = self.folder.join(format!("{}.gz", zone.file.name));
        let mut bytes = Vec::with_capacity(zone.file.bytes);
        Disk::open(&path)
            .and_then(|file| GzDecoder::new(BufReader::new(file)).read_to_end(&mut bytes))
            .map_err(written(&path))?;
        Ok(zone::blocks(&bytes)?)
    }
}

/// Names of zones and surfaces come from the package, and go in the name of a
/// file: only letters, digits and dashes of them.
fn plain(name: &str) -> String {
    name.chars()
        .filter(|one| one.is_ascii_alphanumeric() || matches!(one, '_' | '-'))
        .take(LONGEST_NAME)
        .collect()
}

fn written(file: &Path) -> impl Fn(std::io::Error) -> CookError + '_ {
    |problem| CookError::File {
        file: file.to_owned(),
        problem,
    }
}

fn write(file: &Path, bytes: &[u8]) -> Result<(), CookError> {
    std::fs::write(file, bytes).map_err(written(file))
}

fn press(file: &Path, bytes: &[u8]) -> Result<(), CookError> {
    let to = Disk::create(file).map_err(written(file))?;
    let mut to = GzEncoder::new(std::io::BufWriter::new(to), Compression::best());
    to.write_all(bytes)
        .and_then(|()| to.finish()?.into_inner().map_err(Into::into))
        .map(drop)
        .map_err(written(file))
}

/// The matter of a piece as the map names it: the last word of its name.
fn matter_of(piece: &Piece) -> &str {
    piece.name.rsplit('_').next().unwrap_or_default()
}

/// The pieces of a part of the city, those that look the same together.
fn skins(pieces: &[&Piece], surfaces: &[Surface]) -> Vec<Skin> {
    let mut found: BTreeMap<(usize, bool), Skin> = BTreeMap::new();
    for piece in pieces {
        let surface = surfaces.get(piece.surface);
        let film = surface.is_some_and(|surface| surface.cover == Cover::Film);
        let stops = !film && !piece.matter.lets_shots_through();
        found
            .entry((piece.surface, stops))
            .or_insert_with(|| Skin {
                surface: Some(piece.surface),
                fine: surface.is_some_and(Surface::is_fine),
                stops,
                ..Skin::default()
            })
            .add(matter_of(piece), &piece.mesh);
    }
    found.into_values().collect()
}

/// The same pieces as who is far sees them.
fn from_afar<'a>(pieces: &[&'a Piece], surfaces: &[Surface], looks: &[Look]) -> Vec<Seen<'a>> {
    let worth = |piece: &&&Piece| {
        let surface = surfaces.get(piece.surface);
        surface.is_some_and(|surface| !surface.is_fine() && surface.cover == Cover::Whole)
    };
    pieces
        .iter()
        .filter(worth)
        .filter_map(|piece| {
            let look = looks.get(piece.surface)?;
            Some(Seen {
                mesh: &piece.mesh,
                colour: look.mean,
                on_a_wall: matches!(
                    look.name.as_str(),
                    "window"
                        | "glass"
                        | "door"
                        | "lettering"
                        | "board"
                        | "lit_lettering"
                        | "lit_board"
                ),
                ground: is_ground(piece.matter),
            })
        })
        .collect()
}

/// What one walks on.
fn is_ground(matter: Matter) -> bool {
    matches!(
        matter,
        Matter::Paving | Matter::Asphalt | Matter::Gravel | Matter::Earth | Matter::Water
    )
}

fn to_light(value: u8) -> f32 {
    let value = f32::from(value) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// A picture as it is kept: as it came, or smaller by some halvings.
fn kept<'a>(
    bytes: &'a [u8],
    whole: &Picture,
    halvings: u32,
) -> Result<(&'static str, Cow<'a, [u8]>), String> {
    let halvings = halvings.min(whole.levels.saturating_sub(1));
    if halvings == 0 {
        let jpeg = bytes.starts_with(&[0xff, 0xd8]);
        return Ok((if jpeg { "jpg" } else { "png" }, Cow::Borrowed(bytes)));
    }
    // Its smaller copies are already there, mixed as light.
    let pixels = |level: u32| (whole.size >> level) as usize * (whole.size >> level) as usize * 4;
    let start: usize = (0..halvings).map(pixels).sum();
    let level = whole.pixels.get(start..start + pixels(halvings));
    let level = level.ok_or("ha meno copie del previsto")?;
    let side = whole.size >> halvings;
    let mut file = Vec::new();
    let problem = |problem: image::ImageError| problem.to_string();
    if whole.content == Content::Colour {
        let (four, _) = level.as_chunks::<4>();
        let colours: Vec<u8> = four.iter().flat_map(|[r, g, b, _]| [*r, *g, *b]).collect();
        JpegEncoder::new_with_quality(&mut file, JPEG)
            .write_image(&colours, side, side, ExtendedColorType::Rgb8)
            .map_err(problem)?;
        return Ok(("jpg", Cow::Owned(file)));
    }
    PngEncoder::new_with_quality(&mut file, CompressionType::Best, FilterType::Adaptive)
        .write_image(level, side, side, ExtendedColorType::Rgba8)
        .map_err(problem)?;
    Ok(("png", Cow::Owned(file)))
}

/// How the surfaces are kept from repeating: as the package says, if it does
/// and we understand it, or as the game knows from the rule of the map.
fn patterns(package: &mut Package) -> Result<Patterns, CookError> {
    let told = package.file("ripetizioni.json").ok();
    let told = told.and_then(|text| Patterns::read(&text).ok());
    told.map_or_else(Patterns::known, Ok)
        .map_err(|problem| CookError::Table {
            file: "ripetizioni.json",
            problem,
        })
}

/// A piece with its repetitions counted, if its surface is taken apart by
/// counting them: the package brings each stretch of it near zero.
fn counted(mut piece: Piece, surfaces: &[Surface]) -> Piece {
    let surface = surfaces.get(piece.surface);
    let weave = surface.and_then(|surface| surface.weave.as_ref());
    if weave.is_some_and(|weave| weave.way.counts()) {
        whole::count(&mut piece.mesh);
    }
    piece
}

/// How the surfaces look, with their pictures on the shelf.
fn looks(
    city: &Glb,
    surfaces: &[Surface],
    halvings: u32,
    shelf: &Shelf<'_>,
) -> Result<Vec<Look>, CookError> {
    surfaces
        .iter()
        .map(|surface| {
            let (cover, content) = match surface.cover {
                Cover::Whole => ("whole", Content::Colour),
                Cover::CutOut => ("cut", Content::CutOut),
                Cover::Film => ("film", Content::Film),
            };
            let [red, green, blue, _] = surface.base;
            let mut mean = [red, green, blue];
            let mut picture = None;
            if let Some(index) = surface.colour {
                let bytes = city.encoded_picture(index)?;
                let fault = |problem| CookError::Picture {
                    name: surface.name.clone(),
                    problem,
                };
                let whole = picture::decode(bytes, content).map_err(fault)?;
                // Its smallest copy is its mean.
                if let Some(pixel) = whole.pixels.last_chunk::<4>() {
                    for (part, value) in mean.iter_mut().zip(pixel) {
                        *part *= to_light(*value);
                    }
                }
                let (kind, bytes) = kept(bytes, &whole, halvings).map_err(fault)?;
                picture = Some(shelf.put(&surface.name, kind, &bytes)?);
            }
            let woven = surface.weave.as_ref();
            let woven = woven.filter(|_| surface.cover == Cover::Whole);
            Ok(Look {
                name: surface.name.clone(),
                base: surface.base,
                mean,
                roughness: surface.roughness,
                cover: cover.to_owned(),
                picture,
                weave: woven.map(|weave| weave.card(surface.side).into()),
            })
        })
        .collect()
}

/// The trees zone by zone, and how many each zone has; those of no zone go
/// with the nearest one.
fn by_zone(trees: &[Tree], zones: &[(Vec3, Vec3)]) -> Vec<Vec<Tree>> {
    let mut found = vec![Vec::new(); zones.len()];
    for tree in trees {
        let away = |(low, high): &(Vec3, Vec3)| {
            let middle = (low + high) / 2.0;
            Vec2::new(tree.at.x - middle.x, tree.at.z - middle.z).length_squared()
        };
        let nearest = zones
            .iter()
            .enumerate()
            .min_by(|(_, one), (_, other)| away(one).total_cmp(&away(other)));
        if let Some((zone, _)) = nearest {
            found[zone].push(*tree);
        }
    }
    found
}

fn tree_numbers(tree: &Tree) -> [f32; 11] {
    let ([x, y, z], [i, j, k, w]) = (tree.at.to_array(), tree.turn.to_array());
    let [wide, tall, deep] = tree.scale.to_array();
    [tree.crown as f32, x, y, z, i, j, k, w, wide, tall, deep]
}

fn crown_skins(crowns: &[Crown], leaves: Option<usize>) -> Vec<Skin> {
    let skin = |mesh: &Mesh| {
        let mut skin = Skin {
            surface: leaves,
            ..Skin::default()
        };
        skin.add("foliage", mesh);
        skin
    };
    crowns
        .iter()
        .flat_map(|crown| [skin(&crown.near), skin(&crown.far)])
        .collect()
}

/// The plan as a picture.
fn plan(world: &World, shelf: &Shelf<'_>) -> Result<Plan, CookError> {
    let (south_west, north_east) = world.walkable().free_places().bounds();
    let side = (north_east - south_west).max_element();
    let chart = Chart::with(world, PLAN_CELL.max(side / PLAN_SIDE));
    let (columns, rows) = chart.squares();
    let (spots, _) = chart.pixels().as_chunks::<4>();
    let pixels: Vec<u8> = spots
        .iter()
        .flat_map(|covered| {
            let parts = covered.map(|part| f32::from(part) / 255.0);
            let open = (1.0 - parts.iter().sum::<f32>()).max(0.0);
            [0, 1, 2].map(|channel| {
                let of = |at: usize| PLAN_COLOURS[at][channel];
                let things: f32 = (0..4).map(|at| parts[at] * of(at + 1)).sum();
                (things + open * of(0)) as u8
            })
        })
        .collect();
    let mut file = Vec::new();
    PngEncoder::new(&mut file)
        .write_image(
            &pixels,
            columns as u32,
            rows as u32,
            ExtendedColorType::Rgb8,
        )
        .map_err(|problem| CookError::Picture {
            name: "pianta".to_owned(),
            problem: problem.to_string(),
        })?;
    Ok(Plan {
        file: shelf.put("pianta", "png", &file)?,
        corner: chart.corner().to_array(),
        metres: chart.metres().to_array(),
    })
}

/// What can be played at each named place: it is tried.
fn spots(world: &Arc<World>) -> Vec<Spot> {
    let arenas = session::arenas(world);
    let begins = |name: &str, mode| Session::begin(Arc::clone(world), name, mode, 1).is_ok();
    world
        .places()
        .iter()
        .map(|place| Spot {
            at: place.at.to_array(),
            from: place.seen_from.to_array(),
            range: begins(&place.name, Mode::Range),
            street: begins(&place.name, Mode::Drive),
            arena: arenas.contains(&place.name),
            name: place.name.clone(),
        })
        .collect()
}

/// The parts of the city, as they are written one after the other.
#[derive(Default)]
struct Drawn {
    zones: Vec<Zone>,
    boxes: Vec<(Vec3, Vec3)>,
    /// Each of them from some way off, ground and the rest.
    middle: Vec<Skin>,
    /// Each of them from afar.
    afar: Vec<Skin>,
}

impl Drawn {
    fn add(
        &mut self,
        name: &str,
        pieces: &[&Piece],
        surfaces: &[Surface],
        looks: &[Look],
        shelf: &Shelf<'_>,
    ) -> Result<(), CookError> {
        let skins = skins(pieces, surfaces);
        let (low, high) = zone::bounds(&skins);
        let file = zone::write(&skins)?;
        let things = from_afar(pieces, surfaces, looks);
        let (ground, rest): (Vec<_>, Vec<_>) =
            things.iter().copied().partition(|thing| thing.ground);
        self.middle.push(far::simplify(name, &ground, MIDDLE));
        self.middle.push(far::simplify(name, &rest, MIDDLE));
        self.afar.push(far::simplify(name, &things, FAR));
        self.boxes.push((low, high));
        self.zones.push(Zone {
            name: name.to_owned(),
            file: shelf.put(name, "bin", &file)?,
            low: low.to_array(),
            high: high.to_array(),
            triangles: pieces.iter().map(|one| one.mesh.indices.len() / 3).sum(),
            trees: [0, 0],
        });
        Ok(())
    }

    /// Gives each tree to its zone; gives their table.
    fn plant(&mut self, trees: &[Tree]) -> Vec<u8> {
        let mut numbers = Vec::new();
        let mut first = 0;
        for (zone, trees) in self.zones.iter_mut().zip(by_zone(trees, &self.boxes)) {
            zone.trees = [first, trees.len()];
            first += trees.len();
            let all = trees.iter().flat_map(tree_numbers);
            numbers.extend(all.flat_map(f32::to_le_bytes));
        }
        numbers
    }
}

/// What is being done, for who waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Reading the package, and checking the prints of its files.
    Reading,
    /// This zone, of this many.
    Zone(usize, usize),
    /// Trying the places one can begin from.
    Places,
    /// Done: triangles near, from some way off, from afar.
    Done([usize; 3]),
}

/// Everything of the drawn city that goes on the shelf while it is read.
struct City {
    drawn: Drawn,
    looks: Vec<Look>,
    leaves: Option<usize>,
    horizon: File,
    crowns: File,
    trees: File,
}

/// Lifts what trims where it lies at the very height of what it trims.
fn lift(pieces: &mut [Piece], surfaces: &[Surface]) {
    let lifts = {
        let layers = Layers::new(pieces, |piece| {
            let surface = surfaces.get(piece.surface)?;
            (surface.cover == Cover::Whole).then(|| layers::rank(&surface.name))
        });
        let all: Vec<usize> = (0..pieces.len()).collect();
        layers.lifts(&all)
    };
    for (piece, lifts) in pieces.iter_mut().zip(&lifts) {
        layers::raise(&mut piece.mesh, lifts);
    }
}

/// Cooks the drawn city, a zone at a time: whole, it would be in memory twice.
fn city(
    package: &mut Package,
    bounds: Area,
    shelf: &Shelf<'_>,
    say: &mut dyn FnMut(Stage),
) -> Result<City, CookError> {
    let file = package.file("citta.glb")?;
    let city = Glb::open(&file)?;
    let mut surfaces = city.surfaces();
    let patterns = patterns(package)?;
    for surface in &mut surfaces {
        surface.weave = patterns.of(&surface.name);
    }
    let (crowns, trees) = {
        let file = package.file("alberi_lontani.glb")?;
        glb::crowns(&city, Some(&Glb::open(&file)?))?
    };
    let halvings = package.picture_side().unwrap_or(PICTURE) / PICTURE;
    let looks = looks(&city, &surfaces, halvings.max(1).ilog2(), shelf)?;

    let inside = |piece: &Piece| {
        let (low, high) = (bounds.min - OUTSKIRTS, bounds.max + OUTSKIRTS);
        piece.mesh.positions.iter().all(|[x, _, z]| {
            let at = Vec2::new(*x, -*z);
            at.cmpge(low).all() && at.cmple(high).all()
        })
    };
    let mut zones: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (zone, piece) in city.outline() {
        zones.entry(zone).or_default().push(piece);
    }
    let mut drawn = Drawn::default();
    let mut beyond = Vec::new();
    for (at, (name, places)) in zones.iter().enumerate() {
        say(Stage::Zone(at + 1, zones.len()));
        let read = |place: &usize| Ok(counted(city.piece(*place)?, &surfaces));
        let pieces = parallel::each(places, read);
        let pieces: Vec<Piece> = pieces.into_iter().collect::<Result<_, GlbError>>()?;
        let (mut pieces, far): (Vec<Piece>, Vec<Piece>) = pieces.into_iter().partition(inside);
        beyond.extend(far);
        lift(&mut pieces, &surfaces);
        let pieces: Vec<&Piece> = pieces.iter().collect();
        if !pieces.is_empty() {
            drawn.add(name, &pieces, &surfaces, &looks, shelf)?;
        }
    }
    let beyond: Vec<&Piece> = beyond.iter().collect();
    let crowns = crown_skins(&crowns, city.leaves());
    Ok(City {
        looks,
        leaves: city.leaves(),
        horizon: shelf.put(
            "orizzonte",
            "bin",
            &zone::write(&skins(&beyond, &surfaces))?,
        )?,
        crowns: shelf.put("chiome", "bin", &zone::write(&crowns)?)?,
        trees: shelf.put("alberi", "bin", &drawn.plant(&trees))?,
        drawn,
    })
}

/// Fills a folder with the light city of a package; gives the sheet, also
/// kept there as `citta.json.gz`, last of all: where it is, all is.
pub fn cook(
    package: &mut Package,
    folder: &Path,
    say: &mut dyn FnMut(Stage),
) -> Result<Index, CookError> {
    std::fs::create_dir_all(folder).map_err(written(folder))?;
    let shelf = Shelf { folder };
    let table = |file| move |problem| CookError::Table { file, problem };

    say(Stage::Reading);
    let credits = String::from_utf8_lossy(&package.file("CREDITI.md")?).into_owned();
    if credits.trim().is_empty() {
        return Err(CookError::NoCredits);
    }
    let told_text = package.file("luoghi.json")?;
    let told = places::read(&told_text).map_err(table("luoghi.json"))?;
    let walk_text = package.file("camminabile.json")?;
    let walkable = walk::read(&walk_text)?;
    let walk = shelf.put("camminabile", "json", &walk_text)?;
    drop(walk_text);
    let city = city(package, told.bounds, &shelf, say)?;

    // Only now, with the file of the city out of memory: of a wide one the
    // two together would be half as much again.
    say(Stage::Places);
    let blocks = parallel::each(&city.drawn.zones, |zone| shelf.blocks(zone));
    let blocks: Vec<Vec<Block>> = blocks.into_iter().collect::<Result<_, _>>()?;
    let solid = Solid::new(blocks.into_iter().flatten().collect());
    let world = World::new(walkable, solid, told.places, told.start).with_streets(told.streets);
    let world = Arc::new(world);
    let spots = spots(&world);
    if !spots.iter().any(|spot| spot.range || spot.street) {
        return Err(CookError::NowhereToBegin);
    }
    let Drawn {
        zones,
        middle,
        afar,
        ..
    } = city.drawn;
    let index = Index {
        version: VERSION,
        commit: package.commit().to_owned(),
        branch: package.branch().to_owned(),
        date: package.date().to_owned(),
        package: package.format(),
        credits,
        sun: told.towards_sun.to_array(),
        middle: shelf.put("intorno", "bin", &zone::write(&middle)?)?,
        far: shelf.put("lontano", "bin", &zone::write(&afar)?)?,
        horizon: city.horizon,
        crowns: city.crowns,
        leaves: city.leaves,
        trees: city.trees,
        walk,
        places: shelf.put("luoghi", "json", &told_text)?,
        spots,
        plan: plan(&world, &shelf)?,
        looks: city.looks,
        zones,
    };
    let sheet = serde_json::to_vec(&index).map_err(table("citta.json"))?;
    press(&folder.join("citta.json.gz"), &sheet)?;
    let count = |skins: &[Skin]| -> usize {
        let triangles = skins.iter().map(|skin| skin.mesh.indices.len() / 3);
        triangles.sum()
    };
    let near = index.zones.iter().map(|zone| zone.triangles).sum();
    say(Stage::Done([near, count(&middle), count(&afar)]));
    Ok(index)
}

#[cfg(test)]
mod tests {
    use glam::Quat;

    use super::*;

    fn piece(name: &str, surface: usize, matter: Matter) -> Piece {
        Piece {
            name: name.to_owned(),
            surface,
            matter,
            mesh: Mesh {
                positions: vec![[0.0; 3], [0.0, 0.0, 4.0], [4.0, 0.0, 4.0]],
                normals: vec![[0.0, 1.0, 0.0]; 3],
                uvs: vec![[0.0; 2]; 3],
                tints: Vec::new(),
                indices: vec![0, 1, 2],
            },
        }
    }

    fn surface(name: &str, cover: Cover) -> Surface {
        Surface {
            name: name.to_owned(),
            base: [1.0; 4],
            roughness: 1.0,
            colour: None,
            relief: None,
            occlusion_roughness: None,
            cover,
            side: 2.0,
            weave: None,
        }
    }

    #[test]
    fn pieces_that_look_the_same_are_drawn_together_and_know_their_matter() {
        let surfaces = [
            surface("plaster", Cover::Whole),
            surface("shutter", Cover::Whole),
            surface("stains", Cover::Film),
        ];
        let pieces = [
            piece("e00n00_plaster_plaster", 0, Matter::Plaster),
            piece("e00n00_shutter_wood", 1, Matter::Wood),
            piece("e00n00_plaster_stone", 0, Matter::Stone),
            piece("e00n00_stains_plaster", 2, Matter::Plaster),
        ];
        let all: Vec<&Piece> = pieces.iter().collect();
        let skins = skins(&all, &surfaces);
        let told: Vec<(Option<usize>, bool, bool, usize)> = skins
            .iter()
            .map(|skin| (skin.surface, skin.fine, skin.stops, skin.parts.len()))
            .collect();
        assert_eq!(
            told,
            [
                (Some(0), false, true, 2),
                (Some(1), true, true, 1),
                (Some(2), true, false, 1)
            ]
        );
    }

    #[test]
    fn a_large_picture_is_halved_and_a_small_one_left_alone() {
        let whole = |content| {
            let pixels = [200, 100, 50, 255].repeat(64 * 64);
            picture::with_copies(pixels, 64, content)
        };
        let (kind, same) = kept(b"\xff\xd8...", &whole(Content::Colour), 0).expect("as it is");
        assert_eq!((kind, &*same), ("jpg", &b"\xff\xd8..."[..]));
        for (content, wanted) in [(Content::Colour, "jpg"), (Content::CutOut, "png")] {
            let whole = whole(content);
            let (kind, file) = kept(b"", &whole, 1).expect("a picture");
            let again = picture::decode(&file, content).expect("it is read back");
            assert_eq!((kind, again.size), (wanted, 32));
            assert!(again.pixels[0].abs_diff(200) < 6, "{}", again.pixels[0]);
        }
    }

    #[test]
    fn a_name_of_the_package_never_leads_out_of_the_folder() {
        assert_eq!(plain("../../etc/pass wd\0è"), "etcpasswd");
        assert_eq!(plain("zona_d-01"), "zona_d-01");
        assert_eq!(plain(&"a".repeat(300)).len(), LONGEST_NAME);
    }

    #[test]
    fn a_tree_belongs_to_the_nearest_part() {
        let tree = |x: f32| Tree {
            crown: 1,
            at: Vec3::new(x, 3.0, 0.0),
            turn: Quat::IDENTITY,
            scale: Vec3::ONE,
        };
        let part = |x: f32| (Vec3::new(x, 0.0, -5.0), Vec3::new(x + 10.0, 9.0, 5.0));
        let found = by_zone(
            &[tree(1.0), tree(13.0), tree(40.0)],
            &[part(0.0), part(10.0)],
        );
        assert_eq!((found[0].len(), found[1].len()), (1, 2));
        assert_eq!(tree_numbers(&found[0][0])[..4], [1.0, 1.0, 3.0, 0.0]);
    }
}
