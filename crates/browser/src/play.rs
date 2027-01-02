//! The city that arrives a little at a time, and the game in it.

use std::sync::Arc;

use game_app::chase::{Chase, Shot, View};
use game_app::seen::{Asked, Seen};
use game_app::session::{BeginError, Mode, Session};
use game_app::settings::next_of;
use game_domain::car::Tyres;
use game_domain::solid::{Block, Solid};
use game_domain::units::DT;
use game_domain::world::World;
use game_lite::zone::{self, ZoneError};
use game_map::places;
use game_map::walk::{self, WalkError};
use thiserror::Error;

use crate::commands::Commands;
use crate::shown::{self, Happened, Shown};

/// More steps than this are not made up for in one frame: a page that was
/// hidden for a minute does not play that minute at once.
const MOST_STEPS: u32 = 6;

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
    /// There are no such tyres.
    #[error("non c'è una tenuta «{0}»")]
    Tyres(String),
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
    /// The eyes of who drives, and where they were at the last frame.
    chase: Chase,
    shot: Option<Shot>,
}

impl Game {
    /// Where the car is seen from, if there is one. While the game waits the
    /// eyes stay where they are.
    fn film(&mut self, seconds: f32, commands: &Commands) {
        let part = self.waiting / DT;
        let (Some(drive), Some(pose)) = (self.session.drive(), self.seen.car(part)) else {
            return;
        };
        let changes = commands.changes_view();
        if changes {
            let next = next_of(&View::ALL, self.chase.view(), 1);
            self.chase.look_from(next);
        }
        if seconds > 0.0 || changes || self.shot.is_none() {
            let (world, hands) = (self.session.world(), commands.look());
            let shot = self.chase.step(world, drive.car(), &pose, &hands, seconds);
            self.shot = Some(shot);
        }
    }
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
    /// What one likes stays from a game to the next: the tyres, and from
    /// where the car is seen.
    tyres: Tyres,
    view: View,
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
            tyres: Tyres::default(),
            view: View::default(),
        }
    }

    #[cfg(test)]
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

    /// Adds a zone, called by a number; gives how many triangles it has.
    pub fn add_zone(&mut self, zone: u32, file: &[u8]) -> Result<usize, PlayError> {
        let blocks = zone::blocks(file)?;
        let triangles = blocks.iter().map(Block::len).sum();
        for block in blocks {
            let block = block.of_part(zone);
            match &mut self.stage {
                Stage::Empty(world) => Arc::make_mut(world).grow(block),
                Stage::Playing(game) => game.session.grow(block),
            }
        }
        Ok(triangles)
    }

    /// Lets go of a zone: who walked the whole of a wide city would hold all
    /// of it. It can be added again.
    pub fn drop_zone(&mut self, zone: u32) {
        match &mut self.stage {
            Stage::Empty(world) => Arc::make_mut(world).forget(zone),
            Stage::Playing(game) => game.session.forget(zone),
        }
    }

    /// Puts other tyres on the car, now and in the next games.
    pub fn fit(&mut self, tyres: &str) -> Result<(), PlayError> {
        self.tyres = match tyres {
            "generosa" => Tyres::Generous,
            "vera" => Tyres::Real,
            other => return Err(PlayError::Tyres(other.to_owned())),
        };
        if let Stage::Playing(game) = &mut self.stage {
            game.session.fit(self.tyres);
        }
        Ok(())
    }

    /// Begins a game. If it does not begin, what there was goes on.
    pub fn begin(&mut self, mode: &str, place: &str, seed: u64) -> Result<(), PlayError> {
        let mode = match mode {
            "poligono" => Mode::Range,
            "guida" => Mode::Drive,
            other => return Err(PlayError::Mode(other.to_owned())),
        };
        let mut session = Session::begin(self.share(), place, mode, seed)?;
        session.fit(self.tyres);
        self.stage = Stage::Playing(Box::new(Game {
            seen: Seen::at_rest(&session),
            session,
            asked: Asked::default(),
            waiting: 0.0,
            chase: Chase::from(self.view),
            shot: None,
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
        let drives = game.session.drive().is_some();
        commands.ask(&mut game.asked, game.session.other_gun(), drives);
        let seconds = if seconds.is_finite() {
            seconds.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let most = DT * MOST_STEPS as f32;
        game.waiting = (game.waiting + seconds).min(most);
        let mut happened: Vec<Happened> = Vec::new();
        while game.waiting >= DT {
            game.waiting -= DT;
            game.session.step(&game.asked.take());
            game.seen.follow(&game.session);
            happened.extend(game.session.events().iter().filter_map(shown::happened));
        }
        game.film(seconds, commands);
        self.view = game.chase.view();
        let part = game.waiting / DT;
        let mut shown = shown::shown(&game.session, &game.seen, part, game.shot, happened);
        // The eyes turn at once; the body at its next step.
        shown.eyes.yaw += game.asked.pressed.moves.turn;
        shown.eyes.pitch += game.asked.pressed.moves.tilt;
        Some(shown)
    }
}

#[cfg(test)]
mod tests {
    use game_domain::fixtures;
    use game_domain::math::wrap_angle;
    use game_domain::solid::Ray;
    use game_lite::zone::Skin;
    use glam::Vec3;

    use super::*;

    const PLACE: &str = "Piazza di prova";

    fn ahead() -> Commands {
        with(&[(0, 1.0), (3, 1.0)])
    }

    /// Nothing asked but this.
    fn with(asked: &[(usize, f32)]) -> Commands {
        let mut row = [0.0; crate::commands::NUMBERS];
        for (place, number) in asked {
            row[*place] = *number;
        }
        Commands::read(&row).expect("a row")
    }

    /// Who drives in the street of the trials, already in the car.
    fn driving() -> Play {
        let mut play = Play::within(fixtures::world());
        play.begin("guida", PLACE, 1).expect("a street");
        play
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
        let turned = with(&[(6, 0.25)]);
        let now = play.advance(0.0, &turned).expect("a game");
        assert!(wrap_angle(now.eyes.yaw - before - 0.25).abs() < 1e-5 && now.now == 0);
        let then = play.advance(DT * 1.5, &still).expect("a game");
        assert!(wrap_angle(then.eyes.yaw - before - 0.25).abs() < 1e-5 && then.now == 1);
    }

    #[test]
    fn a_car_goes_and_the_page_sees_it() {
        let mut play = driving();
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
        assert!(told.contains("\"gear\":1"), "{told}");
    }

    #[test]
    fn a_zone_that_arrives_is_added_without_a_copy_of_the_city() {
        let mut play = Play::within(fixtures::world());
        let ray = Ray::new(Vec3::new(500.9, 1.0, 5.0), Vec3::NEG_Z).expect("a ray");
        let wall_ahead = |play: &Play| play.world().solid().first_hit(&ray, 10.0).is_some();
        assert!(!wall_ahead(&play));
        play.begin("poligono", PLACE, 1).expect("a range");
        let before = core::ptr::from_ref(play.world());
        assert_eq!(play.add_zone(7, &wall()).expect("a zone"), 1);
        assert_eq!(before, core::ptr::from_ref(play.world()));
        assert!(wall_ahead(&play));
        play.leave();
        assert!(wall_ahead(&play), "the city stays");
        play.begin("guida", PLACE, 1).expect("a street");
        assert!(play.add_zone(8, b"niente").is_err());
        // Far by now, it goes; and it can come back.
        play.drop_zone(8);
        assert!(wall_ahead(&play));
        play.drop_zone(7);
        assert!(!wall_ahead(&play));
        play.add_zone(7, &wall()).expect("a zone");
        assert!(wall_ahead(&play));
    }

    #[test]
    fn turning_on_itself_the_car_smokes_and_the_eyes_stand_still() {
        let mut play = driving();
        let burn = with(&[(2, 1.0), (3, 1.0), (4, 1.0)]);
        for _ in 0..60 {
            play.advance(DT, &burn);
        }
        let look = |play: &mut Play| {
            let shown = play.advance(DT, &burn).expect("a game");
            let (car, sight) = (shown.car.expect("a car"), shown.sight.expect("eyes"));
            (car, Vec3::from(sight.ahead))
        };
        let (before, looked) = look(&mut play);
        assert!(
            before
                .smoke
                .iter()
                .any(|smoke| smoke.wheel >= 2 && !smoke.dust)
        );
        for _ in 0..30 {
            look(&mut play);
        }
        let (after, looks) = look(&mut play);
        let turned = wrap_angle(after.yaw - before.yaw).abs();
        assert!(turned > 0.8, "the car turned only by {turned}");
        assert!(looked.angle_between(looks) < 0.1, "and the eyes with it");
    }

    #[test]
    fn the_eyes_wait_with_the_game_and_keep_the_place_one_likes() {
        let mut play = driving();
        play.advance(DT, &ahead());
        let eyes = |play: &mut Play, asked: &Commands, seconds: f32| {
            let shown = play.advance(seconds, asked).expect("a game");
            Vec3::from(shown.sight.expect("eyes").at)
        };
        let still = Commands::default();
        let behind = eyes(&mut play, &still, 0.0);
        assert_eq!(eyes(&mut play, &still, 0.0), behind);
        let farther = eyes(&mut play, &with(&[(11, 128.0)]), 0.0);
        assert!(farther.distance(behind) > 2.0, "{farther} {behind}");
        play.begin("guida", PLACE, 2).expect("a street");
        assert!(eyes(&mut play, &still, 0.0).distance(farther) < 1.0);
        play.begin("poligono", PLACE, 2).expect("a range");
        assert!(play.advance(0.0, &still).expect("a game").sight.is_none());
    }

    #[test]
    fn the_tyres_one_chose_are_on_in_every_game() {
        let bend = |tyres: &str| {
            let mut play = Play::within(fixtures::world());
            play.fit(tyres).expect("tyres");
            play.begin("guida", PLACE, 1).expect("a street");
            for _ in 0..70 {
                play.advance(DT, &ahead());
            }
            for _ in 0..40 {
                play.advance(DT, &with(&[(2, 1.0)]));
            }
            play.advance(0.0, &ahead())
                .expect("a game")
                .car
                .expect("a car")
                .yaw
        };
        assert!((bend("generosa") - bend("vera")).abs() > 0.05);
        assert!(Play::within(fixtures::world()).fit("quadrate").is_err());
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
