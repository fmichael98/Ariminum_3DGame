//! How a thing that can end upside down is turned: a unit quaternion, and
//! only what the rules need of it. Written number by number, because the
//! ready-made ones sum in another order on other processors, and a car must
//! fall the same way everywhere.

use glam::Vec3;

use crate::math::{atan2, sin_cos, to_plan};

/// See the [module docs](self). A thing that is not turned looks north (−Z),
/// with its right side to the east (+X) and its roof up (+Y).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    axis: Vec3,
    w: f32,
}

impl Default for Turn {
    fn default() -> Self {
        Self::NONE
    }
}

impl Turn {
    /// Not turned at all.
    pub const NONE: Self = Self {
        axis: Vec3::ZERO,
        w: 1.0,
    };

    /// From four numbers, x y z w; what is no turn is none.
    pub fn from_xyzw([x, y, z, w]: [f32; 4]) -> Self {
        Self {
            axis: Vec3::new(x, y, z),
            w,
        }
        .sound()
    }

    /// The very same one [`xyzw`](Self::xyzw) told, to the last bit; `None` if
    /// it is no turn.
    pub fn exactly([x, y, z, w]: [f32; 4]) -> Option<Self> {
        let long = x * x + y * y + z * z + w * w;
        ((long - 1.0).abs() < 1e-2).then_some(Self {
            axis: Vec3::new(x, y, z),
            w,
        })
    }

    /// The same four numbers.
    pub fn xyzw(self) -> [f32; 4] {
        [self.axis.x, self.axis.y, self.axis.z, self.w]
    }

    /// Turned around a way (unit length), as a screw that goes along it.
    pub fn about(axis: Vec3, angle: f32) -> Self {
        let (sin, cos) = sin_cos(angle / 2.0);
        Self {
            axis: axis * sin,
            w: cos,
        }
    }

    /// Looking this way, nose up by `pitch`, leaning to the right by `roll`.
    pub fn looking(yaw: f32, pitch: f32, roll: f32) -> Self {
        Self::about(Vec3::Y, yaw)
            .then(Self::about(Vec3::X, pitch))
            .then(Self::about(Vec3::Z, -roll))
    }

    /// This one, with `inner` done first.
    #[must_use]
    pub fn then(self, inner: Self) -> Self {
        Self {
            axis: inner.axis * self.w + self.axis * inner.w + self.axis.cross(inner.axis),
            w: self.w * inner.w - self.axis.dot(inner.axis),
        }
    }

    /// The same, and a whole turn again after many sums.
    #[must_use]
    pub(crate) fn sound(self) -> Self {
        let long = (self.axis.length_squared() + self.w * self.w).sqrt();
        if long.is_finite() && long > 1e-6 {
            Self {
                axis: self.axis / long,
                w: self.w / long,
            }
        } else {
            Self::NONE
        }
    }

    /// Something of the thing, as it is in the world.
    pub fn out(self, inside: Vec3) -> Vec3 {
        let twice = self.axis.cross(inside) * 2.0;
        inside + twice * self.w + self.axis.cross(twice)
    }

    /// Something of the world, as the thing sees it.
    pub fn back(self, outside: Vec3) -> Vec3 {
        let inverse = Self {
            axis: -self.axis,
            w: self.w,
        };
        inverse.out(outside)
    }

    /// Which way it looks.
    pub fn ahead(self) -> Vec3 {
        self.out(Vec3::NEG_Z)
    }

    /// Where its right side is.
    pub fn right(self) -> Vec3 {
        self.out(Vec3::X)
    }

    /// Where its roof is.
    pub fn up(self) -> Vec3 {
        self.out(Vec3::Y)
    }

    /// Nose up (+), in radians.
    pub fn pitch(self) -> f32 {
        let ahead = self.ahead();
        atan2(ahead.y, to_plan(ahead).length())
    }

    /// Leaning to the right (+), in radians: over a quarter turn it is on
    /// its side, at half a turn on its roof.
    pub fn roll(self) -> f32 {
        atan2(-self.right().y, self.up().y)
    }

    /// This part of the shorter way to another turn.
    #[must_use]
    pub fn towards(self, other: Self, part: f32) -> Self {
        let same = self.axis.dot(other.axis) + self.w * other.w >= 0.0;
        let sign = if same { 1.0 } else { -1.0 };
        Self {
            axis: self.axis + (other.axis * sign - self.axis) * part,
            w: self.w + (other.w * sign - self.w) * part,
        }
        .sound()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{FRAC_PI_2, PI, facing};

    #[test]
    fn it_looks_where_a_yaw_does_and_leans_as_it_says() {
        for yaw in [-2.0, 0.0, 0.7, 3.0] {
            let turn = Turn::looking(yaw, 0.2, -0.4);
            let plan = to_plan(turn.ahead()).normalize();
            assert!(plan.distance(facing(yaw)) < 1e-5);
            assert!((turn.pitch() - 0.2).abs() < 1e-5 && (turn.roll() + 0.4).abs() < 1e-5);
        }
        assert!(Turn::looking(0.0, 0.1, 0.0).ahead().y > 0.0, "nose up");
        assert!(Turn::looking(0.0, 0.0, 0.1).right().y < 0.0, "to the right");
        let over = Turn::looking(1.0, 0.0, PI);
        assert!(over.up().y < -0.999 && (over.roll().abs() - PI).abs() < 1e-4);
        assert!(Turn::looking(0.0, 0.0, FRAC_PI_2).up().y.abs() < 1e-6);
    }

    #[test]
    fn out_and_back_is_where_one_was_and_halfway_is_between() {
        let turn = Turn::looking(0.8, 0.5, 1.9);
        let point = Vec3::new(1.0, -2.0, 0.5);
        assert!(turn.back(turn.out(point)).distance(point) < 1e-5);
        assert_eq!(Turn::from_xyzw(turn.xyzw()), turn);
        assert_eq!(Turn::from_xyzw([0.0; 4]), Turn::NONE);
        let half = Turn::NONE.towards(Turn::looking(1.0, 0.0, 0.0), 0.5);
        assert!(to_plan(half.ahead()).distance(facing(0.5)) < 1e-5);
        // The same turn written with the other sign: no way round.
        let [x, y, z, w] = turn.xyzw();
        let same = Turn::from_xyzw([-x, -y, -z, -w]);
        assert!(turn.towards(same, 0.5).ahead().distance(turn.ahead()) < 1e-5);
    }
}
