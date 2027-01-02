//! The maps on the disk, and the preparation of a new one.
//!
//! What the administrator sends is written in a folder of ours as it comes,
//! then another program (`cuoci`, of `game-lite`) checks it and prepares it,
//! with little priority: if it fell, this one would not. Only when all of it
//! is ready does the map change, by writing one small file.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::{Duration, Instant};

use ariminum_core::maps::{Card, Kept, MapId, Maps};
use ariminum_core::ports::Outside;
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};

use crate::book;

/// The sheet of a prepared map.
const SHEET: &str = "citta.json";
/// The package a map was prepared from, as it came: in the folder of the map,
/// and it goes with it. Maps sent before 0.3.0 have none.
pub const ORIGINAL: &str = "originale.zip";
/// Longest zip that is taken.
pub const LONGEST: u64 = 2 << 30;
/// Room a prepared map may need beside its zip, and what is left to others.
const ROOM: u64 = 1 << 30;
/// Longer than this and something is wrong.
const PATIENCE: Duration = Duration::from_mins(45);

/// What is going on with a new map.
#[derive(Debug, Clone, PartialEq)]
pub enum Work {
    /// Nothing.
    Idle,
    /// It is coming: bytes here, and all of them.
    Coming(u64, u64),
    /// It is being prepared: words, and which part is done if it is known.
    Preparing(String, Option<f32>),
    /// The last one is in use; what was said of it.
    Done(String),
    /// The last one was not taken, and why.
    Failed(String),
}

impl Work {
    fn is_busy(&self) -> bool {
        matches!(self, Self::Coming(..) | Self::Preparing(..))
    }
}

/// Why something that is being sent does not come.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SendError {
    /// Another is being prepared.
    #[error("c'è già un caricamento in corso: aspetta che finisca, o annullalo")]
    Busy,
    /// It does not say how long it is, or is longer than this, in megabytes.
    #[error("il file può pesare al massimo {0} MB")]
    TooLong(u64),
    /// The disk is nearly full.
    #[error("sul disco servono {needed} MB liberi, e ce ne sono {free}")]
    NoRoom {
        /// Megabytes.
        needed: u64,
        /// Megabytes.
        free: u64,
    },
    /// It stopped half way, or cannot be written.
    #[error("il caricamento si è interrotto: {0}")]
    Broken(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CardLine {
    commit: String,
    data: String,
    versione: u32,
    /// Lines written before this was known are of packages of the first.
    #[serde(default = "first")]
    pacchetto: u32,
    zone: usize,
    byte: u64,
}

fn first() -> u32 {
    1
}

impl From<&Card> for CardLine {
    fn from(card: &Card) -> Self {
        Self {
            commit: card.commit.clone(),
            data: card.date.clone(),
            versione: card.version,
            pacchetto: card.package,
            zone: card.zones,
            byte: card.bytes,
        }
    }
}

impl From<CardLine> for Card {
    fn from(line: CardLine) -> Self {
        Self {
            commit: line.commit,
            date: line.data,
            version: line.versione,
            package: line.pacchetto,
            zones: line.zone,
            bytes: line.byte,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct KeptLine {
    cartella: String,
    caricata: u64,
    mappa: CardLine,
}

/// The map of the game, where the others have the name of their folder.
const OF_THE_GAME: &str = "gioco";

/// The name of a map, for the file and for the page.
pub fn name_of(map: &MapId) -> String {
    match map {
        MapId::OfTheGame => OF_THE_GAME.to_owned(),
        MapId::Sent(folder) => folder.clone(),
    }
}

/// The map of a name; whether it is there is another matter.
pub fn map_of(name: &str) -> MapId {
    if name == OF_THE_GAME {
        MapId::OfTheGame
    } else {
        MapId::Sent(name.to_owned())
    }
}

/// The file that says which map is in use.
#[derive(Debug, Serialize, Deserialize)]
struct Ledger {
    in_uso: String,
    prima: Option<String>,
    mappa_del_gioco: CardLine,
    caricate: Vec<KeptLine>,
}

impl Ledger {
    fn of(maps: &Maps) -> Self {
        Self {
            in_uso: name_of(maps.using()),
            prima: maps.before().map(name_of),
            mappa_del_gioco: maps.of_the_game().into(),
            caricate: maps
                .kept()
                .iter()
                .map(|kept| KeptLine {
                    cartella: kept.folder.clone(),
                    caricata: kept.sent,
                    mappa: (&kept.card).into(),
                })
                .collect(),
        }
    }
}

/// What the sheet of a prepared map says, for who does not know the rest.
#[derive(Debug, Deserialize)]
struct Told {
    version: u32,
    #[serde(default = "first")]
    package: u32,
    commit: String,
    date: String,
    credits: String,
    zones: Vec<ToldZone>,
}

#[derive(Debug, Deserialize)]
struct ToldZone {
    file: ToldFile,
}

#[derive(Debug, Deserialize)]
struct ToldFile {
    name: String,
}

/// Reads the sheet of a prepared map, and sees that its zones are there.
fn card_of(folder: &Path) -> Result<Card, Outside> {
    let sheet = folder.join(format!("{SHEET}.gz"));
    let told =
        |problem: &dyn core::fmt::Display| Outside(format!("{}: {problem}", sheet.display()));
    let file = File::open(&sheet).map_err(|problem| told(&problem))?;
    let index: Told = serde_json::from_reader(BufReader::new(GzDecoder::new(file)))
        .map_err(|problem| told(&problem))?;
    let here = |zone: &ToldZone| folder.join(format!("{}.gz", zone.file.name)).is_file();
    if index.zones.is_empty() || index.credits.trim().is_empty() || !index.zones.iter().all(here) {
        return Err(told(&"la mappa preparata non è completa"));
    }
    Ok(Card {
        commit: index.commit,
        date: index.date,
        version: index.version,
        package: index.package,
        zones: index.zones.len(),
        bytes: weight(folder),
    })
}

/// Bytes of the files of a folder.
fn weight(folder: &Path) -> u64 {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    files
        .filter_map(|file| file.metadata().ok())
        .map(|facts| facts.len())
        .sum()
}

/// Bytes free on the disk of a folder, for who is not the administrator.
pub fn free_room(folder: &Path) -> Option<u64> {
    let facts = rustix::fs::statvfs(folder).ok()?;
    Some(facts.f_bavail.saturating_mul(facts.f_frsize))
}

/// Where things are.
#[derive(Debug, Clone)]
pub struct Places {
    /// The map that came with the game, prepared.
    pub of_the_game: PathBuf,
    /// Our folder: `mappe.json`, and a folder for each map that was sent.
    pub data: PathBuf,
    /// The program that prepares them.
    pub cook: PathBuf,
}

#[derive(Debug)]
struct Shared {
    places: Places,
    maps: RwLock<Maps>,
    work: Mutex<Work>,
    cook: Mutex<Option<Child>>,
}

/// See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Workshop(Arc<Shared>);

impl Workshop {
    /// Looks at what there is; what was left half done goes.
    pub fn open(places: Places) -> Result<Self, Outside> {
        let folder = places.data.join("mappe");
        let wrong = |problem: io::Error| Outside(format!("{}: {problem}", folder.display()));
        std::fs::create_dir_all(&folder).map_err(wrong)?;
        let game = card_of(&places.of_the_game)?;
        let maps = match book::read::<Ledger>(&places.data.join("mappe.json"))? {
            None => Maps::new(game),
            Some(ledger) => {
                let there = |line: &KeptLine| {
                    folder
                        .join(&line.cartella)
                        .join(format!("{SHEET}.gz"))
                        .is_file()
                };
                let kept = ledger.caricate.into_iter().filter(there).map(|line| Kept {
                    folder: line.cartella,
                    card: line.mappa.into(),
                    sent: line.caricata,
                });
                Maps::again(
                    game,
                    &ledger.mappa_del_gioco.into(),
                    kept.collect(),
                    map_of(&ledger.in_uso),
                    ledger.prima.as_deref().map(map_of),
                )
            }
        };
        let workshop = Self(Arc::new(Shared {
            places,
            maps: RwLock::new(maps),
            work: Mutex::new(Work::Idle),
            cook: Mutex::new(None),
        }));
        workshop.write(&workshop.maps())?;
        workshop.sweep();
        Ok(workshop)
    }

    fn folder(&self) -> PathBuf {
        self.0.places.data.join("mappe")
    }

    fn write(&self, maps: &Maps) -> Result<(), Outside> {
        book::write(&self.0.places.data.join("mappe.json"), &Ledger::of(maps))
    }

    /// Everything in our folder that is not a map that is kept.
    fn sweep(&self) {
        let maps = self.maps();
        for entry in std::fs::read_dir(self.folder())
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = entry.file_name();
            if !maps.kept().iter().any(|kept| name == *kept.folder) {
                discard(&entry.path());
            }
        }
    }

    /// The maps there are, as they are now.
    pub fn maps(&self) -> Maps {
        let maps = self.0.maps.read();
        maps.unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Changes them, on the disk and here, or nowhere.
    fn change<T>(&self, how: impl FnOnce(&mut Maps) -> T) -> Result<T, Outside> {
        let mut maps = self.0.maps.write().unwrap_or_else(PoisonError::into_inner);
        let mut next = maps.clone();
        let done = how(&mut next);
        self.write(&next)?;
        *maps = next;
        Ok(done)
    }

    /// Uses another of the maps there are; `false` if it cannot be.
    pub fn choose(&self, map: MapId) -> Result<bool, Outside> {
        self.change(|maps| maps.choose(map))
    }

    /// The folders a file of a map is looked for in: the one in use, then the
    /// others, for who is still playing in them. The sheet is only the one of
    /// the map in use.
    pub fn folders(&self, name: &str) -> Vec<PathBuf> {
        let maps = self.maps();
        let place = |map: &MapId| match map {
            MapId::OfTheGame => self.0.places.of_the_game.clone(),
            MapId::Sent(folder) => self.folder().join(folder),
        };
        let mut folders = vec![place(maps.using())];
        if name != SHEET {
            let sent = maps
                .kept()
                .iter()
                .map(|kept| MapId::Sent(kept.folder.clone()));
            let others = sent.chain([MapId::OfTheGame]);
            folders.extend(
                others
                    .filter(|map| map != maps.using())
                    .map(|map| place(&map)),
            );
        }
        folders
    }

    /// The package a map was prepared from, if it was kept: for who wants to
    /// take it home. The one of the game came already prepared.
    pub fn original(&self, map: &MapId) -> Option<PathBuf> {
        let MapId::Sent(folder) = map else {
            return None;
        };
        let package = self.folder().join(folder).join(ORIGINAL);
        package.is_file().then_some(package)
    }

    /// What is going on.
    pub fn work(&self) -> Work {
        self.at_work().clone()
    }

    fn at_work(&self) -> MutexGuard<'_, Work> {
        self.0.work.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes a zip as it comes, and has it prepared. Gives back the hand as
    /// soon as it is all here: how it goes on, [`work`](Self::work) says.
    pub fn take(
        &self,
        from: &mut dyn Read,
        length: Option<u64>,
        now: u64,
    ) -> Result<(), SendError> {
        let length = length.filter(|length| (1..=LONGEST).contains(length));
        let length = length.ok_or(SendError::TooLong(LONGEST >> 20))?;
        let needed = length.saturating_mul(2).saturating_add(ROOM);
        if let Some(free) = free_room(&self.0.places.data).filter(|free| *free < needed) {
            return Err(SendError::NoRoom {
                needed: needed >> 20,
                free: free >> 20,
            });
        }
        {
            let mut work = self.at_work();
            if work.is_busy() {
                return Err(SendError::Busy);
            }
            *work = Work::Coming(0, length);
        }
        let name = format!("m{now}");
        let zip = self.folder().join(format!("{name}.zip"));
        if let Err(problem) = self.write_down(from, length, &zip) {
            discard(&zip);
            let problem = SendError::Broken(problem.to_string());
            *self.at_work() = Work::Failed(problem.to_string());
            return Err(problem);
        }
        *self.at_work() = Work::Preparing("controllo lo zip".to_owned(), None);
        let workshop = self.clone();
        std::thread::spawn(move || workshop.prepare(&name, &zip, now));
        Ok(())
    }

    fn write_down(&self, from: &mut dyn Read, length: u64, zip: &Path) -> io::Result<()> {
        let mut file = File::create_new(zip)?;
        let mut from = from.take(length);
        let (mut part, mut here) = (vec![0; 1 << 18], 0);
        loop {
            let read = from.read(&mut part)?;
            if read == 0 {
                break;
            }
            file.write_all(&part[..read])?;
            here += read as u64;
            match &mut *self.at_work() {
                Work::Coming(so_far, _) => *so_far = here,
                _ => return Err(io::Error::other("annullato")),
            }
        }
        if here == length {
            file.sync_all()
        } else {
            Err(io::Error::other("ne è arrivata solo una parte"))
        }
    }

    fn prepare(&self, name: &str, zip: &Path, now: u64) {
        let half = self.folder().join(format!("{name}.meta"));
        let inner = half.with_extension("dentro");
        let done = self.cook(zip, &half, &inner).and_then(|words| {
            // The package itself, and not the zip it came in.
            let package = if inner.is_file() { &inner } else { zip };
            self.accept(name, &half, package, now).map(|()| words)
        });
        for left in [zip, &half, &inner] {
            discard(left);
        }
        let mut work = self.at_work();
        *work = match done {
            Ok(words) => Work::Done(words),
            Err(problem) => {
                eprintln!("mappa nuova non accettata: {problem}");
                Work::Failed(problem)
            }
        };
    }

    /// Has the zip prepared in a folder, by somebody else with no hurry.
    fn cook(&self, zip: &Path, folder: &Path, inner: &Path) -> Result<String, String> {
        let lost = |problem: io::Error| format!("il programma che prepara le mappe: {problem}");
        let mut cook = Command::new("nice")
            .args(["-n", "19"])
            .arg(&self.0.places.cook)
            .args([zip, folder, inner])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(lost)?;
        let (out, err) = (cook.stdout.take(), cook.stderr.take());
        *self.cook_in_hand() = Some(cook);
        // Both are read at once, or the one that is not would fill up.
        let complaint = std::thread::spawn(move || {
            let lines = err.into_iter().flat_map(|err| BufReader::new(err).lines());
            lines
                .map_while(Result::ok)
                .filter(|line| !line.is_empty())
                .last()
        });
        let watch = {
            let workshop = self.clone();
            let from = Instant::now();
            std::thread::spawn(move || workshop.watch(from))
        };
        let mut last = String::new();
        let lines = out.into_iter().flat_map(|out| BufReader::new(out).lines());
        for line in lines.map_while(Result::ok) {
            let (words, part) = progress(&line);
            *self.at_work() = Work::Preparing(words.to_owned(), part);
            line.clone_into(&mut last);
        }
        let complaint = complaint.join().ok().flatten();
        let cook = self.cook_in_hand().take();
        let _ = watch.join();
        let Some(mut cook) = cook else {
            return Err("annullata".to_owned());
        };
        let end = cook.wait().map_err(lost)?;
        if end.success() {
            Ok(last)
        } else if end.code() == Some(1) {
            Err(complaint.unwrap_or_else(|| "non ha detto perché".to_owned()))
        } else {
            // Killed, or fallen: what it said is not for who reads here.
            eprintln!("cuoci: {end}: {complaint:?}");
            Err(
                "la preparazione si è fermata: il pacchetto è strano, o è finita la memoria"
                    .to_owned(),
            )
        }
    }

    fn cook_in_hand(&self) -> MutexGuard<'_, Option<Child>> {
        self.0.cook.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Stops who takes for ever.
    fn watch(&self, from: Instant) {
        while self.cook_in_hand().is_some() {
            if from.elapsed() > PATIENCE {
                self.stop();
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    /// Gives up what is being done; `false` if there is nothing.
    pub fn stop(&self) -> bool {
        let mut work = self.at_work();
        if let Work::Coming(..) = *work {
            // Who is writing finds out at the next piece.
            *work = Work::Failed("annullata".to_owned());
            return true;
        }
        drop(work);
        let cook = self.cook_in_hand().take();
        cook.is_some_and(|mut cook| {
            let _ = cook.kill();
            let _ = cook.wait();
            true
        })
    }

    /// All is ready: it goes in its place, and is the one in use.
    fn accept(&self, name: &str, half: &Path, package: &Path, now: u64) -> Result<(), String> {
        let card = card_of(half).map_err(|problem| problem.to_string())?;
        if card.version != self.maps().of_the_game().version {
            return Err("è preparata per un'altra versione del gioco".to_owned());
        }
        std::fs::rename(package, half.join(ORIGINAL)).map_err(|problem| problem.to_string())?;
        let whole = self.folder().join(name);
        std::fs::rename(half, &whole).map_err(|problem| problem.to_string())?;
        let new = Kept {
            folder: name.to_owned(),
            card,
            sent: now,
        };
        match self.change(|maps| maps.take(new)) {
            Ok(unneeded) => {
                for folder in unneeded {
                    discard(&self.folder().join(folder));
                }
                Ok(())
            }
            Err(problem) => {
                discard(&whole);
                Err(problem.to_string())
            }
        }
    }
}

/// `passo 12 di 170: preparo le zone`: the words, and which part is done.
fn progress(line: &str) -> (&str, Option<f32>) {
    let read = || {
        let (count, words) = line.strip_prefix("passo ")?.split_once(": ")?;
        let (at, of) = count.split_once(" di ")?;
        let (at, of): (f32, f32) = (at.parse().ok()?, of.parse().ok()?);
        (of > 0.0).then(|| (words, Some((at / of).clamp(0.0, 1.0))))
    };
    read().unwrap_or((line, None))
}

/// Throws away a file or a folder of ours, if it is there.
pub fn discard(path: &Path) {
    let gone = if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    if let Err(problem) = gone
        && problem.kind() != io::ErrorKind::NotFound
    {
        eprintln!("{}: {problem}", path.display());
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::os::unix::fs::PermissionsExt;

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::*;

    /// Writes a prepared map of one zone.
    pub(crate) fn prepared(folder: &Path, commit: &str, date: &str) {
        std::fs::create_dir_all(folder).expect("a folder");
        let press = |name: &str, text: &str| {
            let file = File::create(folder.join(name)).expect("a file");
            let mut file = GzEncoder::new(file, Compression::fast());
            file.write_all(text.as_bytes()).expect("written");
            file.finish().expect("written");
        };
        let zone = format!("{commit}.bin");
        press(&format!("{zone}.gz"), commit);
        let sheet = serde_json::json!({
            "version": 1, "commit": commit, "date": date, "credits": "OpenStreetMap",
            "zones": [{"name": "e00n00", "file": {"name": zone, "bytes": 7}}],
        });
        press("citta.json.gz", &sheet.to_string());
    }

    /// A place for the maps, with a program that stands for `cuoci`: the zip
    /// is the name of a prepared folder to copy, or a complaint.
    pub(crate) fn bench(name: &str) -> (Places, PathBuf) {
        let root = std::env::temp_dir().join(format!("ariminum-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        prepared(&root.join("web/dati"), "gioco", "2027-01-01");
        let cook = root.join("cuoci");
        let script = "#!/bin/sh\nif [ \"$1\" = --gioco ]; then read -r da < \"$2\"\n\
                      case \"$da\" in {*) echo \"$da\"; exit;; *) echo \"$da\" >&2; exit 1;; esac; fi\n\
                      grep -q '^dentro' \"$1\" && echo il pacchetto > \"$3\"\necho 'passo 1 di 2: preparo le zone'\nread -r da < \"$1\"\n\
                      case \"$da\" in\n/*) cp -r \"$da\" \"$2\" && echo 'fatto: 7 triangoli';;\n\
                      lento) exec sleep 30;;\n*) echo \"$da\" >&2; exit 1;;\nesac\n";
        std::fs::write(&cook, script).expect("a program");
        let mode = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(&cook, mode).expect("it runs");
        let places = Places {
            of_the_game: root.join("web/dati"),
            data: root.join("dati"),
            cook,
        };
        (places, root)
    }

    fn send(workshop: &Workshop, text: &str, now: u64) -> Result<(), SendError> {
        let length = Some(text.len() as u64);
        workshop.take(&mut text.as_bytes(), length, now)
    }

    fn wait(workshop: &Workshop) -> Work {
        for _ in 0..600 {
            let work = workshop.work();
            if !work.is_busy() {
                return work;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("it never ends: {:?}", workshop.work());
    }

    fn files(workshop: &Workshop) -> Vec<String> {
        let entries = std::fs::read_dir(workshop.folder()).expect("a folder");
        let mut names: Vec<String> = entries
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_map_that_is_sent_is_prepared_used_and_remembered() {
        let (places, root) = bench("officina");
        let workshop = Workshop::open(places.clone()).expect("a workshop");
        assert_eq!(workshop.maps().using(), &MapId::OfTheGame);
        prepared(&root.join("nuova"), "abc", "2027-01-02");
        let text = format!("{}\n", root.join("nuova").display());
        send(&workshop, &text, 10).expect("taken");
        assert_eq!(wait(&workshop), Work::Done("fatto: 7 triangoli".to_owned()));
        assert_eq!(workshop.maps().card().expect("a map").commit, "abc");
        assert_eq!(files(&workshop), ["m10"], "nothing is left about");
        // What was sent can be taken home as it came.
        let sent = MapId::Sent("m10".to_owned());
        let original = workshop.original(&sent).expect("it was kept");
        assert_eq!(std::fs::read_to_string(&original).expect("a zip"), text);
        assert_eq!(workshop.original(&MapId::OfTheGame), None);
        // Of one that came in another zip, the package is what is inside.
        send(&workshop, &format!("{text}dentro\n"), 11).expect("taken");
        wait(&workshop);
        let inner = workshop.original(&MapId::Sent("m11".to_owned()));
        let inner = std::fs::read_to_string(inner.expect("it was kept"));
        assert_eq!(inner.expect("a zip"), "il pacchetto\n");
        // The third takes the place of the first, that goes with its package.
        send(&workshop, &text, 12).expect("taken");
        wait(&workshop);
        assert!(!original.exists() && workshop.original(&sent).is_none());
        assert_eq!(files(&workshop), ["m11", "m12"]);
        // Who was playing in the other still finds its zones; the sheet is new.
        assert_eq!(workshop.folders("gioco.bin").len(), 3);
        assert_eq!(workshop.folders("citta.json").len(), 1);

        // Started again, it is still the one.
        let again = Workshop::open(places.clone()).expect("a workshop");
        assert_eq!(again.maps().using(), &MapId::Sent("m12".to_owned()));
        assert!(again.choose(MapId::OfTheGame).expect("written"));
        assert_eq!(again.maps().before(), Some(&MapId::Sent("m12".to_owned())));

        // An update of the game with a newer map.
        assert!(
            again
                .choose(MapId::Sent("m12".to_owned()))
                .expect("written")
        );
        prepared(&places.of_the_game, "gioco2", "2027-03-01");
        let updated = Workshop::open(places).expect("a workshop");
        assert_eq!(updated.maps().using(), &MapId::OfTheGame);
        assert_eq!(
            files(&updated),
            ["m11", "m12"],
            "the one that was sent stays"
        );
        std::fs::remove_dir_all(&root).expect("cleaned");
    }

    #[test]
    fn a_map_that_is_not_one_changes_nothing() {
        let (places, root) = bench("rotta");
        let workshop = Workshop::open(places).expect("a workshop");
        send(&workshop, "lo zip è rovinato\n", 10).expect("it came");
        assert_eq!(
            wait(&workshop),
            Work::Failed("lo zip è rovinato".to_owned())
        );
        // Prepared, but not whole.
        let half = root.join("monca");
        prepared(&half, "abc", "2027-01-02");
        std::fs::remove_file(half.join("abc.bin.gz")).expect("a zone less");
        send(&workshop, &format!("{}\n", half.display()), 11).expect("it came");
        assert!(matches!(wait(&workshop), Work::Failed(why) if why.contains("non è completa")));
        assert_eq!(workshop.maps().using(), &MapId::OfTheGame);
        assert_eq!(files(&workshop), [] as [String; 0]);
        std::fs::remove_dir_all(&root).expect("cleaned");
    }

    #[test]
    fn what_is_too_long_or_stops_half_way_is_not_taken() {
        let (places, root) = bench("lunga");
        let workshop = Workshop::open(places).expect("a workshop");
        let mut none = io::empty();
        for length in [None, Some(0), Some(LONGEST + 1)] {
            let taken = workshop.take(&mut none, length, 1);
            assert!(matches!(taken, Err(SendError::TooLong(_))), "{taken:?}");
        }
        let cut = workshop.take(&mut "poco".as_bytes(), Some(100), 2);
        assert!(matches!(cut, Err(SendError::Broken(_))), "{cut:?}");
        assert_eq!(files(&workshop), [] as [String; 0]);
        std::fs::remove_dir_all(&root).expect("cleaned");
    }

    #[test]
    fn one_at_a_time_and_one_can_give_up() {
        let (places, root) = bench("annulla");
        let workshop = Workshop::open(places).expect("a workshop");
        assert!(!workshop.stop(), "there is nothing to stop");
        send(&workshop, "lento\n", 10).expect("it came");
        assert_eq!(send(&workshop, "altro\n", 11), Err(SendError::Busy));
        while !workshop.stop() {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(wait(&workshop), Work::Failed("annullata".to_owned()));
        assert_eq!(files(&workshop), [] as [String; 0]);
        std::fs::remove_dir_all(&root).expect("cleaned");
    }

    #[test]
    fn what_the_cook_says_is_a_part_and_some_words() {
        assert_eq!(progress("passo 1 di 4: zone"), ("zone", Some(0.25)));
        assert_eq!(progress("provo i luoghi"), ("provo i luoghi", None));
        assert_eq!(progress("passo 1 di 0: x").1, None);
    }
}
