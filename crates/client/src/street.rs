//! The things of the street as one sees them: where the game has put them,
//! whole or in pieces.
//!
//! Those in their place are drawn once and never touched again. Only what has
//! moved is followed, between the last two steps, like everything that moves;
//! when it goes back to its place, or the game is over, it is as the map has
//! it. Hedges part where somebody goes through, and stay parted until one is
//! far away.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;
use game_app::domain::math::{closest_on_segment, to_plan};
use game_app::domain::things::manners::Gives;
use game_app::scenery::{self, Scenery};

use crate::city::dress;
use crate::config::{Choices, Hour};
use crate::flow::{Screen, Seen, Session, Step};

/// A mesh of a piece of a thing: see [`Things`](game_app::domain::things::Things).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PieceOf {
    /// Which thing.
    pub thing: u32,
    /// Which of its pieces.
    pub piece: u8,
}

/// A light, or its bulb, that hangs on a thing: with it it leans, falls and
/// goes dark.
#[derive(Component, Debug, Clone, Copy)]
pub struct HangsOn {
    /// Which thing.
    pub thing: u32,
    /// Where it is when nothing has happened.
    pub home: Vec3,
}

/// Every mesh of every piece, to find them.
#[derive(Resource, Debug, Default)]
pub struct Onstage {
    pieces: BTreeMap<PieceOf, Vec<Entity>>,
    /// The things that are not drawn as the map has them.
    moved: BTreeSet<u32>,
}

impl Onstage {
    /// What a mark on a piece hangs from.
    pub fn of(&self, thing: u32, piece: u8) -> Option<Entity> {
        self.pieces.get(&PieceOf { thing, piece })?.first().copied()
    }
}

/// How far from who goes through a hedge its leaves give way: a body, a car.
const PARTS: [f32; 2] = [0.5, 1.25];
/// They are pushed down a little too, and not all by as much.
const BOWS: f32 = 0.4;
/// Shorter ways than this do not count, in metres.
const STRIDE: f32 = 0.35;
/// From this far a hedge has closed again.
const CLOSES_FROM: f32 = 90.0;

/// The hedges: as the map has them, and as they are now.
#[derive(Resource, Debug, Default)]
pub struct Leaves {
    /// By thing and piece; a hedge is a shape of its own.
    whole: BTreeMap<PieceOf, scenery::Mesh>,
    parted: BTreeMap<PieceOf, scenery::Mesh>,
    last: Option<Vec3>,
}

impl Leaves {
    /// Those of a city: what has roots and gives way. They are the only
    /// shapes the game keeps a copy of, a few megabytes.
    pub fn of(scenery: &Scenery) -> Self {
        let mut shown = BTreeMap::<usize, usize>::new();
        for thing in &scenery.things {
            *shown.entry(thing.shape).or_default() += 1;
        }
        let leaves = |shape: &scenery::Shape| {
            shape.pieces.len() == 1
                && shape.pieces[0]
                    .iter()
                    .all(|one| one.matter.lets_shots_through())
        };
        let mut whole = BTreeMap::new();
        for (which, thing) in scenery.things.iter().enumerate() {
            let Some(shape) = scenery.shapes.get(thing.shape) else {
                continue;
            };
            if shown.get(&thing.shape) != Some(&1) || !leaves(shape) || shape.pieces[0].len() != 1 {
                continue;
            }
            let name = PieceOf {
                thing: which as u32,
                piece: 0,
            };
            whole.insert(name, shape.pieces[0][0].mesh.clone());
        }
        Self {
            whole,
            ..Self::default()
        }
    }
}

/// Pushes the corners of a mesh out of a way, as it is seen from the thing.
fn part(mesh: &mut scenery::Mesh, from: Vec2, to: Vec2, wide: f32) -> bool {
    let mut touched = false;
    for corner in &mut mesh.positions {
        let at = Vec2::new(corner[0], corner[2]);
        let gap = at - closest_on_segment(at, from, to);
        let far = gap.length();
        if far >= wide {
            continue;
        }
        let way = (to - from).normalize_or(Vec2::X);
        let out = if far > 0.02 { gap / far } else { way.perp() };
        // The nearest go farthest, and nobody ends where another is.
        let pushed = wide * (0.62 + 0.38 * far / wide) - far;
        corner[0] += out.x * pushed;
        corner[2] += out.y * pushed;
        corner[1] *= 1.0 - BOWS * (1.0 - far / wide);
        touched = true;
    }
    touched
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct StreetPlugin;

impl Plugin for StreetPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Onstage>()
            .add_systems(
                Update,
                (
                    note_who_comes,
                    follow.run_if(resource_exists::<Seen>),
                    tend_bulbs,
                    part_the_leaves
                        .run_if(resource_exists::<Leaves>)
                        .run_if(in_state(Screen::Playing)),
                )
                    .chain()
                    .in_set(Step::View),
            )
            .add_systems(
                OnExit(Screen::Playing),
                close_the_leaves.run_if(resource_exists::<Leaves>),
            );
    }
}

fn note_who_comes(mut stage: ResMut<Onstage>, new: Query<(Entity, &PieceOf), Added<PieceOf>>) {
    for (entity, piece) in &new {
        stage.pieces.entry(*piece).or_default().push(entity);
        // It may come after what it is of has already been moved.
        stage.moved.insert(piece.thing);
    }
}

/// Puts what has moved where it is now, and what has gone home at home.
fn follow(
    seen: Res<Seen>,
    time: Res<Time<Fixed>>,
    session: Option<Res<Session>>,
    town: Option<Res<crate::flow::Town>>,
    mut stage: ResMut<Onstage>,
    mut drawn: Query<(&mut Transform, &mut Visibility), With<PieceOf>>,
) {
    let things = match (&session, &town) {
        (Some(session), _) => session.0.world().things(),
        (None, Some(town)) => town.0.things(),
        (None, None) => return,
    };
    let part = time.overstep_fraction();
    let now: BTreeSet<u32> = seen.moved().collect();
    let all: Vec<u32> = stage.moved.union(&now).copied().collect();
    for which in all {
        let Some((home, model)) = things.thing(which).zip(things.model(which)) else {
            continue;
        };
        for piece in 0..model.pieces().len() {
            let frame = seen
                .thing(which, piece, part)
                .unwrap_or_else(|| Some(home.home()));
            let name = PieceOf {
                thing: which,
                piece: piece as u8,
            };
            for entity in stage.pieces.get(&name).into_iter().flatten() {
                let Ok((mut place, mut visibility)) = drawn.get_mut(*entity) else {
                    continue;
                };
                visibility.set_if_neq(if frame.is_some() {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
                if let Some(frame) = frame {
                    place.set_if_neq(Transform {
                        translation: frame.place,
                        rotation: Quat::from_array(frame.turn.xyzw()),
                        scale: Vec3::ONE,
                    });
                }
            }
        }
    }
    stage.moved = now;
}

/// Bulbs lean with their poles, and those that have fallen are dark.
fn tend_bulbs(
    choices: Res<Choices>,
    session: Option<Res<Session>>,
    mut hung: Query<(&HangsOn, &mut Transform, &mut Visibility, Has<PointLight>)>,
) {
    let things = session.as_ref().map(|session| session.0.world().things());
    for (on, mut place, mut visibility, is_light) in &mut hung {
        let away = things.and_then(|things| things.is_away(on.thing).zip(things.thing(on.thing)));
        let lit = things.is_none_or(|things| things.is_lit(on.thing));
        let at = away
            .filter(|(away, _)| away.bent.is_some())
            .zip(things)
            .and_then(|((_, thing), things)| {
                Some(things.frame(on.thing, 0)?.out(thing.home().back(on.home)))
            });
        place.set_if_neq(place.with_translation(at.unwrap_or(on.home)));
        // How strong a light is, is the work of `night`.
        if !is_light {
            visibility.set_if_neq(if lit && choices.0.hour == Hour::Night {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
}

/// Where who plays goes through a hedge its leaves give way.
fn part_the_leaves(
    session: Res<Session>,
    stage: Res<Onstage>,
    mut leaves: ResMut<Leaves>,
    drawn: Query<&Mesh3d, With<PieceOf>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let game = &session.0;
    let body = game.body();
    let drive = game.drive();
    let here = Vec3::new(body.at().x, body.feet(), -body.at().y);
    let through = drive.map_or(body.is_in_leaves(), |drive| drive.car().is_in_leaves());
    let wide = PARTS[usize::from(drive.is_some())];
    let things = game.world().things();
    let mut changed: Vec<PieceOf> = Vec::new();
    let far = |name: &PieceOf| {
        let home = things.thing(name.thing).map(|thing| thing.home().place);
        home.is_none_or(|home| home.distance(here) > CLOSES_FROM)
    };
    let closed: Vec<PieceOf> = leaves
        .parted
        .keys()
        .filter(|one| far(one))
        .copied()
        .collect();
    for name in closed {
        leaves.parted.remove(&name);
        changed.push(name);
    }
    let last = leaves.last.unwrap_or(here);
    if last.distance(here) > STRIDE || leaves.last.is_none() {
        leaves.last = Some(here);
    }
    if through && last.distance(here) > STRIDE && last.distance(here) < 4.0 {
        let names: Vec<PieceOf> = leaves.whole.keys().copied().collect();
        for name in names {
            let Some((thing, model)) = things.thing(name.thing).zip(things.model(name.thing))
            else {
                continue;
            };
            let home = thing.home();
            let near = to_plan(home.out(model.middle())).distance(body.at()) < model.reach() + 2.0;
            if thing.manner().gives != Gives::Yields || !near {
                continue;
            }
            let Some(whole) = leaves.whole.get(&name) else {
                continue;
            };
            let mut mesh = leaves.parted.get(&name).unwrap_or(whole).clone();
            let (from, to) = (home.back(last), home.back(here));
            let flat = |at: Vec3| Vec2::new(at.x, at.z);
            if part(&mut mesh, flat(from), flat(to), wide) {
                leaves.parted.insert(name, mesh);
                changed.push(name);
            }
        }
    }
    for name in changed {
        show(name, &leaves, &stage, &drawn, &mut meshes);
    }
}

fn show(
    name: PieceOf,
    leaves: &Leaves,
    stage: &Onstage,
    drawn: &Query<&Mesh3d, With<PieceOf>>,
    meshes: &mut Assets<Mesh>,
) {
    let mesh = leaves.parted.get(&name).or_else(|| leaves.whole.get(&name));
    let entity = stage.of(name.thing, name.piece);
    if let (Some(mesh), Some(shown)) = (mesh, entity.and_then(|one| drawn.get(one).ok()))
        && let Err(problem) = meshes.insert(shown.0.id(), dress(mesh.clone()))
    {
        warn!("a hedge has lost its place: {problem}");
    }
}

fn close_the_leaves(
    stage: Res<Onstage>,
    mut leaves: ResMut<Leaves>,
    drawn: Query<&Mesh3d, With<PieceOf>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    leaves.last = None;
    for name in core::mem::take(&mut leaves.parted).into_keys() {
        show(name, &leaves, &stage, &drawn, &mut meshes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_give_way_to_both_sides_and_those_far_do_not_move() {
        let row = |x: f32| [x, 1.0, 0.0];
        let mut hedge = scenery::Mesh {
            positions: (-20..=20).map(|at| row(at as f32 * 0.1)).collect(),
            ..scenery::Mesh::default()
        };
        // Across it, from one side to the other.
        let (from, to) = (Vec2::new(0.0, -1.0), Vec2::new(0.0, 1.0));
        assert!(part(&mut hedge, from, to, 0.5));
        for (at, [x, y, _]) in (-20..=20).zip(&hedge.positions) {
            let before = at as f32 * 0.1;
            if before.abs() >= 0.5 {
                assert_eq!((*x, *y), (before, 1.0));
            } else {
                assert!(x.abs() > 0.3 && *y < 1.0, "{before} is now at {x}");
                assert!(before == 0.0 || x.signum() == before.signum());
            }
        }
        assert!(!part(&mut hedge, from + 9.0, to + 9.0, 0.5));
    }
}
