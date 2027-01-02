//! Deterministic scalar math and the conventions of the map.
//!
//! Every transcendental function used by the rules goes through this
//! module, backed by the pure-Rust `libm`: the `f32` equivalents differ
//! between platforms and are banned here by `clippy.toml`.
//!
//! The plan is `x` = east, `y` = north; the world is X = east, Y = up,
//! Z = south, as in the package of the map.

use glam::{Vec2, Vec3};

pub use core::f32::consts::{FRAC_PI_2, PI, TAU};

/// Sine and cosine of `angle` (radians).
#[inline]
pub fn sin_cos(angle: f32) -> (f32, f32) {
    libm::sincosf(angle)
}

/// Four-quadrant arctangent of `y / x`.
#[inline]
pub fn atan2(y: f32, x: f32) -> f32 {
    libm::atan2f(y, x)
}

/// The angle with this cosine, from 0 to π.
#[inline]
pub fn acos(cosine: f32) -> f32 {
    libm::acosf(cosine)
}

/// Wraps an angle to `(-PI, PI]`; angles already in range come back untouched.
#[inline]
pub fn wrap_angle(angle: f32) -> f32 {
    if angle > -PI && angle <= PI {
        return angle;
    }
    let wrapped = (angle + PI).rem_euclid(TAU) - PI;
    if wrapped <= -PI { PI } else { wrapped }
}

/// Linear interpolation from `a` to `b`.
#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Moves `current` towards `target` by at most `max_step` (a length).
#[inline]
pub fn approach(current: Vec2, target: Vec2, max_step: f32) -> Vec2 {
    let gap = target - current;
    let distance = gap.length();
    if distance <= max_step || distance < 1e-6 {
        target
    } else {
        current + gap * (max_step / distance)
    }
}

/// A point of the plan at a height, in world coordinates.
#[inline]
pub fn to_world(plan: Vec2, height: f32) -> Vec3 {
    Vec3::new(plan.x, height, -plan.y)
}

/// The point of the plan below (or above) a world point.
#[inline]
pub fn to_plan(world: Vec3) -> Vec2 {
    Vec2::new(world.x, -world.z)
}

/// The direction on the plan somebody with this yaw faces: 0 = north,
/// growing towards west.
#[inline]
pub fn facing(yaw: f32) -> Vec2 {
    let (sin, cos) = sin_cos(yaw);
    Vec2::new(-sin, cos)
}

/// The yaw of somebody facing `direction` on the plan.
#[inline]
pub fn yaw_towards(direction: Vec2) -> f32 {
    atan2(-direction.x, direction.y)
}

/// The direction to the right of `direction` on the plan.
#[inline]
pub fn right_of(direction: Vec2) -> Vec2 {
    Vec2::new(direction.y, -direction.x)
}

/// The unit direction in the world of somebody looking this way.
#[inline]
pub fn sight(yaw: f32, pitch: f32) -> Vec3 {
    let (up, level) = sin_cos(pitch);
    to_world(facing(yaw) * level, up)
}

/// The yaw that looks towards a compass bearing (degrees, clockwise from north).
#[inline]
pub fn yaw_of_bearing(degrees: f32) -> f32 {
    wrap_angle(-degrees.to_radians())
}

/// The point of a segment nearest to `point`.
#[inline]
pub fn closest_on_segment(point: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let along = b - a;
    let length = along.length_squared();
    if length < 1e-12 {
        return a;
    }
    a + along * ((point - a).dot(along) / length).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn north_is_up_on_the_plan_and_minus_z_in_the_world() {
        assert_eq!(
            to_world(Vec2::new(3.0, 5.0), 2.0),
            Vec3::new(3.0, 2.0, -5.0)
        );
        assert_eq!(to_plan(Vec3::new(3.0, 2.0, -5.0)), Vec2::new(3.0, 5.0));
        assert!(facing(0.0).distance(Vec2::Y) < 1e-6);
        assert!(facing(yaw_of_bearing(90.0)).distance(Vec2::X) < 1e-6);
        assert!(sight(0.0, 0.0).distance(-Vec3::Z) < 1e-6);
        assert!(sight(1.0, FRAC_PI_2).distance(Vec3::Y) < 1e-6);
    }

    #[test]
    fn yaw_and_direction_are_the_same_thing() {
        for yaw in [-2.5, -0.3, 0.0, 1.1, 3.0] {
            assert!(wrap_angle(yaw_towards(facing(yaw)) - yaw).abs() < 1e-5);
        }
        assert!(right_of(Vec2::Y).distance(Vec2::X) < 1e-6);
    }

    #[test]
    fn angles_wrap_and_vectors_approach() {
        assert!((wrap_angle(TAU + 0.25) - 0.25).abs() < 1e-5);
        let moved = approach(Vec2::ZERO, Vec2::new(10.0, 0.0), 3.0);
        assert!(moved.distance(Vec2::new(3.0, 0.0)) < 1e-6);
        assert_eq!(approach(Vec2::ZERO, Vec2::ONE, 5.0), Vec2::ONE);
    }

    #[test]
    fn the_nearest_point_stays_on_the_segment() {
        let (a, b) = (Vec2::ZERO, Vec2::new(4.0, 0.0));
        assert_eq!(
            closest_on_segment(Vec2::new(1.0, 3.0), a, b),
            Vec2::new(1.0, 0.0)
        );
        assert_eq!(closest_on_segment(Vec2::new(9.0, 3.0), a, b), b);
        assert_eq!(closest_on_segment(Vec2::new(9.0, 3.0), a, a), a);
    }
}
