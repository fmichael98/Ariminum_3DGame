//! The city from afar: fewer triangles, one skin for a whole part of it, and
//! no pictures, only colours.
//!
//! Corners that fall in the same small cube become one, in their middle;
//! triangles left without an area go. It is the coarsest way there is, and it
//! shows from near: nobody gets near, the real thing comes before.

use std::collections::{HashMap, HashSet};

use game_app::scenery::Mesh;
use glam::Vec3;

use crate::zone::Skin;

/// Panes and doors lie on the walls by a finger: from afar that is nothing,
/// and the two would flicker. They come out by this much, in metres.
const PANES_OUT: f32 = 0.12;

/// Something of the city and how it looks from afar.
#[derive(Debug, Clone, Copy)]
pub struct Seen<'a> {
    /// Its triangles.
    pub mesh: &'a Mesh,
    /// The colour of its surface (linear).
    pub colour: [f32; 3],
    /// Whether it lies on a wall.
    pub on_a_wall: bool,
    /// Whether what of it looks up is ground.
    pub ground: bool,
}

/// How coarse the city is made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grain {
    /// Corners are no closer than this, in metres.
    pub cell: f32,
    /// The same for the ground, that is flat and can do with less.
    pub ground: f32,
    /// Triangles smaller than this are not worth it, in square metres.
    pub least: f32,
}

/// Corners are one when they are here, look this way and are of this colour.
type Key = ([i32; 3], u8, [u8; 3], bool);

/// Ground looks up at least this much.
const UP: f32 = 0.7;

#[derive(Debug, Default, Clone, Copy)]
struct Heap {
    place: Vec3,
    normal: Vec3,
    tint: Vec3,
    weight: f32,
}

/// Which of the six ways a normal looks most.
fn way(normal: Vec3) -> u8 {
    let size = normal.abs();
    let axis = if size.y >= size.x && size.y >= size.z {
        1
    } else if size.x >= size.z {
        0
    } else {
        2
    };
    axis * 2 + u8::from(normal[axis as usize] < 0.0)
}

/// The same things, as coarse as that.
pub fn simplify(name: &str, things: &[Seen<'_>], grain: Grain) -> Skin {
    let mut heaps: Vec<Heap> = Vec::new();
    let mut places: HashMap<Key, u32> = HashMap::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut known: HashSet<[u32; 3]> = HashSet::new();
    for thing in things {
        let corner = |at: u32| {
            let at = at as usize;
            let normal = Vec3::from(*thing.mesh.normals.get(at)?);
            let place = Vec3::from(*thing.mesh.positions.get(at)?);
            let out = if thing.on_a_wall { PANES_OUT } else { 0.0 };
            let tint = thing.mesh.tints.get(at).copied().unwrap_or([255; 4]);
            let tint = [0, 1, 2].map(|one| f32::from(tint[one]) / 255.0 * thing.colour[one]);
            Some((place + normal * out, normal, Vec3::from(tint)))
        };
        // Colours of different things are not mixed; shades of one are.
        let colour = thing.colour.map(|part| (part * 255.0) as u8);
        for triangle in thing.mesh.indices.as_chunks::<3>().0 {
            let [Some(a), Some(b), Some(c)] = triangle.map(corner) else {
                continue;
            };
            if (b.0 - a.0).cross(c.0 - a.0).length() < grain.least * 2.0 {
                continue;
            }
            let names = [a, b, c].map(|(place, normal, tint)| {
                let ground = thing.ground && normal.y > UP;
                let cell = if ground { grain.ground } else { grain.cell };
                let cube = (place / cell).floor().to_array().map(|one| one as i32);
                let heap = *places
                    .entry((cube, way(normal), colour, ground))
                    .or_insert_with(|| {
                        heaps.push(Heap::default());
                        heaps.len() as u32 - 1
                    });
                let of = &mut heaps[heap as usize];
                of.place += place;
                of.normal += normal;
                of.tint += tint;
                of.weight += 1.0;
                heap
            });
            let [a, b, c] = names;
            if a == b || b == c || c == a {
                continue;
            }
            // The same triangle, whichever corner it begins from.
            let least = a.min(b).min(c);
            let turned = if least == a {
                [a, b, c]
            } else if least == b {
                [b, c, a]
            } else {
                [c, a, b]
            };
            if known.insert(turned) {
                indices.extend(names);
            }
        }
    }
    let mut skin = Skin {
        name: name.to_owned(),
        ..Skin::default()
    };
    skin.add("other", &used(&heaps, &indices));
    skin
}

/// The corners some triangles still have, in the order they are met.
fn used(heaps: &[Heap], indices: &[u32]) -> Mesh {
    let mut names: HashMap<u32, u32> = HashMap::new();
    let mut mesh = Mesh::default();
    for index in indices {
        let name = *names.entry(*index).or_insert_with(|| {
            let heap = heaps[*index as usize];
            let middle = heap.place / heap.weight;
            let tint = (heap.tint / heap.weight * 255.0).round().to_array();
            mesh.positions.push(middle.to_array());
            mesh.normals
                .push(heap.normal.normalize_or(Vec3::Y).to_array());
            let [red, green, blue] = tint.map(|part| part.clamp(0.0, 255.0) as u8);
            mesh.tints.push([red, green, blue, 255]);
            mesh.positions.len() as u32 - 1
        });
        mesh.indices.push(name);
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRAIN: Grain = Grain {
        cell: 1.0,
        ground: 5.0,
        least: 0.001,
    };

    /// A floor cut in squares of ten centimetres.
    fn floor() -> Mesh {
        let mut mesh = Mesh::default();
        for x in 0..100u32 {
            for z in 0..100u32 {
                let (west, north) = (x as f32 * 0.1, z as f32 * 0.1);
                let first = mesh.positions.len() as u32;
                mesh.positions.extend([
                    [west, 0.0, north],
                    [west, 0.0, north + 0.1],
                    [west + 0.1, 0.0, north + 0.1],
                    [west + 0.1, 0.0, north],
                ]);
                mesh.normals.extend([[0.0, 1.0, 0.0]; 4]);
                mesh.indices
                    .extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
            }
        }
        mesh
    }

    #[test]
    fn a_floor_stays_a_floor_with_far_fewer_triangles() {
        let mesh = floor();
        let seen = Seen {
            mesh: &mesh,
            colour: [0.5, 0.25, 1.0],
            on_a_wall: false,
            ground: false,
        };
        let far = simplify("e00n00", &[seen], GRAIN);
        let triangles = far.mesh.indices.len() / 3;
        assert!((100..400).contains(&triangles), "{triangles}");
        assert!(far.mesh.positions.iter().all(|at| at[1] == 0.0));
        assert!(
            far.mesh
                .tints
                .iter()
                .all(|tint| *tint == [128, 64, 255, 255])
        );
        assert!(far.mesh.uvs.is_empty() && !far.stops && far.surface.is_none());
        // None of them looks down.
        for [a, b, c] in far.mesh.indices.as_chunks::<3>().0 {
            let at = |corner: u32| Vec3::from(far.mesh.positions[corner as usize]);
            assert!((at(*b) - at(*a)).cross(at(*c) - at(*a)).y >= 0.0);
        }
    }

    #[test]
    fn ground_is_coarser_and_crumbs_go() {
        let mesh = floor();
        let seen = Seen {
            mesh: &mesh,
            colour: [1.0; 3],
            on_a_wall: false,
            ground: true,
        };
        let triangles = |grain| simplify("", &[seen], grain).mesh.indices.len() / 3;
        assert!(triangles(GRAIN) < 20, "{}", triangles(GRAIN));
        let most = Grain {
            least: 0.1,
            ..GRAIN
        };
        assert_eq!(triangles(most), 0);
    }

    #[test]
    fn panes_stay_in_front_of_their_wall() {
        let pane = Mesh {
            positions: vec![[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [0.0, 2.5, 1.0]],
            normals: vec![[-1.0, 0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
            ..Mesh::default()
        };
        let seen = Seen {
            mesh: &pane,
            colour: [0.0; 3],
            on_a_wall: true,
            ground: false,
        };
        let far = simplify("", &[seen], GRAIN);
        assert!(
            far.mesh
                .positions
                .iter()
                .all(|at| (at[0] + 0.12).abs() < 1e-5)
        );
    }

    #[test]
    fn a_normal_looks_one_of_six_ways() {
        let ways = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z].map(way);
        assert_eq!(ways, [0, 1, 2, 3, 4, 5]);
    }
}
