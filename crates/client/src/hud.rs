//! What is written over the city whatever is played: the cross, the rounds,
//! the guns, how fast one flies, the keys at the start; and the clock of the
//! range. A match has its [`board`](crate::board).

use bevy::diagnostic::{Diagnostic, DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;
use game_app::domain::event::{MatchEvent, PLAYER};
use game_app::domain::fighter::Zone;
use game_app::domain::range::{Phase, Range, RangeEvent};
use game_app::domain::target::Part;
use game_app::domain::weapon::{Doing, Gun};
use game_app::session::{Event, Session as Game};

use crate::canvas::Canvas;
use crate::config::{Choices, ClientConfig};
use crate::costs::{self, Work};
use crate::flow::{Asked, Happened, MapOrigin, Paused, Screen, Session, Step};
use crate::input::Numbers;
use crate::look::{Fonts, key_cap, palette, written};
use crate::scene::field_of_view;
use crate::text;

/// The height of the window the sizes below are meant for.
const DESIGN_HEIGHT: f32 = 1080.0;
/// How long the keys are shown at the start, in seconds.
const KEYS_SECONDS: f32 = 14.0;
/// The most rounds a magazine is drawn with.
const MOST_ROUNDS: u16 = 60;
/// The bar of the push of a jump: how wide and how tall, and where it begins
/// from the left and from the bottom: a thread under the bar of the health.
const SPRING: Vec2 = Vec2::new(250.0, 3.0);
const SPRING_AT: Vec2 = Vec2::new(140.0, 58.0);
/// How long it stays once it is whole again, in seconds.
const SPRING_STAYS: f32 = 0.7;
/// How wide a gun of the list is.
const SLOT: f32 = 190.0;
/// How long the sign of a hit lasts.
const HIT_SECONDS: f32 = 0.22;

/// What is over the city while one plays, and goes while the game waits.
#[derive(Component, Debug)]
pub struct Overlay;

/// A line whose words follow the game.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Headline,
    Subline,
    Rounds,
    Magazine,
    /// The rounds of a gun of the list.
    Left(Gun),
    Flight,
    Numbers,
}

/// A gun of the list on the right, and its name there.
#[derive(Component, Debug)]
struct Slot(Gun);

/// See [`Slot`].
#[derive(Component, Debug)]
struct Name(Gun);

/// One of the four bars of the cross, or of the sign of a hit: which way it
/// is from the middle.
#[derive(Component, Debug)]
struct Bar(Vec2);

/// One of the four bars of the sign of a hit.
#[derive(Component, Debug)]
struct Mark;

/// What is left of the push of a jump.
#[derive(Component, Debug)]
struct Spring;

/// What the bar of the push lies on: empty, one still sees where it is.
#[derive(Component, Debug)]
struct Bed;

/// A round of the magazine: which one.
#[derive(Component, Debug)]
struct Round(u16);

/// The keys, for a while.
#[derive(Component, Debug)]
struct Keys;

/// How long the sign of the last hit is still seen, and its colour.
#[derive(Resource, Debug, Default)]
struct LastHit {
    left: f32,
    colour: Color,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FrameTimeDiagnosticsPlugin::default())
            .init_resource::<LastHit>()
            .add_systems(OnEnter(Screen::Playing), spawn)
            .add_systems(Update, scale)
            .add_systems(
                Update,
                (
                    give_way,
                    write,
                    hold.run_if(has_guns),
                    count_rounds,
                    hide_the_keys,
                    cross,
                    spring,
                    hits,
                )
                    .in_set(Step::View)
                    .run_if(in_state(Screen::Playing)),
            );
    }
}

/// Everything is sized for a window 1080 pixels tall and scaled to the real one.
fn scale(window: Single<&Window>, mut scale: ResMut<UiScale>) {
    let fresh = (window.height() / DESIGN_HEIGHT).max(0.3);
    if (scale.0 - fresh).abs() > 1e-3 {
        scale.0 = fresh;
    }
}

/// A page is open: what is written over the city would be under it.
fn give_way(paused: Res<Paused>, mut overlays: Query<&mut Visibility, With<Overlay>>) {
    for mut visibility in &mut overlays {
        visibility.set_if_neq(if paused.0 {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

fn has_guns(session: Option<Res<Session>>) -> bool {
    session.is_some_and(|session| session.0.is_armed())
}

fn whole() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

/// A bar in the middle of the screen, moved by its transform.
fn bar(size: Vec2, colour: Color) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            left: percent(50),
            top: percent(50),
            width: px(size.x),
            height: px(size.y),
            margin: UiRect {
                left: px(-size.x / 2.0),
                top: px(-size.y / 2.0),
                ..default()
            },
            ..default()
        },
        BackgroundColor(colour),
        UiTransform::default(),
    )
}

fn spawn(
    mut commands: Commands,
    fonts: Res<Fonts>,
    session: Res<Session>,
    config: Res<ClientConfig>,
) {
    let body = &fonts.body;
    let driving = session.0.drive().is_some();
    commands
        .spawn((DespawnOnExit(Screen::Playing), Overlay, whole()))
        .with_children(|screen| {
            for way in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                let size = if way.x == 0.0 {
                    Vec2::new(2.5, 11.0)
                } else {
                    Vec2::new(11.0, 2.5)
                };
                screen.spawn((Bar(way), bar(size, palette::CHALK)));
            }
            if !driving {
                screen
                    .spawn((
                        Bed,
                        GlobalZIndex(1),
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(SPRING_AT.x),
                            bottom: px(SPRING_AT.y),
                            width: px(SPRING.x),
                            height: px(SPRING.y),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                    ))
                    .with_child((
                        Spring,
                        Node {
                            width: percent(100),
                            height: percent(100),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                    ));
            }
            for turn in [1.0, 3.0, 5.0, 7.0] {
                let angle = turn * core::f32::consts::FRAC_PI_4;
                let place = Vec2::from_angle(angle) * 17.0;
                screen
                    .spawn((Mark, bar(Vec2::new(14.0, 3.0), Color::NONE)))
                    .insert(UiTransform {
                        translation: Val2::px(place.x, place.y),
                        rotation: Rot2::radians(angle),
                        ..default()
                    });
            }
            screen.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    top: px(34),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(2),
                    ..default()
                },
                children![
                    (
                        written(&fonts.title, 60.0, palette::CHALK, ""),
                        Line::Headline
                    ),
                    (written(body, 22.0, palette::DUST, ""), Line::Subline),
                ],
            ));
            screen.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(200),
                    right: px(48),
                    ..default()
                },
                children![(written(body, 18.0, palette::DUST, ""), Line::Numbers)],
            ));
            if session.0.is_armed() {
                magazine(screen, &fonts);
                list_the_guns(screen, &fonts);
            }
            if !driving {
                flight(screen, &fonts);
            }
            if config.capture.is_none() {
                lay_the_keys(screen, &fonts, &keys_of(&session.0));
            }
        });
}

/// How fast one flies, while one does.
fn flight(screen: &mut ChildSpawnerCommands<'_>, fonts: &Fonts) {
    screen.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            top: percent(78),
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![(
            written(&fonts.bold, 24.0, palette::AMBER, ""),
            Line::Flight,
            Node {
                padding: UiRect::axes(px(14), px(3)),
                border_radius: BorderRadius::all(px(7)),
                ..default()
            },
            BackgroundColor(Color::NONE),
        )],
    ));
}

/// The keys of what is played.
fn keys_of(game: &Game) -> Vec<(&'static str, &'static str)> {
    if game.drive().is_some() {
        return text::DRIVE_KEYS.to_vec();
    }
    let guns = game.is_armed().then_some(&text::GUN_KEYS[..]);
    let own = if game.range().is_some() {
        &text::RANGE_KEYS[..]
    } else if game.skirmish().is_some() {
        &text::MATCH_KEYS[..]
    } else {
        &text::WALK_KEYS[..]
    };
    let guns = guns.unwrap_or_default();
    [guns, own, &text::KEYS[..]].concat()
}

/// Every gun one has, one under the other: its key, its name, its rounds. The
/// one in the hands stands out.
fn list_the_guns(screen: &mut ChildSpawnerCommands<'_>, fonts: &Fonts) {
    screen
        .spawn(Node {
            position_type: PositionType::Absolute,
            right: px(0),
            top: percent(50),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::End,
            row_gap: px(6),
            margin: UiRect::top(px(-46)),
            ..default()
        })
        .with_children(|list| {
            for gun in Gun::ALL {
                let key = (gun as usize + 1).to_string();
                list.spawn((
                    Slot(gun),
                    Node {
                        width: px(SLOT),
                        height: px(43),
                        align_items: AlignItems::Center,
                        column_gap: px(12),
                        padding: UiRect::axes(px(14), px(0)),
                        border: UiRect::right(px(5)),
                        border_radius: BorderRadius::left(px(9)),
                        ..default()
                    },
                    BackgroundColor(palette::SHADE),
                    BorderColor::all(Color::NONE),
                ))
                .with_children(|slot| {
                    slot.spawn(written(&fonts.bold, 19.0, palette::CHALK, &key));
                    slot.spawn((
                        written(&fonts.bold, 25.0, palette::DUST, text::gun(gun)),
                        Name(gun),
                        Node {
                            flex_grow: 1.0,
                            ..default()
                        },
                    ));
                    slot.spawn((
                        written(&fonts.bold, 21.0, palette::DUST, ""),
                        Line::Left(gun),
                    ));
                });
            }
        });
}

/// The gun in the hands comes out of the list.
fn hold(
    session: Res<Session>,
    mut slots: Query<(&Slot, &mut Node, &mut BackgroundColor, &mut BorderColor)>,
    mut names: Query<(&Name, &mut TextColor)>,
) {
    let held = session.0.arms().held();
    for (Slot(gun), mut node, mut ground, mut edge) in &mut slots {
        let on = *gun == held;
        let wide = px(if on { SLOT + 30.0 } else { SLOT });
        if node.width != wide {
            node.width = wide;
        }
        ground.set_if_neq(BackgroundColor(if on {
            palette::HELD
        } else {
            palette::DARK.with_alpha(0.8)
        }));
        edge.set_if_neq(BorderColor::all(if on {
            palette::AMBER
        } else {
            Color::NONE
        }));
    }
    for (Name(gun), mut ink) in &mut names {
        ink.set_if_neq(TextColor(if *gun == held {
            palette::CHALK
        } else {
            palette::DUST
        }));
    }
}

/// The rounds, one by one and as a number.
fn magazine(screen: &mut ChildSpawnerCommands<'_>, fonts: &Fonts) {
    let (bold, body) = (&fonts.bold, &fonts.body);
    screen
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(40),
                right: px(44),
                padding: UiRect::axes(px(20), px(10)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::End,
                row_gap: px(4),
                border: UiRect::right(px(4)),
                border_radius: BorderRadius::left(px(10)),
                ..default()
            },
            BackgroundColor(palette::SHADE),
            BorderColor::all(palette::AMBER),
        ))
        .with_children(|panel| {
            panel.spawn((
                Node {
                    align_items: AlignItems::Baseline,
                    column_gap: px(8),
                    ..default()
                },
                children![
                    (written(bold, 74.0, palette::CHALK, ""), Line::Rounds),
                    (written(body, 26.0, palette::DUST, ""), Line::Magazine),
                ],
            ));
            panel
                .spawn(Node {
                    height: px(14),
                    column_gap: px(2),
                    ..default()
                })
                .with_children(|row| {
                    for at in 0..MOST_ROUNDS {
                        row.spawn((
                            Round(at),
                            Node {
                                width: px(4),
                                height: percent(100),
                                border_radius: BorderRadius::top(px(2)),
                                ..default()
                            },
                            BackgroundColor(palette::LINE),
                        ));
                    }
                });
        });
}

fn lay_the_keys(
    screen: &mut ChildSpawnerCommands<'_>,
    fonts: &Fonts,
    keys: &[(&'static str, &'static str)],
) {
    screen
        .spawn((
            Keys,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                bottom: px(26),
                padding: UiRect::axes(px(380), px(0)),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|middle| {
            middle
                .spawn((
                    Node {
                        padding: UiRect::axes(px(20), px(12)),
                        flex_wrap: FlexWrap::Wrap,
                        justify_content: JustifyContent::Center,
                        column_gap: px(20),
                        row_gap: px(9),
                        border_radius: BorderRadius::all(px(10)),
                        ..default()
                    },
                    BackgroundColor(palette::SHADE),
                ))
                .with_children(|row| {
                    for (key, does) in keys {
                        row.spawn(key_cap(fonts, key, does));
                    }
                });
        });
}

fn hide_the_keys(
    time: Res<Time>,
    mut shown_for: Local<f32>,
    keys: Query<(Entity, Ref<Keys>)>,
    mut commands: Commands,
) {
    for (keys, laid) in &keys {
        if laid.is_added() {
            *shown_for = 0.0;
        }
        *shown_for += time.delta_secs();
        if *shown_for > KEYS_SECONDS {
            commands.entity(keys).despawn();
        }
    }
}

/// A full bar for every round that is left.
fn count_rounds(
    session: Res<Session>,
    mut rounds: Query<(&Round, &mut Node, &mut BackgroundColor)>,
) {
    let arms = session.0.arms();
    let full = arms.held().spec().magazine;
    let left = match arms.doing() {
        Doing::Reloading(_) => 0,
        _ => arms.rounds(),
    };
    for (Round(at), mut node, mut colour) in &mut rounds {
        // The last of the row is the first to go.
        let display = if *at < full {
            Display::Flex
        } else {
            Display::None
        };
        // A long row of thin ones, or a short one of thick ones.
        let width = px(if full > 30 { 2.0 } else { 5.0 });
        if node.display != display || node.width != width {
            (node.display, node.width) = (display, width);
        }
        colour.set_if_neq(BackgroundColor(if *at >= left {
            palette::LINE
        } else if left * 4 <= full {
            palette::RED
        } else {
            palette::CHALK
        }));
    }
}

fn write(
    session: Res<Session>,
    (numbers, asked): (Res<Numbers>, Res<Asked>),
    diagnostics: Res<DiagnosticsStore>,
    work: Res<Work>,
    canvas: Res<Canvas>,
    (origin, config): (Option<Res<MapOrigin>>, Res<ClientConfig>),
    mut lines: Query<(&Line, &mut Text, &mut TextColor)>,
    mut bed: Query<(&Line, &mut BackgroundColor)>,
) {
    for (line, mut ground) in &mut bed {
        if *line == Line::Flight {
            let flies = session.0.body().is_ghost();
            ground.set_if_neq(BackgroundColor(if flies {
                palette::DARK
            } else {
                Color::NONE
            }));
        }
    }
    let game = &session.0;
    let arms = game.arms();
    let phase = game.range().map(Range::phase);
    let full = arms.held().spec().magazine;
    for (line, mut words, mut colour) in &mut lines {
        let (fresh, tint) = match line {
            Line::Headline => {
                let hurried =
                    matches!(phase, Some(Phase::Running(left, _)) if left.seconds() <= 10.0);
                let tint = match phase {
                    Some(Phase::Countdown(_) | Phase::Over(_)) => palette::AMBER,
                    _ if hurried => palette::RED,
                    _ => palette::CHALK,
                };
                (phase.map_or_else(String::new, text::headline), tint)
            }
            Line::Subline => (phase.map_or_else(String::new, text::subline), palette::DUST),
            Line::Rounds => {
                let reloading = matches!(arms.doing(), Doing::Reloading(_));
                let few = arms.rounds() * 4 <= full;
                let tint = if few { palette::RED } else { palette::CHALK };
                let rounds = if reloading {
                    "—".to_owned()
                } else {
                    arms.rounds().to_string()
                };
                (rounds, tint)
            }
            Line::Magazine => (format!("/ {full}"), palette::DUST),
            Line::Left(gun) => {
                let left = arms.rounds_of(*gun);
                let tint = match left {
                    _ if left * 4 <= gun.spec().magazine => palette::RED,
                    _ if *gun == arms.held() => palette::AMBER,
                    _ => palette::DUST,
                };
                (left.to_string(), tint)
            }
            Line::Flight => {
                let body = game.body();
                let words = if body.is_ghost() {
                    text::flight(body.flight(), asked.held.moves.sprint)
                } else {
                    String::new()
                };
                (words, palette::AMBER)
            }
            Line::Numbers => {
                let shown = if numbers.0 {
                    let frame = diagnostics
                        .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
                        .and_then(Diagnostic::smoothed)
                        .unwrap_or_default();
                    let fps = if frame > 0.0 { 1000.0 / frame } else { 0.0 };
                    let (at, feet) = (game.body().at(), game.body().feet());
                    let card = costs::on_the_card(&diagnostics).unwrap_or_default();
                    let told = format!(
                        "{fps:.0} fps · {frame:.1} ms · il più lento {:.0} ms\n\
                         scheda video {card:.1} ms · processore {:.1} ms\n\
                         disegnati {} × {} ({:.0}%)\n",
                        work.slowest,
                        work.thinking,
                        canvas.size.x,
                        canvas.size.y,
                        canvas.part * 100.0,
                    );
                    let passes = costs::passes(&diagnostics);
                    let passes = passes.iter().take(5);
                    let passes: Vec<_> = passes
                        .map(|(name, time)| format!("{name} {time:.1} ms"))
                        .collect();
                    let map = origin.as_ref().map(|origin| &origin.0.version);
                    format!(
                        "{told}{}\nest {:.1} · nord {:.1} · quota {feet:.2}\n{}",
                        passes.join("\n"),
                        at.x,
                        at.y,
                        text::versions(map, &config.version)
                    )
                } else {
                    String::new()
                };
                (shown, palette::DUST)
            }
        };
        if words.0 != fresh {
            words.0 = fresh;
        }
        colour.set_if_neq(TextColor(tint));
    }
}

/// How much push there is for the next jump. It is there while it is not
/// whole, then it goes: most of the time there is nothing to say.
fn spring(
    session: Res<Session>,
    time: Res<Time>,
    mut whole_for: Local<f32>,
    level: Option<Single<(&mut Node, &mut BackgroundColor), With<Spring>>>,
    bed: Option<Single<&mut BackgroundColor, (With<Bed>, Without<Spring>)>>,
) {
    let Some(level) = level else { return };
    let (mut node, mut colour) = level.into_inner();
    let part = session.0.body().spring();
    *whole_for = if part < 1.0 {
        0.0
    } else {
        *whole_for + time.delta_secs()
    };
    let width = percent((part * 100.0).round());
    if node.width != width {
        node.width = width;
    }
    let seen = (1.0 - *whole_for / SPRING_STAYS).clamp(0.0, 1.0);
    colour.set_if_neq(BackgroundColor(palette::AMBER.with_alpha(0.9 * seen)));
    if let Some(mut bed) = bed {
        bed.set_if_neq(BackgroundColor(Color::BLACK.with_alpha(0.45 * seen)));
    }
}

/// The cross opens as much as shots may stray, and goes when one aims.
fn cross(
    session: Res<Session>,
    paused: Res<Paused>,
    choices: Res<Choices>,
    mut bars: Query<(&Bar, &mut UiTransform, &mut BackgroundColor)>,
) {
    let aim = session.0.arms().aim();
    // How many design pixels an angle is, in the middle of the screen.
    let gap =
        session.0.spread().tan() / (field_of_view(&choices) / 2.0).tan() * DESIGN_HEIGHT / 2.0;
    let away = paused.0 || !session.0.player().is_up() || !session.0.is_armed();
    let seen = if away {
        0.0
    } else {
        (1.0 - aim * 2.0).clamp(0.0, 1.0)
    };
    for (Bar(way), mut place, mut colour) in &mut bars {
        let at = *way * (gap + 7.0);
        place.translation = Val2::px(at.x, at.y);
        colour.0 = palette::CHALK.with_alpha(seen * 0.92);
    }
}

fn hits(
    time: Res<Time>,
    mut happened: MessageReader<Happened>,
    mut last: ResMut<LastHit>,
    mut marks: Query<&mut BackgroundColor, With<Mark>>,
) {
    last.left = (last.left - time.delta_secs()).max(0.0);
    for Happened(event) in happened.read() {
        let (down, head) = match event {
            Event::Range(RangeEvent::TargetHit { part, down, .. }) => (*down, *part == Part::Head),
            Event::Match(MatchEvent::Hurt { by, zone, .. }) if *by == PLAYER => {
                (false, *zone == Zone::Head)
            }
            Event::Match(MatchEvent::Down { who, by, .. }) if *by == PLAYER && who != by => {
                (true, false)
            }
            _ => continue,
        };
        last.left = HIT_SECONDS;
        last.colour = if down {
            palette::RED
        } else if head {
            palette::AMBER
        } else {
            palette::CHALK
        };
    }
    let seen = last.left / HIT_SECONDS;
    for mut colour in &mut marks {
        colour.0 = last.colour.with_alpha(seen);
    }
}
