//! A target of the range: a steel silhouette on a hinge, the height of a
//! person. It comes up, stays up for a while and falls when it has had
//! enough.

use glam::{Vec2, Vec3};

use crate::math::{facing, right_of, to_world};
use crate::solid::Ray;
use crate::units::Ticks;

/// How long it takes to come up or to fall.
pub const SWING: Ticks = Ticks::from_centis(25);
/// What it bears before falling.
const HEALTH: f32 = 100.0;
/// The body: half its width, where it begins and ends above the base.
pub const TORSO: (f32, f32, f32) = (0.24, 0.55, 1.42);
/// The head: its middle above the base, and its radius.
pub const HEAD: (f32, f32) = (1.58, 0.13);

/// Where a target stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Post {
    /// Its foot, on the plan.
    pub at: Vec2,
    /// How high the foot is above the sea.
    pub base: f32,
    /// The yaw it looks to.
    pub yaw: f32,
}

/// How a target is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pose {
    /// Flat on the ground.
    Down,
    /// Coming up.
    Rising(Ticks),
    /// Standing, with what it can still bear.
    Up(f32),
    /// Going down.
    Falling(Ticks),
}

/// What of a silhouette was hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The body.
    Torso,
    /// The head.
    Head,
}

/// See the [module docs](self).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    /// Where it stands.
    pub post: Post,
    pose: Pose,
}

impl Target {
    /// A target lying at its post.
    pub fn lying(post: Post) -> Self {
        Self {
            post,
            pose: Pose::Down,
        }
    }

    /// How it is.
    pub fn pose(&self) -> Pose {
        self.pose
    }

    /// How far up it is: 0 flat, 1 standing.
    pub fn raised(&self) -> f32 {
        let part = |left: Ticks| left.0 as f32 / SWING.0 as f32;
        match self.pose {
            Pose::Down => 0.0,
            Pose::Rising(left) => 1.0 - part(left),
            Pose::Up(_) => 1.0,
            Pose::Falling(left) => part(left),
        }
    }

    /// Brings it up, if it lies.
    pub fn raise(&mut self) {
        if self.pose == Pose::Down {
            self.pose = Pose::Rising(SWING);
        }
    }

    /// Lets it down, if it is not already going.
    pub fn lower(&mut self) {
        if matches!(self.pose, Pose::Up(_) | Pose::Rising(_)) {
            self.pose = Pose::Falling(SWING);
        }
    }

    /// Advances by one step.
    pub fn step(&mut self) {
        self.pose = match self.pose {
            Pose::Rising(left) => left.less_one().map_or(Pose::Up(HEALTH), Pose::Rising),
            Pose::Falling(left) => left.less_one().map_or(Pose::Down, Pose::Falling),
            still => still,
        };
    }

    /// Where a ray meets it, if it stands: how far, and in what part.
    pub fn met_by(&self, ray: &Ray) -> Option<(f32, Part)> {
        if !matches!(self.pose, Pose::Up(_)) {
            return None;
        }
        let ahead = facing(self.post.yaw);
        let normal = to_world(ahead, 0.0);
        let foot = to_world(self.post.at, self.post.base);
        let slant = ray.towards().dot(normal);
        // Steel stops from both sides; edge on it is not there.
        if slant.abs() < 1e-3 {
            return None;
        }
        let distance = (foot - ray.from()).dot(normal) / slant;
        if distance <= 0.0 {
            return None;
        }
        let place: Vec3 = ray.at(distance) - foot;
        let (across, up) = (place.dot(to_world(right_of(ahead), 0.0)), place.y);
        let (half, low, high) = TORSO;
        let (middle, radius) = HEAD;
        if Vec2::new(across, up - middle).length_squared() <= radius * radius {
            Some((distance, Part::Head))
        } else if across.abs() <= half && (low..=high).contains(&up) {
            Some((distance, Part::Torso))
        } else {
            None
        }
    }

    /// Hurts it; `true` when that brings it down.
    pub fn hurt(&mut self, damage: f32) -> bool {
        let Pose::Up(health) = self.pose else {
            return false;
        };
        let left = health - damage.max(0.0);
        if left > 0.0 {
            self.pose = Pose::Up(left);
            return false;
        }
        self.pose = Pose::Falling(SWING);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standing() -> Target {
        // Ten metres to the north, looking south.
        let post = Post {
            at: Vec2::new(0.0, 10.0),
            base: 2.0,
            yaw: crate::math::PI,
        };
        let mut target = Target::lying(post);
        target.raise();
        for _ in 0..SWING.0 {
            target.step();
        }
        target
    }

    fn north_at(east: f32, height: f32) -> Ray {
        Ray::new(Vec3::new(east, height, 0.0), -Vec3::Z).expect("a ray")
    }

    #[test]
    fn a_ray_meets_the_torso_the_head_or_nothing() {
        let target = standing();
        let met = |east, up| {
            target
                .met_by(&north_at(east, 2.0 + up))
                .map(|(_, part)| part)
        };
        assert_eq!(met(0.0, 1.0), Some(Part::Torso));
        assert_eq!(met(0.0, HEAD.0), Some(Part::Head));
        assert_eq!(met(0.2, HEAD.0), None);
        assert_eq!(met(0.3, 1.0), None);
        assert_eq!(met(0.0, 0.3), None);
        let away = Ray::new(Vec3::new(0.0, 3.0, 0.0), Vec3::Z).expect("a ray");
        assert_eq!(target.met_by(&away), None);
    }

    #[test]
    fn enough_hurt_brings_it_down_and_lying_it_is_not_met() {
        let mut target = standing();
        assert!(!target.hurt(60.0) && target.hurt(60.0));
        assert!(!target.hurt(60.0), "already falling");
        assert_eq!(target.met_by(&north_at(0.0, 3.0)), None);
        for _ in 0..SWING.0 {
            target.step();
        }
        assert_eq!((target.pose(), target.raised()), (Pose::Down, 0.0));
    }
}
