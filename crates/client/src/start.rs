//! Starting to play: somebody asks, and as soon as what is around the place
//! where one begins is there, one is in. The rest of the city comes later.

use std::sync::Arc;

use bevy::prelude::*;
use game_app::atlas::Berth;
use game_app::domain::world::Place;
use game_app::errands::{Arrived, Batch};
use game_app::session;
use game_app::settings::Somewhere;

use crate::config::{Capture, Choices, ClientConfig, Script};
use crate::flow::{self, Screen, Step, Town};
use crate::loading::Failure;
use crate::look::palette;
use crate::marks::Marks;
use crate::menu::{MenuSet, Page};
use crate::minimap::Sheet;

/// One plays as soon as the city is there as far as this, in metres: beyond
/// it there are nearly always houses in front.
pub const AROUND: f32 = 250.0;

/// Where one is with starting a game.
#[derive(Resource, Debug, Default)]
pub enum Start {
    /// Nobody asked.
    #[default]
    No,
    /// Asked, and the city is not there yet.
    Asked,
    /// The game is laid; what is around its player is still to come.
    Laid(Box<session::Session>),
    /// It cannot begin: why, for who asked.
    Refused(String),
}

/// What of the city has come, and what has not.
#[derive(Resource, Debug)]
pub struct Coming {
    /// How it is divided.
    pub batches: Arc<[Batch]>,
    /// What is there.
    pub arrived: Arrived,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct StartPlugin;

impl Plugin for StartPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Start>()
            .add_systems(OnEnter(Screen::Menu), hang_curtain)
            .add_systems(
                Update,
                begin
                    .in_set(Step::Input)
                    .after(MenuSet)
                    .run_if(in_state(Screen::Loading).or_else(in_state(Screen::Menu))),
            )
            .add_systems(
                Update,
                draw_curtain
                    .in_set(Step::View)
                    .run_if(in_state(Screen::Menu)),
            );
    }
}

/// What hides the chosen place, behind the menu, until it is there: a city
/// that is half built is not a welcome.
#[derive(Component, Debug)]
struct Curtain {
    /// From 1, closed, to 0.
    closed: f32,
}

/// How long it takes to open, and how long after the place is there it
/// begins: the card has still to learn how to draw it. In seconds.
const OPENS_IN: f32 = 0.6;
const OPENS_AFTER: f32 = 0.5;

/// Where what was chosen is seen from, and which way; of the whole city, and
/// of what the map does not have, its first place.
pub fn outlook(town: &Town, choices: &Choices, marks: &Marks) -> Option<(Vec2, f32)> {
    let first = || town.0.places().first();
    let seen = |place: &Place| (place.seen_from, place.yaw);
    match &choices.0.place {
        Somewhere::Place(name) => town.0.place(name).or_else(first).map(seen),
        Somewhere::Everywhere => first().map(seen),
        Somewhere::Mine(name) => {
            let stand = marks.0.berth(name).map(Berth::stand);
            let stand = stand.filter(|stand| town.0.holds(stand.at));
            let mine = stand.map(|stand| (stand.at, stand.yaw));
            mine.or_else(|| first().map(seen))
        }
    }
}

fn is_there(coming: &Coming, town: &Town, choices: &Choices, marks: &Marks) -> bool {
    outlook(town, choices, marks)
        .is_none_or(|(at, _)| coming.arrived.is_ready(&coming.batches, at, AROUND))
}

fn hang_curtain(
    (town, coming): (Option<Res<Town>>, Option<Res<Coming>>),
    (choices, marks): (Res<Choices>, Res<Marks>),
    mut commands: Commands,
) {
    let there = town
        .zip(coming)
        .is_some_and(|(town, coming)| is_there(&coming, &town, &choices, &marks));
    let closed = if there { 0.0 } else { 1.0 };
    commands.spawn((
        DespawnOnExit(Screen::Menu),
        Curtain { closed },
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(palette::NIGHT.with_alpha(closed)),
        GlobalZIndex(5),
    ));
}

fn draw_curtain(
    (town, coming): (Option<Res<Town>>, Option<Res<Coming>>),
    (choices, marks): (Res<Choices>, Res<Marks>),
    time: Res<Time<Real>>,
    mut since: Local<f32>,
    curtain: Single<(&mut Curtain, &mut BackgroundColor)>,
) {
    let (mut curtain, mut colour) = curtain.into_inner();
    let there = town
        .zip(coming)
        .is_some_and(|(town, coming)| is_there(&coming, &town, &choices, &marks));
    // Slow frames are those in which there is most to do: they count less.
    let passed = time.delta_secs().min(0.05);
    *since = if there { *since + passed } else { 0.0 };
    let wanted = if !there {
        1.0
    } else if *since > OPENS_AFTER {
        (curtain.closed - passed / OPENS_IN).max(0.0)
    } else {
        curtain.closed
    };
    if wanted != curtain.closed {
        curtain.closed = wanted;
        colour.0 = palette::NIGHT.with_alpha(wanted);
    }
}

fn begin(
    (town, sheet, coming): (Option<Res<Town>>, Option<Res<Sheet>>, Option<Res<Coming>>),
    (choices, marks): (Res<Choices>, Res<Marks>),
    config: Res<ClientConfig>,
    screen: Res<State<Screen>>,
    mut start: ResMut<Start>,
    mut page: ResMut<Page>,
    mut next: ResMut<NextState<Screen>>,
    mut games: Local<u64>,
    mut commands: Commands,
) {
    let (Some(town), Some(sheet), Some(coming)) = (town, sheet, coming) else {
        return;
    };
    if let Start::Asked = *start {
        *start = match lay(&town, (&choices, &marks), &config, *games) {
            Ok(game) => Start::Laid(Box::new(game)),
            Err(problem) if *screen.get() == Screen::Loading => {
                // Asked on the command line: there is no page to say it on.
                commands.insert_resource(Failure(problem));
                next.set(Screen::Failed);
                Start::No
            }
            Err(problem) => Start::Refused(problem),
        };
        *games += 1;
    }
    let Start::Laid(game) = &*start else { return };
    let ready = if config.capture.is_some() {
        // A picture shows the whole city, always the same.
        coming.arrived.is_whole() && sheet.is_drawn
    } else {
        let at = game.body().at();
        coming.arrived.is_ready(&coming.batches, at, AROUND)
    };
    if ready && let Start::Laid(game) = core::mem::take(&mut *start) {
        info!("one plays");
        *page = Page::None;
        flow::begin(&mut commands, *game);
        next.set(Screen::Playing);
    }
}

/// Lays a game as it was chosen; the first one of those asked for on the
/// command line begins where it says.
fn lay(
    town: &Town,
    (choices, marks): (&Choices, &Marks),
    config: &ClientConfig,
    games: u64,
) -> Result<session::Session, String> {
    let (world, chosen) = (Arc::clone(&town.0), &choices.0);
    let straight = config.straight_in && games == 0;
    if let Some(tape) = config.replay.as_ref().filter(|_| straight) {
        let game = session::Session::of_a_tape(world, tape);
        return game.ok_or_else(|| crate::text::NO_CAR.to_owned());
    }
    let seed = if straight {
        config.seed
    } else {
        config
            .seed
            .wrapping_mul(1_000_003)
            .wrapping_add(games.wrapping_add(1))
    };
    let first = world.places().first().map(|place| place.name.clone());
    let whence = match (&chosen.place, first) {
        // On the command line one may say nothing.
        (Somewhere::Place(name), Some(first)) if straight && name.is_empty() => {
            session::Whence::Place(first)
        }
        (place, _) => place.whence(&marks.0),
    };
    let mut game = session::Session::begin(world, whence, chosen.mode(), seed)
        .map_err(|problem| problem.to_string())?;
    if !straight {
        return Ok(game);
    }
    if let Some(view) = config.viewpoint {
        let yaw = game_app::domain::math::yaw_of_bearing(view.bearing);
        let at = Vec2::new(view.east, view.north);
        game.stand_at(at, yaw, view.pitch.to_radians());
    }
    let over = |plan: &Capture| plan.script == Script::Over;
    if config.capture.as_ref().is_some_and(over) {
        game.throw_over();
    }
    Ok(game)
}
