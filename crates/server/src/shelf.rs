//! The game for Windows, to be taken home: the one that came with the
//! application, or a more recent one that the administrator has sent.
//!
//! What is sent is looked at by `cuoci`, like the maps: this program opens no
//! zip. A new one takes its place by writing one small file.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError, RwLock, TryLockError};

use ariminum_core::downloads::{Game, Origin, given};
use ariminum_core::ports::Outside;
use serde::{Deserialize, Serialize};

use crate::book;
use crate::workshop::{SendError, discard, free_room};

/// The sheet beside a game.
const SHEET: &str = "gioco.json";
/// Longest game that is taken.
pub const LONGEST: u64 = 500 << 20;
/// Room left to others on the disk.
const ROOM: u64 = 200 << 20;

/// What `cuoci --gioco` says of a zip, and where it is.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Line {
    #[serde(default)]
    file: String,
    versione: String,
    commit: String,
    data: String,
    formato_mappa: u32,
}

/// A game there is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Here {
    /// What it is.
    pub game: Game,
    /// Its zip.
    pub zip: PathBuf,
    /// How long it is.
    pub bytes: u64,
}

/// Why a game that is sent is not taken.
#[derive(Debug, thiserror::Error)]
pub enum GameError {
    /// It did not come, or there is no room.
    #[error(transparent)]
    Send(#[from] SendError),
    /// It is not one; why, in the words of who looked.
    #[error("{0}")]
    NotAGame(String),
    /// There is a more recent one.
    #[error("è del {sent}, più vecchio di quello che c'è già ({here}): resta quello")]
    Older {
        /// When it was made.
        sent: String,
        /// And the other.
        here: String,
    },
    /// The disk, or the program that looks.
    #[error(transparent)]
    Outside(#[from] Outside),
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct Shelf {
    application: Option<Here>,
    sent: RwLock<Option<Here>>,
    folder: PathBuf,
    cook: PathBuf,
    sending: Mutex<()>,
}

/// The game of a folder, if there is one.
fn read(folder: &Path) -> Result<Option<Here>, Outside> {
    let Some(line) = book::read::<Line>(&folder.join(SHEET))? else {
        return Ok(None);
    };
    let zip = folder.join(&line.file);
    // Without its zip a sheet says nothing.
    let facts = std::fs::metadata(&zip)
        .ok()
        .filter(std::fs::Metadata::is_file);
    Ok(facts.map(|facts| Here {
        game: Game {
            version: line.versione,
            commit: line.commit,
            made: line.data,
            reads: line.formato_mappa,
        },
        zip,
        bytes: facts.len(),
    }))
}

impl Shelf {
    /// Looks at the two: the folder of the application, and ours. One that
    /// was sent and is older by now goes.
    pub fn open(application: &Path, folder: PathBuf, cook: PathBuf) -> Result<Self, Outside> {
        let application = read(application)?;
        let mut sent = read(&folder)?;
        let both = (application.as_ref(), sent.as_ref());
        if given(both.0.map(|one| &one.game), both.1.map(|one| &one.game)) != Some(Origin::Sent) {
            sent = None;
        }
        let shelf = Self {
            application,
            sent: RwLock::new(sent),
            folder,
            cook,
            sending: Mutex::new(()),
        };
        shelf.sweep();
        Ok(shelf)
    }

    /// The one that is given, and where it comes from.
    pub fn game(&self) -> Option<(Here, Origin)> {
        let sent = self.sent.read().unwrap_or_else(PoisonError::into_inner);
        sent.clone()
            .map(|here| (here, Origin::Sent))
            .or_else(|| Some((self.application.clone()?, Origin::Application)))
    }

    /// Everything in our folder that is not the game in use.
    fn sweep(&self) {
        let sent = self.sent.read().unwrap_or_else(PoisonError::into_inner);
        let keep = sent.as_ref().map(|here| here.zip.clone());
        let files = std::fs::read_dir(&self.folder);
        for entry in files.into_iter().flatten().flatten() {
            let path = entry.path();
            let sheet = keep.is_some() && entry.file_name() == SHEET;
            if !sheet && Some(&path) != keep.as_ref() {
                discard(&path);
            }
        }
    }

    /// Takes a zip as it comes; when it gives back the hand, it is the one
    /// that is given, or nothing has changed.
    pub fn take(
        &self,
        from: &mut dyn Read,
        length: Option<u64>,
        now: u64,
    ) -> Result<(), GameError> {
        let _alone = match self.sending.try_lock() {
            Ok(alone) => alone,
            Err(TryLockError::Poisoned(alone)) => alone.into_inner(),
            Err(TryLockError::WouldBlock) => return Err(SendError::Busy.into()),
        };
        let length = length.filter(|length| (1..=LONGEST).contains(length));
        let length = length.ok_or(SendError::TooLong(LONGEST >> 20))?;
        let told = |problem: io::Error| Outside(format!("{}: {problem}", self.folder.display()));
        std::fs::create_dir_all(&self.folder).map_err(told)?;
        let needed = length + ROOM;
        if let Some(free) = free_room(&self.folder).filter(|free| *free < needed) {
            return Err(SendError::NoRoom {
                needed: needed >> 20,
                free: free >> 20,
            }
            .into());
        }
        // Two in the same second are two all the same.
        let mut at = now;
        while self.folder.join(format!("gioco-{at}.zip")).exists() {
            at += 1;
        }
        let name = format!("gioco-{at}.zip");
        let zip = self.folder.join(&name);
        let taken = write_down(from, length, &zip).and_then(|()| self.accept(name, &zip));
        if taken.is_err() {
            discard(&zip);
        }
        self.sweep();
        taken
    }

    fn accept(&self, name: String, zip: &Path) -> Result<(), GameError> {
        let line = Line {
            file: name,
            ..self.look(zip)?
        };
        if let Some((here, _)) = self.game()
            && line.data < here.game.made
        {
            return Err(GameError::Older {
                sent: line.data,
                here: here.game.made,
            });
        }
        book::write(&self.folder.join(SHEET), &line)?;
        *self.sent.write().unwrap_or_else(PoisonError::into_inner) = read(&self.folder)?;
        Ok(())
    }

    /// Has somebody else look into the zip.
    fn look(&self, zip: &Path) -> Result<Line, GameError> {
        let lost = |problem: String| Outside(format!("il programma che guarda gli zip: {problem}"));
        let said = Command::new(&self.cook)
            .arg("--gioco")
            .arg(zip)
            .stdin(Stdio::null())
            .output()
            .map_err(|problem| lost(problem.to_string()))?;
        if said.status.success() {
            return serde_json::from_slice(&said.stdout)
                .map_err(|problem| lost(problem.to_string()).into());
        }
        let why = String::from_utf8_lossy(&said.stderr).into_owned();
        let why = why.lines().rfind(|line| !line.is_empty());
        Err(GameError::NotAGame(
            why.unwrap_or("lo zip non si legge").to_owned(),
        ))
    }
}

fn write_down(from: &mut dyn Read, length: u64, zip: &Path) -> Result<(), GameError> {
    let broken = |problem: io::Error| SendError::Broken(problem.to_string());
    let mut file = File::create_new(zip).map_err(broken)?;
    let here = io::copy(&mut from.take(length), &mut file).map_err(broken)?;
    if here != length {
        let part = "ne è arrivata solo una parte".to_owned();
        return Err(SendError::Broken(part).into());
    }
    file.sync_all().map_err(broken)?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::workshop::tests::bench;

    /// What stands for a zip: what `cuoci` would say of it.
    pub(crate) fn zip(version: &str, made: &str, reads: u32) -> String {
        format!(
            "{{\"versione\":\"{version}\",\"commit\":\"c{version}\",\"data\":\"{made}\",\"formato_mappa\":{reads}}}\n"
        )
    }

    /// Puts a game in the folder of the application.
    pub(crate) fn with_the_application(folder: &Path, version: &str, made: &str) {
        std::fs::create_dir_all(folder).expect("a folder");
        std::fs::write(folder.join("gioco.zip"), format!("il gioco {version}")).expect("a zip");
        let line = Line {
            file: "gioco.zip".to_owned(),
            ..serde_json::from_str(&zip(version, made, 1)).expect("a line")
        };
        book::write(&folder.join(SHEET), &line).expect("written");
    }

    fn send(shelf: &Shelf, text: &str, now: u64) -> Result<(), GameError> {
        shelf.take(&mut text.as_bytes(), Some(text.len() as u64), now)
    }

    fn version(shelf: &Shelf) -> Option<(String, Origin)> {
        shelf.game().map(|(here, from)| (here.game.version, from))
    }

    #[test]
    fn the_most_recent_game_is_given_and_the_others_take_no_room() {
        let (places, root) = bench("scaffale");
        let (application, ours) = (root.join("windows"), places.data.join("windows"));
        let open = || Shelf::open(&application, ours.clone(), places.cook.clone());
        assert_eq!(version(&open().expect("a shelf")), None);
        with_the_application(&application, "1", "2027-01-02T10:00");
        let shelf = open().expect("a shelf");
        let of = |version: &str, from| Some((version.to_owned(), from));
        assert_eq!(version(&shelf), of("1", Origin::Application));

        let older = send(&shelf, &zip("0", "2027-01-01T10:00", 1), 5);
        assert!(matches!(older, Err(GameError::Older { .. })), "{older:?}");
        let other = send(&shelf, "nello zip non c'è Ariminum.exe\n", 6);
        assert!(matches!(other, Err(GameError::NotAGame(why)) if why.contains("Ariminum.exe")));
        let cut = shelf.take(&mut "poco".as_bytes(), Some(100), 7);
        assert!(matches!(cut, Err(GameError::Send(SendError::Broken(_)))));
        let long = shelf.take(&mut io::empty(), Some(LONGEST + 1), 7);
        assert!(matches!(long, Err(GameError::Send(SendError::TooLong(_)))));
        assert_eq!(version(&shelf), of("1", Origin::Application));
        assert_eq!(std::fs::read_dir(&ours).expect("a folder").count(), 0);

        send(&shelf, &zip("2", "2027-01-03T10:00", 1), 8).expect("taken");
        send(&shelf, &zip("3", "2027-01-04T10:00", 2), 9).expect("taken");
        assert_eq!(version(&shelf), of("3", Origin::Sent));
        assert_eq!(std::fs::read_dir(&ours).expect("a folder").count(), 2);
        // Started again it is still that; then an update brings a later one.
        assert_eq!(version(&open().expect("a shelf")), of("3", Origin::Sent));
        with_the_application(&application, "4", "2027-02-01T10:00");
        assert_eq!(
            version(&open().expect("a shelf")),
            of("4", Origin::Application)
        );
        assert_eq!(std::fs::read_dir(&ours).expect("a folder").count(), 0);
        std::fs::remove_dir_all(&root).expect("cleaned");
    }
}
