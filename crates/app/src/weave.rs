//! How a surface is kept from showing that its picture comes back.
//!
//! A picture covers from one to six metres of the city, and the eye finds at
//! once what returns at a steady pace. Each surface says here how its picture
//! may be taken apart without breaking what is drawn on it: the client does
//! so point by point, with no pictures of its own. The rule and its measures
//! are of the map, which tells them for every surface; what is unknown only
//! changes in tone, slowly, and nothing of it moves.

/// How a surface is kept from repeating.
#[derive(Debug, Clone, PartialEq)]
pub struct Weave {
    /// How its picture is taken apart.
    pub way: Way,
    /// How far its tone strays, over a few metres: a part of it.
    pub tone: f32,
    /// How far it strays over wide stretches, from five to thirty metres.
    pub patches: f32,
    /// From afar it is as dark everywhere: what is drawn on it has sides
    /// darker than others (arcs: the joints are thicker where two meet), and
    /// without this they would be seen as stripes.
    pub levelled: bool,
    /// What the years have left on it.
    pub worn: Option<Worn>,
}

/// How a picture is taken apart. All the measures are parts of the picture,
/// from its left and upper edges.
#[derive(Debug, Clone, PartialEq)]
pub enum Way {
    /// It is not: it is laid to a pattern.
    Still,
    /// Nothing is drawn on it: copies moved at random fade into each other.
    Free {
        /// How many patches there are in a repetition.
        wide: f32,
        /// It has no up and no down: the copies may be turned too.
        turns: bool,
    },
    /// Courses of stones, bricks or boards.
    Courses(Courses),
    /// Roof tiles, each taken whole.
    Tiles(Tiles),
}

impl Way {
    /// Whether its pieces are told apart by counting whole repetitions: then
    /// the count must go on from a stretch of the surface to the next.
    pub fn counts(&self) -> bool {
        matches!(self, Self::Courses(_) | Self::Tiles(_))
    }
}

/// The dirt of the years: spots, and streaks where water runs down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Worn {
    /// How much of it there is, up to 1.
    pub strength: f32,
    /// Whether it runs down.
    pub runs: bool,
    /// Its colour (linear).
    pub dirt: [f32; 3],
}

impl Worn {
    /// The colour of most of it.
    pub const DIRT: [f32; 3] = [0.41, 0.395, 0.365];
}

impl Weave {
    /// For what nobody has said anything of.
    pub fn unknown() -> Self {
        Self {
            way: Way::Still,
            tone: 0.06,
            patches: 0.0,
            levelled: false,
            worn: None,
        }
    }
}

/// Where the courses of a picture are.
#[derive(Debug, Clone, PartialEq)]
pub enum Rows {
    /// All as high: how many there are, and where the first begins.
    Even {
        /// How many.
        count: u32,
        /// Where the first begins.
        phase: f32,
    },
    /// Each its own: where each begins, ascending.
    Uneven(Vec<f32>),
    /// The picture is one course only: a kerb.
    One,
}

/// Where the pieces of a course begin and end.
#[derive(Debug, Clone, PartialEq)]
pub enum Cuts {
    /// Anywhere: small stones, and the cut fades over a finger.
    Soft {
        /// How long a stretch taken from one place is.
        every: f32,
        /// How long the fading is.
        fades: f32,
    },
    /// At the joints of each course.
    Joints {
        /// How long a stretch is.
        every: f32,
        /// For each course, where its joints are.
        at: Vec<Vec<f32>>,
        /// All the stones are as long: the cuts stay on their grid.
        fixed: bool,
    },
}

/// Most joints a course can tell.
pub const MOST_JOINTS: usize = 6;
/// Most courses that are not all as high.
pub const MOST_LINES: usize = 12;
/// Most numbers the courses of a picture can have in all.
pub const MOST_NUMBERS: usize = 256;
/// Courses that differ less than this part in height can be exchanged.
const ALIKE: f32 = 0.12;

/// Courses that slide each on its own and take the stones of one another.
#[derive(Debug, Clone, PartialEq)]
pub struct Courses {
    rows: Rows,
    cuts: Cuts,
    shuffled: bool,
    upright: bool,
}

/// Why some measures are not those of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WeaveError {
    /// Courses out of order, or none, or too many.
    #[error("i corsi non sono in ordine, o sono troppi")]
    Rows,
    /// Joints missing for some course, or out of the picture.
    #[error("i giunti non sono quelli dei corsi")]
    Cuts,
    /// The tiles are not in rows of as many each.
    #[error("le tegole non sono in file uguali")]
    Tiles,
}

impl Courses {
    /// From what the map says: `shuffled` if a course may take the stones of
    /// another, `upright` if the courses run up the picture.
    pub fn new(rows: Rows, cuts: Cuts, shuffled: bool, upright: bool) -> Result<Self, WeaveError> {
        let count = match &rows {
            Rows::Even { count, phase } => {
                if !(1..=128).contains(count) || !phase.is_finite() {
                    return Err(WeaveError::Rows);
                }
                *count as usize
            }
            Rows::Uneven(lines) => {
                let ordered = lines.is_sorted_by(|one, other| one < other);
                let inside = lines.iter().all(|line| (0.0..1.0).contains(line));
                if !ordered || !inside || !(2..=MOST_LINES).contains(&lines.len()) {
                    return Err(WeaveError::Rows);
                }
                lines.len()
            }
            Rows::One => 1,
        };
        let fits = match &cuts {
            Cuts::Soft { every, fades } => *fades > 0.0 && fades < every && every.is_finite(),
            Cuts::Joints { every, at, .. } => {
                *every > 0.0
                    && every.is_finite()
                    && at.len() == count
                    && at.iter().all(|one| {
                        (1..=MOST_JOINTS).contains(&one.len())
                            && one.iter().all(|joint| (-0.1..1.1).contains(joint))
                    })
            }
        };
        let courses = Self {
            rows,
            cuts,
            shuffled,
            upright,
        };
        if !fits || courses.numbers().len() > MOST_NUMBERS {
            return Err(WeaveError::Cuts);
        }
        Ok(courses)
    }

    /// Where they are.
    pub fn rows(&self) -> &Rows {
        &self.rows
    }

    /// Where their pieces begin and end.
    pub fn cuts(&self) -> &Cuts {
        &self.cuts
    }

    /// Whether one may take the stones of another.
    pub fn shuffled(&self) -> bool {
        self.shuffled
    }

    /// Whether they run up the picture.
    pub fn upright(&self) -> bool {
        self.upright
    }

    /// How many there are in the picture.
    pub fn count(&self) -> usize {
        match &self.rows {
            Rows::Even { count, .. } => *count as usize,
            Rows::Uneven(lines) => lines.len(),
            Rows::One => 1,
        }
    }

    /// How high each course that is not like the others is.
    fn heights(lines: &[f32]) -> Vec<f32> {
        let after = lines.iter().skip(1).copied();
        let after = after.chain(lines.first().map(|first| first + 1.0));
        lines
            .iter()
            .zip(after)
            .map(|(from, to)| to - from)
            .collect()
    }

    /// For each course, those that are about as high: itself at least. They
    /// are said again from the first until all have as many.
    fn alike(lines: &[f32]) -> Vec<Vec<usize>> {
        let heights = Self::heights(lines);
        let like = |high: &f32| {
            let others = heights.iter().enumerate();
            let near = others.filter(|(_, other)| (*other / high - 1.0).abs() < ALIKE);
            near.map(|(at, _)| at).collect::<Vec<usize>>()
        };
        let all: Vec<Vec<usize>> = heights.iter().map(like).collect();
        let most = all.iter().map(Vec::len).max().unwrap_or(0);
        all.into_iter()
            .map(|one| one.iter().copied().cycle().take(most).collect())
            .collect()
    }

    /// How many courses each can take its stones from, and how many joints
    /// each has: the strides of [`Self::numbers`].
    pub fn strides(&self) -> [usize; 2] {
        let alike = match &self.rows {
            Rows::Uneven(lines) if self.shuffled => Self::alike(lines).first().map_or(0, Vec::len),
            _ => 0,
        };
        let joints = match &self.cuts {
            Cuts::Joints { at, .. } => at.iter().map(Vec::len).max().unwrap_or(0),
            Cuts::Soft { .. } => 0,
        };
        [alike, joints]
    }

    /// All its lists one after the other, for who draws: where the courses
    /// begin, how high they are, which are alike, the joints. Only what there
    /// is; each course with as many as the strides say.
    pub fn numbers(&self) -> Vec<f32> {
        let [_, joints] = self.strides();
        let mut numbers = Vec::new();
        if let Rows::Uneven(lines) = &self.rows {
            numbers.extend(lines);
            numbers.extend(Self::heights(lines));
            if self.shuffled {
                let alike = Self::alike(lines);
                numbers.extend(alike.iter().flatten().map(|at| *at as f32));
            }
        }
        if let Cuts::Joints { at, .. } = &self.cuts {
            for one in at {
                numbers.extend(one.iter().cycle().take(joints));
            }
        }
        numbers
    }
}

/// How many tiles there are in the picture of a roof, across and down.
pub const TILES: [usize; 2] = [11, 6];

/// Where each tile of the picture of a roof begins.
#[derive(Debug, Clone, PartialEq)]
pub struct Tiles {
    columns: Vec<f32>,
    rows: Vec<Vec<f32>>,
    /// How far the tone of a tile strays from that of the others.
    pub own: f32,
}

impl Tiles {
    /// Where each column begins, and for each row where each of its tiles does.
    pub fn new(columns: Vec<f32>, rows: Vec<Vec<f32>>, own: f32) -> Result<Self, WeaveError> {
        let inside = |one: &[f32]| one.iter().all(|at| (0.0..1.0).contains(at));
        let fits = columns.len() == TILES[0]
            && columns.is_sorted()
            && inside(&columns)
            && rows.len() == TILES[1]
            && rows.iter().all(|row| row.len() == TILES[0] && inside(row))
            && rows.is_sorted_by(|one, next| one.iter().zip(next).all(|(a, b)| a < b));
        if !fits {
            return Err(WeaveError::Tiles);
        }
        Ok(Self { columns, rows, own })
    }

    /// The columns and then the rows, each with the first of the next
    /// repetition at its end.
    pub fn numbers(&self) -> Vec<f32> {
        let next = |one: &f32| one + 1.0;
        let columns = self.columns.iter().copied();
        let columns = columns.chain(self.columns.first().map(next));
        let rows = self.rows.iter().flatten().copied();
        let again = self.rows.first().into_iter().flatten().map(next);
        columns.chain(rows).chain(again).collect()
    }
}

/// How the picture of a surface is taken apart, in one word: whoever draws
/// has a shader for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// It is not.
    Still,
    /// Copies that fade into each other.
    Free,
    /// Course by course.
    Courses,
    /// Tile by tile.
    Tiles,
}

/// What is true of a surface, a bit each, in [`Card::list`].
pub mod bit {
    /// The courses are not all as high: where each begins, how high it is.
    pub const UNEVEN: u32 = 1;
    /// There is one course only.
    pub const ONE: u32 = 2;
    /// The cuts stay on the grid of the joints.
    pub const FIXED: u32 = 4;
    /// A course may take the stones of another.
    pub const SHUFFLED: u32 = 8;
    /// The courses run up the picture.
    pub const UPRIGHT: u32 = 16;
    /// The copies may be turned.
    pub const TURNS: u32 = 32;
    /// From afar it is as dark everywhere.
    pub const LEVELLED: u32 = 64;
}

/// A [`Weave`] as plain numbers, for a shader: the same for every engine.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// Which shader.
    pub kind: Kind,
    /// How far the tone strays, over metres and over tens of metres; how
    /// much dirt there is; how many metres the picture covers.
    pub tone: [f32; 4],
    /// The colour of the dirt, and 1 if it runs down.
    pub dirt: [f32; 4],
    /// Free: how many patches in a repetition. Courses: how many, where the
    /// first begins, how long a stretch is, how long it fades. Tiles: how far
    /// each strays in tone.
    pub way: [f32; 4],
    /// Courses: how many are alike, how many joints each has. Then the
    /// [`bit`]s.
    pub list: [u32; 3],
    /// See [`Courses::numbers`] and [`Tiles::numbers`].
    pub numbers: Vec<f32>,
}

impl Courses {
    fn card(&self) -> ([f32; 4], [u32; 3]) {
        let (phase, mut bits) = match &self.rows {
            Rows::Even { phase, .. } => (*phase, 0),
            Rows::Uneven(_) => (0.0, bit::UNEVEN),
            Rows::One => (0.0, bit::ONE),
        };
        let (every, fades) = match &self.cuts {
            Cuts::Soft { every, fades } => (*every, *fades),
            Cuts::Joints { every, fixed, .. } => {
                bits |= if *fixed { bit::FIXED } else { 0 };
                (*every, 0.0)
            }
        };
        bits |= if self.shuffled { bit::SHUFFLED } else { 0 };
        bits |= if self.upright { bit::UPRIGHT } else { 0 };
        let [alike, joints] = self.strides().map(|stride| stride as u32);
        (
            [self.count() as f32, phase, every, fades],
            [alike, joints, bits],
        )
    }
}

impl Weave {
    /// As numbers, for a picture that covers so many metres.
    pub fn card(&self, side: f32) -> Card {
        let (kind, way, list, numbers) = match &self.way {
            Way::Still => (Kind::Still, [0.0; 4], [0; 3], Vec::new()),
            Way::Free { wide, turns } => (
                Kind::Free,
                [*wide, 0.0, 0.0, 0.0],
                [0, 0, if *turns { bit::TURNS } else { 0 }],
                Vec::new(),
            ),
            Way::Courses(courses) => {
                let (way, list) = courses.card();
                (Kind::Courses, way, list, courses.numbers())
            }
            Way::Tiles(tiles) => (
                Kind::Tiles,
                [tiles.own, 0.0, 0.0, 0.0],
                [0; 3],
                tiles.numbers(),
            ),
        };
        let [alike, joints, bits] = list;
        let bits = bits | if self.levelled { bit::LEVELLED } else { 0 };
        let (strength, dirt) = self.worn.map_or((0.0, [1.0, 1.0, 1.0, 0.0]), |worn| {
            let [red, green, blue] = worn.dirt;
            (
                worn.strength,
                [red, green, blue, f32::from(u8::from(worn.runs))],
            )
        });
        Card {
            kind,
            tone: [self.tone, self.patches, strength, side.max(0.01)],
            dirt,
            way,
            list: [alike, joints, bits],
            numbers,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_of_the_courses_are_where_a_shader_looks_for_them() {
        let way = Courses::new(
            Rows::Uneven(vec![0.1, 0.5]),
            Cuts::Joints {
                every: 1.0,
                at: vec![vec![0.2, 0.7], vec![0.3]],
                fixed: false,
            },
            true,
            true,
        );
        let weave = Weave {
            way: Way::Courses(way.expect("courses")),
            tone: 0.08,
            patches: 0.0,
            levelled: false,
            worn: Some(Worn {
                strength: 0.28,
                runs: true,
                dirt: Worn::DIRT,
            }),
        };
        let card = weave.card(3.0);
        assert_eq!((card.kind, card.way), (Kind::Courses, [2.0, 0.0, 1.0, 0.0]));
        let bits = bit::UNEVEN | bit::SHUFFLED | bit::UPRIGHT;
        assert_eq!(card.list, [1, 2, bits]);
        // Two lines, two heights, one alike each, two joints each.
        let numbers = [0.1, 0.5, 0.4, 0.6, 0.0, 1.0, 0.2, 0.7, 0.3, 0.3];
        assert_eq!(card.numbers, numbers);
        assert_eq!((card.tone[3], card.dirt[3]), (3.0, 1.0));
    }

    fn stones(lines: &[f32], joints: usize) -> Result<Courses, WeaveError> {
        Courses::new(
            Rows::Uneven(lines.to_vec()),
            Cuts::Joints {
                every: 1.0,
                at: vec![vec![0.2, 0.7]; joints],
                fixed: false,
            },
            true,
            false,
        )
    }

    #[test]
    fn a_course_takes_stones_only_from_those_as_high() {
        // Three courses: 0.3, 0.32 and 0.38 high.
        let courses = stones(&[0.0, 0.3, 0.62], 3).expect("courses");
        assert_eq!(Courses::alike(&[0.0, 0.3, 0.62]), [[0, 1], [0, 1], [2, 2]]);
        assert_eq!(courses.strides(), [2, 2]);
        let numbers = courses.numbers();
        assert_eq!(numbers.len(), 3 + 3 + 3 * 2 + 3 * 2);
        assert!(
            (numbers[5] - 0.38).abs() < 1e-6,
            "the last closes the picture"
        );
    }

    #[test]
    fn measures_that_are_not_of_a_picture_are_refused() {
        assert_eq!(stones(&[0.3, 0.1], 2), Err(WeaveError::Rows));
        assert_eq!(stones(&[0.1, 1.3], 2), Err(WeaveError::Rows));
        assert_eq!(stones(&[0.1, 0.5], 3), Err(WeaveError::Cuts));
        let soft = Cuts::Soft {
            every: 1.3,
            fades: 0.0,
        };
        let rows = Rows::Even {
            count: 30,
            phase: 0.0,
        };
        assert_eq!(Courses::new(rows, soft, true, false), Err(WeaveError::Cuts));
        let short = Tiles::new(vec![0.1; 4], vec![vec![0.1; 11]; 6], 0.1);
        assert_eq!(short, Err(WeaveError::Tiles));
    }

    #[test]
    fn the_last_tile_ends_where_the_first_begins_again() {
        let columns: Vec<f32> = (0..11).map(|at| at as f32 / 11.0 + 0.01).collect();
        let rows: Vec<Vec<f32>> = (0..6).map(|at| vec![at as f32 / 6.0 + 0.02; 11]).collect();
        let tiles = Tiles::new(columns, rows, 0.1).expect("tiles");
        let numbers = tiles.numbers();
        assert_eq!(numbers.len(), 12 + 77);
        assert!((numbers[11] - 1.01).abs() < 1e-6 && (numbers[88] - 1.02).abs() < 1e-6);
    }
}
