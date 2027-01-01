//! The city that arrives a little at a time, and the game in it.

use std::sync::Arc;

use game_app::seen::{Asked, Seen};
use game_app::session::{BeginError, Mode, Session};
use game_domain::solid::{Block, Ray, Solid};
use game_domain::units::DT;
use game_domain::world::World;
use game_lite::zone::{self, ZoneError};
use game_map::places;
use game_map::walk::{self, WalkError};
use glam::Vec3;
use thiserror::Error;

use crate::commands::Commands;
use crate::shown::{self, Happened, Shown};

/// More steps than this are not made up for in one frame: a page that was
/// hidden for a minute does not play that minute at once.
const MOST_STEPS: u32 = 6;
/// The eyes stay this far from a wall behind them, in metres.
const OFF_THE_WALL: f32 = 0.4;
/// How many hedges and veils of water one sees through.
const LAYERS: usize = 6;

/// Why there is no game.
#[derive(Debug, Error)]
pub enum PlayError {
    /// The data for walking are not.
    #[error("camminabile.json: {0}")]
    Walk(#[from] WalkError),
    /// The places are not.
    #[error("luoghi.json: {0}")]
    Places(#[from] serde_json::Error),
    /// A zone is not.
    #[error(transparent)]
    Zone(#[from] ZoneError),
    /// There is no such mode.
    #[error("non c'è una modalità «{0}»")]
    Mode(String),
    /// It does not begin there.
    #[error(transparent)]
    Begin(#[from] BeginError),
}

/// A game in progress.
#[derive(Debug)]
struct Game {
    session: Session,
    seen: Seen,
    asked: Asked,
    /// Seconds not yet played.
    waiting: f32,
}

/// The city has one owner at a time: shared, a zone that arrives would have
/// to be added to a copy of all the others.
#[derive(Debug)]
enum Stage {
    Empty(Arc<World>),
    Playing(Box<Game>),
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct Play {
    stage: Stage,
}

impl Play {
    /// A city one can walk in, with nothing drawn yet.
    pub fn new(walk: &[u8], places: &[u8]) -> Result<Self, PlayError> {
        let told = places::read(places)?;
        let world = World::new(walk::read(walk)?, Solid::default(), told.places, told.start)
            .with_streets(told.streets);
        Ok(Self::within(world))
    }

    /// In a city there is already.
    pub fn within(world: World) -> Self {
        Self {
            stage: Stage::Empty(Arc::new(world)),
        }
    }

    fn world(&self) -> &World {
        match &self.stage {
            Stage::Empty(world) => world,
            Stage::Playing(game) => game.session.world(),
        }
    }

    fn share(&self) -> Arc<World> {
        match &self.stage {
            Stage::Empty(world) => Arc::clone(world),
            Stage::Playing(game) => game.session.share_world(),
        }
    }

    /// Adds a zone; gives how many triangles it has.
    pub fn add_zone(&mut self, file: &[u8]) -> Result<usize, PlayError> {
        let blocks = zone::blocks(file)?;
        let triangles = blocks.iter().map(Block::len).sum();
        for block in blocks {
            match &mut self.stage {
                Stage::Empty(world) => Arc::make_mut(world).grow(block),
                Stage::Playing(game) => game.session.grow(block),
            }
        }
        Ok(triangles)
    }

    /// Begins a game. If it does not begin, what there was goes on.
    pub fn begin(&mut self, mode: &str, place: &str, seed: u64) -> Result<(), PlayError> {
        let mode = match mode {
            "poligono" => Mode::Range,
            "guida" => Mode::Drive,
            other => return Err(PlayError::Mode(other.to_owned())),
        };
        let session = Session::begin(self.share(), place, mode, seed)?;
        self.stage = Stage::Playing(Box::new(Game {
            seen: Seen::at_rest(&session),
            session,
            asked: Asked::default(),
            waiting: 0.0,
        }));
        Ok(())
    }

    /// Ends the game; the city stays.
    pub fn leave(&mut self) {
        self.stage = Stage::Empty(self.share());
    }

    /// Lets some time pass; nothing when nobody is playing.
    pub fn advance(&mut self, seconds: f32, commands: &Commands) -> Option<Shown<'_>> {
        let Stage::Playing(game) = &mut self.stage else {
            return None;
        };
        commands.ask(&mut game.asked, game.session.other_gun());
        if seconds.is_finite() {
            let most = DT * MOST_STEPS as f32;
            game.waiting = (game.waiting + seconds.max(0.0)).min(most);
        }
        let mut happened: Vec<Happened> = Vec::new();
        while game.waiting >= DT {
            game.waiting -= DT;
            game.session.step(&game.asked.take());
            game.seen.follow(&game.session);
            happened.extend(game.session.events().iter().filter_map(shown::happened));
        }
        let part = game.waiting / DT;
        let mut shown = shown::shown(&game.session, &game.seen, part, happened);
        // The eyes turn at once; the body at its next step.
        shown.eyes.yaw += game.asked.pressed.moves.turn;
        shown.eyes.pitch += game.asked.pressed.moves.tilt;
        Some(shown)
    }

    /// Which part of the way between two points is free of walls. Leaves are
    /// not walls.
    pub fn free_part(&self, from: Vec3, to: Vec3) -> f32 {
        let way = to - from;
        let whole = way.length();
        let mut passed = 0.0;
        for _ in 0..LAYERS {
            let start = from + way * (passed / whole.max(0.01));
            let Some(ray) = Ray::new(start, way) else {
                break;
            };
            let reach = whole + OFF_THE_WALL - passed;
            match self.world().solid().first_hit(&ray, reach) {
                Some(hit) if hit.matter.lets_shots_through() => passed += hit.distance + 0.05,
                Some(hit) => {
                    return ((passed + hit.distance - OFF_THE_WALL) / whole).clamp(0.0, 1.0);
                }
                None => break,
            }
        }
        1.0
    }
}

#[cfg(test)]
mod tests {
    use game_domain::fixtures;
    use game_domain::math::wrap_angle;
    use game_lite::zone::Skin;

    use super::*;

    const PLACE: &str = "Piazza di prova";

    fn ahead() -> Commands {
        Commands::read(&[1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]).expect("a row")
    }

    /// A wall eight metres north of nobody, as a file.
    fn wall() -> Vec<u8> {
        let mut skin = Skin {
            stops: true,
            ..Skin::default()
        };
        let mesh = game_app::scenery::Mesh {
            positions: vec![[500.0, 0.0, 0.0], [501.0, 0.0, 0.0], [501.0, 3.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0; 2]; 3],
            tints: Vec::new(),
            indices: vec![0, 1, 2],
        };
        skin.add("brick", &mesh);
        zone::write(&[skin]).expect("a file")
    }

    #[test]
    fn time_passes_in_whole_steps_whatever_the_screen_does() {
        let mut play = Play::within(fixtures::world());
        assert!(play.advance(1.0, &ahead()).is_none(), "nobody is playing");
        play.begin("poligono", PLACE, 1).expect("a range");
        // A screen of 144 frames a second, for a second.
        for _ in 0..144 {
            play.advance(1.0 / 144.0, &ahead());
        }
        let shown = play.advance(0.0, &ahead()).expect("a game");
        assert!((59..=60).contains(&shown.now), "{}", shown.now);
        // A minute behind another window is not played all at once.
        let before = shown.now;
        let after = play.advance(60.0, &ahead()).expect("a game").now;
        assert!((5..=6).contains(&(after - before)));
    }

    #[test]
    fn the_mouse_is_seen_before_the_step_that_takes_it() {
        let mut play = Play::within(fixtures::world());
        play.begin("poligono", PLACE, 1).expect("a range");
        let still = Commands::default();
        let before = play.advance(0.0, &still).expect("a game").eyes.yaw;
        let turned = Commands::read(&[0.0, 0.0, 0.0, 0.0, 0.25, 0.0, 0.0, 0.0]).expect("a row");
        let now = play.advance(0.0, &turned).expect("a game");
        assert!(wrap_angle(now.eyes.yaw - before - 0.25).abs() < 1e-5 && now.now == 0);
        let then = play.advance(DT * 1.5, &still).expect("a game");
        assert!(wrap_angle(then.eyes.yaw - before - 0.25).abs() < 1e-5 && then.now == 1);
    }

    #[test]
    fn a_car_goes_and_the_page_sees_it() {
        let mut play = Play::within(fixtures::world());
        play.begin("guida", PLACE, 1).expect("a street");
        let from = play.advance(0.0, &ahead()).expect("a game");
        let from = Vec3::from(from.car.expect("a car").at);
        for _ in 0..60 {
            play.advance(DT, &ahead());
        }
        let shown = play.advance(0.0, &ahead()).expect("a game");
        let car = shown.car.expect("a car");
        assert!(car.speed > 2.0 && Vec3::from(car.at).distance(from) > 1.0);
        assert!(shown.hand.is_none() && shown.range.is_none());
        assert_eq!(shown.place, Some("Via di prova"));
        let told = serde_json::to_string(&play.advance(0.0, &ahead())).expect("json");
        assert!(told.contains("\"gear\":2"), "{told}");
    }

    #[test]
    fn a_zone_that_arrives_is_added_without_a_copy_of_the_city() {
        let mut play = Play::within(fixtures::world());
        let sight = (Vec3::new(500.9, 1.0, 5.0), Vec3::new(500.9, 1.0, -5.0));
        assert_eq!(play.free_part(sight.0, sight.1), 1.0);
        play.begin("poligono", PLACE, 1).expect("a range");
        let before = core::ptr::from_ref(play.world());
        assert_eq!(play.add_zone(&wall()).expect("a zone"), 1);
        assert_eq!(before, core::ptr::from_ref(play.world()));
        assert!((play.free_part(sight.0, sight.1) - 0.46).abs() < 1e-3);
        play.leave();
        assert!(play.free_part(sight.0, sight.1) < 0.5, "the city stays");
        play.begin("guida", PLACE, 1).expect("a street");
        assert!(play.add_zone(b"niente").is_err());
    }

    #[test]
    fn a_game_that_does_not_begin_leaves_the_one_there_was() {
        let mut play = Play::within(fixtures::world());
        play.begin("poligono", PLACE, 1).expect("a range");
        assert!(play.begin("scacchi", PLACE, 1).is_err());
        assert!(play.begin("guida", "Atlantide", 1).is_err());
        assert!(play.advance(0.0, &ahead()).is_some());
    }
}
