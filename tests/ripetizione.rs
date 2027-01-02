//! How much the surfaces of the city are seen to repeat, from above and from
//! afar, measured on the picture itself: before, with the picture of each
//! surface laid as it is, and after, taken apart as the rule of the map says.
//!
//! By default the pictures are invented here: marks strewn at random, the
//! same in every repetition, which is the hardest case. With
//! `ARIMINUM_MAPPA=folder of the package` they are the true ones, and the
//! numbers are printed (`docs/STRUMENTI.md`).
//!
//! It needs a graphics card, or a pretended one. Where there is none nothing
//! is measured, unless `ARIMINUM_SCHEDA` says that there must be.

use std::path::{Path, PathBuf};

use game_app::domain::rng::DetRng;
use game_app::ports::Gallery;
use game_app::scenery::{Content, Cover, Picture, Surface};
use game_client::swatch::{self, Swatches};
use game_map::glb::Glb;
use game_map::patterns::Patterns;
use game_map::picture;

/// What is measured: its name, how many metres its picture covers, and how
/// much of a repetition may still be seen, in the true pictures and in the
/// invented ones. In the true ones the pace of the joints stays, that is
/// there in the street too. Porphyry is twice: as the rule of the map says,
/// and, last, as it is drawn for a package older than that rule, which does
/// not say on which cube one is: it has no stripes, but it still repeats.
///
/// With the rule some of it stays, and it can be reckoned: the cubes of the
/// invented picture differ by 12.7% of their light and, from this far, the
/// shades add 8.4%. Of 12.7² + 8.4² what comes back is 0.70.
const SURFACES: [(&str, f32, [f32; 2]); 7] = [
    ("porphyry", 6.4, [0.85, 0.75]),
    ("roof_tiles", 4.0, [0.6, 0.15]),
    ("brick", 2.0, [0.4, 0.35]),
    ("plaster", 2.0, [0.25, 0.35]),
    ("slabs", 4.0, [0.25, 0.2]),
    ("asphalt", 3.0, [0.25, 0.4]),
    ("porphyry", 6.4, [1.0, 1.0]),
];
const OLD_PORPHYRY: usize = SURFACES.len() - 1;
/// Metres and pixels a side of a piece: five centimetres a pixel, as from
/// forty or fifty metres up.
const PIECE: (f32, u32) = (25.6, 512);

/// The width of an arc of porphyry, in metres: four in a picture.
const ARC: f32 = 1.6;
/// How much of the stripes between an arc and the next may be seen.
const STRIPES: f32 = 0.04;

/// Marks at random, as large as a hand.
fn marks(rng: &mut DetRng) -> Vec<f32> {
    let side = SIDE;
    let mut light = vec![0.45_f32; side * side];
    for _ in 0..260 {
        let (x, y) = (rng.unit() * side as f32, rng.unit() * side as f32);
        let (wide, dark) = (3.0 + rng.unit() * 9.0, rng.unit() * 0.5 - 0.25);
        let reach = wide.ceil() as i32;
        for down in -reach..=reach {
            for right in -reach..=reach {
                if ((right * right + down * down) as f32) < wide * wide {
                    let at = |from: f32, by: i32| (from as i32 + by).rem_euclid(side as i32);
                    light[at(y, down) as usize * side + at(x, right) as usize] += dark;
                }
            }
        }
    }
    light
}

/// Cubes of porphyry in rows, no two alike, without the joints, that come
/// back in the street too. In the pictures of the older packages an arc is
/// darker at its sides: here by a seventh, more than in the true ones.
fn stones(rng: &mut DetRng, old: bool) -> Vec<f32> {
    let of_each: Vec<f32> = (0..CUBES * CUBES)
        .map(|_| 0.45 + 0.09 * (rng.unit() - 0.5))
        .collect();
    let arc = SIDE as f32 / 4.0;
    let pixel = |at: usize| {
        let part = (at % SIDE) as f32 / arc * std::f32::consts::TAU;
        let side = if old {
            1.0 - 0.07 * (1.0 + part.cos())
        } else {
            1.0
        };
        of_each[cube(at)] * side
    };
    (0..SIDE * SIDE).map(pixel).collect()
}

/// Pixels and cubes along a side of an invented picture.
const SIDE: usize = 256;
const CUBES: usize = 64;

/// The cube a pixel is on.
fn cube(at: usize) -> usize {
    let wide = SIDE / CUBES;
    at / SIDE / wide * CUBES + at % SIDE / wide
}

/// The picture of a surface of ours, and its smaller copies.
fn invented(which: usize) -> Picture {
    let side = SIDE;
    let mut rng = DetRng::new(which as u64);
    let light = match SURFACES[which].0 {
        "porphyry" => stones(&mut rng, which == OLD_PORPHYRY),
        _ => marks(&mut rng),
    };
    let mut pixels: Vec<u8> = Vec::new();
    let (mut now, mut wide, mut levels) = (light, side, 0);
    loop {
        for one in &now {
            let value = (one.clamp(0.05, 1.0) * 255.0) as u8;
            pixels.extend([value, value, value, 255]);
        }
        levels += 1;
        if wide == 1 {
            break;
        }
        let half = wide / 2;
        now = (0..half * half)
            .map(|at| {
                let (x, y) = (at % half * 2, at / half * 2);
                let corner = y * wide + x;
                (now[corner] + now[corner + 1] + now[corner + wide] + now[corner + wide + 1]) / 4.0
            })
            .collect();
        wide = half;
    }
    Picture {
        size: side as u32,
        levels,
        content: Content::Colour,
        pixels,
    }
}

/// On which cube each point of a picture is, as the package tells it.
fn invented_cubes() -> Picture {
    let pixel = |at: usize| [(cube(at) >> 8) as u8, cube(at) as u8, 4 * 28, 255];
    Picture {
        size: SIDE as u32,
        levels: 1,
        content: Content::Data,
        pixels: (0..SIDE * SIDE).flat_map(pixel).collect(),
    }
}

/// The surfaces that are measured, with invented pictures.
fn of_ours() -> (Vec<Surface>, Vec<Picture>) {
    let surface = |(index, (name, side, _)): (usize, &(&str, f32, [f32; 2]))| Surface {
        name: (*name).to_owned(),
        base: [1.0; 4],
        roughness: 1.0,
        colour: Some(index),
        relief: None,
        occlusion_roughness: None,
        cover: Cover::Whole,
        cubes: (index == 0).then_some(SURFACES.len()),
        side: *side,
        weave: None,
    };
    let surfaces = SURFACES.iter().enumerate().map(surface).collect();
    let pictures = (0..SURFACES.len()).map(invented);
    (surfaces, pictures.chain([invented_cubes()]).collect())
}

/// Those of a package, with their own.
fn of_the_map(folder: &Path) -> (Vec<Surface>, Vec<Picture>) {
    let bytes = std::fs::read(folder.join("citta.glb")).expect("the drawn city");
    let city = Glb::open(&bytes).expect("glTF");
    let known = city.surfaces();
    let gallery = city.pictures(&known).expect("pictures");
    let mut pictures = Vec::new();
    let mut taken = |index: Option<usize>| {
        pictures.push(gallery.picture(index?).expect("a picture"));
        Some(pictures.len() - 1)
    };
    let surfaces: Vec<Surface> = SURFACES
        .iter()
        .map(|(name, ..)| {
            let found = known.iter().find(|surface| surface.name == *name);
            let mut surface = found.expect("a surface of the map").clone();
            surface.colour = taken(surface.colour);
            surface.relief = taken(surface.relief);
            surface.occlusion_roughness = taken(surface.occlusion_roughness);
            surface
        })
        .collect();
    let mut surfaces = surfaces;
    // Older packages do not have it: then the first is as the last.
    if let Ok(cubes) = std::fs::read(folder.join("porphyry_cubi.png")) {
        surfaces[0].cubes = Some(pictures.len());
        pictures.push(picture::decode(&cubes, Content::Data).expect("the cubes"));
    }
    (surfaces, pictures)
}

/// How much each surface is like itself a repetition farther, along and down:
/// the worse of the two.
fn repeats(swatches: &Swatches) -> Vec<f32> {
    let (metres, pixels) = PIECE;
    let flat = swatches.without_slow_changes(pixels as usize / 8);
    let of = |(which, (_, side, _)): (usize, &(&str, f32, [f32; 2]))| {
        let pace = (side / metres * pixels as f32).round() as usize;
        flat.alike(which, (pace, 0))
            .max(flat.alike(which, (0, pace)))
    };
    SURFACES.iter().enumerate().map(of).collect()
}

/// How much darker the darkest column of an arc of porphyry is than the
/// lightest: a part of its light. Over the whole piece, arc upon arc.
fn stripes(swatches: &Swatches, which: usize) -> f32 {
    let (metres, pixels) = PIECE;
    let chord = (ARC / metres * pixels as f32).round() as usize;
    let mut columns = vec![(0.0_f32, 0.0_f32); chord];
    for (at, light) in swatches.light[which].iter().enumerate() {
        let column = &mut columns[at % swatches.side % chord];
        (column.0, column.1) = (column.0 + light, column.1 + 1.0);
    }
    let means = || columns.iter().map(|(sum, count)| sum / count);
    let (low, high) = (means().fold(1.0, f32::min), means().fold(0.0, f32::max));
    (high - low) / high
}

#[test]
fn from_afar_no_surface_is_seen_to_come_back() {
    let map = std::env::var_os("ARIMINUM_MAPPA").map(PathBuf::from);
    let (mut surfaces, pictures) = map.as_deref().map_or_else(of_ours, of_the_map);
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let assets = std::env::var_os("ARIMINUM_ASSETS").map_or(assets, PathBuf::from);
    let Some(before) = swatch::paint(&surfaces, pictures.clone(), PIECE, &assets) else {
        let must = std::env::var_os("ARIMINUM_SCHEDA").is_some();
        assert!(!must, "no graphics card, and there must be one");
        eprintln!("no graphics card: nothing is measured");
        return;
    };
    let patterns = Patterns::known().expect("the table of the game");
    let knows_its_cubes = surfaces[0].cubes.is_some();
    for surface in &mut surfaces {
        surface.weave = patterns.of(&surface.name);
    }
    let after = swatch::paint(&surfaces, pictures, PIECE, &assets).expect("the same card");
    if let Some(folder) = std::env::var_os("ARIMINUM_CAMPIONI").map(PathBuf::from) {
        for (name, swatches) in [("prima", &before), ("dopo", &after)] {
            swatches
                .save(&folder.join(format!("{name}.pgm")))
                .expect("a picture");
        }
    }
    let mut wrong: Vec<String> = Vec::new();
    let mut check = |right: bool, words: String| {
        if !right {
            wrong.push(words);
        }
    };
    for (which, whose) in [(0, "con la regola"), (OLD_PORPHYRY, "pacchetto vecchio")] {
        let (seen, left) = (stripes(&before, which), stripes(&after, which));
        println!("strisce del porfido, {whose}: prima {seen:.3}  dopo {left:.3}");
        check(
            left < STRIPES,
            format!("the arcs are seen as stripes: {left}"),
        );
    }
    let (before, after) = (repeats(&before), repeats(&after));
    for (((name, _, most), before), after) in SURFACES.iter().zip(&before).zip(&after) {
        println!("{name:12} prima {before:.2}  dopo {after:.2}");
        check(*before > 0.9, format!("{name} repeats, as it is: {before}"));
        // A package that does not say on which cube one is: nothing to do.
        let blind = *name == "porphyry" && !knows_its_cubes;
        let most = if blind {
            1.0
        } else {
            most[usize::from(map.is_none())]
        };
        check(
            *after <= most,
            format!("{name} is still seen to repeat: {after}"),
        );
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
