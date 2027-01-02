//! The large map: the whole city on a screen, north up, with the names of
//! its streets and places, one's own places, where one is and looks, and
//! where one is going. It stays open, and the game waits behind it. Opened
//! from the menu, it is where one chooses a place to begin from.
//!
//! How much of the city is seen is a [`View`], which names there is room for
//! is for [`Signs`] to say: here are only hands, and what is drawn.

use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use game_app::atlas::Berth;
use game_app::settings::Somewhere;
use game_app::signs::{Of, PLACE_LETTERS, STREET_LETTERS, Sign, Signs};
use game_app::view::View;

use crate::config::{Choices, ClientConfig, Hour, Leaf as Picture};
use crate::flow::{Screen, Session, Step, Town};
use crate::look::{Fonts, diamond, key_cap, palette, written};
use crate::marks::Marks;
use crate::menu::{self, Chosen, Kept, MenuSet, Page};
use crate::minimap::{Paper, Sheet};
use crate::naming::Naming;
use crate::scene::field_of_view;
use crate::start::{self, Start};
use crate::{pad, text};

/// From the middle of the screen to its upper edge, in the sizes the pages
/// are laid with.
const HALF: f32 = 540.0;
/// How near something has to be to be under the pointer: 1 is the upper edge.
const NEAR: f32 = 0.032;
/// Moved farther than this the sheet is dragged, and nothing is pressed.
const DRAGS: f32 = 0.012;
/// How far a second of a stick, or of a key, drags the sheet, and how many
/// notches it turns.
const SLIDES: f32 = 1.3;
const TURNS: f32 = 6.0;
/// The most names there are at once.
const NAMES: usize = 110;
/// How far on the screen the eyes of who plays are drawn.
const SIGHT: f32 = 0.22;

/// Seen from farther than this, one's own places are marks without a name:
/// the pointer says it.
const CHIPS: f32 = 1600.0;

/// Where one comes back to from the map.
#[derive(Resource, Debug, Default)]
pub struct Opening {
    back: Page,
}

impl Opening {
    /// Opens it, to come back to the page that is open now.
    pub fn open(&mut self, page: &mut Page) {
        if *page != Page::Map {
            self.back = *page;
            *page = Page::Map;
        }
    }
}

/// The names of the city: looked for once.
#[derive(Resource, Debug)]
struct Names(Signs);

/// What is seen, and what is under the pointer.
#[derive(Resource, Debug)]
struct Table {
    view: View,
    /// Where the pointer is on the screen: the mouse, or the middle for who
    /// has none in the hands.
    pointer: Vec2,
    by_mouse: bool,
    /// Where the mouse went down, and whether it has moved since.
    grabbed: Option<(Vec2, bool)>,
    /// Where the mouse lay when keys or pad took the map.
    lay: Option<Vec2>,
    under: Under,
}

/// What is under the pointer.
#[derive(Debug, Clone, PartialEq)]
enum Under {
    /// The sign of where one goes.
    Goal(Vec2),
    /// A place of one's own.
    Mine(String, Vec2),
    /// One of the map.
    Place(String, Vec2),
    /// Nothing that has a name.
    Ground(Vec2),
}

impl Under {
    fn at(&self) -> Vec2 {
        match self {
            Self::Goal(at) | Self::Mine(_, at) | Self::Place(_, at) | Self::Ground(at) => *at,
        }
    }

    /// Where a game can begin.
    fn place(&self) -> Option<Somewhere> {
        match self {
            Self::Mine(name, _) => Some(Somewhere::Mine(name.clone())),
            Self::Place(name, _) => Some(Somewhere::Place(name.clone())),
            Self::Goal(_) | Self::Ground(_) => None,
        }
    }
}

/// What is under a point of the screen. Of what is equally near, what one has
/// put there oneself comes first.
fn under(view: &View, pointer: Vec2, marks: &Marks, names: &Signs) -> Under {
    let far = |at: Vec2| view.on_screen(at).distance(pointer);
    let goal = marks.0.goal().filter(|at| far(*at) < NEAR);
    if let Some(at) = goal {
        return Under::Goal(at);
    }
    let mine = marks.0.berths().iter();
    let mine = mine
        .map(|berth| (berth.name(), berth.stand().at))
        .filter(|(_, at)| far(*at) < NEAR)
        .min_by(|(_, one), (_, other)| far(*one).total_cmp(&far(*other)));
    if let Some((name, at)) = mine {
        return Under::Mine(name.to_owned(), at);
    }
    match names.place_near(view, pointer, NEAR) {
        Some((name, at)) => Under::Place(name.to_owned(), at),
        None => Under::Ground(view.on_plan(pointer)),
    }
}

/// The whole of the page.
#[derive(Component, Debug)]
struct Leaf;

/// The sheet with the city.
#[derive(Component, Debug)]
struct City;

/// A name, by its number, and the words of it.
#[derive(Component, Debug)]
struct Label(usize);

/// See [`Label`].
#[derive(Component, Debug)]
struct Word(usize);

/// The dot of a place, by the number of its name.
#[derive(Component, Debug)]
struct Dot(usize);

/// A place of one's own, by its number.
#[derive(Component, Debug)]
struct Pin(usize);

/// The name of one of them.
#[derive(Component, Debug)]
struct Chip;

/// Where one goes.
#[derive(Component, Debug)]
struct Flag;

/// The cross in the middle, for who has no mouse in the hands.
#[derive(Component, Debug)]
struct Aim;

/// Words that follow the pointer, and where one goes.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Under,
    Goal,
}

/// What hangs from the pointer.
#[derive(Component, Debug)]
struct Hint;

/// See the [module docs](self).
#[derive(Debug)]
pub struct WorldMapPlugin;

impl Plugin for WorldMapPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Opening>().add_systems(
            Update,
            (
                close.run_if(resource_exists::<Table>.and_then(not(resource_equals(Page::Map)))),
                open.run_if(
                    resource_equals(Page::Map)
                        .and_then(not(resource_exists::<Table>))
                        .and_then(resource_exists::<Town>)
                        .and_then(resource_exists::<Sheet>),
                ),
                (hands, draw, name)
                    .chain()
                    .run_if(resource_equals(Page::Map).and_then(resource_exists::<Table>)),
            )
                .chain()
                .in_set(Step::Input)
                .after(MenuSet)
                .run_if(not(in_state(Screen::Loading))),
        );
    }
}

fn close(leaves: Query<Entity, With<Leaf>>, mut commands: Commands) {
    commands.remove_resource::<Table>();
    for leaf in &leaves {
        commands.entity(leaf).despawn();
    }
}

/// Where who plays is, if somebody plays.
fn player(screen: &State<Screen>, session: Option<&Session>) -> Option<(Vec2, f32)> {
    let playing = *screen.get() == Screen::Playing;
    let here = session.filter(|_| playing)?.0.here();
    Some((here.at, here.yaw))
}

fn open(
    (town, sheet): (Res<Town>, Res<Sheet>),
    (screen, session): (Res<State<Screen>>, Option<Res<Session>>),
    (choices, marks, config): (Res<Choices>, Res<Marks>, Res<ClientConfig>),
    names: Option<Res<Names>>,
    window: Single<&Window, With<PrimaryWindow>>,
    fonts: Res<Fonts>,
    mut papers: ResMut<Assets<Paper>>,
    mut commands: Commands,
) {
    if names.is_none() {
        commands.insert_resource(Names(Signs::of(&town.0)));
    }
    let player = player(&screen, session.as_deref());
    let at = player.map(|(at, _)| at);
    let at = at.or_else(|| start::outlook(&town, &choices, &marks).map(|(at, _)| at));
    let at = at.unwrap_or_else(|| town.0.start());
    let wide = window.width() / window.height().max(1.0);
    let mut view = View::around(at, sheet.corners(), wide);
    let plan = config.capture.as_ref().and_then(|plan| plan.page);
    if plan == Some(Picture::WholeMap) {
        view.zoom(-90.0, Vec2::ZERO);
    }
    commands.insert_resource(Table {
        view,
        pointer: Vec2::ZERO,
        by_mouse: config.capture.is_none(),
        grabbed: None,
        lay: None,
        under: Under::Ground(at),
    });
    let paper = papers.add(sheet.around(at, (view.reach(), 0.0), (wide, 1080.0), 0.0));
    lay(&mut commands, &fonts, paper, (player.is_some(), &marks));
}

fn point() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: px(0),
        height: px(0),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    }
}

fn whole() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        overflow: Overflow::clip(),
        ..default()
    }
}

fn lay(
    commands: &mut Commands,
    fonts: &Fonts,
    paper: Handle<Paper>,
    (playing, marks): (bool, &Marks),
) {
    commands
        .spawn((
            Leaf,
            whole(),
            BackgroundColor(palette::NIGHT),
            GlobalZIndex(8),
        ))
        .with_children(|page| {
            page.spawn((City, MaterialNode(paper), whole()));
            page.spawn(whole()).with_children(|sheet| {
                for at in 0..NAMES {
                    sheet.spawn((
                        Dot(at),
                        Node {
                            width: px(9),
                            height: px(9),
                            margin: UiRect::all(px(-4.5)),
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::MAX,
                            ..point()
                        },
                        BackgroundColor(palette::CHALK),
                        BorderColor::all(palette::NIGHT),
                        Visibility::Hidden,
                    ));
                    sheet
                        .spawn((
                            Label(at),
                            point(),
                            UiTransform::IDENTITY,
                            Visibility::Hidden,
                        ))
                        .with_child((
                            written(&fonts.bold, STREET_LETTERS, palette::CHALK, ""),
                            TextLayout::no_wrap(),
                            Word(at),
                        ));
                }
                for (at, berth) in marks.0.berths().iter().enumerate() {
                    pin(sheet, fonts, at, berth.name());
                }
                sheet
                    .spawn((Flag, point(), Visibility::Hidden))
                    .with_child(diamond(22.0));
                sheet
                    .spawn((Aim, point(), Visibility::Hidden))
                    .with_children(|aim| {
                        for (wide, tall) in [(34.0, 3.0), (3.0, 34.0)] {
                            aim.spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    width: px(wide),
                                    height: px(tall),
                                    left: px(-wide / 2.0),
                                    top: px(-tall / 2.0),
                                    ..default()
                                },
                                BackgroundColor(palette::AMBER),
                            ));
                        }
                    });
                sheet
                    .spawn((
                        Hint,
                        Node {
                            position_type: PositionType::Absolute,
                            padding: UiRect::axes(px(12), px(5)),
                            border_radius: BorderRadius::all(px(7)),
                            ..default()
                        },
                        BackgroundColor(palette::NIGHT),
                    ))
                    .with_child((
                        written(&fonts.bold, 20.0, palette::CHALK, ""),
                        TextLayout::no_wrap(),
                        Line::Under,
                    ));
            });
            head_and_foot(page, fonts, playing);
        });
}

/// A place of one's own: a mark, and its name beside it.
fn pin(sheet: &mut ChildSpawnerCommands<'_>, fonts: &Fonts, at: usize, name: &str) {
    sheet
        .spawn((Pin(at), point(), Visibility::Hidden))
        .with_children(|pin| {
            pin.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(-9),
                    top: px(-9),
                    width: px(18),
                    height: px(18),
                    border: UiRect::all(px(3)),
                    border_radius: BorderRadius::all(px(5)),
                    ..default()
                },
                BackgroundColor(palette::AMBER),
                BorderColor::all(palette::NIGHT),
            ));
            pin.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(15),
                    top: px(-15),
                    padding: UiRect::axes(px(8), px(2)),
                    border_radius: BorderRadius::all(px(6)),
                    ..default()
                },
                BackgroundColor(palette::NIGHT),
                Chip,
                children![(
                    written(&fonts.bold, 20.0, palette::AMBER, name),
                    TextLayout::no_wrap()
                )],
            ));
        });
}

fn head_and_foot(page: &mut ChildSpawnerCommands<'_>, fonts: &Fonts, playing: bool) {
    page.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(34),
            top: px(28),
            padding: UiRect::axes(px(20), px(8)),
            flex_direction: FlexDirection::Column,
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        BackgroundColor(palette::NIGHT),
        children![
            written(&fonts.title, 42.0, palette::CHALK, text::map::TITLE),
            (written(&fonts.bold, 21.0, palette::GOAL, ""), Line::Goal),
        ],
    ));
    page.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            bottom: px(0),
            padding: UiRect::axes(px(34), px(12)),
            flex_wrap: FlexWrap::Wrap,
            justify_content: JustifyContent::Center,
            column_gap: px(22),
            row_gap: px(8),
            ..default()
        },
        BackgroundColor(palette::NIGHT),
    ))
    .with_children(|row| {
        let keys = if playing {
            &text::map::KEYS[..]
        } else {
            &text::map::CHOOSING[..]
        };
        for (key, does) in keys {
            row.spawn(key_cap(fonts, key, does));
        }
    });
}

/// What is asked of the map in a frame, whatever it is asked with.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Asked {
    /// How far the sheet slides, right and up.
    slide: Vec2,
    notches: f32,
    does: Option<Does>,
}

/// Something to do on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Does {
    /// What a click does.
    Press,
    /// Goes nowhere any more.
    Clear,
    /// Begins a game from what is under the pointer.
    Begin,
    /// Makes a place of one's own of where one is.
    Keep,
    Back,
}

impl Asked {
    fn now(keys: &ButtonInput<KeyCode>, pads: &Query<&Gamepad>, seconds: f32) -> Self {
        use KeyCode as K;
        let held = |one: [K; 2]| f32::from(u8::from(keys.any_pressed(one)));
        let just = |all: &[K], button: GamepadButton| {
            keys.any_just_pressed(all.iter().copied()) || pad::pressed(pads, button)
        };
        let pad = pad::driving(pads, true);
        let sticks = Vec2::new(pad.steer, pad.lean) + pad.look;
        let keyed = Vec2::new(
            held([K::ArrowRight, K::KeyD]) - held([K::ArrowLeft, K::KeyA]),
            held([K::ArrowUp, K::KeyW]) - held([K::ArrowDown, K::KeyS]),
        );
        let nearer = held([K::NumpadAdd, K::Equal]).max(held([K::PageUp, K::BracketRight]));
        let button = |button| pad::pressed(pads, button);
        let back = [GamepadButton::Select, GamepadButton::Start].map(button);
        let back = just(&[K::KeyM, K::Escape], GamepadButton::East) || back.contains(&true);
        let press = [K::Enter, K::NumpadEnter, K::Space];
        let does = [
            (Does::Back, back),
            (Does::Press, just(&press, GamepadButton::South)),
            (
                Does::Clear,
                just(&[K::Delete, K::Backspace], GamepadButton::West),
            ),
            (Does::Begin, just(&[K::KeyR], GamepadButton::North)),
            (Does::Keep, just(&[K::KeyL], GamepadButton::LeftTrigger)),
        ];
        let farther = held([K::NumpadSubtract, K::Minus]).max(held([K::PageDown, K::Slash]));
        Self {
            slide: (sticks.clamp_length_max(1.0) + keyed) * SLIDES * seconds,
            notches: (nearer - farther + pad.gas - pad.brake) * TURNS * seconds,
            does: does
                .into_iter()
                .find(|(_, asked)| *asked)
                .map(|(one, _)| one),
        }
    }
}

fn hands(
    (keys, pads): (Res<ButtonInput<KeyCode>>, Query<&Gamepad>),
    (buttons, wheel): (Res<ButtonInput<MouseButton>>, Res<AccumulatedMouseScroll>),
    window: Single<&Window, With<PrimaryWindow>>,
    time: Res<Time<Real>>,
    (screen, session): (Res<State<Screen>>, Option<Res<Session>>),
    (names, opening, kept): (Res<Names>, Res<Opening>, Option<Res<Kept>>),
    mut table: ResMut<Table>,
    (mut page, mut start): (ResMut<Page>, ResMut<Start>),
    (mut marks, mut choices): (ResMut<Marks>, ResMut<Choices>),
    (mut naming, mut chosen): (ResMut<Naming>, ResMut<Chosen>),
    mut next: ResMut<NextState<Screen>>,
) {
    let wide = window.width() / window.height().max(1.0);
    let table = &mut *table;
    table.view.fit(wide);
    let mut asked = Asked::now(&keys, &pads, time.delta_secs().min(0.1));
    let cursor = window.cursor_position().map(|at| {
        let part = at / window.size();
        Vec2::new((part.x * 2.0 - 1.0) * wide, 1.0 - part.y * 2.0)
    });
    let held = buttons.any_pressed([MouseButton::Left, MouseButton::Right, MouseButton::Middle]);
    let by_pad = pads
        .iter()
        .any(|pad| pad.get_just_pressed().next().is_some());
    if asked.slide != Vec2::ZERO || by_pad {
        (table.by_mouse, table.lay, table.grabbed) = (false, cursor, None);
    } else if held || wheel.delta.y != 0.0 || table.was_moved_to(cursor) {
        table.by_mouse = true;
    }
    if table.follow(cursor, held) && buttons.just_released(MouseButton::Left) {
        asked.does = asked.does.or(Some(Does::Press));
    }
    table.view.drag(-asked.slide);
    table.view.zoom(asked.notches, table.pointer);
    table
        .view
        .zoom(wheel.delta.y.clamp(-4.0, 4.0), table.pointer);
    table.under = under(&table.view, table.pointer, &marks, &names.0);
    if page.is_changed() {
        // The key that opened the map does nothing else.
        return;
    }
    let Some(does) = asked.does else { return };
    let playing = session
        .as_deref()
        .filter(|_| *screen.get() == Screen::Playing);
    match (does, playing) {
        (Does::Back, _) => *page = opening.back,
        // In the menu one chooses where to begin, and nothing else.
        (Does::Press, None) => {
            if let Some(place) = table.under.place() {
                choices.0.place = place;
                if let Some(kept) = &kept {
                    kept.write(&choices);
                }
                *page = opening.back;
            }
        }
        (_, None) => {}
        (Does::Press, Some(_)) => match &table.under {
            Under::Goal(_) => marks.0.forget_the_goal(),
            there => marks.0.go_to(there.at()),
        },
        (Does::Clear, Some(_)) => marks.0.forget_the_goal(),
        (Does::Begin, Some(_)) => {
            if let Some(place) = table.under.place() {
                let game = (&mut *start, &mut *page);
                menu::begin_from(place, &mut choices, game, (*screen.get(), &mut next));
            }
        }
        (Does::Keep, Some(session)) => {
            *chosen = Chosen::default();
            naming.keep(session, &marks, &mut page);
        }
    }
}

impl Table {
    /// Whether the mouse is not where it lay when keys or pad took the map.
    fn was_moved_to(&self, cursor: Option<Vec2>) -> bool {
        let moved = |(from, at): (Vec2, Vec2)| from.distance(at) > DRAGS;
        !self.by_mouse && self.lay.zip(cursor).is_some_and(moved)
    }

    /// The pointer goes with the mouse, and the sheet too while it is held;
    /// `true` when it has just been let go without moving: a click.
    fn follow(&mut self, cursor: Option<Vec2>, held: bool) -> bool {
        if !self.by_mouse {
            self.pointer = Vec2::ZERO;
            return false;
        }
        let Some(at) = cursor else { return false };
        if let Some((from, moved)) = &mut self.grabbed {
            *moved |= at.distance(*from) > DRAGS;
            if *moved {
                self.view.drag(at - self.pointer);
            }
        } else if held {
            self.grabbed = Some((at, false));
        }
        self.pointer = at;
        !held && self.grabbed.take().is_some_and(|(_, moved)| !moved)
    }
}

/// A point of the screen for a node.
fn place(node: &mut Mut<Node>, at: Vec2, wide: f32) {
    let (left, top) = (px((at.x + wide) * HALF), px((1.0 - at.y) * HALF));
    if node.left != left || node.top != top {
        (node.left, node.top) = (left, top);
    }
}

fn show(visibility: &mut Mut<Visibility>, is_shown: bool) {
    visibility.set_if_neq(if is_shown {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
}

/// The sheet, the marks and the words.
fn draw(
    (table, sheet, town): (Res<Table>, Res<Sheet>, Res<Town>),
    (marks, choices): (Res<Marks>, Res<Choices>),
    (screen, session): (Res<State<Screen>>, Option<Res<Session>>),
    window: Single<&Window, With<PrimaryWindow>>,
    city: Single<&MaterialNode<Paper>, With<City>>,
    mut papers: ResMut<Assets<Paper>>,
    mut pins: Query<(&Pin, &mut Node, &mut Visibility), (Without<Flag>, Without<Aim>)>,
    mut chips: Query<&mut Visibility, (With<Chip>, Without<Pin>, Without<Flag>, Without<Aim>)>,
    flag: Single<(&mut Node, &mut Visibility), (With<Flag>, Without<Aim>)>,
    mut aim: Single<(&mut Node, &mut Visibility), With<Aim>>,
    mut hint: Single<&mut Node, (With<Hint>, Without<Aim>, Without<Flag>, Without<Pin>)>,
    mut lines: Query<(&Line, &mut Text)>,
) {
    let view = &table.view;
    let wide = view.wide();
    let player = player(&screen, session.as_deref());
    if let Some(mut paper) = papers.get_mut(&city.0) {
        let tall = window.physical_height() as f32;
        let mut fresh = sheet
            .around(view.middle(), (view.reach(), 0.0), (wide, tall), 0.0)
            .at(choices.0.hour);
        if let Some((at, yaw)) = player {
            let eyes = field_of_view(&choices) * wide;
            fresh = fresh.with_me(at - view.middle(), yaw, (eyes, SIGHT));
        }
        *paper = fresh;
    }
    for (Pin(at), mut node, mut shown) in &mut pins {
        let berth = marks.0.berths().get(*at);
        let there = berth.map(|berth| berth.stand().at);
        let there = there.filter(|at| view.shows(*at, 0.05));
        show(&mut shown, there.is_some());
        if let Some(at) = there {
            place(&mut node, view.on_screen(at), wide);
        }
    }
    // From very high up they would cover the whole city.
    for mut shown in &mut chips {
        show(&mut shown, view.reach() < CHIPS);
    }
    let (mut node, mut shown) = flag.into_inner();
    let goal = marks.0.goal();
    let seen = goal.filter(|at| view.shows(*at, 0.05));
    show(&mut shown, seen.is_some());
    if let Some(at) = seen {
        place(&mut node, view.on_screen(at), wide);
    }
    let (node, shown) = &mut *aim;
    show(shown, !table.by_mouse);
    place(node, Vec2::ZERO, wide);
    // Beside the pointer, and never out of the screen.
    let beside = table.pointer + Vec2::new(0.035, -0.03);
    place(&mut hint, beside.min(Vec2::new(wide - 0.62, 0.9)), wide);
    for (line, mut words) in &mut lines {
        let fresh = match line {
            Line::Under => {
                let name = match &table.under {
                    Under::Mine(name, _) | Under::Place(name, _) => Some(name.clone()),
                    Under::Goal(at) | Under::Ground(at) => marks.0.called(&town.0, *at),
                };
                let name = name.unwrap_or_else(|| text::map::GROUND.to_owned());
                let far = player.map(|(at, _)| at.distance(table.under.at()));
                text::map::under(&name, far)
            }
            Line::Goal if !sheet.is_drawn => text::map::WAITING.to_owned(),
            Line::Goal => match (player, goal) {
                (None, _) => text::map::CHOOSE.to_owned(),
                (Some(_), None) => text::map::NO_GOAL.to_owned(),
                (Some((at, _)), Some(goal)) => {
                    let name = marks.0.called(&town.0, goal);
                    let name = name.unwrap_or_else(|| text::map::GROUND.to_owned());
                    text::map::goal(&name, at.distance(goal))
                }
            },
        };
        if words.0 != fresh {
            words.0 = fresh;
        }
    }
}

/// The names there is room for, when what is seen has changed.
fn name(
    (table, names): (Res<Table>, Res<Names>),
    (marks, choices): (Res<Marks>, Res<Choices>),
    (screen, session): (Res<State<Screen>>, Option<Res<Session>>),
    laid: Query<(), Added<Label>>,
    mut labels: Query<(&Label, &mut Node, &mut UiTransform, &mut Visibility), Without<Dot>>,
    mut dots: Query<(&Dot, &mut Node, &mut Visibility)>,
    mut words: Query<(
        &Word,
        &mut Text,
        &mut TextColor,
        &mut TextFont,
        &mut TextShadow,
    )>,
    mut last: Local<Option<(View, Hour)>>,
) {
    let now = (table.view, choices.0.hour);
    if *last == Some(now) && !marks.is_changed() && laid.is_empty() {
        return;
    }
    *last = Some(now);
    let (view, hour) = now;
    let player = player(&screen, session.as_deref());
    // What is written beside one's own places is left free too.
    let beside = |berth: &Berth| {
        let (at, long) = (berth.stand().at, berth.name().chars().count() / 2 + 2);
        let step = Vec2::X * 20.0 / HALF * view.reach();
        (0..long).map(move |part| at + step * part as f32)
    };
    let taken: Vec<Vec2> = marks
        .0
        .berths()
        .iter()
        .flat_map(beside)
        .chain(marks.0.goal())
        .chain(player.map(|(at, _)| at))
        .collect();
    let signs = names.0.seen(&view, &taken);
    let wide = view.wide();
    let sign = |at: usize| signs.get(at);
    let is_place = |sign: &&Sign<'_>| sign.of != Of::Street;
    for (Label(at), mut node, mut turn, mut shown) in &mut labels {
        show(&mut shown, sign(*at).is_some());
        let Some(sign) = sign(*at) else { continue };
        let under = if is_place(&sign) { 20.0 / HALF } else { 0.0 };
        place(&mut node, view.on_screen(sign.at) - Vec2::Y * under, wide);
        turn.set_if_neq(UiTransform::from_rotation(Rot2::radians(sign.turn)));
    }
    for (Dot(at), mut node, mut shown) in &mut dots {
        let sign = sign(*at).filter(is_place);
        show(&mut shown, sign.is_some());
        if let Some(sign) = sign {
            place(&mut node, view.on_screen(sign.at), wide);
        }
    }
    // Dark on paper, light in the dark.
    let (ink, glow) = match hour {
        Hour::Day => (palette::INK, Color::WHITE.with_alpha(0.75)),
        Hour::Night => (palette::CHALK, Color::BLACK.with_alpha(0.85)),
    };
    for (Word(at), mut text, mut colour, mut font, mut shadow) in &mut words {
        let Some(sign) = sign(*at) else { continue };
        if text.0 != sign.name {
            sign.name.clone_into(&mut text.0);
        }
        let (size, strong) = if is_place(&sign) {
            (PLACE_LETTERS, 1.0)
        } else {
            (STREET_LETTERS, 0.82)
        };
        colour.set_if_neq(TextColor(ink.with_alpha(strong)));
        let size = FontSize::Px(size);
        if font.font_size != size {
            font.font_size = size;
        }
        if shadow.color != glow {
            shadow.color = glow;
        }
    }
}

#[cfg(test)]
mod tests {
    use game_app::atlas::Stand;
    use game_app::domain::fixtures;

    use super::*;

    #[test]
    fn what_one_has_put_there_comes_before_what_the_map_has() {
        let world = fixtures::world();
        let names = Signs::of(&world);
        let city = (Vec2::splat(-2000.0), Vec2::splat(2000.0));
        let view = View::around(Vec2::ZERO, city, 1.6);
        let mut marks = Marks::default();
        let at = |marks: &Marks, there: Vec2| under(&view, view.on_screen(there), marks, &names);
        let square = Vec2::new(1.0, 1.0);
        let name = "Piazza di prova".to_owned();
        assert_eq!(at(&marks, square), Under::Place(name, Vec2::ZERO));
        let stand = Stand {
            at: Vec2::X,
            height: 0.0,
            yaw: 0.0,
        };
        marks.0.add(&Berth::new("Casa", stand).expect("a place"));
        let mine = at(&marks, square);
        assert_eq!(mine.place(), Some(Somewhere::Mine("Casa".to_owned())));
        marks.0.go_to(Vec2::Y);
        assert_eq!(at(&marks, square), Under::Goal(Vec2::Y));
        let far = at(&marks, Vec2::new(90.0, 40.0));
        assert!(far.at().distance(Vec2::new(90.0, 40.0)) < 0.01);
        assert_eq!(far.place(), None, "nobody begins from a bare point");
    }

    #[test]
    fn a_click_is_not_a_drag() {
        let city = (Vec2::splat(-2000.0), Vec2::splat(2000.0));
        let mut table = Table {
            view: View::around(Vec2::ZERO, city, 1.6),
            pointer: Vec2::ZERO,
            by_mouse: true,
            grabbed: None,
            lay: None,
            under: Under::Ground(Vec2::ZERO),
        };
        let at = |x: f32| Some(Vec2::new(x, 0.1));
        assert!(!table.follow(at(0.2), false));
        assert!(!table.follow(at(0.2), true) && !table.follow(at(0.203), true));
        assert!(table.follow(at(0.203), false), "pressed and let go");
        assert_eq!(table.view.middle(), Vec2::ZERO);
        table.follow(at(0.2), true);
        table.follow(at(0.5), true);
        assert!(!table.follow(at(0.5), false), "dragged");
        assert!((table.view.middle().x + 0.3 * table.view.reach()).abs() < 1e-2);
        // Keys take it, and the mouse takes it back only when it moves.
        (table.by_mouse, table.lay) = (false, at(0.5));
        assert!(!table.was_moved_to(at(0.505)) && table.was_moved_to(at(0.6)));
        table.follow(at(0.505), false);
        assert_eq!(table.pointer, Vec2::ZERO);
    }

    #[test]
    fn the_map_goes_back_where_it_was_opened() {
        let mut opening = Opening::default();
        for from in [Page::None, Page::Pause, Page::Main] {
            let mut page = from;
            opening.open(&mut page);
            // Coming back from the name of a place it still knows.
            opening.open(&mut page);
            assert_eq!((page, opening.back), (Page::Map, from));
        }
    }
}
