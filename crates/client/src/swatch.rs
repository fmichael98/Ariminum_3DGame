//! Flat pieces of surfaces seen from straight above, painted without a
//! window: to measure on the picture itself whether a surface is seen to
//! repeat, and by how much.

use std::path::Path;
use std::sync::{Arc, Mutex};

use bevy::asset::AssetPlugin;
use bevy::camera::{ImageRenderTarget, RenderTarget, ScalingMode};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use game_app::scenery::{self, Picture, Surface};

use crate::city::{counted, dress, image_of, look_of};
use crate::weave::{WeavePlugin, Woven};

/// Frames between a try and the next: the first ones have nothing on them,
/// while the shaders are being prepared.
const FRAMES: u32 = 8;
/// After so many tries nothing will come any more.
const TRIES: u32 = 400;
/// Where the pieces lie, from the middle of the map: as in the city, whose
/// numbers are not small.
const PLACE: Vec3 = Vec3::new(-240.0, 4.0, -220.0);

/// Square pieces side by side, and what is seen of them: for each its
/// pixels, row by row, from 0 (black) to 1.
#[derive(Debug, Clone)]
pub struct Swatches {
    /// Pixels a side of each.
    pub side: usize,
    /// How light each pixel of each is.
    pub light: Vec<Vec<f32>>,
}

impl Swatches {
    /// Writes them one under the other, as a grey picture (PGM).
    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        let size = format!("P5\n{} {}\n255\n", self.side, self.side * self.light.len());
        let pixels = self.light.iter().flatten().map(|one| (one * 255.0) as u8);
        std::fs::write(
            file,
            size.into_bytes()
                .into_iter()
                .chain(pixels)
                .collect::<Vec<u8>>(),
        )
    }

    /// How much a piece is like itself moved by some pixels, from −1 to 1: of
    /// what comes back at that pace, 1. The slow changes of tone are taken out
    /// first, or any two near points would be alike.
    pub fn alike(&self, which: usize, (right, down): (usize, usize)) -> f32 {
        let Some(light) = self.light.get(which) else {
            return 0.0;
        };
        let side = self.side;
        let (wide, tall) = (side.saturating_sub(right), side.saturating_sub(down));
        let pairs = || {
            (0..tall).flat_map(move |y| {
                (0..wide).map(move |x| (y * side + x, (y + down) * side + x + right))
            })
        };
        let count = (wide * tall).max(1) as f64;
        let mean = |of: fn((usize, usize)) -> usize| {
            pairs().map(|pair| f64::from(light[of(pair)])).sum::<f64>() / count
        };
        let (here, there) = (mean(|pair| pair.0), mean(|pair| pair.1));
        let (mut both, mut one, mut other) = (0.0, 0.0, 0.0);
        for (at, next) in pairs() {
            let (a, b) = (f64::from(light[at]) - here, f64::from(light[next]) - there);
            both += a * b;
            one += a * a;
            other += b * b;
        }
        (both / (one * other).sqrt().max(1e-12)) as f32
    }

    /// The same pieces without what is wider than some pixels.
    #[must_use]
    pub fn without_slow_changes(&self, wide: usize) -> Self {
        let blurred = |light: &Vec<f32>| {
            let across = blur(light, self.side, wide);
            blur(&across, self.side, wide)
        };
        let light = self.light.iter().map(|light| {
            let slow = blurred(light);
            light
                .iter()
                .zip(slow)
                .map(|(one, slow)| one - slow)
                .collect()
        });
        Self {
            side: self.side,
            light: light.collect(),
        }
    }
}

/// The mean of every row around each point; the rows come out as columns.
fn blur(light: &[f32], side: usize, wide: usize) -> Vec<f32> {
    let mut out = vec![0.0; light.len()];
    for (y, row) in light.chunks(side).enumerate() {
        let mut sums = vec![0.0_f64];
        for one in row {
            sums.push(sums[sums.len() - 1] + f64::from(*one));
        }
        for x in 0..row.len() {
            let (from, to) = (x.saturating_sub(wide), (x + wide + 1).min(row.len()));
            out[x * side + y] = ((sums[to] - sums[from]) / (to - from) as f64) as f32;
        }
    }
    out
}

/// A square of ground with a picture on it.
fn square(metres: f32, at: Vec3, tile: f32) -> scenery::Mesh {
    let corners = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)];
    let place = |(x, z): (f32, f32)| at + Vec3::new(x, 0.0, z) * metres;
    scenery::Mesh {
        positions: corners.map(|one| place(one).to_array()).to_vec(),
        normals: vec![[0.0, 1.0, 0.0]; 4],
        // From the middle of the map, as the pavings are laid.
        uvs: corners
            .map(|one| [place(one).x / tile, place(one).z / tile])
            .to_vec(),
        tints: Vec::new(),
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

/// Paints square pieces of some surfaces, each so many metres and so many
/// pixels a side, with the shaders in a folder. Nothing if there is no card,
/// not even a pretended one.
pub fn paint(
    surfaces: &[Surface],
    pictures: Vec<Picture>,
    (metres, side): (f32, u32),
    assets: &Path,
) -> Option<Swatches> {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .set(AssetPlugin {
                file_path: assets.to_string_lossy().into_owned(),
                ..default()
            })
            .disable::<WinitPlugin>()
            .disable::<bevy::audio::AudioPlugin>(),
    )
    .add_plugins(WeavePlugin);
    while app.plugins_state() == bevy::app::PluginsState::Adding {
        std::thread::yield_now();
    }
    app.finish();
    app.cleanup();

    let count = surfaces.len() as u32;
    let world = app.world_mut();
    let target = world
        .resource_mut::<Assets<Image>>()
        .add(Image::new_target_texture(
            side * count,
            side,
            TextureFormat::Rgba8UnormSrgb,
            None,
        ));
    let pictures: Vec<Handle<Image>> = pictures
        .into_iter()
        .map(|picture| world.resource_mut::<Assets<Image>>().add(image_of(picture)))
        .collect();
    for (at, surface) in surfaces.iter().enumerate() {
        let look = world.resource_scope(|world, mut plain: Mut<'_, Assets<StandardMaterial>>| {
            let mut woven = world.resource_mut::<Assets<Woven>>();
            look_of(surface, &pictures, false, &mut plain, &mut woven)
        });
        let place = PLACE + Vec3::X * (at as f32 * metres);
        let mesh = square(metres, place, surface.side);
        let mesh = dress(counted(&mesh, Some(surface)));
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let mut commands = world.commands();
        let mut piece = commands.spawn((Mesh3d(mesh), NotShadowCaster));
        look.dress(&mut piece);
    }
    let middle = PLACE + Vec3::new(metres * count as f32 / 2.0, 0.0, metres / 2.0);
    world.spawn((
        Camera3d::default(),
        Msaa::Off,
        Tonemapping::None,
        RenderTarget::Image(ImageRenderTarget {
            handle: target.clone(),
            scale_factor: 1.0,
        }),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::Fixed {
                width: metres * count as f32,
                height: metres,
            },
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_translation(middle + Vec3::Y * 50.0).looking_to(Vec3::NEG_Y, Vec3::NEG_Z),
    ));
    // Low, as in the city: what is in relief is seen.
    world.spawn((
        DirectionalLight {
            illuminance: 2_000.0,
            ..default()
        },
        Transform::default().looking_to(Vec3::new(0.3, -0.65, -0.7), Vec3::Y),
    ));
    shoot(&mut app, &target, (surfaces.len(), side as usize))
}

/// Takes pictures until one is whole, and the same as the one before.
fn shoot(app: &mut App, target: &Handle<Image>, (count, side): (usize, usize)) -> Option<Swatches> {
    let taken: Arc<Mutex<Option<Vec<u8>>>> = Arc::default();
    let mut last: Option<Vec<u8>> = None;
    for _ in 0..TRIES {
        let keep = Arc::clone(&taken);
        app.world_mut()
            .spawn(Screenshot::image(target.clone()))
            .observe(move |shot: On<'_, '_, ScreenshotCaptured>| {
                if let Ok(mut keep) = keep.lock() {
                    keep.clone_from(&shot.image.data);
                }
            });
        for _ in 0..FRAMES {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let Some(pixels) = taken.lock().ok().and_then(|mut taken| taken.take()) else {
            continue;
        };
        if last.as_ref() == Some(&pixels) && is_whole(&pixels, count, side) {
            return Some(split(&pixels, count, side));
        }
        last = Some(pixels);
    }
    None
}

/// Whether there is something of every piece, and nothing of it is burnt.
fn is_whole(pixels: &[u8], count: usize, side: usize) -> bool {
    let swatches = split(pixels, count, side);
    swatches.light.iter().all(|light| {
        let most = light.iter().copied().fold(0.0, f32::max);
        let least = light.iter().copied().fold(1.0, f32::min);
        let burnt = light.iter().filter(|one| **one >= 1.0).count();
        most - least > 0.01 && least > 0.0 && burnt * 50 < light.len()
    })
}

fn split(pixels: &[u8], count: usize, side: usize) -> Swatches {
    let (pixels, _) = pixels.as_chunks::<4>();
    let light = |which: usize| {
        let rows = pixels.chunks(side * count);
        rows.flat_map(|row| row.iter().skip(which * side).take(side))
            .map(|[r, g, b, _]| (f32::from(*r) + f32::from(*g) + f32::from(*b)) / 765.0)
            .collect()
    };
    Swatches {
        side,
        light: (0..count).map(light).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_comes_back_is_like_itself_and_what_does_not_is_not() {
        let side = 64;
        let chance = |seed: usize| (seed.wrapping_mul(2_654_435_761) >> 7) as f32 % 97.0 / 97.0;
        let comes_back = (0..side * side).map(|at| chance(at / side * 16 + at % side % 16));
        let never = (0..side * side).map(|at| chance(at * 31 + 7));
        let swatches = Swatches {
            side,
            light: vec![comes_back.collect(), never.collect()],
        };
        assert!(swatches.alike(0, (16, 0)) > 0.99);
        assert!(swatches.alike(1, (16, 0)).abs() < 0.1);
        assert!(swatches.alike(9, (1, 0)).abs() < 1e-6, "there is no other");
        // A slow change alone is not something that comes back.
        let slope = Swatches {
            side,
            light: vec![
                (0..side * side)
                    .map(|at| (at % side) as f32 / 64.0)
                    .collect(),
            ],
        };
        assert!(slope.alike(0, (16, 0)) > 0.9);
        let flat = slope.without_slow_changes(4);
        assert!(flat.light[0][side * 32 + 32].abs() < 1e-3);
    }
}
