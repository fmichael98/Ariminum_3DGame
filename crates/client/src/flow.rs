//! The heartbeat of the client: where the game lives and how it advances.
//!
//! * The game advances in `FixedUpdate`, exactly [`TICK_RATE`] times per
//!   second of game time, whatever the display does. What moves is drawn
//!   between the last two steps ([`Seen`]).
//! * What happened in a step goes out as [`Happened`] messages.
//! * Only this module changes the [`Session`].

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use bevy::prelude::*;
use game_app::domain::car::{Car, Pose};
use game_app::domain::fighter::Fighter;
use game_app::domain::math::{lerp, wrap_angle};
use game_app::domain::things::{Frame, Thing, Things, Which};
use game_app::domain::units::TICK_RATE;
use game_app::domain::world::World;
use game_app::ports::Origin;
use game_app::reel::Act;
use game_app::session::{self, Event, Input};

use crate::config::{Choices, ClientConfig};

/// What the game is showing.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Screen {
    /// The city is being prepared.
    #[default]
    Loading,
    /// Choosing what to play.
    Menu,
    /// Playing.
    Playing,
    /// The city could not be prepared.
    Failed,
}

/// The order of things within a frame.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    /// Keys and mouse are read.
    Input,
    /// What is on screen follows: the camera, then what hangs from it.
    View,
    /// What starts from where things are now drawn: flashes, trails.
    Effects,
}

/// The city, for who needs it when nobody is playing.
#[derive(Resource, Debug, Clone)]
pub struct Town(pub Arc<World>);

/// The names of the places with room for a match.
#[derive(Resource, Debug, Clone)]
pub struct Arenas(pub Vec<String>);

/// The game in progress. Present only while playing.
#[derive(Resource, Debug)]
pub struct Session(pub session::Session);

/// Where the map comes from.
#[derive(Resource, Debug)]
pub struct MapOrigin(pub Origin);

/// Something happened in the game.
#[derive(Message, Debug, Clone, Copy)]
pub struct Happened(pub Event);

/// What the player asks for, until a step takes it. What is pressed for an
/// instant stays asked until then; a fast screen loses nothing.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Asked {
    /// What is held down now.
    pub held: Input,
    /// What was pressed since the last step.
    pub pressed: Input,
}

impl Asked {
    /// The input of the next step.
    fn take(&mut self) -> Input {
        let pressed = core::mem::take(&mut self.pressed);
        let mut input = self.held;
        input.moves.turn = pressed.moves.turn;
        input.moves.tilt = pressed.moves.tilt;
        input.moves.jump |= pressed.moves.jump;
        input.moves.ghost = pressed.moves.ghost;
        input.moves.faster = pressed.moves.faster;
        input.hands.trigger |= pressed.hands.trigger;
        input.hands.reload |= pressed.hands.reload;
        input.hands.take = pressed.hands.take;
        input.start = pressed.start;
        input.back = pressed.back;
        input
    }
}

/// What the eyes see from: position, and how the kicks have moved the view.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Eyes {
    /// In the world.
    pub at: Vec3,
    /// To the left and up, in radians.
    pub recoil: Vec2,
    /// How near the sights are to the eye.
    pub aim: f32,
}

/// Where somebody stands and looks.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Stand {
    /// The feet, in the world.
    pub feet: Vec3,
    /// Which way they look.
    pub yaw: f32,
    /// Up or down.
    pub pitch: f32,
}

impl Stand {
    fn of(fighter: &Fighter) -> Self {
        let body = fighter.body();
        Self {
            feet: Vec3::new(body.at().x, body.feet(), -body.at().y),
            yaw: body.yaw(),
            pitch: body.pitch(),
        }
    }

    fn between(self, now: Self, part: f32) -> Self {
        if self.feet.distance_squared(now.feet) > 4.0 {
            return now;
        }
        Self {
            feet: self.feet.lerp(now.feet, part),
            yaw: self.yaw + wrap_angle(now.yaw - self.yaw) * part,
            pitch: lerp(self.pitch, now.pitch, part),
        }
    }
}

/// The eyes, and everybody, at the last two steps.
#[derive(Resource, Debug, Default, Clone)]
pub struct Seen {
    before: Eyes,
    now: Eyes,
    people: Vec<(Stand, Stand)>,
    car: Option<(Car, Car)>,
    things: BTreeMap<Which, Moved>,
}

/// The pieces of a thing that is not in its place, at the last two steps;
/// `None` for those that are no more.
#[derive(Debug, Default, Clone)]
struct Moved {
    before: Vec<Option<Frame>>,
    now: Vec<Option<Frame>>,
}

/// Something that in a step goes farther than this has been put there.
const JUMPS: f32 = 2.5;

impl Moved {
    fn of(things: &Things, which: Which) -> Vec<Option<Frame>> {
        let pieces = things.model(which).map_or(0, |model| model.pieces().len());
        (0..pieces).map(|at| things.frame(which, at)).collect()
    }

    fn follow(&mut self, things: &Things, which: Which) {
        let now = Self::of(things, which);
        self.before = if self.now.is_empty() {
            // Until now it was where the map has it.
            let home = things.thing(which).map(Thing::home);
            vec![home; now.len()]
        } else {
            core::mem::take(&mut self.now)
        };
        for (before, now) in self.before.iter_mut().zip(&now) {
            let jumped = match (&before, now) {
                (Some(before), Some(now)) => before.place.distance(now.place) > JUMPS,
                _ => true,
            };
            if jumped {
                *before = *now;
            }
        }
        self.now = now;
    }
}

impl Seen {
    /// The things that are not where the map has them.
    pub fn moved(&self) -> impl Iterator<Item = Which> + '_ {
        self.things.keys().copied()
    }

    /// Where a piece of a thing is drawn, this part of the way: `None` if it
    /// has not moved, and nowhere if it is no more.
    pub fn thing(&self, which: Which, piece: usize, part: f32) -> Option<Option<Frame>> {
        let moved = self.things.get(&which)?;
        let (before, now) = (moved.before.get(piece)?, moved.now.get(piece)?);
        Some(match (before, now) {
            (Some(before), Some(now)) => Some(before.towards(now, part.clamp(0.0, 1.0))),
            _ => *now,
        })
    }

    /// The eyes this part of the way from the step before last to the last
    /// (`Time<Fixed>::overstep_fraction()`).
    pub fn between(&self, part: f32) -> Eyes {
        let part = part.clamp(0.0, 1.0);
        Eyes {
            at: self.before.at.lerp(self.now.at, part),
            recoil: self.before.recoil.lerp(self.now.recoil, part),
            aim: self.before.aim + (self.now.aim - self.before.aim) * part,
        }
    }

    /// Where somebody is drawn, this part of the way.
    pub fn stand(&self, who: usize, part: f32) -> Stand {
        let (before, now) = self.people.get(who).copied().unwrap_or_default();
        before.between(now, part.clamp(0.0, 1.0))
    }

    /// The car, if one drives, this part of the way.
    pub fn car(&self, part: f32) -> Option<Pose> {
        let (before, now) = self.car.as_ref()?;
        Some(before.towards(now, part.clamp(0.0, 1.0)))
    }

    /// Everything as it is now, at the beginning of a game.
    fn at_rest(session: &session::Session) -> Self {
        let eyes = eyes_of(session);
        let here = |fighter| (Stand::of(fighter), Stand::of(fighter));
        Self {
            before: eyes,
            now: eyes,
            people: session.fighters().iter().map(here).collect(),
            car: car_of(session).map(|car| (car.clone(), car)),
            things: BTreeMap::new(),
        }
    }

    /// Nothing moves while the game waits: without this, what is drawn would
    /// go back and forth between the last two steps, sixty times a second.
    fn rest(&mut self) {
        self.before = self.now;
        for (before, now) in &mut self.people {
            *before = *now;
        }
        if let Some((before, now)) = &mut self.car {
            before.clone_from(now);
        }
        for moved in self.things.values_mut() {
            moved.before.clone_from(&moved.now);
        }
    }

    fn follow(&mut self, session: &session::Session) {
        for ((before, now), fighter) in self.people.iter_mut().zip(session.fighters()) {
            *before = *now;
            *now = Stand::of(fighter);
        }
        if let (Some((before, now)), Some(car)) = (&mut self.car, car_of(session)) {
            // Put back on the road, it does not fly there.
            let jumped = car.at().distance_squared(now.at()) > 9.0;
            *before = if jumped { car.clone() } else { now.clone() };
            *now = car;
        }
        let things = session.world().things();
        self.things
            .retain(|which, _| things.is_away(*which).is_some());
        for which in things.away().keys() {
            self.things
                .entry(*which)
                .or_default()
                .follow(things, *which);
        }
        let now = eyes_of(session);
        // Being put somewhere else is not a movement to smooth out.
        let jumped = now.at.distance_squared(self.now.at) > 4.0;
        self.before = if jumped { now } else { self.now };
        self.now = now;
    }
}

fn car_of(session: &session::Session) -> Option<Car> {
    session.drive().map(|drive| drive.car().clone())
}

fn eyes_of(session: &session::Session) -> Eyes {
    Eyes {
        at: session.body().eye(),
        recoil: session.arms().recoil(),
        aim: session.arms().aim(),
    }
}

/// What a tape still has to tell: then it is the tape that drives.
#[derive(Resource, Debug)]
struct Replay(VecDeque<Act>);

/// Whether the game waits.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Paused(pub bool);

/// See the [module docs](self).
#[derive(Debug)]
pub struct FlowPlugin;

impl Plugin for FlowPlugin {
    fn build(&self, app: &mut App) {
        let config = app.world().get_resource::<ClientConfig>();
        let tape = config.and_then(|config| config.replay.as_ref());
        if let Some(acts) = tape.map(|tape| tape.acts().collect()) {
            app.insert_resource(Replay(acts));
        }
        app.insert_resource(Time::<Fixed>::from_hz(f64::from(TICK_RATE)))
            .init_state::<Screen>()
            .init_resource::<Asked>()
            .init_resource::<Seen>()
            .init_resource::<Paused>()
            .add_message::<Happened>()
            .configure_sets(Update, (Step::Input, Step::View, Step::Effects).chain())
            .add_systems(FixedUpdate, tick.run_if(in_state(Screen::Playing)))
            .add_systems(OnExit(Screen::Playing), forget)
            .add_systems(
                Update,
                (
                    hold_the_time,
                    fit_the_car.run_if(
                        resource_exists::<Session>.and_then(
                            resource_added::<Session>.or_else(resource_changed::<Choices>),
                        ),
                    ),
                )
                    .before(Step::View),
            );
    }
}

/// While the game waits its time stands still: everything that moves by it,
/// people, guns, dust, stands still too, and nothing has to know.
fn hold_the_time(
    paused: Res<Paused>,
    screen: Res<State<Screen>>,
    mut asked: ResMut<Asked>,
    mut time: ResMut<Time<Virtual>>,
) {
    let waits = paused.0 && *screen.get() == Screen::Playing;
    if waits {
        *asked = Asked::default();
    }
    if waits != time.is_paused() {
        if waits {
            time.pause();
        } else {
            time.unpause();
        }
    }
}

/// The car drives as one chose, and changes while one plays. A tape says
/// by itself how it drove.
fn fit_the_car(choices: Res<Choices>, replay: Option<Res<Replay>>, mut session: ResMut<Session>) {
    if replay.is_some() {
        return;
    }
    session.0.fit(choices.0.tuning);
}

fn tick(
    mut session: ResMut<Session>,
    paused: Res<Paused>,
    mut replay: Option<ResMut<Replay>>,
    mut asked: ResMut<Asked>,
    mut seen: ResMut<Seen>,
    mut happened: MessageWriter<Happened>,
) {
    if paused.0 {
        *asked = Asked::default();
        seen.rest();
        return;
    }
    match &mut replay {
        None => session.0.step(&asked.take()),
        Some(replay) => {
            *asked = Asked::default();
            let mut moved = false;
            while !moved && let Some(act) = replay.0.pop_front() {
                moved = session.0.act(act);
            }
            if !moved {
                // The tape is over: everything stays as it was.
                seen.rest();
                return;
            }
        }
    }
    seen.follow(&session.0);
    happened.write_batch(session.0.events().iter().copied().map(Happened));
}

/// Nothing is left of a game: the city is drawn whole again.
fn forget(mut commands: Commands) {
    commands.insert_resource(Seen::default());
}

/// Starts a game that has just been prepared.
pub fn begin(commands: &mut Commands, session: session::Session) {
    commands.insert_resource(Seen::at_rest(&session));
    commands.insert_resource(Asked::default());
    commands.insert_resource(Paused(false));
    commands.insert_resource(Session(session));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_shorter_than_a_step_is_not_lost_and_counts_once() {
        let mut asked = Asked::default();
        asked.pressed.hands.trigger = true;
        asked.pressed.start = true;
        asked.pressed.moves.turn = 0.2;
        let first = asked.take();
        assert!(first.hands.trigger && first.start);
        assert_eq!(first.moves.turn, 0.2);
        assert_eq!(asked.take(), Input::default());
        asked.held.hands.trigger = true;
        assert!(asked.take().hands.trigger && asked.take().hands.trigger);
    }

    #[test]
    fn what_moves_is_drawn_between_two_steps_and_what_goes_home_is_left_alone() {
        use game_app::domain::fixtures::{furnished, sample, world};
        let chair = sample("sedia", Vec2::new(0.0, 2.0));
        let world = Arc::new(furnished(world(), &[chair]));
        let mode = session::Mode::Range;
        let mut game = session::Session::begin(world, "Piazza di prova", mode, 1).expect("a game");
        let mut seen = Seen::at_rest(&game);
        assert_eq!(seen.moved().count(), 0);
        game.stand_at(Vec2::ZERO, 0.0, 0.0);
        let mut input = Input::default();
        input.moves.forward = game_app::domain::units::Axis::clamped(1.0);
        for _ in 0..50 {
            game.step(&input);
            seen.follow(&game);
        }
        assert_eq!(seen.moved().collect::<Vec<_>>(), [0]);
        let at = |part: f32| seen.thing(0, 0, part).expect("moved").expect("there").place;
        let (before, now) = (at(0.0), at(1.0));
        let step = before.distance(now);
        assert!(step > 1e-3 && step < 0.2, "{step}");
        assert!(at(0.5).distance(before.midpoint(now)) < 1e-5);
        assert_eq!(seen.thing(1, 0, 0.5), None);
    }

    #[test]
    fn nothing_shakes_while_the_game_waits() {
        let stand = |east: f32| Stand {
            feet: Vec3::new(east, 0.0, 0.0),
            ..Stand::default()
        };
        let eyes = |east: f32| Eyes {
            at: Vec3::new(east, 1.7, 0.0),
            ..Eyes::default()
        };
        let mut seen = Seen {
            before: eyes(1.0),
            now: eyes(1.1),
            people: vec![(stand(4.0), stand(4.2))],
            ..Seen::default()
        };
        seen.rest();
        for part in [0.0, 0.4, 0.99] {
            assert_eq!(seen.between(part).at.x, 1.1);
            assert_eq!(seen.stand(0, part).feet.x, 4.2);
        }
    }

    #[test]
    fn the_eyes_are_drawn_between_two_steps() {
        let eyes = |x| Eyes {
            at: Vec3::new(x, 0.0, 0.0),
            ..default()
        };
        let seen = Seen {
            before: eyes(1.0),
            now: eyes(3.0),
            ..Seen::default()
        };
        assert_eq!(seen.between(0.5).at.x, 2.0);
        assert_eq!(seen.between(7.0).at.x, 3.0);
    }
}
