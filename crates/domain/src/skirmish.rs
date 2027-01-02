//! The match: some fighters in an arena of the city, everybody against
//! everybody or side against side, until somebody has enough points or the
//! time is over. The first fighter is the person who plays; the others have
//! a [`Mind`].

use glam::{Vec2, Vec3};
use thiserror::Error;

use crate::around::Around;
use crate::body::{Body, Moves, RADIUS, TALL};
use crate::event::{Event, MatchEvent, PLAYER, Struck, ThingEvent, Who};
use crate::fighter::{Fighter, Zone};
use crate::math::{TAU, facing, sin_cos, to_world, yaw_towards};
use crate::mind::{self, Level, Mind, View};
use crate::nav::{Footpaths, Spot};
use crate::rng::DetRng;
use crate::solid::{Hit, Ray};
use crate::units::Ticks;
use crate::weapon::{Gun, Hands, Report};
use crate::world::{Place, World};

/// How far a shot goes, in metres.
pub const REACH: f32 = 600.0;
/// How large the arena is around its place, in metres.
pub const ARENA: f32 = 144.0;
/// How far around its place there has to be room for a good match.
const YARD: f32 = 72.0;
/// Before the clock starts.
pub const WARMUP: Ticks = Ticks::from_centis(300);
/// How long one stays down.
pub const DOWN: Ticks = Ticks::from_centis(320);
/// How long one may stay out of the arena.
pub const PATIENCE: Ticks = Ticks::from_centis(800);
/// How far a shot is heard by who may come to see.
const HEARD_WITHIN: f32 = 60.0;
/// Fewer places to walk to than this are not an arena.
const FEWEST_SPOTS: usize = 400;
/// With this many the match is a good one.
const ROOMY: usize = 2_500;
/// How far one looks before choosing where to look, in metres.
const OUTLOOK: f32 = 45.0;
/// Nobody comes back this near a foe if there is somewhere else, nor this
/// near behind the player.
const TOO_NEAR: f32 = 22.0;
const AT_THE_BACK: f32 = 55.0;

/// The most fighters in a match.
pub const MOST: usize = 12;

/// Who fights whom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    /// Everybody for themselves.
    #[default]
    Everyone,
    /// Two sides.
    Sides,
}

/// Where a match is played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Field {
    /// Around a place, [`ARENA`] metres from it.
    #[default]
    Square,
    /// The whole city: the fight goes where the player goes.
    City,
}

/// How a match is played.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    /// Who fights whom.
    pub format: Format,
    /// Where.
    pub field: Field,
    /// How many fighters, the player included: from 2 to [`MOST`].
    pub fighters: usize,
    /// How good the others are.
    pub level: Level,
    /// Points that end it.
    pub goal: u32,
    /// Time that ends it.
    pub length: Ticks,
}

impl Rules {
    /// The usual match of a format, around a place: as many as it takes to
    /// meet somebody in an arena so large.
    pub const fn usual(format: Format, level: Level) -> Self {
        let (fighters, goal) = match format {
            Format::Everyone => (10, 25),
            Format::Sides => (MOST, 50),
        };
        Self {
            format,
            field: Field::Square,
            fighters,
            level,
            goal,
            length: Ticks::from_centis(30_000),
        }
    }

    /// The same in the whole city: there they are always around the player,
    /// and fewer are enough.
    pub const fn across(format: Format, level: Level) -> Self {
        let usual = Self::usual(format, level);
        Self {
            field: Field::City,
            fighters: usual.fighters - 2,
            ..usual
        }
    }
}

/// Why there is no match somewhere.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SkirmishError {
    /// Not enough ground to run on.
    #[error("intorno a «{0}» non c'è abbastanza spazio per uno scontro")]
    TooNarrow(String),
}

/// How a fighter is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tally {
    /// Others brought down.
    pub downs: u32,
    /// Of those, with a shot in the head.
    pub heads: u32,
    /// Times it went down.
    pub falls: u32,
    /// Others brought down since it last went down.
    pub streak: u32,
}

/// Where the match is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// About to begin.
    Warmup(Ticks),
    /// Against the clock.
    Running(Ticks),
    /// It is over.
    Over,
}

/// Whether a place has room for a good match: its arena is walked until that
/// is known.
pub fn has_room(world: &World, place: &Place) -> bool {
    Footpaths::has_so_many(world, place.at, YARD, ROOMY)
}

/// See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Skirmish {
    rules: Rules,
    paths: Footpaths,
    middle: Vec2,
    fighters: Vec<Fighter>,
    /// One for each fighter but the player.
    minds: Vec<Mind>,
    sides: Vec<u8>,
    guns: Vec<Gun>,
    tallies: Vec<Tally>,
    phase: Phase,
    /// What the player can still spend out of the arena.
    leave: Ticks,
    now: u64,
    rng: DetRng,
    /// What the fighters touch of the street.
    around: Around,
    /// What the shots of the last step met of it.
    met: Vec<(Ray, Hit)>,
}

impl Skirmish {
    /// A match around a place. Slow: the arena is walked first.
    pub fn around(
        world: &World,
        place: &Place,
        rules: Rules,
        seed: u64,
    ) -> Result<Self, SkirmishError> {
        let middle = world.free_near(place.at, RADIUS, TALL);
        let paths = Footpaths::around(world, middle, ARENA);
        if paths.spots().len() < FEWEST_SPOTS {
            return Err(SkirmishError::TooNarrow(place.name.clone()));
        }
        let rules = Rules {
            field: Field::Square,
            ..rules
        };
        Ok(Self::on(world, paths, middle, rules, seed))
    }

    /// A match in the whole city: it begins at one of its places, and more of
    /// the city is walked as the player goes on.
    pub fn across(world: &World, rules: Rules, seed: u64) -> Self {
        let mut rng = DetRng::new(seed ^ 0x5EED_C17A);
        let mut places: Vec<Vec2> = world.places().iter().map(|place| place.at).collect();
        let mut from = world.start();
        // At the first of them, by chance, where there is room to run.
        while let Some(pick) = rng.below(places.len()) {
            let at = places.swap_remove(pick);
            if Footpaths::has_so_many(world, at, YARD, FEWEST_SPOTS) {
                from = at;
                break;
            }
        }
        let paths = Footpaths::open(world, from);
        let middle = paths.near(from).map_or(from, |spot| paths.at(spot));
        let rules = Rules {
            field: Field::City,
            ..rules
        };
        Self::on(world, paths, middle, rules, seed)
    }

    fn on(world: &World, paths: Footpaths, middle: Vec2, rules: Rules, seed: u64) -> Self {
        let mut rng = DetRng::new(seed);
        let count = rules.fighters.clamp(2, MOST);
        let sides = (0..count)
            .map(|who| match rules.format {
                Format::Everyone => who as u8,
                Format::Sides => (who % 2) as u8,
            })
            .collect();
        let mut seeds = || rng.next_u64();
        let minds = (1..count)
            .map(|_| Mind::new(rules.level, seeds()))
            .collect();
        let fighters = (0..count)
            .map(|_| Fighter::new(world, middle, 0.0, seeds()))
            .collect();
        let guns = (0..count)
            .map(|who| {
                if who == PLAYER {
                    Gun::Corso
                } else {
                    mind::favourite(&mut rng)
                }
            })
            .collect();
        let mut game = Self {
            rules,
            paths,
            middle,
            fighters,
            minds,
            sides,
            guns,
            tallies: vec![Tally::default(); count],
            phase: Phase::Warmup(WARMUP),
            leave: PATIENCE,
            now: 0,
            rng,
            around: Around::default(),
            met: Vec::new(),
        };
        game.line_up(world);
        game
    }

    /// The same match from the beginning.
    pub fn again(&mut self, world: &World) {
        self.tallies.fill(Tally::default());
        self.phase = Phase::Warmup(WARMUP);
        self.leave = PATIENCE;
        self.minds.iter_mut().for_each(Mind::wake);
        self.line_up(world);
    }

    /// How it is played.
    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    /// Everybody; the first is the player.
    pub fn fighters(&self) -> &[Fighter] {
        &self.fighters
    }

    /// How everybody is doing.
    pub fn tallies(&self) -> &[Tally] {
        &self.tallies
    }

    /// The side of a fighter; each its own when everybody is alone.
    pub fn side(&self, who: Who) -> u8 {
        self.sides.get(who).copied().unwrap_or(0)
    }

    /// Whether two fight on the same side.
    pub fn are_mates(&self, one: Who, other: Who) -> bool {
        self.side(one) == self.side(other)
    }

    /// Where the match is at.
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// How long the player may still stay out of the arena; `None` inside.
    pub fn leave(&self) -> Option<Ticks> {
        (self.leave < PATIENCE).then_some(self.leave)
    }

    /// The points of a side.
    pub fn points(&self, side: u8) -> u32 {
        self.tallies
            .iter()
            .zip(&self.sides)
            .filter(|(_, of)| **of == side)
            .map(|(tally, _)| tally.downs)
            .sum()
    }

    /// Everybody from the best to the worst.
    pub fn standings(&self) -> Vec<Who> {
        let mut order: Vec<Who> = (0..self.fighters.len()).collect();
        order.sort_by_key(|who| {
            let tally = self.tallies[*who];
            (core::cmp::Reverse(tally.downs), tally.falls, *who)
        });
        order
    }

    /// The side that is ahead; `None` when two are.
    pub fn leader(&self) -> Option<u8> {
        let mut sides = self.sides.clone();
        sides.sort_unstable();
        sides.dedup();
        let best = sides.iter().map(|side| self.points(*side)).max()?;
        let mut first = sides.iter().filter(|side| self.points(**side) == best);
        let leader = first.next().copied();
        leader.filter(|_| first.next().is_none())
    }

    // --- places ----------------------------------------------------------

    /// A point to put somebody at: anywhere in a square; in the city, not
    /// far from where things happen.
    fn candidate(&mut self, around: Vec2) -> Option<Spot> {
        match self.rules.field {
            Field::Square => self.paths.any(&mut self.rng),
            Field::City => {
                let (sin, cos) = sin_cos(self.rng.between(0.0, TAU));
                let far = self.rng.between(30.0, 120.0);
                self.paths.near(around + Vec2::new(cos, sin) * far)
            }
        }
    }

    /// Everybody at their first place, far from the others.
    fn line_up(&mut self, world: &World) {
        let mut taken: Vec<(Vec2, u8)> = Vec::new();
        for who in 0..self.fighters.len() {
            let side = self.side(who);
            let mut best: Option<(f32, Spot)> = None;
            for _ in 0..40 {
                let Some(spot) = self.candidate(self.middle) else {
                    continue;
                };
                let at = self.paths.at(spot);
                let price: f32 = taken
                    .iter()
                    .map(|(there, of)| {
                        let far = at.distance(*there);
                        // Near one's own, far from the others.
                        if *of == side {
                            (far - 5.0).abs()
                        } else {
                            400.0 / far.max(1.0)
                        }
                    })
                    .sum();
                if best.is_none_or(|(least, _)| price < least) {
                    best = Some((price, spot));
                }
            }
            if let Some((_, spot)) = best {
                self.put(world, who, spot);
                taken.push((self.paths.at(spot), side));
            }
        }
    }

    /// Somebody comes back where no foe sees, near none.
    fn bring_back(&mut self, world: &World, who: Who) {
        let mut best: Option<(f32, Spot)> = None;
        // In the city one comes back around the player, who is the match.
        let around = self.fighters[PLAYER].body().at();
        for _ in 0..48 {
            let Some(spot) = self.candidate(around) else {
                continue;
            };
            let at = self.paths.at(spot);
            let mut worth = 0.0_f32;
            let mut nearest = f32::MAX;
            for (other, fighter) in self.fighters.iter().enumerate() {
                if other == who || !fighter.is_up() {
                    continue;
                }
                let far = fighter.body().at().distance(at);
                if self.are_mates(who, other) {
                    worth += if far < 25.0 { 4.0 } else { 0.0 };
                    continue;
                }
                nearest = nearest.min(far);
                let eye = fighter.body().eye();
                if far < 60.0 && world.is_clear(eye, self.paths.above(spot, 1.5)) {
                    worth -= 25.0;
                }
                if far < TOO_NEAR {
                    worth -= 40.0;
                }
                // A person cannot hear them come as they hear a person:
                // nobody begins at the player's back.
                let ahead = facing(fighter.body().yaw());
                let behind = ahead.dot((at - fighter.body().at()).normalize_or_zero()) < 0.25;
                if other == PLAYER && behind && far < AT_THE_BACK {
                    worth -= 30.0;
                }
            }
            // Far enough is enough: not always at the farthest corner.
            worth += nearest.min(38.0);
            if best.is_none_or(|(most, _)| worth > most) {
                best = Some((worth, spot));
            }
        }
        if let Some((_, spot)) = best {
            self.put(world, who, spot);
        }
    }

    /// Where one looks on arriving: where there is most to see, and rather
    /// towards the middle than away from it. Never at a door.
    fn outlook(&self, world: &World, at: Vec2) -> f32 {
        let towards = yaw_towards(self.middle - at);
        let ground = world.walkable().top_support(at).height();
        let eye = to_world(at, ground + 1.6);
        let worth = |yaw: f32| {
            let ahead = facing(yaw);
            let open = Ray::new(eye, Vec3::new(ahead.x, 0.0, -ahead.y))
                .and_then(|ray| world.first_hit(&ray, OUTLOOK))
                .map_or(OUTLOOK, |hit| hit.distance);
            open + 12.0 * ahead.dot(facing(towards))
        };
        (0..16)
            .map(|turn| towards + turn as f32 * TAU / 16.0)
            .map(|yaw| (worth(yaw), yaw))
            .reduce(|best, one| if one.0 > best.0 { one } else { best })
            .map_or(towards, |(_, yaw)| yaw)
    }

    fn put(&mut self, world: &World, who: Who, spot: Spot) {
        let at = self.paths.at(spot);
        let yaw = self.outlook(world, at);
        if let Some(fighter) = self.fighters.get_mut(who) {
            fighter.come_back(world, at, yaw);
        }
        if let Some(mind) = who.checked_sub(1).and_then(|mind| self.minds.get_mut(mind)) {
            mind.wake();
        }
    }

    // --- playing ---------------------------------------------------------

    /// Advances by one step; the player asks for `moves` and `hands`.
    pub fn step(&mut self, world: &World, moves: &Moves, hands: Hands, events: &mut Vec<Event>) {
        self.now += 1;
        let player = self.fighters[PLAYER].body();
        if !player.is_ghost() {
            // The ways of the city are those of the map: a tile does not
            // depend on what was knocked over before somebody came.
            self.paths
                .follow(&world.as_built(), player.at(), player.feet());
        }
        let running = matches!(self.phase, Phase::Running(_));
        let asked = self.asked(world, moves, hands, running);
        let mut shots: Vec<(Who, Ray)> = Vec::new();
        let (mut heard, mut reports) = (Vec::new(), Vec::new());
        for (who, (moves, hands)) in asked.into_iter().enumerate() {
            let fighter = &mut self.fighters[who];
            if !fighter.is_up() {
                continue;
            }
            fighter.act(world, &moves, hands, &mut heard, &mut reports);
            events.extend(heard.drain(..).map(|stirred| Event::Body(who, stirred)));
            for report in reports.drain(..) {
                match report {
                    Report::Fired(ray) => shots.push((who, ray)),
                    other => events.push(Event::Gun(who, other)),
                }
            }
        }
        // Everybody has moved: now the shots, all at the same moment.
        for (who, ray) in shots {
            self.shoot(world, who, ray, events);
        }
        if running {
            self.watch_the_edge(events);
            self.watch_the_water(world, events);
        }
        for who in 0..self.fighters.len() {
            if self.fighters[who].rest() && self.phase != Phase::Over {
                self.bring_back(world, who);
                events.push(Event::Match(MatchEvent::Back(who)));
            }
        }
        self.keep_time(events);
    }

    /// What the last step has done to the things of the street is written in
    /// the world: to be called after every [`step`](Self::step).
    pub fn settle(&mut self, world: &mut World, events: &mut Vec<ThingEvent>) {
        let walkers: Vec<&Body> = self
            .fighters
            .iter()
            .enumerate()
            .filter(|(who, one)| *who == PLAYER || one.is_up())
            .map(|(_, one)| one.body())
            .collect();
        let met = core::mem::take(&mut self.met);
        self.around.live(world, &walkers, &met, events);
    }

    /// What everybody wants to do in this step.
    fn asked(
        &mut self,
        world: &World,
        moves: &Moves,
        hands: Hands,
        running: bool,
    ) -> Vec<(Moves, Hands)> {
        let mut asked = Vec::with_capacity(self.fighters.len());
        // Before the clock one looks around, and nothing else.
        asked.push(if running {
            (*moves, hands)
        } else {
            let look = Moves {
                turn: moves.turn,
                tilt: moves.tilt,
                ..Moves::default()
            };
            let hands = Hands {
                take: hands.take,
                aim: hands.aim,
                ..Hands::default()
            };
            (look, hands)
        });
        let mut minds = core::mem::take(&mut self.minds);
        for (index, mind) in minds.iter_mut().enumerate() {
            let me = index + 1;
            let idle = !running || !self.fighters[me].is_up();
            let mut wanted = if idle {
                Default::default()
            } else {
                mind.decide(&View {
                    world,
                    paths: &self.paths,
                    fighters: &self.fighters,
                    sides: &self.sides,
                    me,
                    now: self.now,
                    wide: self.rules.field == Field::City,
                })
            };
            let gun = self.guns[me];
            if self.fighters[me].arms().held() != gun {
                wanted.1.take = Some(gun);
            }
            asked.push(wanted);
        }
        self.minds = minds;
        asked
    }

    fn shoot(&mut self, world: &World, who: Who, ray: Ray, events: &mut Vec<Event>) {
        let wall = world.first_hit(&ray, REACH);
        let reach = wall.map_or(REACH, |hit| hit.distance);
        let met = self
            .fighters
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != who && !self.are_mates(who, *other))
            .filter_map(|(other, fighter)| {
                let (far, zone) = fighter.met_by(&ray)?;
                (far < reach).then_some((other, far, zone))
            })
            .min_by(|one, other| one.1.total_cmp(&other.1));
        let gone = met.map_or(reach, |(_, far, _)| far);
        for hit in world.things().pierced(&ray, gone) {
            events.push(Event::Thing(ThingEvent::Pierced(hit)));
            self.met.push((ray, hit));
        }
        if met.is_none()
            && let Some(hit) = wall.filter(|hit| hit.of.is_some())
        {
            self.met.push((ray, hit));
        }
        let end = met.map_or(wall.map(Struck::City), |(hit, far, zone)| {
            Some(Struck::Fighter {
                who: hit,
                at: ray.at(far),
                zone,
            })
        });
        events.push(Event::Shot { who, ray, end });
        self.tell_of_a_shot(world, who);
        if let Some((hit, far, zone)) = met {
            let gun = self.fighters[who].arms().held();
            let spec = gun.spec();
            let part = if who == PLAYER {
                1.0
            } else {
                self.rules.level.damage()
            };
            let damage = spec.damage_at(far) * zone.times(&spec) * part;
            self.hurt((hit, damage, zone), who, gun, events);
        }
    }

    fn hurt(
        &mut self,
        (who, damage, zone): (Who, f32, Zone),
        by: Who,
        gun: Gun,
        events: &mut Vec<Event>,
    ) {
        if !self.fighters[who].is_up() || self.phase == Phase::Over {
            return;
        }
        if self.fighters[who].hurt(damage, DOWN) {
            self.tallies[who].falls += 1;
            self.tallies[who].streak = 0;
            if by != who {
                let tally = &mut self.tallies[by];
                tally.downs += 1;
                tally.streak += 1;
                tally.heads += u32::from(zone == Zone::Head);
            }
            events.push(Event::Match(MatchEvent::Down { who, by, gun, zone }));
        } else {
            events.push(Event::Match(MatchEvent::Hurt { who, by, zone }));
        }
        if let Some(mind) = who.checked_sub(1).and_then(|mind| self.minds.get_mut(mind)) {
            mind.feel(by);
        }
    }

    /// Who is near enough may come to see who is shooting.
    fn tell_of_a_shot(&mut self, world: &World, who: Who) {
        // The first shot of a burst is enough.
        if !(self.now + who as u64).is_multiple_of(5) {
            return;
        }
        let at = self.fighters[who].body().at();
        let mut minds = core::mem::take(&mut self.minds);
        for (index, mind) in minds.iter_mut().enumerate() {
            let me = index + 1;
            let near = self.fighters[me].body().at().distance(at) < HEARD_WITHIN;
            if near && self.fighters[me].is_up() && !self.are_mates(me, who) {
                let view = View {
                    world,
                    paths: &self.paths,
                    fighters: &self.fighters,
                    sides: &self.sides,
                    me,
                    now: self.now,
                    wide: self.rules.field == Field::City,
                };
                mind.hear(&view, at);
            }
        }
        self.minds = minds;
    }

    /// The player comes back inside, or goes down.
    /// Who falls in a river does not come out.
    fn watch_the_water(&mut self, world: &World, events: &mut Vec<Event>) {
        for who in 0..self.fighters.len() {
            let one = &self.fighters[who];
            if one.is_up() && world.is_sunk(one.body()) {
                let gun = one.arms().held();
                self.hurt((who, f32::MAX, Zone::Trunk), who, gun, events);
            }
        }
    }

    fn watch_the_edge(&mut self, events: &mut Vec<Event>) {
        let player = &self.fighters[PLAYER];
        let fenced = self.rules.field == Field::Square && !player.body().is_ghost();
        let out = fenced && player.body().at().distance(self.middle) > ARENA + 6.0;
        if !out || !player.is_up() {
            self.leave = PATIENCE;
        } else if let Some(left) = self.leave.less_one() {
            self.leave = left;
        } else {
            self.leave = PATIENCE;
            let gun = self.fighters[PLAYER].arms().held();
            self.hurt((PLAYER, f32::MAX, Zone::Trunk), PLAYER, gun, events);
        }
    }

    fn keep_time(&mut self, events: &mut Vec<Event>) {
        self.phase = match self.phase {
            Phase::Warmup(left) => left.less_one().map_or_else(
                || {
                    events.push(Event::Match(MatchEvent::Started));
                    Phase::Running(self.rules.length)
                },
                Phase::Warmup,
            ),
            Phase::Running(left) => {
                let most = self.sides.iter().map(|side| self.points(*side)).max();
                let won = most.is_some_and(|most| most >= self.rules.goal);
                match left.less_one() {
                    Some(left) if !won => Phase::Running(left),
                    _ => {
                        events.push(Event::Match(MatchEvent::Over));
                        Phase::Over
                    }
                }
            }
            Phase::Over => Phase::Over,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::units::TICK_RATE;

    fn game(format: Format, level: Level, seed: u64) -> (World, Skirmish) {
        let world = fixtures::world();
        let place = world.places()[0].clone();
        let rules = Rules::usual(format, level);
        let game = Skirmish::around(&world, &place, rules, seed).expect("a match");
        (world, game)
    }

    fn play(game: &mut Skirmish, world: &World, seconds: u32) -> Vec<Event> {
        let mut events = Vec::new();
        for _ in 0..seconds * TICK_RATE {
            game.step(world, &Moves::default(), Hands::default(), &mut events);
        }
        events
    }

    fn downs(events: &[Event]) -> usize {
        let down = |event: &&Event| matches!(event, Event::Match(MatchEvent::Down { .. }));
        events.iter().filter(down).count()
    }

    #[test]
    fn they_look_for_each_other_and_somebody_wins() {
        let (world, mut game) = game(Format::Everyone, Level::Normal, 3);
        let events = play(&mut game, &world, 60);
        assert!(downs(&events) >= 5, "{} in a minute", downs(&events));
        let falls: u32 = game.tallies().iter().map(|tally| tally.falls).sum();
        assert_eq!(falls as usize, downs(&events));
        play(&mut game, &world, 60 * 5);
        assert_eq!(game.phase(), Phase::Over);
        let best = game.standings()[0];
        assert!(game.tallies()[best].downs > 0);
        let still = play(&mut game, &world, 5);
        assert_eq!(downs(&still), 0, "it is over");
        game.again(&world);
        assert!(matches!(game.phase(), Phase::Warmup(_)));
        assert_eq!(game.points(0), 0);
    }

    /// Among tables, bins and signs they fight as they do in an empty square:
    /// nobody is held by a chair.
    #[test]
    fn they_fight_among_the_things_of_the_street() {
        let mut samples = fixtures::bar(Vec2::new(-16.0, -10.0), 7, 6);
        for at in 0..12 {
            let kind = ["cassonetto", "cartello", "lampione", "vaso"][at % 4];
            let around = facing(at as f32 * TAU / 12.0) * 21.0;
            samples.push(fixtures::sample(kind, around + Vec2::new(2.0, 1.0)));
        }
        let held = |samples: &[fixtures::Sample]| {
            let mut world = fixtures::furnished(fixtures::world(), samples);
            let place = world.places()[0].clone();
            let rules = Rules::usual(Format::Everyone, Level::Normal);
            let mut game = Skirmish::around(&world, &place, rules, 5).expect("a match");
            let (mut events, mut things) = (Vec::new(), Vec::new());
            // For how long each has wanted to go and has not gone anywhere.
            let mut still = [(Vec2::ZERO, 0_u32); MOST];
            let mut longest = 0;
            for _ in 0..3 * 60 * TICK_RATE {
                game.step(&world, &Moves::default(), Hands::default(), &mut events);
                game.settle(&mut world, &mut things);
                for (one, still) in game.fighters.iter().zip(&mut still).skip(1) {
                    let body = one.body();
                    let leans = body.lean().length() > 1.0;
                    if !one.is_up() || body.at().distance(still.0) > 1.0 {
                        *still = (body.at(), 0);
                    } else {
                        still.1 += u32::from(leans);
                    }
                    longest = longest.max(still.1);
                }
            }
            (longest, downs(&events), world.things().away().len())
        };
        let (longest, fallen, moved) = held(&samples);
        let (alone, others, _) = held(&[]);
        println!(
            "held {longest} steps against {alone}, {fallen} downs against {others}, {moved} things moved"
        );
        assert!(fallen >= 5 && moved > 3, "{fallen} {moved}");
        assert!(longest < 3 * TICK_RATE, "held for {longest} steps");
    }

    #[test]
    fn the_arena_ends_twice_as_far_as_it_did() {
        let (world, mut game) = game(Format::Everyone, Level::Easy, 1);
        play(&mut game, &world, 4);
        for (far, out) in [(140.0, false), (149.0, false), (151.0, true)] {
            game.fighters[PLAYER] = Fighter::new(&world, Vec2::ZERO, 0.0, 1);
            (game.middle, game.leave) = (Vec2::new(far, 0.0), PATIENCE);
            let (moves, hands) = (Moves::default(), Hands::default());
            game.step(&world, &moves, hands, &mut Vec::new());
            assert_eq!(game.leave().is_some(), out, "{far} m");
        }
    }

    #[test]
    fn in_the_city_the_match_is_around_the_player() {
        let world = fixtures::world();
        let rules = Rules::usual(Format::Everyone, Level::Normal);
        let mut game = Skirmish::across(&world, rules, 6);
        assert_eq!(game.rules().field, Field::City);
        let events = play(&mut game, &world, 60);
        assert!(downs(&events) >= 3, "{} in a minute", downs(&events));
        // No edge to leave.
        game.middle = Vec2::new(900.0, 0.0);
        play(&mut game, &world, 12);
        assert_eq!(game.leave(), None);
    }

    #[test]
    fn nobody_comes_back_at_the_players_shoulders() {
        let world = fixtures::world();
        let rules = Rules::usual(Format::Everyone, Level::Normal);
        let mut game = Skirmish::across(&world, rules, 11);
        // The player in a corner of the yard, that looks to its middle.
        let corner = Vec2::new(-24.0, -14.0);
        let looks = yaw_towards(-corner);
        game.fighters[PLAYER] = Fighter::new(&world, corner, looks, 1);
        let (mut near, mut behind) = (0, 0);
        for _ in 0..300 {
            game.bring_back(&world, 1);
            let gap = game.fighters[1].body().at() - corner;
            near += u32::from(gap.length() < 15.0);
            behind += u32::from(gap.normalize().dot(facing(looks)) < 0.0);
        }
        assert!(near <= 3 && behind <= 6, "{near} near, {behind} behind");
    }

    #[test]
    fn nobody_arrives_looking_at_a_wall() {
        let (world, game) = game(Format::Everyone, Level::Normal, 4);
        // Two metres from the front of the house, the middle beyond it.
        let mut game = game;
        game.middle = Vec2::new(25.0, 0.0);
        let at = Vec2::new(8.0, 0.0);
        let ahead = facing(game.outlook(&world, at));
        assert!(ahead.x < 0.3, "{ahead}");
    }

    #[test]
    fn nobody_shoots_their_own_side() {
        let (world, mut game) = game(Format::Sides, Level::Hard, 8);
        let mut some = 0;
        for event in play(&mut game, &world, 90) {
            if let Event::Match(MatchEvent::Down { who, by, .. }) = event {
                assert!(!game.are_mates(who, by), "{by} shot {who}");
                some += 1;
            }
        }
        assert!(some > 5);
        assert_eq!(game.points(0) + game.points(1), some);
    }

    #[test]
    fn before_the_clock_nobody_moves_and_everybody_is_apart() {
        let (world, mut game) = game(Format::Everyone, Level::Normal, 5);
        let before: Vec<Vec2> = game.fighters().iter().map(|one| one.body().at()).collect();
        for (one, at) in before.iter().enumerate() {
            for other in &before[one + 1..] {
                assert!(at.distance(*other) > 5.0, "{at} {other}");
            }
        }
        play(&mut game, &world, 2);
        let after: Vec<Vec2> = game.fighters().iter().map(|one| one.body().at()).collect();
        assert_eq!(before, after);
    }

    /// How long one who stands still in the open lasts against one of them,
    /// in seconds, on the average.
    fn lasts(level: Level) -> f32 {
        let seeds = 24;
        let total: u32 = (0..seeds)
            .map(|seed| {
                let (world, mut game) = game(Format::Everyone, level, seed);
                game.fighters.truncate(2);
                game.phase = Phase::Running(Ticks(120 * TICK_RATE));
                let mut steps = 0;
                // Seen from in front, at eighteen metres.
                game.fighters[PLAYER] = Fighter::new(&world, Vec2::ZERO, 0.0, seed);
                let there = Vec2::new(0.0, -18.0);
                game.fighters[1] = Fighter::new(&world, there, 0.0, seed);
                game.minds.truncate(1);
                while game.tallies[PLAYER].falls == 0 && steps < 60 * TICK_RATE {
                    game.step(&world, &Moves::default(), Hands::default(), &mut Vec::new());
                    steps += 1;
                }
                steps
            })
            .sum();
        total as f32 / (seeds as u32 * TICK_RATE) as f32
    }

    #[test]
    fn an_easy_opponent_leaves_the_time_to_answer() {
        let [easy, normal, hard] = [Level::Easy, Level::Normal, Level::Hard].map(lasts);
        println!("easy {easy:.1} s, normal {normal:.1} s, hard {hard:.1} s");
        assert!(easy > 9.0 && normal > 4.0 && hard > 1.5);
        assert!(easy > normal && normal > hard);
    }

    #[test]
    fn a_harder_level_hurts_the_player_more() {
        let falls = |level| {
            (0..4)
                .map(|seed| {
                    let (world, mut game) = game(Format::Everyone, level, seed);
                    play(&mut game, &world, 40);
                    game.tallies()[PLAYER].falls
                })
                .sum::<u32>()
        };
        let (easy, hard) = (falls(Level::Easy), falls(Level::Hard));
        assert!(hard > easy, "easy {easy}, hard {hard}");
    }

    #[test]
    fn who_leaves_the_arena_goes_down_after_a_while() {
        let (world, mut game) = game(Format::Everyone, Level::Easy, 1);
        play(&mut game, &world, 4);
        game.middle = Vec2::new(500.0, 0.0);
        let mut events = Vec::new();
        while game.tallies[PLAYER].falls == 0 {
            game.step(&world, &Moves::default(), Hands::default(), &mut events);
            assert!(game.now < 3000);
        }
        assert!(
            events
                .iter()
                .any(|event| matches!(event, Event::Match(MatchEvent::Down { who: PLAYER, .. })))
        );
    }

    #[test]
    fn who_falls_in_the_water_goes_down_and_comes_back() {
        let (world, mut game) = game(Format::Everyone, Level::Easy, 2);
        play(&mut game, &world, 4);
        game.fighters[PLAYER] = Fighter::new(&world, fixtures::POND_AT, 0.0, 1);
        let falls = game.tallies[PLAYER].falls;
        play(&mut game, &world, 2);
        assert_eq!(game.tallies[PLAYER].falls, falls + 1);
        play(&mut game, &world, 6);
        assert!(!world.is_sunk(game.fighters[PLAYER].body()));
    }

    #[test]
    fn the_same_seed_gives_the_same_match() {
        let run = || {
            let (world, mut game) = game(Format::Sides, Level::Normal, 21);
            play(&mut game, &world, 45);
            (game.fighters().to_vec(), game.tallies().to_vec())
        };
        assert_eq!(run(), run());
    }
}
