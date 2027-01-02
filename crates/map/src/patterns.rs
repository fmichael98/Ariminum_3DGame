//! `ripetizioni.json`: how each surface is kept from showing that its
//! picture comes back.
//!
//! The rule is of the map, and so are its measures: they are read off the
//! pictures. Until the package brings them they are in `data/ripetizioni.json`,
//! here and nowhere else, with the same names as in the contract.

use std::collections::{BTreeMap, BTreeSet};

use game_app::weave::{Courses, Cuts, Rows, Tiles, Way, Weave, WeaveError, Worn};
use serde::Deserialize;
use serde::de::Error;

/// What the game knows of it by itself.
const KNOWN: &[u8] = include_bytes!("../data/ripetizioni.json");

#[derive(Debug, Deserialize)]
struct File {
    /// Things that are one and whole: nothing of them is moved or toned.
    #[serde(default)]
    interi: BTreeSet<String>,
    superfici: BTreeMap<String, Rule>,
}

/// The rule of a surface, as the contract tells it.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a word of the contract; none of them goes past here"
)]
struct Rule {
    tono: f32,
    cubetti: Option<f32>,
    vissuto: Option<Lived>,
    libera: Option<f32>,
    gira: bool,
    righe: Option<u32>,
    fase: f32,
    linee: Option<Vec<f32>>,
    tratto: f32,
    sfuma: f32,
    giunti: Option<Vec<Vec<f32>>>,
    salta: bool,
    dritti: bool,
    fermi: bool,
    solo: bool,
    pezzo: f32,
    colonne: Option<Vec<f32>>,
    file: Option<Vec<Vec<f32>>>,
}

#[derive(Debug, Deserialize)]
struct Lived {
    forza: f32,
    #[serde(default)]
    cola: bool,
    sporco: Option<[f32; 3]>,
}

impl Rule {
    fn way(self) -> Result<Way, WeaveError> {
        if let (Some(columns), Some(rows)) = (self.colonne, self.file) {
            return Tiles::new(columns, rows, self.pezzo).map(Way::Tiles);
        }
        if let Some(wide) = self.libera {
            return Ok(Way::Free {
                wide,
                turns: self.gira,
            });
        }
        if let Some(part) = self.cubetti {
            return Ok(Way::Cubes { part });
        }
        let rows = match (self.linee, self.righe) {
            _ if self.solo => Rows::One,
            (Some(lines), _) => Rows::Uneven(lines),
            (None, Some(count)) => Rows::Even {
                count,
                phase: self.fase,
            },
            (None, None) => return Ok(Way::Still),
        };
        let cuts = match self.giunti {
            Some(at) => Cuts::Joints {
                every: self.tratto,
                at,
                fixed: self.fermi,
            },
            None => Cuts::Soft {
                every: self.tratto,
                fades: self.sfuma,
            },
        };
        Courses::new(rows, cuts, self.salta, self.dritti).map(Way::Courses)
    }

    fn weave(self) -> Result<Weave, WeaveError> {
        Ok(Weave {
            tone: self.tono,
            worn: self.vissuto.as_ref().map(|lived| Worn {
                strength: lived.forza,
                runs: lived.cola,
                dirt: lived.sporco.unwrap_or(Worn::DIRT),
            }),
            way: self.way()?,
        })
    }
}

/// How every surface is kept from repeating.
#[derive(Debug, Clone, PartialEq)]
pub struct Patterns {
    whole: BTreeSet<String>,
    known: BTreeMap<String, Weave>,
}

impl Patterns {
    /// From the text of a table.
    pub fn read(text: &[u8]) -> Result<Self, serde_json::Error> {
        let file: File = serde_json::from_slice(text)?;
        let known = file.superfici.into_iter().map(|(name, rule)| {
            let weave = rule.weave();
            let weave = weave
                .map_err(|problem| serde_json::Error::custom(format!("«{name}»: {problem}")))?;
            Ok((name, weave))
        });
        Ok(Self {
            known: known.collect::<Result<_, serde_json::Error>>()?,
            whole: file.interi,
        })
    }

    /// What the game knows by itself.
    pub fn known() -> Result<Self, serde_json::Error> {
        Self::read(KNOWN)
    }

    /// How a surface is kept from repeating; nothing for what is one thing.
    pub fn of(&self, name: &str) -> Option<Weave> {
        if self.whole.contains(name) {
            return None;
        }
        Some(self.known.get(name).cloned().unwrap_or_else(Weave::unknown))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_game_knows_is_sound() {
        let patterns = Patterns::known().expect("the table of the game");
        let way = |name: &str| patterns.of(name).expect("a surface").way;
        assert!(matches!(way("roof_tiles"), Way::Tiles(_)));
        assert!(matches!(way("asphalt"), Way::Free { turns: true, .. }));
        assert!(matches!(way("plaster"), Way::Free { turns: false, .. }));
        for laid in ["flagstone", "chevron", "grating"] {
            assert_eq!(way(laid), Way::Still, "{laid} is laid to a pattern");
        }
        assert_eq!(way("porphyry"), Way::Cubes { part: 1.0 });
        let Way::Courses(stone) = way("stone") else {
            panic!("stone is laid in courses");
        };
        assert_eq!((stone.count(), stone.strides()[1]), (7, 5));
        let Way::Courses(granite) = way("granite") else {
            panic!("granite is laid in courses");
        };
        assert!(granite.upright() && !way("sett").eq(&Way::Still));
        // Dirt runs down what stands, not what one walks on.
        let runs = |name: &str| {
            patterns
                .of(name)
                .and_then(|one| one.worn)
                .map(|one| one.runs)
        };
        assert_eq!((runs("brick"), runs("slabs")), (Some(true), Some(false)));
    }

    #[test]
    fn a_window_is_whole_and_the_unknown_only_changes_in_tone() {
        let patterns = Patterns::known().expect("the table of the game");
        assert_eq!(patterns.of("window"), None);
        assert_eq!(patterns.of("moonstone"), Some(Weave::unknown()));
        assert_eq!(Weave::unknown().way, Way::Still);
    }

    #[test]
    fn a_table_that_makes_no_sense_is_refused_by_name() {
        let text =
            br#"{"superfici":{"stone":{"linee":[0.5,0.1],"tratto":1,"giunti":[[0.1],[0.2]]}}}"#;
        let problem = Patterns::read(text).expect_err("out of order").to_string();
        assert!(problem.contains("stone"), "{problem}");
        let more = br#"{"superfici":{"lava":{"tono":0.1,"domani":3}},"fonte":"prova"}"#;
        let patterns = Patterns::read(more).expect("what is not known is left alone");
        assert_eq!(patterns.of("lava").map(|one| one.tone), Some(0.1));
    }
}
