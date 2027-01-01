//! Flat things of the map that lie at the very same height, one on another:
//! drawn as they are they flicker. What trims is lifted by a hair over what
//! it trims, where the two coincide and nowhere else.
//!
//! It is the geometry that moves and not the depth that is written: the
//! smallest step of the depth of a large triangle near the eyes is worth
//! centimetres, and what is under would come up.

use std::collections::{HashMap, HashSet};

use glam::Vec2;

use crate::scenery::{Mesh, Piece};

/// Closer than this two faces are at the same height, in metres.
const SAME: f32 = 0.0012;
/// How far one is lifted for each rank it has over the other.
const HAIR: f32 = 0.002;
/// Faces that look up this much are floors.
const UP: f32 = 0.95;
/// Side of the cells the faces are filed in, in metres.
const CELL: f32 = 2.0;

/// The cell of a point.
fn cell_of(point: Vec2) -> (i32, i32) {
    let cell = (point / CELL).floor();
    (cell.x as i32, cell.y as i32)
}

/// A face that looks up, seen from above: corners and heights.
#[derive(Debug, Clone, Copy)]
struct Face {
    corners: [Vec2; 3],
    heights: [f32; 3],
    rank: u8,
}

impl Face {
    fn of(mesh: &Mesh, triangle: [u32; 3], rank: u8) -> Option<Self> {
        let [a, b, c] = triangle.map(|corner| corner as usize);
        let normal = mesh.normals.get(a)?;
        if normal[1] < UP {
            return None;
        }
        let corner = |at: usize| mesh.positions.get(at).copied();
        let points = [corner(a)?, corner(b)?, corner(c)?];
        Some(Self {
            corners: points.map(|[x, _, z]| Vec2::new(x, z)),
            heights: points.map(|[_, y, _]| y),
            rank,
        })
    }

    fn cells(&self) -> impl Iterator<Item = (i32, i32)> + use<> {
        let [a, b, c] = self.corners;
        let (west, north) = cell_of(a.min(b).min(c));
        let (east, south) = cell_of(a.max(b).max(c));
        (west..=east).flat_map(move |x| (north..=south).map(move |y| (x, y)))
    }

    /// Points inside, with their heights: near the corners and in the middle.
    fn samples(&self) -> [(Vec2, f32); 4] {
        let [a, b, c] = self.corners;
        let [i, j, k] = self.heights;
        let at = |u: f32, v: f32, w: f32| (a * u + b * v + c * w, i * u + j * v + k * w);
        let third = 1.0 / 3.0;
        [
            at(third, third, third),
            at(0.8, 0.1, 0.1),
            at(0.1, 0.8, 0.1),
            at(0.1, 0.1, 0.8),
        ]
    }

    /// Its height over a point, if the point is in it.
    fn height_at(&self, point: Vec2) -> Option<f32> {
        let [a, b, c] = self.corners;
        let whole = (b - a).perp_dot(c - a);
        if whole.abs() < 1e-9 {
            return None;
        }
        let v = (point - a).perp_dot(c - a) / whole;
        let w = (b - a).perp_dot(point - a) / whole;
        let [i, j, k] = self.heights;
        (v >= 0.0 && w >= 0.0 && v + w <= 1.0).then_some(i + (j - i) * v + (k - i) * w)
    }
}

/// Who is seen when two flat things of the map lie at the very same height:
/// what trims goes over what it trims (see the [module docs](self)).
pub fn rank(name: &str) -> u8 {
    match name {
        "marble" | "stone" | "limestone" | "sandstone" | "granite" | "kerb" | "paint" => 3,
        "grating" | "metal" | "porphyry" | "porphyry_pointed" => 2,
        "plaster" | "brick" | "pale_brick" | "old_brick" | "worn_brick" | "ashlar" | "corten" => 1,
        _ => 0,
    }
}

/// Lifts what trims where it coincides with what it trims; `rank` says which
/// goes over which, 0 for the ground. Gives how many faces were lifted.
pub fn part(pieces: &mut [Piece], rank: impl Fn(&Piece) -> Option<u8>) -> usize {
    let faces = |piece: &Piece, rank: u8| -> Vec<(usize, Face)> {
        let (triangles, _) = piece.mesh.indices.as_chunks::<3>();
        let up = triangles.iter().enumerate();
        up.filter_map(|(at, triangle)| Some((at, Face::of(&piece.mesh, *triangle, rank)?)))
            .collect()
    };
    let ranks: Vec<Option<u8>> = pieces.iter().map(rank).collect();
    let mut watched: HashSet<(i32, i32)> = HashSet::new();
    for (piece, rank) in pieces.iter().zip(&ranks) {
        if let Some(rank @ 1..) = rank {
            watched.extend(
                faces(piece, *rank)
                    .iter()
                    .flat_map(|(_, face)| face.cells()),
            );
        }
    }
    let mut filed: HashMap<(i32, i32), Vec<Face>> = HashMap::new();
    for (piece, rank) in pieces.iter().zip(&ranks) {
        let Some(rank) = *rank else { continue };
        for (_, face) in faces(piece, rank) {
            for cell in face.cells().filter(|cell| watched.contains(cell)) {
                filed.entry(cell).or_default().push(face);
            }
        }
    }
    let mut lifted = 0;
    for (piece, rank) in pieces.iter_mut().zip(&ranks) {
        let Some(rank @ 1..) = *rank else { continue };
        for (at, face) in faces(piece, rank) {
            let under = face.samples().into_iter().filter_map(|(point, height)| {
                let near = filed.get(&cell_of(point))?;
                near.iter()
                    .filter(|other| other.rank < rank)
                    .filter(|other| {
                        let there = other.height_at(point);
                        there.is_some_and(|there| (there - height).abs() < SAME)
                    })
                    .map(|other| rank - other.rank)
                    .max()
            });
            if let Some(over) = under.max() {
                lift(&mut piece.mesh, at, f32::from(over) * HAIR);
                lifted += 1;
            }
        }
    }
    lifted
}

/// Lifts a triangle alone: its neighbours keep the corners they shared.
fn lift(mesh: &mut Mesh, triangle: usize, by: f32) {
    for at in triangle * 3..triangle * 3 + 3 {
        let corner = mesh.indices[at] as usize;
        let [x, y, z] = mesh.positions[corner];
        mesh.indices[at] = mesh.positions.len() as u32;
        mesh.positions.push([x, y + by, z]);
        mesh.normals.push(mesh.normals[corner]);
        mesh.uvs.push(mesh.uvs[corner]);
        if let Some(tint) = mesh.tints.get(corner).copied() {
            mesh.tints.push(tint);
        }
    }
}

#[cfg(test)]
mod tests {
    use game_domain::matter::Matter;

    use super::*;

    /// A square floor of some metres.
    fn floor(surface: usize, from: f32, side: f32, height: f32) -> Piece {
        let to = from + side;
        Piece {
            name: String::new(),
            surface,
            matter: Matter::Stone,
            mesh: Mesh {
                positions: vec![
                    [from, height, to],
                    [to, height, to],
                    [to, height, from],
                    [from, height, from],
                ],
                normals: vec![[0.0, 1.0, 0.0]; 4],
                uvs: vec![[0.0; 2]; 4],
                indices: vec![0, 1, 2, 0, 2, 3],
                ..Mesh::default()
            },
        }
    }

    /// The height of what is drawn of a piece, if it is all at one.
    fn level(piece: &Piece) -> Option<f32> {
        let mut heights = piece.mesh.indices.iter();
        let height = |at: &u32| piece.mesh.positions[*at as usize][1];
        let first = height(heights.next()?);
        heights.all(|at| height(at) == first).then_some(first)
    }

    #[test]
    fn the_trim_goes_a_hair_over_what_it_coincides_with() {
        let rank = |piece: &Piece| Some(piece.surface as u8);
        let mut pieces = vec![floor(0, 0.0, 20.0, 5.0), floor(3, 4.0, 2.0, 5.0)];
        assert_eq!(part(&mut pieces, rank), 2);
        assert_eq!(level(&pieces[0]), Some(5.0));
        assert_eq!(level(&pieces[1]), Some(5.006));
    }

    #[test]
    fn what_is_under_stays_under() {
        let rank = |piece: &Piece| Some(piece.surface as u8);
        for height in [4.95, 4.99, 5.01, 5.08] {
            let mut pieces = vec![floor(0, 0.0, 20.0, 5.0), floor(3, 4.0, 2.0, height)];
            assert_eq!(part(&mut pieces, rank), 0, "{height}");
            assert_eq!(level(&pieces[1]), Some(height));
        }
        // Beside it, or something nobody ranks: nothing to do.
        let mut beside = vec![floor(0, 0.0, 3.0, 5.0), floor(3, 4.0, 2.0, 5.0)];
        assert_eq!(part(&mut beside, rank), 0);
        let mut film = vec![floor(0, 0.0, 20.0, 5.0), floor(3, 4.0, 2.0, 5.0)];
        assert_eq!(part(&mut film, |_| None), 0);
    }
}
