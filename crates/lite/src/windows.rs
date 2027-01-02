//! The zip of the game for Windows, as somebody sends it: what it says of
//! itself. Nothing in it is run, and nothing is written anywhere.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::package::{PackageError, inflate, names};

/// The program, in the one folder of the zip or at its top.
const PROGRAM: &str = "Ariminum.exe";
/// What it says of itself. The first ones had none.
const SHEET: &str = "versione.json";
const LONGEST_SHEET: u64 = 1 << 20;
/// Every game read this format of the map until one said another.
const FIRST: u32 = 1;

/// What a game for Windows is, in the words of its sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    /// Its version.
    #[serde(default)]
    pub versione: String,
    /// The commit it was made from.
    #[serde(default)]
    pub commit: String,
    /// When it was made: `2027-01-02T01:31`.
    #[serde(default)]
    pub data: String,
    /// The format of the package of the map it reads.
    #[serde(default = "first")]
    pub formato_mappa: u32,
}

fn first() -> u32 {
    FIRST
}

/// Looks into a zip: is it the game, and which one?
pub fn look(zip: &Path) -> Result<Game, PackageError> {
    let file = File::open(zip).map_err(|problem| PackageError::File {
        file: zip.to_owned(),
        problem,
    })?;
    let mut zip = ZipArchive::new(file)?;
    let found = names(&zip, PROGRAM)?;
    let program = *found.get(PROGRAM).ok_or(PackageError::NotTheGame)?;
    let made = {
        let mut program = zip.by_index(program)?;
        let mut start = [0; 2];
        let read = program.read_exact(&mut start);
        if read.is_err() || &start != b"MZ" {
            return Err(PackageError::NotTheGame);
        }
        program.last_modified().map_or_else(String::new, |at| {
            format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}",
                at.year(),
                at.month(),
                at.day(),
                at.hour(),
                at.minute()
            )
        })
    };
    let mut game = match found.get(SHEET) {
        Some(at) => serde_json::from_slice(&inflate(&mut zip, *at, SHEET, LONGEST_SHEET)?)
            .map_err(PackageError::GameSheet)?,
        None => Game {
            versione: String::new(),
            commit: String::new(),
            data: String::new(),
            formato_mappa: FIRST,
        },
    };
    if game.data.is_empty() {
        game.data = made;
    }
    Ok(game)
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::PathBuf;

    use zip::write::SimpleFileOptions;
    use zip::{DateTime, ZipWriter};

    use super::*;

    fn zip(name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("gioco-{name}-{}.zip", std::process::id()));
        let mut zip = ZipWriter::new(File::create(&path).expect("a file"));
        let at = DateTime::from_date_and_time(2027, 1, 2, 1, 30, 0).expect("a moment");
        let plain = SimpleFileOptions::default().last_modified_time(at);
        for (name, bytes) in files {
            zip.start_file(*name, plain).expect("a name");
            zip.write_all(bytes).expect("written");
        }
        zip.finish().expect("a zip");
        path
    }

    #[test]
    fn a_game_says_which_it_is_or_at_least_when_it_was_made() {
        let sheet = br#"{"versione":"0.2.0","commit":"abc1234","data":"2027-02-03T10:00","formato_mappa":2}"#;
        let told = zip(
            "detto",
            &[
                ("Ariminum/Ariminum.exe", b"MZ.."),
                ("Ariminum/versione.json", sheet),
            ],
        );
        let game = look(&told).expect("the game");
        assert_eq!((game.versione.as_str(), game.formato_mappa), ("0.2.0", 2));
        assert_eq!(game.data, "2027-02-03T10:00");
        let silent = zip("muto", &[("Ariminum/Ariminum.exe", b"MZ..")]);
        let game = look(&silent).expect("the game");
        assert_eq!((game.versione.as_str(), game.formato_mappa), ("", 1));
        assert_eq!(game.data, "2027-01-02T01:30");
        for path in [told, silent] {
            std::fs::remove_file(path).expect("cleaned");
        }
    }

    #[test]
    fn what_is_not_the_game_says_so() {
        for (name, files) in [
            ("mappa", &[("rimini-mappa/pacchetto.json", &b"{}"[..])][..]),
            ("finto", &[("Ariminum/Ariminum.exe", b"#!/bin/sh")]),
            ("vuoto", &[("Ariminum/Ariminum.exe", b"")]),
        ] {
            let path = zip(name, files);
            let got = look(&path);
            assert!(
                matches!(got, Err(PackageError::NotTheGame)),
                "{name}: {got:?}"
            );
            std::fs::remove_file(path).expect("cleaned");
        }
        let odd = zip(
            "strano",
            &[("Ariminum.exe", b"MZ"), ("versione.json", b"{")],
        );
        assert!(matches!(look(&odd), Err(PackageError::GameSheet(_))));
        std::fs::remove_file(odd).expect("cleaned");
    }
}
