//! Which way the pictures of a mesh run along its surface: whoever draws a
//! relief needs to know it at every corner.
//!
//! Every face says how its picture lies, and a corner listens to the faces
//! that share it, the large ones more. The usual way of working it out
//! splits and compares every corner of every face: on a whole city it is
//! most of the work of an entire start, and on walls and floors, which are
//! flat, it ends with the same answer.

use glam::{Vec2, Vec3};

use crate::scenery::Mesh;

/// For each corner the direction in which the picture goes to the right, and
/// on which side of it (1 or −1) the picture goes up.
pub fn of(mesh: &Mesh) -> Vec<[f32; 4]> {
    let count = mesh.positions.len();
    let (mut along, mut up) = (vec![Vec3::ZERO; count], vec![Vec3::ZERO; count]);
    let (triangles, _) = mesh.indices.as_chunks::<3>();
    for triangle in triangles {
        let corners = triangle.map(|corner| corner as usize);
        if corners.iter().any(|corner| *corner >= count) {
            continue;
        }
        let place = corners.map(|corner| Vec3::from(mesh.positions[corner]));
        let shown = corners.map(|corner| {
            let uv = mesh.uvs.get(corner).copied().unwrap_or_default();
            Vec2::from(uv)
        });
        let (one, other) = (place[1] - place[0], place[2] - place[0]);
        let (first, second) = (shown[1] - shown[0], shown[2] - shown[0]);
        let area = first.perp_dot(second);
        if area == 0.0 {
            continue;
        }
        let side = area.signum();
        // The second number of a picture grows downwards.
        let right = (one * second.y - other * first.y) * side;
        let above = (one * second.x - other * first.x) * side;
        let weight = one.cross(other).length();
        let (right, above) = (right.normalize_or_zero(), above.normalize_or_zero());
        for corner in corners {
            along[corner] += right * weight;
            up[corner] += above * weight;
        }
    }
    let corners = along.into_iter().zip(up).zip(&mesh.normals);
    corners
        .map(|((along, up), normal)| {
            let normal = Vec3::from(*normal);
            let flat = along - normal * normal.dot(along);
            let flat = flat
                .try_normalize()
                .unwrap_or_else(|| normal.any_orthogonal_vector().normalize_or(Vec3::X));
            let side = if normal.cross(flat).dot(up) < 0.0 {
                -1.0
            } else {
                1.0
            };
            [flat.x, flat.y, flat.z, side]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use game_domain::rng::DetRng;

    use super::*;

    /// A square that looks somewhere, its picture turned and maybe mirrored.
    fn pane(rng: &mut DetRng, mirrored: bool) -> (Mesh, Vec3, Vec3) {
        let mut any = || {
            let part = Vec3::new(
                rng.between(-1.0, 1.0),
                rng.between(-1.0, 1.0),
                rng.between(-1.0, 1.0),
            );
            part.normalize_or(Vec3::X)
        };
        let normal = any();
        let right = normal
            .cross(any())
            .normalize_or(normal.any_orthogonal_vector());
        // From outside, with right on the right, this is up.
        let up = normal.cross(right) * if mirrored { -1.0 } else { 1.0 };
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let order = if mirrored {
            vec![0, 2, 1, 0, 3, 2]
        } else {
            vec![0, 1, 2, 0, 2, 3]
        };
        let mesh = Mesh {
            positions: corners
                .map(|(a, b)| (right * a * 3.0 + up * b * 3.0).to_array())
                .to_vec(),
            normals: vec![normal.to_array(); 4],
            uvs: corners.map(|(a, b)| [a, 1.0 - b]).to_vec(),
            indices: order,
            ..Mesh::default()
        };
        (mesh, right, up)
    }

    #[test]
    fn they_follow_the_picture_even_in_a_mirror() {
        let mut rng = DetRng::new(3);
        for turn in 0..200 {
            let (mesh, right, up) = pane(&mut rng, turn % 2 == 1);
            let normal = Vec3::from(mesh.normals[0]);
            for [x, y, z, side] in of(&mesh) {
                let along = Vec3::new(x, y, z);
                assert!(along.distance(right) < 1e-4, "{along} {right}");
                assert!((normal.cross(along) * side).distance(up) < 1e-4);
            }
        }
    }

    #[test]
    fn a_face_without_a_picture_still_has_them() {
        let (mut mesh, ..) = pane(&mut DetRng::new(5), false);
        mesh.uvs = vec![[0.5; 2]; 4];
        let normal = Vec3::from(mesh.normals[0]);
        for [x, y, z, _] in of(&mesh) {
            let along = Vec3::new(x, y, z);
            assert!((along.length() - 1.0).abs() < 1e-4 && along.dot(normal).abs() < 1e-4);
        }
    }
}
