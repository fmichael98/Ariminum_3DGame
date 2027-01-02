//! Where one gives a name to a place of one's own: with the keys, or letter
//! by letter with the pad or the mouse.

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::Button;
use bevy::window::PrimaryWindow;
use game_app::atlas::{Berth, LONGEST, Stand};
use game_app::settings::Somewhere;

use crate::config::Choices;
use crate::flow::{Screen, Session, Step};
use crate::look::{Fonts, key_cap, palette, written};
use crate::marks::Marks;
use crate::menu::{Chosen, Kept, MenuSet, Page, Pointer};
use crate::{pad, text};

/// The letters one chooses from, row by row.
const LETTERS: [&str; 5] = [
    "ABCDEFGHIJ",
    "KLMNOPQRST",
    "UVWXYZÀÈÉÌ",
    "ÒÙ'-.,°()&",
    "0123456789",
];

/// What the name is for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Task {
    /// A new place, here.
    Keep(Stand),
    /// A place there is already, by its number.
    Rename(usize),
}

/// The name that is being written.
#[derive(Resource, Debug, Default)]
pub struct Naming {
    task: Option<Task>,
    name: String,
    /// The name is a proposal: what is written takes its place.
    is_proposed: bool,
    /// Where one comes back to.
    back: Page,
    /// Which letter, or what to do below them: column and row.
    at: (usize, usize),
}

impl Naming {
    /// Asks a name for a place where one is now.
    pub fn keep(&mut self, session: &Session, marks: &Marks, page: &mut Page) {
        let here = session.0.here();
        let name = marks.0.called(session.0.world(), here.at);
        let near = || session.0.nearest_place().map(str::to_owned);
        let name = name.or_else(near);
        let name = name.unwrap_or_else(|| text::name::USUAL.to_owned());
        self.ask(Task::Keep(here), &name, page);
    }

    /// Asks another name for a place.
    pub fn rename(&mut self, index: usize, name: &str, page: &mut Page) {
        self.ask(Task::Rename(index), name, page);
    }

    fn ask(&mut self, task: Task, name: &str, page: &mut Page) {
        *self = Self {
            task: Some(task),
            name: name.chars().take(LONGEST).collect(),
            is_proposed: true,
            back: *page,
            at: (0, 0),
        };
        *page = Page::Name;
    }

    fn write(&mut self, letters: &str) {
        if core::mem::take(&mut self.is_proposed) {
            self.name.clear();
        }
        for letter in letters.chars().filter(|one| !one.is_control()) {
            if self.name.chars().count() < LONGEST {
                self.name.push(letter);
            }
        }
    }

    fn rub_out(&mut self) {
        self.is_proposed = false;
        self.name.pop();
    }

    /// The letter under the hand, as it is written: large at the beginning
    /// of a word, small in it. `None` on what there is to do below.
    fn letter(&self) -> Option<char> {
        let letter = LETTERS.get(self.at.1)?.chars().nth(self.at.0)?;
        let begins =
            self.is_proposed || self.name.chars().next_back().is_none_or(|last| last == ' ');
        if begins {
            return Some(letter);
        }
        letter.to_lowercase().next()
    }

    fn go(&mut self, by: IVec2) {
        let rows = LETTERS.len() as i32 + 1;
        let row = (self.at.1 as i32 - by.y).rem_euclid(rows) as usize;
        let many = |row: usize| match LETTERS.get(row) {
            Some(letters) => letters.chars().count(),
            None => text::name::ACTIONS.len(),
        };
        // Below there are fewer things, and wider: one goes to what is under.
        let column = self.at.0 * many(row) / many(self.at.1);
        let column = (column as i32 + by.x).rem_euclid(many(row) as i32) as usize;
        self.at = (column, row);
    }
}

/// Where one is going, from what was pressed below the letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ends {
    Done,
    Left,
}

/// A letter, or something to do: its column and row.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct Cap(usize, usize);

/// The name, as it is now.
#[derive(Component, Debug)]
struct Name;

/// The whole of the page.
#[derive(Component, Debug)]
struct Leaf;

/// See the [module docs](self).
#[derive(Debug)]
pub struct NamingPlugin;

impl Plugin for NamingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Naming>().add_systems(
            Update,
            (
                lay.run_if(resource_changed::<Page>),
                (hands, fill).chain().run_if(resource_equals(Page::Name)),
            )
                .chain()
                .in_set(Step::Input)
                .after(MenuSet)
                .run_if(not(in_state(Screen::Loading))),
        );
    }
}

/// Keys write; the cross and the mouse choose a letter.
fn hands(
    mut typed: MessageReader<KeyboardInput>,
    (keys, pads): (Res<ButtonInput<KeyCode>>, Query<&Gamepad>),
    (caps, window): (
        Query<(Ref<Hovered>, &Cap)>,
        Single<&Window, With<PrimaryWindow>>,
    ),
    pressed: Query<&Cap, Added<Pressed>>,
    mut naming: ResMut<Naming>,
    mut page: ResMut<Page>,
    (mut marks, mut choices): (ResMut<Marks>, ResMut<Choices>),
    (mut chosen, kept): (ResMut<Chosen>, Option<Res<Kept>>),
    (mut stick, mut pointer): (Local<IVec2>, Local<Pointer>),
) {
    let by_mouse = pointer.moves(window.physical_cursor_position());
    let flick = pad::flicked(&pads, &mut stick);
    if page.is_changed() {
        // The key that opened the page is not a letter of the name.
        typed.clear();
        return;
    }
    let mut ends = None;
    for one in typed.read().filter(|one| one.state == ButtonState::Pressed) {
        match &one.logical_key {
            Key::Enter => ends = Some(Ends::Done),
            Key::Escape => ends = Some(Ends::Left),
            Key::Backspace | Key::Delete => naming.rub_out(),
            Key::Space => naming.write(" "),
            Key::Character(letters) => naming.write(letters),
            _ => {}
        }
    }
    let key = |key| i32::from(keys.just_pressed(key));
    let by = flick
        + IVec2::new(
            key(KeyCode::ArrowRight) - key(KeyCode::ArrowLeft),
            key(KeyCode::ArrowUp) - key(KeyCode::ArrowDown),
        );
    if by != IVec2::ZERO {
        naming.go(by);
    }
    for (hovered, cap) in &caps {
        if by_mouse && hovered.get() && hovered.is_changed() {
            naming.at = (cap.0, cap.1);
        }
    }
    let mut does = pad::pressed(&pads, GamepadButton::South);
    for cap in &pressed {
        naming.at = (cap.0, cap.1);
        does = true;
    }
    if does {
        match (naming.letter(), naming.at.0) {
            (Some(letter), _) => naming.write(letter.encode_utf8(&mut [0; 4])),
            (None, 0) => naming.write(" "),
            (None, 1) => naming.rub_out(),
            (None, 2) => ends = Some(Ends::Left),
            (None, _) => ends = Some(Ends::Done),
        }
    }
    if pad::pressed(&pads, GamepadButton::West) {
        naming.rub_out();
    }
    if pad::pressed(&pads, GamepadButton::East) {
        ends = Some(Ends::Left);
    }
    if pad::pressed(&pads, GamepadButton::Start) {
        ends = Some(Ends::Done);
    }
    match ends {
        None => {}
        Some(Ends::Left) => *page = naming.back,
        Some(Ends::Done) => {
            // Without a name nothing is done: one goes on writing.
            if let Some(said) = finish(&naming, &mut marks, &mut choices) {
                chosen.said = said;
                *page = naming.back;
                if let Some(kept) = &kept {
                    kept.write(&choices);
                }
            }
        }
    }
}

/// Keeps the place with its name; says so, or nothing if there is no name.
fn finish(naming: &Naming, marks: &mut Marks, choices: &mut Choices) -> Option<String> {
    let said = match naming.task? {
        Task::Keep(stand) => {
            let berth = Berth::new(&naming.name, stand)?;
            match marks.0.add(&berth) {
                Some(name) => text::name::kept(name),
                None => text::name::FULL.to_owned(),
            }
        }
        Task::Rename(index) => {
            let before = marks.0.berths().get(index)?.name().to_owned();
            let name = marks.0.rename(index, &naming.name)?.to_owned();
            // Who begins from there still does.
            if choices.0.place == Somewhere::Mine(before) {
                choices.0.place = Somewhere::Mine(name.clone());
            }
            text::name::kept(&name)
        }
    };
    Some(said)
}

fn lay(
    page: Res<Page>,
    naming: Res<Naming>,
    fonts: Res<Fonts>,
    leaves: Query<Entity, With<Leaf>>,
    mut commands: Commands,
) {
    for old in &leaves {
        commands.entity(old).despawn();
    }
    if *page != Page::Name {
        return;
    }
    let title = match naming.task {
        Some(Task::Rename(_)) => text::name::AGAIN,
        _ => text::name::NEW,
    };
    let row = || Node {
        column_gap: px(8),
        ..default()
    };
    commands
        .spawn((
            Leaf,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(8),
                ..default()
            },
            BackgroundColor(palette::DARK),
            GlobalZIndex(9),
        ))
        .with_children(|sheet| {
            sheet.spawn(written(&fonts.title, 60.0, palette::CHALK, title));
            let hint = text::name::HINT;
            sheet.spawn(written(&fonts.body, 20.0, palette::DUST, hint));
            sheet
                .spawn((
                    Node {
                        width: px(720),
                        height: px(72),
                        align_items: AlignItems::Center,
                        padding: UiRect::axes(px(22), px(0)),
                        margin: UiRect::axes(px(0), px(18)),
                        border: UiRect::bottom(px(4)),
                        ..default()
                    },
                    BackgroundColor(palette::LINE.with_alpha(0.08)),
                    BorderColor::all(palette::AMBER),
                ))
                .with_child((
                    written(&fonts.bold, 40.0, palette::CHALK, ""),
                    TextLayout::no_wrap(),
                    Name,
                ));
            let cap = |at: Cap, wide: f32| {
                (
                    Button,
                    Hovered::default(),
                    at,
                    Node {
                        width: px(wide),
                        height: px(58),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border_radius: BorderRadius::all(px(7)),
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                )
            };
            for (up, letters) in LETTERS.iter().enumerate() {
                sheet.spawn(row()).with_children(|row| {
                    for (across, letter) in letters.chars().enumerate() {
                        let letter = letter.to_string();
                        row.spawn(cap(Cap(across, up), 64.0)).with_child(written(
                            &fonts.bold,
                            28.0,
                            palette::CHALK,
                            &letter,
                        ));
                    }
                });
            }
            sheet.spawn(row()).with_children(|row| {
                for (across, does) in text::name::ACTIONS.iter().enumerate() {
                    row.spawn(cap(Cap(across, LETTERS.len()), 172.0))
                        .with_child(written(&fonts.bold, 24.0, palette::AMBER, does));
                }
            });
            sheet
                .spawn(Node {
                    column_gap: px(22),
                    margin: UiRect::top(px(26)),
                    ..default()
                })
                .with_children(|row| {
                    for (key, does) in text::name::KEYS {
                        row.spawn(key_cap(&fonts, key, does));
                    }
                });
        });
}

fn fill(
    naming: Res<Naming>,
    mut names: Query<(&mut Text, &mut TextColor), With<Name>>,
    mut caps: Query<(&Cap, &mut BackgroundColor)>,
) {
    for (mut words, mut ink) in &mut names {
        let fresh = format!("{}{}", naming.name, text::tuner::CARET);
        if words.0 != fresh {
            words.0 = fresh;
        }
        // A proposal is paler: it goes as soon as one writes.
        ink.set_if_neq(TextColor(if naming.is_proposed {
            palette::AMBER
        } else {
            palette::CHALK
        }));
    }
    for (Cap(across, up), mut ground) in &mut caps {
        ground.set_if_neq(BackgroundColor(if naming.at == (*across, *up) {
            palette::AMBER.with_alpha(0.55)
        } else {
            palette::LINE.with_alpha(0.10)
        }));
    }
}

#[cfg(test)]
mod tests {
    use game_app::settings::Settings;

    use super::*;

    fn here() -> Stand {
        Stand {
            at: Vec2::ONE,
            height: 2.0,
            yaw: 0.5,
        }
    }

    fn asked(task: Task, name: &str) -> Naming {
        let (mut naming, mut page) = (Naming::default(), Page::Pause);
        naming.ask(task, name, &mut page);
        assert_eq!((page, naming.back), (Page::Name, Page::Pause));
        naming
    }

    #[test]
    fn what_is_written_takes_the_place_of_the_proposal() {
        let mut naming = asked(Task::Keep(here()), "Corso d'Augusto");
        let (mut marks, mut choices) = (Marks::default(), Choices(Settings::default()));
        let said = finish(&naming, &mut marks, &mut choices);
        assert_eq!(said, Some(text::name::kept("Corso d'Augusto")));
        naming.write("Ca");
        naming.write("sà\n");
        naming.rub_out();
        naming.write("a");
        assert_eq!(naming.name, "Casa");
        naming.write(&"x".repeat(80));
        assert_eq!(naming.name.chars().count(), LONGEST);
        for _ in 0..99 {
            naming.rub_out();
        }
        assert_eq!(finish(&naming, &mut marks, &mut choices), None);
        assert_eq!(marks.0.berths().len(), 1);
        assert_eq!(marks.0.berths()[0].stand(), here());
    }

    #[test]
    fn with_the_cross_alone_one_writes_a_name() {
        let mut naming = asked(Task::Keep(here()), "Via Roma");
        let press = |naming: &mut Naming| {
            let letter = naming.letter().expect("a letter");
            naming.write(&letter.to_string());
        };
        naming.go(IVec2::new(1, 0));
        press(&mut naming);
        naming.go(IVec2::new(-1, 0));
        press(&mut naming);
        naming.go(IVec2::new(0, -1));
        press(&mut naming);
        assert_eq!(naming.name, "Bak", "large only at the beginning");
        // Up from the first row is what there is to do, and back.
        naming.at = (9, 0);
        naming.go(IVec2::new(0, 1));
        assert_eq!((naming.at, naming.letter()), ((3, LETTERS.len()), None));
        naming.go(IVec2::new(0, 1));
        assert_eq!(naming.at, (7, LETTERS.len() - 1));
        for (row, letters) in LETTERS.iter().enumerate() {
            assert_eq!(letters.chars().count(), 10, "{row}");
        }
    }

    #[test]
    fn who_begins_from_a_place_still_does_when_it_has_another_name() {
        let (mut marks, mut choices) = (Marks::default(), Choices(Settings::default()));
        marks.0.add(&Berth::new("Casa", here()).expect("a place"));
        choices.0.place = Somewhere::Mine("Casa".to_owned());
        let mut naming = asked(Task::Rename(0), "Casa");
        naming.write("Mare");
        assert!(finish(&naming, &mut marks, &mut choices).is_some());
        assert_eq!(choices.0.place, Somewhere::Mine("Mare".to_owned()));
        assert_eq!(marks.0.berths()[0].name(), "Mare");
    }
}
