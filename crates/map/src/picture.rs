//! Pictures and their smaller copies: engines do not make them for JPEG and
//! PNG, and without them the city shimmers from afar.

use std::sync::LazyLock;

use game_app::scenery::{Content, Picture};

/// Leaves less opaque than this are a hole.
pub const CUT: u8 = 128;

/// Decodes a JPEG or a PNG and adds every smaller copy.
pub fn decode(bytes: &[u8], content: Content) -> Result<Picture, String> {
    let picture = image::load_from_memory(bytes).map_err(|problem| problem.to_string())?;
    let (width, height) = (picture.width(), picture.height());
    if width != height || !width.is_power_of_two() {
        return Err(format!(
            "{width}×{height} pixel: serve un quadrato con lato potenza di due"
        ));
    }
    Ok(with_copies(picture.into_rgba8().into_raw(), width, content))
}

/// Adds to the pixels of a square picture its halves, quarters, and so on.
pub fn with_copies(pixels: Vec<u8>, size: u32, content: Content) -> Picture {
    let levels = size.ilog2() + 1;
    let mut all = pixels;
    all.reserve(all.len() / 3 + 4);
    let coverage = (content == Content::CutOut).then(|| opaque_part(&all, 1.0));
    let (mut start, mut side) = (0, size as usize);
    while side > 1 {
        let level = halved(&all[start..start + side * side * 4], side, content);
        start += side * side * 4;
        side /= 2;
        match coverage {
            Some(wanted) => all.extend(kept_open(level, wanted)),
            None => all.extend(level),
        }
    }
    Picture {
        size,
        levels,
        content,
        pixels: all,
    }
}

/// The picture at half the size: each pixel the mean of four. Colours are
/// mixed as light, and what is transparent lends no colour.
fn halved(pixels: &[u8], side: usize, content: Content) -> Vec<u8> {
    let half = side / 2;
    let lights = &*LIGHT;
    let mut out = Vec::with_capacity(half * half * 4);
    for y in 0..half {
        for x in 0..half {
            let corner = (y * 2 * side + x * 2) * 4;
            let four = [corner, corner + 4, corner + side * 4, corner + side * 4 + 4];
            let mean = |channel: usize| {
                let sum: u32 = four.iter().map(|at| u32::from(pixels[at + channel])).sum();
                ((sum + 2) / 4) as u8
            };
            if content == Content::Data {
                out.extend([mean(0), mean(1), mean(2), mean(3)]);
                continue;
            }
            let weight = |at: usize| match content {
                Content::CutOut | Content::Film => f32::from(pixels[at + 3]) + 0.01,
                Content::Colour | Content::Data => 1.0,
            };
            let whole: f32 = four.iter().map(|at| weight(*at)).sum();
            for channel in 0..3 {
                let light: f32 = four
                    .iter()
                    .map(|at| lights.of[usize::from(pixels[at + channel])] * weight(*at))
                    .sum();
                out.push(lights.back(light / whole));
            }
            out.push(mean(3));
        }
    }
    out
}

/// sRGB to light and back, close enough for a mean (a power of 2.2). Powers
/// are slow and a city has hundreds of millions of pixels: they are worked
/// out once.
struct Light {
    /// The light of each value.
    of: [f32; 256],
    /// From how much light on the next value is nearer.
    until: [f32; 255],
}

static LIGHT: LazyLock<Light> = LazyLock::new(|| {
    let light = |value: f32| (value / 255.0).powf(2.2);
    Light {
        of: core::array::from_fn(|value| light(value as f32)),
        until: core::array::from_fn(|value| light(value as f32 + 0.5)),
    }
});

impl Light {
    fn back(&self, light: f32) -> u8 {
        self.until.partition_point(|until| *until <= light) as u8
    }
}

/// Which part of a picture is not a hole, its opacity multiplied by `by`.
fn opaque_part(pixels: &[u8], by: f32) -> f32 {
    let (all, _) = pixels.as_chunks::<4>();
    let opaque = all
        .iter()
        .filter(|pixel| f32::from(pixel[3]) * by >= f32::from(CUT));
    opaque.count() as f32 / all.len().max(1) as f32
}

/// Smaller copies of leaves lose the thin ones, and crowns fade from afar:
/// the opacity is raised until as much is left as in the largest.
fn kept_open(mut pixels: Vec<u8>, wanted: f32) -> Vec<u8> {
    let (mut low, mut high) = (0.25_f32, 8.0_f32);
    for _ in 0..12 {
        let middle = f32::midpoint(low, high);
        if opaque_part(&pixels, middle) < wanted {
            low = middle;
        } else {
            high = middle;
        }
    }
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel[3] = (f32::from(pixel[3]) * high).min(255.0) as u8;
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_smaller_copy_is_there() {
        let picture = with_copies(vec![200; 16 * 16 * 4], 16, Content::Data);
        assert_eq!(picture.levels, 5);
        assert_eq!(picture.pixels.len(), (256 + 64 + 16 + 4 + 1) * 4);
        assert!(picture.pixels.iter().all(|value| *value == 200));
    }

    #[test]
    fn colours_are_mixed_as_light() {
        // Black and white in equal parts: brighter than the middle number.
        let pixels = [[0, 0, 0, 255], [255; 4], [255; 4], [0, 0, 0, 255]].concat();
        let picture = with_copies(pixels, 2, Content::Colour);
        assert!(
            (180..195).contains(&picture.pixels[16]),
            "{}",
            picture.pixels[16]
        );
    }

    #[test]
    fn every_value_comes_back_from_light() {
        for value in 0..=255u8 {
            assert_eq!(LIGHT.back(LIGHT.of[usize::from(value)]), value);
        }
        for step in 0..1000 {
            let light = step as f32 / 999.0;
            let slowly = (light.powf(1.0 / 2.2) * 255.0).round() as i32;
            assert!(
                (i32::from(LIGHT.back(light)) - slowly).abs() <= 1,
                "{light}"
            );
        }
    }

    #[test]
    fn leaves_do_not_vanish_from_afar() {
        // Thin stripes: one column in four is a leaf.
        let pixels: Vec<u8> = (0..64 * 64)
            .flat_map(|at| [40, 90, 30, if at % 4 == 0 { 255 } else { 0 }])
            .collect();
        let picture = with_copies(pixels, 64, Content::CutOut);
        let start = (64 * 64 + 32 * 32) * 4;
        let small = &picture.pixels[start..start + 16 * 16 * 4];
        assert!(opaque_part(small, 1.0) >= 0.25);
        // And their green is not muddied by what is transparent.
        assert!((i32::from(small[1]) - 90).abs() <= 2);
    }

    #[test]
    fn what_is_not_a_picture_is_said() {
        assert!(decode(b"not a picture", Content::Colour).is_err());
    }
}
