//! What who plays has marked on the city: kept in their folder as soon as it
//! changes, and the sign of where they are going, over the streets.

use bevy::prelude::*;
use game_app::atlas::Atlas;
use game_app::domain::math::{lerp, to_world};
use game_app::ports::Folder;

use crate::flow::{Paused, Screen, Session, Step};
use crate::hud::Overlay;
use crate::look::{Fonts, diamond, palette, written};
use crate::tuner::Shelves;
use crate::{scene, text};

/// The shelf and the name of the file.
const SHELF: &str = "luoghi";
const NAME: &str = "miei-luoghi";
/// How high over the ground the sign is, in metres: from near by, and from
/// this far on, not to be lost behind the roofs.
const LOW: f32 = 2.6;
const HIGH: f32 = 14.0;
const FAR: f32 = 400.0;
/// How near the border of the screen it may be: 1 is the border itself.
const INSIDE: f32 = 0.9;
/// How long it is said that one has arrived, in seconds.
const SAID_FOR: f32 = 4.0;

/// See the [module docs](self).
#[derive(Resource, Debug, Default)]
pub struct Marks(pub Atlas);

impl Marks {
    /// What was kept the last time.
    pub fn from(folder: &dyn Folder) -> Self {
        let kept = folder.take(SHELF, NAME);
        Self(kept.map_or_else(Atlas::default, |text| Atlas::read(&text)))
    }
}

/// Why the marks could not be written; empty when they were.
#[derive(Resource, Debug, Default)]
pub struct Trouble(pub String);

/// The sign over the city.
#[derive(Component, Debug)]
struct Sign;

/// How far it is.
#[derive(Component, Debug)]
struct HowFar;

/// What is said on arriving, and for how long yet.
#[derive(Component, Debug)]
struct Said(f32);

/// See the [module docs](self).
#[derive(Debug)]
pub struct MarksPlugin;

impl Plugin for MarksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Trouble>()
            .add_systems(OnEnter(Screen::Playing), lay)
            .add_systems(
                Update,
                (arrive.in_set(Step::Effects), show.in_set(Step::Effects))
                    .chain()
                    .run_if(in_state(Screen::Playing)),
            )
            .add_systems(Last, keep.run_if(resource_changed::<Marks>));
    }
}

/// Written at once: nobody loses a place because the game was closed badly.
fn keep(marks: Res<Marks>, shelves: Res<Shelves>, mut trouble: ResMut<Trouble>) {
    if marks.is_added() {
        return;
    }
    let kept = shelves.0.keep(SHELF, NAME, &marks.0.write());
    trouble.0 = match kept {
        Ok(_) => String::new(),
        Err(problem) => {
            warn!("the marks are not kept: {problem}");
            text::name::not_kept(&problem.to_string())
        }
    };
}

fn lay(mut commands: Commands, fonts: Res<Fonts>) {
    commands
        .spawn((
            Sign,
            Overlay,
            DespawnOnExit(Screen::Playing),
            // Nothing but a point: what hangs from it is around its middle.
            Node {
                position_type: PositionType::Absolute,
                width: px(0),
                height: px(0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(7),
                ..default()
            },
            GlobalZIndex(1),
        ))
        .with_children(|sign| {
            sign.spawn(diamond(20.0));
            // On something dark: behind there may be a white wall.
            sign.spawn((
                Node {
                    flex_shrink: 0.0,
                    padding: UiRect::axes(px(9), px(1)),
                    border_radius: BorderRadius::all(px(6)),
                    ..default()
                },
                BackgroundColor(palette::DARK),
            ))
            .with_child((
                written(&fonts.bold, 22.0, palette::CHALK, ""),
                TextLayout::no_wrap(),
                HowFar,
            ));
        });
    commands.spawn((
        Overlay,
        DespawnOnExit(Screen::Playing),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            top: percent(20),
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![(written(&fonts.bold, 34.0, palette::CHALK, ""), Said(0.0))],
    ));
}

/// Who is there has no need of a sign any more.
fn arrive(
    session: Res<Session>,
    time: Res<Time>,
    mut marks: ResMut<Marks>,
    mut said: Single<(&mut Text, &mut Said)>,
) {
    let (words, left) = &mut *said;
    left.0 -= time.delta_secs();
    if left.0 <= 0.0 && !words.0.is_empty() {
        words.0.clear();
    }
    let Some(goal) = marks.0.goal() else { return };
    // Only who has arrived changes something.
    if marks
        .bypass_change_detection()
        .0
        .arrive(session.0.here().at)
    {
        marks.set_changed();
        let name = marks.0.called(session.0.world(), goal);
        words.0 = text::map::arrived(name.as_deref());
        left.0 = SAID_FOR;
    }
}

/// Where a point seen from the eyes is on the screen, −1 to 1 each way, up
/// and right; brought to the border if it is beyond it, or behind.
fn on_the_glass(seen: Vec3, half: Vec2) -> Vec2 {
    let flat = Vec2::new(seen.x, seen.y) / half;
    let ahead = -seen.z;
    if ahead > 0.1 {
        let place = flat / ahead;
        let over = place.abs().max_element() / INSIDE;
        return place / over.max(1.0);
    }
    // Behind: to the side one should turn to, and low, where nothing else is
    // written.
    let side = if flat.x < 0.0 { -1.0 } else { 1.0 };
    Vec2::new(side, -0.35) * INSIDE
}

fn show(
    session: Res<Session>,
    (marks, paused): (Res<Marks>, Res<Paused>),
    camera: Single<(&Transform, &Projection), With<scene::Camera>>,
    window: Single<&Window>,
    sign: Single<(&mut Node, &mut Visibility), (With<Sign>, Without<Said>)>,
    mut far: Single<&mut Text, (With<HowFar>, Without<Said>)>,
) {
    let (mut node, mut shown) = sign.into_inner();
    let Some(goal) = marks.0.goal().filter(|_| !paused.0) else {
        shown.set_if_neq(Visibility::Hidden);
        return;
    };
    shown.set_if_neq(Visibility::Inherited);
    let metres = session.0.here().at.distance(goal);
    let ground = session.0.world().top_support(goal).height();
    let high = lerp(LOW, HIGH, (metres / FAR).min(1.0));
    let (eyes, lens) = *camera;
    let Projection::Perspective(lens) = lens else {
        return;
    };
    let wide = window.width() / window.height().max(1.0);
    let tall = (lens.fov / 2.0).tan();
    let seen = eyes.rotation.inverse() * (to_world(goal, ground + high) - eyes.translation);
    let place = on_the_glass(seen, Vec2::new(tall * wide, tall));
    node.left = percent((place.x * 0.5 + 0.5) * 100.0);
    node.top = percent((0.5 - place.y * 0.5) * 100.0);
    let words = text::metres(metres);
    if far.0 != words {
        far.0 = words;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sign_is_where_the_place_is_or_on_the_border_towards_it() {
        let half = Vec2::new(1.0, 0.6);
        let glass = |x: f32, y: f32, z: f32| on_the_glass(Vec3::new(x, y, z), half);
        assert_eq!(glass(0.0, 0.0, -50.0), Vec2::ZERO);
        assert!((glass(5.0, 0.0, -10.0) - Vec2::new(0.5, 0.0)).length() < 1e-6);
        // Too far to the right, and still at the same height of the glass.
        let right = glass(90.0, 0.0, -10.0);
        assert!((right.x - INSIDE).abs() < 1e-6 && right.y == 0.0);
        assert!(glass(-3.0, 4.0, 20.0).x < 0.0 && glass(3.0, 4.0, 20.0).x > 0.0);
        for turn in 0..64 {
            let angle = turn as f32 * 0.1;
            let place = glass(angle.sin() * 40.0, 6.0, angle.cos() * 40.0);
            assert!(place.abs().max_element() <= INSIDE + 1e-5, "{place}");
        }
    }
}
