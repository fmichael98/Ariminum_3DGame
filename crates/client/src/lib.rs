//! # game-client
//!
//! The driving adapter: the game as one sees, hears and plays it, on Bevy.
//!
//! Nothing here decides anything: views read the [`Session`](flow::Session)
//! and its events, only [`flow`] advances it. The city comes through the
//! port of `game-app`; this crate does not know where from.
//!
//! * [`loading`] — the title page, and the threads that prepare the city
//!   behind the menu; [`start`] — when one can begin to play;
//! * [`city`] — meshes, materials and trees handed to the renderer;
//!   [`weave`] — surfaces whose pictures are not seen to come back;
//! * [`menu`] — the pages one chooses from;
//!   [`naming`] — where one writes the name of a place; [`worldmap`] — the
//!   large map; [`marks`] — what who plays has marked on it;
//! * [`canvas`] — how many pixels are drawn; [`costs`] — what they cost;
//! * [`scene`] — the camera; [`night`] — sky, sun or moon, lamps: the hour;
//! * [`input`] — keys and mouse;
//! * [`tuner`] — how the car drives, changed while one drives; [`tape`] — the
//!   last moments of a drive, kept to be sent;
//! * [`gun`] — the gun in the hands; [`models`] — its shapes;
//! * [`car`] — the car one drives; [`chase`] — the eyes of who drives it;
//!   [`dash`] — its instruments; [`engine`] — its voice; [`pad`] — the game
//!   pad;
//! * [`people`] — the others, walking, aiming and falling;
//! * [`targets`] — the silhouettes of the range;
//! * [`street`] — the things of the street, where the game has put them;
//! * [`impact`] — marks, chips, dust, tracers and flashes;
//! * [`sound`] — every sound, made here from numbers;
//! * [`hud`] and [`board`] — what is written over the city, always and in a
//!   match; [`text`] — every word of it;
//! * [`look`] — fonts and colours;
//! * [`capture`] — pictures taken without a person; [`swatch`] — pieces of
//!   surfaces alone, to measure them.

// Bevy systems take their parameters by value and have many of them.
#![allow(
    clippy::needless_pass_by_value,
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "the shape of Bevy systems"
)]

pub mod board;
pub mod canvas;
pub mod capture;
pub mod car;
pub mod chase;
pub mod city;
pub mod config;
pub mod costs;
pub mod dash;
pub mod engine;
pub mod flow;
pub mod gun;
pub mod hud;
pub mod impact;
pub mod input;
pub mod loading;
pub mod look;
pub mod marks;
pub mod menu;
pub mod minimap;
pub mod models;
pub mod naming;
pub mod night;
pub mod pad;
pub mod people;
pub mod scene;
pub mod sound;
pub mod spyglass;
pub mod start;
pub mod street;
pub mod swatch;
pub mod tape;
pub mod targets;
pub mod text;
pub mod tuner;
pub mod weave;
pub mod worldmap;

use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;
use bevy::window::{MonitorSelection, WindowMode, WindowResolution};
use game_app::ports::{CitySource, Drawer, Folder, Larder};

use config::Choices;
pub use config::{Capture, ClientConfig, Viewpoint, WindowChoice};

/// Opens the window, reads the city from `source` and starts the game; what
/// the player chooses goes in `drawer`, what need not be worked out again in
/// `larder`, what is meant to be found and sent in `folder`. Returns when the window is closed.
pub fn run(
    source: Box<dyn CitySource>,
    drawer: Box<dyn Drawer>,
    larder: Box<dyn Larder>,
    folder: Box<dyn Folder>,
    config: ClientConfig,
) -> AppExit {
    let window = Window {
        title: text::TITLE.to_owned(),
        mode: match config.window {
            WindowChoice::Fullscreen => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            WindowChoice::Windowed { .. } => WindowMode::Windowed,
        },
        resolution: match config.window {
            WindowChoice::Windowed { width, height } => WindowResolution::new(width, height),
            WindowChoice::Fullscreen => WindowResolution::default(),
        },
        present_mode: menu::present_mode(config.settings.vsync),
        // One frame ahead and no more: hands are felt sooner.
        desired_maximum_frame_latency: core::num::NonZero::new(1),
        ..default()
    };
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(window),
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: config.assets_dir.to_string_lossy().into_owned(),
                    ..default()
                })
                // Pictures must not be taken while shaders are still being built.
                .set(RenderPlugin {
                    synchronous_pipeline_compilation: config.capture.is_some(),
                    ..default()
                }),
        )
        .add_plugins(RenderDiagnosticsPlugin)
        .insert_resource(Choices(config.settings.clone()))
        .insert_resource(config)
        .insert_resource(menu::Kept(drawer))
        .insert_resource(marks::Marks::from(&*folder))
        .insert_resource(tuner::Shelves(folder))
        .insert_resource(loading::Loader::new(source, larder))
        .init_resource::<costs::Work>()
        .add_systems(PreStartup, look::load_fonts)
        .add_systems(First, costs::begin)
        .add_systems(Last, costs::end)
        .add_plugins((
            flow::FlowPlugin,
            (scene::ScenePlugin, canvas::CanvasPlugin, weave::WeavePlugin),
            (night::NightPlugin, street::StreetPlugin),
            (loading::LoadingPlugin, start::StartPlugin),
            (
                (menu::MenuPlugin, naming::NamingPlugin),
                spyglass::SpyglassPlugin,
                minimap::MinimapPlugin,
                worldmap::WorldMapPlugin,
                marks::MarksPlugin,
            ),
            input::InputPlugin,
            gun::GunPlugin,
            targets::TargetsPlugin,
            people::PeoplePlugin,
            impact::ImpactPlugin,
            sound::SoundPlugin,
            (hud::HudPlugin, board::BoardPlugin),
            (tuner::TunerPlugin, tape::TapePlugin),
            (
                pad::PadPlugin,
                car::CarPlugin,
                chase::ChasePlugin,
                dash::DashPlugin,
                engine::EnginePlugin,
            ),
            capture::CapturePlugin,
        ))
        .run()
}
