//! Who fights without a person: what it sees, what it wants, and the keys it
//! would press. A mind has no other power: it moves the same body and pulls
//! the same trigger as the player, and misses because its hand shakes.

use glam::{Vec2, Vec3};

use crate::body::Moves;
use crate::event::Who;
use crate::fighter::Fighter;
use crate::math::{atan2, facing, lerp, right_of, sin_cos, to_plan, wrap_angle, yaw_towards};
use crate::nav::{Footpaths, Spot};
use crate::rng::DetRng;
use crate::units::{Axis, DT};
use crate::weapon::{Doing, Gun, Hands, Trigger};
use crate::world::World;

/// How often a mind looks around.
const LOOK_EVERY: u64 = 6;
/// How wide the eyes are open to each side.
const EYES: f32 = 1.1;
/// From this near one is felt, wherever one looks.
const FELT_WITHIN: f32 = 3.5;
/// Who was seen is still followed for a while after disappearing.
const REMEMBERED: u32 = 80;
/// Below this one looks for shelter.
const HURT: f32 = 42.0;
/// From farther than this the sights go to the eye.
const AIMED_FROM: f32 = 7.0;
/// The distance one likes to fight at, from and to.
const COMFORT: (f32, f32) = (7.0, 26.0);

/// How good the opponents are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Level {
    /// Slow to notice, with a hand that shakes.
    Easy,
    /// A fair opponent.
    #[default]
    Normal,
    /// Few mistakes.
    Hard,
}

/// What a level is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Skill {
    /// From seeing somebody to pulling the trigger.
    reaction: u32,
    /// How far from the mark the hand is at first, and when it has settled
    /// (radians).
    error: (f32, f32),
    /// How fast it turns, in radians a second.
    turn: f32,
    /// How far it sees somebody, in metres.
    sight: f32,
    /// How many times the usual it waits between two bursts.
    rest: f32,
}

impl Level {
    const fn skill(self) -> Skill {
        match self {
            Self::Easy => Skill {
                reaction: 80,
                error: (0.15, 0.052),
                turn: 2.6,
                sight: 45.0,
                rest: 2.6,
            },
            Self::Normal => Skill {
                reaction: 46,
                error: (0.115, 0.038),
                turn: 4.0,
                sight: 65.0,
                rest: 1.8,
            },
            Self::Hard => Skill {
                reaction: 24,
                error: (0.056, 0.015),
                turn: 6.5,
                sight: 90.0,
                rest: 1.0,
            },
        }
    }

    /// What part of the damage its shots do.
    pub const fn damage(self) -> f32 {
        match self {
            Self::Easy => 0.25,
            Self::Normal => 0.36,
            Self::Hard => 0.65,
        }
    }
}

/// What a mind is about.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Mood {
    /// Going around.
    Roam,
    /// Going where something was seen or heard.
    Hunt,
    /// Going out of sight to recover.
    Shelter,
    /// Somebody is, or was a moment ago, in sight.
    Fight {
        /// Who.
        foe: Who,
        /// Steps since it was first seen.
        since: u32,
        /// Steps since it was last seen; 0 while it is.
        lost: u32,
        /// Where it was then.
        last: Vec3,
    },
}

/// What a mind knows of the world in a step.
#[derive(Debug, Clone, Copy)]
pub struct View<'a> {
    /// The city.
    pub world: &'a World,
    /// The ways through it.
    pub paths: &'a Footpaths,
    /// Everybody.
    pub fighters: &'a [Fighter],
    /// The side of each.
    pub sides: &'a [u8],
    /// Whose mind it is.
    pub me: Who,
    /// Steps since the beginning.
    pub now: u64,
    /// The paths are a whole city: one goes about near by, not anywhere.
    pub wide: bool,
}

impl View<'_> {
    fn is_foe(&self, who: Who) -> bool {
        self.sides.get(who) != self.sides.get(self.me)
            && (self.fighters.get(who)).is_some_and(|one| one.is_up() && !one.body().is_ghost())
    }
}

/// See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Mind {
    skill: Skill,
    rng: DetRng,
    mood: Mood,
    way: Vec<Spot>,
    next: usize,
    /// Steps spent trying to move and not moving.
    stuck: u32,
    /// Where the hand is off, and where it is drifting to.
    off: Vec2,
    drift: Vec2,
    /// Steps left in this burst (positive) or pause (negative).
    burst: i32,
    /// Which way it dodges, and for how long.
    dodge: (f32, u32),
    /// Steps until it wants another way.
    patience: u32,
    kneels: bool,
    /// Who hurt it, and for how long it looks for them.
    alarm: Option<(Who, u32)>,
}

impl Mind {
    /// A mind of its own.
    pub fn new(level: Level, seed: u64) -> Self {
        Self {
            skill: level.skill(),
            rng: DetRng::new(seed),
            mood: Mood::Roam,
            way: Vec::new(),
            next: 0,
            stuck: 0,
            off: Vec2::ZERO,
            drift: Vec2::ZERO,
            burst: 0,
            dodge: (1.0, 0),
            patience: 0,
            kneels: false,
            alarm: None,
        }
    }

    /// Forgets everything: it has just come back.
    pub fn wake(&mut self) {
        self.mood = Mood::Roam;
        self.way.clear();
        (self.stuck, self.patience, self.burst) = (0, 0, 0);
        self.alarm = None;
    }

    /// Somebody hurt it.
    pub fn feel(&mut self, by: Who) {
        self.alarm = Some((by, 90));
    }

    /// It hears a shot from somewhere, more or less there.
    pub fn hear(&mut self, view: &View<'_>, at: Vec2) {
        let idle = matches!(self.mood, Mood::Roam);
        if idle && self.rng.unit() < 0.35 {
            let about = at + Vec2::new(self.rng.between(-6.0, 6.0), self.rng.between(-6.0, 6.0));
            if let Some(goal) = view.paths.near(about) {
                self.set_out(view, goal, Mood::Hunt);
            }
        }
    }

    /// Who it is fighting, while in sight.
    pub fn foe(&self) -> Option<Who> {
        match self.mood {
            Mood::Fight { foe, lost: 0, .. } => Some(foe),
            _ => None,
        }
    }

    /// The keys it would press in this step.
    pub fn decide(&mut self, view: &View<'_>) -> (Moves, Hands) {
        let Some(me) = view.fighters.get(view.me) else {
            return Default::default();
        };
        if (view.now + view.me as u64).is_multiple_of(LOOK_EVERY) {
            self.look_around(view, me);
        }
        self.alarm = self
            .alarm
            .and_then(|(who, left)| Some((who, left.checked_sub(1)?)));
        match &mut self.mood {
            Mood::Fight { since, lost, .. } => {
                *since += 1;
                if *lost > 0 {
                    *lost += 1;
                }
            }
            _ => self.off = self.off.lerp(self.drift, 0.02),
        }
        let (mut moves, hands) = match self.mood {
            Mood::Fight {
                foe,
                since,
                lost,
                last,
            } => self.fight(view, me, foe, (since, lost, last)),
            mood => self.travel(view, me, mood),
        };
        Self::keep_apart(view, me, &mut moves);
        self.get_unstuck(me, &mut moves);
        (moves, hands)
    }

    // --- seeing ----------------------------------------------------------

    fn look_around(&mut self, view: &View<'_>, me: &Fighter) {
        let eye = me.body().eye();
        let mut best: Option<(f32, Who)> = None;
        let now = self.foe();
        for (who, other) in view.fighters.iter().enumerate() {
            if !view.is_foe(who) {
                continue;
            }
            let gap = other.chest() - eye;
            let far = gap.length();
            if far > self.skill.sight {
                continue;
            }
            let aside = wrap_angle(yaw_towards(to_plan(gap)) - me.body().yaw()).abs();
            let expected = self.alarm.is_some_and(|(by, _)| by == who) || now == Some(who);
            if aside > EYES && far > FELT_WITHIN && !expected {
                continue;
            }
            let solid = view.world.solid();
            if !solid.is_clear(eye, other.chest()) && !solid.is_clear(eye, other.body().eye()) {
                continue;
            }
            // Who is already in the sights stays there.
            let weight = if now == Some(who) { far * 0.6 } else { far };
            if best.is_none_or(|(least, _)| weight < least) {
                best = Some((weight, who));
            }
        }
        match (best, &mut self.mood) {
            (
                Some((_, who)),
                Mood::Fight {
                    foe, lost, last, ..
                },
            ) if *foe == who => {
                *lost = 0;
                *last = view.fighters[who].chest();
            }
            (Some((_, who)), mood) => {
                *mood = Mood::Fight {
                    foe: who,
                    since: 0,
                    lost: 0,
                    last: view.fighters[who].chest(),
                };
                self.kneels = self.rng.unit() < 0.3;
                self.burst = 0;
                self.way.clear();
                let error = self.skill.error.0;
                self.off = self.shake(error);
                self.drift = self.shake(error);
            }
            (None, Mood::Fight { lost, .. }) => *lost = (*lost).max(1),
            (None, _) => {}
        }
    }

    /// An error of the hand, somewhere in a disc.
    fn shake(&mut self, size: f32) -> Vec2 {
        let (sin, cos) = sin_cos(self.rng.between(0.0, crate::math::TAU));
        Vec2::new(cos, sin) * size * self.rng.unit().sqrt()
    }

    // --- fighting --------------------------------------------------------

    fn fight(
        &mut self,
        view: &View<'_>,
        me: &Fighter,
        foe: Who,
        (since, lost, last): (u32, u32, Vec3),
    ) -> (Moves, Hands) {
        let other = view.fighters.get(foe).filter(|other| other.is_up());
        if other.is_none() || lost > REMEMBERED {
            let goal = view.paths.near(to_plan(last)).filter(|_| other.is_some());
            self.mood = Mood::Roam;
            self.way.clear();
            self.patience = 0;
            if let Some(goal) = goal {
                self.set_out(view, goal, Mood::Hunt);
            }
            return self.travel(view, me, self.mood);
        }
        let there = other.filter(|_| lost == 0).map_or(last, Fighter::chest);
        let gap = there - me.body().eye();
        let far = gap.length();

        if me.health() < HURT && since > 20 && self.rng.unit() < 0.02 {
            self.take_shelter(view, me, there);
            if self.mood == Mood::Shelter {
                return self.travel(view, me, self.mood);
            }
        }

        let (off_yaw, off_pitch) = self.aim_at(me, gap, since);
        let moving = other.map_or(0.0, |other| other.body().speed());
        let mut moves = Moves {
            turn: off_yaw,
            tilt: off_pitch,
            ..self.dodge(view, me, gap, far)
        };
        moves.crouch = self.kneels && far > 14.0 && lost == 0;
        let mut hands = Hands {
            aim: far > AIMED_FROM,
            ..Hands::default()
        };
        // On target when the mark is about as wide as a chest.
        let wide = 0.32 / far.max(1.0) + 0.012 + moving * 0.002;
        let left = Vec2::new(off_yaw, off_pitch).length() - self.off.length();
        let ready = since > self.skill.reaction && lost < 24;
        hands.trigger = ready && left < wide.max(0.03) && self.fires(me, far);
        if me.arms().rounds() == 0 {
            hands.reload = true;
        }
        (moves, hands)
    }

    /// How to turn in this step to bring the sights on something.
    fn aim_at(&mut self, me: &Fighter, gap: Vec3, since: u32) -> (f32, f32) {
        let flat = to_plan(gap);
        let (yaw, pitch) = (yaw_towards(flat), atan2(gap.y, flat.length()));
        // The hand settles in a second or so.
        let settled = (since as f32 * DT / 1.1).min(1.0);
        let size = lerp(self.skill.error.0, self.skill.error.1, settled);
        if since.is_multiple_of(22) {
            self.drift = self.shake(size);
        }
        self.off = self.off.lerp(self.drift, 0.09);
        let kick = me.arms().recoil() * 0.75;
        let most = self.skill.turn * DT;
        let go = |gap: f32| (gap * 0.22).clamp(-most, most);
        (
            go(wrap_angle(yaw + self.off.x - kick.x - me.body().yaw())),
            go(pitch + self.off.y - kick.y - me.body().pitch()),
        )
    }

    /// Bursts, shorter from afar, with a pause between them.
    fn fires(&mut self, me: &Fighter, far: f32) -> bool {
        let spec = me.arms().held().spec();
        if spec.trigger == Trigger::Single {
            self.burst -= 1;
            if self.burst > 0 {
                return false;
            }
            self.burst = (self.rng.between(12.0, 24.0) * self.skill.rest) as i32;
            return true;
        }
        if self.burst == 0 {
            let shots = if far > 25.0 {
                self.rng.between(2.0, 4.9)
            } else {
                self.rng.between(4.0, 10.0)
            };
            self.burst = shots as i32 * spec.interval.0 as i32;
        } else if self.burst == 1 {
            self.burst = -(self.rng.between(12.0, 34.0) * self.skill.rest) as i32;
        } else {
            self.burst -= self.burst.signum();
        }
        self.burst > 0
    }

    /// Steps aside while shooting, closer or farther if it must.
    fn dodge(&mut self, view: &View<'_>, me: &Fighter, gap: Vec3, far: f32) -> Moves {
        let (mut side, left) = self.dodge;
        self.dodge.1 = left.saturating_sub(1);
        if left == 0 {
            side = [-1.0, 1.0, 0.0][self.rng.below(3).unwrap_or(2)];
            self.dodge = (side, self.rng.between(22.0, 70.0) as u32);
        }
        let towards = to_plan(gap).normalize_or_zero();
        let along = if far > COMFORT.1 {
            0.8
        } else if far < COMFORT.0 {
            -0.6
        } else {
            0.0
        };
        let wish = towards * along + right_of(towards) * side;
        let at = me.body().at();
        if wish == Vec2::ZERO
            || !view
                .paths
                .is_straight(at, me.body().feet(), at + wish.normalize_or_zero() * 1.4)
        {
            // A wall: the other way at the next chance.
            self.dodge.1 = self.dodge.1.min(6);
            return Moves::default();
        }
        walking(me, wish)
    }

    fn take_shelter(&mut self, view: &View<'_>, me: &Fighter, from: Vec3) {
        let at = me.body().at();
        for _ in 0..14 {
            let far = Vec2::new(self.rng.between(-15.0, 15.0), self.rng.between(-15.0, 15.0));
            let Some(spot) = view.paths.near(at + far) else {
                continue;
            };
            if !view
                .world
                .solid()
                .is_clear(from, view.paths.above(spot, 1.2))
            {
                self.set_out(view, spot, Mood::Shelter);
                self.patience = 60 * 5;
                return;
            }
        }
    }

    // --- going around ----------------------------------------------------

    fn set_out(&mut self, view: &View<'_>, goal: Spot, mood: Mood) {
        let here = view
            .fighters
            .get(view.me)
            .and_then(|me| view.paths.standing(me.body().at(), me.body().feet()));
        self.way = here
            .and_then(|here| view.paths.way(here, goal))
            .unwrap_or_default();
        self.next = 1;
        self.patience = 60 * 25;
        if !self.way.is_empty() {
            self.mood = mood;
        }
    }

    /// Chooses where to go: more or less towards somebody, or anywhere.
    fn wander(&mut self, view: &View<'_>, me: &Fighter) {
        let at = me.body().at();
        let foes: Vec<Who> = (0..view.fighters.len())
            .filter(|who| view.is_foe(*who))
            .collect();
        let towards = self
            .rng
            .below(foes.len() * 2)
            .and_then(|pick| foes.get(pick))
            .map(|who| view.fighters[*who].body().at());
        let mut best: Option<(f32, Spot)> = None;
        for _ in 0..8 {
            let spot = if view.wide {
                let off = Vec2::new(self.rng.between(-70.0, 70.0), self.rng.between(-70.0, 70.0));
                // Towards who one looks for, if they are far.
                let pull = towards.map_or(Vec2::ZERO, |foe| (foe - at).clamp_length_max(60.0));
                view.paths.near(at + pull + off)
            } else {
                view.paths.any(&mut self.rng)
            };
            let Some(spot) = spot else {
                continue;
            };
            let there = view.paths.at(spot);
            // Not next door, and not the other end of the city.
            let price = towards.map_or((there.distance(at) - 32.0).abs(), |foe| {
                (there.distance(foe) - 10.0).abs()
            });
            if best.is_none_or(|(least, _)| price < least) {
                best = Some((price, spot));
            }
        }
        if let Some((_, spot)) = best {
            self.set_out(view, spot, Mood::Roam);
        }
    }

    fn travel(&mut self, view: &View<'_>, me: &Fighter, mood: Mood) -> (Moves, Hands) {
        let (at, feet) = (me.body().at(), me.body().feet());
        self.patience = self.patience.saturating_sub(1);
        while self
            .way
            .get(self.next)
            .is_some_and(|spot| view.paths.at(*spot).distance_squared(at) < 0.45)
        {
            self.next += 1;
        }
        let arrived = self.next >= self.way.len();
        let hiding = mood == Mood::Shelter && me.health() < 90.0 && self.patience > 0;
        if (arrived || self.patience == 0) && !hiding {
            self.mood = Mood::Roam;
            self.wander(view, me);
        }
        // Straight to the farthest point it can walk to.
        if (view.now + view.me as u64).is_multiple_of(8) {
            let ahead = (1..=6).rev().find(|ahead| {
                self.way
                    .get(self.next + ahead)
                    .is_some_and(|spot| view.paths.is_straight(at, feet, view.paths.at(*spot)))
            });
            self.next += ahead.unwrap_or(0);
        }
        let wish = self
            .way
            .get(self.next)
            .map_or(Vec2::ZERO, |spot| view.paths.at(*spot) - at);
        let wish = wish.clamp_length_max(1.0);

        // Eyes where it goes; or towards who hurt it.
        let mut look = if wish == Vec2::ZERO {
            me.body().yaw()
        } else {
            yaw_towards(wish)
        };
        if let Some((by, _)) = self.alarm
            && let Some(by) = view.fighters.get(by)
        {
            look = yaw_towards(by.body().at() - at);
        }
        let off = wrap_angle(look - me.body().yaw());
        let most = self.skill.turn * DT;
        let mut moves = walking(me, wish);
        moves.turn = (off * 0.14).clamp(-most, most);
        moves.tilt = (-me.body().pitch() * 0.1).clamp(-most, most);
        let far = self.way.len().saturating_sub(self.next);
        // Hunters walk; who flees or crosses the city runs.
        moves.sprint = off.abs() < 0.5
            && match mood {
                Mood::Shelter => far > 1,
                Mood::Roam => far > 14,
                _ => far > 24,
            };
        moves.crouch = hiding && arrived;
        let arms = me.arms();
        let spec = arms.held().spec();
        let hands = Hands {
            reload: arms.rounds() * 5 < spec.magazine * 4 && matches!(arms.doing(), Doing::Ready),
            ..Hands::default()
        };
        (moves, hands)
    }

    /// Does not walk into the others.
    fn keep_apart(view: &View<'_>, me: &Fighter, moves: &mut Moves) {
        let at = me.body().at();
        let mut push = Vec2::ZERO;
        for (who, other) in view.fighters.iter().enumerate() {
            let gap = at - other.body().at();
            let far = gap.length();
            if who != view.me && other.is_up() && far < 1.1 {
                push += gap.normalize_or(Vec2::X) * (1.1 - far);
            }
        }
        if push != Vec2::ZERO {
            let more = walking(me, push);
            moves.forward = Axis::clamped(moves.forward.get() + more.forward.get());
            moves.strafe = Axis::clamped(moves.strafe.get() + more.strafe.get());
        }
    }

    /// Against something the lattice does not know of: jumps, then thinks
    /// again.
    fn get_unstuck(&mut self, me: &Fighter, moves: &mut Moves) {
        let wants = moves.forward.get().abs() + moves.strafe.get().abs() > 0.5;
        if !wants || me.body().speed() > 0.6 {
            self.stuck = 0;
            return;
        }
        self.stuck += 1;
        if self.stuck == 30 {
            moves.jump = true;
        } else if self.stuck > 75 {
            self.stuck = 0;
            self.way.clear();
            self.patience = 0;
            if let Mood::Hunt | Mood::Shelter = self.mood {
                self.mood = Mood::Roam;
            }
        }
    }
}

/// The keys that walk somebody in a direction of the plan.
fn walking(me: &Fighter, wish: Vec2) -> Moves {
    let ahead = facing(me.body().yaw());
    Moves {
        forward: Axis::clamped(wish.dot(ahead)),
        strafe: Axis::clamped(wish.dot(right_of(ahead))),
        ..Moves::default()
    }
}

/// What somebody prefers to carry: most the rifle.
pub fn favourite(rng: &mut DetRng) -> Gun {
    if rng.unit() < 0.2 {
        Gun::Pigna
    } else {
        Gun::Corso
    }
}
