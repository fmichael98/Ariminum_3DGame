//! The heartbeat of the client: where the game lives and how it advances.
//!
//! * The game advances in `FixedUpdate`, exactly [`TICK_RATE`] times per
//!   second of game time, whatever the display does. What moves is drawn
//!   between the last two steps ([`Seen`]).
//! * What happened in a step goes out as [`Happened`] messages.
//! * Only this module changes the [`Session`].

use std::sync::Arc;

use bevy::prelude::*;
use game_app::domain::units::TICK_RATE;
use game_app::domain::world::World;
use game_app::ports::Origin;
use game_app::seen;
use game_app::session::{self, Event};

use crate::config::Choices;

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

/// The places with room for a match, and the one that is all of them.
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

/// See [`seen::Asked`].
#[derive(Resource, Debug, Default, Clone, Copy, Deref, DerefMut)]
pub struct Asked(pub seen::Asked);

/// See [`seen::Seen`].
#[derive(Resource, Debug, Default, Clone, Deref, DerefMut)]
pub struct Seen(pub seen::Seen);

/// Whether the game waits.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Paused(pub bool);

/// See the [module docs](self).
#[derive(Debug)]
pub struct FlowPlugin;

impl Plugin for FlowPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(f64::from(TICK_RATE)))
            .init_state::<Screen>()
            .init_resource::<Asked>()
            .init_resource::<Seen>()
            .init_resource::<Paused>()
            .add_message::<Happened>()
            .configure_sets(Update, (Step::Input, Step::View, Step::Effects).chain())
            .add_systems(FixedUpdate, tick.run_if(in_state(Screen::Playing)))
            .add_systems(
                Update,
                (
                    hold_the_time,
                    fit_the_tyres.run_if(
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

/// The car has the tyres one chose, and changes them while one plays.
fn fit_the_tyres(choices: Res<Choices>, mut session: ResMut<Session>) {
    session.0.fit(choices.0.tyres);
}

fn tick(
    mut session: ResMut<Session>,
    paused: Res<Paused>,
    mut asked: ResMut<Asked>,
    mut seen: ResMut<Seen>,
    mut happened: MessageWriter<Happened>,
) {
    if paused.0 {
        *asked = Asked::default();
        seen.rest();
        return;
    }
    session.0.step(&asked.take());
    seen.follow(&session.0);
    happened.write_batch(session.0.events().iter().copied().map(Happened));
}

/// Starts a game that has just been prepared.
pub fn begin(commands: &mut Commands, session: session::Session) {
    commands.insert_resource(Seen(seen::Seen::at_rest(&session)));
    commands.insert_resource(Asked::default());
    commands.insert_resource(Paused(false));
    commands.insert_resource(Session(session));
}
