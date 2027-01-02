//! Preparing the city behind the menu.
//!
//! A thread of its own asks the source what can be known at once, and the
//! menu opens; then it reads the city and prepares it with as many others
//! as there are cores, what is around the chosen place first
//! ([`errands`](game_app::errands)). What is ready goes to the renderer a
//! little at a time, whether one is still choosing or already playing.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use bevy::prelude::*;
use game_app::chart::Chart;
use game_app::domain::world::{Place, PlaceKind, World};
use game_app::errands::{self, Arrived, Batch, Errands};
use game_app::kept::{self, CityLifts, Shelf};
use game_app::ports::{CitySource, Glimpse, Larder, Origin};
use game_app::session::{self, Whence};
use game_app::settings::Somewhere;

use crate::city::{Cloth, Fitting, Parcel, Wardrobe};
use crate::config::{Choices, ClientConfig};
use crate::flow::{Arenas, MapOrigin, Screen, Session, Town};
use crate::look::{Fonts, palette, written};
use crate::marks::Marks;
use crate::menu::Page;
use crate::minimap::Sheet;
use crate::night::{self, PaintedSky};
use crate::start::{AROUND, Coming, Start};
use crate::text;
use crate::weave::Woven;

/// How many bytes a second are handed to the card: while one plays, as many
/// as go unnoticed; while one chooses, or looks at the title, all it bears.
const WHILE_PLAYING: f32 = 400.0e6;
const WHILE_CHOOSING: f32 = 4000.0e6;
/// However long a frame was, no more than this part of a second is made up
/// for, or a slow one would make the next one slower.
const LONGEST_FRAME: f32 = 0.1;

/// What the working thread tells the window.
enum Note {
    /// What it is doing now.
    Doing(&'static str),
    /// It could not go on.
    Failed(String),
    /// What is known at once; and where one can play, as far as is known.
    Glimpse(Origin, Vec<Place>, Vec<String>),
    /// The city can be played in; its pieces will follow.
    Town(Box<Ready>),
    /// Where there is room for a match.
    Arenas(Vec<String>),
    /// The city from above.
    Chart(Box<Chart>),
    /// Something ready to be seen.
    Parcel(Parcel),
}

/// What there is when one can play.
struct Ready {
    world: Arc<World>,
    batches: Arc<[Batch]>,
    cloth: Cloth,
    sky: PaintedSky,
}

/// Where the city comes from, until the thread takes it, and what the
/// thread says. (Behind locks only because resources are shared.)
#[derive(Resource)]
pub struct Loader {
    source: Mutex<Option<(Box<dyn CitySource>, Box<dyn Larder>)>>,
    notes: Mutex<Option<Receiver<Note>>>,
    /// Around which point of the plan the city is needed first.
    focus: Arc<Mutex<Vec2>>,
}

impl core::fmt::Debug for Loader {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Loader").finish_non_exhaustive()
    }
}

impl Loader {
    /// A loader that will read the city from `source`, and keep in `larder`
    /// what need not be worked out again.
    pub fn new(source: Box<dyn CitySource>, larder: Box<dyn Larder>) -> Self {
        Self {
            source: Mutex::new(Some((source, larder))),
            notes: Mutex::new(None),
            focus: Arc::default(),
        }
    }
}

/// The places of the map, as soon as they are known.
#[derive(Resource, Debug)]
pub struct Places(pub Vec<Place>);

/// What is being done for the city, in words; empty when it is all there.
#[derive(Resource, Debug, Default)]
pub struct Doing(pub String);

/// Why the city could not be shown.
#[derive(Resource, Debug)]
pub struct Failure(pub String);

/// The line that says what is being done.
#[derive(Component, Debug)]
struct Status;

/// See the [module docs](self).
#[derive(Debug)]
pub struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Doing>()
            .add_systems(Startup, (begin, title_page))
            .add_systems(
                Update,
                (
                    follow,
                    hand_over.run_if(resource_exists::<Fitting>),
                    look_where.run_if(resource_exists::<Places>),
                    tell.run_if(in_state(Screen::Loading)),
                )
                    .chain(),
            )
            .add_systems(OnEnter(Screen::Failed), failure_page);
    }
}

/// A lock is only held to read or write a value: nobody leaves it broken.
fn locked<T>(what: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The work of the thread, from the files to the last piece of the city.
struct Work {
    source: Box<dyn CitySource>,
    larder: Box<dyn Larder>,
    /// Around which point one begins, when it is a place of one's own; the
    /// name of the place, when it is one of the map.
    place: Result<Vec2, String>,
    focus: Arc<Mutex<Vec2>>,
    notes: Sender<Note>,
}

impl Work {
    fn say(&self, note: Note) {
        // A closed channel means the window is gone: nothing to tell anybody.
        drop(self.notes.send(note));
    }

    fn run(&self) -> Result<(), String> {
        let told = self.source.glimpse().map_err(|e| e.to_string())?;
        let Glimpse {
            mark,
            places,
            start,
            origin,
        } = told;
        let shelf = Shelf::of(&*self.larder, &mark);
        let arenas = shelf.take::<kept::Arenas>().map(|kept| kept.0);
        *locked(&self.focus) = match &self.place {
            Ok(at) => *at,
            Err(name) => {
                let chosen = places.iter().find(|place| place.name == *name);
                chosen.map_or(start, |place| place.seen_from)
            }
        };
        // Until somebody has looked, every place may have room.
        let maybe = || {
            let named = places.iter().filter(|one| one.kind != PlaceKind::Other);
            named.map(|place| place.name.clone()).collect()
        };
        let known = arenas.clone().unwrap_or_else(maybe);
        self.say(Note::Glimpse(origin, places.clone(), known));
        let (city, sky) = std::thread::scope(|scope| {
            let sky = scope.spawn(night::paint_sky);
            let city = self
                .source
                .load(&mut |stage| self.say(Note::Doing(text::stage(stage))));
            (city, sky.join().unwrap_or_default())
        });
        let city = city.map_err(|e| e.to_string())?;
        self.say(Note::Doing(text::DRESSING));
        let (world, scenery) = (Arc::new(city.world), city.scenery);
        let batches: Arc<[Batch]> = errands::batches(&scenery).into();
        self.say(Note::Town(Box::new(Ready {
            world: Arc::clone(&world),
            batches: Arc::clone(&batches),
            cloth: Cloth::of(&scenery, &*city.gallery),
            sky,
        })));
        let wardrobe = Wardrobe::new(&scenery, &*city.gallery, &batches, shelf.take());
        self.dress(&wardrobe, &batches, shelf, || {
            self.survey(&world, shelf, arenas.is_some());
        });
        Ok(())
    }

    /// What is worked out of the city besides its looks: where one can play,
    /// and how it is from above.
    fn survey(&self, world: &World, shelf: Shelf<'_>, arenas_known: bool) {
        let chart = shelf.take::<Chart>().unwrap_or_else(|| {
            let chart = Chart::of(world);
            keep(shelf, &chart);
            chart
        });
        self.say(Note::Chart(Box::new(chart)));
        if !arenas_known {
            let arenas = kept::Arenas(session::arenas(world));
            keep(shelf, &arenas);
            self.say(Note::Arenas(arenas.0));
        }
    }

    /// Prepares every batch, the nearest first, on every core but one;
    /// `meanwhile` is done as soon as one can play.
    fn dress(
        &self,
        wardrobe: &Wardrobe<'_>,
        batches: &[Batch],
        shelf: Shelf<'_>,
        meanwhile: impl FnOnce() + Send,
    ) {
        let errands = Mutex::new(Errands::new(batches.len(), wardrobe.pictures()));
        let found: Mutex<BTreeMap<usize, _>> = Mutex::default();
        let whole = AtomicBool::new(true);
        let work = |within: f32| {
            while let Some(errand) = {
                let from = *locked(&self.focus);
                locked(&errands).next(batches, from, within)
            } {
                match wardrobe.run(errand) {
                    Ok((parcel, lifts)) => {
                        if let Parcel::Batch(batch, ..) = &parcel {
                            let pieces = batches.get(*batch).map(|batch| &batch.pieces);
                            let pieces = pieces.into_iter().flatten().copied();
                            locked(&found).extend(pieces.zip(lifts));
                        }
                        self.say(Note::Parcel(parcel));
                    }
                    Err(problem) => {
                        whole.store(false, Ordering::Relaxed);
                        self.say(Note::Failed(problem.to_string()));
                    }
                }
            }
        };
        let cores = std::thread::available_parallelism().map_or(2, usize::from);
        // One core stays with who is at the menu, or plays.
        let crew = cores.saturating_sub(1).max(1);
        for (within, other) in [(AROUND, None), (f32::INFINITY, Some(meanwhile))] {
            std::thread::scope(|scope| {
                if let Some(other) = other {
                    scope.spawn(other);
                }
                for _ in 0..crew {
                    scope.spawn(|| work(within));
                }
            });
        }
        if wardrobe.is_from_scratch() && whole.into_inner() {
            let mut found = found.into_inner().unwrap_or_else(PoisonError::into_inner);
            let pieces = 0..wardrobe.pieces();
            let lifts = pieces.map(|piece| found.remove(&piece).unwrap_or_default());
            keep(shelf, &CityLifts(lifts.collect()));
        }
    }
}

/// Puts something on the shelf. If it cannot be, it will be worked out again
/// the next time: slower, and nothing else.
fn keep<T: kept::Keep>(shelf: Shelf<'_>, what: &T) {
    if let Err(problem) = shelf.put(what) {
        warn!("«{}» is not kept: {problem}", T::NAME);
    }
}

fn begin(
    loader: Res<Loader>,
    (config, marks): (Res<ClientConfig>, Res<Marks>),
    mut start: ResMut<Start>,
    mut commands: Commands,
    mut screen: ResMut<NextState<Screen>>,
) {
    let Some((source, larder)) = locked(&loader.source).take() else {
        return;
    };
    if config.straight_in {
        *start = Start::Asked;
    }
    let (notes, receiver) = channel();
    let work = Work {
        source,
        larder,
        place: match config.settings.place.whence(&marks.0) {
            Whence::Mine(berth) => Ok(berth.stand().at),
            Whence::Place(name) => Err(name),
            Whence::Everywhere => Err(String::new()),
        },
        focus: Arc::clone(&loader.focus),
        notes,
    };
    let work = move || {
        if let Err(problem) = work.run() {
            work.say(Note::Failed(problem));
        }
    };
    match std::thread::Builder::new()
        .name("city".to_owned())
        .spawn(work)
    {
        Ok(_) => *locked(&loader.notes) = Some(receiver),
        Err(problem) => {
            commands.insert_resource(Failure(problem.to_string()));
            screen.set(Screen::Failed);
        }
    }
}

fn page() -> impl Bundle {
    (
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(14),
            ..default()
        },
        BackgroundColor(palette::NIGHT),
        GlobalZIndex(10),
    )
}

fn title_page(mut commands: Commands, fonts: Res<Fonts>) {
    commands.spawn((
        page(),
        DespawnOnExit(Screen::Loading),
        children![
            written(&fonts.title, 136.0, palette::CHALK, text::TITLE),
            written(&fonts.bold, 32.0, palette::AMBER, text::SUBTITLE),
            Node {
                height: px(70),
                ..default()
            },
            (
                written(&fonts.body, 24.0, palette::DUST, text::STARTING),
                Status
            ),
            Node {
                height: px(90),
                ..default()
            },
            written(&fonts.body, 16.0, palette::DUST, text::CREDIT),
        ],
    ));
}

fn failure_page(mut commands: Commands, fonts: Res<Fonts>, failure: Option<Res<Failure>>) {
    let why = failure.map_or_else(String::new, |failure| failure.0.clone());
    commands.spawn((
        page(),
        children![
            written(&fonts.bold, 48.0, palette::AMBER, text::FAILED),
            (
                written(&fonts.body, 24.0, palette::CHALK, &why),
                Node {
                    max_width: percent(80),
                    ..default()
                }
            ),
            written(&fonts.body, 20.0, palette::DUST, text::FAILED_HINT),
        ],
    ));
}

/// Says what is being done, while there is no menu yet.
fn tell(doing: Res<Doing>, mut status: Single<&mut Text, With<Status>>) {
    if doing.is_changed() && !doing.0.is_empty() {
        status.0.clone_from(&doing.0);
    }
}

/// Hears what the thread has to say.
fn follow(
    loader: Res<Loader>,
    config: Res<ClientConfig>,
    (state, mut screen): (Res<State<Screen>>, ResMut<NextState<Screen>>),
    (mut doing, mut page): (ResMut<Doing>, ResMut<Page>),
    (mut fitting, mut sheet): (Option<ResMut<Fitting>>, Option<ResMut<Sheet>>),
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    (mut materials, mut woven): (ResMut<Assets<StandardMaterial>>, ResMut<Assets<Woven>>),
    choices: Res<Choices>,
) {
    let notes = locked(&loader.notes);
    let Some(notes) = notes.as_ref() else { return };
    // What changes what there is in the world is heard one a frame: what
    // comes after it may need it.
    for note in notes.try_iter() {
        match note {
            Note::Doing(what) => what.clone_into(&mut doing.0),
            Note::Failed(problem) => {
                error!("the city is not whole: {problem}");
                // Who already plays goes on with what is there.
                if *state.get() != Screen::Playing {
                    *page = Page::None;
                    commands.insert_resource(Failure(problem));
                    screen.set(Screen::Failed);
                }
            }
            Note::Glimpse(origin, places, arenas) => {
                let made = &origin.version;
                info!("map {} of {} {}", made.commit, made.date, made.branch);
                commands.insert_resource(MapOrigin(origin));
                commands.insert_resource(Places(places));
                commands.insert_resource(Arenas(arenas));
                if !config.straight_in {
                    screen.set(Screen::Menu);
                }
            }
            Note::Town(ready) => {
                let Ready {
                    world,
                    batches,
                    cloth,
                    sky,
                } = *ready;
                let (many, pictures) = (batches.len(), cloth.pictures);
                info!(
                    "{} triangles in {many} batches, {pictures} pictures",
                    cloth.triangles
                );
                commands.insert_resource(Coming {
                    arrived: Arrived::nothing(many, pictures),
                    batches,
                });
                let fitting = Fitting::begin(
                    &mut commands,
                    cloth,
                    sky,
                    &mut meshes,
                    &mut images,
                    (&mut materials, &mut woven),
                    choices.0.quality,
                );
                commands.insert_resource(fitting);
                commands.insert_resource(Sheet::promised(&world, &images));
                commands.insert_resource(Town(world));
                return;
            }
            Note::Arenas(arenas) => commands.insert_resource(Arenas(arenas)),
            Note::Chart(chart) => {
                if let Some(sheet) = &mut sheet {
                    sheet.draw(*chart, &mut images);
                }
            }
            Note::Parcel(parcel) => {
                if let Some(fitting) = &mut fitting {
                    fitting.take(parcel);
                }
            }
        }
    }
}

/// Hands to the renderer what is ready, a little at a time.
fn hand_over(
    (screen, time): (Res<State<Screen>>, Res<Time<Real>>),
    choices: Res<Choices>,
    mut fitting: ResMut<Fitting>,
    mut coming: ResMut<Coming>,
    mut doing: ResMut<Doing>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
) {
    if coming.arrived.is_whole() {
        return;
    }
    let rate = if *screen.get() == Screen::Playing {
        WHILE_PLAYING
    } else {
        WHILE_CHOOSING
    };
    let most = (rate * time.delta_secs().min(LONGEST_FRAME)) as usize;
    let hour = choices.0.hour;
    let done = fitting.hand_over(most, hour, &mut commands, &mut meshes, &mut images);
    if done.is_empty() {
        return;
    }
    for errand in done {
        coming.arrived.note(errand);
    }
    doing.0 = if coming.arrived.is_whole() {
        info!("the city is whole");
        String::new()
    } else {
        text::dressed(coming.arrived.part())
    };
}

/// Tells the thread where the city is needed first: around who plays, or is
/// about to; around the chosen place otherwise.
fn look_where(
    loader: Res<Loader>,
    (places, marks): (Res<Places>, Res<Marks>),
    choices: Res<Choices>,
    start: Res<Start>,
    session: Option<Res<Session>>,
    screen: Res<State<Screen>>,
) {
    let chosen = || match &choices.0.place {
        Somewhere::Place(name) => {
            let mut all = places.0.iter();
            let place = all.find(|place| place.name == *name);
            place.map(|place| place.seen_from)
        }
        Somewhere::Mine(name) => marks.0.berth(name).map(|berth| berth.stand().at),
        Somewhere::Everywhere => None,
    };
    let at = match (&*start, session) {
        (Start::Laid(game), _) => Some(game.body().at()),
        (_, Some(session)) if *screen.get() == Screen::Playing => Some(session.0.body().at()),
        _ => chosen(),
    };
    if let Some(at) = at {
        *locked(&loader.focus) = at;
    }
}
