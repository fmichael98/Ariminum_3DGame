//! How a page is drawn: its title, its lines, the city beside the first one,
//! the keys below. Everything is sized for a screen 1080 high and scaled to
//! the real one.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BackgroundGradient, ColorStop, LinearGradient, RelativeCursorPosition};
use bevy::ui_widgets::Button;

use super::rows::{self, Row, SEEN, Shape};
use super::{Chosen, Given, Page};
use crate::config::{Choices, ClientConfig};
use crate::flow::{MapOrigin, Town};
use crate::loading::Doing;
use crate::look::{Fonts, key_cap, palette, written};
use crate::marks::{Marks, Trouble};
use crate::minimap::{Paper, Sheet};
use crate::start::{self, Start};
use crate::text;

/// How far from the left everything begins. Above the title, from here to the
/// right and [`OVER`] from the top, there is room for a line of who made what
/// one is looking at.
const ASIDE: f32 = 120.0;
/// See [`ASIDE`]: nothing else is laid so high.
const OVER: f32 = 72.0;
/// How wide a line is, and the part of it where its value is.
const WIDE: f32 = 790.0;
const VALUE: f32 = 470.0;
/// How long the bar of a line is, and how large its handle.
pub(super) const BAR: f32 = 330.0;
pub(super) const HANDLE: f32 = 22.0;
/// How tall the chart of the first page is.
const PLAN: f32 = 330.0;
const PLAN_WIDE: f32 = 1.35;

/// One of the two arrows of a line.
#[derive(Component, Debug)]
pub(super) struct Arrow(pub Row, pub i32);

/// One of the things of a line that are side by side.
#[derive(Component, Debug)]
pub(super) struct Segment(pub Row, pub usize);

/// Where the mouse takes the bar of a line.
#[derive(Component, Debug)]
pub(super) struct Track(pub Row);

/// What of a bar is full.
#[derive(Component, Debug)]
pub(super) struct Full(Row);

/// Words of a page that follow what is chosen.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Words {
    /// The name of a line.
    Name(Row),
    /// Its value.
    Value(Row),
    /// One of the things that are side by side.
    Segment(Row, usize),
    /// What one does in the chosen mode.
    About,
    /// What went wrong, what one waits for, what was done.
    Notice,
    /// How much of the city is there.
    Progress,
}

/// The chart of the first page.
#[derive(Component, Debug)]
pub(super) struct Plan;

/// The whole of a page.
#[derive(Component, Debug)]
pub(super) struct Leaf;

/// What a page was laid for.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Laid {
    page: Page,
    rows: Vec<Row>,
    charted: bool,
    /// Whether it was known where the map comes from.
    told: bool,
}

fn dark(alpha: f32) -> Color {
    Color::srgba(0.015, 0.018, 0.028, alpha)
}

/// Lays the page that is open, and again when it has other lines.
pub(super) fn lay(
    (page, chosen): (Res<Page>, Res<Chosen>),
    (choices, marks): (Res<Choices>, Res<Marks>),
    given: Given,
    fonts: Res<Fonts>,
    (origin, config): (Option<Res<MapOrigin>>, Res<ClientConfig>),
    chart: Option<Res<Sheet>>,
    mut papers: ResMut<Assets<Paper>>,
    leaves: Query<Entity, With<Leaf>>,
    mut last: Local<Option<Laid>>,
    mut commands: Commands,
) {
    let seat = given.seat(&choices, &marks, &chosen);
    let all = page.rows(&seat);
    let wanted = Laid {
        page: *page,
        rows: rows::seen(&all, chosen.line),
        charted: chart.is_some(),
        told: origin.is_some(),
    };
    if last.as_ref() == Some(&wanted) {
        return;
    }
    for old in &leaves {
        commands.entity(old).despawn();
    }
    let rows = &wanted.rows;
    if !rows.is_empty() {
        let leaf = commands
            .spawn((
                Leaf,
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    flex_direction: FlexDirection::Column,
                    // Always from the same height: a page with other lines
                    // does not jump.
                    padding: UiRect {
                        left: px(ASIDE),
                        top: px(OVER + 26.0),
                        bottom: px(100),
                        ..default()
                    },
                    row_gap: px(4),
                    ..default()
                },
                GlobalZIndex(6),
            ))
            .id();
        let mut leaf = commands.entity(leaf);
        if *page == Page::Credits {
            leaf.insert(BackgroundColor(palette::DARK));
        } else {
            leaf.insert(BackgroundGradient::from(LinearGradient::to_right(vec![
                ColorStop::new(dark(0.95), percent(0)),
                ColorStop::new(dark(0.86), percent(44)),
                ColorStop::new(dark(0.0), percent(80)),
            ])));
        }
        let map = origin.as_ref().map(|origin| &origin.0.version);
        let versions = text::versions(map, &config.version);
        leaf.with_child((
            written(&fonts.body, 18.0, palette::DUST, &versions),
            Node {
                position_type: PositionType::Absolute,
                left: px(ASIDE),
                top: px(18),
                ..default()
            },
        ));
        leaf.with_children(|sheet| {
            head(sheet, &fonts, *page, seat.playing.map(text::play));
            if *page == Page::Credits
                && let Some(origin) = &origin
            {
                credits(sheet, &fonts, origin);
            }
            for row in rows {
                line(sheet, &fonts, *row, &row.shape(&seat, *page));
                if *row == Row::Play {
                    sheet.spawn((
                        written(&fonts.body, 18.0, palette::DUST, ""),
                        Words::About,
                        Node {
                            margin: UiRect::new(px(WIDE - VALUE - 20.0), px(0), px(0), px(6)),
                            ..default()
                        },
                    ));
                }
            }
            let berths = (*page == Page::Places).then_some(marks.0.berths().len());
            below(sheet, &fonts, berths);
            if *page == Page::Main {
                let chart = chart.as_ref();
                let paper = chart
                    .map(|sheet| sheet.around(Vec2::ZERO, (130.0, 0.0), (PLAN_WIDE, PLAN), 0.06));
                beside(sheet, &fonts, paper.map(|paper| papers.add(paper)));
            }
            foot(sheet, &fonts, rows.contains(&Row::Tabs));
        });
    }
    *last = Some(wanted);
}

/// What is said below the lines; of the places of one's own, how many there
/// are.
fn below(sheet: &mut ChildSpawnerCommands<'_>, fonts: &Fonts, berths: Option<usize>) {
    sheet.spawn((
        written(&fonts.body, 19.0, palette::RED, ""),
        Words::Notice,
        Node {
            margin: UiRect::top(px(12)),
            min_height: px(24),
            ..default()
        },
    ));
    match berths {
        Some(0) => {
            let words = text::menu::NO_PLACES;
            sheet.spawn(written(&fonts.body, 21.0, palette::DUST, words));
        }
        Some(many) if many > SEEN => {
            let words = text::menu::so_many(many);
            sheet.spawn(written(&fonts.body, 18.0, palette::DUST, &words));
        }
        _ => {}
    }
}

/// On the right of the first page: how much of the city is there, and the
/// chosen place from above.
fn beside(sheet: &mut ChildSpawnerCommands<'_>, fonts: &Fonts, paper: Option<Handle<Paper>>) {
    sheet.spawn((
        written(&fonts.bold, 22.0, palette::AMBER, ""),
        Words::Progress,
        Node {
            position_type: PositionType::Absolute,
            right: px(84),
            top: px(64),
            ..default()
        },
    ));
    if let Some(paper) = paper {
        lay_the_chart(sheet, fonts, paper);
    }
}

/// The title, and what is under it.
fn head(
    sheet: &mut ChildSpawnerCommands<'_>,
    fonts: &Fonts,
    page: Page,
    playing: Option<&'static str>,
) {
    let (title, large) = match page {
        Page::Main => (text::TITLE, 118.0),
        Page::Pause => (text::PAUSED, 72.0),
        Page::Settings(_) => (text::menu::SETTINGS, 72.0),
        Page::Places => (text::menu::PLACES, 72.0),
        Page::Credits => (text::CREDITS, 72.0),
        Page::None | Page::Name | Page::Map => ("", 72.0),
    };
    sheet.spawn(written(
        &fonts.title,
        large,
        palette::CHALK,
        &title.to_uppercase(),
    ));
    let under = match page {
        Page::Main => Some(text::SUBTITLE),
        Page::Pause => playing,
        _ => None,
    };
    if let Some(under) = under {
        let over = if page == Page::Main { -12 } else { -8 };
        sheet.spawn((
            written(&fonts.bold, 28.0, palette::AMBER, under),
            Node {
                margin: UiRect::top(px(over)),
                ..default()
            },
        ));
    }
    sheet.spawn(Node {
        height: px(20),
        ..default()
    });
}

/// What is at the foot of every page: the keys, and whose the map is.
fn foot(sheet: &mut ChildSpawnerCommands<'_>, fonts: &Fonts, tabs: bool) {
    sheet
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: px(ASIDE),
            bottom: px(56),
            column_gap: px(22),
            ..default()
        })
        .with_children(|row| {
            let more = tabs.then_some(text::menu::TABS_KEY);
            for (key, does) in text::menu::KEYS.into_iter().chain(more) {
                row.spawn(key_cap(fonts, key, does));
            }
        });
    sheet.spawn((
        written(&fonts.body, 14.0, palette::DUST, text::CREDIT),
        Node {
            position_type: PositionType::Absolute,
            left: px(ASIDE),
            bottom: px(24),
            ..default()
        },
    ));
}

/// A line: its name, and on the right what it holds.
fn line(sheet: &mut ChildSpawnerCommands<'_>, fonts: &Fonts, row: Row, shape: &Shape) {
    let (first, tabs) = (row.is_first(), row == Row::Tabs);
    let (font, size) = if first {
        (&fonts.title, 46.0)
    } else {
        (&fonts.bold, 26.0)
    };
    let node = Node {
        width: px(WIDE),
        height: px(if first { 70 } else { 46 }),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        padding: UiRect::axes(px(if tabs { 0 } else { 20 }), px(0)),
        border: UiRect::left(px(5)),
        border_radius: BorderRadius::right(px(8)),
        margin: UiRect::bottom(px(if first || tabs { 10 } else { 0 })),
        ..default()
    };
    sheet
        .spawn((
            Button,
            Hovered::default(),
            row,
            node,
            BorderColor::all(Color::NONE),
            BackgroundColor(Color::NONE),
        ))
        .with_children(|line| {
            if !tabs {
                line.spawn((
                    written(font, size, palette::CHALK, ""),
                    TextLayout::no_wrap(),
                    Words::Name(row),
                ));
            }
            match shape {
                Shape::Act => {}
                Shape::Pick(names, _) => segments(line, fonts, row, names, tabs),
                Shape::Turn(_) => turner(line, fonts, row),
                Shape::Slide(..) => slider(line, fonts, row),
            }
        });
}

/// A few things side by side: each is pressed by itself.
fn segments(
    line: &mut ChildSpawnerCommands<'_>,
    fonts: &Fonts,
    row: Row,
    names: &[&'static str],
    tabs: bool,
) {
    // As wide as the others, or as the whole line for what heads a page.
    let (wide, tall, size) = if tabs {
        (px(WIDE - 5.0), 42, 24.0)
    } else {
        (px(VALUE), 34, 20.0)
    };
    line.spawn(Node {
        width: wide,
        flex_shrink: 0.0,
        column_gap: px(5),
        ..default()
    })
    .with_children(|side| {
        for (at, _) in names.iter().enumerate() {
            side.spawn((
                Button,
                Hovered::default(),
                Segment(row, at),
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    height: px(tall),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border_radius: BorderRadius::all(px(6)),
                    ..default()
                },
                BackgroundColor(Color::NONE),
            ))
            .with_child((
                written(&fonts.bold, size, palette::CHALK, ""),
                TextLayout::no_wrap(),
                Words::Segment(row, at),
            ));
        }
    });
}

/// Many things, one at a time between two arrows.
fn turner(line: &mut ChildSpawnerCommands<'_>, fonts: &Fonts, row: Row) {
    let arrow = |steps: i32, sign: &'static str| {
        (
            Button,
            Hovered::default(),
            Arrow(row, steps),
            Node {
                width: px(42),
                height: px(34),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(palette::LINE.with_alpha(0.10)),
            children![written(&fonts.bold, 28.0, palette::AMBER, sign)],
        )
    };
    line.spawn(Node {
        width: px(VALUE),
        flex_shrink: 0.0,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    })
    .with_children(|side| {
        side.spawn(arrow(-1, "‹"));
        side.spawn((
            written(&fonts.body, 21.0, palette::CHALK, ""),
            TextLayout::no_wrap(),
            Words::Value(row),
        ));
        side.spawn(arrow(1, "›"));
    });
}

/// A bar with a handle, and how much it is.
fn slider(line: &mut ChildSpawnerCommands<'_>, fonts: &Fonts, row: Row) {
    let round = BorderRadius::all(px(6));
    line.spawn(Node {
        width: px(VALUE),
        flex_shrink: 0.0,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    })
    .with_children(|side| {
        // Taller than it looks: easier to take.
        side.spawn((
            Track(row),
            RelativeCursorPosition::default(),
            Node {
                width: px(BAR),
                height: px(40),
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|track| {
            track
                .spawn((
                    Node {
                        width: percent(100),
                        height: px(10),
                        border_radius: round,
                        ..default()
                    },
                    BackgroundColor(palette::LINE),
                ))
                .with_children(|bed| {
                    bed.spawn((
                        Full(row),
                        Node {
                            height: percent(100),
                            border_radius: round,
                            ..default()
                        },
                        BackgroundColor(palette::AMBER),
                    ))
                    .with_child((
                        Node {
                            position_type: PositionType::Absolute,
                            right: px(0),
                            top: px((10.0 - HANDLE) / 2.0),
                            width: px(HANDLE),
                            height: px(HANDLE),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(palette::CHALK),
                    ));
                });
        });
        side.spawn((
            Node {
                width: px(88),
                justify_content: JustifyContent::End,
                ..default()
            },
            children![(
                written(&fonts.bold, 24.0, palette::CHALK, ""),
                TextLayout::no_wrap(),
                Words::Value(row)
            )],
        ));
    });
}

/// The chosen place from above, beside the first page.
fn lay_the_chart(sheet: &mut ChildSpawnerCommands<'_>, fonts: &Fonts, paper: Handle<Paper>) {
    sheet
        .spawn(Node {
            position_type: PositionType::Absolute,
            right: px(84),
            bottom: px(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::End,
            row_gap: px(10),
            ..default()
        })
        .with_children(|corner| {
            corner.spawn((
                written(&fonts.title, 36.0, palette::CHALK, ""),
                Words::Value(Row::Place),
            ));
            corner.spawn((
                Plan,
                MaterialNode(paper),
                Node {
                    width: px(PLAN * PLAN_WIDE),
                    height: px(PLAN),
                    ..default()
                },
            ));
        });
}

/// The chart follows the choice.
pub(super) fn point_the_chart(
    town: Res<Town>,
    (choices, marks): (Res<Choices>, Res<Marks>),
    chart: Res<Sheet>,
    scale: Res<UiScale>,
    plan: Single<&MaterialNode<Paper>, With<Plan>>,
    mut papers: ResMut<Assets<Paper>>,
) {
    use game_app::settings::Somewhere;
    let whole = choices.0.place == Somewhere::Everywhere;
    let (middle, reach) = match start::outlook(&town, &choices, &marks) {
        Some((at, _)) if !whole => (at, 130.0),
        _ => (Vec2::ZERO, 620.0),
    };
    if let Some(mut paper) = papers.get_mut(&plan.0) {
        *paper = chart.around(middle, (reach, 0.0), (PLAN_WIDE, PLAN * scale.0), 0.06);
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
    // Side by side, and all of it: as small as it takes.
    let theirs = plain(first_part(&origin.0.credits));
    let size = credits_size(&theirs);
    sheet
        .spawn(Node {
            width: percent(95),
            column_gap: px(40),
            margin: UiRect::vertical(px(10)),
            ..default()
        })
        .with_children(|row| {
            for (words, wide) in [(theirs.as_str(), 56.0), (text::OUR_CREDITS, 40.0)] {
                row.spawn((
                    written(&fonts.body, size, palette::CHALK, words),
                    Node {
                        width: percent(wide),
                        ..default()
                    },
                ));
            }
        });
}

/// How large the credits may be written to stay over the keys.
fn credits_size(words: &str) -> f32 {
    /// What there is for them, and how many letters there are in a line of
    /// the usual size.
    const ROOM: f32 = 690.0;
    const LETTERS: usize = 130;
    let lines: usize = words.lines().map(|line| 1 + line.len() / LETTERS).sum();
    (ROOM / (lines as f32 * 1.22)).clamp(9.0, 15.0)
}

/// Writes the words, fills the bars, and shows which line is chosen.
pub(super) fn fill(
    (page, chosen): (Res<Page>, Res<Chosen>),
    (choices, marks): (Res<Choices>, Res<Marks>),
    given: Given,
    (start, doing, trouble): (Res<Start>, Res<Doing>, Res<Trouble>),
    mut words: Query<(&Words, &mut Text, &mut TextColor, &mut TextShadow)>,
    mut lines: Query<(&Row, &mut BorderColor, &mut BackgroundColor), Without<Segment>>,
    mut picks: Query<(&Segment, &mut BackgroundColor), Without<Row>>,
    mut bars: Query<(&Full, &mut Node)>,
) {
    let seat = given.seat(&choices, &marks, &chosen);
    let now = page.rows(&seat).get(chosen.line).copied();
    let on = |row: Row| now == Some(row);
    let shape = |row: Row| row.shape(&seat, *page);
    for (words, mut text, mut ink, mut shadow) in &mut words {
        let mut colour = palette::CHALK;
        let mut lifted = true;
        let fresh = match words {
            Words::Name(row) => {
                // Dark on the full amber.
                if on(*row) && row.is_first() {
                    (colour, lifted) = (palette::NIGHT, false);
                }
                row.name(&seat)
            }
            Words::Value(row) => match shape(*row) {
                Shape::Turn(value) | Shape::Slide(_, value) => value,
                _ => String::new(),
            },
            Words::Segment(row, at) => match shape(*row) {
                Shape::Pick(names, picked) => {
                    if is_picked(*row, *at, picked, on(*row)) {
                        (colour, lifted) = (palette::NIGHT, false);
                    }
                    names.get(*at).copied().unwrap_or_default().to_owned()
                }
                _ => String::new(),
            },
            Words::About => {
                colour = palette::DUST;
                text::about(choices.0.play).to_owned()
            }
            Words::Notice => match &*start {
                Start::Asked | Start::Laid(_) => {
                    colour = palette::AMBER;
                    text::WAITING.to_owned()
                }
                Start::Refused(why) => {
                    colour = palette::RED;
                    why.clone()
                }
                Start::No if !trouble.0.is_empty() => {
                    colour = palette::RED;
                    trouble.0.clone()
                }
                Start::No => {
                    colour = palette::AMBER;
                    chosen.said.clone()
                }
            },
            Words::Progress => {
                colour = palette::AMBER;
                doing.0.clone()
            }
        };
        if text.0 != fresh {
            text.0 = fresh;
        }
        ink.set_if_neq(TextColor(colour));
        let shade = Color::BLACK.with_alpha(if lifted { 0.7 } else { 0.0 });
        if shadow.color != shade {
            shadow.color = shade;
        }
    }
    for (row, mut border, mut ground) in &mut lines {
        let edge = match (on(*row) || row.is_first(), *row) {
            (_, Row::Tabs) => Color::NONE,
            (true, _) => palette::AMBER,
            (false, _) => palette::LINE,
        };
        border.set_if_neq(BorderColor::all(edge));
        ground.set_if_neq(BackgroundColor(match (on(*row), row.is_first()) {
            _ if *row == Row::Tabs => Color::NONE,
            (true, true) => palette::AMBER,
            (true, false) => palette::AMBER.with_alpha(0.20),
            (false, true) => palette::AMBER.with_alpha(0.14),
            (false, false) => palette::SHADE.with_alpha(0.45),
        }));
    }
    for (Segment(row, at), mut ground) in &mut picks {
        let picked = match shape(*row) {
            Shape::Pick(_, picked) => is_picked(*row, *at, picked, on(*row)),
            _ => false,
        };
        // What is asked of a place is not a state: it is only there to ask.
        ground.set_if_neq(BackgroundColor(match (picked, on(*row)) {
            (true, true) => palette::AMBER,
            (true, false) => palette::AMBER.with_alpha(0.72),
            (false, _) => palette::LINE.with_alpha(0.10),
        }));
    }
    for (Full(row), mut bar) in &mut bars {
        if let Shape::Slide(part, _) = shape(*row) {
            // The handle is always whole inside the bar.
            let wide = px(HANDLE + (BAR - HANDLE) * part);
            if bar.width != wide {
                bar.width = wide;
            }
        }
    }
}

/// Whether one of the things side by side is lit: of those one can ask of a
/// place, only on the line where one is.
fn is_picked(row: Row, at: usize, picked: usize, on: bool) -> bool {
    at == picked && (on || !matches!(row, Row::Berth(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credits_are_read_without_their_marks() {
        let credits = "# Crediti\n\n- **Mappa** `x`\n> una riga\n---\nil resto";
        assert_eq!(plain(first_part(credits)), "Crediti\n\n- Mappa x\nuna riga");
    }

    #[test]
    fn long_credits_are_written_smaller_and_still_all() {
        assert_eq!(credits_size("poche\nrighe"), 15.0);
        let many = "- una fonte\n".repeat(50);
        let size = credits_size(&many);
        assert!(size < 12.0 && size * 1.22 * 50.0 <= 690.1, "{size}");
    }

    #[test]
    fn what_is_asked_of_a_place_is_lit_only_where_one_is() {
        assert!(is_picked(Row::Hour, 1, 1, false) && !is_picked(Row::Hour, 0, 1, true));
        assert!(is_picked(Row::Berth(3), 0, 0, true));
        assert!(!is_picked(Row::Berth(3), 0, 0, false));
    }
}
