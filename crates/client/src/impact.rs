//! What a shot leaves: a flash and a trail, a mark that depends on the
//! matter, chips and dust.
//!
//! Everything is made here from numbers and reused: marks beyond a number
//! replace the oldest, chips and dust go by themselves.

use core::f32::consts::{PI, TAU};
use std::collections::VecDeque;

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use game_app::domain::event::PLAYER;
use game_app::domain::math::{to_plan, to_world};
use game_app::domain::matter::{Break, Matter};
use game_app::domain::rng::DetRng;
use game_app::domain::solid::Hit;
use game_app::session::{Event, Struck, ThingEvent};

use crate::config::{Choices, Hour};
use crate::flow::{Happened, Screen, Session, Step};
use crate::gun::{Muzzle, SMALL};
use crate::people::Muzzles;
use crate::street::{Onstage, PieceOf};

/// How far from the wall a hole is drawn: over the dirt of the city too.
const HOLE_OUT: f32 = 0.0125;
/// Marks that stay on the city, at most.
const MOST_MARKS: usize = 400;
/// Pixels a side of a mark.
const MARK_PIXELS: u32 = 96;
/// Different marks for each way of breaking.
const KINDS: usize = 3;
/// How fast the trail of a shot is seen to go, in m/s.
const TRAIL_SPEED: f32 = 420.0;
const TRAIL_LENGTH: f32 = 5.0;
/// A tyre that slides more than this smokes, a puff every so many seconds.
const SMOKES_FROM: f32 = 0.3;
const PUFFS_EVERY: f32 = 0.035;
/// How long the flash lasts, in seconds.
const FLASH: f32 = 0.045;

/// A piece of what was hit, flying.
#[derive(Component, Debug)]
struct Chip {
    speed: Vec3,
    spin: Vec3,
    left: f32,
    /// Where it lies down instead of falling for ever, in metres above the sea.
    floor: f32,
}

/// A puff of dust, or the smoke of the muzzle.
#[derive(Component, Debug)]
struct Puff {
    age: f32,
    life: f32,
    speed: Vec3,
    size: (f32, f32),
    opacity: f32,
}

/// The light along the way of a shot.
#[derive(Component, Debug)]
struct Trail {
    from: Vec3,
    towards: Vec3,
    gone: f32,
    length: f32,
}

/// The flash at the muzzle.
#[derive(Component, Debug)]
struct Flash(f32);

/// Meshes and materials used again and again.
#[derive(Resource, Debug)]
struct Stock {
    quad: Handle<Mesh>,
    chip: Handle<Mesh>,
    trail: Handle<Mesh>,
    soft: Handle<Image>,
    glow: Handle<StandardMaterial>,
    fire: Handle<StandardMaterial>,
    /// By matter, then by kind.
    marks: Vec<[Handle<StandardMaterial>; KINDS]>,
    /// By matter.
    chips: Vec<Handle<StandardMaterial>>,
}

/// The marks on the city, from the oldest.
#[derive(Resource, Debug, Default)]
struct Marks(VecDeque<Entity>);

/// Chance for what is only seen.
#[derive(Resource, Debug)]
struct Chance(DetRng);

/// See the [module docs](self).
#[derive(Debug)]
pub struct ImpactPlugin;

impl Plugin for ImpactPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Marks>()
            .insert_resource(Chance(DetRng::new(0x1DEA)))
            .add_systems(OnExit(Screen::Loading), stock_up)
            .add_systems(
                Update,
                (struck, knocked, smoke, fly, drift, run, fade)
                    .chain()
                    .in_set(Step::Effects)
                    .run_if(in_state(Screen::Playing)),
            );
    }
}

/// The colour of what is under the skin of a matter: chips and dust.
fn inside(matter: Matter) -> Color {
    match matter {
        Matter::Plaster => Color::srgb(0.8, 0.75, 0.66),
        Matter::Brick | Matter::Terracotta => Color::srgb(0.62, 0.33, 0.22),
        Matter::Marble => Color::srgb(0.92, 0.91, 0.88),
        Matter::Stone | Matter::Paving | Matter::Other => Color::srgb(0.7, 0.67, 0.61),
        Matter::Glass => Color::srgb(0.85, 0.92, 0.94),
        Matter::Wood => Color::srgb(0.66, 0.48, 0.3),
        Matter::Iron | Matter::Bronze => Color::srgb(0.6, 0.58, 0.55),
        Matter::Asphalt => Color::srgb(0.24, 0.24, 0.24),
        Matter::Gravel => Color::srgb(0.52, 0.49, 0.45),
        Matter::Earth => Color::srgb(0.32, 0.24, 0.16),
        Matter::Water => Color::srgb(0.75, 0.83, 0.88),
        Matter::Foliage => Color::srgb(0.25, 0.4, 0.14),
    }
}

/// How wide a mark is, in metres.
fn width(breaks: Break) -> f32 {
    match breaks {
        Break::Crumbles => 0.2,
        Break::Chips => 0.15,
        Break::Shatters => 0.34,
        Break::Splinters => 0.12,
        Break::Dents => 0.07,
        Break::Scatters => 0.17,
        Break::Yields => 0.0,
    }
}

/// Paints a mark: a hole in the middle, and around it what the matter does.
/// White is multiplied by the colour of the inside.
fn paint_mark(breaks: Break, seed: u64) -> Image {
    let mut rng = DetRng::new(seed);
    // An uneven edge: a few waves around the turn.
    let waves: [(f32, f32, f32); 5] = core::array::from_fn(|wave| {
        let often = (wave * 2 + 2) as f32;
        (
            often,
            rng.unit() * TAU,
            rng.between(0.3, 1.0) / (wave + 1) as f32,
        )
    });
    let cracks: Vec<f32> = (0..9).map(|_| rng.unit() * TAU).collect();
    let size = MARK_PIXELS;
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let at = (Vec2::new(x as f32, y as f32) + 0.5) / size as f32 * 2.0 - 1.0;
            let (from_middle, turn) = (at.length(), at.y.atan2(at.x));
            let edge: f32 = waves
                .iter()
                .map(|(often, start, tall)| (turn * often + start).sin() * tall)
                .sum::<f32>()
                * 0.12;
            let grain = rng.between(-1.0, 1.0);
            let soft = |edge: f32, width: f32| ((edge - from_middle) / width).clamp(0.0, 1.0);
            let hole_size = match breaks {
                Break::Crumbles => 0.13,
                Break::Shatters => 0.07,
                Break::Dents => 0.36,
                Break::Splinters => 0.24,
                _ => 0.17,
            };
            let hole = soft(hole_size * (1.0 + edge), 0.07);
            let (light, opacity) = match breaks {
                Break::Shatters => {
                    let crack = cracks
                        .iter()
                        .map(|crack| {
                            let gap = (turn - crack + PI).rem_euclid(TAU) - PI;
                            1.0 - (gap.abs() * from_middle * 34.0).min(1.0)
                        })
                        .fold(0.0, f32::max);
                    let ring = 1.0 - ((from_middle - 0.34 - edge * 0.5).abs() * 30.0).min(1.0);
                    let seen = crack.max(ring * 0.7) * soft(0.95 + edge, 0.5);
                    (1.0, seen.max(soft(0.2, 0.1) * 0.8))
                }
                Break::Dents => {
                    // Bare metal around the hole.
                    let bare = soft(0.72 * (1.0 + edge * 0.6), 0.12);
                    (1.1 + grain * 0.05, bare)
                }
                Break::Splinters => {
                    // Longer along the grain of the wood.
                    let stretched = Vec2::new(at.x * 1.9, at.y * 0.9).length();
                    let torn = ((0.72 * (1.0 + edge * 2.2) - stretched) / 0.1).clamp(0.0, 1.0);
                    (0.95 + grain * 0.12, torn)
                }
                Break::Scatters => {
                    let torn = soft(0.62 * (1.0 + edge * 1.6), 0.4);
                    (0.62 + grain * 0.2, torn * 0.9)
                }
                Break::Crumbles | Break::Chips | Break::Yields => {
                    // A bowl: lit on one side, in shade on the other.
                    let bowl = soft(0.7 * (1.0 + edge * 1.8), 0.06);
                    let slope = (from_middle * 1.5).min(1.0) * at.y;
                    (0.84 + slope * 0.3 + grain * 0.09, bowl)
                }
            };
            let light = light * (1.0 - hole * 0.93);
            let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0) as u8;
            pixels.extend([
                byte(light),
                byte(light),
                byte(light),
                byte(opacity.max(hole)),
            ]);
        }
    }
    picture(size, pixels)
}

/// A soft round spot.
fn paint_soft() -> Image {
    let size = 64;
    let mut pixels = Vec::new();
    for y in 0..size {
        for x in 0..size {
            let at = (Vec2::new(x as f32, y as f32) + 0.5) / size as f32 * 2.0 - 1.0;
            let part = (1.0 - at.length()).clamp(0.0, 1.0);
            pixels.extend([
                255,
                255,
                255,
                (part * part * (3.0 - 2.0 * part) * 255.0) as u8,
            ]);
        }
    }
    picture(size, pixels)
}

fn picture(size: u32, pixels: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn stock_up(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let soft = images.add(paint_soft());
    let bright = |colour: LinearRgba, picture: Option<Handle<Image>>| StandardMaterial {
        base_color: Color::linear_rgba(colour.red, colour.green, colour.blue, 1.0),
        base_color_texture: picture,
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        ..default()
    };
    let glow = materials.add(bright(LinearRgba::rgb(6.0, 3.6, 1.6), None));
    let fire = materials.add(bright(LinearRgba::rgb(5.0, 2.9, 1.1), Some(soft.clone())));
    let mut marks = Vec::new();
    let mut chips = Vec::new();
    for matter in Matter::ALL {
        let breaks = matter.breaks();
        marks.push(core::array::from_fn(|kind| {
            let seed = (*matter as u64) << 8 | kind as u64;
            materials.add(StandardMaterial {
                base_color: inside(*matter),
                base_color_texture: Some(images.add(paint_mark(breaks, seed))),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: if breaks == Break::Dents { 0.45 } else { 0.95 },
                metallic: if breaks == Break::Dents { 0.7 } else { 0.0 },
                // Drawn over the wall it lies on.
                depth_bias: 40.0,
                ..default()
            })
        }));
        chips.push(materials.add(StandardMaterial {
            base_color: inside(*matter),
            perceptual_roughness: 0.95,
            ..default()
        }));
    }
    commands.insert_resource(Stock {
        quad: meshes.add(Rectangle::from_length(1.0)),
        chip: meshes.add(Tetrahedron::default()),
        trail: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        soft,
        glow,
        fire,
        marks,
        chips,
    });
}

/// Every shot of the last steps leaves what it leaves.
fn struck(
    mut commands: Commands,
    (stock, choices): (Res<Stock>, Res<Choices>),
    muzzle: Res<Muzzle>,
    muzzles: Muzzles,
    session: Res<Session>,
    mut chance: ResMut<Chance>,
    mut marks: ResMut<Marks>,
    mut happened: MessageReader<Happened>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    camera: Single<&Transform, With<crate::scene::Camera>>,
    street: Street,
) {
    let rng = &mut chance.0;
    for Happened(event) in happened.read() {
        let Event::Shot { who, ray, end } = event else {
            continue;
        };
        let gun = session.0.fighters().get(*who).map(|one| one.arms().held());
        // From the gun as it is drawn, in one's hands or in the others'.
        let muzzle = if *who == PLAYER {
            muzzle.0
        } else {
            gun.and_then(|gun| muzzles.of(*who, gun))
                .unwrap_or_else(|| ray.at(0.6))
        };
        let reached = match end {
            Some(Struck::City(hit)) => hit.point,
            Some(Struck::Target(at) | Struck::Fighter { at, .. }) => *at,
            None => ray.at(300.0),
        };
        let mine = *who == PLAYER;
        flash_up(
            &mut commands,
            &stock,
            (muzzle, ray.towards(), mine),
            &camera,
            choices.0.hour,
            rng,
        );
        let way = reached - muzzle;
        if way.length() > TRAIL_LENGTH {
            commands.spawn((
                Trail {
                    from: muzzle,
                    towards: way.normalize_or(Vec3::Z),
                    gone: 2.0,
                    length: way.length(),
                },
                Mesh3d(stock.trail.clone()),
                MeshMaterial3d(stock.glow.clone()),
                Transform::from_scale(Vec3::ZERO),
                NotShadowCaster,
            ));
        }
        match end {
            Some(Struck::City(hit)) => {
                mark(&mut commands, &stock, &mut marks, hit, street.of(hit), rng);
                burst(&mut commands, &stock, &mut materials, hit, rng);
            }
            Some(Struck::Target(at)) => {
                let steel = Hit {
                    distance: 0.0,
                    point: *at,
                    normal: -ray.towards(),
                    matter: Matter::Iron,
                    of: None,
                };
                burst(&mut commands, &stock, &mut materials, &steel, rng);
            }
            Some(Struck::Fighter { at, .. }) => {
                // Dust from the cloth, nothing else.
                let cloth = Hit {
                    distance: 0.0,
                    point: *at,
                    normal: -ray.towards(),
                    matter: Matter::Earth,
                    of: None,
                };
                burst(&mut commands, &stock, &mut materials, &cloth, rng);
            }
            None => {}
        }
    }
}

/// The things of the street as they are drawn: for what hangs from them.
#[derive(bevy::ecs::system::SystemParam, Debug)]
struct Street<'w, 's> {
    stage: Res<'w, Onstage>,
    pieces: Query<'w, 's, &'static Transform, (With<PieceOf>, Without<crate::scene::Camera>)>,
}

impl Street<'_, '_> {
    /// The piece a shot has hit, and where it is drawn.
    fn of(&self, hit: &Hit) -> Option<(Entity, Transform)> {
        let of = hit.of?;
        let entity = self.stage.of(of.thing, of.piece)?;
        Some((entity, *self.pieces.get(entity).ok()?))
    }
}

/// What is seen of the blows the things of the street take.
fn knocked(
    mut commands: Commands,
    stock: Res<Stock>,
    session: Res<Session>,
    street: Street,
    mut chance: ResMut<Chance>,
    mut marks: ResMut<Marks>,
    mut happened: MessageReader<Happened>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let rng = &mut chance.0;
    let (commands, materials) = (&mut commands, &mut *materials);
    for Happened(event) in happened.read() {
        let Event::Thing(event) = event else { continue };
        let mut puff = |at: Vec3, matter: Matter, rng: &mut DetRng| {
            burst(commands, &stock, materials, &blow(at, matter), rng);
        };
        match event {
            ThingEvent::Pierced(hit) => {
                mark(commands, &stock, &mut marks, hit, street.of(hit), rng);
                burst(commands, &stock, materials, hit, rng);
            }
            ThingEvent::Shattered {
                at, matter, size, ..
            } => {
                puff(*at, *matter, rng);
                let ground = session.0.world().top_support(to_plan(*at)).height();
                shatter(commands, &stock, (*at, *matter, *size, ground), rng);
            }
            ThingEvent::Torn { at, .. } => {
                puff(*at, Matter::Stone, rng);
                puff(*at, Matter::Iron, rng);
            }
            ThingEvent::Bent { at, matter, .. } => puff(*at, *matter, rng),
            ThingEvent::Knocked {
                at, matter, hard, ..
            } if *hard > 5.0 => puff(*at, *matter, rng),
            ThingEvent::Knocked { .. } | ThingEvent::Back { .. } => {}
        }
    }
}

fn flash_up(
    commands: &mut Commands,
    stock: &Stock,
    (muzzle, towards, mine): (Vec3, Vec3, bool),
    camera: &Transform,
    hour: Hour,
    rng: &mut DetRng,
) {
    let turn = Quat::from_rotation_z(rng.unit() * TAU);
    // As the eyes see it: used to the dark, or to the sun.
    let intensity = match hour {
        Hour::Night => 14_000.0,
        Hour::Day => 160_000.0,
    };
    // The light is ahead of the gun, which is drawn small and close: at the
    // muzzle it would burn the sight.
    commands.spawn((
        Flash(FLASH),
        PointLight {
            color: Color::srgb(1.0, 0.72, 0.4),
            intensity,
            range: 16.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(muzzle + towards * if mine { 0.9 } else { 0.3 }),
    ));
    commands.spawn((
        Flash(FLASH),
        Mesh3d(stock.quad.clone()),
        MeshMaterial3d(stock.fire.clone()),
        Transform::from_translation(muzzle)
            .with_rotation(camera.rotation * turn)
            .with_scale(Vec3::splat(
                rng.between(0.10, 0.16) * if mine { SMALL } else { 1.7 },
            )),
        NotShadowCaster,
    ));
}

/// A blow against something, as a shot would be that came from above.
fn blow(at: Vec3, matter: Matter) -> Hit {
    Hit {
        distance: 0.0,
        point: at,
        normal: Vec3::Y,
        matter,
        of: None,
    }
}

/// Something goes to pieces: shards as large as they should be, that fall and
/// lie about for a while.
fn shatter(
    commands: &mut Commands,
    stock: &Stock,
    (at, matter, size, ground): (Vec3, Matter, f32, f32),
    rng: &mut DetRng,
) {
    let Some(look) = stock.chips.get(matter as usize) else {
        return;
    };
    let count = (14.0 + size * 30.0) as u32;
    for _ in 0..count {
        let mut off = |far: f32| rng.between(-far, far);
        let from = Vec3::new(off(size * 0.4), off(size * 0.4), off(size * 0.4));
        let speed = Vec3::new(off(2.2), off(1.3) + 1.4, off(2.2)) + from * 2.0;
        // Glass breaks in blades, earthenware in flat pieces.
        let thin = if matter == Matter::Glass { 0.1 } else { 0.28 };
        let side = rng.between(0.012, 0.05) * (0.7 + size * 0.6);
        let shape = Vec3::new(side, side * thin, side * rng.between(0.5, 1.3));
        commands.spawn((
            DespawnOnExit(Screen::Playing),
            Chip {
                speed,
                spin: from.normalize_or(Vec3::X) * rng.between(4.0, 15.0),
                left: rng.between(7.0, 14.0),
                floor: ground + shape.y * 0.5,
            },
            Mesh3d(stock.chip.clone()),
            MeshMaterial3d(look.clone()),
            Transform::from_translation((at + from).max(Vec3::new(
                f32::NEG_INFINITY,
                ground + 0.02,
                f32::NEG_INFINITY,
            )))
            .with_rotation(Quat::from_rotation_y(rng.unit() * TAU))
            .with_scale(shape),
            NotShadowCaster,
        ));
    }
}

/// A mark where a shot has hit; on a thing of the street it hangs from it.
fn mark(
    commands: &mut Commands,
    stock: &Stock,
    marks: &mut Marks,
    hit: &Hit,
    hung: Option<(Entity, Transform)>,
    rng: &mut DetRng,
) {
    let breaks = hit.matter.breaks();
    let Some(look) = stock.marks.get(hit.matter as usize) else {
        return;
    };
    if breaks == Break::Yields {
        return;
    }
    let kind = rng.below(KINDS).unwrap_or(0);
    // Upright on walls, so that the light of the bowl is right; any way
    // around on the ground.
    let up = if hit.normal.y.abs() > 0.9 {
        Vec3::NEG_Z
    } else {
        Vec3::Y
    };
    let lean = if breaks == Break::Splinters { 0.1 } else { 0.5 };
    let turn = if hit.normal.y.abs() > 0.9 {
        rng.unit() * TAU
    } else {
        rng.between(-lean, lean)
    };
    let mark = commands
        .spawn((
            Mesh3d(stock.quad.clone()),
            MeshMaterial3d(look[kind].clone()),
            // A quad looks to +Z: its back goes to the wall.
            Transform::from_translation(hit.point + hit.normal * HOLE_OUT)
                .looking_to(-hit.normal, up)
                .with_scale(Vec3::splat(width(breaks) * rng.between(0.8, 1.25))),
            NotShadowCaster,
        ))
        .id();
    commands
        .entity(mark)
        .entry::<Transform>()
        .and_modify(move |mut place| {
            place.rotate_local_z(turn);
        });
    if let Some((thing, place)) = hung {
        let back = place.rotation.inverse();
        commands
            .entity(mark)
            .entry::<Transform>()
            .and_modify(move |mut mark| {
                mark.translation = back * (mark.translation - place.translation);
                mark.rotation = back * mark.rotation;
            });
        commands.entity(thing).add_child(mark);
    }
    marks.0.push_back(mark);
    if marks.0.len() > MOST_MARKS
        && let Some(oldest) = marks.0.pop_front()
    {
        commands.entity(oldest).despawn();
    }
}

fn burst(
    commands: &mut Commands,
    stock: &Stock,
    materials: &mut Assets<StandardMaterial>,
    hit: &Hit,
    rng: &mut DetRng,
) {
    let breaks = hit.matter.breaks();
    let mut anywhere = |spread: f32| {
        Vec3::new(
            rng.between(-spread, spread),
            rng.between(-spread, spread),
            rng.between(-spread, spread),
        )
    };
    let (count, size, sparks) = match breaks {
        Break::Crumbles => (7, 0.011, false),
        Break::Chips => (9, 0.013, false),
        Break::Shatters => (12, 0.011, false),
        Break::Splinters => (8, 0.012, false),
        Break::Dents => (9, 0.006, true),
        Break::Scatters => (9, 0.012, false),
        Break::Yields => (0, 0.0, false),
    };
    let look = if sparks {
        Some(&stock.glow)
    } else {
        stock.chips.get(hit.matter as usize)
    };
    for _ in 0..count {
        let Some(look) = look else { break };
        let scatter = anywhere(1.0);
        let speed = (hit.normal * 1.6 + scatter * 1.5) * if sparks { 2.4 } else { 1.2 };
        let shape = anywhere(0.5) + 1.0;
        commands.spawn((
            Chip {
                speed,
                spin: scatter * 14.0,
                left: 0.45 + shape.x * 0.3,
                floor: f32::NEG_INFINITY,
            },
            Mesh3d(stock.chip.clone()),
            MeshMaterial3d(look.clone()),
            Transform::from_translation(hit.point + hit.normal * 0.02)
                .with_rotation(Quat::from_scaled_axis(scatter * 3.0))
                .with_scale(shape * size),
            NotShadowCaster,
        ));
    }
    // Dust is what one sees from afar.
    let thickness = match breaks {
        Break::Crumbles => 0.75,
        Break::Chips => 0.55,
        Break::Scatters | Break::Yields => 0.5,
        Break::Splinters => 0.3,
        Break::Shatters | Break::Dents => 0.18,
    };
    for puff in 0..3 {
        let speed = hit.normal * (0.55 + 0.45 * puff as f32) + anywhere(0.25);
        let large = 0.32 + 0.1 * puff as f32;
        commands.spawn((
            Puff {
                age: 0.0,
                life: 0.55 + 0.25 * puff as f32,
                speed,
                size: (0.06, large),
                opacity: thickness,
            },
            Mesh3d(stock.quad.clone()),
            // Each puff fades on its own: a material of its own.
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: inside(hit.matter).with_alpha(thickness),
                base_color_texture: Some(stock.soft.clone()),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                diffuse_transmission: 0.5,
                cull_mode: None,
                ..default()
            })),
            Transform::from_translation(hit.point + hit.normal * 0.06),
            NotShadowCaster,
        ));
    }
}

/// The tyres of the car, when they slide or spin: on what is hard, smoke; on
/// the rest, the dust of what it is.
fn smoke(
    session: Res<Session>,
    time: Res<Time>,
    stock: Res<Stock>,
    mut since: Local<f32>,
    mut chance: ResMut<Chance>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let Some(drive) = session.0.drive() else {
        return;
    };
    *since += time.delta_secs();
    if *since < PUFFS_EVERY {
        return;
    }
    *since = 0.0;
    let car = drive.car();
    for (index, wheel) in car.wheels().iter().enumerate() {
        let Some(matter) = wheel.matter() else {
            continue;
        };
        let slips = wheel.slips();
        if slips < SMOKES_FROM || matter == Matter::Water {
            continue;
        }
        let soft = matches!(matter, Matter::Earth | Matter::Gravel | Matter::Foliage);
        let colour = if soft {
            inside(matter)
        } else {
            Color::srgb(0.82, 0.82, 0.84)
        };
        let rng = &mut chance.0;
        let away = Vec3::new(
            rng.between(-0.7, 0.7),
            rng.between(0.5, 1.1),
            rng.between(-0.7, 0.7),
        );
        let opacity = 0.62 * slips;
        commands.spawn((
            DespawnOnExit(Screen::Playing),
            Puff {
                age: 0.0,
                life: 1.1 + 0.9 * slips,
                speed: away,
                size: (0.35, 1.9 + slips),
                opacity,
            },
            Mesh3d(stock.quad.clone()),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: colour.with_alpha(opacity),
                base_color_texture: Some(stock.soft.clone()),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                diffuse_transmission: 0.5,
                cull_mode: None,
                ..default()
            })),
            Transform::from_translation(to_world(car.wheel_at(index), car.height() + 0.15)),
            NotShadowCaster,
        ));
    }
}

fn fly(
    mut commands: Commands,
    time: Res<Time>,
    mut chips: Query<(Entity, &mut Chip, &mut Transform)>,
) {
    let seconds = time.delta_secs();
    for (entity, mut chip, mut place) in &mut chips {
        chip.left -= seconds;
        if chip.left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        chip.speed.y -= 9.8 * seconds;
        place.translation += chip.speed * seconds;
        if place.translation.y < chip.floor {
            place.translation.y = chip.floor;
            (chip.speed, chip.spin) = (Vec3::ZERO, Vec3::ZERO);
            continue;
        }
        place.rotate(Quat::from_scaled_axis(chip.spin * seconds));
    }
}

fn drift(
    mut commands: Commands,
    time: Res<Time>,
    camera: Single<&Transform, (With<crate::scene::Camera>, Without<Puff>)>,
    mut puffs: Query<(
        Entity,
        &mut Puff,
        &mut Transform,
        &MeshMaterial3d<StandardMaterial>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let seconds = time.delta_secs();
    for (entity, mut puff, mut place, look) in &mut puffs {
        puff.age += seconds;
        let part = puff.age / puff.life;
        if part >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        puff.speed *= 1.0 - (4.0 * seconds).min(1.0);
        place.translation += puff.speed * seconds;
        place.rotation = camera.rotation;
        let grown = 1.0 - (1.0 - part) * (1.0 - part);
        place.scale = Vec3::splat(puff.size.0 + (puff.size.1 - puff.size.0) * grown);
        if let Some(mut look) = materials.get_mut(&look.0) {
            look.base_color
                .set_alpha(puff.opacity * (1.0 - part) * (1.0 - part));
        }
    }
}

fn run(
    mut commands: Commands,
    time: Res<Time>,
    camera: Single<&Transform, (With<crate::scene::Camera>, Without<Trail>)>,
    mut trails: Query<(Entity, &mut Trail, &mut Transform)>,
) {
    for (entity, mut trail, mut place) in &mut trails {
        if trail.gone >= trail.length {
            commands.entity(entity).despawn();
            continue;
        }
        let end = (trail.gone + TRAIL_LENGTH).min(trail.length);
        let (tail, head) = (
            trail.from + trail.towards * trail.gone,
            trail.from + trail.towards * end,
        );
        let middle = tail.midpoint(head);
        // As thin as a hair, but never thinner than what the screen shows.
        let thick = (middle.distance(camera.translation) * 0.0011).clamp(0.004, 0.05);
        *place = Transform::from_translation(middle)
            .looking_to(trail.towards, Vec3::Y)
            .with_scale(Vec3::new(thick, thick, tail.distance(head)));
        trail.gone += TRAIL_SPEED * time.delta_secs();
    }
}

fn fade(mut commands: Commands, time: Res<Time>, mut flashes: Query<(Entity, &mut Flash)>) {
    for (entity, mut flash) in &mut flashes {
        flash.0 -= time.delta_secs();
        if flash.0 <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_matter_has_a_mark_of_its_way_of_breaking() {
        for matter in Matter::ALL {
            let breaks = matter.breaks();
            let image = paint_mark(breaks, 3);
            let pixels = image.data.expect("pixels");
            let side = MARK_PIXELS as usize;
            let opacity = |x: usize, y: usize| pixels[(y * side + x) * 4 + 3];
            // Something in the middle, nothing at the corners.
            assert!(opacity(side / 2, side / 2) > 200, "{matter:?}");
            assert!(
                opacity(0, 0) < 10 && opacity(side - 1, 0) < 10,
                "{matter:?}"
            );
            assert!(width(breaks) > 0.0 || breaks == Break::Yields);
        }
    }
}
