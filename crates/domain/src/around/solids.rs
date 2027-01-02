//! The solver of contacts: the only place where `rapier3d` is named.
//!
//! It knows one body, the shell of a car, and for each square one net of
//! triangles for the floors and one slab for every wall. It is built so that
//! the same steps give the same numbers on every machine
//! (`enhanced-determinism`), and runs on one thread.

use alloc::collections::BTreeMap;

use glam::{Quat, Vec3};
use rapier3d::prelude::{
    ColliderBuilder, ColliderHandle, MassProperties, PhysicsWorld, Pose, RigidBodyBuilder,
    RigidBodyHandle, TriMeshFlags,
};

use super::{Mass, Met, Push, Slab, Square, Things};
use crate::car::{
    HEAVY, INERTIA, LIES, NOSE, TAIL, TALL, WEIGHT_AT, WHEEL_RADIUS, WHEELBASE, WIDE,
};
use crate::turn::Turn;

/// Sheet metal on stone: it scrapes along, and hardly bounces.
const SCRAPES: f32 = 0.42;
const BOUNCES: f32 = 0.05;
/// How round the edges of the shell are.
const ROUND: f32 = 0.06;
/// From the ground: the belly, the bumpers, the bonnet.
const BELLY: f32 = 0.40;
const BUMPERS: f32 = 0.52;
const BONNET: f32 = 1.045;

/// The body of the car without its wheels, from the middle of its weight:
/// bumpers higher than the belly, a roof narrower than the sides.
fn shell() -> Vec<Vec3> {
    let side = WIDE / 2.0 - ROUND;
    let (nose, tail) = (NOSE - ROUND, TAIL - ROUND);
    let mut points = Vec::new();
    let mut ring = |high: f32, wide: f32, ahead: f32, behind: f32| {
        for x in [-wide, wide] {
            for z in [-ahead, behind] {
                points.push(Vec3::new(x, high - WEIGHT_AT, z));
            }
        }
    };
    ring(BELLY + ROUND, side * 0.96, 1.27, 1.32);
    ring(BUMPERS + ROUND, side * 0.9, nose, tail);
    ring(BUMPERS + ROUND, side, nose - 0.25, tail - 0.1);
    ring(BONNET - ROUND, side, nose - 0.25, tail - 0.1);
    ring(BONNET - ROUND, side * 0.8, nose, tail);
    ring(TALL - ROUND, side * 0.78, 0.55, tail - 0.25);
    points
}

/// The wheels, as one thing: upright they are on their springs and this is not
/// there; lying, the car leans on them, and does not get up by itself.
fn wheels() -> ColliderBuilder {
    let high = WHEEL_RADIUS - 0.04;
    let half = Vec3::new(
        WIDE / 2.0 - 0.02,
        high,
        WHEELBASE / 2.0 + WHEEL_RADIUS * 0.8,
    );
    ColliderBuilder::cuboid(half.x, half.y, half.z)
        .translation(Vec3::Y * (WHEEL_RADIUS - WEIGHT_AT))
        .density(0.0)
        .friction(SCRAPES)
        .restitution(BOUNCES)
        .enabled(false)
}

/// The world of the solver, and who in it is the car.
struct Inside {
    world: PhysicsWorld,
    body: RigidBodyHandle,
    shell: ColliderHandle,
    wheels: ColliderHandle,
}

/// See the [module docs](self).
#[derive(Default)]
pub(super) struct Solids {
    /// `None` until something moves, and if the shell were no shape at all.
    inside: Option<Box<Inside>>,
    held: BTreeMap<Square, (usize, Vec<ColliderHandle>)>,
}

impl core::fmt::Debug for Solids {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let squares: Vec<&Square> = self.held.keys().collect();
        f.debug_struct("Solids")
            .field("squares", &squares)
            .finish_non_exhaustive()
    }
}

impl Inside {
    fn new() -> Option<Box<Self>> {
        let mut world = PhysicsWorld::new();
        // What pulls it down is a push like the others.
        world.gravity = Vec3::ZERO;
        let weight = MassProperties::new(Vec3::ZERO, 1.0, INERTIA);
        let body = RigidBodyBuilder::dynamic()
            .additional_mass_properties(weight)
            .can_sleep(false)
            .ccd_enabled(true);
        let shell = ColliderBuilder::round_convex_hull(&shell(), ROUND)?
            .density(0.0)
            .friction(SCRAPES)
            .restitution(BOUNCES);
        let (body, shell) = world.insert(body, shell);
        let wheels = world.insert_collider(wheels(), Some(body));
        Some(Box::new(Self {
            world,
            body,
            shell,
            wheels,
        }))
    }
}

fn floors(corners: &[[Vec3; 3]]) -> Option<ColliderBuilder> {
    let points: Vec<Vec3> = corners.iter().flatten().copied().collect();
    let names = (0..corners.len() as u32).map(|at| [at * 3, at * 3 + 1, at * 3 + 2]);
    // Gliding over the edge between two triangles is gliding on a floor.
    let flags = TriMeshFlags::FIX_INTERNAL_EDGES | TriMeshFlags::DELETE_DEGENERATE_TRIANGLES;
    ColliderBuilder::trimesh_with_flags(points, names.collect(), flags).ok()
}

fn wall(slab: &Slab) -> ColliderBuilder {
    let [x, y, z, w] = Turn::looking(slab.yaw, 0.0, 0.0).xyzw();
    let pose = Pose::from_parts(slab.middle, Quat::from_xyzw(x, y, z, w));
    ColliderBuilder::cuboid(slab.half.x, slab.half.y, slab.half.z).position(pose)
}

impl Solids {
    /// A square is here from now on.
    pub(super) fn put(&mut self, square: Square, things: &Things) {
        if self.inside.is_none() {
            self.inside = Inside::new();
        }
        let Some(inside) = &mut self.inside else {
            return;
        };
        let made = floors(&things.floors)
            .into_iter()
            .chain(things.walls.iter().map(wall))
            .map(|one| one.friction(SCRAPES).restitution(BOUNCES))
            .map(|one| inside.world.insert_collider(one, None))
            .collect();
        self.held.insert(square, (things.floors.len(), made));
    }

    /// A square is here no more.
    pub(super) fn take(&mut self, square: Square) {
        let Some((_, made)) = self.held.remove(&square) else {
            return;
        };
        if let Some(inside) = &mut self.inside {
            for one in made {
                inside.world.remove_collider(one);
            }
        }
    }

    /// How many triangles are here now.
    pub(super) fn triangles(&self) -> usize {
        self.held.values().map(|(floors, _)| floors).sum()
    }

    pub(super) fn advance(&mut self, mass: &mut Mass, push: &Push, seconds: f32) -> Met {
        let Some(inside) = &mut self.inside else {
            return Met::default();
        };
        let Inside {
            world,
            body,
            shell,
            wheels,
        } = &mut **inside;
        if let Some(wheels) = world.colliders.get_mut(*wheels) {
            let lies = mass.turn.up().y < LIES;
            if wheels.is_enabled() != lies {
                wheels.set_enabled(lies);
            }
        }
        let Some(moved) = world.bodies.get_mut(*body) else {
            return Met::default();
        };
        let [x, y, z, w] = mass.turn.xyzw();
        let pose = Pose::from_parts(mass.place, Quat::from_xyzw(x, y, z, w));
        moved.set_position(pose, true);
        moved.set_linvel(mass.velocity, true);
        moved.set_angvel(mass.spin, true);
        moved.reset_forces(true);
        moved.reset_torques(true);
        moved.add_force(push.force, true);
        moved.add_torque(push.torque, true);
        world.integration_parameters.dt = seconds;
        world.step();
        let touches = world
            .contact_pairs_with(*shell)
            .chain(world.contact_pairs_with(*wheels))
            .any(rapier3d::prelude::ContactPair::has_any_active_contact);
        let Some(moved) = world.bodies.get(*body) else {
            return Met::default();
        };
        // What it would do with nothing in the way.
        let free = Mass {
            velocity: mass.velocity + push.force * seconds,
            spin: mass.spin + mass.turn.out(mass.turn.back(push.torque) / INERTIA) * seconds,
            ..*mass
        };
        mass.velocity = moved.linvel();
        mass.spin = moved.angvel();
        mass.place = moved.translation();
        mass.turn = Turn::from_xyzw(moved.rotation().to_array());
        let speed = if touches {
            // Pushing it out of what it had sunk in, the solver lifts it for
            // nothing: a thing that bumps and scrapes never gains by it.
            let lifted = mass.place.y - free.place.y - mass.velocity.y * seconds;
            let most = (free.moves() - HEAVY * lifted.max(0.0)).max(0.0);
            let now = mass.moves();
            if now > most {
                let part = (most / now).sqrt();
                mass.velocity *= part;
                mass.spin *= part;
            }
            free.velocity.distance(mass.velocity)
        } else {
            0.0
        };
        Met { touches, speed }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::around::Around;
    use crate::fixtures;
    use crate::math::{FRAC_PI_2, PI};
    use crate::world::World;

    /// Left to fall somewhere, turned like this and thrown like this: how it
    /// goes, and how much energy it has at every instant.
    fn thrown(mass: &mut Mass, seconds: f32) -> Vec<f32> {
        thrown_over(&fixtures::road(|_| 0.0), mass, seconds)
    }

    /// The same over some other ground.
    fn thrown_over(world: &World, mass: &mut Mass, seconds: f32) -> Vec<f32> {
        let mut around = Around::default();
        let fall = Push {
            force: Vec3::NEG_Y * 14.0,
            ..Push::default()
        };
        (0..(seconds * 240.0) as u32)
            .map(|step| {
                if step % 4 == 0 {
                    around.gather(world, mass);
                }
                around.advance(mass, &fall, 1.0 / 240.0);
                let turning = mass.turn.back(mass.spin);
                mass.velocity.length_squared() / 2.0
                    + (turning * turning * INERTIA).dot(Vec3::ONE) / 2.0
                    + mass.place.y * 14.0
            })
            .collect()
    }

    #[test]
    fn it_rolls_loses_speed_and_lies_still_on_its_side_or_roof() {
        for (turn, throw) in [
            (Turn::looking(0.0, 0.0, PI), Vec3::new(8.0, 0.0, 0.0)),
            (
                Turn::looking(0.4, 0.0, FRAC_PI_2),
                Vec3::new(3.0, 0.0, -12.0),
            ),
            (Turn::looking(1.0, 0.3, 2.0), Vec3::new(0.0, 3.0, 9.0)),
        ] {
            let mut mass = Mass::still(Vec3::new(0.0, 2.0, 20.0), turn);
            mass.velocity = throw;
            mass.spin = Vec3::new(0.5, 0.2, -3.0);
            let energy = thrown(&mut mass, 8.0);
            for two in energy.windows(2) {
                assert!(two[1] <= two[0] + 0.08, "from {} to {}", two[0], two[1]);
            }
            // At rest, on the ground and not in it, and it does not tremble.
            // The lowest it can lie is on its belly: here it has no wheels.
            let belly = WEIGHT_AT - BELLY;
            assert!(
                mass.place.y > belly - 0.01 && mass.place.y < 1.4,
                "{}",
                mass.place.y
            );
            let before = mass;
            thrown(&mut mass, 2.0);
            assert!(mass.place.distance(before.place) < 0.01);
            assert!(mass.velocity.length() < 0.05 && mass.spin.length() < 0.05);
        }
    }

    #[test]
    fn it_flies_as_a_stone_does() {
        let mut mass = Mass::still(Vec3::new(0.0, 50.0, 0.0), Turn::NONE);
        mass.velocity = Vec3::new(6.0, 4.0, 0.0);
        mass.spin = Vec3::new(1.0, 2.0, 3.0);
        let energy = thrown(&mut mass, 1.5);
        let (low, high) = energy.iter().fold((f32::MAX, f32::MIN), |(low, high), e| {
            (low.min(*e), high.max(*e))
        });
        assert!((high - low) / high < 0.01, "from {low} to {high}");
        let fallen = 50.0 + 4.0 * 1.5 - 14.0 * 1.5 * 1.5 / 2.0;
        assert!((mass.place.y - fallen).abs() < 0.15, "{}", mass.place.y);
    }

    #[test]
    fn gliding_on_its_roof_it_does_not_trip_on_the_seams() {
        // Over forty metres of triangles a metre wide and five squares, and
        // over a floor of two triangles: with the weight so far from the roof
        // it rocks on its bonnet while it scrapes, but on both the same.
        let lies_at = TALL - WEIGHT_AT;
        let glide = |world: &World| {
            let from = Vec3::new(0.3, lies_at + 0.03, 60.0);
            let mut mass = Mass::still(from, Turn::looking(0.0, 0.0, PI));
            mass.velocity = Vec3::new(0.0, 0.0, -20.0);
            let (mut high, mut before) = (0.0_f32, mass.velocity.z);
            for _ in 0..30 {
                thrown_over(world, &mut mass, 0.05);
                high = high.max(mass.place.y);
                assert!(mass.velocity.z >= before - 0.05, "it is never pushed on");
                before = mass.velocity.z;
            }
            assert!(
                mass.turn.up().y < -0.9,
                "still on its roof: {}",
                mass.turn.up()
            );
            (high, mass)
        };
        let (high, seams) = glide(&fixtures::road(|_| 0.0));
        let (smooth_high, smooth) = glide(&fixtures::kerb(-90.0, 0.0));
        assert!(high < lies_at + 0.25, "{high}");
        assert!((high - smooth_high).abs() < 0.04, "{high} {smooth_high}");
        let apart = seams.velocity.distance(smooth.velocity);
        assert!(apart < 0.6, "{} {}", seams.velocity, smooth.velocity);
        let apart = seams.place.distance(smooth.place);
        assert!(apart < 0.5, "{} {}", seams.place, smooth.place);
    }

    #[test]
    fn at_any_speed_a_wall_is_a_wall() {
        let world = fixtures::world();
        for speed in [5.0, 30.0, 66.0] {
            let east = Turn::looking(-FRAC_PI_2, 0.0, 0.0);
            let mut mass = Mass::still(Vec3::new(-12.0, 1.0, 0.0), east);
            mass.velocity = Vec3::X * speed;
            let mut around = Around::default();
            for step in 0..600 {
                if step % 4 == 0 {
                    around.gather(&world, &mass);
                }
                around.advance(&mut mass, &Push::default(), 1.0 / 240.0);
                let nose = mass.place + mass.turn.ahead() * NOSE;
                assert!(nose.x < 10.25, "{speed}: {nose}");
            }
        }
    }
}
