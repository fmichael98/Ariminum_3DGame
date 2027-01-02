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
use game_app::settings::{Play, Settings, Somewhere, next_of};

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
            .init_resource::<Wish>()
            .add_systems(OnEnter(Screen::Menu), open)
            .add_systems(
                Update,
                (
                    first_place.run_if(resource_exists_and_changed::<Arenas>),
                    pause.run_if(in_state(Screen::Playing)),
                    hands,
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

/// Whether it is the mouse that moves, and not the page under it: when a
/// page opens, or the window has another size, something else comes under a
/// mouse that nobody touches, and must not be chosen.
#[derive(Debug, Default)]
pub(crate) struct Pointer {
    last: Option<Vec2>,
    /// Frames since it moved: what is under it is known a little later.
    still: u32,
}

impl Pointer {
    pub(crate) fn moves(&mut self, now: Option<Vec2>) -> bool {
        // Seen for the first time, it has not moved.
        let moved = self.last.zip(now).is_some_and(|(last, now)| last != now);
        self.last = now.or(self.last);
        self.still = if moved {
            0
        } else {
            self.still.saturating_add(1)
        };
        self.still <= 2
    }
}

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

/// What comes of something that was asked.
#[derive(Debug, Clone, PartialEq)]
enum Change {
    Nothing,
    /// Another of the pages that are side by side.
    Tab(Tab),
    /// What is asked of a place of one's own, without asking it yet.
    Column(usize),
    /// Other choices.
    Settings(Box<Settings>),
    /// Something to do.
    Act(Row),
}

fn change(asked: Ask, seat: &Seat<'_>, page: Page) -> Change {
    let turned = |row: Row, steps| Change::Settings(Box::new(row.turned(seat, page, steps)));
    match asked {
        Ask::Turn(Row::Tabs, steps) => match page {
            Page::Settings(tab) => Change::Tab(next_of(&Tab::ALL, tab, steps)),
            _ => Change::Nothing,
        },
        Ask::Pick(Row::Tabs, at) => Tab::ALL
            .get(at)
            .map_or(Change::Nothing, |tab| Change::Tab(*tab)),
        Ask::Do(Row::Tabs) => Change::Nothing,
        Ask::Turn(Row::Berth(_), steps) => {
            Change::Column((seat.column as i32 + steps).rem_euclid(3) as usize)
        }
        Ask::Turn(row, steps) => turned(row, steps),
        Ask::Pick(row, at) => {
            let mut settings = seat.settings.clone();
            row.choose(&mut settings, at);
            Change::Settings(Box::new(settings))
        }
        Ask::Do(row) => match row.shape(seat, page) {
            Shape::Act => Change::Act(row),
            _ if matches!(row, Row::Berth(_)) => Change::Act(row),
            // A bar is turned, not pressed.
            Shape::Slide(..) => Change::Nothing,
            Shape::Pick(..) | Shape::Turn(_) => turned(row, 1),
        },
    }
}

/// What keys and pad ask of the line where one is.
fn by_hand(
    (rows, row, shape): (&[Row], Row, &Shape),
    (hand, holding): (&Hand, &mut Holding),
    page: Page,
    seconds: f32,
) -> Option<Ask> {
    if hand.back {
        return if page == Page::Pause {
            Some(Ask::Do(Row::Resume))
        } else {
            rows.contains(&Row::Back).then_some(Ask::Do(Row::Back))
        };
    }
    if hand.done {
        return Some(Ask::Do(row));
    }
    if hand.tab != 0 && rows.contains(&Row::Tabs) {
        return Some(Ask::Turn(Row::Tabs, hand.tab));
    }
    let steps = match shape {
        Shape::Act => 0,
        Shape::Pick(..) => hand.aside,
        Shape::Slide(..) | Shape::Turn(_) => holding.steps(hand, seconds),
    };
    (steps != 0).then_some(Ask::Turn(row, steps))
}

/// Reads mouse, keys and pad: what they ask, and which line they are on.
fn hands(
    (keys, pads, time): (Res<ButtonInput<KeyCode>>, Query<&Gamepad>, Res<Time<Real>>),
    lines: Query<(Ref<Hovered>, &Row)>,
    pressed: Query<(Option<&Row>, Option<&Arrow>, Option<&Segment>), Added<Pressed>>,
    (given, window): (Given, Single<&Window, With<PrimaryWindow>>),
    (choices, marks, page): (Res<Choices>, Res<Marks>, Res<Page>),
    mut chosen: ResMut<Chosen>,
    mut wish: ResMut<Wish>,
    (mut holding, mut pointer): (Local<Holding>, Local<Pointer>),
) {
    wish.0 = None;
    let by_mouse = pointer.moves(window.physical_cursor_position());
    let hand = Hand::now(&keys, &pads, &mut holding.stick);
    let rows = page.rows(&given.seat(&choices, &marks, &chosen));
    if rows.is_empty() || page.is_changed() {
        return;
    }
    for (hovered, row) in &lines {
        // The mouse chooses when it moves, not when it lies there.
        if by_mouse
            && hovered.get()
            && hovered.is_changed()
            && let Some(line) = rows.iter().position(|one| one == row)
        {
            chosen.line = line;
        }
    }
    for (row, arrow, segment) in &pressed {
        if let Some(Arrow(row, steps)) = arrow {
            wish.0 = Some(Ask::Turn(*row, *steps));
        } else if let Some(Segment(row, at)) = segment {
            wish.0 = Some(Ask::Pick(*row, *at));
        } else if let Some(row) = row
            && wish.0.is_none()
        {
            wish.0 = Some(Ask::Do(*row));
        }
    }
    if let Some(Ask::Pick(Row::Berth(at), column)) = wish.0 {
        // To press one of those is to ask it.
        chosen.column = column;
        wish.0 = Some(Ask::Do(Row::Berth(at)));
    }
    if hand.down != 0 {
        chosen.line = (chosen.line as i32 + hand.down).rem_euclid(rows.len() as i32) as usize;
        chosen.sure = None;
    }
    let row = rows[chosen.line.min(rows.len() - 1)];
    let shape = row.shape(&given.seat(&choices, &marks, &chosen), *page);
    let line = (&rows[..], row, &shape);
    let asked = by_hand(line, (&hand, &mut holding), *page, time.delta_secs());
    wish.0 = asked.or(wish.0);
}

/// What was asked in this frame, if anything.
#[derive(Resource, Debug, Default)]
struct Wish(Option<Ask>);

/// Does what was asked.
fn choose(
    (given, kept): (Given, Option<Res<Kept>>),
    (mut choices, mut marks): (ResMut<Choices>, ResMut<Marks>),
    (mut start, mut page): (ResMut<Start>, ResMut<Page>),
    (wish, mut chosen): (Res<Wish>, ResMut<Chosen>),
    mut next: ResMut<NextState<Screen>>,
    (mut exit, mut panel): (MessageWriter<AppExit>, ResMut<Panel>),
    (mut naming, mut map): (ResMut<Naming>, ResMut<Opening>),
) {
    let Some(asked) = wish.0 else { return };
    // Who changes something is not waiting any more for what was asked.
    *start = Start::No;
    chosen.said.clear();
    let screen = *given.screen.get();
    let act = match change(asked, &given.seat(&choices, &marks, &chosen), *page) {
        Change::Nothing => return,
        Change::Tab(tab) => {
            (*page, chosen.line) = (Page::Settings(tab), 0);
            return;
        }
        Change::Column(column) => {
            (chosen.column, chosen.sure) = (column, None);
            return;
        }
        Change::Settings(settings) => {
            choices.0 = *settings;
            return;
        }
        Change::Act(row) => row,
    };
    let to = match act {
        Row::Resume | Row::Tune => Page::None,
        Row::Settings => Page::Settings(Tab::Sound),
        Row::Credits => Page::Credits,
        Row::Places => Page::Places,
        Row::Back => home(screen),
        Row::Leave => Page::Main,
        _ => *page,
    };
    if to != *page {
        *page = to;
        *chosen = Chosen::default();
    }
    match act {
        Row::Go => *start = Start::Asked,
        Row::Tune => panel.open(),
        Row::Map | Row::OnTheMap => map.open(&mut page),
        Row::KeepHere => {
            if let Some(session) = &given.session {
                naming.keep(session, &marks, &mut page);
            }
        }
        Row::Leave => next.set(Screen::Menu),
        Row::Quit => {
            exit.write(AppExit::Success);
        }
        Row::Berth(at) => {
            let Some(berth) = marks.0.berths().get(at) else {
                return;
            };
            let mine = Somewhere::Mine(berth.name().to_owned());
            match chosen.column {
                0 => {
                    let game = (&mut *start, &mut *page);
                    begin_from(mine, &mut choices, game, (screen, &mut next));
                }
                1 => naming.rename(at, berth.name(), &mut page),
                _ if chosen.sure == Some(at) => {
                    chosen.sure = None;
                    marks.0.remove(at);
                    if choices.0.place == mine {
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
    use game_app::atlas::Atlas;

    use super::*;

    /// What a pad alone asks on each line of a page.
    #[test]
    fn with_the_cross_and_two_buttons_one_gets_everywhere() {
        let (settings, atlas) = (Settings::default(), Atlas::default());
        let seat = Seat {
            settings: &settings,
            atlas: &atlas,
            arenas: &[],
            screen: (0, 0),
            playing: Some(Play::Drive),
            column: 2,
            sure: None,
        };
        let ask = |page: Page, row: Row, hand: &Hand| {
            let (rows, shape) = (page.rows(&seat), row.shape(&seat, page));
            let mut holding = Holding::default();
            by_hand((&rows, row, &shape), (hand, &mut holding), page, 0.01)
        };
        let done = Hand {
            done: true,
            ..Hand::default()
        };
        let back = Hand {
            back: true,
            ..Hand::default()
        };
        let right = Hand {
            aside: 1,
            ..Hand::default()
        };
        for row in Page::Pause.rows(&seat) {
            let asked = ask(Page::Pause, row, &done).expect("something");
            let acts = row.shape(&seat, Page::Pause) == Shape::Act;
            let changed = change(asked, &seat, Page::Pause);
            assert_eq!(changed == Change::Act(row), acts, "{row:?}");
            let asked = ask(Page::Pause, row, &right);
            assert_eq!(asked.is_none(), acts, "{row:?}");
        }
        let sound = Page::Settings(Tab::Sound);
        assert_eq!(
            ask(Page::Pause, Row::Map, &back),
            Some(Ask::Do(Row::Resume))
        );
        assert_eq!(ask(sound, Row::Volume, &back), Some(Ask::Do(Row::Back)));
        assert_eq!(ask(Page::Main, Row::Go, &back), None);
        // From a tab to the next, and around.
        let next = ask(sound, Row::Tabs, &right).expect("something");
        assert_eq!(change(next, &seat, sound), Change::Tab(Tab::Picture));
        let last = Ask::Turn(Row::Tabs, -1);
        assert_eq!(change(last, &seat, sound), Change::Tab(Tab::Hands));
        // What is asked of a place goes around too.
        let berth = Ask::Turn(Row::Berth(0), 1);
        assert_eq!(change(berth, &seat, Page::Places), Change::Column(0));
        let nothing = change(Ask::Do(Row::Volume), &seat, sound);
        assert_eq!(nothing, Change::Nothing, "a bar is not pressed");
    }

    #[test]
    fn a_mouse_that_lies_still_chooses_nothing() {
        let mut pointer = Pointer::default();
        let at = |x: f32| Some(Vec2::new(x, 9.0));
        // Where it is when a page opens says nothing.
        for _ in 0..4 {
            pointer.moves(at(1.0));
        }
        assert!(!pointer.moves(at(1.0)));
        assert!(pointer.moves(at(2.0)) && pointer.moves(at(2.0)));
        pointer.moves(at(2.0));
        assert!(!pointer.moves(at(2.0)));
        // Out of the window and back where it was.
        assert!(!pointer.moves(None) && !pointer.moves(at(2.0)));
    }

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
