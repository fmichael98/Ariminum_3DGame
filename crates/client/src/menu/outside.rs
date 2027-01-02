//! What the pages change besides themselves: the city behind the first one,
//! the window, how loud everything is.

use bevy::audio::{GlobalVolume, Volume};
use bevy::prelude::*;
use bevy::window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode};
use game_app::domain::body::{RADIUS, TALL};
use game_app::domain::math::to_world;
use game_app::settings::Resolution;

use crate::config::{Choices, ClientConfig};
use crate::flow::Town;
use crate::marks::Marks;
use crate::{scene, start};

/// Behind the first page: the chosen place, looked at slowly.
pub(super) fn drift(
    town: Res<Town>,
    (choices, marks): (Res<Choices>, Res<Marks>),
    time: Res<Time>,
    camera: Single<(&mut Transform, &mut Projection), With<scene::Camera>>,
) {
    let world = &town.0;
    let Some((at, yaw)) = start::outlook(&town, &choices, &marks) else {
        return;
    };
    let at = world.free_near(at, RADIUS, TALL);
    let ground = world.walkable().top_support(at).height();
    let now = time.elapsed_secs();
    let (mut eyes, mut lens) = camera.into_inner();
    eyes.translation = to_world(at, ground + 2.3 + (now * 0.11).sin() * 0.3);
    // A little to the left: the words are there.
    let yaw = yaw + 0.22 + (now * 0.07).sin() * 0.3;
    eyes.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(0.07);
    if let Projection::Perspective(lens) = &mut *lens {
        lens.fov = scene::field_of_view(&choices);
    }
}

/// The window as it was chosen. A whole screen keeps its own pixels: the
/// picture has those that were chosen ([`canvas`](crate::canvas)).
pub(super) fn dress_the_window(
    choices: Res<Choices>,
    config: Res<ClientConfig>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    mut last: Local<Option<(bool, bool, Resolution)>>,
) {
    let chosen = &choices.0;
    let wanted = (chosen.fullscreen, chosen.vsync, chosen.resolution);
    // As it was opened, until somebody changes something.
    let before = last.replace(wanted);
    let Some(before) = before.filter(|before| *before != wanted) else {
        return;
    };
    if config.capture.is_some() {
        return;
    }
    if before.1 != wanted.1 {
        window.present_mode = present_mode(wanted.1);
    }
    if wanted.0 {
        window.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Current);
        return;
    }
    window.mode = WindowMode::Windowed;
    match wanted.2 {
        Resolution::Screen => window.set_maximized(true),
        Resolution::Of(wide, tall) => {
            window.set_maximized(false);
            window.resolution.set_physical_resolution(wide, tall);
        }
    }
}

/// A shooter wants the freshest picture, not the smoothest: but a whole one,
/// not the top of one and the bottom of the next.
pub fn present_mode(vsync: bool) -> PresentMode {
    if vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::Mailbox
    }
}

pub(super) fn tune(choices: Res<Choices>, mut volume: ResMut<GlobalVolume>) {
    if choices.is_changed() {
        // As ears hear it: half the way is half as loud.
        let part = choices.0.volume.get();
        volume.volume = Volume::Linear(part * part * 1.6);
    }
}
