//! The shapes of the guns as they are seen in the hands of others, made here
//! from a few solids; those in one's own hands are read from `assets/armi`,
//! made by `scripts/armi.py` with the same measures. Guns of ours: no real
//! maker and no real model is copied.
//!
//! Metres; the barrel looks to −Z, up is +Y, right is +X. The origin is
//! above the grip.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use game_app::domain::weapon::Gun;

/// What a part is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Finish {
    /// Dark steel.
    Steel,
    /// Worn, brighter steel.
    Bright,
    /// Black polymer.
    Polymer,
    /// Sand coloured polymer.
    Sand,
    /// The lens of the sight.
    Lens,
    /// The red dot.
    Dot,
    /// The painted points of a pistol's sights.
    Point,
}

impl Finish {
    /// Every finish.
    pub const ALL: [Self; 7] = [
        Self::Steel,
        Self::Bright,
        Self::Polymer,
        Self::Sand,
        Self::Lens,
        Self::Dot,
        Self::Point,
    ];

    /// How it looks.
    pub fn material(self) -> StandardMaterial {
        let solid = |colour: Color, metallic: f32, roughness: f32| StandardMaterial {
            base_color: colour,
            metallic,
            perceptual_roughness: roughness,
            ..default()
        };
        match self {
            Self::Steel => solid(Color::srgb(0.23, 0.235, 0.25), 0.85, 0.42),
            Self::Bright => solid(Color::srgb(0.52, 0.52, 0.53), 0.95, 0.3),
            Self::Polymer => solid(Color::srgb(0.115, 0.118, 0.125), 0.0, 0.58),
            Self::Sand => solid(Color::srgb(0.47, 0.4, 0.29), 0.0, 0.66),
            Self::Point => solid(Color::srgb(0.62, 0.95, 0.4), 0.0, 0.5),
            Self::Lens => StandardMaterial {
                base_color: Color::srgba(0.35, 0.55, 0.65, 0.1),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 0.06,
                ..default()
            },
            Self::Dot => StandardMaterial {
                base_color: Color::BLACK,
                // Straight to the screen, whatever the exposure: 1 is white.
                emissive: LinearRgba::rgb(14.0, 0.5, 0.25),
                ..default()
            },
        }
    }
}

/// Triangles being put together, with flat faces.
#[derive(Debug, Default, Clone)]
pub struct Shape {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl Shape {
    /// A flat face with its corners counter-clockwise from outside.
    fn face(&mut self, corners: &[Vec3]) {
        let Some([a, b, c]) = corners.first_chunk::<3>() else {
            return;
        };
        let normal = (*b - *a).cross(*c - *a).normalize_or_zero().to_array();
        let first = self.positions.len() as u32;
        self.positions.extend(corners.iter().map(Vec3::to_array));
        self.normals.extend(corners.iter().map(|_| normal));
        for next in 1..corners.len() as u32 - 1 {
            self.indices.extend([first, first + next, first + next + 1]);
        }
    }

    /// A convex outline in (z, y), given clockwise seen from the right, made
    /// thick along X around `x`, its edges cut by `bevel`.
    pub fn plate(&mut self, outline: &[(f32, f32)], x: f32, half: f32, bevel: f32) {
        let count = outline.len();
        let middle = outline
            .iter()
            .fold(Vec2::ZERO, |sum, (z, y)| sum + Vec2::new(*z, *y))
            / count.max(1) as f32;
        let ring = |side: f32, inset: f32| -> Vec<Vec3> {
            outline
                .iter()
                .map(|(z, y)| {
                    let corner = Vec2::new(*z, *y);
                    let inwards = (middle - corner).normalize_or_zero() * inset * 1.4;
                    Vec3::new(x + side, corner.y + inwards.y, corner.x + inwards.x)
                })
                .collect()
        };
        let rings = [
            ring(half, bevel),
            ring(half - bevel, 0.0),
            ring(bevel - half, 0.0),
            ring(-half, bevel),
        ];
        self.face(&rings[0]);
        let mut back = rings[3].clone();
        back.reverse();
        self.face(&back);
        for pair in rings.windows(2) {
            for at in 0..count {
                let next = (at + 1) % count;
                self.face(&[pair[0][next], pair[0][at], pair[1][at], pair[1][next]]);
            }
        }
    }

    /// A box with its edges cut.
    pub fn block(&mut self, centre: Vec3, size: Vec3, bevel: f32) {
        let (z, y) = (size.z / 2.0, size.y / 2.0);
        // The corners cut in two, so that every edge has its bevel.
        let cut = bevel.min(z).min(y);
        let outline = [
            (z, y - cut),
            (z, cut - y),
            (z - cut, -y),
            (cut - z, -y),
            (-z, cut - y),
            (-z, y - cut),
            (cut - z, y),
            (z - cut, y),
        ]
        .map(|(z, y)| (centre.z + z, centre.y + y));
        self.plate(&outline, centre.x, size.x / 2.0, bevel);
    }

    /// A tube between two points, with its ends closed; round to the eye.
    pub fn tube(&mut self, from: Vec3, to: Vec3, (first, last): (f32, f32), sides: u32) {
        let along = (to - from).normalize_or(Vec3::Z);
        let (across, up) = along.any_orthonormal_pair();
        let around = |centre: Vec3, radius: f32| -> Vec<Vec3> {
            (0..sides)
                .map(|side| {
                    let angle = core::f32::consts::TAU * side as f32 / sides as f32;
                    centre + (across * angle.cos() + up * angle.sin()) * radius
                })
                .collect()
        };
        let (near, far) = (around(from, first), around(to, last));
        self.face(&far);
        let mut back = near.clone();
        back.reverse();
        self.face(&back);
        let start = self.positions.len() as u32;
        for (at, (one, other)) in near.iter().zip(&far).enumerate() {
            let angle = core::f32::consts::TAU * at as f32 / sides as f32;
            let normal = (across * angle.cos() + up * angle.sin()).to_array();
            self.positions.extend([one.to_array(), other.to_array()]);
            self.normals.extend([normal, normal]);
        }
        for side in 0..sides {
            let (here, next) = (start + side * 2, start + (side + 1) % sides * 2);
            self.indices
                .extend([here, next, next + 1, here, next + 1, here + 1]);
        }
    }

    /// A pipe one sees through, along Z.
    fn pipe(&mut self, centre: Vec3, (inner, outer): (f32, f32), length: f32, sides: u32) {
        let at = |angle: f32, radius: f32, z: f32| {
            centre + Vec3::new(angle.cos() * radius, angle.sin() * radius, z)
        };
        let half = length / 2.0;
        for side in 0..sides {
            let turn = |side: u32| core::f32::consts::TAU * side as f32 / sides as f32;
            let (a, b) = (turn(side), turn(side + 1));
            self.face(&[
                at(a, outer, half),
                at(a, outer, -half),
                at(b, outer, -half),
                at(b, outer, half),
            ]);
            self.face(&[
                at(b, inner, half),
                at(b, inner, -half),
                at(a, inner, -half),
                at(a, inner, half),
            ]);
            self.face(&[
                at(a, inner, half),
                at(a, outer, half),
                at(b, outer, half),
                at(b, inner, half),
            ]);
            self.face(&[
                at(b, inner, -half),
                at(b, outer, -half),
                at(a, outer, -half),
                at(a, inner, -half),
            ]);
        }
    }

    /// The finished mesh.
    pub fn mesh(self) -> Mesh {
        let uvs = vec![[0.0_f32; 2]; self.positions.len()];
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// A gun: its parts, the magazine apart (it comes out).
#[derive(Debug)]
pub struct Model {
    /// What stays together.
    pub body: Vec<(Finish, Shape)>,
    /// What comes out when reloading.
    pub magazine: Vec<(Finish, Shape)>,
}

/// Where the things of a gun are.
#[derive(Debug, Clone, Copy)]
pub struct Measure {
    /// How high the line of the sights is.
    pub sight: f32,
    /// Where shots come out.
    pub muzzle: Vec3,
    /// Where it is held at the hip.
    pub hip: Vec3,
    /// How far from the eye it is while aiming.
    pub aimed: f32,
}

/// The shape of a gun.
pub fn model(gun: Gun) -> Model {
    match gun {
        Gun::Corso => corso(),
        Gun::Pigna => pigna(),
    }
}

/// The measures of a gun, those of `scripts/armi.py` too.
pub fn measure(gun: Gun) -> Measure {
    match gun {
        Gun::Corso => Measure {
            sight: CORSO_SIGHT,
            muzzle: v(0.0, 0.03, -0.65),
            hip: v(0.115, -0.135, -0.3),
            aimed: -0.17,
        },
        Gun::Pigna => Measure {
            sight: 0.0445,
            muzzle: v(0.0, 0.021, -0.18),
            hip: v(0.1, -0.115, -0.33),
            aimed: -0.36,
        },
    }
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// What one looks through while aiming with a gun, and the dot in it.
pub fn glass(gun: Gun) -> Vec<(Finish, Shape)> {
    let (mut lens, mut dot) = (Shape::default(), Shape::default());
    match gun {
        Gun::Corso => {
            let on_axis = |z: f32| v(0.0, CORSO_SIGHT, z);
            lens.block(on_axis(-0.0755), v(0.0302, 0.0278, 0.0003), 0.0);
            dot.tube(on_axis(-0.0745), on_axis(-0.0747), (0.00085, 0.00085), 16);
            vec![(Finish::Lens, lens), (Finish::Dot, dot)]
        }
        Gun::Pigna => Vec::new(),
    }
}

/// How high the red dot of the rifle is.
const CORSO_SIGHT: f32 = 0.094;

/// The assault rifle.
#[expect(
    clippy::too_many_lines,
    reason = "a list of parts, read from top to bottom"
)]
fn corso() -> Model {
    let [mut steel, mut bright, mut polymer, mut sand] =
        core::array::from_fn::<_, 4, _>(|_| Shape::default());

    // Receiver: the upper part of steel, the lower of polymer.
    steel.block(v(0.0, 0.034, -0.065), v(0.042, 0.046, 0.27), 0.006);
    polymer.plate(
        &[
            (0.075, 0.014),
            (0.07, -0.016),
            (0.0, -0.03),
            (-0.115, -0.034),
            (-0.12, 0.014),
        ],
        0.0,
        0.019,
        0.004,
    );
    // Ejection port, bolt, charging handle, a few pins.
    bright.block(v(0.0205, 0.036, -0.075), v(0.003, 0.018, 0.066), 0.001);
    steel.block(v(0.0225, 0.0235, -0.075), v(0.004, 0.005, 0.078), 0.0015);
    bright.tube(
        v(0.02, 0.046, -0.015),
        v(0.034, 0.046, -0.015),
        (0.0048, 0.0048),
        10,
    );
    for (y, z) in [(-0.012, 0.045), (-0.018, -0.098), (0.002, -0.03)] {
        bright.tube(v(-0.0205, y, z), v(0.0205, y, z), (0.0034, 0.0034), 10);
    }
    // Magazine well, trigger and its guard.
    polymer.plate(
        &[
            (-0.048, -0.026),
            (-0.05, -0.066),
            (-0.118, -0.072),
            (-0.122, -0.026),
        ],
        0.0,
        0.0175,
        0.003,
    );
    steel.plate(
        &[
            (0.012, -0.026),
            (0.004, -0.052),
            (0.0, -0.052),
            (0.002, -0.026),
        ],
        0.0,
        0.0035,
        0.001,
    );
    steel.block(v(0.0, -0.062, -0.006), v(0.009, 0.0035, 0.086), 0.001);
    // Grip.
    sand.plate(
        &[
            (0.076, -0.018),
            (0.112, -0.118),
            (0.07, -0.128),
            (0.034, -0.028),
        ],
        0.0,
        0.016,
        0.006,
    );
    // Stock: a tube, a cheek, the butt.
    steel.tube(
        v(0.0, 0.028, 0.07),
        v(0.0, 0.028, 0.2),
        (0.0145, 0.0145),
        16,
    );
    sand.plate(
        &[
            (0.27, 0.05),
            (0.272, -0.07),
            (0.235, -0.066),
            (0.13, 0.002),
            (0.125, 0.045),
        ],
        0.0,
        0.017,
        0.005,
    );
    polymer.plate(
        &[
            (0.284, 0.052),
            (0.287, -0.075),
            (0.27, -0.073),
            (0.268, 0.052),
        ],
        0.0,
        0.019,
        0.004,
    );
    // Handguard: eight sides, with slots; barrel and brake.
    sand.tube(
        v(0.0, 0.03, -0.2),
        v(0.0, 0.03, -0.455),
        (0.0275, 0.0255),
        8,
    );
    for slot in 0..5 {
        let z = -0.235 - 0.044 * slot as f32;
        for side in [-1.0, 1.0] {
            polymer.block(v(side * 0.0245, 0.03, z), v(0.004, 0.009, 0.028), 0.001);
        }
    }
    steel.tube(
        v(0.0, 0.03, -0.45),
        v(0.0, 0.03, -0.58),
        (0.0088, 0.0082),
        14,
    );
    steel.block(v(0.0, 0.034, -0.475), v(0.02, 0.026, 0.022), 0.004);
    steel.tube(
        v(0.0, 0.03, -0.57),
        v(0.0, 0.03, -0.64),
        (0.0132, 0.0132),
        14,
    );
    for ring in 0..3 {
        let z = -0.587 - 0.017 * ring as f32;
        polymer.tube(
            v(0.0, 0.03, z),
            v(0.0, 0.03, z - 0.005),
            (0.0136, 0.0136),
            14,
        );
    }
    // The rail along the top.
    steel.block(v(0.0, 0.0585, -0.2), v(0.016, 0.005, 0.5), 0.001);
    for tooth in 0..36 {
        let z = 0.044 - 0.0137 * tooth as f32;
        steel.block(v(0.0, 0.0625, z), v(0.021, 0.005, 0.0075), 0.0012);
    }
    // The sight: a short pipe on a base, seen through.
    let sight = CORSO_SIGHT;
    polymer.block(v(0.0, 0.0725, -0.055), v(0.026, 0.016, 0.05), 0.003);
    polymer.pipe(v(0.0, sight, -0.055), (0.0205, 0.0245), 0.056, 28);
    polymer.tube(
        v(0.02, sight, -0.055),
        v(0.034, sight, -0.055),
        (0.008, 0.007),
        14,
    );
    // A lamp on the side.
    polymer.tube(
        v(-0.033, 0.034, -0.36),
        v(-0.033, 0.034, -0.44),
        (0.0105, 0.0125),
        14,
    );
    steel.block(v(-0.027, 0.034, -0.385), v(0.01, 0.016, 0.03), 0.002);

    let mut inside = Shape::default();
    // The magazine curves forwards.
    let joints = [
        (-0.053, -0.113, -0.04),
        (-0.054, -0.114, -0.105),
        (-0.066, -0.126, -0.165),
        (-0.088, -0.146, -0.218),
    ];
    for pair in joints.windows(2) {
        let [(back, front, high), (low_back, low_front, low)] = [pair[0], pair[1]];
        inside.plate(
            &[
                (back, high),
                (low_back, low),
                (low_front, low - 0.004),
                (front, high),
            ],
            0.0,
            0.0135,
            0.003,
        );
    }
    inside.plate(
        &[
            (-0.084, -0.215),
            (-0.088, -0.229),
            (-0.15, -0.235),
            (-0.15, -0.219),
        ],
        0.0,
        0.0155,
        0.002,
    );
    Model {
        body: vec![
            (Finish::Steel, steel),
            (Finish::Bright, bright),
            (Finish::Polymer, polymer),
            (Finish::Sand, sand),
        ],
        magazine: vec![(Finish::Polymer, inside)],
    }
}

/// The pistol.
fn pigna() -> Model {
    let [mut steel, mut bright, mut polymer, mut point] =
        core::array::from_fn::<_, 4, _>(|_| Shape::default());
    // Slide with its serrations, barrel, frame.
    steel.block(v(0.0, 0.022, -0.068), v(0.027, 0.031, 0.196), 0.005);
    for cut in 0..6 {
        let z = 0.018 - 0.0062 * cut as f32;
        for side in [-1.0, 1.0] {
            polymer.block(v(side * 0.0134, 0.022, z), v(0.0014, 0.022, 0.0026), 0.0004);
        }
    }
    bright.block(v(0.0125, 0.029, -0.06), v(0.003, 0.013, 0.036), 0.001);
    bright.tube(
        v(0.0, 0.021, -0.16),
        v(0.0, 0.021, -0.172),
        (0.0072, 0.0072),
        16,
    );
    polymer.plate(
        &[
            (0.03, 0.007),
            (0.028, -0.012),
            (-0.05, -0.016),
            (-0.15, -0.01),
            (-0.152, 0.007),
        ],
        0.0,
        0.0125,
        0.003,
    );
    polymer.plate(
        &[
            (0.034, -0.006),
            (0.055, -0.1),
            (0.004, -0.108),
            (-0.012, -0.012),
        ],
        0.0,
        0.0145,
        0.005,
    );
    steel.plate(
        &[
            (-0.02, -0.012),
            (-0.024, -0.034),
            (-0.028, -0.034),
            (-0.028, -0.012),
        ],
        0.0,
        0.003,
        0.001,
    );
    polymer.block(v(0.0, -0.043, -0.032), v(0.009, 0.004, 0.05), 0.001);
    polymer.plate(
        &[
            (-0.054, -0.012),
            (-0.054, -0.044),
            (-0.059, -0.044),
            (-0.064, -0.012),
        ],
        0.0,
        0.0045,
        0.001,
    );
    // Sights: two posts behind, one in front, a dot on each.
    for side in [-1.0, 1.0] {
        steel.block(
            v(side * 0.0068, 0.0415, 0.02),
            v(0.0064, 0.0085, 0.007),
            0.001,
        );
        point.tube(
            v(side * 0.0066, 0.0425, 0.0236),
            v(side * 0.0066, 0.0425, 0.0238),
            (0.0011, 0.0011),
            10,
        );
    }
    steel.block(v(0.0, 0.0412, -0.156), v(0.0036, 0.0078, 0.007), 0.0006);
    point.tube(
        v(0.0, 0.0427, -0.1524),
        v(0.0, 0.0427, -0.1522),
        (0.001, 0.001),
        10,
    );

    let mut inside = Shape::default();
    inside.plate(
        &[(0.05, -0.095), (0.054, -0.116), (0.0, -0.124), (0.0, -0.1)],
        0.0,
        0.0125,
        0.002,
    );
    Model {
        body: vec![
            (Finish::Steel, steel),
            (Finish::Bright, bright),
            (Finish::Polymer, polymer),
            (Finish::Point, point),
        ],
        magazine: vec![(Finish::Steel, inside)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The volume inside a closed shape: positive when its faces look out.
    fn volume(shape: &Shape) -> f32 {
        let corner = |index: u32| Vec3::from(shape.positions[index as usize]);
        shape
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|[a, b, c]| corner(*a).dot(corner(*b).cross(corner(*c))) / 6.0)
            .sum()
    }

    #[test]
    fn solids_are_closed_and_look_out() {
        let mut block = Shape::default();
        block.block(v(3.0, 2.0, 1.0), v(0.2, 0.3, 0.4), 0.001);
        assert!((volume(&block) - 0.024).abs() < 1e-3, "{}", volume(&block));
        let mut tube = Shape::default();
        tube.tube(v(0.0, 0.0, 0.0), v(0.0, 0.0, 2.0), (1.0, 1.0), 64);
        assert!(
            (volume(&tube) - core::f32::consts::TAU).abs() < 0.03,
            "{}",
            volume(&tube)
        );
        let mut pipe = Shape::default();
        pipe.pipe(Vec3::ZERO, (0.5, 1.0), 2.0, 64);
        assert!((volume(&pipe) - 4.71).abs() < 0.05, "{}", volume(&pipe));
    }

    #[test]
    fn every_gun_is_solid_and_shoots_from_its_front() {
        for gun in Gun::ALL {
            let (model, muzzle) = (model(gun), measure(gun).muzzle);
            for (finish, shape) in model.body.iter().chain(&model.magazine) {
                assert!(volume(shape) > 0.0, "{gun:?} {finish:?}");
            }
            let front = model
                .body
                .iter()
                .flat_map(|(_, shape)| &shape.positions)
                .map(|corner| corner[2])
                .fold(0.0, f32::min);
            assert!(muzzle.z <= front, "{gun:?}: {} and {front}", muzzle.z);
        }
    }
}
