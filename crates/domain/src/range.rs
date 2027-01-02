//! The shooting range: the first game mode, in a square of the city.
//!
//! Until one starts it is practice: every target is up and comes up again.
//! A run is a countdown, then one minute with a few targets up at a time,
//! each only for a while.

use glam::Vec2;
use thiserror::Error;

use crate::body::{RADIUS, TALL};
use crate::math::{facing, right_of, to_world, wrap_angle, yaw_towards};
use crate::rng::DetRng;
use crate::solid::Ray;
use crate::target::{HEAD, Part, Pose, Post, Target};
use crate::units::Ticks;
use crate::weapon::Spec;
use crate::world::{Place, World};

/// Before a run.
pub const COUNTDOWN: Ticks = Ticks::from_centis(300);
/// How long a run is.
pub const RUN: Ticks = Ticks::from_centis(6000);
/// Targets up at the same time during a run.
const AT_ONCE: usize = 3;
/// How long a target stays up during a run.
const PATIENCE: Ticks = Ticks::from_centis(350);
/// How long a target lies in practice before it comes up again.
const REST: Ticks = Ticks::from_centis(200);
/// Points for a target, and more for one finished with a shot in the head.
const POINTS: u32 = 100;
const HEAD_POINTS: u32 = 50;
/// How far from the shooter targets stand, and how many in each band.
const BANDS: [(f32, f32, usize); 3] = [(7.0, 16.0, 4), (16.0, 30.0, 5), (30.0, 52.0, 5)];
/// Metres between two targets.
const APART: f32 = 3.5;
/// Fewer targets than this are not a range.
const FEWEST: usize = 5;
/// Every so many posts, one moves this far to each side.
const MOVING_EVERY: usize = 3;
const TRACK: f32 = 1.5;
/// Targets stand in front of who arrives: this far to each side, in radians.
const ARC: f32 = 1.3;

/// Why there is no range somewhere.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RangeError {
    /// Not enough free ground in sight.
    #[error("intorno a «{place}» c'è posto in vista solo per {found} bersagli")]
    TooFewPosts {
        /// Around what.
        place: String,
        /// How many fit.
        found: usize,
    },
}

/// How a run went, or is going.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Score {
    /// Points.
    pub points: u32,
    /// Targets brought down.
    pub downed: u32,
    /// Of those, with a shot in the head.
    pub heads: u32,
    /// Shots fired.
    pub shots: u32,
    /// Shots that hit a target.
    pub hits: u32,
}

impl Score {
    /// Which part of the shots hit, in hundredths; `None` without shots.
    pub fn accuracy(&self) -> Option<u32> {
        (self.shots > 0).then(|| self.hits * 100 / self.shots)
    }
}

/// Where the range is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Shooting for its own sake.
    Practice,
    /// About to begin.
    Countdown(Ticks),
    /// Against the clock.
    Running(Ticks, Score),
    /// It is over: practice again, with the result to look at.
    Over(Score),
}

/// What happened at the range in a step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RangeEvent {
    /// The countdown started.
    CountdownStarted,
    /// The clock started.
    Started,
    /// The minute is over.
    Ended(Score),
    /// A shot hit a target.
    TargetHit {
        /// Which.
        target: usize,
        /// Where of it.
        part: Part,
        /// Whether that brought it down.
        down: bool,
    },
}

/// See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Range {
    targets: Vec<Target>,
    /// How long each has been as it is.
    since: Vec<u32>,
    phase: Phase,
    rng: DetRng,
    /// Where one shoots from, and which way one looks.
    stand: (Vec2, f32),
}

impl Range {
    /// Lays a range in front of who arrives at a place: posts on free ground,
    /// in sight, near and far.
    pub fn around(world: &World, place: &Place, seed: u64) -> Result<Self, RangeError> {
        let mut rng = DetRng::new(seed);
        let stand = world.free_near(place.seen_from, RADIUS, TALL);
        let yaw = place.yaw;
        let eye = to_world(
            stand,
            world.walkable().top_support(stand).height() + TALL - 0.12,
        );
        let mut posts: Vec<Post> = Vec::new();
        for (near, far, wanted) in BANDS {
            let mut spots: Vec<Vec2> = world
                .walkable()
                .free_places()
                .near(stand, far)
                .filter(|at| at.distance(stand) >= near)
                .filter(|at| wrap_angle(yaw_towards(*at - stand) - yaw).abs() <= ARC)
                .collect();
            let enough = posts.len() + wanted;
            while posts.len() < enough {
                let Some(pick) = rng.below(spots.len()) else {
                    break;
                };
                let at = spots.swap_remove(pick);
                let apart = posts.iter().all(|post| post.at.distance(at) >= APART);
                if !apart || !world.is_free(at, RADIUS, TALL) {
                    continue;
                }
                let base = world.walkable().top_support(at).height();
                let base = world.footing(at, base).height;
                let in_sight = [0.7, HEAD.0]
                    .into_iter()
                    .all(|up| world.is_clear(eye, to_world(at, base + up)));
                if in_sight {
                    let yaw = yaw_towards(stand - at);
                    let moves = posts.len() % MOVING_EVERY == MOVING_EVERY - 1
                        && Self::can_move(world, at, yaw, base);
                    posts.push(Post {
                        at,
                        base,
                        yaw,
                        track: if moves { TRACK } else { 0.0 },
                    });
                }
            }
        }
        if posts.len() < FEWEST {
            return Err(RangeError::TooFewPosts {
                place: place.name.clone(),
                found: posts.len(),
            });
        }
        let mut targets: Vec<Target> = posts.into_iter().map(Target::lying).collect();
        targets.iter_mut().for_each(Target::raise);
        Ok(Self {
            since: vec![0; targets.len()],
            targets,
            phase: Phase::Practice,
            rng,
            stand: (stand, yaw),
        })
    }

    /// Whether a target may go back and forth here, on level ground.
    fn can_move(world: &World, at: Vec2, yaw: f32, base: f32) -> bool {
        let side = right_of(facing(yaw));
        [-1.0, -0.5, 0.5, 1.0].into_iter().all(|part| {
            let there = at + side * TRACK * part;
            let height = world.walkable().top_support(there).height();
            world.is_free(there, RADIUS, TALL) && (height - base).abs() < 0.15
        })
    }

    /// Where one shoots from, and which way one looks.
    pub fn stand(&self) -> (Vec2, f32) {
        self.stand
    }

    /// The targets.
    pub fn targets(&self) -> &[Target] {
        &self.targets
    }

    /// Where the range is at.
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Starts a run; asked during one, goes back to practice.
    pub fn toggle(&mut self, events: &mut Vec<RangeEvent>) {
        self.phase = match self.phase {
            Phase::Practice | Phase::Over(_) => {
                self.targets.iter_mut().for_each(Target::lower);
                events.push(RangeEvent::CountdownStarted);
                Phase::Countdown(COUNTDOWN)
            }
            Phase::Countdown(_) | Phase::Running(..) => Phase::Practice,
        };
    }

    /// Advances by one step.
    pub fn step(&mut self, events: &mut Vec<RangeEvent>) {
        for (target, since) in self.targets.iter_mut().zip(&mut self.since) {
            let before = target.pose();
            target.step();
            let same = core::mem::discriminant(&before) == core::mem::discriminant(&target.pose());
            *since = if same { since.saturating_add(1) } else { 0 };
        }
        self.phase = match self.phase {
            Phase::Countdown(left) => {
                if let Some(left) = left.less_one() {
                    Phase::Countdown(left)
                } else {
                    events.push(RangeEvent::Started);
                    Phase::Running(RUN, Score::default())
                }
            }
            Phase::Running(left, score) => {
                self.keep_some_up();
                if let Some(left) = left.less_one() {
                    Phase::Running(left, score)
                } else {
                    events.push(RangeEvent::Ended(score));
                    Phase::Over(score)
                }
            }
            idle => {
                for (target, since) in self.targets.iter_mut().zip(&self.since) {
                    if *since >= REST.0 {
                        target.raise();
                    }
                }
                idle
            }
        };
    }

    /// During a run: lets down who has waited enough, brings up others.
    fn keep_some_up(&mut self) {
        for (target, since) in self.targets.iter_mut().zip(&self.since) {
            if matches!(target.pose(), Pose::Up(_)) && *since >= PATIENCE.0 {
                target.lower();
            }
        }
        let standing = |target: &&Target| matches!(target.pose(), Pose::Up(_) | Pose::Rising(_));
        let mut up = self.targets.iter().filter(standing).count();
        while up < AT_ONCE {
            // Who has just gone down rests for a moment: never the same twice.
            let lying: Vec<usize> = (0..self.targets.len())
                .filter(|index| {
                    self.targets[*index].pose() == Pose::Down && self.since[*index] > 20
                })
                .collect();
            let Some(pick) = self.rng.below(lying.len()) else {
                break;
            };
            self.targets[lying[pick]].raise();
            up += 1;
        }
    }

    /// A shot was fired: it may count, whatever it hits.
    pub fn count_shot(&mut self) {
        if let Phase::Running(_, score) = &mut self.phase {
            score.shots += 1;
        }
    }

    /// The first target a ray meets within `reach`: which, how far, where.
    pub fn first_met(&self, ray: &Ray, reach: f32, now: u64) -> Option<(usize, f32, Part)> {
        self.targets
            .iter()
            .enumerate()
            .filter_map(|(index, target)| {
                target
                    .met_by(ray, now)
                    .map(|(distance, part)| (index, distance, part))
            })
            .filter(|(_, distance, _)| *distance < reach)
            .min_by(|one, other| one.1.total_cmp(&other.1))
    }

    /// A shot of this gun arrived on a target from this far.
    pub fn strike(
        &mut self,
        (index, distance, part): (usize, f32, Part),
        spec: &Spec,
        events: &mut Vec<RangeEvent>,
    ) {
        let Some(target) = self.targets.get_mut(index) else {
            return;
        };
        let times = if part == Part::Head { spec.head } else { 1.0 };
        let down = target.hurt(spec.damage_at(distance) * times);
        if let Phase::Running(_, score) = &mut self.phase {
            score.hits += 1;
            if down {
                score.downed += 1;
                score.points += POINTS;
                if part == Part::Head {
                    score.heads += 1;
                    score.points += HEAD_POINTS;
                }
            }
        }
        events.push(RangeEvent::TargetHit {
            target: index,
            part,
            down,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::weapon::Gun;

    fn range() -> (World, Range) {
        let world = fixtures::world();
        let place = world.place("Piazza di prova").expect("the place").clone();
        let range = Range::around(&world, &place, 3).expect("a range");
        (world, range)
    }

    fn steps(range: &mut Range, count: u32) -> Vec<RangeEvent> {
        let mut events = Vec::new();
        for _ in 0..count {
            range.step(&mut events);
        }
        events
    }

    fn up(range: &Range) -> usize {
        range
            .targets()
            .iter()
            .filter(|target| matches!(target.pose(), Pose::Up(_)))
            .count()
    }

    #[test]
    fn targets_stand_free_in_sight_and_apart() {
        let (world, range) = range();
        let (stand, _) = range.stand();
        let eye = to_world(stand, 1.68);
        assert!(range.targets().len() >= 10, "{}", range.targets().len());
        for (index, target) in range.targets().iter().enumerate() {
            let post = target.post;
            assert!(world.is_free(post.at, RADIUS, TALL));
            assert!(world.is_clear(eye, to_world(post.at, post.base + 1.0)));
            assert!(facing(post.yaw).dot((stand - post.at).normalize()) > 0.99);
            let others = &range.targets()[index + 1..];
            assert!(
                others
                    .iter()
                    .all(|other| other.post.at.distance(post.at) >= APART)
            );
        }
    }

    #[test]
    fn nowhere_to_stand_is_said() {
        let world = fixtures::world();
        let far = Place {
            name: "Mare".to_owned(),
            kind: crate::world::PlaceKind::Other,
            at: Vec2::splat(9000.0),
            seen_from: Vec2::splat(9010.0),
            yaw: 0.0,
        };
        let error = Range::around(&world, &far, 3).expect_err("no range at sea");
        assert_eq!(
            error,
            RangeError::TooFewPosts {
                place: "Mare".to_owned(),
                found: 0
            }
        );
    }

    #[test]
    fn a_run_goes_from_the_countdown_to_the_result() {
        let (_, mut range) = range();
        steps(&mut range, 60);
        assert_eq!(up(&range), range.targets().len(), "practice: all up");
        let mut events = Vec::new();
        range.toggle(&mut events);
        assert_eq!(events, [RangeEvent::CountdownStarted]);
        assert_eq!(steps(&mut range, COUNTDOWN.0), [RangeEvent::Started]);
        assert_eq!(up(&range), 0);
        for _ in 0..RUN.0 - 1 {
            steps(&mut range, 1);
            assert!(up(&range) <= AT_ONCE);
        }
        assert_eq!(steps(&mut range, 1), [RangeEvent::Ended(Score::default())]);
        assert_eq!(range.phase(), Phase::Over(Score::default()));
    }

    #[test]
    fn hits_are_counted_only_in_a_run_and_heads_are_worth_more() {
        let (_, mut range) = range();
        let mut events = Vec::new();
        let spec = Gun::Corso.spec();
        steps(&mut range, 60);
        range.count_shot();
        range.strike((0, 10.0, Part::Head), &spec, &mut events);
        assert_eq!(
            events,
            [RangeEvent::TargetHit {
                target: 0,
                part: Part::Head,
                down: true
            }]
        );
        assert_eq!(range.phase(), Phase::Practice);
        range.toggle(&mut events);
        steps(&mut range, COUNTDOWN.0 + 60);
        let standing = |range: &Range| {
            range
                .targets()
                .iter()
                .position(|target| matches!(target.pose(), Pose::Up(_)))
        };
        let first = standing(&range).expect("someone is up");
        for _ in 0..3 {
            range.count_shot();
            range.strike((first, 10.0, Part::Torso), &spec, &mut events);
        }
        let second = standing(&range).expect("someone is up");
        range.count_shot();
        range.strike((second, 10.0, Part::Head), &spec, &mut events);
        range.count_shot();
        let Phase::Running(_, score) = range.phase() else {
            panic!("still running")
        };
        let expected = Score {
            points: 250,
            downed: 2,
            heads: 1,
            shots: 5,
            hits: 4,
        };
        assert_eq!((score, score.accuracy()), (expected, Some(80)));
        assert_eq!(Score::default().accuracy(), None);
    }

    #[test]
    fn the_same_seed_lays_the_same_range() {
        let posts = |range: Range| range.targets().iter().map(|t| t.post).collect::<Vec<_>>();
        assert_eq!(posts(range().1), posts(range().1));
    }
}
