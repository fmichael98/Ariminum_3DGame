//! Pictures without a person: how the game is looked at by who cannot sit
//! at it. See [`Capture`](crate::config::Capture).

use std::time::Duration;

use bevy::camera::visibility::VisibilitySystems;
use bevy::diagnostic::DiagnosticsStore;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Capturing, Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use bevy::transform::TransformSystems;
use game_app::domain::car::Pedals;
use game_app::domain::math::{atan2, to_plan, wrap_angle, yaw_of_bearing, yaw_towards};
use game_app::domain::range::{Phase, Range};
use game_app::domain::units::Axis;
use game_app::domain::weapon::Gun;

use crate::config::{Capture, ClientConfig, Leaf, Script};
use crate::costs;
use crate::flow::{Asked, Screen, Seen, Session, Step};
use crate::hud::Overlay;
use crate::marks::Marks;
use crate::menu::{self, MenuSet, Page, Tab};
use crate::naming::Naming;
use crate::start::Coming;
use crate::tape::Keep;
use crate::tuner::Panel;
use crate::worldmap::Opening;

/// Frames to wait after the last picture so that it is written.
const FRAMES_AFTER_LAST: u32 = 30;

#[derive(Resource, Debug, Default)]
struct Progress {
    /// Frames drawn since the city appeared: the time of the game stands
    /// still while a page is open.
    frames: u32,
    taken: usize,
    frames_since_last: u32,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct CapturePlugin;

impl Plugin for CapturePlugin {
    fn build(&self, app: &mut App) {
        let frames_per_second = app
            .world()
            .get_resource::<ClientConfig>()
            .and_then(|config| config.capture.as_ref())
            .map(|capture| capture.frames_per_second.max(1));
        if let Some(frames_per_second) = frames_per_second {
            let frame = Duration::from_secs_f64(1.0 / f64::from(frames_per_second));
            app.insert_resource(TimeUpdateStrategy::ManualDuration(frame))
                .init_resource::<Progress>()
                .add_systems(
                    Update,
                    turn_the_page
                        .in_set(Step::Input)
                        .before(MenuSet)
                        .run_if(in_state(Screen::Playing).or_else(in_state(Screen::Menu))),
                )
                .add_systems(
                    Update,
                    act.in_set(Step::Input).run_if(in_state(Screen::Playing)),
                )
                .add_systems(
                    Update,
                    watch
                        .in_set(Step::View)
                        .after(crate::scene::look)
                        .run_if(in_state(Screen::Playing)),
                )
                .add_systems(
                    PostUpdate,
                    hover
                        .before(TransformSystems::Propagate)
                        .before(VisibilitySystems::VisibilityPropagate)
                        .run_if(in_state(Screen::Playing)),
                )
                .add_systems(
                    Last,
                    capture.run_if(in_state(Screen::Playing).or_else(in_state(Screen::Menu))),
                );
        }
    }
}

/// Opens the page a picture is asked of, once there is a city behind it.
fn turn_the_page(
    config: Res<ClientConfig>,
    coming: Option<Res<Coming>>,
    session: Option<Res<Session>>,
    screen: Res<State<Screen>>,
    marks: Res<Marks>,
    (mut page, mut map, mut naming): (ResMut<Page>, ResMut<Opening>, ResMut<Naming>),
    mut done: Local<bool>,
) {
    let wanted = config.capture.as_ref().and_then(|plan| plan.page);
    let whole = coming.is_some_and(|coming| coming.arrived.is_whole());
    let Some(wanted) = wanted.filter(|_| whole && !*done) else {
        return;
    };
    *done = true;
    *page = menu::home(*screen.get());
    *page = match wanted {
        Leaf::First => *page,
        Leaf::Sound => Page::Settings(Tab::Sound),
        Leaf::Picture => Page::Settings(Tab::Picture),
        Leaf::Hands => Page::Settings(Tab::Hands),
        Leaf::Places => Page::Places,
        Leaf::Credits => Page::Credits,
        Leaf::Map | Leaf::WholeMap => {
            map.open(&mut page);
            return;
        }
        Leaf::Name => {
            if let Some(session) = &session {
                naming.keep(session, &marks, &mut page);
            }
            return;
        }
    };
}

/// Where a script with more than one part is.
#[derive(Debug, Default, Clone, Copy)]
struct Phases {
    time: f32,
    begun: Option<f32>,
}

/// Plays the script.
fn act(
    config: Res<ClientConfig>,
    session: Res<Session>,
    frame: Res<Time>,
    (mut asked, mut panel, mut keep): (ResMut<Asked>, ResMut<Panel>, ResMut<Keep>),
    mut phases: Local<Phases>,
) {
    let Some(plan) = &config.capture else { return };
    let held = &mut asked.held.hands;
    match plan.script {
        Script::Look | Script::Watch | Script::Over => {}
        Script::Fire => held.trigger = true,
        Script::Aim => {
            held.aim = true;
            held.trigger = session.0.arms().aim() >= 1.0;
        }
        Script::Burst => held.trigger = session.0.arms().rounds() > Gun::Corso.spec().magazine - 12,
        Script::Pistol => {
            held.aim = true;
            asked.pressed.hands.take = Some(Gun::Pigna);
        }
        Script::Reload => {
            let full = session.0.arms().rounds() == Gun::Corso.spec().magazine;
            held.trigger = full;
            asked.pressed.hands.reload = !full;
        }
        Script::Run => {
            let phase = session.0.range().map(Range::phase);
            asked.pressed.start = phase == Some(Phase::Practice);
        }
        Script::Bot => play_alone(&session, &mut asked),
        Script::Drive | Script::Behind => drive_along(&session, &mut asked),
        Script::Tune => {
            drive_along(&session, &mut asked);
            if phases.time == 0.0 {
                panel.open();
                keep.ask();
            }
            phases.time += frame.delta_secs();
        }
        Script::Burn => {
            asked.held.pedals = Pedals {
                brake: Axis::clamped(1.0),
                steer: Axis::clamped(1.0),
                ..Pedals::foot(1.0)
            };
        }
        Script::Crash => asked.held.pedals = Pedals::foot(1.0),
        Script::Walk => asked.held.moves.forward = Axis::clamped(1.0),
        Script::Fly => {
            let moves = &mut asked.held.moves;
            moves.forward = Axis::clamped(1.0);
            if phases.time == 0.0 {
                asked.pressed.moves.ghost = true;
                asked.pressed.moves.tilt = 0.25;
            }
            asked.pressed.moves.faster = i32::from(phases.begun.is_none() && phases.time > 0.3);
            if phases.time > 0.3 {
                phases.begun = Some(phases.time);
            }
            phases.time += frame.delta_secs();
        }
        Script::Climb => {
            phases.time += frame.delta_secs();
            let moves = &mut asked.held.moves;
            let (up, lands) = (phases.time < 0.9, phases.time < 1.5);
            (moves.jump, moves.boost) = (phases.time < 0.25, up);
            moves.forward = Axis::clamped(if up { 0.72 } else { 0.16 });
            if (1.5..1.7).contains(&phases.time) || phases.time > 4.5 {
                moves.forward = Axis::default();
            }
            asked.pressed.moves.tilt = if lands { 0.0 } else { -0.004 };
        }
        Script::Slide => {
            let fast = session.0.drive().map_or(0.0, |drive| drive.car().speed());
            phases.time += frame.delta_secs();
            let time = phases.time;
            if fast > 14.0 && phases.begun.is_none() {
                phases.begun = Some(time);
            }
            let since = phases.begun.map_or(-1.0, |begun| time - begun);
            asked.held.pedals = Pedals {
                steer: Axis::clamped(match since {
                    ..0.0 => 0.0,
                    ..0.5 => 1.0,
                    _ => 0.5,
                }),
                hand_brake: (0.0..0.5).contains(&since),
                ..Pedals::foot(1.0)
            };
        }
        Script::Back => {
            phases.time += frame.delta_secs();
            let foot = if phases.time < 4.5 { -0.7 } else { 0.8 };
            asked.held.pedals = Pedals::foot(foot);
        }
        Script::Bend => {
            asked.held.pedals = Pedals {
                steer: Axis::clamped(0.8),
                ..Pedals::foot(0.7)
            };
        }
    }
}

/// The camera in front of the first opponent, going slowly around.
fn watch(
    config: Res<ClientConfig>,
    seen: Res<Seen>,
    time: Res<Time<Fixed>>,
    camera: Single<&mut Transform, With<crate::scene::Camera>>,
) {
    let watching = |plan: &Capture| plan.script == Script::Watch;
    if !config.capture.as_ref().is_some_and(watching) {
        return;
    }
    let stand = seen.stand(1, time.overstep_fraction());
    let turn = Quat::from_rotation_y(stand.yaw + 0.7 + time.elapsed_secs() * 0.35);
    let from = stand.feet + turn * Vec3::new(0.0, 1.55, -2.7);
    let mut camera = camera.into_inner();
    *camera = Transform::from_translation(from).looking_at(stand.feet + Vec3::Y * 1.05, Vec3::Y);
}

/// Keeps the eyes over the ground, as high as they were asked to be. From
/// there one sees the city alone: no gun, no writing.
fn hover(
    config: Res<ClientConfig>,
    session: Res<Session>,
    camera: Single<(&mut Transform, &Children), With<crate::scene::Camera>>,
    overlays: Query<Entity, With<Overlay>>,
    mut seen: Query<&mut Visibility>,
) {
    let Some(view) = config.viewpoint else { return };
    let Some(above) = view.above else { return };
    let at = Vec2::new(view.east, view.north);
    let ground = session.0.world().walkable().terrain().height_at(at);
    let (mut place, held) = camera.into_inner();
    *place = Transform {
        translation: Vec3::new(at.x, ground + above, -at.y),
        rotation: Quat::from_rotation_y(yaw_of_bearing(view.bearing))
            * Quat::from_rotation_x(view.pitch.to_radians()),
        scale: Vec3::ONE,
    };
    for entity in held.iter().chain(&overlays) {
        if let Ok(mut visibility) = seen.get_mut(entity) {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}

/// Turns to the nearest one in sight, and shoots; goes ahead otherwise.
fn play_alone(session: &Session, asked: &mut Asked) {
    let game = &session.0;
    let eye = game.body().eye();
    let clear = |at: Vec3| game.world().is_clear(eye, at);
    let near = game
        .fighters()
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(who, one)| {
            let mates = game.skirmish().is_some_and(|game| game.are_mates(0, *who));
            one.is_up() && !mates && clear(one.chest())
        })
        .map(|(_, one)| one.chest())
        .min_by(|one, other| one.distance(eye).total_cmp(&other.distance(eye)));
    let (hands, moves) = (&mut asked.held.hands, &mut asked.held.moves);
    let Some(there) = near else {
        (hands.trigger, hands.aim) = (false, false);
        moves.forward = Axis::clamped(0.6);
        // Along the walls, a little at a time.
        let ahead = game_app::domain::math::facing(game.body().yaw());
        let wall = eye + Vec3::new(ahead.x, 0.0, -ahead.y) * 2.5;
        asked.pressed.moves.turn = if clear(wall) { 0.0 } else { 0.08 };
        return;
    };
    let gap = there - eye;
    let flat = to_plan(gap);
    let turn = wrap_angle(yaw_towards(flat) - game.body().yaw());
    let tilt = atan2(gap.y, flat.length()) - game.body().pitch();
    asked.pressed.moves.turn = turn.clamp(-0.12, 0.12);
    asked.pressed.moves.tilt = tilt.clamp(-0.08, 0.08);
    moves.forward = Axis::default();
    hands.aim = true;
    hands.trigger = turn.abs() < 0.02;
}

/// Keeps to the middle of the streets, at the pace of a town.
fn drive_along(session: &Session, asked: &mut Asked) {
    let game = &session.0;
    let Some(drive) = game.drive() else { return };
    let car = drive.car();
    asked.held.pedals = drive.along_the_street(game.world(), 13.0);
    // Stuck: as a person would, one asks for the road.
    asked.pressed.back = car.wheels().iter().all(|wheel| !wheel.is_down());
}

fn capture(
    config: Res<ClientConfig>,
    writing: Query<(), With<Capturing>>,
    diagnostics: Res<DiagnosticsStore>,
    coming: Option<Res<Coming>>,
    mut progress: ResMut<Progress>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(plan) = &config.capture else { return };
    // A picture shows the whole city, always the same.
    if !coming.is_some_and(|coming| coming.arrived.is_whole()) {
        return;
    }
    let now = progress.frames as f32 / plan.frames_per_second.max(1) as f32;
    progress.frames += 1;
    let Some(&at) = plan.at_seconds.get(progress.taken) else {
        progress.frames_since_last += 1;
        if progress.frames_since_last >= FRAMES_AFTER_LAST && writing.is_empty() {
            for (name, ms) in costs::passes(&diagnostics).iter().take(16) {
                info!("cost on the card {ms:8.2} ms  {name}");
            }
            for (name, ms) in costs::askings(&diagnostics).iter().take(6) {
                info!("cost of asking   {ms:8.2} ms  {name}");
            }
            exit.write(AppExit::Success);
        }
        return;
    };
    if now < at {
        return;
    }
    if let Err(problem) = std::fs::create_dir_all(&plan.folder) {
        error!("cannot create {}: {problem}", plan.folder.display());
        exit.write(AppExit::error());
        return;
    }
    let path = plan
        .folder
        .join(format!("{:04}-{at:05.2}s.png", progress.taken + 1));
    info!("picture {}", path.display());
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
    progress.taken += 1;
    progress.frames_since_last = 0;
}
