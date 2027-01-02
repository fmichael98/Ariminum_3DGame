//! Somebody with a body, guns, and a life to lose.

use glam::{Vec2, Vec3};

use crate::body::{Body, Gait, Moves, Stirred};
use crate::math::to_world;
use crate::solid::Ray;
use crate::units::{DT, Ticks};
use crate::weapon::{Arms, Hands, Report, Spec, Stance};
use crate::world::World;

/// What one bears.
pub const HEALTH: f32 = 100.0;
/// After this long without being hurt one recovers, this much a second.
const BREATHER: Ticks = Ticks::from_centis(420);
const RECOVERY: f32 = 42.0;
/// The head: its middle below the top, and its radius.
const HEAD: (f32, f32) = (0.16, 0.15);
/// The trunk: its radius, where it begins as a part of the height, where it
/// ends below the top.
const TRUNK: (f32, f32, f32) = (0.25, 0.46, 0.30);
/// How wide the legs are.
const LEGS: f32 = 0.2;
/// What a shot in the legs is worth.
const LEG_DAMAGE: f32 = 0.75;

/// Where of a body a shot arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    /// The head.
    Head,
    /// Chest, belly, arms.
    Trunk,
    /// The legs.
    Legs,
}

impl Zone {
    /// How many times the damage of a gun counts here.
    pub fn times(self, spec: &Spec) -> f32 {
        match self {
            Self::Head => spec.head,
            Self::Trunk => 1.0,
            Self::Legs => LEG_DAMAGE,
        }
    }
}

/// How somebody is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Vitals {
    /// Standing.
    Alive {
        /// What is left of [`HEALTH`].
        health: f32,
        /// Until one begins to recover.
        breather: Ticks,
    },
    /// On the ground, until coming back.
    Down(Ticks),
}

/// See the [module docs](self).
#[derive(Debug, Clone, PartialEq)]
pub struct Fighter {
    body: Body,
    arms: Arms,
    vitals: Vitals,
}

impl Fighter {
    /// Somebody standing somewhere, with every gun loaded.
    pub fn new(world: &World, at: Vec2, yaw: f32, seed: u64) -> Self {
        Self {
            body: Body::standing(world, at, yaw),
            arms: Arms::new(seed),
            vitals: Vitals::Alive {
                health: HEALTH,
                breather: Ticks(0),
            },
        }
    }

    /// Where and how it stands.
    pub fn body(&self) -> &Body {
        &self.body
    }

    /// Its guns.
    pub fn arms(&self) -> &Arms {
        &self.arms
    }

    /// How it is.
    pub fn vitals(&self) -> Vitals {
        self.vitals
    }

    /// Whether it is standing.
    pub fn is_up(&self) -> bool {
        matches!(self.vitals, Vitals::Alive { .. })
    }

    /// What is left of [`HEALTH`].
    pub fn health(&self) -> f32 {
        match self.vitals {
            Vitals::Alive { health, .. } => health,
            Vitals::Down(_) => 0.0,
        }
    }

    /// The middle of its chest, in the world.
    pub fn chest(&self) -> Vec3 {
        let body = &self.body;
        to_world(body.at(), body.feet() + body.tall() * 0.7)
    }

    /// How it stands, for its guns.
    pub fn stance(&self) -> Stance {
        let gait = self.body.gait();
        Stance {
            speed: self.body.speed(),
            airborne: self.body.is_airborne(),
            crouched: matches!(gait, Gait::Crouched | Gait::Sliding(_)),
            sprinting: gait == Gait::Sprinting,
        }
    }

    /// Fills every magazine.
    pub fn refill(&mut self) {
        self.arms.refill();
    }

    /// Puts it somewhere else, as it is.
    pub fn stand_at(&mut self, world: &World, at: Vec2, yaw: f32) {
        self.become_at(Body::standing(world, at, yaw));
    }

    /// The same, on what is there at this height.
    pub fn stand_on(&mut self, world: &World, at: Vec2, height: f32, yaw: f32) {
        self.become_at(Body::standing_at(world, at, height, yaw));
    }

    /// Another body, that flies as fast as this one was told to.
    fn become_at(&mut self, mut body: Body) {
        body.fly_at(self.body.flight());
        self.body = body;
    }

    /// Puts it somewhere else, whole and loaded.
    pub fn come_back(&mut self, world: &World, at: Vec2, yaw: f32) {
        self.stand_at(world, at, yaw);
        self.arms.refill();
        self.vitals = Vitals::Alive {
            health: HEALTH,
            breather: Ticks(0),
        };
    }

    /// Advances by one step: legs, then hands.
    pub fn act(
        &mut self,
        world: &World,
        moves: &Moves,
        hands: Hands,
        heard: &mut Vec<Stirred>,
        reports: &mut Vec<Report>,
    ) {
        // Pulling the trigger or aiming ends a sprint.
        let mut moves = *moves;
        moves.sprint &= !hands.trigger && !hands.aim;
        self.body.step(world, &moves, self.arms.aim() > 0.5, heard);
        let look = (self.body.eye(), self.body.yaw(), self.body.pitch());
        self.arms.step(hands, self.stance(), look, reports);
    }

    /// Lets a step of time heal it, or bring it nearer to coming back:
    /// `true` when it is time to.
    pub fn rest(&mut self) -> bool {
        match &mut self.vitals {
            Vitals::Alive { health, breather } => {
                if let Some(left) = breather.less_one() {
                    *breather = left;
                } else {
                    *health = (*health + RECOVERY * DT).min(HEALTH);
                }
                false
            }
            Vitals::Down(left) => {
                let less = left.less_one();
                *left = less.unwrap_or(Ticks(0));
                less.is_none()
            }
        }
    }

    /// Hurts it; `true` when that brings it down, for `wait`.
    pub fn hurt(&mut self, damage: f32, wait: Ticks) -> bool {
        let Vitals::Alive { health, breather } = &mut self.vitals else {
            return false;
        };
        *health -= damage.max(0.0);
        *breather = BREATHER;
        let down = *health <= 0.0;
        if down {
            self.vitals = Vitals::Down(wait);
        }
        down
    }

    /// Where a ray meets it, if it is up: how far, and in what zone.
    pub fn met_by(&self, ray: &Ray) -> Option<(f32, Zone)> {
        if !self.is_up() || self.body.is_ghost() {
            return None;
        }
        let (at, feet, tall) = (self.body.at(), self.body.feet(), self.body.tall());
        let foot = to_world(at, feet);
        let hips = tall * TRUNK.1;
        let head = foot + Vec3::Y * (tall - HEAD.0);
        [
            (sphere(ray, head, HEAD.1), Zone::Head),
            (post(ray, foot, TRUNK.0, hips, tall - TRUNK.2), Zone::Trunk),
            (post(ray, foot, LEGS, 0.0, hips), Zone::Legs),
        ]
        .into_iter()
        .filter_map(|(far, zone)| Some((far?, zone)))
        .min_by(|one, other| one.0.total_cmp(&other.0))
    }
}

/// How far a ray meets a ball.
fn sphere(ray: &Ray, middle: Vec3, radius: f32) -> Option<f32> {
    let gap = middle - ray.from();
    let along = gap.dot(ray.towards());
    let aside = gap.length_squared() - along * along;
    let inside = radius * radius - aside;
    (inside >= 0.0 && along > 0.0).then(|| (along - inside.sqrt()).max(0.0))
}

/// How far a ray meets an upright post, from `low` to `high` above its foot.
fn post(ray: &Ray, foot: Vec3, radius: f32, low: f32, high: f32) -> Option<f32> {
    let from = ray.from() - foot;
    let towards = ray.towards();
    let flat = Vec2::new(towards.x, towards.z);
    let start = Vec2::new(from.x, from.z);
    let (a, b) = (flat.length_squared(), start.dot(flat));
    let c = start.length_squared() - radius * radius;
    let mut nearest: Option<f32> = None;
    let mut meet = |far: f32| {
        if far >= 0.0 && nearest.is_none_or(|best| far < best) {
            nearest = Some(far);
        }
    };
    if a > 1e-9 {
        let inside = b * b - a * c;
        if inside >= 0.0 {
            let far = (-b - inside.sqrt()) / a;
            if (low..=high).contains(&(from.y + towards.y * far)) {
                meet(far);
            }
        }
    }
    // From above, or from below.
    if towards.y.abs() > 1e-6 {
        for end in [low, high] {
            let far = (end - from.y) / towards.y;
            if (start + flat * far).length_squared() <= radius * radius {
                meet(far);
            }
        }
    }
    nearest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::TALL;
    use crate::fixtures;
    use crate::weapon::Gun;

    fn somebody() -> Fighter {
        Fighter::new(&fixtures::world(), Vec2::ZERO, 0.0, 1)
    }

    fn from_the_south(east: f32, height: f32) -> Ray {
        Ray::new(to_world(Vec2::new(east, -10.0), height), Vec3::NEG_Z).expect("a ray")
    }

    #[test]
    fn a_shot_meets_head_trunk_or_legs() {
        let him = somebody();
        let met = |east, height| him.met_by(&from_the_south(east, height)).map(|met| met.1);
        assert_eq!(met(0.0, TALL - 0.16), Some(Zone::Head));
        assert_eq!(met(0.2, 1.2), Some(Zone::Trunk));
        assert_eq!(met(0.0, 0.4), Some(Zone::Legs));
        assert_eq!(met(0.0, 1.9), None);
        assert_eq!(met(0.3, 1.2), None);
        let above = Ray::new(Vec3::new(0.1, 9.0, 0.0), Vec3::NEG_Y).expect("a ray");
        let (far, zone) = him.met_by(&above).expect("met");
        assert!(zone == Zone::Head && (far - 7.25).abs() < 0.1, "{far}");
        let away = Ray::new(Vec3::new(0.0, 1.2, 5.0), Vec3::Z).expect("a ray");
        assert_eq!(him.met_by(&away), None);
    }

    #[test]
    fn three_shots_in_the_chest_or_one_in_the_head_bring_down() {
        let spec = Gun::Corso.spec();
        let mut him = somebody();
        let chest = spec.damage_at(10.0) * Zone::Trunk.times(&spec);
        let wait = Ticks(3);
        assert!(!him.hurt(chest, wait) && !him.hurt(chest, wait) && him.hurt(chest, wait));
        assert!(!him.is_up() && him.met_by(&from_the_south(0.0, 1.2)).is_none());
        assert!(!him.hurt(500.0, wait), "only once");
        assert!(somebody().hurt(spec.damage_at(10.0) * Zone::Head.times(&spec), wait));
        assert_eq!((0..4).filter(|_| him.rest()).count(), 2);
    }

    #[test]
    fn who_is_left_alone_recovers() {
        let mut him = somebody();
        him.hurt(60.0, Ticks(1));
        for _ in 0..BREATHER.0 {
            him.rest();
        }
        assert!(him.health() < 42.0);
        for _ in 0..crate::units::TICK_RATE * 2 {
            him.rest();
        }
        assert_eq!(him.health(), HEALTH);
    }
}
