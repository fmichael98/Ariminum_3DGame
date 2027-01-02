//! Guns: when they fire, where the shot goes, how they kick and reload.
//!
//! A gun is a machine with one state at a time ([`Doing`]); it advances one
//! step at a time and says what happened ([`Report`]). Shots arrive at once:
//! across a square a bullet takes a twentieth of a second.

use core::f32::consts::TAU;

use glam::{Vec2, Vec3};

use crate::math::{lerp, sight, sin_cos};
use crate::rng::DetRng;
use crate::solid::Ray;
use crate::units::{DT, Ticks};

/// What a trigger does while it is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// Shot after shot.
    Automatic,
    /// One shot each time it is pulled.
    Single,
}

/// The guns of the game. Names of ours: no real maker, no real model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gun {
    /// An assault rifle, for every distance.
    Corso,
    /// A pistol: few rounds, quick to raise.
    Pigna,
}

/// The numbers of a gun.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    /// What the trigger does.
    pub trigger: Trigger,
    /// Between a shot and the next.
    pub interval: Ticks,
    /// Rounds in a full magazine.
    pub magazine: u16,
    /// To change the magazine.
    pub reload: Ticks,
    /// To bring it up after changing gun.
    pub raise: Ticks,
    /// To bring the sights to the eye, in seconds.
    pub aim_seconds: f32,
    /// Hurt done up close.
    pub damage: f32,
    /// How many times more in the head.
    pub head: f32,
    /// Up to here the hurt is full; from the second distance it is the least.
    pub falloff: (f32, f32),
    /// What part of the hurt is left far away.
    pub far_damage: f32,
    /// Half angle of the cone of shots from the hip, in radians.
    pub hip_spread: f32,
    /// How much wider each shot makes it.
    pub bloom: f32,
    /// How much a shot lifts the view, and how much it turns it at most.
    pub kick: Vec2,
}

impl Gun {
    /// Every gun.
    pub const ALL: [Self; 2] = [Self::Corso, Self::Pigna];

    /// Its numbers.
    pub const fn spec(self) -> Spec {
        match self {
            Self::Corso => Spec {
                trigger: Trigger::Automatic,
                interval: Ticks(5), // 720 a minute
                magazine: 60,
                reload: Ticks::from_centis(210),
                raise: Ticks::from_centis(55),
                aim_seconds: 0.22,
                damage: 34.0,
                head: 3.0,
                falloff: (35.0, 90.0),
                far_damage: 0.6,
                hip_spread: 0.030,
                bloom: 0.004,
                kick: Vec2::new(0.0030, 0.0085),
            },
            Self::Pigna => Spec {
                trigger: Trigger::Single,
                interval: Ticks(8),
                magazine: 12,
                reload: Ticks::from_centis(150),
                raise: Ticks::from_centis(30),
                aim_seconds: 0.15,
                damage: 45.0,
                head: 2.3,
                falloff: (15.0, 50.0),
                far_damage: 0.45,
                // One points it as one points a finger.
                hip_spread: 0.009,
                bloom: 0.005,
                kick: Vec2::new(0.0040, 0.0160),
            },
        }
    }
}

impl Spec {
    /// The hurt done at a distance.
    pub fn damage_at(&self, distance: f32) -> f32 {
        let (near, far) = self.falloff;
        let part = ((distance - near) / (far - near)).clamp(0.0, 1.0);
        self.damage * lerp(1.0, self.far_damage, part)
    }
}

/// What a gun is busy with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    /// It can fire.
    Ready,
    /// The next round is coming up.
    Cycling(Ticks),
    /// The magazine is being changed.
    Reloading(Ticks),
    /// It is coming to the shoulder.
    Raising(Ticks),
}

/// What the hands are asked to do in one step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Hands {
    /// The trigger is held.
    pub trigger: bool,
    /// The sights are at the eye.
    pub aim: bool,
    /// Change the magazine.
    pub reload: bool,
    /// Take this gun.
    pub take: Option<Gun>,
}

/// How the body gets in the way of shooting well.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stance {
    /// Speed over the ground, in m/s.
    pub speed: f32,
    /// The feet are on nothing.
    pub airborne: bool,
    /// Down on the heels: steadier.
    pub crouched: bool,
    /// Running flat out: the gun is down.
    pub sprinting: bool,
}

/// What a gun did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Report {
    /// A round left along this line.
    Fired(Ray),
    /// The trigger was pulled on nothing.
    Empty,
    /// The magazine is out.
    ReloadStarted,
    /// The new one is in.
    Reloaded,
    /// Another gun is in the hands.
    Taken(Gun),
}

/// The guns somebody carries, and the one in the hands.
#[derive(Debug, Clone, PartialEq)]
pub struct Arms {
    held: Gun,
    rounds: [u16; Gun::ALL.len()],
    doing: Doing,
    /// 0 at the hip, 1 at the eye.
    aim: f32,
    /// What the last shots add to the cone, in radians.
    bloom: f32,
    /// Where the kicks have moved the view: x to the left, y up.
    recoil: Vec2,
    trigger_held: bool,
    rng: DetRng,
}

impl Arms {
    /// Every gun, loaded; the first in the hands.
    pub fn new(seed: u64) -> Self {
        Self {
            held: Gun::ALL[0],
            rounds: Gun::ALL.map(|gun| gun.spec().magazine),
            doing: Doing::Ready,
            aim: 0.0,
            bloom: 0.0,
            recoil: Vec2::ZERO,
            trigger_held: false,
            rng: DetRng::new(seed),
        }
    }

    /// The gun in the hands.
    pub fn held(&self) -> Gun {
        self.held
    }

    /// Rounds left in it.
    pub fn rounds(&self) -> u16 {
        self.rounds_of(self.held)
    }

    /// Rounds left in a gun, held or not.
    pub fn rounds_of(&self, gun: Gun) -> u16 {
        self.rounds[gun as usize]
    }

    /// What it is busy with.
    pub fn doing(&self) -> Doing {
        self.doing
    }

    /// How near the sights are to the eye: 0 at the hip, 1 aiming.
    pub fn aim(&self) -> f32 {
        self.aim
    }

    /// Where the kicks have moved the view: x to the left, y up (radians).
    pub fn recoil(&self) -> Vec2 {
        self.recoil
    }

    /// Half angle of the cone the next shot falls in.
    pub fn spread(&self, stance: Stance) -> f32 {
        let spec = self.held.spec();
        let mut hip = spec.hip_spread * (1.0 + stance.speed * 0.12);
        if stance.crouched {
            hip *= 0.7;
        }
        let mut cone = lerp(hip + self.bloom, self.bloom * 0.15, self.aim);
        if stance.airborne {
            cone += spec.hip_spread;
        }
        cone
    }

    /// Fills every magazine.
    pub fn refill(&mut self) {
        self.rounds = Gun::ALL.map(|gun| gun.spec().magazine);
        self.doing = Doing::Ready;
    }

    /// Advances by one step. `eye`, `yaw` and `pitch` say where one looks
    /// from, before the kicks.
    pub fn step(
        &mut self,
        hands: Hands,
        stance: Stance,
        (eye, yaw, pitch): (Vec3, f32, f32),
        reports: &mut Vec<Report>,
    ) {
        let spec = self.held.spec();
        self.doing = match self.doing {
            Doing::Ready => Doing::Ready,
            Doing::Cycling(left) => left.less_one().map_or(Doing::Ready, Doing::Cycling),
            Doing::Raising(left) => left.less_one().map_or(Doing::Ready, Doing::Raising),
            Doing::Reloading(left) => {
                if let Some(left) = left.less_one() {
                    Doing::Reloading(left)
                } else {
                    self.rounds[self.held as usize] = spec.magazine;
                    reports.push(Report::Reloaded);
                    Doing::Ready
                }
            }
        };
        self.steady(hands, stance, &spec);

        if let Some(gun) = hands.take.filter(|gun| *gun != self.held) {
            // An unfinished reload is lost: the magazine is as it was.
            self.held = gun;
            self.doing = Doing::Raising(gun.spec().raise);
            (self.aim, self.bloom) = (0.0, 0.0);
            reports.push(Report::Taken(gun));
        }
        let idle = matches!(self.doing, Doing::Ready | Doing::Cycling(_));
        if hands.reload && idle && self.rounds() < spec.magazine {
            self.reload(reports);
        }
        self.pull(hands, stance, (eye, yaw, pitch), reports);
        self.trigger_held = hands.trigger;
    }

    fn reload(&mut self, reports: &mut Vec<Report>) {
        self.doing = Doing::Reloading(self.held.spec().reload);
        reports.push(Report::ReloadStarted);
    }

    /// The sights move, the cone closes, the view comes back down.
    fn steady(&mut self, hands: Hands, stance: Stance, spec: &Spec) {
        let busy = matches!(self.doing, Doing::Reloading(_) | Doing::Raising(_));
        let up = hands.aim && !stance.sprinting && !busy;
        let pace = DT / spec.aim_seconds;
        self.aim = (self.aim + if up { pace } else { -pace }).clamp(0.0, 1.0);
        self.bloom *= 1.0 - 6.0 * DT;
        // While shots follow each other the view climbs; then it comes back.
        let firing = matches!(self.doing, Doing::Cycling(_));
        self.recoil *= 1.0 - if firing { 2.0 } else { 9.0 } * DT;
        if self.recoil.length_squared() < 1e-10 {
            self.recoil = Vec2::ZERO;
        }
    }

    fn pull(
        &mut self,
        hands: Hands,
        stance: Stance,
        (eye, yaw, pitch): (Vec3, f32, f32),
        reports: &mut Vec<Report>,
    ) {
        let spec = self.held.spec();
        let pulled = hands.trigger && !self.trigger_held;
        let fires = match spec.trigger {
            Trigger::Automatic => hands.trigger,
            Trigger::Single => pulled,
        };
        if !fires || self.doing != Doing::Ready || stance.sprinting {
            return;
        }
        if self.rounds() == 0 {
            if pulled {
                reports.push(Report::Empty);
            }
            self.reload(reports);
            return;
        }
        // Somewhere in the cone, thicker towards the middle.
        let (sin, cos) = sin_cos(self.rng.unit() * TAU);
        let off = Vec2::new(cos, sin) * self.rng.unit() * self.spread(stance);
        let turned = self.recoil + off;
        if let Some(ray) = Ray::new(eye, sight(yaw + turned.x, pitch + turned.y)) {
            reports.push(Report::Fired(ray));
        }
        self.rounds[self.held as usize] -= 1;
        self.doing = Doing::Cycling(spec.interval);
        self.bloom = (self.bloom + spec.bloom).min(spec.hip_spread);
        let steady = if stance.crouched { 0.75 } else { 1.0 };
        let side = self.rng.between(-spec.kick.x, spec.kick.x);
        self.recoil += Vec2::new(side, spec.kick.y) * steady;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::TICK_RATE;

    const STILL: Stance = Stance {
        speed: 0.0,
        airborne: false,
        crouched: false,
        sprinting: false,
    };
    const NORTH: (Vec3, f32, f32) = (Vec3::ZERO, 0.0, 0.0);
    const FIRE: Hands = Hands {
        trigger: true,
        aim: false,
        reload: false,
        take: None,
    };
    const AIMED: Hands = Hands { aim: true, ..FIRE };

    fn hold(arms: &mut Arms, hands: Hands, stance: Stance, steps: u32) -> Vec<Report> {
        let mut reports = Vec::new();
        for _ in 0..steps {
            arms.step(hands, stance, NORTH, &mut reports);
        }
        reports
    }

    fn shots(reports: &[Report]) -> Vec<Ray> {
        let ray = |report: &Report| match report {
            Report::Fired(ray) => Some(*ray),
            _ => None,
        };
        reports.iter().filter_map(ray).collect()
    }

    #[test]
    fn a_rifle_fires_as_long_as_it_is_held_and_then_reloads() {
        let mut arms = Arms::new(1);
        let first = hold(&mut arms, FIRE, STILL, TICK_RATE);
        assert_eq!(shots(&first).len(), 12); // 720 a minute
        let rest = hold(&mut arms, FIRE, STILL, 250);
        assert_eq!(shots(&rest).len(), Gun::Corso.spec().magazine as usize - 12);
        assert!(rest.contains(&Report::ReloadStarted));
        let after = hold(&mut arms, Hands::default(), STILL, 150);
        assert_eq!(after, [Report::Reloaded]);
        assert_eq!(arms.rounds(), Gun::Corso.spec().magazine);
        // A full magazine is not changed.
        let reload = Hands {
            reload: true,
            ..Hands::default()
        };
        assert_eq!(hold(&mut arms, reload, STILL, 5), []);
    }

    #[test]
    fn a_pistol_fires_once_for_each_pull() {
        let mut arms = Arms::new(1);
        let take = Hands {
            take: Some(Gun::Pigna),
            ..Hands::default()
        };
        assert_eq!(hold(&mut arms, take, STILL, 1), [Report::Taken(Gun::Pigna)]);
        assert!(
            shots(&hold(&mut arms, FIRE, STILL, 5)).is_empty(),
            "still coming up"
        );
        hold(&mut arms, Hands::default(), STILL, 30);
        assert_eq!(shots(&hold(&mut arms, FIRE, STILL, 60)).len(), 1);
        hold(&mut arms, Hands::default(), STILL, 1);
        assert_eq!(shots(&hold(&mut arms, FIRE, STILL, 60)).len(), 1);
        assert_eq!(arms.rounds(), 10);
    }

    #[test]
    fn aiming_is_precise_and_running_or_jumping_is_not() {
        let mut arms = Arms::new(1);
        let running = Stance {
            speed: 4.4,
            ..STILL
        };
        let hip = arms.spread(STILL);
        assert!(arms.spread(running) > hip);
        assert!(
            arms.spread(Stance {
                crouched: true,
                ..STILL
            }) < hip
        );
        hold(
            &mut arms,
            Hands {
                aim: true,
                ..Hands::default()
            },
            STILL,
            30,
        );
        assert_eq!((arms.aim(), arms.spread(STILL)), (1.0, 0.0));
        assert!(
            arms.spread(Stance {
                airborne: true,
                ..STILL
            }) >= Gun::Corso.spec().hip_spread
        );
        // The first aimed shot goes exactly where one looks.
        let first = shots(&hold(&mut arms, AIMED, STILL, 1));
        assert!(first[0].towards().distance(-Vec3::Z) < 1e-6);
        // Sprinting, the gun is down.
        let sprinting = Stance {
            sprinting: true,
            ..running
        };
        assert_eq!(shots(&hold(&mut arms, FIRE, sprinting, 60)), []);
    }

    #[test]
    fn kicks_lift_the_view_and_it_comes_back() {
        let mut arms = Arms::new(1);
        hold(&mut arms, AIMED, STILL, 60);
        let lifted = arms.recoil();
        assert!(
            lifted.y > 0.02 && lifted.y < 0.07 && lifted.x.abs() < lifted.y,
            "{lifted}"
        );
        hold(&mut arms, Hands::default(), STILL, 120);
        assert_eq!(arms.recoil(), Vec2::ZERO);
    }

    #[test]
    fn changing_gun_loses_the_reload_and_far_shots_hurt_less() {
        let mut arms = Arms::new(1);
        hold(&mut arms, FIRE, STILL, 20);
        let left = arms.rounds();
        hold(
            &mut arms,
            Hands {
                reload: true,
                ..Hands::default()
            },
            STILL,
            10,
        );
        hold(
            &mut arms,
            Hands {
                take: Some(Gun::Pigna),
                ..Hands::default()
            },
            STILL,
            200,
        );
        hold(
            &mut arms,
            Hands {
                take: Some(Gun::Corso),
                ..Hands::default()
            },
            STILL,
            200,
        );
        assert_eq!(arms.rounds(), left);
        let spec = Gun::Corso.spec();
        assert_eq!(spec.damage_at(5.0), 34.0);
        assert!((spec.damage_at(500.0) - 34.0 * 0.6).abs() < 1e-4);
    }

    #[test]
    fn the_same_seed_gives_the_same_shots() {
        let volley = |seed| shots(&hold(&mut Arms::new(seed), FIRE, STILL, 100));
        assert_eq!(volley(4), volley(4));
        assert_ne!(volley(4), volley(5));
    }
}
