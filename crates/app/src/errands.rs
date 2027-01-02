//! In which order a city is prepared: what is near who plays comes first,
//! so that one plays before the rest is there.
//!
//! The pieces of the city go in [`Batch`]es, by where they are. Whoever
//! works asks [`Errands`] what to do next, saying where the eyes are now;
//! whoever draws asks the batches whether what is around is there.

use std::collections::BTreeMap;

use game_domain::math::to_plan;
use glam::{Vec2, Vec3};

use crate::scenery::{Scenery, Surface};

/// Side of the squares whose pieces go together, in metres.
const SQUARE: f32 = 160.0;

/// Pieces and trees that are prepared, and appear, together.
#[derive(Debug, Clone, PartialEq)]
pub struct Batch {
    /// Places in [`Scenery::pieces`].
    pub pieces: Vec<usize>,
    /// Places in [`Scenery::trees`].
    pub trees: Vec<usize>,
    /// Places in [`Scenery::things`].
    pub things: Vec<usize>,
    /// The pictures one needs to see them.
    pub pictures: Vec<usize>,
    low: Vec2,
    high: Vec2,
}

impl Batch {
    fn nothing() -> Self {
        Self {
            pieces: Vec::new(),
            trees: Vec::new(),
            things: Vec::new(),
            pictures: Vec::new(),
            low: Vec2::MAX,
            high: Vec2::MIN,
        }
    }

    /// It needs the pictures of a surface.
    fn note(&mut self, surface: Option<&Surface>) {
        let pictures = surface.map(|one| [one.colour, one.relief, one.occlusion_roughness]);
        for picture in pictures.into_iter().flatten().flatten() {
            if !self.pictures.contains(&picture) {
                self.pictures.push(picture);
            }
        }
    }

    /// How far its nearest part is from a point of the plan, in metres.
    pub fn distance(&self, from: Vec2) -> f32 {
        from.clamp(self.low, self.high).distance(from)
    }
}

/// Divides a city. Every piece, tree and thing is in one batch and only one.
pub fn batches(scenery: &Scenery) -> Vec<Batch> {
    let mut squares = Squares(BTreeMap::new());
    for (index, piece) in scenery.pieces.iter().enumerate() {
        let corners = piece.mesh.positions.iter();
        let (low, high) = corners.fold((Vec2::MAX, Vec2::MIN), |(low, high), corner| {
            let at = to_plan(Vec3::from(*corner));
            (low.min(at), high.max(at))
        });
        if low.x > high.x {
            continue;
        }
        let batch = squares.of(low, high);
        batch.pieces.push(index);
        batch.note(scenery.surfaces.get(piece.surface));
    }
    for (index, tree) in scenery.trees.iter().enumerate() {
        let at = to_plan(tree.at);
        let batch = squares.of(at, at);
        batch.trees.push(index);
        batch.note(
            scenery
                .leaves
                .and_then(|leaves| scenery.surfaces.get(leaves)),
        );
    }
    for (index, thing) in scenery.things.iter().enumerate() {
        let at = to_plan(thing.at);
        let batch = squares.of(at, at);
        batch.things.push(index);
        let shape = scenery.shapes.get(thing.shape);
        for piece in shape
            .into_iter()
            .flat_map(|one| one.pieces.iter().flatten())
        {
            batch.note(scenery.surfaces.get(piece.surface));
        }
    }
    squares.0.into_values().collect()
}

/// The batches, by whether they are wide and by their square.
struct Squares(BTreeMap<(bool, i32, i32), Batch>);

impl Squares {
    /// The batch for something between two corners. What is as wide as more
    /// squares, the lawn up to the horizon or a long road, is near to more
    /// than one: it does not go with what is small.
    fn of(&mut self, low: Vec2, high: Vec2) -> &mut Batch {
        let wide = (high - low).max_element() > SQUARE * 1.5;
        let square = ((low + high) / 2.0 / SQUARE).floor();
        let place = (wide, square.x as i32, square.y as i32);
        let batch = self.0.entry(place).or_insert_with(Batch::nothing);
        batch.low = batch.low.min(low);
        batch.high = batch.high.max(high);
        batch
    }
}

/// Something to prepare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Errand {
    /// A picture, by its place in the gallery.
    Picture(usize),
    /// A batch, by its place among the batches.
    Batch(usize),
}

/// What is still to be prepared.
#[derive(Debug)]
pub struct Errands {
    /// Batches nobody has taken yet.
    batches: Vec<usize>,
    /// Pictures nobody has taken yet.
    pictures: Vec<bool>,
}

impl Errands {
    /// Everything: some batches, and some pictures.
    pub fn new(batches: usize, pictures: usize) -> Self {
        Self {
            batches: (0..batches).collect(),
            pictures: vec![true; pictures],
        }
    }

    /// The next thing to do for who is somewhere: the nearest batch, if it is
    /// within some metres, after the pictures without which it is not seen.
    /// Each thing is given once.
    pub fn next(&mut self, all: &[Batch], from: Vec2, within: f32) -> Option<Errand> {
        let far = |batch: usize| {
            all.get(batch)
                .map_or(f32::MAX, |batch| batch.distance(from))
        };
        let nearest = self
            .batches
            .iter()
            .enumerate()
            .min_by(|(_, one), (_, other)| far(**one).total_cmp(&far(**other)));
        if nearest.is_some_and(|(_, batch)| far(*batch) > within) {
            return None;
        }
        let Some((place, batch)) = nearest.map(|(place, batch)| (place, *batch)) else {
            // What only the rooms or nobody uses.
            let picture = self.pictures.iter().position(|waits| *waits)?;
            self.pictures[picture] = false;
            return Some(Errand::Picture(picture));
        };
        let needed = all.get(batch).map_or(&[][..], |batch| &batch.pictures);
        for picture in needed {
            if let Some(waits @ true) = self.pictures.get_mut(*picture) {
                *waits = false;
                return Some(Errand::Picture(*picture));
            }
        }
        self.batches.swap_remove(place);
        Some(Errand::Batch(batch))
    }
}

/// What has been prepared, and is there to be seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrived {
    batches: Vec<bool>,
    pictures: Vec<bool>,
}

impl Arrived {
    /// Nothing yet, of some batches and some pictures.
    pub fn nothing(batches: usize, pictures: usize) -> Self {
        Self {
            batches: vec![false; batches],
            pictures: vec![false; pictures],
        }
    }

    /// Something has come.
    pub fn note(&mut self, errand: Errand) {
        let (list, index) = match errand {
            Errand::Picture(index) => (&mut self.pictures, index),
            Errand::Batch(index) => (&mut self.batches, index),
        };
        if let Some(there) = list.get_mut(index) {
            *there = true;
        }
    }

    /// Whether everything is there as far as some metres from a point.
    pub fn is_ready(&self, all: &[Batch], from: Vec2, reach: f32) -> bool {
        all.iter().zip(&self.batches).all(|(batch, there)| {
            let picture = |index: &usize| self.pictures.get(*index).is_none_or(|there| *there);
            batch.distance(from) > reach || *there && batch.pictures.iter().all(picture)
        })
    }

    /// Whether nothing is missing.
    pub fn is_whole(&self) -> bool {
        self.batches
            .iter()
            .chain(&self.pictures)
            .all(|there| *there)
    }

    /// Which part of it is there, from 0 to 1.
    pub fn part(&self) -> f32 {
        let all = self.batches.len() + self.pictures.len();
        let there = self.batches.iter().chain(&self.pictures);
        there.filter(|there| **there).count() as f32 / all.max(1) as f32
    }
}

#[cfg(test)]
mod tests {
    use game_domain::matter::Matter;
    use glam::Quat;

    use super::*;
    use crate::scenery::{Cover, Mesh, Piece, Tree};

    fn surface(colour: Option<usize>) -> Surface {
        Surface {
            name: "plaster".to_owned(),
            base: [1.0; 4],
            roughness: 1.0,
            colour,
            relief: None,
            occlusion_roughness: None,
            cover: Cover::Whole,
            cubes: None,
            side: 2.0,
            weave: None,
        }
    }

    /// A row of panes going east, one every eighty metres, with three
    /// surfaces, a tree on each, and a lawn under everything.
    fn row() -> Scenery {
        let pane = |surface: usize, from: f32, to: f32| Piece {
            name: String::new(),
            surface,
            matter: Matter::Plaster,
            mesh: Mesh {
                positions: vec![[from, 0.0, 0.0], [to, 0.0, 0.0], [to, 3.0, 0.0]],
                indices: vec![0, 1, 2],
                ..Mesh::default()
            },
        };
        let mut pieces: Vec<Piece> = (0..40)
            .map(|at| pane(at % 3, at as f32 * 80.0, at as f32 * 80.0 + 9.0))
            .collect();
        pieces.push(pane(3, -9000.0, 9000.0));
        let trees = (0..40).map(|at| Tree {
            crown: 0,
            at: Vec3::new(at as f32 * 80.0, 2.0, 0.0),
            turn: Quat::IDENTITY,
            scale: Vec3::ONE,
        });
        Scenery {
            trees: trees.collect(),
            pieces,
            surfaces: vec![
                surface(Some(0)),
                surface(Some(1)),
                surface(Some(2)),
                surface(Some(3)),
                surface(Some(4)),
            ],
            leaves: Some(4),
            ..Scenery::default()
        }
    }

    #[test]
    fn every_piece_is_in_one_batch() {
        let scenery = row();
        let batches = batches(&scenery);
        assert!(batches.len() > 10, "{}", batches.len());
        let mut pieces: Vec<usize> = batches.iter().flat_map(|one| one.pieces.clone()).collect();
        let mut trees: Vec<usize> = batches.iter().flat_map(|one| one.trees.clone()).collect();
        pieces.sort_unstable();
        trees.sort_unstable();
        assert_eq!(pieces, (0..41).collect::<Vec<_>>());
        assert_eq!(trees, (0..40).collect::<Vec<_>>());
    }

    #[test]
    fn what_is_near_comes_first_and_everything_comes_once() {
        let scenery = row();
        let all = batches(&scenery);
        let (mut errands, mut arrived) =
            (Errands::new(all.len(), 6), Arrived::nothing(all.len(), 6));
        let here = Vec2::new(1600.0, 0.0);
        let (mut given, mut ready_after, mut last) = (Vec::new(), None, 0.0);
        while let Some(errand) = errands.next(&all, here, f32::INFINITY) {
            assert!(!given.contains(&errand), "{errand:?} twice");
            if let Errand::Batch(batch) = errand {
                assert!(all[batch].distance(here) >= last, "from near to far");
                last = all[batch].distance(here);
                for picture in &all[batch].pictures {
                    assert!(given.contains(&Errand::Picture(*picture)));
                }
            }
            given.push(errand);
            assert!(!arrived.is_whole());
            arrived.note(errand);
            if ready_after.is_none() && arrived.is_ready(&all, here, 200.0) {
                ready_after = Some(given.len());
            }
        }
        assert_eq!(given.len(), all.len() + 6);
        assert!(arrived.is_whole() && arrived.part() == 1.0);
        let after = ready_after.expect("ready");
        assert!(after < given.len() / 2, "after {after} of {}", given.len());
    }

    #[test]
    fn who_goes_elsewhere_is_followed() {
        let all = batches(&row());
        let mut errands = Errands::new(all.len(), 0);
        let (west, east) = (Vec2::ZERO, Vec2::new(3100.0, 0.0));
        errands.next(&all, west, 100.0);
        errands.next(&all, west, 100.0);
        assert_eq!(errands.next(&all, Vec2::new(0.0, 5e5), 100.0), None);
        let Some(Errand::Batch(next)) = errands.next(&all, east, 200.0) else {
            panic!("there is more");
        };
        assert!(all[next].distance(east) < 200.0);
    }
}
