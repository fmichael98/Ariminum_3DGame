//! The hour of the day: everything that is not the same by day and by night.
//!
//! The city is dressed once; changing the hour only turns things on and off
//! (whoever changes [`Choices`], the rest follows). By night
//! there is a painted sky with a moon, the lights the map knows of, lit
//! windows, and pavings that shine as if it had just rained.

use bevy::asset::RenderAssetUsages;
use bevy::camera::Exposure;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::atmosphere::ScatteringMedium;
use bevy::light::light_consts::lux;
use bevy::light::{
    Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfig, CascadeShadowConfigBuilder,
    EnvironmentMapLight, GeneratedEnvironmentMapLight, NotShadowCaster, Skybox, SunDisk,
};
use bevy::pbr::{AtmosphereSettings, DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};
use game_app::domain::math::to_world;
use game_app::domain::world::PlaceKind;
use game_app::parallel;
use game_app::scenery::{Beam, Lamp};

use crate::city::{CityPiece, TowardsSun};
use crate::config::{Choices, Hour, Quality};
use crate::flow::{Session, Step, Town};
use crate::scene::{self, Sun};
use crate::street::HangsOn;
use crate::weave::{Look, Woven};

/// The exposure of a street at night.
const NIGHT_EXPOSURE: f32 = 3.7;
/// The luminance that is white with that exposure, in cd/m².
const NIGHT_WHITE: f32 = 15.6;
/// The exposure of a sunny day.
const DAY_EXPOSURE: f32 = 13.55;
/// Light of the moon, in lux: ten times the real one, or nothing is seen.
const MOONLIGHT: f32 = 2.6;
/// How strong a lamp is, for each square metre of the square of its reach.
const LAMP_POWER: f32 = 62.0;
/// After how many seconds and frames the light of the sky is certainly done.
const SKY_SETTLES: (f32, u32) = (12.0, 300);
/// Lamps farther than this are only a bright dot, in metres.
const LAMPS_WITHIN: f32 = 130.0;
/// Pixels a side of the painted sky, and of the copy that lights things.
const SKY_SIZE: u32 = 1024;
const SKY_LIGHT_SIZE: u32 = 64;

/// The painted sky, large for the eyes and small to light things.
#[derive(Resource, Debug, Clone)]
pub struct NightSky {
    seen: Handle<Image>,
    felt: Handle<Image>,
}

/// The pictures of the night sky, painted while the city is prepared.
#[derive(Debug, Default)]
pub struct PaintedSky {
    seen: Image,
    felt: Image,
}

/// What changes in the materials of the city with the hour.
#[derive(Resource, Debug, Default)]
pub struct HourlyLooks {
    /// Panes with somebody behind them, and how they shine.
    pub lit: Vec<(Handle<StandardMaterial>, LinearRgba)>,
    /// Pavings, and how rough they are when dry.
    pub paved: Vec<(Look, f32)>,
}

/// The lamps of the city, until they are hung.
#[derive(Resource, Debug)]
pub struct Lamps(pub Vec<Lamp>);

/// A light of the night, and how strong it is near by.
#[derive(Component, Debug)]
struct NightLight(f32);

/// The torch under the barrel, and whether it is on.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Torch(pub bool);

/// The light of the torch.
#[derive(Component, Debug)]
struct TorchBeam;

/// The bulb of a lamp.
#[derive(Component, Debug)]
struct Bulb;

/// See the [module docs](self).
#[derive(Debug)]
pub struct NightPlugin;

impl Plugin for NightPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Torch>()
            .add_systems(
                Update,
                (hang_lamps, floodlights, hold_torch).run_if(resource_added::<Lamps>),
            )
            .add_systems(
                Update,
                switch_torch
                    .in_set(Step::View)
                    .run_if(resource_changed::<Torch>),
            )
            .add_systems(
                Update,
                (
                    (dress_the_eyes, light_the_sky, dress_the_city).run_if(the_hour_strikes),
                    tend_lamps,
                    settle_the_sky,
                )
                    .chain()
                    .in_set(Step::View)
                    .run_if(resource_exists::<NightSky>),
            );
    }
}

/// Which way the moon is.
pub fn towards_moon() -> Vec3 {
    Vec3::new(0.62, 0.62, 0.48).normalize()
}

// --- the sky -------------------------------------------------------------

/// A number from 0 to 1 that depends only on where it is asked.
fn chance(x: i32, y: i32, salt: u32) -> f32 {
    let mut hash = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77)
        ^ salt.wrapping_mul(0xC2B2_AE3D);
    hash = (hash ^ (hash >> 15)).wrapping_mul(0x2C1B_3C6D);
    hash = (hash ^ (hash >> 12)).wrapping_mul(0x297A_2D39);
    ((hash ^ (hash >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

/// Soft noise from 0 to 1, in four sizes.
fn cloud(at: Vec2) -> f32 {
    let (mut sum, mut tall, mut at) = (0.0, 0.5, at);
    for size in 0..5 {
        let cell = at.floor();
        let part = at - cell;
        let part = part * part * (3.0 - 2.0 * part);
        let corner = |x: i32, y: i32| chance(cell.x as i32 + x, cell.y as i32 + y, size);
        let low = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * part.x;
        let high = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * part.x;
        sum += (low + (high - low) * part.y) * tall;
        tall *= 0.5;
        at = Vec2::new(at.x * 1.6 + at.y * 1.2, at.y * 1.6 - at.x * 1.2) + 7.3;
    }
    sum
}

/// The light of the sky in a direction; 1 is white on the screen.
fn sky(towards: Vec3) -> Vec3 {
    let up = towards.y;
    let glow = (-up.max(0.0) * 4.2).exp();
    let mut light = Vec3::new(0.0085, 0.0125, 0.024)
        + Vec3::new(0.050, 0.043, 0.042) * glow
        + Vec3::new(0.030, 0.016, 0.004) * (-up.max(0.0) * 14.0).exp();
    if up < 0.0 {
        return light * (1.0 + up * 3.0).max(0.25);
    }
    let from_moon = towards.dot(towards_moon()).clamp(-1.0, 1.0).acos();
    // Thin clouds, brighter near the moon.
    let veil = cloud(Vec2::new(towards.x, towards.z) / (up + 0.22) * 2.1);
    let veil = ((veil - 0.44) * 3.2).clamp(0.0, 1.0) * (up * 6.0).min(1.0);
    let halo = (-from_moon * 5.5).exp();
    light += Vec3::new(0.030, 0.036, 0.052) * veil * (0.5 + 3.2 * halo);
    light += Vec3::new(0.10, 0.115, 0.15) * (-from_moon * 16.0).exp();
    // The moon, a little larger than the real one, with its seas.
    let radius = 0.0135;
    let disc = ((radius - from_moon) / 0.0012).clamp(0.0, 1.0);
    if disc > 0.0 {
        let seas = cloud(Vec2::new(towards.x - towards.z, towards.y) * 190.0);
        light = light.lerp(
            Vec3::new(1.0, 0.96, 0.88) * (1.2 + 2.6 * seas),
            disc * (1.0 - veil * 0.4),
        );
    }
    light
}

/// The stars, each a point of the picture; none behind the clouds.
fn star(face: i32, x: i32, y: i32, towards: Vec3) -> Vec3 {
    let lucky = chance(x + face * 4096, y, 91);
    if lucky > 0.0016 || towards.y < 0.02 {
        return Vec3::ZERO;
    }
    let size = chance(x + face * 4096, y, 92);
    let warm = chance(x + face * 4096, y, 93);
    let bright = 0.05 + size * size * size * size * 1.6;
    let veil = cloud(Vec2::new(towards.x, towards.z) / (towards.y + 0.22) * 2.1);
    let clear = 1.0 - ((veil - 0.44) * 3.2).clamp(0.0, 1.0);
    Vec3::new(0.85 + warm * 0.3, 0.95, 1.2 - warm * 0.3)
        * bright
        * clear
        * (towards.y * 5.0).min(1.0)
}

/// Three numbers in 32 bits with a shared exponent (`Rgb9e5Ufloat`).
fn packed(light: Vec3) -> u32 {
    let light = light.clamp(Vec3::ZERO, Vec3::splat(65_000.0));
    let largest = light.max_element().max(1.0e-5);
    let exponent = (largest.log2().floor() as i32 + 1).max(-15);
    let scale = (9.0 - exponent as f32).exp2();
    let part = |value: f32| ((value * scale + 0.5) as u32).min(511);
    part(light.x) | part(light.y) << 9 | part(light.z) << 18 | ((exponent + 15) as u32) << 27
}

/// The direction in the world of a point of a face of a cube of pictures.
fn direction(face: i32, u: f32, v: f32) -> Vec3 {
    let inside = match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    };
    // Cubes of pictures are left-handed: their Z looks the other way.
    Vec3::new(inside.x, inside.y, -inside.z).normalize()
}

fn cube(size: u32, stars: bool) -> Image {
    let bands: Vec<(i32, u32)> = (0..6)
        .flat_map(|face| (0..size / 16).map(move |band| (face, band)))
        .collect();
    // Not on the threads of the engine: somebody is already at the menu.
    let rows = parallel::each(&bands, |(face, band)| {
        let mut bytes = Vec::with_capacity((size * 16 * 4) as usize);
        for y in band * 16..(band + 1) * 16 {
            for x in 0..size {
                let part = |at: u32| (at as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let towards = direction(*face, part(x), part(y));
                let mut light = sky(towards);
                if stars {
                    light += star(*face, x as i32, y as i32, towards);
                }
                bytes.extend(packed(light).to_le_bytes());
            }
        }
        bytes
    });
    let mut image = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        rows.concat(),
        TextureFormat::Rgb9e5Ufloat,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image
}

/// Paints the sky. Slow: from a thread of its own.
pub fn paint_sky() -> PaintedSky {
    PaintedSky {
        seen: cube(SKY_SIZE, true),
        felt: cube(SKY_LIGHT_SIZE, false),
    }
}

/// Hands the painted sky to the renderer.
pub fn hang_sky(commands: &mut Commands, sky: PaintedSky, images: &mut Assets<Image>) {
    commands.insert_resource(NightSky {
        seen: images.add(sky.seen),
        felt: images.add(sky.felt),
    });
}

// --- the hour ------------------------------------------------------------

/// Whether everything is to be dressed: another hour, or a new city.
fn the_hour_strikes(
    choices: Res<Choices>,
    sky: Option<Res<NightSky>>,
    mut last: Local<Option<(Hour, Quality)>>,
) -> bool {
    let wanted = Some((choices.0.hour, choices.0.quality));
    let strikes = sky.is_some() && *last != wanted;
    if strikes {
        *last = wanted;
    }
    strikes
}

/// What the camera wears by day and by night.
fn dress_the_eyes(
    choices: Res<Choices>,
    sky: Res<NightSky>,
    camera: Single<Entity, With<scene::Camera>>,
    mut commands: Commands,
) {
    let plain = choices.0.quality == Quality::Low;
    let mut camera = commands.entity(*camera);
    camera.remove::<(
        AtmosphereSettings,
        AtmosphereEnvironmentMapLight,
        GeneratedEnvironmentMapLight,
        // Made by Bevy from the one above, as large as its first sky: left
        // here it does not fit the next one, and the game closes.
        EnvironmentMapLight,
        Skybox,
        DistanceFog,
    )>();
    match choices.0.hour {
        Hour::Night => {
            camera.insert((
                Exposure {
                    ev100: NIGHT_EXPOSURE,
                },
                Skybox {
                    image: Some(sky.seen.clone()),
                    brightness: NIGHT_WHITE,
                    ..default()
                },
                DistanceFog {
                    color: Color::linear_rgb(0.030, 0.030, 0.042),
                    directional_light_color: Color::NONE,
                    falloff: FogFalloff::from_visibility_squared(620.0),
                    ..default()
                },
                Bloom {
                    intensity: 0.17,
                    ..Bloom::NATURAL
                },
            ));
            if !plain {
                camera.insert(GeneratedEnvironmentMapLight {
                    environment_map: sky.felt.clone(),
                    intensity: NIGHT_WHITE * 3.0,
                    ..default()
                });
            }
        }
        Hour::Day if plain => {
            camera.insert((
                Exposure::default(),
                DistanceFog {
                    color: Color::srgb(0.72, 0.8, 0.9),
                    falloff: FogFalloff::from_visibility_squared(2600.0),
                    ..default()
                },
            ));
        }
        Hour::Day => {
            camera.insert((
                Exposure {
                    ev100: DAY_EXPOSURE,
                },
                AtmosphereSettings::default(),
                AtmosphereEnvironmentMapLight::default(),
                Bloom::NATURAL,
            ));
        }
    }
}

/// The painted sky lights the city always in the same way: once its light has
/// been worked out it is kept, instead of being worked out at every frame.
fn settle_the_sky(
    camera: Query<
        (Entity, Ref<GeneratedEnvironmentMapLight>),
        (With<scene::Camera>, Without<AtmosphereEnvironmentMapLight>),
    >,
    time: Res<Time<Real>>,
    mut waited: Local<(f32, u32)>,
    mut commands: Commands,
) {
    let Ok((camera, light)) = camera.single() else {
        return;
    };
    if light.is_added() {
        *waited = (0.0, 0);
    }
    *waited = (waited.0 + time.delta_secs(), waited.1 + 1);
    // The card may still be building what it needs for it.
    if waited.0 > SKY_SETTLES.0 && waited.1 > SKY_SETTLES.1 {
        commands
            .entity(camera)
            .remove::<GeneratedEnvironmentMapLight>();
    }
}

/// The sun or the moon, and the light that comes from everywhere.
fn light_the_sky(
    choices: Res<Choices>,
    towards_sun: Res<TowardsSun>,
    sun: Single<
        (
            Entity,
            &mut Transform,
            &mut DirectionalLight,
            &mut CascadeShadowConfig,
        ),
        With<Sun>,
    >,
    atmosphere: Query<Entity, With<Atmosphere>>,
    mut mediums: ResMut<Assets<ScatteringMedium>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut commands: Commands,
) {
    let (sun, mut place, mut light, mut shadows) = sun.into_inner();
    let plain = choices.0.quality == Quality::Low;
    let high = choices.0.quality == Quality::High;
    for old in &atmosphere {
        commands.entity(old).despawn();
    }
    if choices.0.hour == Hour::Night {
        commands.entity(sun).remove::<SunDisk>();
    } else {
        commands.entity(sun).insert(SunDisk::EARTH);
    }
    let (towards, colour, strength, farthest) = match choices.0.hour {
        Hour::Night => (
            towards_moon(),
            Color::srgb(0.66, 0.76, 1.0),
            MOONLIGHT,
            90.0,
        ),
        Hour::Day if plain => (towards_sun.0, Color::WHITE, 11_000.0, 160.0),
        Hour::Day => {
            commands.spawn(Atmosphere::earth(
                mediums.add(ScatteringMedium::earth(256, 256)),
            ));
            (towards_sun.0, Color::WHITE, lux::RAW_SUNLIGHT, 280.0)
        }
    };
    place.look_to(-towards, Vec3::Y);
    (light.color, light.illuminance) = (colour, strength);
    *shadows = CascadeShadowConfigBuilder {
        num_cascades: if high && choices.0.hour == Hour::Day {
            4
        } else {
            3
        },
        first_cascade_far_bound: 12.0,
        maximum_distance: if high { farthest } else { farthest * 0.6 },
        ..default()
    }
    .build();
    // The sky lights the shade by day; a little warm light stands for what
    // walls throw back, or shade would be blue.
    (ambient.color, ambient.brightness) = match choices.0.hour {
        Hour::Night => (Color::srgb(0.86, 0.88, 1.0), if plain { 5.0 } else { 3.2 }),
        Hour::Day if plain => (Color::srgb(0.8, 0.88, 1.0), 1_600.0),
        Hour::Day => (Color::srgb(1.0, 0.93, 0.82), 1_700.0),
    };
}

/// Lit panes, wet pavings, and how far the city is drawn.
fn dress_the_city(
    choices: Res<Choices>,
    looks: Res<HourlyLooks>,
    (mut materials, mut woven): (ResMut<Assets<StandardMaterial>>, ResMut<Assets<Woven>>),
    mut pieces: Query<(&CityPiece, &mut VisibilityRange)>,
    mut bulbs: Query<&mut Visibility, With<Bulb>>,
) {
    let night = choices.0.hour == Hour::Night;
    for (look, shine) in &looks.lit {
        if let Some(mut look) = materials.get_mut(look) {
            look.emissive = if night { *shine } else { LinearRgba::BLACK };
        }
    }
    for (look, dry) in &looks.paved {
        look.change(&mut materials, &mut woven, |look| {
            // As after rain: water fills the grain and mirrors the lamps.
            look.perceptual_roughness = if night { dry * 0.5 } else { *dry };
            look.reflectance = if night { 0.62 } else { 0.5 };
        });
    }
    for (piece, mut range) in &mut pieces {
        *range = piece.seen(choices.0.hour);
    }
    for mut bulb in &mut bulbs {
        *bulb = lit_if(night);
    }
}

// --- the lamps -----------------------------------------------------------

fn hang_lamps(
    mut commands: Commands,
    lamps: Res<Lamps>,
    choices: Res<Choices>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let bulb = meshes.add(
        Sphere::new(0.085)
            .mesh()
            .ico(2)
            .unwrap_or_else(|_| Sphere::new(0.085).into()),
    );
    let cage = meshes.add(Cuboid::new(0.2, 0.05, 0.2));
    let iron = materials.add(StandardMaterial {
        base_color: Color::srgb(0.06, 0.06, 0.065),
        perceptual_roughness: 0.6,
        ..default()
    });
    let shown = lit_if(choices.0.hour == Hour::Night);
    let mut glows: Vec<([f32; 3], Handle<StandardMaterial>)> = Vec::new();
    for lamp in &lamps.0 {
        let [red, green, blue] = lamp.colour;
        let colour = Color::srgb(red, green, blue);
        let power = LAMP_POWER * lamp.reach * lamp.reach;
        let light = NightLight(power);
        match lamp.beam {
            Beam::Cone { axis, half } => {
                commands.spawn(floodlight(
                    lamp.at,
                    axis,
                    half,
                    colour,
                    power * 2.0,
                    lamp.reach,
                ));
            }
            Beam::Around | Beam::FromAWall(_) => {
                // Away from the wall, or a white spot burns behind it.
                let off = if let Beam::FromAWall(away) = lamp.beam {
                    away * 0.5
                } else {
                    Vec3::ZERO
                };
                let mut spawned = commands.spawn((
                    light,
                    PointLight {
                        color: colour,
                        intensity: 0.0,
                        range: lamp.reach,
                        radius: 0.12,
                        ..default()
                    },
                    Transform::from_translation(lamp.at + off),
                    Visibility::Hidden,
                ));
                if let Some(thing) = lamp.on {
                    let home = lamp.at + off;
                    spawned.insert(HangsOn { thing, home });
                }
            }
        }
        if !lamp.shown {
            continue;
        }
        let glow = if let Some((_, glow)) = glows.iter().find(|(of, _)| *of == lamp.colour) {
            glow.clone()
        } else {
            let bright = colour.to_linear() * 9.0;
            let glow = materials.add(StandardMaterial {
                base_color: Color::linear_rgb(
                    bright.red + 1.0,
                    bright.green + 1.0,
                    bright.blue + 0.8,
                ),
                unlit: true,
                ..default()
            });
            glows.push((lamp.colour, glow.clone()));
            glow
        };
        let at = lamp.at
            + if let Beam::FromAWall(away) = lamp.beam {
                away * 0.16
            } else {
                Vec3::ZERO
            };
        let mut spawned = commands.spawn((
            Bulb,
            Mesh3d(bulb.clone()),
            MeshMaterial3d(glow),
            Transform::from_translation(at),
            NotShadowCaster,
            shown,
        ));
        if let Some(thing) = lamp.on {
            spawned.insert(HangsOn { thing, home: at });
        }
        if matches!(lamp.beam, Beam::FromAWall(_)) {
            commands.spawn((
                Mesh3d(cage.clone()),
                MeshMaterial3d(iron.clone()),
                Transform::from_translation(at + Vec3::Y * 0.11),
                NotShadowCaster,
            ));
        }
    }
}

/// Monuments and churches without floodlights of their own get two.
fn floodlights(mut commands: Commands, lamps: Res<Lamps>, town: Res<Town>, choices: Res<Choices>) {
    if choices.0.quality == Quality::Low {
        return;
    }
    let lit = |at: Vec3| {
        lamps.0.iter().any(|lamp| {
            matches!(lamp.beam, Beam::Cone { .. }) && lamp.at.distance_squared(at) < 35.0 * 35.0
        })
    };
    let world = &town.0;
    for place in world
        .places()
        .iter()
        .filter(|place| matches!(place.kind, PlaceKind::Monument | PlaceKind::Church))
    {
        let ground = |at: Vec2| world.walkable().terrain().height_at(at);
        let middle = to_world(place.at, ground(place.at));
        let way = place.at - place.seen_from;
        if lit(middle) || way.length() < 3.0 {
            continue;
        }
        let across = Vec2::new(-way.y, way.x).normalize_or(Vec2::X);
        for side in [-0.35, 0.35] {
            let from = place.seen_from + way * 0.25 + across * way.length() * side;
            let from = to_world(from, ground(from) + 0.4);
            let axis = (middle + Vec3::Y * 6.0 - from).normalize_or(Vec3::Y);
            let reach = way.length() * 1.7 + 12.0;
            let colour = Color::srgb(1.0, 0.83, 0.64);
            commands.spawn(floodlight(
                from,
                axis,
                0.8,
                colour,
                34.0 * reach * reach,
                reach,
            ));
        }
    }
}

fn floodlight(
    at: Vec3,
    axis: Vec3,
    half: f32,
    colour: Color,
    power: f32,
    reach: f32,
) -> impl Bundle {
    let half = half.clamp(0.1, 1.4);
    (
        NightLight(power),
        SpotLight {
            color: colour,
            intensity: 0.0,
            range: reach,
            radius: 0.1,
            inner_angle: half * 0.35,
            outer_angle: half,
            ..default()
        },
        Transform::from_translation(at).looking_to(
            axis,
            if axis.y.abs() > 0.95 {
                Vec3::X
            } else {
                Vec3::Y
            },
        ),
        Visibility::Hidden,
    )
}

fn hold_torch(
    mut commands: Commands,
    camera: Single<Entity, With<scene::Camera>>,
    choices: Res<Choices>,
    torch: Res<Torch>,
) {
    commands.entity(*camera).with_child((
        TorchBeam,
        SpotLight {
            color: Color::srgb(0.93, 0.96, 1.0),
            intensity: 90_000.0,
            range: 45.0,
            radius: 0.03,
            inner_angle: 0.10,
            outer_angle: 0.34,
            shadow_maps_enabled: choices.0.quality != Quality::Low,
            ..default()
        },
        // Ahead of the gun, or it would shade half of the beam.
        Transform::from_xyz(0.12, -0.1, -0.28),
        lit_if(torch.0),
    ));
}

fn switch_torch(torch: Res<Torch>, mut beams: Query<&mut Visibility, With<TorchBeam>>) {
    for mut beam in &mut beams {
        *beam = lit_if(torch.0);
    }
}

fn lit_if(on: bool) -> Visibility {
    if on {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// Lights near by are on; they fade away with the distance, and by day.
fn tend_lamps(
    choices: Res<Choices>,
    camera: Single<&Transform, With<scene::Camera>>,
    mut lamps: Query<(
        &NightLight,
        &Transform,
        &mut Visibility,
        Option<&mut PointLight>,
        Option<&mut SpotLight>,
        Option<&HangsOn>,
    )>,
    session: Option<Res<Session>>,
    mut turn: Local<u32>,
) {
    let things = session.as_ref().map(|session| session.0.world().things());
    // A fifteenth of a second is soon enough for a lamp far away.
    *turn += 1;
    if *turn % 4 != 1 && !choices.is_changed() {
        return;
    }
    for (NightLight(power), place, mut visibility, point, spot, on) in &mut lamps {
        let far = place.translation.distance(camera.translation);
        let part = ((LAMPS_WITHIN - far) / 30.0).clamp(0.0, 1.0);
        // One that has fallen with its pole is dark.
        let lit = on.is_none_or(|on| things.is_none_or(|things| things.is_lit(on.thing)));
        let part = if lit && choices.0.hour == Hour::Night {
            part
        } else {
            0.0
        };
        visibility.set_if_neq(if part > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let strength = power * part;
        if let Some(mut light) = point
            && light.intensity != strength
        {
            light.intensity = strength;
        }
        if let Some(mut light) = spot
            && light.intensity != strength
        {
            light.intensity = strength;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the card reads back from the packed numbers.
    fn unpacked(bits: u32) -> Vec3 {
        let scale = ((bits >> 27) as f32 - 24.0).exp2();
        let part = |shift: u32| (bits >> shift & 511) as f32 * scale;
        Vec3::new(part(0), part(9), part(18))
    }

    #[test]
    fn dark_and_bright_light_survive_the_packing() {
        for light in [
            Vec3::new(0.005, 0.009, 0.026),
            Vec3::new(3.8, 3.5, 3.1),
            Vec3::ONE,
            Vec3::ZERO,
        ] {
            let back = unpacked(packed(light));
            let slack = light.max_element() * 0.004 + 1e-6;
            assert!(
                (back - light).abs().max_element() <= slack,
                "{light} became {back}"
            );
        }
    }

    #[test]
    fn the_moon_is_the_brightest_thing_and_the_faces_meet() {
        let moon = sky(towards_moon()).max_element();
        assert!(moon > 1.0 && sky(Vec3::NEG_X).max_element() < 0.2, "{moon}");
        // The right edge of a face is the left edge of the next.
        assert!(direction(4, 1.0, 0.3).distance(direction(0, -1.0, 0.3)) < 1e-5);
        assert!(direction(2, 0.2, 1.0).distance(direction(4, 0.2, -1.0)) < 1e-5);
        assert!(direction(2, 0.0, 0.0).distance(Vec3::Y) < 1e-6);
    }
}
