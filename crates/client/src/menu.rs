//! The pages one chooses from: the first one, over the city, and the one
//! that opens while the game waits. Mouse, keys or pad, as one likes: with
//! any of them alone one gets everywhere.
//!
//! What is chosen lives in [`Choices`]; who depends on it follows by itself.
//! When a page is left, the choices go in the drawer. What each page has in
//! it is in `rows`, how it is drawn in `sheet`; the large map and the page
//! where one writes a name have a module of their own.

mod outside;
mod rows;
mod sheet;

use bevy::ecs::system::SystemParam;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{Pressed, RelativeCursorPosition};
use bevy::window::{Monitor, PrimaryMonitor, PrimaryWindow};
use game_app::ports::Drawer;
use game_app::settings::{Play, Somewhere, next_of};

pub use self::outside::present_mode;
use self::rows::{Row, Seat, Shape};
use self::sheet::{Arrow, Segment, Track};
use crate::config::{Choices, ClientConfig};
use crate::flow::{Arenas, Paused, Screen, Session, Step, Town};
use crate::loading::Places;
use crate::marks::Marks;
use crate::naming::Naming;
use crate::pad;
use crate::start::Start;
use crate::tuner::Panel;
use crate::worldmap::Opening;

/// The page that is open.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    /// None: one plays.
    #[default]
    None,
    /// The first.
    Main,
    /// While the game waits.
    Pause,
    /// How the game feels, looks and sounds.
    Settings(Tab),
    /// The places of one's own.
    Places,
    /// Where one writes the name of one: [`naming`](crate::naming).
    Name,
    /// The large map: [`worldmap`](crate::worldmap).
    Map,
    /// Sources and licences.
    Credits,
}

/// The pages of the settings, side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    /// What one hears.
    Sound,
    /// What one sees.
    Picture,
    /// Mouse and car.
    Hands,
}

impl Tab {
    /// From the left.
    pub const ALL: [Self; 3] = [Self::Sound, Self::Picture, Self::Hands];
}

/// Where things are kept until the next time.
#[derive(Resource)]
pub struct Kept(pub Box<dyn Drawer>);

impl core::fmt::Debug for Kept {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Kept").finish_non_exhaustive()
    }
}

impl Kept {
    /// Keeps what was chosen.
    pub fn write(&self, choices: &Choices) {
        if let Err(problem) = self.0.write(&choices.0.write()) {
            warn!("the choices are not kept: {problem}");
        }
    }
}

/// Which line is chosen.
#[derive(Resource, Debug, Default)]
pub struct Chosen {
    line: usize,
    /// What of a place of one's own.
    column: usize,
    /// The place that goes if one asks once more.
    sure: Option<usize>,
    /// What is said below.
    pub(crate) said: String,
}

/// Where one is, for the pages.
#[derive(SystemParam)]
struct Given<'w, 's> {
    arenas: Option<Res<'w, Arenas>>,
    session: Option<Res<'w, Session>>,
    screen: Res<'w, State<Screen>>,
    monitors: Query<'w, 's, &'static Monitor, With<PrimaryMonitor>>,
}

impl Given<'_, '_> {
    fn seat<'a>(&'a self, choices: &'a Choices, marks: &'a Marks, chosen: &Chosen) -> Seat<'a> {
        let monitor = self.monitors.iter().next();
        Seat {
            settings: &choices.0,
            atlas: &marks.0,
            arenas: self.arenas.as_ref().map_or(&[], |arenas| &arenas.0),
            screen: monitor.map_or((0, 0), |one| (one.physical_width, one.physical_height)),
            playing: self.playing(),
            column: chosen.column,
            sure: chosen.sure,
        }
    }

    fn playing(&self) -> Option<Play> {
        let here = *self.screen.get() == Screen::Playing;
        let game = self.session.as_ref().filter(|_| here)?;
        Some(if game.0.drive().is_some() {
            Play::Drive
        } else if game.0.is_armed() {
            Play::Shooter
        } else {
            Play::Explore
        })
    }
}

/// Something asked for in this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    Do(Row),
    Turn(Row, i32),
    Pick(Row, usize),
}

/// What is done here, before the keys of the game are read.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MenuSet;

/// See the [module docs](self).
#[derive(Debug)]
pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Page>()
            .init_resource::<Chosen>()
            .add_systems(OnEnter(Screen::Menu), open)
            .add_systems(
                Update,
                (
                    first_place.run_if(resource_exists_and_changed::<Arenas>),
                    pause.run_if(in_state(Screen::Playing)),
                    choose,
                    drag,
                    sheet::lay,
                    sheet::fill,
                )
                    .chain()
                    .in_set(MenuSet)
                    .in_set(Step::Input)
                    .run_if(not(in_state(Screen::Loading))),
            )
            .add_systems(
                Update,
                (outside::drift, sheet::point_the_chart)
                    .in_set(Step::View)
                    .run_if(in_state(Screen::Menu).and_then(resource_exists::<Town>)),
            )
            .add_systems(Update, (outside::dress_the_window, outside::tune));
    }
}

/// The place of the last time, if the map still has it.
fn first_place(
    arenas: Res<Arenas>,
    places: Option<Res<Places>>,
    marks: Res<Marks>,
    mut choices: ResMut<Choices>,
) {
    let known = match &choices.0.place {
        Somewhere::Everywhere => true,
        Somewhere::Mine(name) => marks.0.berth(name).is_some(),
        Somewhere::Place(name) => {
            let named = |places: Res<Places>| places.0.iter().any(|place| place.name == *name);
            arenas.0.contains(name) || places.is_some_and(named)
        }
    };
    if !known && let Some(first) = arenas.0.first() {
        choices.0.place = Somewhere::Place(first.clone());
    }
}

fn open(mut page: ResMut<Page>, mut chosen: ResMut<Chosen>) {
    *page = Page::Main;
    *chosen = Chosen::default();
}

/// Esc, or another window in front: the game waits. M: it waits behind the
/// large map.
fn pause(
    (keys, pads): (Res<ButtonInput<KeyCode>>, Query<&Gamepad>),
    (config, panel): (Res<ClientConfig>, Res<Panel>),
    window: Single<&Window, With<PrimaryWindow>>,
    mut page: ResMut<Page>,
    mut chosen: ResMut<Chosen>,
    mut map: ResMut<Opening>,
    mut paused: ResMut<Paused>,
) {
    if *page == Page::None && config.capture.is_none() {
        // The frame in which the page opens does nothing else.
        let asked = keys.just_pressed(KeyCode::Escape) || pad::pressed(&pads, GamepadButton::Start);
        // With LB it says «here there is a problem».
        let view = pad::pressed(&pads, GamepadButton::Select)
            && !pad::held(&pads, GamepadButton::LeftTrigger);
        if asked && !panel.is_typing() || !window.focused {
            *page = Page::Pause;
            *chosen = Chosen::default();
        } else if view || keys.just_pressed(KeyCode::KeyM) && !panel.is_typing() {
            map.open(&mut page);
        }
    }
    paused.set_if_neq(Paused(*page != Page::None));
}

/// A key that is held goes on by itself after this long, and then this
/// often, in seconds.
const HELD: (f32, f32) = (0.38, 0.055);

/// What keys and pad ask of a page in a frame.
#[derive(Debug, Default)]
struct Hand {
    /// Lines down (+) or up (−).
    down: i32,
    /// Steps to the right (+) or to the left (−).
    aside: i32,
    /// The same, while they are held.
    still: i32,
    /// Another of the pages that are side by side.
    tab: i32,
    done: bool,
    back: bool,
}

impl Hand {
    fn now(keys: &ButtonInput<KeyCode>, pads: &Query<&Gamepad>, stick: &mut IVec2) -> Self {
        let flick = pad::flicked(pads, stick);
        let key = |of: [KeyCode; 2]| i32::from(keys.any_just_pressed(of));
        let held = |of: [KeyCode; 2]| i32::from(keys.any_pressed(of));
        let (right, left) = (
            [KeyCode::ArrowRight, KeyCode::KeyD],
            [KeyCode::ArrowLeft, KeyCode::KeyA],
        );
        let down = key([KeyCode::ArrowDown, KeyCode::KeyS]);
        let up = key([KeyCode::ArrowUp, KeyCode::KeyW]);
        let done = [KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space];
        let back = [GamepadButton::East, GamepadButton::Start];
        let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        let other = if shift { -1 } else { 1 };
        let button = |button| i32::from(pad::pressed(pads, button));
        Self {
            down: down - up - flick.y,
            aside: key(right) - key(left) + flick.x,
            still: (held(right) - held(left) + stick.x).signum(),
            tab: i32::from(keys.just_pressed(KeyCode::Tab)) * other
                + button(GamepadButton::RightTrigger)
                - button(GamepadButton::LeftTrigger),
            done: keys.any_just_pressed(done) || pad::pressed(pads, GamepadButton::South),
            back: keys.just_pressed(KeyCode::Escape)
                || back.into_iter().any(|button| pad::pressed(pads, button)),
        }
    }
}

/// How long a key or a stick has been held to a side.
#[derive(Debug, Default)]
struct Holding {
    stick: IVec2,
    seconds: f32,
}

impl Holding {
    /// The steps of a line in this frame: one when pressed, then many.
    fn steps(&mut self, hand: &Hand, seconds: f32) -> i32 {
        if hand.aside != 0 || hand.still == 0 {
            self.seconds = 0.0;
            return hand.aside;
        }
        self.seconds += seconds;
        if self.seconds < HELD.0 {
            return 0;
        }
        self.seconds -= HELD.1;
        hand.still
    }
}

/// Begins a game from somewhere, from a page or from the middle of another
/// game.
pub(crate) fn begin_from(
    place: Somewhere,
    choices: &mut Choices,
    (start, page): (&mut Start, &mut Page),
    (screen, next): (Screen, &mut NextState<Screen>),
) {
    choices.0.place = place;
    *start = Start::Asked;
    *page = Page::Main;
    if screen == Screen::Playing {
        next.set(Screen::Menu);
    }
}

/// The page one comes back to.
pub(crate) fn home(screen: Screen) -> Page {
    if screen == Screen::Playing {
        Page::Pause
    } else {
        Page::Main
    }
}

/// Reads mouse, keys and pad, and does what they ask.
fn choose(
    (keys, pads, time): (Res<ButtonInput<KeyCode>>, Query<&Gamepad>, Res<Time<Real>>),
    lines: Query<(Ref<Hovered>, &Row)>,
    pressed: Query<(Option<&Row>, Option<&Arrow>, Option<&Segment>), Added<Pressed>>,
    (given, kept): (Given, Option<Res<Kept>>),
    (mut choices, mut marks): (ResMut<Choices>, ResMut<Marks>),
    (mut start, mut page): (ResMut<Start>, ResMut<Page>),
    mut chosen: ResMut<Chosen>,
    mut next: ResMut<NextState<Screen>>,
    (mut exit, mut panel): (MessageWriter<AppExit>, ResMut<Panel>),
    (mut naming, mut map): (ResMut<Naming>, ResMut<Opening>),
    mut holding: Local<Holding>,
) {
    let now = *page;
    let rows = now.rows(&given.seat(&choices, &marks, &chosen));
    let hand = Hand::now(&keys, &pads, &mut holding.stick);
    if rows.is_empty() || page.is_changed() {
        return;
    }
    let mut asked: Option<Ask> = None;
    for (hovered, row) in &lines {
        // The mouse chooses when it moves, not when it lies there.
        if hovered.get()
            && hovered.is_changed()
            && let Some(line) = rows.iter().position(|one| one == row)
        {
            chosen.line = line;
        }
    }
    for (row, arrow, segment) in &pressed {
        if let Some(Arrow(row, steps)) = arrow {
            asked = Some(Ask::Turn(*row, *steps));
        } else if let Some(Segment(row, at)) = segment {
            asked = Some(Ask::Pick(*row, *at));
        } else if let Some(row) = row
            && asked.is_none()
        {
            asked = Some(Ask::Do(*row));
        }
    }
    if hand.down != 0 {
        chosen.line = (chosen.line as i32 + hand.down).rem_euclid(rows.len() as i32) as usize;
        chosen.sure = None;
    }
    let row = rows[chosen.line.min(rows.len() - 1)];
    let shape = row.shape(&given.seat(&choices, &marks, &chosen), now);
    let many = matches!(shape, Shape::Slide(..) | Shape::Turn(_));
    let steps = if many {
        holding.steps(&hand, time.delta_secs())
    } else {
        hand.aside
    };
    if steps != 0 && shape != Shape::Act {
        asked = Some(Ask::Turn(row, steps));
    }
    if hand.tab != 0 && rows.contains(&Row::Tabs) {
        asked = Some(Ask::Turn(Row::Tabs, hand.tab));
    }
    if hand.done {
        asked = Some(Ask::Do(row));
    }
    if hand.back {
        asked = match now {
            Page::Pause => Some(Ask::Do(Row::Resume)),
            _ => rows.contains(&Row::Back).then_some(Ask::Do(Row::Back)),
        };
    }
    let Some(asked) = asked else { return };

    // Who changes something is not waiting any more for what was asked.
    *start = Start::No;
    chosen.said.clear();
    let screen = *given.screen.get();
    let seat = given.seat(&choices, &marks, &chosen);
    let act = match asked {
        Ask::Turn(Row::Tabs, steps) => {
            if let Page::Settings(tab) = now {
                *page = Page::Settings(next_of(&Tab::ALL, tab, steps));
                chosen.line = 0;
            }
            return;
        }
        Ask::Pick(Row::Tabs, at) => {
            if let Some(tab) = Tab::ALL.get(at) {
                *page = Page::Settings(*tab);
                chosen.line = 0;
            }
            return;
        }
        Ask::Do(Row::Tabs) => return,
        Ask::Turn(Row::Berth(_), steps) => {
            chosen.column = (chosen.column as i32 + steps).rem_euclid(3) as usize;
            chosen.sure = None;
            return;
        }
        Ask::Pick(Row::Berth(at), column) => {
            chosen.column = column;
            Row::Berth(at)
        }
        Ask::Turn(row, steps) => {
            let turned = row.turned(&seat, now, steps);
            choices.0 = turned;
            return;
        }
        Ask::Pick(row, at) => {
            row.choose(&mut choices.0, at);
            return;
        }
        Ask::Do(row) => match row.shape(&seat, now) {
            Shape::Act => row,
            _ if matches!(row, Row::Berth(_)) => row,
            // A bar is turned, not pressed.
            Shape::Slide(..) => return,
            _ => {
                let turned = row.turned(&seat, now, 1);
                choices.0 = turned;
                return;
            }
        },
    };
    let mut turn_to = |to: Page| {
        *page = to;
        *chosen = Chosen::default();
    };
    match act {
        Row::Go => *start = Start::Asked,
        Row::Resume => turn_to(Page::None),
        Row::Tune => {
            turn_to(Page::None);
            panel.open();
        }
        Row::Settings => turn_to(Page::Settings(Tab::Sound)),
        Row::Credits => turn_to(Page::Credits),
        Row::Places => turn_to(Page::Places),
        Row::Back => turn_to(home(screen)),
        Row::Map | Row::OnTheMap => map.open(&mut page),
        Row::KeepHere => {
            if let Some(session) = &given.session {
                naming.keep(session, &marks, &mut page);
            }
        }
        Row::Leave => {
            turn_to(Page::Main);
            next.set(Screen::Menu);
        }
        Row::Quit => {
            exit.write(AppExit::Success);
        }
        Row::Berth(at) => {
            let name = marks
                .0
                .berths()
                .get(at)
                .map(|berth| berth.name().to_owned());
            let Some(name) = name else { return };
            match chosen.column {
                0 => {
                    let place = Somewhere::Mine(name);
                    let game = (&mut *start, &mut *page);
                    begin_from(place, &mut choices, game, (screen, &mut next));
                }
                1 => naming.rename(at, &name, &mut page),
                _ if chosen.sure == Some(at) => {
                    chosen.sure = None;
                    marks.0.remove(at);
                    if choices.0.place == Somewhere::Mine(name) {
                        let first = given.arenas.as_ref().and_then(|all| all.0.first());
                        let first = first.cloned().map(Somewhere::Place);
                        choices.0.place = first.unwrap_or_default();
                    }
                }
                _ => chosen.sure = Some(at),
            }
        }
        _ => {}
    }
    // Whatever was done, what was chosen is kept.
    if let Some(kept) = &kept {
        kept.write(&choices);
    }
}

/// The mouse takes a bar where it is pressed, and fills it as far as it goes.
fn drag(
    buttons: Res<ButtonInput<MouseButton>>,
    tracks: Query<(&Track, &RelativeCursorPosition)>,
    mut choices: ResMut<Choices>,
    mut taken: Local<Option<Row>>,
) {
    if buttons.just_pressed(MouseButton::Left) {
        let over = tracks.iter().find(|(_, at)| at.cursor_over);
        *taken = over.map(|(track, _)| track.0);
    }
    if !buttons.pressed(MouseButton::Left) {
        *taken = None;
    }
    let Some(row) = *taken else { return };
    let at = tracks.iter().find(|(track, _)| track.0 == row);
    if let Some(at) = at.and_then(|(_, at)| at.normalized) {
        let mut settings = choices.0.clone();
        // From the middle of the handle at one end to that at the other.
        let part = (at.x * sheet::BAR / (sheet::BAR - sheet::HANDLE) + 0.5).clamp(0.0, 1.0);
        row.fill(&mut settings, part);
        if settings != choices.0 {
            choices.0 = settings;
        }
    }
}

/// Whether somebody is playing: the session is there and no page is open.
pub fn nothing_open(page: Res<Page>, session: Option<Res<Session>>) -> bool {
    *page == Page::None && session.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_key_goes_on_by_itself_after_a_while() {
        let mut holding = Holding::default();
        let fresh = Hand {
            aside: 1,
            still: 1,
            ..Hand::default()
        };
        let held = Hand {
            still: 1,
            ..Hand::default()
        };
        assert_eq!(holding.steps(&fresh, 0.016), 1);
        let in_a_second: i32 = (0..60).map(|_| holding.steps(&held, 1.0 / 60.0)).sum();
        assert!((9..=13).contains(&in_a_second), "{in_a_second}");
        assert_eq!(holding.steps(&Hand::default(), 0.016), 0);
        assert_eq!(holding.steps(&held, 0.2), 0, "one begins again");
    }
}
