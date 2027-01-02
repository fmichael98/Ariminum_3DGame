//! The panel one tunes the driving with, while one drives: a group of knobs
//! at a time, beside the road. The letters and the pad go on driving; arrows,
//! the cross of the pad and the mouse are for the panel.
//!
//! What is turned is in [`Choices`], and the car follows at once
//! ([`flow`](crate::flow)). Tunings with a name, and the one to send, are files
//! on a shelf of the folder of who plays.

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use game_app::domain::car::tuning::{Group, Knob, Preset, Tuning};
use game_app::handling;
use game_app::ports::Folder;
use game_app::settings::next_of;

use crate::car::is_driving;
use crate::config::{Choices, ClientConfig};
use crate::flow::{Paused, Screen, Step};
use crate::look::{Fonts, key_cap, palette, written};
use crate::menu::Kept;
use crate::{pad, text};

/// The shelf of the tunings.
const SHELF: &str = "regolazioni";
/// A key that is held turns on after this long, and then this often, in
/// seconds.
const HELD: (f32, f32) = (0.35, 0.05);
/// How wide the panel is.
const WIDE: f32 = 520.0;

/// The folder of who plays.
#[derive(Resource)]
pub struct Shelves(pub Box<dyn Folder>);

impl core::fmt::Debug for Shelves {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Shelves").finish_non_exhaustive()
    }
}

/// Where one is in the panel.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct Panel {
    /// The group, if it is open.
    group: Option<usize>,
    line: usize,
    /// The name that is being written.
    name: Option<String>,
    /// What was last said.
    said: String,
    /// The tunings with a name, and the one that is chosen.
    mine: Vec<String>,
    at: Option<usize>,
}

impl Panel {
    /// Opens it.
    pub fn open(&mut self) {
        *self = Self {
            group: Some(0),
            ..Self::default()
        };
    }

    /// Whether it is open.
    pub fn is_open(&self) -> bool {
        self.group.is_some()
    }

    /// Whether the keys write a name.
    pub fn is_typing(&self) -> bool {
        self.name.is_some()
    }

    fn rows(&self) -> Vec<Row> {
        let group = Group::ALL[self.group.unwrap_or(0) % Group::ALL.len()];
        let knobs = Knob::ALL.iter().copied();
        let knobs = knobs.filter(|knob| knob.spec().group == group);
        let rest = [Row::Reset, Row::From, Row::Mine, Row::Keep, Row::Send];
        knobs.map(Row::Knob).chain(rest).collect()
    }
}

/// A line of the panel.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Knob(Knob),
    Reset,
    From,
    Mine,
    Keep,
    Send,
}

impl Row {
    fn name(self) -> &'static str {
        match self {
            Self::Knob(knob) => text::tuner::knob(knob).0,
            Self::Reset => text::tuner::RESET,
            Self::From => text::tuner::FROM,
            Self::Mine => text::tuner::MINE,
            Self::Keep => text::tuner::KEEP,
            Self::Send => text::tuner::SEND,
        }
    }

    fn value(self, panel: &Panel, tuning: &Tuning) -> String {
        match self {
            Self::Knob(knob) => {
                let fine = if knob.spec().step < 0.1 { 2 } else { 1 };
                format!("{:.fine$}", tuning.get(knob)).replace('.', ",")
            }
            Self::From => text::tuner::preset(tuning.preset()).to_owned(),
            Self::Mine => {
                let now = panel.at.and_then(|at| panel.mine.get(at));
                now.map_or(text::tuner::NONE, String::as_str).to_owned()
            }
            Self::Keep => match &panel.name {
                Some(name) => format!("{name}{}", text::tuner::CARET),
                None => String::new(),
            },
            Self::Reset | Self::Send => String::new(),
        }
    }
}

/// The whole of it.
#[derive(Component, Debug)]
struct Leaf;

/// What is written at the right of a line.
#[derive(Component, Debug)]
struct Value(Row);

/// The bar of a knob, and the part of it that is full.
#[derive(Component, Debug)]
struct Track(Knob);

/// See [`Track`].
#[derive(Component, Debug)]
struct Full(Knob);

/// What the chosen line does, or what was last said.
#[derive(Component, Debug)]
struct Said;

/// See the [module docs](self).
#[derive(Debug)]
pub struct TunerPlugin;

impl Plugin for TunerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Panel>()
            .add_systems(
                Update,
                (write_a_name, hands, mouse, lay, fill)
                    .chain()
                    .in_set(Step::Input)
                    .run_if(in_state(Screen::Playing))
                    .run_if(is_driving),
            )
            .add_systems(OnExit(Screen::Playing), close);
    }
}

fn close(mut panel: ResMut<Panel>) {
    *panel = Panel::default();
}

/// What is asked of the chosen line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    Turn(i32),
    Do,
}

/// Arrows and cross: lines, groups and knobs.
fn hands(
    (keys, pads): (Res<ButtonInput<KeyCode>>, Query<&Gamepad>),
    (time, paused, config): (Res<Time<Real>>, Res<Paused>, Res<ClientConfig>),
    (shelves, kept): (Res<Shelves>, Option<Res<Kept>>),
    mut panel: ResMut<Panel>,
    mut choices: ResMut<Choices>,
    mut held: Local<f32>,
) {
    if paused.0 || config.replay.is_some() || panel.is_typing() {
        return;
    }
    if keys.just_pressed(KeyCode::F4) {
        if panel.is_open() {
            *panel = Panel::default();
            keep_the_choices(kept.as_deref(), &choices);
        } else {
            panel.open();
            panel.mine = shelves.0.names(SHELF);
        }
        return;
    }
    let Some(group) = panel.group else { return };
    let just = |key: KeyCode, button: GamepadButton| {
        i32::from(keys.just_pressed(key) || pad::pressed(&pads, button))
    };
    let down = just(KeyCode::ArrowDown, GamepadButton::DPadDown)
        - just(KeyCode::ArrowUp, GamepadButton::DPadUp);
    let fresh = just(KeyCode::ArrowRight, GamepadButton::DPadRight)
        - just(KeyCode::ArrowLeft, GamepadButton::DPadLeft);
    let now = |key: KeyCode, button: GamepadButton| {
        i32::from(keys.pressed(key) || pad::held(&pads, button))
    };
    let still = now(KeyCode::ArrowRight, GamepadButton::DPadRight)
        - now(KeyCode::ArrowLeft, GamepadButton::DPadLeft);
    // Held, it goes on by itself.
    let mut aside = fresh;
    *held = if still == 0 || fresh != 0 {
        0.0
    } else {
        *held + time.delta_secs()
    };
    if *held > HELD.0 {
        *held -= HELD.1;
        aside = still;
    }
    let back = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let other = just(KeyCode::Tab, GamepadButton::LeftTrigger);
    if other != 0 {
        let many = Group::ALL.len();
        panel.group = Some((group + if back { many - 1 } else { 1 }) % many);
        panel.line = 0;
        panel.said.clear();
        return;
    }
    let rows = panel.rows();
    if down != 0 {
        panel.line = (panel.line as i32 + down).rem_euclid(rows.len() as i32) as usize;
        panel.said.clear();
    }
    let row = rows[panel.line.min(rows.len() - 1)];
    let done = [KeyCode::Enter, KeyCode::NumpadEnter];
    if keys.any_just_pressed(done) {
        act(row, Ask::Do, &mut panel, &mut choices, &*shelves.0);
    } else if aside != 0 {
        act(row, Ask::Turn(aside), &mut panel, &mut choices, &*shelves.0);
    }
}

fn keep_the_choices(kept: Option<&Kept>, choices: &Choices) {
    if let Some(kept) = kept
        && let Err(problem) = kept.0.write(&choices.0.write())
    {
        warn!("the choices are not kept: {problem}");
    }
}

/// Does what is asked of a line.
fn act(row: Row, ask: Ask, panel: &mut Panel, choices: &mut Choices, shelves: &dyn Folder) {
    let tuning = &mut choices.0.tuning;
    let steps = match ask {
        Ask::Turn(steps) => steps,
        Ask::Do => 1,
    };
    match row {
        Row::Knob(knob) => {
            if ask != Ask::Do {
                tuning.turn(knob, steps);
            }
        }
        Row::Reset => {
            if ask == Ask::Do {
                let usual = Tuning::default();
                for row in panel.rows() {
                    if let Row::Knob(knob) = row {
                        tuning.set(knob, usual.get(knob));
                    }
                }
            }
        }
        Row::From => {
            let now = tuning.preset().unwrap_or_default();
            // One's own first goes back to the usual one.
            *tuning = match tuning.preset() {
                Some(_) => Tuning::of(next_of(&Preset::ALL, now, steps)),
                None => Tuning::of(now),
            };
        }
        Row::Mine => {
            let many = panel.mine.len() as i32;
            if many > 0 {
                let next = panel
                    .at
                    .map_or(0, |at| (at as i32 + steps).rem_euclid(many));
                panel.at = Some(next as usize);
                if let Some(text) = shelves.take(SHELF, &panel.mine[next as usize]) {
                    *tuning = handling::read(&text);
                }
            }
        }
        Row::Keep => {
            if ask == Ask::Do {
                panel.name = Some(String::new());
                text::tuner::NAME.clone_into(&mut panel.said);
            }
        }
        Row::Send => {
            if ask == Ask::Do {
                keep(text::tuner::TO_SEND, tuning, panel, shelves);
            }
        }
    }
}

fn keep(name: &str, tuning: &Tuning, panel: &mut Panel, shelves: &dyn Folder) {
    panel.said = match shelves.keep(SHELF, name, &handling::write(name, tuning)) {
        Ok(path) => text::tuner::kept(&path),
        Err(problem) => text::tuner::not_kept(&problem.to_string()),
    };
    panel.mine = shelves.names(SHELF);
    panel.at = panel.mine.iter().position(|one| one == name);
}

/// The keys write the name of a tuning, until Enter.
fn write_a_name(
    mut typed: MessageReader<KeyboardInput>,
    shelves: Res<Shelves>,
    choices: Res<Choices>,
    mut panel: ResMut<Panel>,
) {
    let Some(mut name) = panel.name.clone() else {
        typed.clear();
        return;
    };
    for one in typed.read() {
        if one.state != ButtonState::Pressed {
            continue;
        }
        match &one.logical_key {
            Key::Enter => {
                panel.name = None;
                if let Some(name) = handling::file_name(&name) {
                    keep(&name, &choices.0.tuning, &mut panel, &*shelves.0);
                }
                // What is left is not for the panel.
                typed.clear();
                return;
            }
            Key::Escape => {
                panel.name = None;
                panel.said.clear();
                typed.clear();
                return;
            }
            Key::Backspace => {
                name.pop();
            }
            Key::Space => name.push(' '),
            Key::Character(letters) => name.push_str(letters),
            _ => {}
        }
    }
    if panel.name.as_ref() != Some(&name) {
        panel.name = Some(name);
    }
}

/// The mouse takes a bar where it is pressed, or a line.
fn mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    tracks: Query<(&Track, &RelativeCursorPosition)>,
    lines: Query<(&Row, &RelativeCursorPosition)>,
    shelves: Res<Shelves>,
    mut panel: ResMut<Panel>,
    mut choices: ResMut<Choices>,
    mut taken: Local<Option<Knob>>,
) {
    if !panel.is_open() || panel.is_typing() {
        *taken = None;
        return;
    }
    let pressed = buttons.just_pressed(MouseButton::Left);
    if pressed && let Some((row, _)) = lines.iter().find(|(_, at)| at.cursor_over) {
        panel.line = panel.rows().iter().position(|one| one == row).unwrap_or(0);
        panel.said.clear();
        if !matches!(row, Row::Knob(_)) {
            act(*row, Ask::Do, &mut panel, &mut choices, &*shelves.0);
        }
    }
    if pressed {
        let over = tracks.iter().find(|(_, at)| at.cursor_over);
        *taken = over.map(|(track, _)| track.0);
    }
    if !buttons.pressed(MouseButton::Left) {
        *taken = None;
    }
    let Some(knob) = *taken else { return };
    let at = tracks.iter().find(|(track, _)| track.0 == knob);
    if let Some(at) = at.and_then(|(_, at)| at.normalized) {
        let spec = knob.spec();
        let part = (at.x + 0.5).clamp(0.0, 1.0);
        let mut tuning = choices.0.tuning;
        tuning.set(knob, spec.least + (spec.most - spec.least) * part);
        if tuning != choices.0.tuning {
            choices.0.tuning = tuning;
        }
    }
}

/// Lays the group that has just been opened.
fn lay(
    panel: Res<Panel>,
    fonts: Res<Fonts>,
    leaves: Query<Entity, With<Leaf>>,
    mut laid: Local<Option<usize>>,
    mut commands: Commands,
) {
    let there = !leaves.is_empty();
    if *laid == panel.group && there == panel.is_open() {
        return;
    }
    *laid = panel.group;
    for old in &leaves {
        commands.entity(old).despawn();
    }
    let Some(group) = panel.group else { return };
    commands
        .spawn((
            Leaf,
            DespawnOnExit(Screen::Playing),
            Node {
                position_type: PositionType::Absolute,
                right: px(28),
                top: px(28),
                width: px(WIDE),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(18)),
                row_gap: px(3),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(palette::DARK.with_alpha(0.86)),
            GlobalZIndex(4),
        ))
        .with_children(|sheet| {
            sheet.spawn(written(
                &fonts.title,
                30.0,
                palette::CHALK,
                text::tuner::TITLE,
            ));
            let names = Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(14),
                margin: UiRect::bottom(px(8)),
                ..default()
            };
            sheet.spawn(names).with_children(|names| {
                for (at, one) in Group::ALL.into_iter().enumerate() {
                    let color = if at == group {
                        palette::AMBER
                    } else {
                        palette::DUST
                    };
                    names.spawn(written(&fonts.bold, 20.0, color, text::tuner::group(one)));
                }
            });
            for row in panel.rows() {
                lay_a_row(sheet, &fonts, row);
            }
            sheet.spawn((
                written(&fonts.body, 15.0, palette::AMBER, ""),
                Said,
                Node {
                    min_height: px(38),
                    margin: UiRect::top(px(8)),
                    ..default()
                },
            ));
            let keys = Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(12),
                row_gap: px(4),
                ..default()
            };
            sheet.spawn(keys).with_children(|keys| {
                for (key, does) in text::tuner::KEYS {
                    keys.spawn(key_cap(&fonts, key, does));
                }
            });
            sheet.spawn(written(
                &fonts.body,
                14.0,
                palette::DUST,
                text::tuner::MEANWHILE,
            ));
        });
}

fn lay_a_row(sheet: &mut ChildSpawnerCommands<'_>, fonts: &Fonts, row: Row) {
    sheet
        .spawn((
            row,
            RelativeCursorPosition::default(),
            Node {
                height: px(30),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                padding: UiRect::axes(px(8), px(0)),
                border_radius: BorderRadius::all(px(5)),
                ..default()
            },
            BackgroundColor(Color::NONE),
        ))
        .with_children(|line| {
            line.spawn(written(&fonts.bold, 19.0, palette::CHALK, row.name()));
            line.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(10),
                ..default()
            })
            .with_children(|side| {
                if let Row::Knob(knob) = row {
                    side.spawn((
                        Track(knob),
                        RelativeCursorPosition::default(),
                        Node {
                            width: px(170),
                            height: px(14),
                            border_radius: BorderRadius::all(px(7)),
                            ..default()
                        },
                        BackgroundColor(palette::LINE),
                    ))
                    .with_child((
                        Full(knob),
                        Node {
                            height: percent(100),
                            border_radius: BorderRadius::all(px(7)),
                            ..default()
                        },
                        BackgroundColor(palette::AMBER),
                    ));
                }
                side.spawn((
                    written(&fonts.body, 18.0, palette::CHALK, ""),
                    Value(row),
                    Node {
                        min_width: px(52),
                        ..default()
                    },
                ));
            });
        });
}

/// Writes the values, and shows which line is chosen.
fn fill(
    panel: Res<Panel>,
    choices: Res<Choices>,
    mut values: Query<(&Value, &mut Text), Without<Said>>,
    mut bars: Query<(&Full, &mut Node)>,
    mut lines: Query<(&Row, &mut BackgroundColor)>,
    mut said: Query<&mut Text, With<Said>>,
) {
    if !panel.is_open() {
        return;
    }
    let tuning = &choices.0.tuning;
    for (Value(row), mut words) in &mut values {
        let fresh = row.value(&panel, tuning);
        if words.0 != fresh {
            words.0 = fresh;
        }
    }
    for (Full(knob), mut bar) in &mut bars {
        let wide = percent(tuning.part(*knob) * 100.0);
        if bar.width != wide {
            bar.width = wide;
        }
    }
    let rows = panel.rows();
    let now = rows.get(panel.line).copied();
    for (row, mut ground) in &mut lines {
        let color = if now == Some(*row) {
            palette::AMBER.with_alpha(0.22)
        } else {
            Color::NONE
        };
        ground.set_if_neq(BackgroundColor(color));
    }
    let words = match now {
        Some(Row::Knob(knob)) if panel.said.is_empty() => text::tuner::knob(knob).1.to_owned(),
        _ => panel.said.clone(),
    };
    for mut line in &mut said {
        if line.0 != words {
            line.0.clone_from(&words);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use game_app::ports::SourceError;
    use game_app::settings::Settings;

    use super::*;

    #[derive(Default)]
    struct Shelf(Mutex<BTreeMap<String, String>>);

    impl Folder for Shelf {
        fn keep(&self, _: &str, name: &str, text: &str) -> Result<String, SourceError> {
            let mut files = self.0.lock().expect("free");
            files.insert(name.to_owned(), text.to_owned());
            Ok(name.to_owned())
        }

        fn names(&self, _: &str) -> Vec<String> {
            self.0.lock().expect("free").keys().cloned().collect()
        }

        fn take(&self, _: &str, name: &str) -> Option<String> {
            self.0.lock().expect("free").get(name).cloned()
        }
    }

    #[test]
    fn a_tuning_is_kept_changed_and_found_again() {
        let shelf = Shelf::default();
        let mut choices = Choices(Settings::default());
        let mut panel = Panel::default();
        panel.open();
        act(
            Row::Knob(Knob::Ready),
            Ask::Turn(3),
            &mut panel,
            &mut choices,
            &shelf,
        );
        let mine = choices.0.tuning;
        assert_ne!(mine, Tuning::default());
        keep("prova", &mine, &mut panel, &shelf);
        act(Row::From, Ask::Turn(1), &mut panel, &mut choices, &shelf);
        assert_eq!(choices.0.tuning.preset(), Some(Preset::City));
        act(Row::From, Ask::Turn(1), &mut panel, &mut choices, &shelf);
        assert_eq!(choices.0.tuning.preset(), Some(Preset::Real));
        act(Row::Mine, Ask::Turn(1), &mut panel, &mut choices, &shelf);
        assert_eq!(choices.0.tuning, mine);
        act(Row::Reset, Ask::Do, &mut panel, &mut choices, &shelf);
        assert_eq!(choices.0.tuning, Tuning::default());
    }

    #[test]
    fn every_group_has_its_lines() {
        let mut panel = Panel::default();
        for group in 0..Group::ALL.len() {
            panel.group = Some(group);
            let rows = panel.rows();
            assert!((8..=14).contains(&rows.len()), "{group}: {}", rows.len());
        }
    }
}
