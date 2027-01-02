//! A whole package, small and invented, read from a folder; and the real
//! one, when somebody says where it is.

#![expect(clippy::expect_used, reason = "the helpers of a test are a test")]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use game_app::chart::Chart;
use game_app::chase::Chase;
use game_app::errands::{Batch, batches};
use game_app::kept::Keep;
use game_app::layers::{Layers, Lifts};
use game_app::ports::{CitySource, Stage};
use game_app::scenery::{Cover, Piece};
use game_app::session::Session;
use game_app::{parallel, tangents};
use game_domain::around::Around;
use game_domain::body::{Body, Moves, RADIUS, TALL};
use game_domain::car::{Bump, Car, Pedals};
use game_domain::drive::{Drive, DriveEvent};
use game_domain::math::{facing, to_world, wrap_angle, yaw_towards};
use game_domain::matter::Matter;
use game_domain::mind::Level;
use game_domain::nav::Footpaths;
use game_domain::rng::DetRng;
use game_domain::skirmish::{Format, Rules, Skirmish};
use game_domain::solid::Ray;
use game_domain::units::Axis;
use game_domain::weapon::Hands;
use game_domain::world::World;
use game_map::{Package, PackageError};
use glam::{Vec2, Vec3};
use serde_json::{Value, json};

/// A PNG of 2×2 pixels, written by hand (stored, not compressed).
fn small_picture() -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(2, 2, image::Rgba([200, 180, 160, 255]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("a picture");
    bytes.into_inner()
}

/// A glTF file: some square panes of the ground, each a mesh of its own.
struct Drawing {
    numbers: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
    meshes: Vec<Value>,
    nodes: Vec<Value>,
}

impl Drawing {
    fn new() -> Self {
        let mut drawing = Self {
            numbers: Vec::new(),
            views: Vec::new(),
            accessors: Vec::new(),
            meshes: Vec::new(),
            nodes: Vec::new(),
        };
        let picture = small_picture();
        drawing.view(&picture);
        drawing
    }

    fn view(&mut self, bytes: &[u8]) -> usize {
        let at = self.numbers.len();
        self.numbers.extend(bytes);
        self.numbers
            .resize(self.numbers.len().next_multiple_of(4), 0);
        self.views
            .push(json!({"buffer": 0, "byteOffset": at, "byteLength": bytes.len()}));
        self.views.len() - 1
    }

    fn floats<const N: usize>(&mut self, rows: &[[f32; N]], kind: &str) -> usize {
        let bytes: Vec<u8> = rows
            .iter()
            .flatten()
            .flat_map(|number| number.to_le_bytes())
            .collect();
        let view = self.view(&bytes);
        let mut accessor =
            json!({"bufferView": view, "componentType": 5126, "count": rows.len(), "type": kind});
        if N == 3 {
            let edge = |pick: fn(f32, f32) -> f32| {
                (0..3)
                    .map(|at| rows.iter().map(|row| row[at]).reduce(pick))
                    .collect::<Vec<_>>()
            };
            accessor["min"] = json!(edge(f32::min));
            accessor["max"] = json!(edge(f32::max));
        }
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }

    /// A square of ground around a point of the plan.
    fn pane(&mut self, name: &str, matter: &str, (east, north): (f32, f32), half: f32, high: f32) {
        let corners = [(-half, -half), (half, -half), (half, half), (-half, half)]
            .map(|(x, y)| [east + x, high, -(north + y)]);
        let positions = self.floats(&corners, "VEC3");
        let normals = self.floats(&[[0.0, 1.0, 0.0]; 4], "VEC3");
        let uvs = self.floats(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], "VEC2");
        let names: Vec<u8> = [0u16, 1, 2, 0, 2, 3]
            .iter()
            .flat_map(|i| i.to_le_bytes())
            .collect();
        let view = self.view(&names);
        self.accessors
            .push(json!({"bufferView": view, "componentType": 5123, "count": 6, "type": "SCALAR"}));
        self.meshes.push(json!({
            "name": name,
            "extras": {"materia": matter, "superficie": "slabs", "zona": "e00n00"},
            "primitives": [{
                "attributes": {"POSITION": positions, "NORMAL": normals, "TEXCOORD_0": uvs},
                "indices": self.accessors.len() - 1,
                "material": match matter {
                    "foliage" => 1,
                    _ if name.contains("stains") => 2,
                    _ => 0,
                },
            }],
        }));
        if matter != "foliage" {
            self.nodes
                .push(json!({"mesh": self.meshes.len() - 1, "name": name}));
        }
    }

    fn tree(&mut self, number: usize, (east, north): (f32, f32)) {
        self.nodes.push(json!({
            "mesh": self.meshes.len() - 1,
            "name": format!("albero{number:04}_fronds_foliage"),
            "translation": [east, 3.0, -north], "scale": [2.0, 1.0, 2.0],
        }));
    }

    fn save(self, file: &Path) {
        let nodes: Vec<usize> = (0..self.nodes.len()).collect();
        let look = json!({"baseColorTexture": {"index": 0}, "metallicFactor": 0.0});
        let mut text = serde_json::to_vec(&json!({
            "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": nodes}],
            "nodes": self.nodes, "meshes": self.meshes, "accessors": self.accessors,
            "bufferViews": self.views, "buffers": [{"byteLength": self.numbers.len()}],
            "materials": [
                {"name": "slabs", "pbrMetallicRoughness": look},
                {"name": "fronds", "alphaMode": "MASK", "doubleSided": true, "pbrMetallicRoughness": look},
                {"name": "stains", "alphaMode": "BLEND", "pbrMetallicRoughness": look},
            ],
            "images": [{"bufferView": 0, "mimeType": "image/png"}], "textures": [{"source": 0}],
        }))
        .expect("json");
        text.resize(text.len().next_multiple_of(4), b' ');
        let mut out = b"glTF".to_vec();
        let whole = 12 + 8 + text.len() + 8 + self.numbers.len();
        out.extend(2u32.to_le_bytes());
        out.extend((whole as u32).to_le_bytes());
        out.extend((text.len() as u32).to_le_bytes());
        out.extend(b"JSON");
        out.extend(text);
        out.extend((self.numbers.len() as u32).to_le_bytes());
        out.extend(b"BIN\0");
        out.extend(self.numbers);
        std::fs::write(file, out).expect("the file is written");
    }
}

/// Writes a package in a folder of its own.
fn invented(name: &str, format: u32) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&folder).expect("a folder");
    let table = |file: &str, value: Value| {
        std::fs::write(folder.join(file), value.to_string()).expect("the table is written");
    };
    table(
        "pacchetto.json",
        json!({"formato": format, "commit": "abc1234", "data": "2026-12-31"}),
    );
    table(
        "alberi.json",
        json!({"formato": 1, "lontano_da_metri": 70.0}),
    );
    table(
        "luoghi.json",
        json!({
            "confini": {"ovest": -60, "sud": -60, "est": 60, "nord": 60},
            "partenza": {"x": 0, "y": 0, "quota": 1},
            "sole": {"verso_il_sole": [0, 2, 0]},
            "luoghi": [{"nome": "Piazza", "tipo": "piazza", "x": 0, "y": 0, "quota": 1,
                "guarda_da": {"x": 0, "y": -20, "quota": 1, "bussola_gradi": 0}}],
        }),
    );
    table(
        "camminabile.json",
        json!({
            "terreno": {"x": -60, "y": -60, "lato": 120, "colonne": 2, "righe": 2, "quote": [1, 1, 1, 1]},
            "ostacoli": {"campi": ["ax","ay","bx","by","nx","ny","piede","cima","bit","materia"],
                "valori": [], "soccorso": 0.3},
            "pavimenti": [],
            "liberi": {"x": -60, "y": -60, "lato": 2, "celle": vec!["1".repeat(60); 60]},
        }),
    );
    std::fs::write(folder.join("CREDITI.md"), "Mappa © OpenStreetMap").expect("the credits");
    let mut city = Drawing::new();
    city.pane("e00n00_slabs_paving", "paving", (0.0, 0.0), 60.0, 1.0);
    city.pane("e00n00_slabs_moonstone", "moonstone", (0.0, 0.0), 2.0, 5.0);
    city.pane("e00n00_stains_paving", "paving", (0.0, 0.0), 60.0, 1.1);
    city.pane("e40n00_grass_earth", "earth", (0.0, 0.0), 7000.0, 0.0);
    city.pane("chioma000_fronds_foliage", "foliage", (0.0, 0.0), 1.0, 0.0);
    city.tree(0, (10.0, 5.0));
    city.tree(1, (-10.0, 5.0));
    city.save(&folder.join("citta.glb"));
    folder
}

#[test]
fn a_package_becomes_a_city_to_play_in() {
    let mut said = Vec::new();
    let package = Package(invented("whole", 1));
    assert!(Package::is_in(&package.0) && !Package::is_in(Path::new("nowhere")));
    let city = package.read(&mut |stage| said.push(stage)).expect("a city");
    assert_eq!(said, [Stage::Reading, Stage::Sorting]);

    let scenery = &city.scenery;
    assert_eq!((scenery.pieces.len(), scenery.surfaces.len()), (4, 3));
    assert_eq!(
        (scenery.crowns.len(), scenery.trees.len(), scenery.leaves),
        (1, 2, Some(1))
    );
    assert_eq!(scenery.trees[1].at, Vec3::new(-10.0, 3.0, -5.0));
    assert_eq!((scenery.far_from, scenery.towards_sun), (70.0, Vec3::Y));
    assert_eq!(city.gallery.count(), 1);
    assert_eq!(city.gallery.picture(0).expect("a picture").levels, 2);
    assert!(city.gallery.picture(1).is_err(), "there is no other");
    let covers: Vec<Cover> = scenery.surfaces.iter().map(|one| one.cover).collect();
    assert_eq!(covers, [Cover::Whole, Cover::CutOut, Cover::Film]);
    // A matter the game does not know yet is still something.
    assert_eq!(scenery.pieces[1].matter, Matter::Other);

    // The lawn up to the horizon, the leaves and the dirt stop no shot.
    let solid = city.world.solid();
    assert_eq!(solid.triangles(), 4);
    let down = |east: f32| Ray::new(Vec3::new(east, 9.0, -5.0), -Vec3::Y).expect("a ray");
    let hit = solid.first_hit(&down(10.0), 50.0).expect("the ground");
    assert_eq!((hit.matter, hit.point.y), (Matter::Paving, 1.0));

    let game = Session::at_the_range(Arc::new(city.world), "Piazza", 5).expect("a range");
    assert_eq!(game.body().at(), Vec2::new(0.0, -20.0));
}

#[test]
fn the_places_and_the_mark_of_a_map_are_known_at_once() {
    let package = Package(invented("glimpsed", 1));
    let first = package.glimpse().expect("a glimpse");
    assert_eq!(first.origin.commit, "abc1234");
    assert_eq!(first.places[0].name, "Piazza");
    assert_eq!(
        first,
        package.glimpse().expect("a glimpse"),
        "always the same"
    );
    assert!(first.mark.chars().all(|one| one.is_ascii_alphanumeric()));
    // Another city in the same folder is another map, whatever the sheet says.
    let city = package.0.join("citta.glb");
    let mut bytes = std::fs::read(&city).expect("the city");
    bytes.extend([0; 4]);
    std::fs::write(&city, bytes).expect("written");
    assert_ne!(first.mark, package.glimpse().expect("a glimpse").mark);
}

#[test]
fn what_cannot_be_read_is_said_in_words() {
    let newer = Package(invented("newer", 2))
        .read(&mut |_| ())
        .expect_err("too new");
    assert!(matches!(newer, PackageError::Format(2)));
    let nowhere = Package(PathBuf::from("nowhere"))
        .read(&mut |_| ())
        .expect_err("no folder");
    assert!(
        nowhere.to_string().starts_with("non riesco a leggere"),
        "{nowhere}"
    );
    let folder = invented("broken", 1);
    std::fs::write(folder.join("citta.glb"), b"not glTF").expect("written");
    assert!(matches!(
        Package(folder).read(&mut |_| ()),
        Err(PackageError::Drawn {
            file: "citta.glb",
            ..
        })
    ));
}

/// The real city: `GAME_MAP=/path/rimini-mappa cargo test --release -p game-map -- --ignored`.
#[test]
#[ignore = "needs the package of the map (GAME_MAP)"]
fn the_real_city_is_one_to_play_in() {
    let folder = std::env::var_os("GAME_MAP").expect("GAME_MAP says where the package is");
    let started = std::time::Instant::now();
    let city = Package(folder.into()).read(&mut |_| ()).expect("the city");
    println!("read in {:.1} s", started.elapsed().as_secs_f32());
    println!("{} triangles to shoot at", city.world.solid().triangles());
    let world = Arc::new(city.world);
    assert!(city.scenery.pieces.len() > 1000 && world.solid().triangles() > 1_000_000);
    let unknown: Vec<&str> = city
        .scenery
        .pieces
        .iter()
        .filter(|piece| piece.matter == Matter::Other)
        .map(|piece| piece.name.as_str())
        .collect();
    assert!(unknown.is_empty(), "matters we do not know: {unknown:?}");
    let started = std::time::Instant::now();
    let game = Session::at_the_range(Arc::clone(&world), "Piazza Cavour", 1).expect("a range");
    println!("range laid in {:.3} s", started.elapsed().as_secs_f32());
    for target in game.range().expect("a range").targets() {
        println!("  {:?}", target.post);
    }
    assert!(game.range().expect("a range").targets().len() >= 10);
    // Every place with a name is somewhere one can stand.
    for place in world.places() {
        let near = world.free_near(place.seen_from, 0.32, 1.8);
        if !world.is_free(near, 0.32, 1.8) {
            println!("nobody can stand near «{}» {}", place.name, place.seen_from);
        }
    }
}

/// Many people walk the real city at random, running and jumping: nobody
/// falls out of it, and where somebody stands something is drawn under the
/// feet. What does not add up is printed, for `SEGNALAZIONI-MAPPA.md`.
#[test]
#[ignore = "needs the package of the map (GAME_MAP)"]
fn a_crowd_walks_the_real_city() {
    let folder = std::env::var_os("GAME_MAP").expect("GAME_MAP says where the package is");
    let world = Package(folder.into())
        .read(&mut |_| ())
        .expect("the city")
        .world;
    let mut rng = DetRng::new(2026);
    let (mut steps, mut in_the_air, mut nothing_drawn) = (0u32, 0u32, Vec::new());
    for _ in 0..400 {
        let wanted = Vec2::new(rng.between(-900.0, 900.0), rng.between(-800.0, 800.0));
        let start = world.free_near(wanted, RADIUS, TALL);
        if !world.is_free(start, RADIUS, TALL) {
            continue;
        }
        let mut body = Body::standing(&world, start, rng.between(-3.0, 3.0));
        for _ in 0..40 {
            let moves = Moves {
                forward: Axis::clamped(1.0),
                sprint: rng.unit() < 0.5,
                jump: rng.unit() < 0.3,
                boost: rng.unit() < 0.5,
                crouch: rng.unit() < 0.3,
                turn: rng.between(-0.7, 0.7),
                ..Moves::default()
            };
            for step in 0..30 {
                let turn = if step == 0 { moves.turn } else { 0.0 };
                body.step(&world, &Moves { turn, ..moves }, false, &mut Vec::new());
                steps += 1;
                in_the_air += u32::from(body.is_airborne());
            }
            let ground = world.walkable().terrain().height_at(body.at());
            assert!(
                body.feet().is_finite() && body.feet() > ground - 20.0,
                "somebody fell out of the city at {}",
                body.at()
            );
            let footing = world.footing(body.at(), body.feet());
            if world.is_sunk(&body) {
                // In the river: nobody comes out of there.
                break;
            }
            if !body.is_airborne() && footing.matter == Matter::Other {
                nothing_drawn.push(body.at());
            }
        }
    }
    println!("{steps} steps, {in_the_air} in the air");
    println!("{} times nothing drawn under the feet", nothing_drawn.len());
    for at in nothing_drawn.iter().take(40) {
        println!("  est {:.1}, nord {:.1}", at.x, at.y);
    }
    assert!(
        nothing_drawn.len() * 100 < 400 * 40,
        "more than one in a hundred"
    );
}

/// A match in every square of the real city that has room for one: how long
/// it takes to prepare, how it goes, and that nobody gets stuck for good.
#[test]
#[ignore = "needs the package of the map (GAME_MAP)"]
fn the_real_squares_are_arenas() {
    let folder = std::env::var_os("GAME_MAP").expect("GAME_MAP says where the package is");
    let world = Package(folder.into())
        .read(&mut |_| ())
        .expect("the city")
        .world;
    let rules = Rules::usual(Format::Everyone, Level::Normal);
    let mut played = 0;
    for name in [
        "Piazza Cavour",
        "Piazza Tre Martiri",
        "Castel Sismondo",
        "Ponte di Tiberio",
        "Arco d'Augusto",
        "Tempio Malatestiano",
    ] {
        let place = world.place(name).expect("a place");
        let started = std::time::Instant::now();
        let mut game = match Skirmish::around(&world, place, rules, 7) {
            Ok(game) => game,
            Err(problem) => {
                println!("{problem}");
                continue;
            }
        };
        let ready = started.elapsed().as_secs_f32();
        let started = std::time::Instant::now();
        let (mut events, mut still) = (Vec::new(), vec![0u32; 8]);
        let mut slowest = 0.0_f32;
        for _ in 0..60 * 120 {
            let step = std::time::Instant::now();
            game.step(&world, &Moves::default(), Hands::default(), &mut events);
            slowest = slowest.max(step.elapsed().as_secs_f32());
            for (one, still) in game.fighters().iter().zip(&mut still).skip(1) {
                *still += u32::from(one.is_up() && one.body().speed() < 0.2);
            }
        }
        let took = started.elapsed().as_secs_f32() / 7.2;
        let downs: Vec<_> = game.tallies().iter().map(|tally| tally.downs).collect();
        let still: Vec<_> = still.iter().map(|steps| steps / 72).collect();
        println!(
            "{name}: ready in {ready:.2} s, {took:.3} ms a step (slowest {:.1}), downs {downs:?}, still {still:?} %",
            slowest * 1000.0
        );
        assert!(
            downs.iter().sum::<u32>() > 4,
            "nobody finds anybody at {name}"
        );
        played += 1;
    }
    assert!(played >= 4);
}

/// The whole city as one arena: how long it takes to walk it all, and to
/// find a way across a few streets.
#[test]
#[ignore = "needs the package of the map (GAME_MAP)"]
fn the_whole_city_is_walked_as_what_is_around_one() {
    let folder = std::env::var_os("GAME_MAP").expect("GAME_MAP says where the package is");
    let world = Package(folder.into())
        .read(&mut |_| ())
        .expect("the city")
        .world;
    let middle = world.place("Piazza Cavour").expect("a place").at;
    let started = std::time::Instant::now();
    let paths = Footpaths::everywhere(&world, middle);
    println!(
        "{} spots in {:.1} s",
        paths.spots().len(),
        started.elapsed().as_secs_f32()
    );
    let mut rng = DetRng::new(4);
    let (mut slowest, mut found) = (0.0_f32, 0);
    for _ in 0..300 {
        let from = paths.any(&mut rng).expect("a spot");
        let off = Vec2::new(rng.between(-70.0, 70.0), rng.between(-70.0, 70.0));
        let Some(to) = paths.near(paths.at(from) + off) else {
            continue;
        };
        let started = std::time::Instant::now();
        found += usize::from(paths.way(from, to).is_some());
        slowest = slowest.max(started.elapsed().as_secs_f32());
    }
    println!("{found} ways, the slowest in {:.2} ms", slowest * 1000.0);

    // Who plays has only what is around: it must be the same.
    let started = std::time::Instant::now();
    let around = Footpaths::open(&world, middle);
    let took = started.elapsed().as_secs_f32();
    let (mut same, mut unreached) = (0u32, 0u32);
    for spot in paths.spots() {
        let (at, height) = (paths.at(*spot), paths.height(*spot));
        if at.distance(middle) > 60.0 {
            continue;
        }
        let here = around.standing(at, height);
        if here.is_some_and(|here| around.at(here) == at && around.height(here) == height) {
            same += 1;
        } else {
            unreached += 1;
        }
    }
    // And going on, no step is long: a run across the city and back.
    let mut walked = around.clone();
    let mut took_each: Vec<f32> = (0..60 * 60)
        .map(|step| {
            let on = (step as f32 * 0.1 * std::f32::consts::PI / 180.0).sin() * 400.0;
            let at = middle + Vec2::new(on, on * 0.5);
            let feet = world.walkable().top_support(at).height();
            let started = std::time::Instant::now();
            walked.follow(&world, at, feet);
            started.elapsed().as_secs_f32() * 1000.0
        })
        .collect();
    took_each.sort_by(f32::total_cmp);
    let part = |of: f32| took_each[((took_each.len() - 1) as f32 * of) as usize];
    println!(
        "going on: {:.2} ms half the times, {:.2} nearly always, {:.2} once in a thousand, {:.1} at most",
        part(0.5),
        part(0.95),
        part(0.999),
        part(1.0)
    );
    println!("around one: {took:.3} s, {same} spots as in the whole city, {unreached} not");
    assert!(same > 1000 && unreached * 100 <= same, "{same} {unreached}");

    // A match in it: the others stay around who plays.
    let rules = Rules::usual(Format::Everyone, Level::Normal);
    let mut game = Skirmish::across(&world, rules, 3);
    let (mut events, mut slowest, mut far) = (Vec::new(), 0.0_f32, 0.0_f32);
    let started = std::time::Instant::now();
    for at in 0..60 * 120 {
        let step = std::time::Instant::now();
        game.step(&world, &Moves::default(), Hands::default(), &mut events);
        let took = step.elapsed().as_secs_f32();
        slowest = slowest.max(took);
        if took > 0.005 {
            println!("  step {at}: {:.1} ms", took * 1000.0);
        }
        let me = game.fighters()[0].body().at();
        let others = game.fighters().iter().skip(1).filter(|one| one.is_up());
        let nearest = others
            .map(|one| one.body().at().distance(me))
            .fold(f32::MAX, f32::min);
        if nearest < f32::MAX {
            far = far.max(nearest);
        }
    }
    let downs: Vec<_> = game.tallies().iter().map(|tally| tally.downs).collect();
    println!(
        "a match: {:.3} ms a step (slowest {:.1}), downs {downs:?}, the nearest never farther than {far:.0} m",
        started.elapsed().as_secs_f32() / 7.2,
        slowest * 1000.0
    );
    assert!(downs.iter().sum::<u32>() > 4 && far < 200.0);
    assert!(paths.spots().len() > 200_000 && found > 100);
}

/// Cars go along the streets of the real city with nobody at the wheel: from
/// every place one begins at, how far they get, what they hit, and that
/// nobody falls out of the city.
#[test]
#[ignore = "needs the package of the map (GAME_MAP)"]
fn cars_go_around_the_real_city() {
    let folder = std::env::var_os("GAME_MAP").expect("GAME_MAP says where the package is");
    let world = Package(folder.into())
        .read(&mut |_| ())
        .expect("the city")
        .world;
    let (mut begun, mut driven, mut steps) = (0, 0.0, 0u32);
    let started = std::time::Instant::now();
    for place in world.places() {
        let drive = Drive::from(&world, &place.name, place.seen_from, place.yaw);
        let Ok(mut drive) = drive else {
            println!("{}: no street", place.name);
            continue;
        };
        begun += 1;
        let from = drive.car().at();
        let (mut events, mut still, mut stuck) = (Vec::new(), 0u32, 0u32);
        for _ in 0..60 * 60 {
            let pedals = drive.along_the_street(&world, 12.0);
            still = if drive.car().speed().abs() < 0.3 {
                still + 1
            } else {
                0
            };
            let back = still > 240;
            if back {
                (still, stuck) = (0, stuck + 1);
                let car = drive.car();
                let down = car.wheels().iter().filter(|wheel| wheel.is_down()).count();
                println!(
                    "  stuck at {:.1}, touching {}, {down} wheels down, roll {:.2}, pitch {:.2}",
                    car.at(),
                    car.scrapes(),
                    car.roll(),
                    car.pitch()
                );
            }
            drive.step(&world, &pedals, back, &mut events);
            steps += 1;
            let car = drive.car();
            let ground = world.walkable().terrain().height_at(car.at());
            assert!(
                car.height().is_finite() && car.height() > ground - 20.0,
                "a car fell out of the city at {}",
                car.at()
            );
        }
        driven += drive.driven();
        let hard = |event: &&DriveEvent| matches!(event, DriveEvent::Bump(Bump::Wall(speed)) if *speed > 3.0);
        println!(
            "{}: from {from:.0}, {:.0} m in a minute, {} hits, stuck {stuck} times",
            place.name,
            drive.driven(),
            events.iter().filter(hard).count(),
        );
    }
    let each = started.elapsed().as_secs_f64() * 1000.0 / f64::from(steps);
    println!("{begun} cars, {driven:.0} m, {each:.4} ms a step");
    assert!(begun * 10 >= world.places().len() * 9);
}

/// What the body of a car costs in the real city: how much of it is held
/// around the car, how long a step takes, and the steps that bring squares in.
#[test]
#[ignore = "needs the package of the map (GAME_MAP)"]
fn a_car_holds_little_of_the_real_city() {
    let folder = std::env::var_os("GAME_MAP").expect("GAME_MAP says where the package is");
    let world = Package(folder.into())
        .read(&mut |_| ())
        .expect("the city")
        .world;
    let (mut plain, mut bringing) = (Vec::new(), Vec::new());
    let (mut squares, mut triangles) = (0, 0);
    for name in ["Piazza Tre Martiri", "Arco d'Augusto", "Ponte di Tiberio"] {
        let place = world.place(name).expect("a place");
        let from = Drive::from(&world, name, place.seen_from, place.yaw).expect("a street");
        let (mut car, mut around) = (from.car().clone(), Around::default());
        for step in 0..60 * 30 {
            let pedals = from_the_streets(&world, &car);
            let before = around.brought();
            let started = std::time::Instant::now();
            car.step(&world, &mut around, &pedals, &mut Vec::new());
            let took = started.elapsed().as_secs_f32() * 1000.0;
            match around.brought() - before {
                0 => plain.push(took),
                // The first step has everything to bring: a game begins.
                _ if step > 0 => bringing.push(took),
                many => println!("{name}: {many} squares to begin with, {took:.1} ms"),
            }
            let held = around.held();
            (squares, triangles) = (squares.max(held.0), triangles.max(held.1));
        }
    }
    let told = |name: &str, times: &mut Vec<f32>| {
        times.sort_by(f32::total_cmp);
        let at = |part: f32| times[((times.len() - 1) as f32 * part) as usize];
        let mean = times.iter().sum::<f32>() / times.len() as f32;
        println!(
            "{name}: {} times, {mean:.3} ms, one in a hundred {:.2}, the slowest {:.2}",
            times.len(),
            at(0.99),
            at(1.0)
        );
        (mean, at(0.99))
    };
    let (mean, _) = told("a step", &mut plain);
    let (_, slow) = told("a step that brings a square", &mut bringing);
    println!(
        "at most {squares} squares, {triangles} triangles of {}",
        world.solid().triangles()
    );
    assert!(mean < 1.5 && slow < 12.0);
    assert!(triangles * 20 < world.solid().triangles());
}

/// The pedals of who goes fast along the streets.
fn from_the_streets(world: &World, car: &Car) -> Pedals {
    let ahead = facing(car.yaw());
    let there = car.at() + ahead * (7.0 + car.speed().abs() * 0.7);
    let Some(spot) = world.streets().near(there, 30.0, true) else {
        return Pedals::foot(-0.5);
    };
    let along = spot.along * spot.along.dot(ahead).signum();
    let aside = wrap_angle(car.yaw() - yaw_towards(spot.at + along * 3.0 - car.at()));
    Pedals {
        steer: Axis::clamped(aside * 2.6),
        ..Pedals::foot((18.0 - car.speed()) * 0.4)
    }
}

/// Dropped from the sky over the houses, one stands on their roofs and
/// walks about, never inside them.
#[test]
#[ignore = "needs the package of the map (GAME_MAP)"]
fn the_roofs_carry_who_walks_on_them() {
    let folder = std::env::var_os("GAME_MAP").expect("GAME_MAP says where the package is");
    let world = Package(folder.into())
        .read(&mut |_| ())
        .expect("the city")
        .world;
    let middle = world.place("Piazza Cavour").expect("a place").at;
    let mut rng = DetRng::new(11);
    let ghost = Moves {
        ghost: true,
        ..Moves::default()
    };
    let up = Moves {
        boost: true,
        sprint: true,
        ..Moves::default()
    };
    let (mut roofs, mut under, mut steps, mut slowest) = (0, 0, 0, 0.0_f32);
    for _ in 0..400 {
        let off = Vec2::new(rng.between(-350.0, 350.0), rng.between(-350.0, 350.0));
        let mut body = Body::standing(&world, middle + off, rng.between(-3.0, 3.0));
        body.step(&world, &ghost, false, &mut Vec::new());
        for _ in 0..80 {
            body.step(&world, &up, false, &mut Vec::new());
        }
        body.step(&world, &ghost, false, &mut Vec::new());
        for _ in 0..400 {
            body.step(&world, &Moves::default(), false, &mut Vec::new());
        }
        let ground = |body: &Body| world.walkable().terrain().height_at(body.at());
        if body.feet() < ground(&body) + 3.0 {
            continue;
        }
        roofs += 1;
        let ahead = Moves {
            forward: Axis::clamped(1.0),
            ..Moves::default()
        };
        for _ in 0..240 {
            let started = std::time::Instant::now();
            body.step(&world, &ahead, false, &mut Vec::new());
            slowest = slowest.max(started.elapsed().as_secs_f32());
            steps += 1;
        }
        // On the ground again it must be outdoors: under an eave, not farther.
        let roofed = |off: Vec2| {
            let from = to_world(body.at() + off, body.feet() + 60.0);
            let down = Ray::new(from, -Vec3::Y).expect("down");
            let over = world.solid().first_hit(&down, 58.0);
            over.is_some_and(|hit| hit.matter == Matter::Terracotta)
        };
        let around = (0..8).map(|turn| Vec2::from_angle(turn as f32 * 0.785) * 1.1);
        let inside = body.feet() < ground(&body) + 1.0 && around.into_iter().all(roofed);
        if inside {
            println!("inside at {}, {:.2}", body.at(), body.feet());
        }
        under += usize::from(inside);
    }
    println!(
        "{roofs} roofs, {steps} steps, the slowest {:.2} ms, {under} ended under one",
        slowest * 1000.0
    );
    assert!(roofs > 100 && under <= roofs / 20);
}

/// On real streets, kerbs and slopes, who brakes without steering goes
/// straight.
#[test]
#[ignore = "needs the package of the map (GAME_MAP)"]
fn cars_brake_straight_in_the_real_city() {
    let folder = std::env::var_os("GAME_MAP").expect("GAME_MAP says where the package is");
    let world = Package(folder.into())
        .read(&mut |_| ())
        .expect("the city")
        .world;
    let middle = world.place("Piazza Cavour").expect("a place").at;
    let mut rng = DetRng::new(5);
    let pedals = Pedals::foot;
    let (mut times, mut left_out, mut worst) = (0, 0, 0.0_f32);
    for _ in 0..4000 {
        let off = Vec2::new(rng.between(-900.0, 900.0), rng.between(-900.0, 900.0));
        let mut car = Car::parked(&world, middle + off, rng.between(-3.0, 3.0));
        let mut around = Around::default();
        let mut bumps = Vec::new();
        for _ in 0..400 {
            if !bumps.is_empty() || car.speed() > 60.0 / 3.6 || !car.has_room(&world) {
                break;
            }
            car.step(&world, &mut around, &pedals(1.0), &mut bumps);
        }
        let (fast, before) = (car.speed() > 58.0 / 3.6, car.yaw());
        let (mut scraped, mut least) = (false, 4);
        for _ in 0..150 {
            if car.speed() > 2.0 {
                car.step(&world, &mut around, &pedals(-1.0), &mut bumps);
                scraped |= car.scrapes();
                least = least.min(car.wheels().iter().filter(|wheel| wheel.is_down()).count());
            }
        }
        // Flying off a bank, or against something, it is not braking.
        if !fast || !bumps.is_empty() {
            continue;
        }
        if scraped || least == 0 {
            left_out += 1;
        } else {
            times += 1;
            worst = worst.max(wrap_angle(car.yaw() - before).abs());
        }
    }
    assert!(left_out * 20 < times, "{left_out} left out of {times}");
    println!("{times} times, {left_out} left out, at worst {worst:.3} rad");
    assert!(times > 500 && worst < 0.08, "{worst}");
}

/// What the start of the game does with the real city, piece by piece, and
/// how long it takes; and that by pieces it is the same as all together.
#[test]
#[ignore = "needs the package of the map (GAME_MAP)"]
fn what_the_start_costs() {
    let package = Package(std::env::var_os("GAME_MAP").expect("GAME_MAP").into());
    let clock = |what: &str, since: std::time::Instant| {
        println!("  {:7.2} s  {what}", since.elapsed().as_secs_f32());
    };
    let now = std::time::Instant::now;
    let started = now();
    let glimpse = package.glimpse().expect("a glimpse");
    clock("a glimpse", started);
    let started = now();
    let city = package.read(&mut |_| ()).expect("the city");
    clock("the city read", started);
    let (world, scenery) = (&city.world, &city.scenery);
    let here = glimpse.start;

    let started = now();
    let batches = batches(scenery);
    clock("batches", started);
    let near: Vec<&Batch> = batches
        .iter()
        .filter(|batch| batch.distance(here) < 250.0)
        .collect();
    let mut pictures: Vec<usize> = near.iter().flat_map(|one| one.pictures.clone()).collect();
    pictures.sort_unstable();
    pictures.dedup();
    println!(
        "{} batches, {} near, with {} pictures of {}",
        batches.len(),
        near.len(),
        pictures.len(),
        city.gallery.count()
    );
    let started = now();
    let bytes: usize = parallel::each(&pictures, |index| {
        let picture = city.gallery.picture(*index).expect("a picture");
        picture.pixels.len()
    })
    .iter()
    .sum();
    clock(&format!("their pictures, {} MB", bytes >> 20), started);

    let rank = |piece: &Piece| {
        let surface = &scenery.surfaces[piece.surface];
        (surface.cover == Cover::Whole).then_some(match surface.name.as_str() {
            "marble" | "stone" | "kerb" | "paint" => 3,
            "metal" | "porphyry" => 2,
            "plaster" | "brick" => 1,
            _ => 0,
        })
    };
    let started = now();
    let layers = Layers::new(&scenery.pieces, rank);
    clock("the layers, laid", started);
    let started = now();
    let close = parallel::each(&near, |batch| layers.lifts(&batch.pieces));
    clock("what is lifted near by", started);
    drop(close);
    let started = now();
    let some = parallel::each(&batches, |batch| layers.lifts(&batch.pieces));
    clock("what is lifted everywhere", started);
    let mut little = vec![Lifts::new(); scenery.pieces.len()];
    for (batch, lifts) in batches.iter().zip(some) {
        for (piece, lifts) in batch.pieces.iter().zip(lifts) {
            little[*piece] = lifts;
        }
    }
    let all: Vec<usize> = (0..scenery.pieces.len()).collect();
    let started = now();
    let whole = layers.lifts(&all);
    clock("the same, all together", started);
    println!("{} faces", whole.iter().map(Vec::len).sum::<usize>());
    assert!(little == whole, "by batches it is not the same");
    let started = now();
    let tangents = parallel::each(&scenery.pieces, |piece| tangents::of(&piece.mesh).len());
    clock("tangents", started);
    println!("{} corners", tangents.iter().sum::<usize>());

    let started = now();
    let arenas = game_app::session::arenas(world);
    clock(&format!("{} arenas", arenas.len()), started);
    let started = now();
    let chart = Chart::of(world);
    clock(&format!("the chart, {:?}", chart.squares()), started);
    let started = now();
    let mut packed = Vec::new();
    chart.pack(&mut packed);
    clock(
        &format!("the chart kept in {} kB", packed.len() >> 10),
        started,
    );
}

/// Who drives around the real city sees the car and never the inside of a
/// wall: how often the eyes are brought nearer, how fast, and whether they go
/// to and fro.
#[test]
#[ignore = "needs the package of the map (GAME_MAP)"]
fn the_eyes_of_who_drives_in_the_real_city() {
    let folder = std::env::var_os("GAME_MAP").expect("GAME_MAP says where the package is");
    let world = Package(folder.into())
        .read(&mut |_| ())
        .expect("the city")
        .world;
    // Leaves are not walls.
    let sees = |from: Vec3, to: Vec3| {
        let (way, mut gone) = (to - from, 0.0);
        while let Some(ray) = Ray::new(from + way.normalize() * gone, way) {
            match world.solid().first_hit(&ray, way.length() - gone) {
                Some(hit) if hit.matter.lets_shots_through() => gone += hit.distance + 0.05,
                hit => return hit.is_none(),
            }
        }
        true
    };
    let (mut frames, mut blind, mut low) = (0u32, 0u32, 0u32);
    let (mut near, mut pumps, mut runs) = (0u32, 0u32, Vec::new());
    for place in world.places() {
        let Ok(mut drive) = Drive::from(&world, &place.name, place.seen_from, place.yaw) else {
            continue;
        };
        let (mut eyes, mut events) = (Chase::default(), Vec::new());
        // How far the eyes are, where they last turned back, and which way.
        let (mut last, mut turned, mut way) = (None::<f32>, 0.0_f32, 0.0_f32);
        for step in 0..60 * 40 {
            events.clear();
            let back = step % 600 == 599 && drive.car().speed().abs() < 0.3;
            let pedals = drive.along_the_street(&world, 13.0);
            drive.step(&world, &pedals, back, &mut events);
            let car = drive.car();
            let pose = car.towards(car, 0.0);
            let hands = game_app::chase::Hands::default();
            let shot = eyes.step(&world, car, &pose, &hands, 1.0 / 60.0);
            let roof = to_world(car.at(), car.height() + game_domain::car::TALL + 0.12);
            let ground = world
                .walkable()
                .terrain()
                .height_at(game_domain::math::to_plan(shot.eyes));
            let far = shot.eyes.distance(roof);
            frames += 1;
            blind += u32::from(!sees(roof, shot.eyes));
            low += u32::from(shot.eyes.y < ground + 0.3);
            near += u32::from(far < 4.5);
            if let Some(last) = last.filter(|_| !back && events.is_empty()) {
                let gone = far - last;
                runs.push(gone.abs() * 60.0);
                if gone * way < 0.0 && (far - turned).abs() > 0.4 {
                    pumps += 1;
                    turned = far;
                }
                way = if gone.abs() > 0.005 { gone } else { way };
            }
            last = Some(far);
        }
    }
    runs.sort_by(f32::total_cmp);
    let part = |of: f32| runs[((runs.len() - 1) as f32 * of) as usize];
    let minutes = f64::from(frames) / 3600.0;
    println!(
        "{minutes:.0} minutes: something in between {:.2}% of the time, under the ground {low}, \
         nearer than usual {:.1}%, to and fro {:.1} times a minute, moving {:.1} m/s once in a \
         hundred, {:.1} once in a thousand, {:.1} at most",
        f64::from(blind) * 100.0 / f64::from(frames),
        f64::from(near) * 100.0 / f64::from(frames),
        f64::from(pumps) / minutes,
        part(0.99),
        part(0.999),
        part(1.0),
    );
    assert!(
        blind * 100 < frames && low == 0,
        "{blind} {low} of {frames}"
    );
}
