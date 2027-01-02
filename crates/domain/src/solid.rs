//! What stops a shot: the triangles of the city, sorted so that a ray finds
//! the first one it meets without looking at millions.
//!
//! The city comes in blocks (the zones of the map); each is a tree of boxes
//! over its triangles. Faces have one side, like the walls of the map: a
//! ray meets only what looks towards it.

use glam::Vec3;
use thiserror::Error;

use crate::matter::Matter;

/// Triangles in a leaf of the tree, at most.
const LEAF: usize = 6;
/// Rays start this far along, so that a surface does not stop what leaves it.
const START: f32 = 1e-4;

/// A half line: where from and which way (unit length).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    from: Vec3,
    towards: Vec3,
}

impl Ray {
    /// A ray; `None` when the direction is not one.
    pub fn new(from: Vec3, towards: Vec3) -> Option<Self> {
        let towards = towards.try_normalize()?;
        from.is_finite().then_some(Self { from, towards })
    }

    /// Where it starts.
    pub fn from(&self) -> Vec3 {
        self.from
    }

    /// Its unit direction.
    pub fn towards(&self) -> Vec3 {
        self.towards
    }

    /// The point this far along.
    pub fn at(&self, distance: f32) -> Vec3 {
        self.from + self.towards * distance
    }
}

/// Where a ray met something.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// How far along the ray, in metres.
    pub distance: f32,
    /// Where, in the world.
    pub point: Vec3,
    /// Unit normal of the face, towards who shot.
    pub normal: Vec3,
    /// What it is made of.
    pub matter: Matter,
}

/// Why some triangles are not a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SolidError {
    /// A triangle names a corner that is not there.
    #[error("the triangle {triangle} names a corner that does not exist")]
    MissingCorner {
        /// Which.
        triangle: usize,
    },
    /// A corner is not a point.
    #[error("the corner {corner} has a coordinate that is not a number")]
    NotAPoint {
        /// Which.
        corner: usize,
    },
}

#[derive(Debug, Clone, Copy)]
struct Boxed {
    low: Vec3,
    high: Vec3,
}

impl Boxed {
    const NOTHING: Self = Self {
        low: Vec3::INFINITY,
        high: Vec3::NEG_INFINITY,
    };

    fn with(self, point: Vec3) -> Self {
        Self {
            low: self.low.min(point),
            high: self.high.max(point),
        }
    }

    /// How far along the ray it is entered, if it is before `reach`.
    fn entered(&self, from: Vec3, inverse: Vec3, reach: f32) -> Option<f32> {
        let (a, b) = ((self.low - from) * inverse, (self.high - from) * inverse);
        // `min`/`max` drop the NaN of a ray that runs along a face.
        let near = a.min(b).max_element().max(0.0);
        let far = a.max(b).min_element().min(reach);
        (near <= far).then_some(near)
    }
}

/// A box of the tree: a leaf with some triangles, or a fork whose first
/// branch is the next box and whose second is `next`.
#[derive(Debug, Clone, Copy)]
struct Node {
    around: Boxed,
    next: u32,
    /// 0 for a fork.
    count: u32,
}

/// The triangles of one part of the city.
#[derive(Debug, Clone, Default)]
pub struct Block {
    corners: Vec<Vec3>,
    triangles: Vec<([u32; 3], Matter)>,
    nodes: Vec<Node>,
    /// The part of the city it came with, if that may go again.
    part: Option<u32>,
}

impl Block {
    /// Sorts some triangles (counter-clockwise from outside). Those without
    /// an area stop nothing and are left out.
    pub fn new(
        corners: Vec<Vec3>,
        mut triangles: Vec<([u32; 3], Matter)>,
    ) -> Result<Self, SolidError> {
        if let Some(corner) = corners.iter().position(|corner| !corner.is_finite()) {
            return Err(SolidError::NotAPoint { corner });
        }
        let missing = |([a, b, c], _): &([u32; 3], Matter)| {
            [a, b, c]
                .into_iter()
                .any(|corner| *corner as usize >= corners.len())
        };
        if let Some(triangle) = triangles.iter().position(missing) {
            return Err(SolidError::MissingCorner { triangle });
        }
        let place = |([a, b, c], _): &([u32; 3], Matter)| {
            [
                corners[*a as usize],
                corners[*b as usize],
                corners[*c as usize],
            ]
        };
        triangles.retain(|triangle| {
            let [a, b, c] = place(triangle);
            (b - a).cross(c - a).length_squared() > 1e-18
        });
        let mut nodes = Vec::with_capacity(triangles.len() / 2 + 1);
        // Ranges still to sort, and the fork that waits to know where its
        // second branch is. Depth first: the first branch follows its fork.
        let mut waiting = vec![(0..triangles.len(), None::<usize>)];
        while let Some((range, fork)) = waiting.pop() {
            if range.is_empty() {
                continue;
            }
            let here = nodes.len();
            if let Some(fork) = fork {
                let fork: &mut Node = &mut nodes[fork];
                fork.next = here as u32;
            }
            let part = &mut triangles[range.clone()];
            let (mut around, mut middles) = (Boxed::NOTHING, Boxed::NOTHING);
            for triangle in part.iter() {
                let [a, b, c] = place(triangle);
                around = around.with(a).with(b).with(c);
                middles = middles.with(a + b + c);
            }
            if part.len() <= LEAF {
                nodes.push(Node {
                    around,
                    next: range.start as u32,
                    count: part.len() as u32,
                });
                continue;
            }
            let size = middles.high - middles.low;
            let axis = usize::from(size.y > size.x);
            let axis = if size.z > size[axis] { 2 } else { axis };
            let half = part.len() / 2;
            part.select_nth_unstable_by(half, |one, other| {
                let middle = |triangle| {
                    let [a, b, c] = place(triangle);
                    a[axis] + b[axis] + c[axis]
                };
                // Ties by corners: the order never depends on the machine.
                middle(one)
                    .total_cmp(&middle(other))
                    .then_with(|| one.0.cmp(&other.0))
            });
            nodes.push(Node {
                around,
                next: 0,
                count: 0,
            });
            let cut = range.start + half;
            waiting.push((cut..range.end, Some(here)));
            waiting.push((range.start..cut, None));
        }
        Ok(Self {
            corners,
            triangles,
            nodes,
            part: None,
        })
    }

    /// The same from triangles already in the order [`new`](Self::new) gives
    /// them (see [`names`](Self::names)): many times quicker, for who sorted
    /// them yesterday. In another order nothing is wrong, only slower to hit.
    pub fn in_order(
        corners: Vec<Vec3>,
        triangles: Vec<([u32; 3], Matter)>,
    ) -> Result<Self, SolidError> {
        if let Some(corner) = corners.iter().position(|corner| !corner.is_finite()) {
            return Err(SolidError::NotAPoint { corner });
        }
        let missing = |(names, _): &([u32; 3], Matter)| {
            names.iter().any(|corner| *corner as usize >= corners.len())
        };
        if let Some(triangle) = triangles.iter().position(missing) {
            return Err(SolidError::MissingCorner { triangle });
        }
        let empty = Node {
            around: Boxed::NOTHING,
            next: 0,
            count: 0,
        };
        let mut nodes: Vec<Node> = Vec::with_capacity(triangles.len() / 2 + 1);
        // The same cuts as in `new`, or the order would be another.
        let mut waiting = vec![(0..triangles.len(), None::<usize>)];
        while let Some((range, fork)) = waiting.pop() {
            if range.is_empty() {
                continue;
            }
            let here = nodes.len();
            if let Some(fork) = fork {
                let fork: &mut Node = &mut nodes[fork];
                fork.next = here as u32;
            }
            if range.len() <= LEAF {
                nodes.push(Node {
                    next: range.start as u32,
                    count: range.len() as u32,
                    ..empty
                });
                continue;
            }
            nodes.push(empty);
            let cut = range.start + range.len() / 2;
            waiting.push((cut..range.end, Some(here)));
            waiting.push((range.start..cut, None));
        }
        // Branches come after their fork: backwards, each box is made once.
        for index in (0..nodes.len()).rev() {
            let node = nodes[index];
            nodes[index].around = if node.count == 0 {
                let (one, other) = (nodes[index + 1].around, nodes[node.next as usize].around);
                one.with(other.low).with(other.high)
            } else {
                let leaf = node.next as usize..(node.next + node.count) as usize;
                let names = triangles[leaf].iter().flat_map(|(names, _)| names);
                names.fold(Boxed::NOTHING, |around, corner| {
                    around.with(corners[*corner as usize])
                })
            };
        }
        Ok(Self {
            corners,
            triangles,
            nodes,
            part: None,
        })
    }

    /// The same, as something of a part of the city that may go again (see
    /// [`Solid::forget`]).
    #[must_use]
    pub fn of_part(self, part: u32) -> Self {
        Self {
            part: Some(part),
            ..self
        }
    }

    /// The corners of each triangle by their place, in the order they are kept.
    pub fn names(&self) -> impl Iterator<Item = [u32; 3]> {
        self.triangles.iter().map(|(names, _)| *names)
    }

    /// How many triangles it has.
    pub fn len(&self) -> usize {
        self.triangles.len()
    }

    /// Whether it has none.
    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    /// Tells every triangle whose box touches a box, always in the same order.
    fn touching(&self, low: Vec3, high: Vec3, tell: &mut impl FnMut([Vec3; 3], Matter)) {
        let apart = |one: &Boxed| one.low.cmpgt(high).any() || one.high.cmplt(low).any();
        let mut waiting: Vec<u32> = (!self.nodes.is_empty()).then_some(0).into_iter().collect();
        while let Some(index) = waiting.pop() {
            let node = &self.nodes[index as usize];
            if apart(&node.around) {
                continue;
            }
            if node.count == 0 {
                waiting.extend([node.next, index + 1]);
                continue;
            }
            let leaf = node.next as usize..(node.next + node.count) as usize;
            for (corners, matter) in &self.triangles[leaf] {
                let corners = corners.map(|corner| self.corners[corner as usize]);
                let around = corners.into_iter().fold(Boxed::NOTHING, Boxed::with);
                if !apart(&around) {
                    tell(corners, *matter);
                }
            }
        }
    }

    fn hit(&self, ray: &Ray, inverse: Vec3, best: &mut Option<Hit>, reach: &mut f32) {
        // Deep enough for any tree cut in halves of 2^32 triangles.
        let mut stack = [0u32; 40];
        let mut depth = 0;
        let mut next = (!self.nodes.is_empty()).then_some(0u32);
        while let Some(index) = next {
            next = None;
            let node = &self.nodes[index as usize];
            if node.around.entered(ray.from, inverse, *reach).is_some() {
                if node.count == 0 {
                    stack[depth] = node.next;
                    depth += 1;
                    next = Some(index + 1);
                    continue;
                }
                for (corners, matter) in
                    &self.triangles[node.next as usize..(node.next + node.count) as usize]
                {
                    if let Some(hit) = self.meet(ray, *corners, *matter, *reach) {
                        *reach = hit.distance;
                        *best = Some(hit);
                    }
                }
            }
            if depth > 0 {
                depth -= 1;
                next = Some(stack[depth]);
            }
        }
    }

    /// Möller and Trumbore, front faces only.
    fn meet(&self, ray: &Ray, corners: [u32; 3], matter: Matter, reach: f32) -> Option<Hit> {
        let [a, b, c] = corners.map(|corner| self.corners[corner as usize]);
        let (ab, ac) = (b - a, c - a);
        let across = ray.towards.cross(ac);
        let facing = ab.dot(across);
        if facing <= 1e-12 {
            return None;
        }
        let from = ray.from - a;
        let u = from.dot(across);
        if u < 0.0 || u > facing {
            return None;
        }
        let up = from.cross(ab);
        let v = ray.towards.dot(up);
        if v < 0.0 || u + v > facing {
            return None;
        }
        let distance = ac.dot(up) / facing;
        (distance > START && distance < reach).then(|| Hit {
            distance,
            point: ray.at(distance),
            normal: ab.cross(ac).normalize_or(-ray.towards),
            matter,
        })
    }
}

/// All the triangles that stop a shot.
#[derive(Debug, Clone, Default)]
pub struct Solid {
    groups: Vec<Group>,
}

/// Blocks that came together, and the box around them: a ray that misses it
/// misses them all. One that came alone is a group by itself.
#[derive(Debug, Clone)]
struct Group {
    part: Option<u32>,
    around: Boxed,
    blocks: Vec<Block>,
}

impl Solid {
    /// The whole city, part by part.
    pub fn new(blocks: Vec<Block>) -> Self {
        let mut all = Self::default();
        for block in blocks {
            all.add(block);
        }
        all
    }

    /// Adds a part: a city that arrives a little at a time.
    pub fn add(&mut self, block: Block) {
        let Some(around) = block.nodes.first().map(|node| node.around) else {
            return;
        };
        let mut groups = self.groups.iter_mut();
        let group = groups.find(|group| block.part.is_some() && group.part == block.part);
        if let Some(group) = group {
            group.around = group.around.with(around.low).with(around.high);
            group.blocks.push(block);
        } else {
            self.groups.push(Group {
                part: block.part,
                around,
                blocks: vec![block],
            });
        }
    }

    /// Lets go of a part: of a wide city one keeps what is around.
    pub fn forget(&mut self, part: u32) {
        self.groups.retain(|group| group.part != Some(part));
    }

    fn blocks(&self) -> impl Iterator<Item = &Block> {
        self.groups.iter().flat_map(|group| &group.blocks)
    }

    /// How many triangles in all.
    pub fn triangles(&self) -> usize {
        self.blocks().map(Block::len).sum()
    }

    /// Every triangle, and what it is made of.
    pub fn faces(&self) -> impl Iterator<Item = ([Vec3; 3], Matter)> {
        self.blocks().flat_map(|block| {
            let corner = |at: u32| block.corners[at as usize];
            (block.triangles.iter()).map(move |(at, matter)| (at.map(corner), *matter))
        })
    }

    /// Every triangle near a box, and what it is made of: for who needs the
    /// things around a place as they are. Always in the same order.
    pub fn touching(&self, low: Vec3, high: Vec3, mut tell: impl FnMut([Vec3; 3], Matter)) {
        for block in self.blocks() {
            block.touching(low, high, &mut tell);
        }
    }

    /// The first thing a ray meets within `reach` metres.
    pub fn first_hit(&self, ray: &Ray, reach: f32) -> Option<Hit> {
        let inverse = ray.towards.recip();
        let (mut best, mut reach) = (None, reach);
        for group in &self.groups {
            if group.around.entered(ray.from, inverse, reach).is_none() {
                continue;
            }
            for block in &group.blocks {
                block.hit(ray, inverse, &mut best, &mut reach);
            }
        }
        best
    }

    /// Whether nothing stands between two points.
    pub fn is_clear(&self, from: Vec3, to: Vec3) -> bool {
        let distance = from.distance(to);
        Ray::new(from, to - from).is_none_or(|ray| self.first_hit(&ray, distance - 0.01).is_none())
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::rng::DetRng;

    fn wall(x: f32, matter: Matter) -> Block {
        // Looks towards west: seen by who comes along +X.
        let corners = vec![
            Vec3::new(x, 0.0, -5.0),
            Vec3::new(x, 0.0, 5.0),
            Vec3::new(x, 4.0, 5.0),
            Vec3::new(x, 4.0, -5.0),
        ];
        Block::new(corners, vec![([0, 1, 2], matter), ([0, 2, 3], matter)]).expect("a wall")
    }

    fn along_x(height: f32) -> Ray {
        Ray::new(Vec3::new(0.0, height, 0.3), Vec3::X).expect("a ray")
    }

    #[test]
    fn a_shot_stops_at_the_first_wall_and_knows_its_matter() {
        let city = Solid::new(vec![wall(20.0, Matter::Brick), wall(10.0, Matter::Marble)]);
        let hit = city.first_hit(&along_x(1.5), 100.0).expect("a hit");
        assert_eq!(hit.matter, Matter::Marble);
        assert!((hit.distance - 10.0).abs() < 1e-4);
        assert!(hit.normal.distance(-Vec3::X) < 1e-5);
        assert!(city.first_hit(&along_x(1.5), 9.0).is_none());
        assert!(city.first_hit(&along_x(4.5), 100.0).is_none());
        assert!(!city.is_clear(Vec3::new(0.0, 1.0, 0.0), Vec3::new(15.0, 1.0, 0.0)));
        assert!(city.is_clear(Vec3::new(0.0, 1.0, 0.0), Vec3::new(9.0, 1.0, 0.0)));
    }

    #[test]
    fn a_part_that_comes_later_stops_shots_like_the_others() {
        let mut city = Solid::new(vec![wall(20.0, Matter::Brick)]);
        city.add(wall(10.0, Matter::Marble));
        city.add(Block::default());
        let hit = city.first_hit(&along_x(1.5), 100.0).expect("a hit");
        assert_eq!((hit.matter, city.triangles()), (Matter::Marble, 4));
    }

    #[test]
    fn a_part_that_goes_takes_only_its_own_away_and_can_come_back() {
        let mut city = Solid::new(vec![wall(20.0, Matter::Brick)]);
        city.add(wall(10.0, Matter::Marble).of_part(3));
        city.add(wall(5.0, Matter::Wood).of_part(4));
        let first = |city: &Solid| city.first_hit(&along_x(1.5), 100.0).map(|hit| hit.matter);
        city.forget(4);
        assert_eq!(first(&city), Some(Matter::Marble));
        city.forget(3);
        city.forget(3);
        assert_eq!((first(&city), city.triangles()), (Some(Matter::Brick), 2));
        city.add(wall(10.0, Matter::Marble).of_part(3));
        assert_eq!(first(&city), Some(Matter::Marble));
        // What comes together is met together, nearer and farther.
        city.add(wall(3.0, Matter::Wood).of_part(3));
        assert_eq!((first(&city), city.triangles()), (Some(Matter::Wood), 6));
        city.forget(3);
        assert_eq!(first(&city), Some(Matter::Brick));
    }

    #[test]
    fn what_is_near_a_box_is_told_once_and_nothing_else() {
        let city = Solid::new(vec![wall(20.0, Matter::Brick), wall(10.0, Matter::Marble)]);
        let told = |low: Vec3, high: Vec3| {
            let mut told = Vec::new();
            city.touching(low, high, |_, matter| told.push(matter));
            told
        };
        let near = told(Vec3::new(8.0, 0.0, -9.0), Vec3::new(12.0, 1.0, 9.0));
        assert_eq!(near, [Matter::Marble; 2]);
        assert_eq!(told(Vec3::splat(-50.0), Vec3::splat(50.0)).len(), 4);
        assert_eq!(
            told(Vec3::new(11.0, 0.0, 0.0), Vec3::new(19.0, 9.0, 1.0)),
            []
        );
    }

    #[test]
    fn a_face_has_one_side() {
        let back = Ray::new(Vec3::new(30.0, 1.0, 0.0), -Vec3::X).expect("a ray");
        assert!(
            Solid::new(vec![wall(10.0, Matter::Stone)])
                .first_hit(&back, 100.0)
                .is_none()
        );
    }

    #[test]
    fn bad_triangles_are_refused_and_flat_ones_left_out() {
        let corners = vec![Vec3::ZERO, Vec3::X, Vec3::Y];
        let with = |corners: Vec<Vec3>, names| Block::new(corners, vec![(names, Matter::Stone)]);
        assert_eq!(
            with(corners.clone(), [0, 1, 9]).err(),
            Some(SolidError::MissingCorner { triangle: 0 })
        );
        assert!(
            with(corners.clone(), [0, 1, 1])
                .expect("a block")
                .is_empty()
        );
        let broken = vec![Vec3::NAN, Vec3::X, Vec3::Y];
        assert_eq!(
            with(broken, [0, 1, 2]).err(),
            Some(SolidError::NotAPoint { corner: 0 })
        );
        let named = |corners: Vec<Vec3>, names| {
            Block::in_order(corners, vec![(names, Matter::Stone)]).map(|block| block.len())
        };
        let missing = SolidError::MissingCorner { triangle: 0 };
        assert_eq!(named(vec![Vec3::ZERO], [0, 0, 1]), Err(missing));
        assert_eq!(named(vec![Vec3::ZERO], [0, 0, 0]), Ok(1));
        assert!(
            Block::in_order(Vec::new(), Vec::new())
                .expect("nothing")
                .is_empty()
        );
    }

    proptest! {
        /// The tree finds exactly what looking at every triangle finds.
        #[test]
        fn the_tree_never_misses(seed in 0u64..500) {
            let mut rng = DetRng::new(seed);
            let mut point = |spread: f32| Vec3::new(
                rng.between(-spread, spread), rng.between(-spread, spread), rng.between(-spread, spread));
            let mut corners = Vec::new();
            let mut names = Vec::new();
            for index in 0..200u32 {
                let at = point(20.0);
                corners.extend([at + point(3.0), at + point(3.0), at + point(3.0)]);
                names.push(([index * 3, index * 3 + 1, index * 3 + 2], Matter::Stone));
            }
            let ray = Ray::new(point(30.0), point(1.0));
            prop_assume!(ray.is_some());
            let ray = ray.expect("checked");
            let sorted = Block::new(corners.clone(), names.clone()).expect("a block");
            let mut slow: Option<Hit> = None;
            for (corner, matter) in &names {
                let reach = slow.map_or(200.0, |hit| hit.distance);
                slow = sorted.meet(&ray, *corner, *matter, reach).or(slow);
            }
            // And so does the one made again from its order.
            let named = sorted.names().map(|names| (names, Matter::Stone)).collect();
            let again = Block::in_order(corners, named).expect("a block");
            for city in [Solid::new(vec![sorted]), Solid::new(vec![again])] {
                let fast = city.first_hit(&ray, 200.0);
                prop_assert_eq!(fast.map(|hit| hit.distance), slow.map(|hit| hit.distance));
            }
        }
    }
}
