//! The shape of a thing, as far as the rules need it: a few points around it
//! for who works out its falls, and its outline on the plan for who walks.

use glam::{Vec2, Vec3};

use crate::math::to_plan;

/// Pieces taller than this are made of more than one lump, one on the other:
/// a lamp with an arm is not as wide at its foot as it is up there.
const LUMP: f32 = 1.4;
/// Lumps of a piece, at most.
const LUMPS: usize = 4;
/// Nothing is thinner than this, or it would not be a shape.
const THINNEST: f32 = 0.04;
/// Inside the shape by this much: things that stand one against the other do
/// not push each other.
const WITHIN: f32 = 0.012;

/// Some points that wrap a lump of a thing.
pub type Lump = Vec<Vec3>;

/// The lumps of some triangles, cut across where they are tall. What is under
/// the ground (the foot of what is fixed) is left out.
pub fn lumps(corners: &[Vec3], triangles: &[[u32; 3]]) -> Vec<Lump> {
    let high = corners.iter().map(|one| one.y).fold(f32::MIN, f32::max);
    let low = corners
        .iter()
        .map(|one| one.y)
        .fold(f32::MAX, f32::min)
        .max(0.0);
    if high <= low {
        return Vec::new();
    }
    let count = (((high - low) / LUMP).ceil() as usize).clamp(1, LUMPS);
    let tall = (high - low) / count as f32;
    (0..count)
        .filter_map(|at| {
            let from = low + tall * at as f32;
            lump(corners, triangles, from, from + tall)
        })
        .collect()
}

/// What of some triangles is between two heights, wrapped in a few points.
fn lump(corners: &[Vec3], triangles: &[[u32; 3]], from: f32, to: f32) -> Option<Lump> {
    let mut points: Vec<Vec3> = Vec::new();
    for triangle in triangles {
        let [a, b, c] = triangle.map(|at| corners.get(at as usize).copied().unwrap_or_default());
        for (one, other) in [(a, b), (b, c), (c, a)] {
            if (from..=to).contains(&one.y) {
                points.push(one);
            }
            for level in [from, to] {
                if (one.y < level) != (other.y < level) {
                    let part = (level - one.y) / (other.y - one.y);
                    points.push(one.lerp(other, part).with_y(level));
                }
            }
        }
    }
    let low = points.iter().copied().reduce(Vec3::min)?;
    let high = points.iter().copied().reduce(Vec3::max)?;
    let middle = (low + high) / 2.0;
    let mut kept: Vec<Vec3> = Vec::new();
    for way in ways() {
        let mut best: Option<(f32, Vec3)> = None;
        for point in &points {
            let far = point.dot(way);
            if best.is_none_or(|(most, _)| far > most) {
                best = Some((far, *point));
            }
        }
        if let Some((_, point)) = best
            && !kept.iter().any(|one| one.distance_squared(point) < 1e-6)
        {
            kept.push(point);
        }
    }
    // A sheet has no inside: it is given a little.
    let size = high - low;
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        if size.dot(axis) < THINNEST {
            let off = axis * (THINNEST / 2.0);
            kept = kept
                .iter()
                .flat_map(|one| [*one - off, *one + off])
                .collect();
        }
    }
    let shrinks = (Vec3::splat(WITHIN) / size.max(Vec3::splat(0.2))).max_element();
    let wrapped = kept
        .into_iter()
        .map(|one| middle + (one - middle) * (1.0 - shrinks));
    Some(wrapped.collect())
}

/// The ways one looks for the outermost points: all those of a cube of five
/// points a side, each once.
fn ways() -> impl Iterator<Item = Vec3> {
    let side = -2_i32..=2;
    side.clone()
        .flat_map(move |x| {
            let side = side.clone();
            (-2_i32..=2).flat_map(move |y| side.clone().map(move |z| [x, y, z]))
        })
        .filter(|way| way.iter().any(|part| part.abs() == 2))
        .map(|[x, y, z]| Vec3::new(x as f32, y as f32, z as f32).normalize_or(Vec3::Y))
}

/// The outline of something on the plan, counter-clockwise, and between which
/// heights above the sea it is.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Outline {
    ring: Vec<Vec2>,
    /// Where it begins.
    pub low: f32,
    /// Where it ends.
    pub high: f32,
    /// Where on the plan it is lowest.
    pub foot: Vec2,
}

impl Outline {
    /// Around some points of the world; `None` when they have no extent.
    pub fn around(points: impl IntoIterator<Item = Vec3>) -> Option<Self> {
        let (mut low, mut high, mut foot) = (f32::MAX, f32::MIN, Vec2::ZERO);
        let mut plan: Vec<Vec2> = points
            .into_iter()
            .map(|point| {
                if point.y < low {
                    (low, foot) = (point.y, to_plan(point));
                }
                high = high.max(point.y);
                to_plan(point)
            })
            .collect();
        plan.sort_by(|one, other| one.x.total_cmp(&other.x).then(one.y.total_cmp(&other.y)));
        plan.dedup();
        let ring = wrapped(&plan);
        (ring.len() >= 3).then_some(Self {
            ring,
            low,
            high,
            foot,
        })
    }

    /// The corners, counter-clockwise.
    pub fn ring(&self) -> &[Vec2] {
        &self.ring
    }

    /// The sides, each from a corner to the next with its way out.
    fn sides(&self) -> impl Iterator<Item = (Vec2, Vec2, Vec2)> + '_ {
        (0..self.ring.len()).map(|at| {
            let (a, b) = (self.ring[at], self.ring[(at + 1) % self.ring.len()]);
            let along = (b - a).normalize_or_zero();
            (a, b, Vec2::new(along.y, -along.x))
        })
    }

    /// How deep a point is inside it, and by which way one gets out first;
    /// negative outside.
    pub fn depth(&self, at: Vec2) -> (f32, Vec2) {
        self.sides()
            .map(|(a, _, out)| (-(at - a).dot(out), out))
            .min_by(|one, other| one.0.total_cmp(&other.0))
            .unwrap_or((f32::MIN, Vec2::X))
    }

    /// Where a round thing goes to be free of it; `None` if it already is.
    pub fn free_of(&self, at: Vec2, radius: f32) -> Option<Vec2> {
        let (depth, out) = self.depth(at);
        if depth >= 0.0 {
            return Some(at + out * (depth + radius));
        }
        if depth < -radius {
            return None;
        }
        let nearest = self
            .sides()
            .map(|(a, b, _)| crate::math::closest_on_segment(at, a, b))
            .min_by(|one, other| {
                one.distance_squared(at)
                    .total_cmp(&other.distance_squared(at))
            })?;
        let gap = at - nearest;
        let far = gap.length();
        (far < radius).then(|| at + gap * ((radius - far) / far.max(1e-5)))
    }
}

/// The corners that wrap some points already in order, counter-clockwise.
fn wrapped(points: &[Vec2]) -> Vec<Vec2> {
    let mut ring: Vec<Vec2> = Vec::with_capacity(points.len());
    let mut turn = |points: &mut dyn Iterator<Item = &Vec2>| {
        let first = ring.len();
        for point in points {
            while ring.len() >= first + 2 {
                let (a, b) = (ring[ring.len() - 2], ring[ring.len() - 1]);
                if (b - a).perp_dot(*point - b) > 1e-9 {
                    break;
                }
                ring.pop();
            }
            ring.push(*point);
        }
        ring.pop();
    };
    turn(&mut points.iter());
    turn(&mut points.iter().rev());
    ring
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box as twelve triangles.
    fn boxed(low: Vec3, high: Vec3) -> (Vec<Vec3>, Vec<[u32; 3]>) {
        let corner = |at: u32| {
            Vec3::new(
                if at & 1 == 0 { low.x } else { high.x },
                if at & 2 == 0 { low.y } else { high.y },
                if at & 4 == 0 { low.z } else { high.z },
            )
        };
        let faces = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        let triangles = faces
            .iter()
            .flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]]);
        ((0..8).map(corner).collect(), triangles.collect())
    }

    #[test]
    fn a_tall_thing_is_cut_in_lumps_and_has_no_foot_under_the_ground() {
        let (corners, triangles) = boxed(Vec3::new(-0.1, -0.3, -0.1), Vec3::new(0.1, 4.0, 0.1));
        let found = lumps(&corners, &triangles);
        assert_eq!(found.len(), 3);
        for (at, lump) in found.iter().enumerate() {
            let low = lump.iter().map(|one| one.y).fold(f32::MAX, f32::min);
            assert!((low - 4.0 / 3.0 * at as f32).abs() < 0.1, "{low}");
            assert!(lump.len() >= 8 && lump.iter().all(|one| one.x.abs() <= 0.1));
        }
        // A sheet has some thickness all the same.
        let sheet = [Vec3::ZERO, Vec3::X, Vec3::new(1.0, 1.0, 0.0), Vec3::Y];
        let found = lumps(&sheet, &[[0, 1, 2], [0, 2, 3]]);
        assert!(found[0].iter().any(|one| one.z > 0.01));
        assert_eq!(lumps(&[], &[]).len(), 0);
    }

    #[test]
    fn one_gets_out_of_an_outline_by_the_shortest_way() {
        let (corners, _) = boxed(Vec3::new(-1.0, 0.0, -2.0), Vec3::new(1.0, 0.7, 2.0));
        let outline = Outline::around(corners).expect("an outline");
        assert_eq!(
            (outline.ring().len(), outline.low, outline.high),
            (4, 0.0, 0.7)
        );
        let free = |x: f32, y: f32| outline.free_of(Vec2::new(x, y), 0.3);
        assert_eq!(free(0.8, 0.0), Some(Vec2::new(1.3, 0.0)));
        assert!(free(1.2, 0.5).expect("out").distance(Vec2::new(1.3, 0.5)) < 1e-5);
        assert_eq!(free(1.4, 0.0), None);
        // Off a corner, round it.
        let corner = free(1.1, 2.1).expect("out");
        assert!((corner.distance(Vec2::new(1.0, 2.0)) - 0.3).abs() < 1e-5);
        assert!(outline.depth(Vec2::new(0.0, 1.5)).0 > 0.4);
        assert!(Outline::around([Vec3::ZERO, Vec3::X]).is_none());
    }
}
