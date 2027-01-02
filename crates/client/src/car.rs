//! The car one drives, as it is seen: its body, wheels that turn, steer and
//! follow the ground, and its lights.

use bevy::asset::RenderAssetUsages;
use bevy::gltf::GltfMaterialName;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::world_serialization::WorldInstanceReady;
use game_app::domain::car::{NOSE, Pose, TAIL, TRACK, WHEEL_RADIUS, WHEELBASE, WHEELS, WIDE};
use game_app::domain::math::to_world;

use crate::config::{Choices, Hour, Quality};
use crate::flow::{Paused, Screen, Seen, Session, Step};
use crate::pad;

/// The model; `scripts/auto.py` makes it.
const MODEL: &str = "veicoli/rav4.glb#Scene0";

/// Where the head lamps are, on the right side: aside, up, ahead.
const HEAD_LAMP: Vec3 = Vec3::new(0.58, 0.89, -1.88);
/// How strong they are, in lumens as the engine counts them.
const BEAM: f32 = 700_000.0;
/// The shade under the car: how much wider and longer it is, how dark, and
/// how high over the ground, not to fight with it.
const SHADE: (f32, f32, f32) = (0.7, 0.82, 0.025);
const SHADE_SIZE: u32 = 64;

/// The whole of the car; everything of it hangs from here.
#[derive(Component, Debug)]
pub struct Ride;

/// A wheel, by its number.
#[derive(Component, Debug)]
struct Turning(usize);

/// The shade under it.
#[derive(Component, Debug)]
struct Shade;

/// The beams, on or off with the lights.
#[derive(Component, Debug)]
struct Beam;

/// Whether the head lamps are on.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
struct HeadLamps(bool);

/// What shines on it, and how much.
#[derive(Resource, Debug, Default)]
struct Shining {
    heads: Option<Handle<StandardMaterial>>,
    tails: Option<Handle<StandardMaterial>>,
    /// Lamps on, brakes on: as they were last written.
    shown: Option<(bool, bool)>,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct CarPlugin;

impl Plugin for CarPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(HeadLamps(true))
            .init_resource::<Shining>()
            .add_systems(OnEnter(Screen::Playing), bring.run_if(is_driving))
            .add_systems(
                Update,
                (switch.in_set(Step::Input), (roll, shine).in_set(Step::View))
                    .run_if(in_state(Screen::Playing))
                    .run_if(is_driving),
            );
    }
}

/// Whether what is played is played in a car.
pub fn is_driving(session: Option<Res<Session>>) -> bool {
    session.is_some_and(|session| session.0.drive().is_some())
}

/// Where the car is drawn.
pub fn place_of(pose: &Pose) -> Transform {
    Transform {
        translation: to_world(pose.at, pose.height),
        rotation: Quat::from_array(pose.turn.xyzw()) * lean_of(pose),
        scale: Vec3::ONE,
    }
}

/// How much more the body leans than its springs make it.
fn lean_of(pose: &Pose) -> Quat {
    Quat::from_rotation_x(pose.lean.y) * Quat::from_rotation_z(-pose.lean.x)
}

fn bring(
    mut commands: Commands,
    assets: Res<AssetServer>,
    choices: Res<Choices>,
    seen: Res<Seen>,
    (mut meshes, mut images, mut materials): (
        ResMut<Assets<Mesh>>,
        ResMut<Assets<Image>>,
        ResMut<Assets<StandardMaterial>>,
    ),
    mut shining: ResMut<Shining>,
    mut lamps: ResMut<HeadLamps>,
) {
    *shining = Shining::default();
    lamps.0 = choices.0.hour == Hour::Night;
    let place = seen.car(1.0).map(|pose| place_of(&pose));
    // Lamps cast no shadows, and a car without one floats over the street.
    commands.spawn((
        Shade,
        DespawnOnExit(Screen::Playing),
        Mesh3d(meshes.add(Plane3d::new(
            Vec3::Y,
            Vec2::new(WIDE + SHADE.0, NOSE + TAIL + SHADE.0) / 2.0,
        ))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::BLACK,
            base_color_texture: Some(images.add(shade())),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            depth_bias: 12.0,
            ..default()
        })),
        NotShadowCaster,
        NotShadowReceiver,
        Transform::default(),
    ));
    commands
        .spawn((
            Ride,
            DespawnOnExit(Screen::Playing),
            WorldAssetRoot(assets.load(MODEL)),
            place.unwrap_or_default(),
            Visibility::Inherited,
        ))
        .observe(fit)
        .with_children(|car| {
            for side in [-1.0, 1.0] {
                let from = HEAD_LAMP * Vec3::new(side, 1.0, 1.0) - Vec3::Z * 0.2;
                let towards = from + Vec3::new(side * 0.6, -0.75, -14.0);
                car.spawn((
                    Beam,
                    SpotLight {
                        color: Color::srgb(1.0, 0.93, 0.80),
                        intensity: BEAM,
                        range: 70.0,
                        radius: 0.05,
                        inner_angle: 0.16,
                        outer_angle: 0.62,
                        // One of the two is enough to have shadows.
                        shadow_maps_enabled: side > 0.0 && choices.0.quality == Quality::High,
                        ..default()
                    },
                    Transform::from_translation(from).looking_at(towards, Vec3::Y),
                    Visibility::Hidden,
                ));
            }
        });
}

/// A dark patch with soft edges.
fn shade() -> Image {
    let side = SHADE_SIZE;
    let edge = |at: u32, long: f32| {
        let from_edge = 1.0 - ((at as f32 + 0.5) / side as f32 * 2.0 - 1.0).abs();
        (from_edge * long / (SHADE.0 * 1.3)).clamp(0.0, 1.0)
    };
    let mut pixels = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let soft =
                edge(x, f32::midpoint(WIDE, SHADE.0)) * edge(y, (NOSE + TAIL + SHADE.0) / 2.0);
            let soft = soft * soft * (3.0 - 2.0 * soft);
            pixels.extend([255, 255, 255, (soft * SHADE.1 * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// The model is there: which of its parts move, which shine.
fn fit(
    ready: On<WorldInstanceReady>,
    children: Query<&Children>,
    names: Query<&Name>,
    paints: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>,
    mut shining: ResMut<Shining>,
    mut commands: Commands,
) {
    let mut wheels = 0;
    for part in children.iter_descendants(ready.entity) {
        let wheel = names
            .get(part)
            .ok()
            .and_then(|name| name.strip_prefix("RUOTA_")?.parse::<usize>().ok());
        if let Some(number @ 1..=4) = wheel
            && children.contains(part)
        {
            commands.entity(part).insert(Turning(number - 1));
            wheels += 1;
        }
        if let Ok((name, paint)) = paints.get(part) {
            match name.0.as_str() {
                "FARI" => shining.heads = Some(paint.0.clone()),
                "STOP" => shining.tails = Some(paint.0.clone()),
                _ => {}
            }
        }
    }
    if wheels != 4 {
        error!("{MODEL} has {wheels} wheels");
    }
}

/// F, or X on the pad.
fn switch(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    paused: Res<Paused>,
    mut lamps: ResMut<HeadLamps>,
) {
    let asked = keys.just_pressed(KeyCode::KeyF) || pad::pressed(&pads, GamepadButton::West);
    if asked && !paused.0 {
        lamps.0 = !lamps.0;
    }
}

/// Puts the car, and each of its wheels, where they are now.
fn roll(
    seen: Res<Seen>,
    time: Res<Time<Fixed>>,
    mut car: Single<&mut Transform, With<Ride>>,
    mut wheels: Query<(&Turning, &mut Transform), Without<Ride>>,
    mut shade: Single<&mut Transform, (With<Shade>, Without<Ride>, Without<Turning>)>,
) {
    let Some(pose) = seen.car(time.overstep_fraction()) else {
        return;
    };
    **car = place_of(&pose);
    // Upside down its shade would be on the wrong side of it.
    shade.scale = Vec3::splat(f32::from(u8::from(pose.turn.up().y > 0.3)));
    // It lies on the ground, where the wheels are; in the air it stays there.
    let ground = |index: usize| pose.height + pose.wheels[index].pressed + pose.lift(index);
    let (front, rear) = (
        f32::midpoint(ground(0), ground(1)),
        f32::midpoint(ground(2), ground(3)),
    );
    let (left, right) = (
        f32::midpoint(ground(0), ground(2)),
        f32::midpoint(ground(1), ground(3)),
    );
    let middle = f32::midpoint(front, rear) + SHADE.2;
    **shade = Transform {
        translation: to_world(pose.at, middle),
        rotation: Quat::from_rotation_y(pose.yaw)
            * Quat::from_rotation_x(((front - rear) / WHEELBASE).atan())
            * Quat::from_rotation_z(((right - left) / TRACK).atan()),
        scale: shade.scale,
    };
    let back = shade.back() * ((TAIL - NOSE) / 2.0);
    shade.translation += back;
    for (Turning(index), mut place) in &mut wheels {
        let (wheel, rest) = (pose.wheels[*index], WHEELS[*index]);
        // The body leans over the wheels, and they stay on the ground.
        let back = lean_of(&pose).inverse();
        let middle = Vec3::new(rest.y, WHEEL_RADIUS + wheel.pressed, -rest.x);
        place.translation = back * middle;
        let steer = if *index < 2 { pose.steer } else { 0.0 };
        place.rotation = back * Quat::from_rotation_y(-steer) * Quat::from_rotation_x(-wheel.turn);
    }
}

fn shine(
    session: Res<Session>,
    lamps: Res<HeadLamps>,
    choices: Res<Choices>,
    mut shining: ResMut<Shining>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut beams: Query<&mut Visibility, With<Beam>>,
) {
    let Some(drive) = session.0.drive() else {
        return;
    };
    let on = (lamps.0, drive.car().is_braking());
    for mut beam in &mut beams {
        // By day the sun is thousands of times stronger.
        beam.set_if_neq(if lamps.0 && choices.0.hour == Hour::Night {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let (Some(heads), Some(tails)) = (&shining.heads, &shining.tails) else {
        return;
    };
    if shining.shown == Some(on) {
        return;
    }
    if let Some(mut head) = materials.get_mut(heads) {
        let light = if on.0 { 5.0 } else { 0.0 };
        head.emissive = LinearRgba::rgb(light, light * 0.93, light * 0.78);
    }
    if let Some(mut tail) = materials.get_mut(tails) {
        let light = match on {
            (_, true) => 2.6,
            // A glow behind the glass, that still looks like glass.
            (true, false) => 0.22,
            _ => 0.0,
        };
        tail.emissive = LinearRgba::rgb(light, light * 0.012, light * 0.008);
    }
    shining.shown = Some(on);
}

#[cfg(test)]
mod tests {
    use game_app::domain::turn::Turn;

    use super::*;

    #[test]
    fn the_model_goes_the_way_the_car_goes() {
        let pose = Pose {
            yaw: core::f32::consts::FRAC_PI_2,
            turn: Turn::looking(core::f32::consts::FRAC_PI_2, 0.1, 0.1),
            ..Pose::default()
        };
        let place = place_of(&pose);
        // A yaw of a quarter turn looks to the west.
        assert!(place.forward().x < -0.99 && place.forward().y > 0.05);
        assert!(place.right().y < -0.05, "leaning to the right");
    }
}
