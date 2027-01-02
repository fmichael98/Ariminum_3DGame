//! The game in progress: a city, and somebody who plays in it at one of its
//! modes.
//!
//! It advances one step at a time from the [`Input`] of that step and says
//! what happened ([`Event`]): views, sounds and one day the network only
//! read events and state. Same city, seed and inputs: same game.

use std::sync::Arc;

use game_domain::around::Around;
use game_domain::body::{Body, Moves, RADIUS, TALL};
use game_domain::car::Pedals;
use game_domain::car::tuning::Tuning;
use game_domain::drive::{Drive, DriveError};
use game_domain::event::PLAYER;
pub use game_domain::event::{Event, MatchEvent, Struck, ThingEvent, Who};
use game_domain::fighter::Fighter;
use game_domain::math::to_plan;
use game_domain::range::{Phase, Range, RangeError, RangeEvent};
use game_domain::skirmish::{self, Field, REACH, Rules, Skirmish, SkirmishError};
use game_domain::solid::{Hit, Ray};
use game_domain::weapon::{Arms, Gun, Hands, Report};
use game_domain::world::{Place, PlaceKind, World};
use glam::Vec2;
use thiserror::Error;

use crate::atlas::{Berth, Stand};
use crate::parallel;
use crate::reel::{Act, Reel, Tape};

/// What the player asks for in one step.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Input {
    /// Legs and neck.
    pub moves: Moves,
    /// Hands.
    pub hands: Hands,
    /// Hands and feet, in a car.
    pub pedals: Pedals,
    /// Start a run at the range, or leave it; play again when a match is over.
    pub start: bool,
    /// At the range, or on a walk: go back to where one began; in a car: be
    /// put back on the road.
    pub back: bool,
}

/// What is played.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Targets, alone.
    Range,
    /// Against opponents, by these rules.
    Skirmish(Rules),
    /// Around the city in a car.
    Drive,
    /// Around the city on foot, with nothing in the hands and nobody against.
    Walk,
}

/// Where a game begins.
#[derive(Debug, Clone, PartialEq)]
pub enum Whence {
    /// At a place of the map, by its name.
    Place(String),
    /// Anywhere: the whole city.
    Everywhere,
    /// At a place of one's own.
    Mine(Berth),
}

impl From<&str> for Whence {
    fn from(name: &str) -> Self {
        Self::Place(name.to_owned())
    }
}

/// How near two places are that would share most of their arena, in metres.
const SAME_ARENA: f32 = 58.0;

/// The names of the places with room for a match, in the order of the map;
/// of those that would share most of their arena only the first.
pub fn arenas(world: &World) -> Vec<String> {
    let named = |place: &&Place| place.kind != PlaceKind::Other;
    let places: Vec<&Place> = world.places().iter().filter(named).collect();
    let roomy = parallel::each(&places, |place| skirmish::has_room(world, place));
    let mut chosen: Vec<&Place> = Vec::new();
    for (place, roomy) in places.into_iter().zip(roomy) {
        let near = |other: &&Place| other.at.distance(place.at) < SAME_ARENA;
        if roomy && !chosen.iter().any(near) {
            chosen.push(place);
        }
    }
    chosen.into_iter().map(|place| place.name.clone()).collect()
}

/// Why a game does not begin.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BeginError {
    /// The map has no place with that name.
    #[error("la mappa non ha un luogo che si chiama «{0}»")]
    NoSuchPlace(String),
    /// There is no room for a range there.
    #[error(transparent)]
    Range(#[from] RangeError),
    /// There is no room for a match there.
    #[error(transparent)]
    Skirmish(#[from] SkirmishError),
    /// There is no street there.
    #[error(transparent)]
    Drive(#[from] DriveError),
}

#[derive(Debug, Clone)]
enum Game {
    Range {
        me: Fighter,
        range: Range,
        /// What one touches of the street.
        around: Box<Around>,
    },
    Skirmish(Box<Skirmish>),
    /// Who drives is where the car is.
    Drive {
        me: Fighter,
        drive: Box<Drive>,
        /// The last moments, written down; `None` when it is a tape that
        /// drives.
        reel: Option<Reel>,
    },
    Walk {
        me: Fighter,
        /// Where one began.
        from: Stand,
        around: Box<Around>,
    },
}

/// See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Session {
    /// The city as the map has it, for the next game.
    town: Arc<World>,
    /// The same, with its things as this game has left them.
    world: World,
    game: Game,
    /// Steps since the beginning.
    now: u64,
    events: Vec<Event>,
}

impl Session {
    /// A game of a mode, from somewhere.
    pub fn begin(
        world: Arc<World>,
        whence: impl Into<Whence>,
        mode: Mode,
        seed: u64,
    ) -> Result<Self, BeginError> {
        let whence = whence.into();
        let place = Self::place_of(&world, &whence)?;
        let game = match mode {
            Mode::Range => Self::range_at(&world, &place, seed)?,
            Mode::Drive => {
                let drive = match &whence {
                    Whence::Mine(_) => Drive::just_there(&world, &place.name, place.at, place.yaw)?,
                    _ => Drive::from(&world, &place.name, place.seen_from, place.yaw)?,
                };
                let car = drive.car();
                Game::Drive {
                    me: Fighter::new(&world, car.at(), car.yaw(), seed),
                    drive: Box::new(drive),
                    reel: Some(Reel::default()),
                }
            }
            Mode::Walk => Self::walk_from(&world, &whence, &place, seed),
            Mode::Skirmish(rules) if rules.field == Field::City => {
                Game::Skirmish(Box::new(Skirmish::across(&world, rules, seed)))
            }
            Mode::Skirmish(rules) => {
                Game::Skirmish(Box::new(Skirmish::around(&world, &place, rules, seed)?))
            }
        };
        Ok(Self {
            game,
            now: 0,
            events: Vec::new(),
            world: world.as_built(),
            town: world,
        })
    }

    /// The place one begins at. Of a whole city, the first will do.
    fn place_of(world: &World, whence: &Whence) -> Result<Place, BeginError> {
        let nowhere = |name: &str| BeginError::NoSuchPlace(name.to_owned());
        match whence {
            Whence::Place(name) => world.place(name).cloned().ok_or_else(|| nowhere(name)),
            Whence::Everywhere => {
                let first = world.places().first().cloned();
                first.ok_or_else(|| nowhere("Rimini"))
            }
            Whence::Mine(berth) => {
                let (name, stand) = (berth.name(), berth.stand());
                let there = world.holds(stand.at).then(|| Place {
                    name: name.to_owned(),
                    kind: PlaceKind::Other,
                    at: stand.at,
                    seen_from: stand.at,
                    yaw: stand.yaw,
                });
                there.ok_or_else(|| nowhere(name))
            }
        }
    }

    /// A shooting range at a named place.
    pub fn at_the_range(world: Arc<World>, place: &str, seed: u64) -> Result<Self, BeginError> {
        Self::begin(world, place, Mode::Range, seed)
    }

    fn range_at(world: &World, place: &Place, seed: u64) -> Result<Game, BeginError> {
        let range = Range::around(world, place, seed)?;
        let (stand, yaw) = range.stand();
        Ok(Game::Range {
            me: Fighter::new(world, stand, yaw, seed),
            range,
            around: Box::default(),
        })
    }

    fn walk_from(world: &World, whence: &Whence, place: &Place, seed: u64) -> Game {
        let from = if let Whence::Mine(berth) = whence {
            berth.stand()
        } else {
            let at = world.free_near(place.seen_from, RADIUS, TALL);
            Stand {
                at,
                height: world.top_support(at).height(),
                yaw: place.yaw,
            }
        };
        let mut me = Fighter::new(world, from.at, from.yaw, seed);
        me.stand_on(world, from.at, from.height, from.yaw);
        Game::Walk {
            me,
            from,
            around: Box::default(),
        }
    }

    /// The city.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// The same city, whole again, to begin another game in.
    pub fn share_world(&self) -> Arc<World> {
        Arc::clone(&self.town)
    }

    /// Everybody in the game; the first is the player.
    pub fn fighters(&self) -> &[Fighter] {
        match &self.game {
            Game::Range { me, .. } | Game::Drive { me, .. } | Game::Walk { me, .. } => {
                core::slice::from_ref(me)
            }
            Game::Skirmish(game) => game.fighters(),
        }
    }

    /// The player.
    pub fn player(&self) -> &Fighter {
        match &self.game {
            Game::Range { me, .. } | Game::Drive { me, .. } | Game::Walk { me, .. } => me,
            Game::Skirmish(game) => &game.fighters()[PLAYER],
        }
    }

    /// The player's body.
    pub fn body(&self) -> &Body {
        self.player().body()
    }

    /// The player's guns.
    pub fn arms(&self) -> &Arms {
        self.player().arms()
    }

    /// The range, if that is what is played.
    pub fn range(&self) -> Option<&Range> {
        match &self.game {
            Game::Range { range, .. } => Some(range),
            _ => None,
        }
    }

    /// The car, if that is what is played.
    pub fn drive(&self) -> Option<&Drive> {
        match &self.game {
            Game::Drive { drive, .. } => Some(drive),
            _ => None,
        }
    }

    /// The match, if that is what is played.
    pub fn skirmish(&self) -> Option<&Skirmish> {
        match &self.game {
            Game::Skirmish(game) => Some(game),
            _ => None,
        }
    }

    /// Whether who plays has guns in the hands.
    pub fn is_armed(&self) -> bool {
        matches!(self.game, Game::Range { .. } | Game::Skirmish(_))
    }

    /// Where who plays is, with the car if there is one, and which way they
    /// look.
    pub fn here(&self) -> Stand {
        if let Game::Drive { drive, .. } = &self.game {
            let car = drive.car();
            return Stand {
                at: car.at(),
                height: car.height(),
                yaw: car.yaw(),
            };
        }
        let body = self.body();
        Stand {
            at: body.at(),
            height: body.feet(),
            yaw: body.yaw(),
        }
    }

    /// Steps since the beginning.
    pub fn now(&self) -> u64 {
        self.now
    }

    /// Half angle of the cone the next shot falls in.
    pub fn spread(&self) -> f32 {
        let me = self.player();
        me.arms().spread(me.stance())
    }

    /// What happened in the last step.
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Puts the player at the range, or the car, somewhere else: for looking
    /// around and for pictures. Nobody moves in a match but on their legs.
    pub fn stand_at(&mut self, at: Vec2, yaw: f32, pitch: f32) {
        if let Game::Drive { drive, reel, .. } = &mut self.game {
            drive.stand_at(&self.world, at, yaw);
            if let Some(reel) = reel {
                *reel = Reel::default();
            }
        }
        if let Game::Range { me, .. } | Game::Walk { me, .. } = &mut self.game {
            me.stand_at(&self.world, at, yaw);
            let look = Moves {
                tilt: pitch,
                ..Moves::default()
            };
            let (heard, reports) = (&mut Vec::new(), &mut Vec::new());
            me.act(&self.world, &look, Hands::default(), heard, reports);
        }
    }

    /// Makes the car drive in another way, if one drives.
    pub fn fit(&mut self, tuning: Tuning) {
        if let Game::Drive { drive, reel, .. } = &mut self.game
            && *drive.car().tuning() != tuning
        {
            drive.fit(tuning);
            if let Some(reel) = reel {
                reel.note(Act::Fit(tuning));
            }
        }
    }

    /// The last moments of who drives, to be driven again.
    pub fn tape(&self) -> Option<Tape> {
        match &self.game {
            Game::Drive { reel, .. } => reel.as_ref()?.tape(),
            _ => None,
        }
    }

    /// A game that begins where a tape does: what happens then is told by
    /// [`act`](Self::act), and by nobody else.
    pub fn of_a_tape(world: Arc<World>, tape: &Tape) -> Option<Self> {
        let drive = tape.start()?;
        let car = drive.car();
        Some(Self {
            game: Game::Drive {
                me: Fighter::new(&world, car.at(), car.yaw(), 0),
                drive: Box::new(drive),
                reel: None,
            },
            now: 0,
            events: Vec::new(),
            world: world.as_built(),
            town: world,
        })
    }

    /// Does what a tape tells; `true` if it was a step.
    pub fn act(&mut self, act: Act) -> bool {
        match act {
            Act::Fit(tuning) => self.fit(tuning),
            Act::Anew => {
                if let Game::Drive { drive, .. } = &mut self.game {
                    drive.anew();
                }
            }
            Act::Step(pedals, back) => {
                self.step(&Input {
                    pedals,
                    back,
                    ..Input::default()
                });
                return true;
            }
        }
        false
    }

    /// Throws the car over, if one drives: for pictures.
    pub fn throw_over(&mut self) {
        if let Game::Drive { drive, reel, .. } = &mut self.game {
            drive.throw_over();
            if let Some(reel) = reel {
                *reel = Reel::default();
            }
        }
    }

    /// Advances by one step.
    pub fn step(&mut self, input: &Input) {
        self.events.clear();
        self.now += 1;
        let mut happened: Vec<ThingEvent> = Vec::new();
        match &mut self.game {
            Game::Range { me, range, around } => {
                let events = &mut self.events;
                let met = shoot_at_targets(&self.world, me, range, input, events);
                around.live(&mut self.world, &[me.body()], &met, &mut happened);
            }
            Game::Walk { me, from, around } => {
                if input.back || self.world.is_sunk(me.body()) {
                    me.stand_on(&self.world, from.at, from.height, from.yaw);
                }
                let (mut heard, mut none) = (Vec::new(), Vec::new());
                let hands = Hands::default();
                me.act(&self.world, &input.moves, hands, &mut heard, &mut none);
                let said = heard.into_iter().map(|one| Event::Body(PLAYER, one));
                self.events.extend(said);
                around.live(&mut self.world, &[me.body()], &[], &mut happened);
            }
            Game::Skirmish(game) => {
                if input.start && game.phase() == skirmish::Phase::Over {
                    game.again(&self.world);
                }
                game.step(&self.world, &input.moves, input.hands, &mut self.events);
                game.settle(&mut self.world, &mut happened);
            }
            Game::Drive { me, drive, reel } => {
                if let Some(reel) = reel {
                    if reel.is_next(drive, &self.world) {
                        drive.anew();
                        reel.begin(drive);
                    }
                    reel.note(Act::Step(input.pedals, input.back));
                }
                let mut said = Vec::new();
                drive.step(&self.world, &input.pedals, input.back, &mut said);
                drive.settle(&mut self.world, &mut happened);
                me.stand_at(&self.world, drive.car().at(), drive.car().yaw());
                self.events.extend(said.into_iter().map(Event::Drive));
            }
        }
        self.events.extend(happened.into_iter().map(Event::Thing));
    }

    /// The named place nearest to the player.
    pub fn nearest_place(&self) -> Option<&str> {
        let here = to_plan(self.body().eye());
        let distance = |at: Vec2| at.distance_squared(here);
        self.world
            .places()
            .iter()
            .min_by(|one, other| distance(one.at).total_cmp(&distance(other.at)))
            .map(|place| place.name.as_str())
    }

    /// The gun that is not in the hands.
    pub fn other_gun(&self) -> Gun {
        match self.arms().held() {
            Gun::Corso => Gun::Pigna,
            Gun::Pigna => Gun::Corso,
        }
    }
}

/// A step at the range; says what of the street the shots met.
fn shoot_at_targets(
    world: &World,
    me: &mut Fighter,
    range: &mut Range,
    input: &Input,
    events: &mut Vec<Event>,
) -> Vec<(Ray, Hit)> {
    let mut met = Vec::new();
    let mut said = Vec::new();
    if input.start {
        range.toggle(&mut said);
        if matches!(range.phase(), Phase::Countdown(_)) {
            me.refill();
        }
    }
    // Who falls in the river starts again from where one shoots.
    if input.back || world.is_sunk(me.body()) {
        let (stand, yaw) = range.stand();
        me.stand_at(world, stand, yaw);
    }
    range.step(&mut said);
    let (mut heard, mut reports) = (Vec::new(), Vec::new());
    me.act(world, &input.moves, input.hands, &mut heard, &mut reports);
    events.extend(heard.into_iter().map(|one| Event::Body(PLAYER, one)));
    for report in reports {
        events.push(match report {
            Report::Fired(ray) => {
                let shot = shoot(world, me, range, ray, &mut said);
                let end = match shot {
                    Event::Shot { end, .. } => end,
                    _ => None,
                };
                let gone = match end {
                    Some(Struck::Target(at)) => at.distance(ray.from()),
                    Some(Struck::City(hit)) => hit.distance,
                    _ => REACH,
                };
                for hit in world.things().pierced(&ray, gone) {
                    met.push((ray, hit));
                }
                if let Some(Struck::City(hit)) = end
                    && hit.of.is_some()
                {
                    met.push((ray, hit));
                }
                shot
            }
            other => Event::Gun(PLAYER, other),
        });
    }
    let through = met.iter().filter(|(_, hit)| {
        let thing = hit.of.and_then(|of| world.things().thing(of.thing));
        thing.is_some_and(|thing| !thing.manner().stops_shots)
    });
    events.extend(through.map(|(_, hit)| Event::Thing(ThingEvent::Pierced(*hit))));
    events.extend(said.into_iter().map(Event::Range));
    met
}

fn shoot(
    world: &World,
    me: &Fighter,
    range: &mut Range,
    ray: Ray,
    said: &mut Vec<RangeEvent>,
) -> Event {
    range.count_shot();
    let wall = world.first_hit(&ray, REACH);
    let reach = wall.map_or(REACH, |hit| hit.distance);
    let end = if let Some(met) = range.first_met(&ray, reach) {
        range.strike(met, &me.arms().held().spec(), said);
        Some(Struck::Target(ray.at(met.1)))
    } else {
        wall.map(Struck::City)
    };
    Event::Shot {
        who: PLAYER,
        ray,
        end,
    }
}

#[cfg(test)]
mod tests {
    use game_domain::body::Gait;
    use game_domain::fixtures;
    use game_domain::math::{atan2, wrap_angle};
    use game_domain::matter::Matter;
    use game_domain::mind::Level;
    use game_domain::rng::DetRng;
    use game_domain::skirmish::Format;
    use game_domain::target::{HEAD, Part, Pose};
    use game_domain::units::Axis;
    use glam::Vec3;

    use super::*;

    fn session() -> Session {
        Session::at_the_range(Arc::new(fixtures::world()), "Piazza di prova", 9).expect("a game")
    }

    /// The input that turns the eyes to a point at once.
    fn look_at(session: &Session, point: Vec3) -> Input {
        let gap = point - session.body().eye();
        let flat = Vec2::new(gap.x, -gap.z);
        let yaw = atan2(-flat.x, flat.y);
        let pitch = atan2(gap.y, flat.length());
        let turn = wrap_angle(yaw - session.body().yaw());
        let tilt = pitch - session.body().pitch();
        Input {
            moves: Moves {
                turn,
                tilt,
                ..Moves::default()
            },
            ..Input::default()
        }
    }

    const AIM: Hands = Hands {
        trigger: false,
        aim: true,
        reload: false,
        take: None,
    };

    #[test]
    fn a_shot_at_the_head_brings_the_target_down() {
        let mut game = session();
        for _ in 0..60 {
            game.step(&Input {
                hands: AIM,
                ..Input::default()
            });
        }
        let target = game.range().expect("a range").targets()[0];
        let head = Vec3::new(
            target.post.at.x,
            target.post.base + HEAD.0,
            -target.post.at.y,
        );
        let input = look_at(&game, head);
        game.step(&Input {
            hands: Hands {
                trigger: true,
                ..AIM
            },
            ..input
        });
        assert!(game.events().iter().any(|event| matches!(
            event,
            Event::Range(RangeEvent::TargetHit {
                part: Part::Head,
                down: true,
                ..
            })
        )));
        assert!(game.events().iter().any(|event| matches!(
            event,
            Event::Shot { end: Some(Struck::Target(at)), .. } if at.distance(head) < 0.05
        )));
    }

    #[test]
    fn a_wall_is_hit_with_its_matter_and_stops_what_is_behind() {
        let mut game = session();
        game.step(&look_at(&game, Vec3::new(10.0, 3.0, 0.0)));
        game.step(&Input {
            hands: Hands {
                trigger: true,
                ..Hands::default()
            },
            ..Input::default()
        });
        let struck = game.events().iter().find_map(|event| match event {
            Event::Shot {
                end: Some(Struck::City(hit)),
                ..
            } => Some(hit.matter),
            _ => None,
        });
        assert_eq!(struck, Some(Matter::Plaster));
    }

    #[test]
    fn a_run_starts_loaded_and_shooting_stops_a_sprint() {
        let mut game = session();
        let fire = Hands {
            trigger: true,
            ..Hands::default()
        };
        for _ in 0..30 {
            game.step(&Input {
                hands: fire,
                ..Input::default()
            });
        }
        assert!(game.arms().rounds() < Gun::Corso.spec().magazine);
        game.step(&Input {
            start: true,
            ..Input::default()
        });
        assert_eq!(game.arms().rounds(), Gun::Corso.spec().magazine);
        assert!(matches!(
            game.range().expect("a range").phase(),
            Phase::Countdown(_)
        ));
        let run = Moves {
            forward: Axis::clamped(1.0),
            sprint: true,
            ..Moves::default()
        };
        game.step(&Input {
            moves: run,
            ..Input::default()
        });
        assert_eq!(game.body().gait(), Gait::Sprinting);
        game.step(&Input {
            moves: run,
            hands: fire,
            ..Input::default()
        });
        assert_eq!(game.body().gait(), Gait::Upright);
        assert!(
            game.events()
                .iter()
                .any(|event| matches!(event, Event::Shot { .. }))
        );
    }

    #[test]
    fn a_match_is_played_and_played_again() {
        let mut rules = Rules::usual(Format::Everyone, Level::Hard);
        rules.goal = 1;
        let world = Arc::new(fixtures::world());
        let mode = Mode::Skirmish(rules);
        let mut game = Session::begin(world, "Piazza di prova", mode, 4).expect("a match");
        assert!(game.range().is_none() && game.fighters().len() == 8);
        let phase = |game: &Session| game.skirmish().expect("a match").phase();
        while phase(&game) != skirmish::Phase::Over {
            game.step(&Input::default());
            assert!(game.now() < 60 * 320, "it ends");
        }
        let again = Input {
            start: true,
            ..Input::default()
        };
        game.step(&again);
        assert!(matches!(phase(&game), skirmish::Phase::Warmup(_)));
        assert!(game.player().is_up());
    }

    #[test]
    fn a_match_in_the_whole_city_needs_no_place() {
        let rules = Rules {
            field: Field::City,
            ..Rules::usual(Format::Sides, Level::Easy)
        };
        let world = Arc::new(fixtures::world());
        let mode = Mode::Skirmish(rules);
        let game =
            Session::begin(Arc::clone(&world), Whence::Everywhere, mode, 2).expect("a match");
        assert_eq!(game.fighters().len(), 10);
        let range = Session::begin(world, Whence::Everywhere, Mode::Range, 2).expect("a range");
        assert!(range.range().is_some());
    }

    #[test]
    fn the_yard_is_an_arena() {
        assert_eq!(arenas(&fixtures::world()), ["Piazza di prova"]);
    }

    #[test]
    fn a_walk_is_alone_and_with_empty_hands() {
        let world = Arc::new(fixtures::world());
        let mut game = Session::begin(world, "Piazza di prova", Mode::Walk, 2).expect("a walk");
        assert!(!game.is_armed() && session().is_armed());
        assert_eq!(game.fighters().len(), 1);
        let from = game.here();
        let input = Input {
            moves: Moves {
                forward: Axis::clamped(1.0),
                ..Moves::default()
            },
            hands: Hands {
                trigger: true,
                aim: true,
                take: Some(Gun::Pigna),
                ..Hands::default()
            },
            ..Input::default()
        };
        let mut steps = 0;
        for _ in 0..60 {
            game.step(&input);
            for event in game.events() {
                assert!(matches!(event, Event::Body(PLAYER, _)), "{event:?}");
                steps += 1;
            }
        }
        assert!(steps > 1 && game.here().at.distance(from.at) > 3.0);
        assert_eq!(game.arms().aim(), 0.0);
        game.step(&Input {
            back: true,
            ..Input::default()
        });
        assert_eq!(game.here(), from);
    }

    #[test]
    fn one_begins_at_a_place_of_ones_own_looking_the_same_way() {
        let world = Arc::new(fixtures::world());
        let roof = fixtures::ROOF_AT;
        let mine = |at: Vec2, height: f32| {
            let stand = Stand {
                at,
                height,
                yaw: -2.0,
            };
            Whence::Mine(Berth::new("Mio", stand).expect("a place"))
        };
        let begin = |whence: Whence, mode| Session::begin(Arc::clone(&world), whence, mode, 3);
        for (at, height) in [(Vec2::new(-4.0, -9.0), 0.0), (roof, 10.0)] {
            let here = begin(mine(at, height), Mode::Walk).expect("a walk").here();
            assert_eq!((here.at, here.yaw), (at, -2.0));
            assert!((here.height - height).abs() < 0.1, "{}", here.height);
        }
        let yard = Vec2::new(0.0, -8.0);
        let here = begin(mine(yard, 0.0), Mode::Drive).expect("a car").here();
        assert!(here.at.distance(yard) < 0.05 && (here.yaw + 2.0).abs() < 1e-3);
        let rules = Rules::usual(Format::Sides, Level::Easy);
        assert!(begin(mine(yard, 0.0), Mode::Skirmish(rules)).is_ok());
        let sea = begin(mine(Vec2::splat(4000.0), 0.0), Mode::Walk);
        assert_eq!(
            sea.expect_err("nowhere"),
            BeginError::NoSuchPlace("Mio".to_owned())
        );
    }

    #[test]
    fn unknown_places_are_refused() {
        let error = Session::at_the_range(Arc::new(fixtures::world()), "Atlantide", 1)
            .expect_err("nowhere");
        assert_eq!(error, BeginError::NoSuchPlace("Atlantide".to_owned()));
    }

    #[test]
    fn one_drives_from_a_street_near_the_place() {
        let world = Arc::new(fixtures::world());
        let place = world.places()[0].name.clone();
        let mut session = Session::begin(world, place.as_str(), Mode::Drive, 1).expect("a street");
        let from = session.drive().expect("a car").car().at();
        let input = Input {
            pedals: Pedals::foot(1.0),
            ..Input::default()
        };
        for _ in 0..90 {
            session.step(&input);
        }
        let car = session.drive().expect("a car").car();
        assert!(car.at().distance(from) > 3.0);
        assert_eq!(session.body().at(), car.at(), "who drives is in it");
        assert!(session.range().is_none() && session.skirmish().is_none());
    }

    /// `cargo test --release -p game-app -- --ignored --nocapture wreck`.
    #[test]
    #[ignore = "it measures, it does not check"]
    fn what_a_wreck_costs() {
        let world = |bar: usize| {
            let corner = Vec2::new(-26.0, -24.0);
            let all = fixtures::bar(corner, bar, 3);
            Arc::new(fixtures::furnished(fixtures::world(), &all))
        };
        for bar in [0, 3, 6, 12] {
            let world = world(bar);
            let place = world.places()[0].name.clone();
            let mut game = Session::begin(world, place.as_str(), Mode::Drive, 1).expect("a street");
            let mut times = Vec::new();
            let (mut most, mut sum) = (0, 0);
            let mut fifty = Vec::new();
            for _ in 0..240 {
                let input = Input {
                    pedals: Pedals::foot(1.0),
                    ..Input::default()
                };
                let from = std::time::Instant::now();
                game.step(&input);
                times.push(from.elapsed().as_secs_f32() * 1000.0);
                let (now, _) = game.drive().expect("a car").moving();
                (most, sum) = (most.max(now), sum + now);
                if (45..=60).contains(&now) {
                    fifty.push(times[times.len() - 1]);
                }
            }
            times.sort_by(f32::total_cmp);
            let mean = times.iter().sum::<f32>() / times.len() as f32;
            println!(
                "{} things, {most} moving at most and {} in the mean: a step {mean:.2} ms, 1 in 100 {:.2}, the worst {:.2}",
                game.world().things().len(),
                sum / times.len(),
                times[times.len() * 99 / 100],
                times[times.len() - 1],
            );
            let some = fifty.len().max(1) as f32;
            println!(
                "  with about fifty: {:.2} ms in {} steps",
                fifty.iter().sum::<f32>() / some,
                fifty.len(),
            );
        }
    }

    #[test]
    fn the_same_inputs_give_the_same_game() {
        let play = || {
            let (mut game, mut rng) = (session(), DetRng::new(77));
            for _ in 0..3000 {
                let mut half = || rng.unit() < 0.5;
                let input = Input {
                    moves: Moves {
                        forward: Axis::clamped(if half() { 1.0 } else { -0.4 }),
                        sprint: half(),
                        jump: half() && half() && half(),
                        crouch: half() && half(),
                        turn: if half() { 0.05 } else { -0.03 },
                        ..Moves::default()
                    },
                    hands: Hands {
                        trigger: half(),
                        aim: half(),
                        ..Hands::default()
                    },
                    pedals: Pedals::default(),
                    start: false,
                    back: false,
                };
                game.step(&input);
            }
            let lying = |pose: Pose| pose == Pose::Down;
            let down = game
                .range()
                .expect("a range")
                .targets()
                .iter()
                .filter(|t| lying(t.pose()))
                .count();
            (*game.body(), game.arms().clone(), down)
        };
        assert_eq!(play(), play());
    }
}
