//! Where the city is painted: a picture with as many pixels as one chose, or
//! fewer when the card cannot keep up, stretched over the window with care.
//! What is written over it is always as sharp as the screen.

use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::diagnostic::DiagnosticsStore;
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, TextureFormat};
use bevy::shader::ShaderRef;
use bevy::ui_render::UiMaterialPlugin;
use bevy::window::{Monitor, PrimaryMonitor, PrimaryWindow};
use game_app::pace::Pace;
use game_app::settings::Pixels;

use crate::config::{Choices, ClientConfig};
use crate::costs;
use crate::scene;

/// More pictures a second than this are not worth fewer pixels.
const FASTEST: f32 = 120.0;
/// How much the edges a smaller picture has lost are drawn again.
const SHARPEN: f32 = 0.35;

/// How the picture goes on the window.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct Stretch {
    /// Its size in pixels, how much its edges are sharpened, and nothing.
    #[uniform(0)]
    numbers: Vec4,
    #[texture(1)]
    #[sampler(2)]
    picture: Handle<Image>,
}

impl UiMaterial for Stretch {
    fn fragment_shader() -> ShaderRef {
        "shaders/tela.wesl".into()
    }
}

/// How large the picture is now.
#[derive(Resource, Debug, Default)]
pub struct Canvas {
    /// In pixels.
    pub size: UVec2,
    /// Which part of the side of the window.
    pub part: f32,
    pace: Pace,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct CanvasPlugin;

impl Plugin for CanvasPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(UiMaterialPlugin::<Stretch>::default())
            .init_resource::<Canvas>()
            .add_systems(Startup, hang.after(scene::set_up))
            .add_systems(First, (keep_pace, fit).chain());
    }
}

/// The second camera, that shows the picture and what is written over it.
fn hang(mut commands: Commands, mut stretches: ResMut<Assets<Stretch>>) {
    commands.spawn((
        Camera2d,
        Camera {
            order: 1,
            ..default()
        },
        Msaa::Off,
        IsDefaultUiCamera,
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        GlobalZIndex(i32::MIN),
        MaterialNode(stretches.add(Stretch {
            numbers: Vec4::ONE,
            picture: Handle::default(),
        })),
    ));
}

/// Fewer pixels when the card is late, more when it has time.
fn keep_pace(
    choices: Res<Choices>,
    config: Res<ClientConfig>,
    diagnostics: Res<DiagnosticsStore>,
    monitors: Query<&Monitor, With<PrimaryMonitor>>,
    time: Res<Time<Real>>,
    mut canvas: ResMut<Canvas>,
) {
    canvas.part = match choices.0.pixels {
        // Pictures must not depend on who draws them.
        Pixels::Auto if config.capture.is_some() => 1.0,
        Pixels::Auto => {
            let rate = monitors
                .iter()
                .find_map(|monitor| monitor.refresh_rate_millihertz)
                .map_or(60.0, |rate| rate as f32 / 1000.0);
            let there = 1000.0 / rate.clamp(50.0, FASTEST);
            let work = costs::on_the_card(&diagnostics).unwrap_or(0.0);
            canvas.pace.feel(time.delta_secs(), work, there);
            canvas.pace.part()
        }
        Pixels::Part(percent) => f32::from(percent) / 100.0,
    };
}

/// A new picture when the window, or the part of it, is another.
fn fit(
    window: Single<&Window, With<PrimaryWindow>>,
    (choices, config): (Res<Choices>, Res<ClientConfig>),
    camera: Single<Entity, With<scene::Camera>>,
    shown: Single<&MaterialNode<Stretch>>,
    mut stretches: ResMut<Assets<Stretch>>,
    mut images: ResMut<Assets<Image>>,
    mut canvas: ResMut<Canvas>,
    mut commands: Commands,
) {
    let whole = window.physical_size();
    if whole.min_element() == 0 {
        return;
    }
    // A window has as many pixels as one chose; a whole screen has its own,
    // and it is the picture that has those. Nothing changes the monitor.
    let chosen = if choices.0.fullscreen && config.capture.is_none() {
        choices.0.resolution.part_of(whole.y)
    } else {
        1.0
    };
    let size = (whole.as_vec2() * canvas.part * chosen)
        .round()
        .as_uvec2()
        .max(UVec2::splat(16));
    if size == canvas.size {
        return;
    }
    canvas.size = size;
    // Another picture, not the same one resized: who shows it would go on
    // holding the old one.
    let picture = images.add(Image::new_target_texture(
        size.x,
        size.y,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    if let Some(mut stretch) = stretches.get_mut(&shown.0) {
        let sharpen = if size == whole { 0.0 } else { SHARPEN };
        stretch.numbers = Vec4::new(size.x as f32, size.y as f32, sharpen, 0.0);
        stretch.picture = picture.clone();
    }
    commands
        .entity(*camera)
        .insert(RenderTarget::Image(ImageRenderTarget {
            handle: picture,
            // So that a point of the picture is where it is in the window.
            scale_factor: size.x as f32 / window.width(),
        }));
}
