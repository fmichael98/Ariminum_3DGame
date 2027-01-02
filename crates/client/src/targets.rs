//! The silhouettes of the range: the same measures the rules use for hits.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use game_app::domain::math::to_world;
use game_app::domain::range::RangeEvent;
use game_app::domain::target::{HEAD, TORSO};
use game_app::session::Event;

use crate::flow::{Happened, Screen, Session, Step};

/// How thick the steel is.
const THICK: f32 = 0.012;
/// How long a target that was hit stays bright, in seconds.
const FLASH: f32 = 0.09;

/// The silhouette of a target, by its place in the range.
#[derive(Component, Debug)]
struct Silhouette(usize);

/// The two ways a silhouette looks.
#[derive(Resource, Debug)]
struct Paints {
    plain: Handle<StandardMaterial>,
    hit: Handle<StandardMaterial>,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct TargetsPlugin;

impl Plugin for TargetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(Screen::Playing), set_up)
            .add_systems(
                Update,
                (swing, flash)
                    .in_set(Step::View)
                    .run_if(in_state(Screen::Playing)),
            );
    }
}

/// The outline of a silhouette, counter-clockwise from the front: a torso
/// with its shoulders cut, a neck, a round head.
fn outline() -> Vec<Vec2> {
    let (half, low, high) = TORSO;
    let (middle, radius) = HEAD;
    let cut = 0.05;
    let mut points = vec![
        Vec2::new(-half, low),
        Vec2::new(half, low),
        Vec2::new(half, high - cut),
        Vec2::new(half - cut, high),
    ];
    // Around the head, from the right of the neck to its left.
    let neck = 0.55_f32;
    let turn = core::f32::consts::TAU - 2.0 * neck;
    points.extend((0..=24).map(|step| {
        let angle = -core::f32::consts::FRAC_PI_2 + neck + turn * step as f32 / 24.0;
        Vec2::new(angle.cos() * radius, middle + angle.sin() * radius)
    }));
    points.extend([Vec2::new(cut - half, high), Vec2::new(-half, high - cut)]);
    points
}

/// The silhouette as a thin plate that looks to −Z.
fn plate() -> Mesh {
    let outline = outline();
    let count = outline.len() as u32;
    // The outline is a star around the base of the neck.
    let hub = Vec2::new(0.0, TORSO.2 - 0.02);
    let (mut positions, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    let mut indices = Vec::new();
    for (side, normal) in [(-THICK / 2.0, -1.0_f32), (THICK / 2.0, 1.0)] {
        let first = positions.len() as u32;
        for point in core::iter::once(&hub).chain(&outline) {
            // Seen from the front, the right of the plan is at −X.
            positions.push([-point.x, point.y, side]);
            normals.push([0.0, 0.0, normal]);
            uvs.push([point.x + 0.5, 1.0 - point.y / 1.8]);
        }
        for at in 0..count {
            let (here, next) = (first + 1 + at, first + 1 + (at + 1) % count);
            indices.extend(if normal < 0.0 {
                [first, here, next]
            } else {
                [first, next, here]
            });
        }
    }
    for at in 0..outline.len() {
        let (a, b) = (outline[at], outline[(at + 1) % outline.len()]);
        let out = (b - a).normalize_or(Vec2::X);
        let first = positions.len() as u32;
        for (point, side) in [(a, -1.0), (b, -1.0), (b, 1.0), (a, 1.0)] {
            positions.push([-point.x, point.y, side * THICK / 2.0]);
            normals.push([-out.y, -out.x, 0.0]);
            uvs.push([0.0, 0.0]);
        }
        indices.extend([first, first + 3, first + 2, first, first + 2, first + 1]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

fn set_up(
    mut commands: Commands,
    session: Res<Session>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let painted = |colour: Color, glow: f32| StandardMaterial {
        base_color: colour,
        perceptual_roughness: 0.55,
        emissive: LinearRgba::rgb(1.0, 0.75, 0.5) * glow,
        ..default()
    };
    let paints = Paints {
        plain: materials.add(painted(Color::srgb(0.88, 0.3, 0.08), 0.0)),
        hit: materials.add(painted(Color::srgb(1.0, 0.9, 0.8), 1.6)),
    };
    let iron = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.165, 0.17),
        metallic: 0.8,
        perceptual_roughness: 0.55,
        ..default()
    });
    let silhouette = meshes.add(plate());
    let leg = meshes.add(Cuboid::new(0.035, TORSO.1 + 0.1, 0.02));
    let foot = meshes.add(Cuboid::new(0.5, 0.035, 0.32));
    let targets = session.0.range().map_or(&[][..], |range| range.targets());
    for (index, target) in targets.iter().enumerate() {
        let post = target.post;
        let look = Quat::from_rotation_y(post.yaw);
        commands
            .spawn((
                Silhouette(index),
                DespawnOnExit(Screen::Playing),
                Transform::from_translation(to_world(post.at, post.base)).with_rotation(look),
                Visibility::default(),
            ))
            .with_children(|hinge| {
                hinge.spawn((
                    Mesh3d(silhouette.clone()),
                    MeshMaterial3d(paints.plain.clone()),
                ));
                for side in [-0.12, 0.12] {
                    hinge.spawn((
                        Mesh3d(leg.clone()),
                        MeshMaterial3d(iron.clone()),
                        Transform::from_xyz(side, f32::midpoint(TORSO.1, 0.1), 0.02),
                    ));
                }
            });
        commands.spawn((
            DespawnOnExit(Screen::Playing),
            Mesh3d(foot.clone()),
            MeshMaterial3d(iron.clone()),
            Transform::from_translation(to_world(post.at, post.base + 0.0175)).with_rotation(look),
        ));
    }
    commands.insert_resource(paints);
}

/// Targets swing on their hinge.
fn swing(session: Res<Session>, mut targets: Query<(&Silhouette, &mut Transform)>) {
    let Some(range) = session.0.range() else {
        return;
    };
    for (Silhouette(index), mut transform) in &mut targets {
        let Some(target) = range.targets().get(*index) else {
            continue;
        };
        transform.translation = to_world(target.post.at, target.post.base + 0.03);
        let down = (1.0 - target.raised()) * core::f32::consts::FRAC_PI_2 * 0.97;
        // Falls backwards, away from who shoots.
        transform.rotation = Quat::from_rotation_y(target.post.yaw) * Quat::from_rotation_x(down);
    }
}

fn flash(
    time: Res<Time>,
    paints: Res<Paints>,
    mut happened: MessageReader<Happened>,
    targets: Query<(&Silhouette, &Children)>,
    mut looks: Query<&mut MeshMaterial3d<StandardMaterial>>,
    mut bright: Local<Vec<(usize, f32)>>,
) {
    let mut paint = |index: usize, look: &Handle<StandardMaterial>| {
        let plate = targets
            .iter()
            .find(|(silhouette, _)| silhouette.0 == index)
            .and_then(|(_, parts)| parts.first());
        if let Some(mut worn) = plate.and_then(|plate| looks.get_mut(*plate).ok()) {
            worn.0 = look.clone();
        }
    };
    bright.retain_mut(|(index, left)| {
        *left -= time.delta_secs();
        if *left <= 0.0 {
            paint(*index, &paints.plain);
        }
        *left > 0.0
    });
    for Happened(event) in happened.read() {
        if let Event::Range(RangeEvent::TargetHit { target, .. }) = event {
            paint(*target, &paints.hit);
            bright.retain(|(index, _)| index != target);
            bright.push((*target, FLASH));
        }
    }
}

#[cfg(test)]
mod tests {
    use game_app::domain::solid::Ray;
    use game_app::domain::target::{Post, SWING, Target};

    use super::*;

    #[test]
    fn what_is_drawn_is_what_is_hit() {
        let post = Post {
            at: Vec2::ZERO,
            base: 0.0,
            yaw: 0.0,
        };
        let mut target = Target::lying(post);
        target.raise();
        (0..SWING.0).for_each(|_| target.step());
        let hub = Vec2::new(0.0, TORSO.2 - 0.02);
        for corner in outline() {
            // Just inside the outline there is a hit; the cut shoulders and
            // the neck are the only liberties, a few centimetres wide.
            let inside = corner.lerp(hub, 0.12);
            let ray = Ray::new(Vec3::new(inside.x, inside.y, -5.0), Vec3::Z).expect("a ray");
            let near_neck = (TORSO.2..1.5).contains(&inside.y);
            assert!(target.met_by(&ray).is_some() || near_neck, "{inside}");
        }
    }
}
