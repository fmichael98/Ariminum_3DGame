//! What has been worked out of a map once and need not be again: it is put
//! on a shelf, and the next time it is taken from there.
//!
//! A shelf belongs to one map and to one way of writing things: with
//! another map, or another version of the game that writes differently, one
//! begins from an empty one and the old ones are thrown away. What is
//! damaged is as if it were not there: it is worked out again.

use glam::Vec2;

use crate::chart::Chart;
use crate::layers::Lifts;
use crate::ports::{Larder, SourceError};
use crate::scenery::Piece;

/// The way things are written, and how they are worked out: to be raised
/// whenever either changes.
pub const FORMAT: u32 = 2;
/// The first bytes of everything that is kept.
const MARK: [u8; 8] = *b"ARIMINUM";

/// Something that can be put on a shelf.
pub trait Keep: Sized {
    /// What it is called there.
    const NAME: &'static str;
    /// Writes it at the end of some bytes.
    fn pack(&self, out: &mut Vec<u8>);
    /// Reads it; `None` if it does not make sense.
    fn unpack(from: &mut Reader<'_>) -> Option<Self>;
}

/// The shelf of a map.
#[derive(Clone, Copy)]
pub struct Shelf<'a> {
    larder: &'a dyn Larder,
    map: &'a str,
}

impl core::fmt::Debug for Shelf<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("Shelf").field(&self.map).finish()
    }
}

impl<'a> Shelf<'a> {
    /// The shelf of the map with a mark; those of others are thrown away.
    pub fn of(larder: &'a dyn Larder, map: &'a str) -> Self {
        let shelf = Self { larder, map };
        larder.keep_only(&shelf.name());
        shelf
    }

    fn name(&self) -> String {
        format!("{}-{FORMAT}", self.map)
    }

    /// Takes something, if it is there and whole.
    pub fn take<T: Keep>(&self) -> Option<T> {
        let bytes = self.larder.take(&self.name(), T::NAME)?;
        let mut reader = Reader(opened(&bytes)?);
        let found = T::unpack(&mut reader)?;
        reader.0.is_empty().then_some(found)
    }

    /// Puts something there for the next time.
    pub fn put<T: Keep>(&self, what: &T) -> Result<(), SourceError> {
        let mut bytes = vec![0; MARK.len() + 8];
        what.pack(&mut bytes);
        let sum = sum(&bytes[MARK.len() + 8..]);
        bytes[..MARK.len()].copy_from_slice(&MARK);
        bytes[MARK.len()..MARK.len() + 8].copy_from_slice(&sum.to_le_bytes());
        self.larder.put(&self.name(), T::NAME, &bytes)
    }
}

/// What is inside, if the seal is whole.
fn opened(bytes: &[u8]) -> Option<&[u8]> {
    let (mark, rest) = bytes.split_first_chunk::<8>()?;
    let (written, inside) = rest.split_first_chunk::<8>()?;
    (*mark == MARK && u64::from_le_bytes(*written) == sum(inside)).then_some(inside)
}

/// A number that changes with any of the bytes: against a broken disk, not
/// against somebody who wants to deceive.
pub fn sum(bytes: &[u8]) -> u64 {
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let (words, rest) = bytes.as_chunks::<8>();
    let words = words.iter().map(|word| u64::from_le_bytes(*word));
    let rest = rest.iter().map(|byte| u64::from(*byte));
    let begin = 0xcbf2_9ce4_8422_2325 ^ bytes.len() as u64;
    words.chain(rest).fold(begin, |sum, word| {
        let mixed = (sum ^ word).wrapping_mul(PRIME);
        mixed ^ (mixed >> 29)
    })
}

/// Reads numbers one after the other, as long as there are.
#[derive(Debug)]
pub struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn bytes(&mut self, many: usize) -> Option<&'a [u8]> {
        let (now, rest) = self.0.split_at_checked(many)?;
        self.0 = rest;
        Some(now)
    }

    fn number(&mut self) -> Option<u32> {
        let (now, rest) = self.0.split_first_chunk::<4>()?;
        self.0 = rest;
        Some(u32::from_le_bytes(*now))
    }

    fn real(&mut self) -> Option<f32> {
        self.number()
            .map(f32::from_bits)
            .filter(|it| it.is_finite())
    }

    /// How many things follow, each of at least some bytes: never more than
    /// the bytes that are left say.
    fn count(&mut self, each: usize) -> Option<usize> {
        let count = self.number()? as usize;
        (count <= self.0.len() / each.max(1)).then_some(count)
    }
}

fn number(out: &mut Vec<u8>, value: u32) {
    out.extend(value.to_le_bytes());
}

/// The names of the places with room for a match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arenas(pub Vec<String>);

impl Keep for Arenas {
    const NAME: &'static str = "arene";

    fn pack(&self, out: &mut Vec<u8>) {
        number(out, self.0.len() as u32);
        for name in &self.0 {
            number(out, name.len() as u32);
            out.extend(name.as_bytes());
        }
    }

    fn unpack(from: &mut Reader<'_>) -> Option<Self> {
        let count = from.count(4)?;
        let name = |_| {
            let length = from.count(1)?;
            String::from_utf8(from.bytes(length)?.to_vec()).ok()
        };
        (0..count).map(name).collect::<Option<_>>().map(Self)
    }
}

/// Which faces of which pieces are lifted.
#[derive(Debug, Clone, PartialEq)]
pub struct CityLifts(pub Vec<Lifts>);

impl CityLifts {
    /// Whether these can be the lifts of these pieces.
    pub fn fit(&self, pieces: &[Piece]) -> bool {
        self.0.len() == pieces.len()
            && self.0.iter().zip(pieces).all(|(lifts, piece)| {
                let faces = piece.mesh.indices.len() / 3;
                lifts.iter().all(|(face, _)| (*face as usize) < faces)
            })
    }
}

impl Keep for CityLifts {
    const NAME: &'static str = "strati";

    fn pack(&self, out: &mut Vec<u8>) {
        number(out, self.0.len() as u32);
        for lifts in &self.0 {
            number(out, lifts.len() as u32);
            for (face, by) in lifts {
                number(out, *face);
                number(out, by.to_bits());
            }
        }
    }

    fn unpack(from: &mut Reader<'_>) -> Option<Self> {
        let count = from.count(4)?;
        let lifts = |_| {
            let count = from.count(8)?;
            (0..count)
                .map(|_| Some((from.number()?, from.real()?)))
                .collect()
        };
        (0..count).map(lifts).collect::<Option<_>>().map(Self)
    }
}

/// How many equal squares in a row are written as one.
const LONGEST: usize = u16::MAX as usize;

impl Keep for Chart {
    const NAME: &'static str = "pianta";

    fn pack(&self, out: &mut Vec<u8>) {
        let ((columns, rows), corner) = (self.squares(), self.corner());
        number(out, columns as u32);
        number(out, rows as u32);
        for part in [corner.x, corner.y, self.cell()] {
            number(out, part.to_bits());
        }
        let (squares, _) = self.pixels().as_chunks::<4>();
        for same in squares.chunk_by(|one, other| one == other) {
            for run in same.chunks(LONGEST) {
                out.extend((run.len() as u16).to_le_bytes());
                out.extend(run[0]);
            }
        }
    }

    fn unpack(from: &mut Reader<'_>) -> Option<Self> {
        let squares = (from.number()? as usize, from.number()? as usize);
        let corner = Vec2::new(from.real()?, from.real()?);
        let cell = from.real()?;
        let whole = squares.0.checked_mul(squares.1)?;
        let mut pixels: Vec<[u8; 4]> = Vec::new();
        while pixels.len() < whole {
            let [low, high, square @ ..] = *from.bytes(6)?.first_chunk::<6>()?;
            let many = usize::from(u16::from_le_bytes([low, high]));
            if many == 0 || many > whole - pixels.len() {
                return None;
            }
            pixels.resize(pixels.len() + many, square);
        }
        Self::drawn(corner, cell, squares, pixels.into_flattened())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use game_domain::fixtures;

    use super::*;

    /// Shelves in memory.
    #[derive(Default)]
    struct Box(Mutex<BTreeMap<(String, String), Vec<u8>>>);

    impl Larder for Box {
        fn take(&self, shelf: &str, name: &str) -> Option<Vec<u8>> {
            let all = self.0.lock().expect("one at a time");
            all.get(&(shelf.to_owned(), name.to_owned())).cloned()
        }

        fn put(&self, shelf: &str, name: &str, bytes: &[u8]) -> Result<(), SourceError> {
            let place = (shelf.to_owned(), name.to_owned());
            let mut all = self.0.lock().expect("one at a time");
            all.insert(place, bytes.to_vec());
            Ok(())
        }

        fn keep_only(&self, shelf: &str) {
            let mut all = self.0.lock().expect("one at a time");
            all.retain(|(kept, _), _| kept == shelf);
        }
    }

    fn arenas() -> Arenas {
        Arenas(vec![
            "Piazza dell'Oca".to_owned(),
            "Il ponte · là".to_owned(),
        ])
    }

    #[test]
    fn what_is_put_there_is_found_as_it_was() {
        let larder = Box::default();
        let shelf = Shelf::of(&larder, "a");
        assert_eq!(shelf.take::<Arenas>(), None);
        let lifts = CityLifts(vec![vec![(3, 0.002), (9, 0.006)], Vec::new()]);
        let chart = Chart::of(&fixtures::world());
        shelf.put(&arenas()).expect("put");
        shelf.put(&lifts).expect("put");
        shelf.put(&chart).expect("put");
        assert_eq!(shelf.take::<Arenas>(), Some(arenas()));
        assert_eq!(shelf.take::<CityLifts>(), Some(lifts));
        assert_eq!(shelf.take::<Chart>(), Some(chart));
    }

    #[test]
    fn with_another_map_one_begins_again() {
        let larder = Box::default();
        Shelf::of(&larder, "a").put(&arenas()).expect("put");
        assert!(Shelf::of(&larder, "b").take::<Arenas>().is_none());
        assert!(larder.0.lock().expect("one at a time").is_empty());
    }

    #[test]
    fn what_is_damaged_is_as_if_it_were_not_there() {
        let larder = Box::default();
        let shelf = Shelf::of(&larder, "a");
        let chart = Chart::of(&fixtures::world());
        shelf.put(&chart).expect("put");
        let whole = larder.take(&shelf.name(), Chart::NAME).expect("there");
        for length in [0, 3, 15, 16, 30, whole.len() / 2, whole.len() - 1] {
            larder
                .put(&shelf.name(), Chart::NAME, &whole[..length])
                .expect("put");
            assert_eq!(shelf.take::<Chart>(), None, "{length} bytes");
        }
        for place in [0, 9, 17, 40, whole.len() - 1] {
            let mut broken = whole.clone();
            broken[place] ^= 4;
            larder
                .put(&shelf.name(), Chart::NAME, &broken)
                .expect("put");
            assert_eq!(shelf.take::<Chart>(), None, "byte {place}");
        }
        // Even with a good seal, numbers that make no sense are refused.
        let mut lies = Vec::new();
        number(&mut lies, u32::MAX);
        assert_eq!(Arenas::unpack(&mut Reader(&lies)), None);
        assert_eq!(CityLifts::unpack(&mut Reader(&lies)), None);
        number(&mut lies, u32::MAX);
        assert_eq!(Chart::unpack(&mut Reader(&lies)), None);
    }

    #[test]
    fn lifts_of_another_city_do_not_fit() {
        let lifts = CityLifts(vec![vec![(3, 0.002)]]);
        assert!(!lifts.fit(&[]));
    }
}
