//! What is drawn of the city, as plain numbers: pieces of geometry, how
//! their surfaces look, the trees. Any engine can take it from here.

use glam::{Quat, Vec3};

use game_domain::matter::Matter;

use crate::weave::Weave;

/// Triangles with one surface and one matter. Positions are in the world.
#[derive(Debug, Clone, Default)]
pub struct Mesh {
    /// Corners, in metres.
    pub positions: Vec<[f32; 3]>,
    /// Unit normals.
    pub normals: Vec<[f32; 3]>,
    /// Texture coordinates: one unit is one repetition.
    pub uvs: Vec<[f32; 2]>,
    /// The tint of each corner (linear; opaque but in a film); empty when all are white.
    pub tints: Vec<[u8; 4]>,
    /// Triangles, counter-clockwise from outside.
    pub indices: Vec<u32>,
}

/// A mesh of the city.
#[derive(Debug, Clone)]
pub struct Piece {
    /// Its name in the package: zone, surface, matter.
    pub name: String,
    /// The place of its surface in [`Scenery::surfaces`].
    pub surface: usize,
    /// What it is made of.
    pub matter: Matter,
    /// Its triangles.
    pub mesh: Mesh,
}

/// What a picture holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    /// Colours as the eye sees them (sRGB).
    Colour,
    /// The same with holes: the opacity says where.
    CutOut,
    /// The same as a veil: the opacity says how much it covers.
    Film,
    /// Numbers: relief, or occlusion with roughness.
    Data,
}

/// A square picture with all its smaller copies, one after the other, from
/// the largest: four bytes a pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Pixels a side of the largest.
    pub size: u32,
    /// How many copies, the largest included.
    pub levels: u32,
    /// What it holds.
    pub content: Content,
    /// The pixels.
    pub pixels: Vec<u8>,
}

/// How much of what is behind a surface is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cover {
    /// Nothing.
    Whole,
    /// Leaves: holes where the colour is transparent, two sides.
    CutOut,
    /// A veil of dirt a finger in front of a wall: its picture times its
    /// tints. It has no body: no shadow, and no shot ends on it.
    Film,
}

/// How a surface looks.
#[derive(Debug, Clone)]
pub struct Surface {
    /// Its name in the package (`plaster`, `roof_tiles`…).
    pub name: String,
    /// Multiplies the colour (linear).
    pub base: [f32; 4],
    /// Roughness, where no picture says it.
    pub roughness: f32,
    /// The colour, as a place in the [`Gallery`](crate::ports::Gallery).
    pub colour: Option<usize>,
    /// The relief (green upwards).
    pub relief: Option<usize>,
    /// Red: occlusion; green: roughness; blue: metal.
    pub occlusion_roughness: Option<usize>,
    /// How much of what is behind it is seen.
    pub cover: Cover,
    /// For a paving of cubes, which cube each point of its picture is on:
    /// numbers, not colours, and never the mean of two.
    pub cubes: Option<usize>,
    /// How many metres its picture covers.
    pub side: f32,
    /// How it is kept from repeating; nothing for what is one thing, whole:
    /// a window, a sign.
    pub weave: Option<Weave>,
}

impl Surface {
    /// Whether it is a sheet of glass one sees through, and not a shop front
    /// or a window, that are drawn on a wall.
    pub fn is_pane(&self) -> bool {
        self.name == "pane"
    }
}

/// How the things of the street that are all the same look: for each of their
/// pieces, a mesh for every surface. Positions are as the thing sees them: it
/// stands on the origin and looks north.
#[derive(Debug, Clone, Default)]
pub struct Shape {
    /// In the same order as the pieces of the
    /// [`Model`](game_domain::things::Model).
    pub pieces: Vec<Vec<Piece>>,
}

/// A thing of the street, where the map has put it. In the same order as the
/// [`Things`](game_domain::things::Things) of the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    /// The place of its shape in [`Scenery::shapes`].
    pub shape: usize,
    /// Its foot.
    pub at: Vec3,
    /// How it is turned.
    pub turn: Quat,
}

/// The crown of a kind of tree, for who is near and for who is far.
#[derive(Debug, Clone)]
pub struct Crown {
    /// Near.
    pub near: Mesh,
    /// Far.
    pub far: Mesh,
}

/// A tree: which crown, and where it stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tree {
    /// The place of its crown in [`Scenery::crowns`].
    pub crown: usize,
    /// Where the crown begins.
    pub at: Vec3,
    /// How it is turned.
    pub turn: Quat,
    /// How many times as large as the model.
    pub scale: Vec3,
}

/// Where a light of the night looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Beam {
    /// All around: a lamp on a pole.
    Around,
    /// Away from the wall it hangs on: a unit direction, level.
    FromAWall(Vec3),
    /// A floodlight: its axis, and half the angle of its cone (radians).
    Cone {
        /// Unit direction.
        axis: Vec3,
        /// Half the opening.
        half: f32,
    },
}

/// A light of the city at night.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamp {
    /// Where it is.
    pub at: Vec3,
    /// Where it looks.
    pub beam: Beam,
    /// Its colour (sRGB, from 0 to 1).
    pub colour: [f32; 3],
    /// From how far it is no longer seen on things, in metres: the farther,
    /// the stronger.
    pub reach: f32,
    /// Whether something that shines is to be seen there. Some lights are
    /// only guessed by the map, on poles that nobody has drawn.
    pub shown: bool,
    /// The thing of the street it is on: when that falls it goes dark.
    pub on: Option<u32>,
}

/// See the [module docs](self).
#[derive(Debug, Clone, Default)]
pub struct Scenery {
    /// The city.
    pub pieces: Vec<Piece>,
    /// How things look.
    pub surfaces: Vec<Surface>,
    /// The kinds of crowns.
    pub crowns: Vec<Crown>,
    /// Every tree.
    pub trees: Vec<Tree>,
    /// How the things of the street look.
    pub shapes: Vec<Shape>,
    /// Every thing of the street.
    pub things: Vec<Placed>,
    /// The surface of the crowns, as a place in `surfaces`.
    pub leaves: Option<usize>,
    /// From how far the far crown takes over, in metres.
    pub far_from: f32,
    /// The lights of the night.
    pub lamps: Vec<Lamp>,
    /// Unit direction towards the sun the map suggests.
    pub towards_sun: Vec3,
}

impl Scenery {
    /// Triangles of the city, each crown counted once.
    pub fn triangles(&self) -> usize {
        let pieces = self.pieces.iter().map(|piece| &piece.mesh);
        let crowns = self.crowns.iter().map(|crown| &crown.near);
        pieces
            .chain(crowns)
            .map(|mesh| mesh.indices.len() / 3)
            .sum()
    }
}
