//! How many whole repetitions of a picture come before each stretch of a
//! surface.
//!
//! The package keeps the texture coordinates small: every stretch of
//! triangles that share corners is moved back by whole repetitions until it
//! is near zero, and the picture looks the same. But who wants every brick to
//! be another must count them, and the count must go on from a stretch to the
//! next: a street is cut in hundreds of stretches, a wall in dozens. Here the
//! count is put back. Stretches that touch and show the picture in the same
//! place are one; where they begin is told by where they lie in the city, so
//! that two zones that know nothing of each other agree, and the same city is
//! always counted in the same way.

use glam::{DVec2, DVec3, IVec2, Vec2};

use crate::scenery::Mesh;

/// Two corners in the same place show the same point of the picture if they
/// are this near, in repetitions.
const SAME: f32 = 0.004;
/// The count begins again after this many: larger numbers lose the grain of
/// the picture.
const AGAIN: i32 = 256;
/// How many corners in one place are compared with the next.
const NEIGHBOURS: usize = 12;
/// What looks up more than this is a ground: its picture is laid on the map
/// from above, whatever its slope.
const GROUND: f64 = 0.7;

/// Who is one with whom, and how many repetitions apart.
#[derive(Debug)]
struct Kin {
    parent: Vec<u32>,
    /// What is to be added to the count of the parent to have one's own.
    apart: Vec<IVec2>,
}

impl Kin {
    fn new(count: usize) -> Self {
        Self {
            parent: (0..count as u32).collect(),
            apart: vec![IVec2::ZERO; count],
        }
    }

    /// The first of one's own, and how much one's count is more than its.
    fn first(&mut self, one: u32) -> (u32, IVec2) {
        let (mut root, mut whole) = (one, IVec2::ZERO);
        while self.parent[root as usize] != root {
            whole += self.apart[root as usize];
            root = self.parent[root as usize];
        }
        let (mut at, mut left) = (one, whole);
        while self.parent[at as usize] != root {
            let (next, step) = (self.parent[at as usize], self.apart[at as usize]);
            (self.parent[at as usize], self.apart[at as usize]) = (root, left);
            left -= step;
            at = next;
        }
        (root, whole)
    }

    /// Makes two one: the count of `other` is that of `one` plus `step`.
    fn join(&mut self, one: u32, other: u32, step: IVec2) {
        let ((first, to_first), (second, to_second)) = (self.first(one), self.first(other));
        if first != second {
            self.parent[second as usize] = first;
            self.apart[second as usize] = to_first + step - to_second;
        }
    }
}

/// Puts back the count of a mesh.
pub fn count(mesh: &mut Mesh) {
    let corners = mesh.positions.len();
    if mesh.uvs.len() != corners || corners == 0 {
        return;
    }
    let (triangles, _) = mesh.indices.as_chunks::<3>();
    let triangles: Vec<[usize; 3]> = triangles
        .iter()
        .map(|triangle| triangle.map(|corner| corner as usize))
        .filter(|triangle| triangle.iter().all(|corner| *corner < corners))
        .collect();
    let mut kin = Kin::new(corners);
    for [a, b, c] in &triangles {
        kin.join(*a as u32, *b as u32, IVec2::ZERO);
        kin.join(*a as u32, *c as u32, IVec2::ZERO);
    }
    touch(mesh, &mut kin);

    // The largest triangle of each tells best how the picture lies.
    let mut largest: Vec<(f64, IVec2)> = vec![(0.0, IVec2::ZERO); corners];
    for triangle in &triangles {
        let place = triangle.map(|corner| DVec3::from(mesh.positions[corner].map(f64::from)));
        let size = (place[1] - place[0]).cross(place[2] - place[0]).length();
        let (first, apart) = kin.first(triangle[0] as u32);
        let known = &mut largest[first as usize];
        if size > known.0 {
            let shown = triangle.map(|corner| {
                let uv = Vec2::from(mesh.uvs[corner]) + apart.as_vec2();
                uv.as_dvec2()
            });
            if let Some(before) = before(place, shown) {
                *known = (size, before);
            }
        }
    }
    for (corner, uv) in mesh.uvs.iter_mut().enumerate() {
        let (first, apart) = kin.first(corner as u32);
        let whole = (largest[first as usize].1 + apart).as_vec2();
        *uv = [uv[0] + whole.x, uv[1] + whole.y];
    }
}

/// Finds the corners that lie in the same place and show the same point.
fn touch(mesh: &Mesh, kin: &mut Kin) {
    let key = |place: &[f32; 3]| {
        // The package writes positions on a grid: the same place is the same
        // number, and 0 is 0 from both sides.
        let [x, y, z] = place.map(|part| u64::from((part + 0.0).to_bits()));
        let mixed = x.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ y.wrapping_mul(0xC2B2_AE3D_27D4_EB4F).rotate_left(21)
            ^ z.wrapping_mul(0x1656_67B1_9E37_79F9).rotate_left(42);
        mixed ^ (mixed >> 29)
    };
    let places = mesh.positions.iter().enumerate();
    let mut order: Vec<(u64, u32)> = places.map(|(at, place)| (key(place), at as u32)).collect();
    order.sort_unstable();
    for (at, (place, one)) in order.iter().enumerate() {
        let after = order[at + 1..].iter().take(NEIGHBOURS);
        for (_, other) in after.take_while(|(next, _)| next == place) {
            let (this, that) = (*one as usize, *other as usize);
            if mesh.positions[this] != mesh.positions[that] {
                continue;
            }
            let gap = Vec2::from(mesh.uvs[this]) - Vec2::from(mesh.uvs[that]);
            let whole = gap.round();
            if (gap - whole).abs().max_element() < SAME {
                // Shown + count must be the same for both.
                kin.join(*one, *other, whole.as_ivec2());
            }
        }
    }
}

/// How many repetitions there are before a triangle, if the picture is laid
/// from the middle of the map in the way the triangle shows it.
fn before(place: [DVec3; 3], shown: [DVec2; 3]) -> Option<IVec2> {
    let normal = (place[1] - place[0])
        .cross(place[2] - place[0])
        .try_normalize()?;
    let flat = |at: DVec3| {
        if normal.y.abs() > GROUND {
            DVec3::new(at.x, 0.0, at.z)
        } else {
            at
        }
    };
    let (one, other) = (flat(place[1] - place[0]), flat(place[2] - place[0]));
    let (first, second) = (shown[1] - shown[0], shown[2] - shown[0]);
    // The point of the plane of the triangle whose sides are seen as these.
    let (aa, ab, bb) = (one.dot(one), one.dot(other), other.dot(other));
    let area = aa * bb - ab * ab;
    if area <= 0.0 {
        return None;
    }
    let from = flat(place[0]);
    let (along_one, along_other) = (from.dot(one), from.dot(other));
    let part = (along_one * bb - along_other * ab) / area;
    let rest = (along_other * aa - along_one * ab) / area;
    let there = first * part + second * rest;
    let whole = (there - shown[0]).round().as_ivec2();
    let half = IVec2::splat(AGAIN / 2);
    Some((whole + half).rem_euclid(IVec2::splat(AGAIN)) - half)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A street of squares that do not share corners, far from the middle of
    /// the map, each brought near zero as the package does.
    fn street(from: usize, squares: usize) -> Mesh {
        let along = Vec2::new(0.8, 0.6);
        let true_uv = |at: Vec2| Vec2::new(at.dot(along), at.dot(along.perp())) / 4.0;
        let mut mesh = Mesh::default();
        for square in from..from + squares {
            let corner = Vec2::new(300.0, -500.0) + along * square as f32 * 3.0;
            let side = along.perp() * 2.5;
            let places = [
                corner,
                corner + along * 3.0,
                corner + along * 3.0 + side,
                corner + side,
            ];
            let middle = true_uv(corner + along * 1.5 + side / 2.0).floor();
            let first = mesh.positions.len() as u32;
            for at in places {
                mesh.positions.push([at.x, 3.0 + at.x * 0.01, at.y]);
                mesh.normals.push([0.0, 1.0, 0.0]);
                let uv = true_uv(at) - middle;
                mesh.uvs.push(uv.to_array());
            }
            let names = [0, 2, 1, 0, 3, 2].map(|corner| first + corner);
            mesh.indices.extend(names);
        }
        mesh
    }

    #[test]
    fn the_count_goes_on_from_a_stretch_to_the_next() {
        let mut mesh = street(0, 40);
        count(&mut mesh);
        for (square, corners) in mesh.uvs.chunks(4).enumerate().skip(1) {
            // Where a square begins the one before has ended.
            let before = mesh.uvs[square * 4 - 3];
            let gap = Vec2::from(corners[0]) - Vec2::from(before);
            assert!(gap.length() < 1e-3, "square {square}: {gap}");
        }
        let long = mesh.uvs.iter().map(|uv| uv[0]).fold(f32::MIN, f32::max)
            - mesh.uvs.iter().map(|uv| uv[0]).fold(f32::MAX, f32::min);
        assert!((long - 30.0).abs() < 0.01, "{long}");
    }

    #[test]
    fn two_zones_that_do_not_know_each_other_agree() {
        let (mut one, mut next) = (street(0, 9), street(9, 9));
        count(&mut one);
        count(&mut next);
        let (ends, begins) = (Vec2::from(one.uvs[8 * 4 + 1]), Vec2::from(next.uvs[0]));
        assert!(ends.distance(begins) < 1e-3, "{ends} {begins}");
    }

    #[test]
    fn what_is_seen_does_not_change() {
        let before = street(3, 12);
        let mut after = before.clone();
        count(&mut after);
        for (one, other) in before.uvs.iter().zip(&after.uvs) {
            let gap = Vec2::from(*one) - Vec2::from(*other);
            assert!((gap - gap.round()).length() < 1e-3);
        }
        // Counting again changes nothing.
        let mut again = after.clone();
        count(&mut again);
        assert_eq!(again.uvs, after.uvs);
        count(&mut Mesh::default());
    }

    #[test]
    fn a_wall_counts_along_and_up() {
        // Two storeys of a wall, drawn apart.
        let mut wall = Mesh::default();
        for storey in 0..2 {
            let low = 10.0 + storey as f32 * 3.0;
            let first = wall.positions.len() as u32;
            for (x, y) in [(0.0, 0.0), (9.0, 0.0), (9.0, 3.0), (0.0, 3.0)] {
                wall.positions.push([100.0 + x, low + y, 40.0]);
                wall.normals.push([0.0, 0.0, 1.0]);
                let uv = Vec2::new(x / 2.0, -(low + y) / 2.0);
                let near = Vec2::new(2.0, -(low * 0.5 + 0.75).ceil());
                wall.uvs.push((uv - near).to_array());
            }
            let names = [0, 1, 2, 0, 2, 3].map(|corner| first + corner);
            wall.indices.extend(names);
        }
        count(&mut wall);
        let (top, foot) = (Vec2::from(wall.uvs[3]), Vec2::from(wall.uvs[4]));
        assert!(top.distance(foot) < 1e-4, "{top} {foot}");
    }
}
