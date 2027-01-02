//! The pages one chooses from: the first one, over the city, and the one
//! that opens while the game waits. Mouse or keys, as one likes.
//!
//! What is chosen lives in [`Choices`]; who depends on it follows by itself.
//! When a page is left, the choices go in the drawer.

use bevy::audio::{GlobalVolume, Volume};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BackgroundGradient, ColorStop, LinearGradient, Pressed};
use bevy::ui_widgets::Button;
use bevy::window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode};
use game_app::domain::body::{RADIUS, TALL};
use game_app::domain::car::tuning::{Preset, Tuning};
use game_app::domain::math::to_world;
use game_app::ports::Drawer;
use game_app::settings::{Hour, LEVELS, Motor, Pixels, Play, Quality, next_of};

use crate::config::{Choices, ClientConfig};
use crate::flow::{Arenas, MapOrigin, Paused, Screen, Session, Step, Town};
use crate::loading::Doing;
use crate::look::{Fonts, key_cap, palette, written};
use crate::minimap::{Paper, Sheet};
use crate::pad;
use crate::scene;
use crate::start::Start;
use crate::text;
use crate::tuner::Panel;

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
    /// How the game feels and looks.
    Settings,
    /// Sources and licences.
    Credits,
}

/// A line of a page.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Go,
    Play,
    Place,
    Level,
    Hour,
    Settings,
    Credits,
    Quit,
    Resume,
    Tune,
    Leave,
    Mouse,
    View,
    Volume,
    Motor,
    Tyres,
    Quality,
    Pixels,
    Fullscreen,
    Vsync,
    Back,
}

impl Item {
    /// Whether it holds something to change, instead of something to do.
    fn is_choice(self) -> bool {
        !matches!(
            self,
            Self::Go
                | Self::Settings
                | Self::Credits
                | Self::Quit
                | Self::Resume
                | Self::Tune
                | Self::Leave
                | Self::Back
        )
    }

    fn name(self) -> &'static str {
        match self {
            Self::Go => text::menu::GO,
            Self::Play => text::menu::PLAY,
            Self::Place => text::menu::PLACE,
            Self::Level => text::menu::LEVEL,
            Self::Hour => text::menu::HOUR,
            Self::Settings => text::menu::SETTINGS,
            Self::Credits => text::menu::CREDITS,
            Self::Quit => text::menu::QUIT,
            Self::Resume => text::menu::RESUME,
            Self::Tune => text::menu::TUNE,
            Self::Leave => text::menu::LEAVE,
            Self::Mouse => text::menu::MOUSE,
            Self::View => text::menu::VIEW,
            Self::Volume => text::menu::VOLUME,
            Self::Motor => text::menu::MOTOR,
            Self::Tyres => text::menu::TYRES,
            Self::Quality => text::menu::QUALITY,
            Self::Pixels => text::menu::PIXELS,
            Self::Fullscreen => text::menu::FULLSCREEN,
            Self::Vsync => text::menu::VSYNC,
            Self::Back => text::menu::BACK,
        }
    }

    fn value(self, choices: &Choices) -> String {
        let chosen = &choices.0;
        match self {
            Self::Play => text::play(chosen.play).to_owned(),
            Self::Place => text::place(&chosen.place).to_owned(),
            Self::Level => text::level(chosen.level).to_owned(),
            Self::Hour => text::hour(chosen.hour).to_owned(),
            Self::Mouse => format!("{:.1}", chosen.mouse.get()).replace('.', ","),
            Self::View => format!("{:.0}°", chosen.view.get()),
            Self::Volume => format!("{:.0}%", chosen.volume.get() * 100.0),
            Self::Motor => text::motor(chosen.motor).to_owned(),
            Self::Tyres => text::tuner::preset(chosen.tuning.preset()).to_owned(),
            Self::Quality => text::quality(chosen.quality).to_owned(),
            Self::Pixels => text::pixels(chosen.pixels),
            Self::Fullscreen => text::yes(chosen.fullscreen).to_owned(),
            Self::Vsync => text::yes(chosen.vsync).to_owned(),
            _ => String::new(),
        }
    }

    /// Changes what it holds by some steps.
    fn turn(self, choices: &mut Choices, arenas: &[String], steps: i32) {
        let chosen = &mut choices.0;
        match self {
            Self::Play => chosen.play = next_of(&Play::ALL, chosen.play, steps),
            Self::Level => chosen.level = next_of(&LEVELS, chosen.level, steps),
            Self::Hour => chosen.hour = next_of(&Hour::ALL, chosen.hour, steps),
            Self::Motor => chosen.motor = next_of(&Motor::ALL, chosen.motor, steps),
            Self::Tyres => {
                let now = chosen.tuning.preset().unwrap_or_default();
                chosen.tuning = Tuning::of(next_of(&Preset::ALL, now, steps));
            }
            Self::Quality => chosen.quality = next_of(&Quality::ALL, chosen.quality, steps),
            Self::Pixels => chosen.pixels = next_of(&Pixels::ALL, chosen.pixels, steps),
            Self::Mouse => chosen.mouse.turn(steps),
            Self::View => chosen.view.turn(steps),
            Self::Volume => chosen.volume.turn(steps),
            Self::Fullscreen => chosen.fullscreen = !chosen.fullscreen,
            Self::Vsync => chosen.vsync = !chosen.vsync,
            Self::Place => {
                let now = arenas.iter().position(|one| *one == chosen.place);
                let next = now.map_or(0, |now| {
                    (now as i32 + steps).rem_euclid(arenas.len().max(1) as i32) as usize
                });
                if let Some(place) = arenas.get(next) {
                    chosen.place.clone_from(place);
                }
            }
            _ => {}
        }
    }
}

impl Page {
    fn items(self) -> &'static [Item] {
        match self {
            Self::None => &[],
            Self::Main => &[
                Item::Go,
                Item::Play,
                Item::Place,
                Item::Level,
                Item::Hour,
                Item::Settings,
                Item::Credits,
                Item::Quit,
            ],
            Self::Pause => &[
                Item::Resume,
                Item::Settings,
                Item::Tune,
                Item::Hour,
                Item::Credits,
                Item::Leave,
                Item::Quit,
            ],
            Self::Settings => &[
                Item::Mouse,
                Item::View,
                Item::Volume,
                Item::Motor,
                Item::Tyres,
                Item::Quality,
                Item::Pixels,
                Item::Fullscreen,
                Item::Vsync,
                Item::Back,
            ],
            Self::Credits => &[Item::Back],
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::None | Self::Main => text::TITLE,
            Self::Pause => text::PAUSED,
            Self::Settings => text::menu::SETTINGS,
            Self::Credits => text::CREDITS,
        }
    }
}

/// Where things are kept until the next time.
#[derive(Resource)]
pub struct Kept(pub Box<dyn Drawer>);

impl core::fmt::Debug for Kept {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Kept").finish_non_exhaustive()
    }
}

/// Which line is chosen.
#[derive(Resource, Debug, Default)]
struct Chosen {
    line: usize,
}

/// How tall the chart of the first page is.
const PLAN: f32 = 330.0;

/// The chart of the first page.
#[derive(Component, Debug)]
struct Plan;

/// The name of a line.
#[derive(Component, Debug)]
struct Label(Item);

/// The words on the right of a line.
#[derive(Component, Debug)]
struct Value(Item);

/// One of the two arrows of a line.
#[derive(Component, Debug)]
struct Arrow(Item, i32);

/// The whole of a page.
#[derive(Component, Debug)]
struct Leaf;

/// The line that says what went wrong, or what one waits for.
#[derive(Component, Debug)]
struct Notice;

/// The line that says how much of the city is there.
#[derive(Component, Debug)]
struct Progress;

/// Something asked for in this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    Do(Item),
    Turn(Item, i32),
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
                    lay.run_if(resource_changed::<Page>.or_else(resource_added::<Sheet>)),
                    fill,
                )
                    .chain()
                    .in_set(MenuSet)
                    .in_set(Step::Input)
                    .run_if(not(in_state(Screen::Loading))),
            )
            .add_systems(
                Update,
                (drift, point_the_chart)
                    .in_set(Step::View)
                    .run_if(in_state(Screen::Menu).and_then(resource_exists::<Town>)),
            )
            .add_systems(Update, (dress_the_window, tune));
    }
}

/// The place of the last time, if the map still has it and there is room.
fn first_place(arenas: Res<Arenas>, mut choices: ResMut<Choices>) {
    if !arenas.0.contains(&choices.0.place)
        && let Some(first) = arenas.0.first()
    {
        choices.0.place.clone_from(first);
    }
}

fn open(mut page: ResMut<Page>, mut chosen: ResMut<Chosen>) {
    *page = Page::Main;
    chosen.line = 0;
}

/// Esc, or another window in front: the game waits.
fn pause(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    config: Res<ClientConfig>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut page: ResMut<Page>,
    mut chosen: ResMut<Chosen>,
    mut paused: ResMut<Paused>,
) {
    if *page == Page::None && config.capture.is_none() {
        // The frame in which the page opens does nothing else.
        let asked = keys.just_pressed(KeyCode::Escape) || pad::pressed(&pads, GamepadButton::Start);
        if asked || !window.focused {
            *page = Page::Pause;
            chosen.line = 0;
        }
    }
    paused.set_if_neq(Paused(*page != Page::None));
}

/// What keys and pad ask of a page in a frame.
#[derive(Debug)]
struct Hand {
    /// Lines down (+) or up (−).
    down: i32,
    /// Steps to the right (+) or to the left (−).
    aside: i32,
    done: bool,
    back: bool,
}

impl Hand {
    fn now(keys: &ButtonInput<KeyCode>, pads: &Query<&Gamepad>, stick: &mut IVec2) -> Self {
        let flick = pad::flicked(pads, stick);
        let key = |of: [KeyCode; 2]| i32::from(keys.any_just_pressed(of));
        let down = key([KeyCode::ArrowDown, KeyCode::KeyS]);
        let up = key([KeyCode::ArrowUp, KeyCode::KeyW]);
        let right = key([KeyCode::ArrowRight, KeyCode::KeyD]);
        let left = key([KeyCode::ArrowLeft, KeyCode::KeyA]);
        let done = [KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space];
        let back = [GamepadButton::East, GamepadButton::Start];
        Self {
            down: down - up - flick.y,
            aside: right - left + flick.x,
            done: keys.any_just_pressed(done) || pad::pressed(pads, GamepadButton::South),
            back: keys.just_pressed(KeyCode::Escape)
                || back.into_iter().any(|button| pad::pressed(pads, button)),
        }
    }
}

/// Reads mouse and keys, and does what they ask.
fn choose(
    (keys, pads): (Res<ButtonInput<KeyCode>>, Query<&Gamepad>),
    screen: Res<State<Screen>>,
    lines: Query<(Ref<Hovered>, &Item)>,
    pressed: Query<(Option<&Item>, Option<&Arrow>), Added<Pressed>>,
    arenas: Option<Res<Arenas>>,
    kept: Option<Res<Kept>>,
    mut start: ResMut<Start>,
    mut page: ResMut<Page>,
    mut chosen: ResMut<Chosen>,
    mut choices: ResMut<Choices>,
    mut next: ResMut<NextState<Screen>>,
    (mut exit, mut panel): (MessageWriter<AppExit>, ResMut<Panel>),
    mut stick: Local<IVec2>,
) {
    let items = page.items();
    if items.is_empty() || page.is_changed() {
        return;
    }
    let mut asked: Option<Ask> = None;
    for (hovered, item) in &lines {
        // The mouse chooses when it moves, not when it lies there.
        if hovered.get()
            && hovered.is_changed()
            && let Some(line) = items.iter().position(|one| one == item)
        {
            chosen.line = line;
        }
    }
    for (item, arrow) in &pressed {
        if let Some(Arrow(item, steps)) = arrow {
            asked = Some(Ask::Turn(*item, *steps));
        } else if let Some(item) = item
            && asked.is_none()
        {
            asked = Some(Ask::Do(*item));
        }
    }
    let hand = Hand::now(&keys, &pads, &mut stick);
    let count = items.len();
    chosen.line = (chosen.line as i32 + hand.down).rem_euclid(count as i32) as usize;
    let item = items[chosen.line.min(count - 1)];
    if hand.aside != 0 {
        asked = Some(Ask::Turn(item, hand.aside));
    }
    if hand.done {
        asked = Some(Ask::Do(item));
    }
    if hand.back {
        asked = match *page {
            Page::Main | Page::None => None,
            Page::Pause => Some(Ask::Do(Item::Resume)),
            Page::Settings | Page::Credits => Some(Ask::Do(Item::Back)),
        };
    }

    let Some(asked) = asked else { return };
    // Who changes something is not waiting any more for what was asked.
    *start = Start::No;
    let home = if *screen.get() == Screen::Playing {
        Page::Pause
    } else {
        Page::Main
    };
    let mut turn_to = |to: Page| {
        *page = to;
        chosen.line = 0;
    };
    let places = places(arenas.as_deref());
    match asked {
        Ask::Do(item) if !item.is_choice() => {
            // Whatever is done, what was chosen is kept.
            if let Some(kept) = &kept
                && let Err(problem) = kept.0.write(&choices.0.write())
            {
                warn!("the choices are not kept: {problem}");
            }
            match item {
                Item::Go => *start = Start::Asked,
                Item::Resume => turn_to(Page::None),
                Item::Tune => {
                    turn_to(Page::None);
                    panel.open();
                }
                Item::Settings => turn_to(Page::Settings),
                Item::Credits => turn_to(Page::Credits),
                Item::Back => turn_to(home),
                Item::Leave => {
                    turn_to(Page::Main);
                    next.set(Screen::Menu);
                }
                Item::Quit => {
                    exit.write(AppExit::Success);
                }
                _ => {}
            }
        }
        Ask::Do(item) => item.turn(&mut choices, places, 1),
        Ask::Turn(item, steps) => item.turn(&mut choices, places, steps),
    }
}

fn places(arenas: Option<&Arenas>) -> &[String] {
    arenas.map_or(&[], |arenas| &arenas.0)
}

/// Lays the page that has just been opened.
fn lay(
    page: Res<Page>,
    fonts: Res<Fonts>,
    origin: Option<Res<MapOrigin>>,
    chart: Option<Res<Sheet>>,
    mut papers: ResMut<Assets<Paper>>,
    sheets: Query<Entity, With<Leaf>>,
    mut commands: Commands,
) {
    for old in &sheets {
        commands.entity(old).despawn();
    }
    if *page == Page::None {
        return;
    }
    let dark = |alpha: f32| Color::srgba(0.015, 0.018, 0.028, alpha);
    let shade = LinearGradient::to_right(vec![
        ColorStop::new(dark(0.94), percent(0)),
        ColorStop::new(dark(0.80), percent(34)),
        ColorStop::new(dark(0.0), percent(72)),
    ]);
    let sheet = (
        Leaf,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            padding: UiRect::left(px(120)),
            row_gap: px(4),
            ..default()
        },
        GlobalZIndex(6),
    );
    let mut sheet = commands.spawn(sheet);
    if *page == Page::Credits {
        sheet.insert(BackgroundColor(palette::DARK));
    } else {
        sheet.insert(BackgroundGradient::from(shade));
    }
    sheet.with_children(|sheet| {
        let large = if *page == Page::Main { 136.0 } else { 72.0 };
        sheet.spawn(written(&fonts.title, large, palette::CHALK, page.title()));
        if *page == Page::Main {
            sheet.spawn((
                written(&fonts.bold, 30.0, palette::AMBER, text::SUBTITLE),
                Node {
                    margin: UiRect::top(px(-14)),
                    ..default()
                },
            ));
        }
        sheet.spawn(Node {
            height: px(34),
            ..default()
        });
        if *page == Page::Credits
            && let Some(origin) = origin
        {
            credits(sheet, &fonts, &origin);
        }
        for item in page.items() {
            line(sheet, &fonts, *item);
        }
        sheet.spawn((
            written(&fonts.body, 19.0, palette::RED, ""),
            Notice,
            Node {
                margin: UiRect::top(px(16)),
                ..default()
            },
        ));
    });
    if *page == Page::Main
        && let Some(chart) = chart
    {
        let paper = papers.add(chart.around(Vec2::ZERO, (130.0, 0.0), (1.35, PLAN), 0.06));
        sheet.with_children(|sheet| lay_the_chart(sheet, &fonts, paper));
    }
    if *page == Page::Main {
        sheet.with_child((
            written(&fonts.bold, 22.0, palette::AMBER, ""),
            Progress,
            Node {
                position_type: PositionType::Absolute,
                right: px(84),
                top: px(64),
                ..default()
            },
        ));
    }
    sheet.with_children(|sheet| foot(sheet, &fonts));
}

/// What is at the foot of every page: the keys, and whose the map is.
fn foot(sheet: &mut ChildSpawnerCommands<'_>, fonts: &Fonts) {
    sheet
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: px(120),
            bottom: px(62),
            column_gap: px(22),
            ..default()
        })
        .with_children(|row| {
            for (key, does) in text::menu::KEYS {
                row.spawn(key_cap(fonts, key, does));
            }
        });
    sheet.spawn((
        written(&fonts.body, 14.0, palette::DUST, text::CREDIT),
        Node {
            position_type: PositionType::Absolute,
            left: px(120),
            bottom: px(28),
            ..default()
        },
    ));
}

fn line(sheet: &mut ChildSpawnerCommands<'_>, fonts: &Fonts, item: Item) {
    let first = matches!(item, Item::Go | Item::Resume);
    let row = Node {
        width: px(620),
        height: px(if first { 72 } else { 48 }),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        padding: UiRect::axes(px(20), px(0)),
        border: UiRect::left(px(5)),
        border_radius: BorderRadius::right(px(8)),
        margin: UiRect::bottom(px(if first { 12 } else { 0 })),
        ..default()
    };
    let (font, size) = if first {
        (&fonts.title, 46.0)
    } else {
        (&fonts.bold, 27.0)
    };
    sheet
        .spawn((
            Button,
            Hovered::default(),
            item,
            row,
            BorderColor::all(Color::NONE),
            BackgroundColor(Color::NONE),
        ))
        .with_children(|row| {
            row.spawn((
                written(font, size, palette::CHALK, item.name()),
                Label(item),
            ));
            if !item.is_choice() {
                return;
            }
            row.spawn(Node {
                width: px(380),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|side| {
                let arrow = |steps: i32, sign: &'static str| {
                    (
                        Button,
                        Hovered::default(),
                        Arrow(item, steps),
                        Node {
                            width: px(38),
                            height: px(34),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border_radius: BorderRadius::all(px(6)),
                            ..default()
                        },
                        BackgroundColor(palette::LINE.with_alpha(0.08)),
                        children![written(&fonts.bold, 28.0, palette::AMBER, sign)],
                    )
                };
                side.spawn(arrow(-1, "‹"));
                side.spawn((written(&fonts.body, 22.0, palette::CHALK, ""), Value(item)));
                side.spawn(arrow(1, "›"));
            });
        });
}

/// The chosen place from above, beside the first page.
fn lay_the_chart(sheet: &mut ChildSpawnerCommands<'_>, fonts: &Fonts, paper: Handle<Paper>) {
    sheet
        .spawn(Node {
            position_type: PositionType::Absolute,
            right: px(84),
            bottom: px(84),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::End,
            row_gap: px(10),
            ..default()
        })
        .with_children(|corner| {
            corner.spawn((
                written(&fonts.title, 38.0, palette::CHALK, ""),
                Value(Item::Place),
            ));
            corner.spawn((
                Plan,
                MaterialNode(paper),
                Node {
                    width: px(PLAN * 1.35),
                    height: px(PLAN),
                    ..default()
                },
            ));
        });
}

/// The chart follows the choice.
fn point_the_chart(
    town: Res<Town>,
    choices: Res<Choices>,
    chart: Res<Sheet>,
    scale: Res<UiScale>,
    plan: Single<&MaterialNode<Paper>, With<Plan>>,
    mut papers: ResMut<Assets<Paper>>,
) {
    let world = &town.0;
    let place = world.place(&choices.0.place);
    let middle = place.map_or(Vec2::ZERO, |place| place.seen_from);
    let reach = if place.is_some() { 130.0 } else { 620.0 };
    if let Some(mut paper) = papers.get_mut(&plan.0) {
        *paper = chart.around(middle, (reach, 0.0), (1.35, PLAN * scale.0), 0.06);
    }
}

/// The credits of the package without the marks of its format.
fn plain(credits: &str) -> String {
    credits
        .lines()
        .map(|line| {
            line.trim_start_matches(['#', '>', ' '])
                .replace("**", "")
                .replace('`', "")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The part of the credits that whoever shows the map must show.
fn first_part(credits: &str) -> &str {
    credits.split("\n---").next().unwrap_or(credits)
}

fn credits(sheet: &mut ChildSpawnerCommands<'_>, fonts: &Fonts, origin: &MapOrigin) {
    let map = format!(
        "Mappa: fmichael98/Rimini3D {} · {}",
        origin.0.commit, origin.0.date
    );
    sheet.spawn(written(&fonts.body, 17.0, palette::AMBER, &map));
    for words in [&plain(first_part(&origin.0.credits)), text::OUR_CREDITS] {
        sheet.spawn((
            written(&fonts.body, 15.0, palette::CHALK, words),
            Node {
                max_width: percent(86),
                margin: UiRect::bottom(px(12)),
                ..default()
            },
        ));
    }
}

/// Writes the values, and shows which line is chosen.
fn fill(
    page: Res<Page>,
    chosen: Res<Chosen>,
    choices: Res<Choices>,
    (start, doing): (Res<Start>, Res<Doing>),
    mut values: Query<(&Value, &mut Text), (Without<Notice>, Without<Progress>)>,
    mut lines: Query<(&Item, &mut BorderColor, &mut BackgroundColor)>,
    mut labels: Query<(&Label, &mut TextColor, &mut TextShadow)>,
    mut notice: Query<(&mut Text, &mut TextColor), (With<Notice>, Without<Label>)>,
    mut progress: Query<&mut Text, (With<Progress>, Without<Notice>)>,
) {
    let now = page.items().get(chosen.line);
    for (Value(item), mut words) in &mut values {
        let fresh = item.value(&choices);
        if words.0 != fresh {
            words.0 = fresh;
        }
    }
    let first = |item: &Item| matches!(item, Item::Go | Item::Resume);
    for (item, mut border, mut ground) in &mut lines {
        let on = now == Some(item);
        let edge = if on || first(item) {
            palette::AMBER
        } else {
            palette::LINE
        };
        border.set_if_neq(BorderColor::all(edge));
        ground.set_if_neq(BackgroundColor(match (on, first(item)) {
            (true, true) => palette::AMBER,
            (true, false) => palette::AMBER.with_alpha(0.20),
            (false, true) => palette::AMBER.with_alpha(0.14),
            (false, false) => palette::SHADE.with_alpha(0.45),
        }));
    }
    for (Label(item), mut colour, mut shadow) in &mut labels {
        // Dark on the full amber.
        let full = now == Some(item) && first(item);
        shadow.color = Color::BLACK.with_alpha(if full { 0.0 } else { 0.7 });
        colour.set_if_neq(TextColor(if full {
            palette::NIGHT
        } else {
            palette::CHALK
        }));
    }
    let (said, colour) = match &*start {
        Start::No => ("", palette::CHALK),
        Start::Asked | Start::Laid(_) => (text::WAITING, palette::AMBER),
        Start::Refused(why) => (why.as_str(), palette::RED),
    };
    for (mut words, mut ink) in &mut notice {
        if words.0 != said {
            said.clone_into(&mut words.0);
        }
        ink.set_if_neq(TextColor(colour));
    }
    for mut words in &mut progress {
        if words.0 != doing.0 {
            words.0.clone_from(&doing.0);
        }
    }
}

/// Behind the first page: the chosen place, looked at slowly.
fn drift(
    town: Res<Town>,
    choices: Res<Choices>,
    time: Res<Time>,
    camera: Single<(&mut Transform, &mut Projection), With<scene::Camera>>,
) {
    let world = &town.0;
    let chosen = world.place(&choices.0.place);
    let Some(place) = chosen.or_else(|| world.places().first()) else {
        return;
    };
    let at = world.free_near(place.seen_from, RADIUS, TALL);
    let ground = world.walkable().top_support(at).height();
    let now = time.elapsed_secs();
    let (mut eyes, mut lens) = camera.into_inner();
    eyes.translation = to_world(at, ground + 2.3 + (now * 0.11).sin() * 0.3);
    // A little to the left: the words are there.
    let yaw = place.yaw + 0.22 + (now * 0.07).sin() * 0.3;
    eyes.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(0.07);
    if let Projection::Perspective(lens) = &mut *lens {
        lens.fov = scene::field_of_view(&choices);
    }
}

fn dress_the_window(
    choices: Res<Choices>,
    config: Res<ClientConfig>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    mut last: Local<Option<(bool, bool)>>,
) {
    let wanted = (choices.0.fullscreen, choices.0.vsync);
    // As it was opened, until somebody changes something.
    let before = last.replace(wanted);
    if before.is_none_or(|before| before == wanted) || config.capture.is_some() {
        return;
    }
    window.mode = if wanted.0 {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    };
    window.present_mode = present_mode(wanted.1);
}

/// A shooter wants the freshest picture, not the smoothest: but a whole one,
/// not the top of one and the bottom of the next.
pub fn present_mode(vsync: bool) -> PresentMode {
    if vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::Mailbox
    }
}

fn tune(choices: Res<Choices>, mut volume: ResMut<GlobalVolume>) {
    if choices.is_changed() {
        // As ears hear it: half the way is half as loud.
        let part = choices.0.volume.get();
        volume.volume = Volume::Linear(part * part * 1.6);
    }
}

/// Whether somebody is playing: the session is there and no page is open.
pub fn nothing_open(page: Res<Page>, session: Option<Res<Session>>) -> bool {
    *page == Page::None && session.is_some()
}

#[cfg(test)]
mod tests {
    use game_app::settings::Settings;

    use super::*;

    #[test]
    fn every_line_has_a_name_and_every_choice_a_value() {
        let mut choices = Choices(Settings::default());
        let arenas = ["Piazza A".to_owned(), "Piazza B".to_owned()];
        choices.0.place.clone_from(&arenas[0]);
        for page in [Page::Main, Page::Pause, Page::Settings, Page::Credits] {
            assert_ne!(page.title(), "");
            for item in page.items() {
                assert_ne!(item.name(), "");
                let before = item.value(&choices);
                assert_eq!(before.is_empty(), !item.is_choice(), "{item:?}");
                if item.is_choice() {
                    item.turn(&mut choices, &arenas, 1);
                    assert_ne!(item.value(&choices), before, "{item:?}");
                    item.turn(&mut choices, &arenas, -1);
                    assert_eq!(item.value(&choices), before, "{item:?}");
                }
            }
        }
    }

    #[test]
    fn credits_are_read_without_their_marks() {
        let credits = "# Crediti\n\n- **Mappa** `x`\n> una riga\n---\nil resto";
        assert_eq!(plain(first_part(credits)), "Crediti\n\n- Mappa x\nuna riga");
    }
}
