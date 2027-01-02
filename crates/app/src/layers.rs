//! Flat things of the map that lie at the very same height, one on another:
//! drawn as they are they flicker. What trims is lifted by a hair over what
//! it trims, where the two coincide and nowhere else.
//!
//! It is the geometry that moves and not the depth that is written: the
//! smallest step of the depth of a large triangle near the eyes is worth
//! centimetres, and what is under would come up.

use glam::Vec2;

use crate::parallel;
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

    /// The cells it touches, from the first to the last.
    fn cells(&self) -> Cells {
        let [a, b, c] = self.corners;
        Cells {
            first: cell_of(a.min(b).min(c)),
            last: cell_of(a.max(b).max(c)),
        }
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

/// A rectangle of cells, both ends included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cells {
    first: (i32, i32),
    last: (i32, i32),
}

impl Cells {
    fn with(self, other: Self) -> Self {
        Self {
            first: (
                self.first.0.min(other.first.0),
                self.first.1.min(other.first.1),
            ),
            last: (self.last.0.max(other.last.0), self.last.1.max(other.last.1)),
        }
    }

    /// What of it is in another too.
    fn within(self, other: Self) -> Self {
        Self {
            first: (
                self.first.0.max(other.first.0),
                self.first.1.max(other.first.1),
            ),
            last: (self.last.0.min(other.last.0), self.last.1.min(other.last.1)),
        }
    }

    fn is_empty(self) -> bool {
        self.first.0 > self.last.0 || self.first.1 > self.last.1
    }

    fn wide(self) -> usize {
        (self.last.0 - self.first.0 + 1) as usize
    }

    fn count(self) -> usize {
        self.wide() * (self.last.1 - self.first.1 + 1) as usize
    }

    /// The place of a cell in a list of them all.
    fn index(self, cell: (i32, i32)) -> Option<usize> {
        let alone = Self {
            first: cell,
            last: cell,
        };
        (!alone.within(self).is_empty()).then(|| {
            (cell.1 - self.first.1) as usize * self.wide() + (cell.0 - self.first.0) as usize
        })
    }

    fn each(self) -> impl Iterator<Item = (i32, i32)> {
        let (columns, rows) = (self.first.0..=self.last.0, self.first.1..=self.last.1);
        columns.flat_map(move |x| rows.clone().map(move |y| (x, y)))
    }
}

/// The faces of a piece to be lifted, and by how much.
pub type Lifts = Vec<(u32, f32)>;

/// What lies on what, in a city: asked for some pieces at a time, it says of
/// each the same as if it had been asked for all.
#[derive(Debug)]
pub struct Layers<'a> {
    pieces: &'a [Piece],
    /// Of each piece which one goes over which, 0 for the ground, and where
    /// it is; `None` for those that lie on nothing.
    ranks: Vec<Option<(u8, Cells)>>,
}

impl<'a> Layers<'a> {
    /// `rank` says what goes over what.
    pub fn new(pieces: &'a [Piece], rank: impl Fn(&Piece) -> Option<u8> + Sync) -> Self {
        let place = |piece: &Piece| {
            let corners = piece.mesh.positions.iter();
            let (low, high) = corners.fold((Vec2::MAX, Vec2::MIN), |(low, high), [x, _, z]| {
                let at = Vec2::new(*x, *z);
                (low.min(at), high.max(at))
            });
            Cells {
                first: cell_of(low),
                last: cell_of(high),
            }
        };
        let ranks = parallel::each(pieces, |piece| {
            let empty = piece.mesh.positions.is_empty();
            rank(piece)
                .filter(|_| !empty)
                .map(|rank| (rank, place(piece)))
        });
        Self { pieces, ranks }
    }

    fn faces(&self, piece: usize, rank: u8) -> impl Iterator<Item = (u32, Face)> + '_ {
        let mesh = &self.pieces[piece].mesh;
        let (triangles, _) = mesh.indices.as_chunks::<3>();
        let all = triangles.iter().enumerate();
        all.filter_map(move |(at, triangle)| Some((at as u32, Face::of(mesh, *triangle, rank)?)))
    }

    /// What of some pieces is to be lifted, in their order.
    pub fn lifts(&self, of: &[usize]) -> Vec<Lifts> {
        let over = |piece: &usize| match self.ranks.get(*piece).copied().flatten() {
            Some((rank @ 1.., cells)) => Some((rank, cells)),
            _ => None,
        };
        let mut lifts = vec![Lifts::new(); of.len()];
        let window = of.iter().filter_map(over).map(|(_, cells)| cells);
        let Some(window) = window.reduce(Cells::with) else {
            return lifts;
        };
        // Only where something may lie on something it is worth looking.
        let mut watched = vec![false; window.count()];
        for piece in of {
            let Some((rank, _)) = over(piece) else {
                continue;
            };
            for (_, face) in self.faces(*piece, rank) {
                for cell in face.cells().each() {
                    if let Some(at) = window.index(cell) {
                        watched[at] = true;
                    }
                }
            }
        }
        // Of each cell the last face filed there; of each one the one before.
        let mut heads = vec![u32::MAX; watched.len()];
        let (mut filed, mut links): (Vec<Face>, Vec<(u32, u32)>) = Default::default();
        for (piece, known) in self.ranks.iter().enumerate() {
            let Some((rank, cells)) = *known else {
                continue;
            };
            if cells.within(window).is_empty() {
                continue;
            }
            for (_, face) in self.faces(piece, rank) {
                let name = filed.len() as u32;
                let mut kept = false;
                let cells = face.cells().within(window);
                for cell in cells.each() {
                    let Some(at) = window.index(cell).filter(|at| watched[*at]) else {
                        continue;
                    };
                    links.push((name, heads[at]));
                    heads[at] = links.len() as u32 - 1;
                    kept = true;
                }
                if kept {
                    filed.push(face);
                }
            }
        }
        for (piece, lifts) in of.iter().zip(&mut lifts) {
            let Some((rank, _)) = over(piece) else {
                continue;
            };
            for (at, face) in self.faces(*piece, rank) {
                let under = face.samples().into_iter().filter_map(|(point, height)| {
                    let mut next = heads[window.index(cell_of(point))?];
                    let mut over = None;
                    while let Some(&(name, before)) = links.get(next as usize) {
                        let other = &filed[name as usize];
                        let lies = other.rank < rank
                            && other
                                .height_at(point)
                                .is_some_and(|there| (there - height).abs() < SAME);
                        if lies {
                            over = over.max(Some(rank - other.rank));
                        }
                        next = before;
                    }
                    over
                });
                if let Some(over) = under.max() {
                    lifts.push((at, f32::from(over) * HAIR));
                }
            }
        }
        lifts
    }
}

/// Lifts some faces of a mesh, each alone.
pub fn raise(mesh: &mut Mesh, lifts: &[(u32, f32)]) {
    for (triangle, by) in lifts {
        lift(mesh, *triangle as usize, *by);
    }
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
    use game_domain::rng::DetRng;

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

    fn part(pieces: &mut [Piece], rank: impl Fn(&Piece) -> Option<u8> + Sync) -> usize {
        let all: Vec<usize> = (0..pieces.len()).collect();
        let lifts = Layers::new(pieces, rank).lifts(&all);
        for (piece, lifts) in pieces.iter_mut().zip(&lifts) {
            raise(&mut piece.mesh, lifts);
        }
        lifts.iter().map(Vec::len).sum()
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

    #[test]
    fn asked_for_a_few_at_a_time_it_says_the_same() {
        let mut rng = DetRng::new(7);
        // Floors large and small, one on another at a few heights.
        let pieces: Vec<Piece> = (0..120)
            .map(|at| {
                let (from, side) = (rng.between(-90.0, 90.0), rng.between(0.5, 30.0));
                floor(at % 4, from, side, (rng.between(0.0, 2.99) as i32) as f32)
            })
            .collect();
        let rank = |piece: &Piece| Some(piece.surface as u8);
        let layers = Layers::new(&pieces, rank);
        let all: Vec<usize> = (0..pieces.len()).collect();
        let whole = layers.lifts(&all);
        assert!(whole.iter().filter(|lifts| !lifts.is_empty()).count() > 20);
        for many in [1, 7, 50] {
            let little: Vec<Lifts> = all
                .chunks(many)
                .flat_map(|some| layers.lifts(some))
                .collect();
            assert!(little == whole, "{many} at a time");
        }
    }
}
