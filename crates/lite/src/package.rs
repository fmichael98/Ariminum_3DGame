//! The package of the map, from a folder or from the zip somebody has sent.
//!
//! A zip is not trusted. Of the names inside it only the ones of the contract
//! are looked for, and none is ever used to write a file; what is read is
//! never longer than what the package itself declares, and has to have the
//! print (SHA-256) that `pacchetto.json` says.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};
use thiserror::Error;
use zip::ZipArchive;
use zip::result::ZipError;

/// The version of the package we read.
pub const FORMAT: u32 = game_map::package::FORMAT;
/// The sheet of the package.
const SHEET: &str = "pacchetto.json";
/// Longest sheet, and longest list of prints.
const LONGEST_SHEET: u64 = 16 << 20;
/// Longest file: three times the widest city there is.
pub const LONGEST_FILE: u64 = 3 << 30;
/// Names in a zip, at most: a package has a dozen.
const MOST_NAMES: usize = 2000;

/// Why something is not a package we take.
#[derive(Debug, Error)]
pub enum PackageError {
    /// It cannot be read or written.
    #[error("{}: {problem}", file.display())]
    File {
        /// Which.
        file: PathBuf,
        /// Why.
        problem: io::Error,
    },
    /// It is not a zip.
    #[error("lo zip non si legge: {0}")]
    Zip(#[from] ZipError),
    /// It is a zip of something else.
    #[error("nello zip non c'è pacchetto.json: non è il pacchetto della mappa")]
    NotAPackage,
    /// It is not the game for Windows.
    #[error("nello zip non c'è Ariminum.exe: non è il gioco per Windows")]
    NotTheGame,
    /// What the game says of itself cannot be read.
    #[error("versione.json: {0}")]
    GameSheet(serde_json::Error),
    /// Two files with one name: who reads one and who checks the other.
    #[error("nello zip «{0}» c'è due volte")]
    Twice(String),
    /// More files than a package has.
    #[error("nello zip ci sono troppi file")]
    TooMany,
    /// The sheet is not what the contract says.
    #[error("pacchetto.json: {0}")]
    Sheet(#[from] serde_json::Error),
    /// It is of another version.
    #[error("il pacchetto ha il formato {0}, qui si legge il {FORMAT}")]
    Format(u32),
    /// A file is missing, or the sheet does not know it.
    #[error("nel pacchetto manca «{0}»")]
    Missing(String),
    /// A file is longer than anything a map has.
    #[error("«{0}» è troppo grande")]
    TooLong(String),
    /// A file is not the one of the sheet.
    #[error("«{0}» non è quello che dice il pacchetto: il file è rovinato o incompleto")]
    Wrong(String),
}

#[derive(Debug, Deserialize)]
struct Listed {
    nome: String,
    byte: u64,
    sha256: String,
}

#[derive(Debug, Deserialize)]
struct Drawn {
    #[serde(default)]
    lato_texture_pixel: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct Sheet {
    formato: u32,
    #[serde(default)]
    commit: String,
    /// Younger than the format.
    #[serde(default)]
    ramo: String,
    #[serde(default)]
    data: String,
    #[serde(default)]
    citta: Option<Drawn>,
    #[serde(default)]
    file: Vec<Listed>,
}

#[derive(Debug)]
enum Source {
    Folder(PathBuf),
    /// Each file by its name, and its place in the zip.
    Zip(Box<ZipArchive<File>>, BTreeMap<String, usize>),
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct Package {
    source: Source,
    sheet: Sheet,
}

fn trouble(file: &Path) -> impl Fn(io::Error) -> PackageError + '_ {
    |problem| PackageError::File {
        file: file.to_owned(),
        problem,
    }
}

/// The names in a zip that are at its top, or in the one folder it has: the
/// one with the file called `mark`.
pub(crate) fn names(
    zip: &ZipArchive<File>,
    mark: &str,
) -> Result<BTreeMap<String, usize>, PackageError> {
    if zip.len() > MOST_NAMES {
        return Err(PackageError::TooMany);
    }
    let mut found = BTreeMap::new();
    let mut folders = BTreeMap::new();
    for at in 0..zip.len() {
        let Some(path) = zip.name_for_index(at) else {
            continue;
        };
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        if name.is_empty() || folder.contains('/') {
            continue;
        }
        if found
            .insert((folder.to_owned(), name.to_owned()), at)
            .is_some()
        {
            return Err(PackageError::Twice(name.to_owned()));
        }
        *folders.entry(folder.to_owned()).or_insert(0) += 1;
    }
    // The folder of that file, if there is one; the fullest, otherwise.
    let with_sheet = found.keys().find(|(_, name)| name == mark);
    let folder = with_sheet.map(|(folder, _)| folder.clone()).or_else(|| {
        let fullest = folders.iter().max_by_key(|(_, files)| **files);
        fullest.map(|(folder, _)| folder.clone())
    });
    let ours = found
        .into_iter()
        .filter(|((of, _), _)| Some(of) == folder.as_ref())
        .map(|((_, name), at)| (name, at));
    Ok(ours.collect())
}

/// Reads a file of a zip, which says how long it is; no more than `longest`.
pub(crate) fn inflate(
    zip: &mut ZipArchive<File>,
    at: usize,
    name: &str,
    longest: u64,
) -> Result<Vec<u8>, PackageError> {
    let file = zip.by_index(at)?;
    let length = file.size();
    if length > longest {
        return Err(PackageError::TooLong(name.to_owned()));
    }
    let wrong = || PackageError::Wrong(name.to_owned());
    let mut bytes = Vec::with_capacity(usize::try_from(length).map_err(|_| wrong())?);
    // One more than it says: who lies about the length is found out there.
    let read = file.take(length + 1).read_to_end(&mut bytes);
    read.map_err(|_| wrong())?;
    if bytes.len() as u64 == length {
        Ok(bytes)
    } else {
        Err(wrong())
    }
}

fn print_of(bytes: &[u8]) -> String {
    hexadecimal(&Sha256::digest(bytes))
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 15])
        .filter_map(|digit| char::from_digit(digit.into(), 16))
        .collect()
}

/// What comes down from GitHub is a zip with the zip of the map inside, and
/// its print beside it: the inner one goes in `aside`, if its print is right.
fn unwrapped(
    zip: &mut ZipArchive<File>,
    names: &BTreeMap<String, usize>,
    aside: &Path,
) -> Result<Option<File>, PackageError> {
    let mut inner = names.iter().filter(|(name, _)| is_zip(name));
    let (Some((name, at)), None) = (inner.next(), inner.next()) else {
        return Ok(None);
    };
    let wrong = || PackageError::Wrong(name.clone());
    let told = match names.get(&format!("{name}.sha256")) {
        Some(at) => {
            let text = inflate(zip, *at, name, LONGEST_SHEET)?;
            let text = String::from_utf8_lossy(&text).into_owned();
            Some(text.split_whitespace().next().unwrap_or("").to_lowercase())
        }
        None => None,
    };
    let from = zip.by_index(*at)?;
    let length = from.size();
    if length > LONGEST_FILE {
        return Err(PackageError::TooLong(name.clone()));
    }
    let mut from = from.take(length + 1);
    let mut file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(aside)
        .map_err(trouble(aside))?;
    let (mut print, mut whole) = (Sha256::new(), 0);
    let mut part = vec![0; 1 << 20];
    loop {
        let read = from.read(&mut part).map_err(|_| wrong())?;
        if read == 0 {
            break;
        }
        whole += read as u64;
        print.update(&part[..read]);
        file.write_all(&part[..read]).map_err(trouble(aside))?;
    }
    let right = told.is_none_or(|told| told == hexadecimal(&print.finalize()));
    if whole != length || !right {
        return Err(wrong());
    }
    file.seek(SeekFrom::Start(0)).map_err(trouble(aside))?;
    Ok(Some(file))
}

fn is_zip(name: &str) -> bool {
    let path = Path::new(name);
    path.extension()
        .is_some_and(|kind| kind.eq_ignore_ascii_case("zip"))
}

impl Package {
    /// Opens a folder, or a zip. A zip inside the zip is put in `aside`, that
    /// must not be there yet; who calls throws it away.
    pub fn open(from: &Path, aside: &Path) -> Result<Self, PackageError> {
        if from.is_dir() {
            let file = from.join(SHEET);
            let sheet = std::fs::read(&file).map_err(trouble(&file))?;
            return Self::of(Source::Folder(from.to_owned()), &sheet);
        }
        let mut zip = ZipArchive::new(File::open(from).map_err(trouble(from))?)?;
        let mut found = names(&zip, SHEET)?;
        if !found.contains_key(SHEET) {
            let inner = unwrapped(&mut zip, &found, aside)?;
            zip = ZipArchive::new(inner.ok_or(PackageError::NotAPackage)?)?;
            found = names(&zip, SHEET)?;
        }
        let at = *found.get(SHEET).ok_or(PackageError::NotAPackage)?;
        let sheet = inflate(&mut zip, at, SHEET, LONGEST_SHEET)?;
        Self::of(Source::Zip(Box::new(zip), found), &sheet)
    }

    fn of(source: Source, sheet: &[u8]) -> Result<Self, PackageError> {
        let sheet: Sheet = serde_json::from_slice(sheet)?;
        if sheet.formato == FORMAT {
            Ok(Self { source, sheet })
        } else {
            Err(PackageError::Format(sheet.formato))
        }
    }

    /// The version of the package.
    pub fn format(&self) -> u32 {
        self.sheet.formato
    }

    /// The branch it was made from, or nothing.
    pub fn branch(&self) -> &str {
        &self.sheet.ramo
    }

    /// The commit of the map.
    pub fn commit(&self) -> &str {
        &self.sheet.commit
    }

    /// When the package was made.
    pub fn date(&self) -> &str {
        &self.sheet.data
    }

    /// Pixels along the side of most of its pictures, if it says so.
    pub fn picture_side(&self) -> Option<u32> {
        self.sheet.citta.as_ref()?.lato_texture_pixel
    }

    /// How long a file is, by the sheet.
    pub fn length(&self, name: &str) -> Option<u64> {
        let listed = self.sheet.file.iter().find(|one| one.nome == name)?;
        Some(listed.byte)
    }

    /// A file, if it is the one the sheet tells of.
    pub fn file(&mut self, name: &str) -> Result<Vec<u8>, PackageError> {
        let listed = self.sheet.file.iter().find(|one| one.nome == name);
        let listed = listed.ok_or_else(|| PackageError::Missing(name.to_owned()))?;
        if listed.byte > LONGEST_FILE {
            return Err(PackageError::TooLong(name.to_owned()));
        }
        let bytes = match &mut self.source {
            Source::Folder(folder) => {
                let file = folder.join(name);
                std::fs::read(&file).map_err(trouble(&file))?
            }
            Source::Zip(zip, names) => {
                let at = names.get(name);
                let at = *at.ok_or_else(|| PackageError::Missing(name.to_owned()))?;
                inflate(zip, at, name, listed.byte)?
            }
        };
        if bytes.len() as u64 == listed.byte && print_of(&bytes) == listed.sha256.to_lowercase() {
            Ok(bytes)
        } else {
            Err(PackageError::Wrong(name.to_owned()))
        }
    }
}

#[cfg(test)]
mod tests {
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;

    /// A folder of its own for each test, thrown away at the end.
    struct Desk(PathBuf);

    impl Desk {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("lite-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).expect("a folder");
            Self(folder)
        }

        fn zip(&self, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
            let path = self.0.join(name);
            let mut zip = ZipWriter::new(File::create(&path).expect("a file"));
            for (name, bytes) in files {
                let plain = SimpleFileOptions::default();
                zip.start_file(*name, plain).expect("a name");
                zip.write_all(bytes).expect("written");
            }
            zip.finish().expect("a zip");
            path
        }

        fn open(&self, zip: &Path) -> Result<Package, PackageError> {
            Package::open(zip, &self.0.join("dentro.zip"))
        }
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn sheet(format: u32, files: &[(&str, &[u8])]) -> Vec<u8> {
        let files: Vec<serde_json::Value> = files
            .iter()
            .map(|(name, bytes)| {
                serde_json::json!({"nome": name, "byte": bytes.len(), "sha256": print_of(bytes)})
            })
            .collect();
        let sheet = serde_json::json!({
            "formato": format, "commit": "abc1234", "data": "2027-01-02",
            "citta": {"lato_texture_pixel": 1024}, "file": files,
        });
        serde_json::to_vec(&sheet).expect("a sheet")
    }

    const CREDITS: (&str, &[u8]) = ("CREDITI.md", b"OpenStreetMap");

    #[test]
    fn a_zip_with_a_folder_is_read_by_the_names_of_the_contract() {
        let desk = Desk::new("cartella");
        let sheet = sheet(1, &[CREDITS]);
        let zip = desk.zip(
            "mappa.zip",
            &[
                ("rimini-mappa/pacchetto.json", &sheet),
                ("rimini-mappa/CREDITI.md", CREDITS.1),
                ("../fuori/CREDITI.md", b"altro"),
                ("/etc/passwd", b"root"),
            ],
        );
        let mut package = desk.open(&zip).expect("a package");
        assert_eq!(
            (package.commit(), package.date()),
            ("abc1234", "2027-01-02")
        );
        assert_eq!(package.picture_side(), Some(1024));
        assert_eq!(package.file("CREDITI.md").expect("credits"), CREDITS.1);
        assert!(matches!(
            package.file("citta.glb"),
            Err(PackageError::Missing(name)) if name == "citta.glb"
        ));
        // Nothing has been written anywhere.
        assert_eq!(std::fs::read_dir(&desk.0).expect("a folder").count(), 1);
    }

    #[test]
    fn a_file_that_is_not_the_one_of_the_sheet_is_refused() {
        let desk = Desk::new("impronta");
        for (name, inside) in [("corto", &b"Open"[..]), ("altro", b"openstreetmap")] {
            let sheet = sheet(1, &[CREDITS]);
            let files: &[(&str, &[u8])] = &[("pacchetto.json", &sheet), ("CREDITI.md", inside)];
            let zip = desk.zip(name, files);
            let mut package = desk.open(&zip).expect("a package");
            let got = package.file("CREDITI.md");
            assert!(
                matches!(got, Err(PackageError::Wrong(_))),
                "{name}: {got:?}"
            );
        }
    }

    #[test]
    fn a_file_longer_than_the_sheet_says_is_not_even_read() {
        let desk = Desk::new("bomba");
        let sheet = sheet(1, &[("citta.glb", b"poco")]);
        let bomb = vec![0; 20 << 20];
        let zip = desk.zip(
            "bomba.zip",
            &[("pacchetto.json", &sheet), ("citta.glb", &bomb)],
        );
        assert!(std::fs::metadata(&zip).expect("a file").len() < 100_000);
        let mut package = desk.open(&zip).expect("a package");
        assert!(matches!(
            package.file("citta.glb"),
            Err(PackageError::TooLong(_))
        ));
    }

    #[test]
    fn what_is_not_a_package_says_why() {
        let desk = Desk::new("altro");
        let other = desk.zip("foto.zip", &[("foto.jpg", b"...")]);
        assert!(matches!(desk.open(&other), Err(PackageError::NotAPackage)));
        let sheet = sheet(2, &[]);
        let newer = desk.zip("nuovo.zip", &[("pacchetto.json", &sheet)]);
        assert!(matches!(desk.open(&newer), Err(PackageError::Format(2))));
        let odd = desk.zip("strano.zip", &[("pacchetto.json", b"{")]);
        assert!(matches!(desk.open(&odd), Err(PackageError::Sheet(_))));
        let text = desk.0.join("testo.zip");
        std::fs::write(&text, "non sono uno zip").expect("a file");
        assert!(matches!(desk.open(&text), Err(PackageError::Zip(_))));
        let many: Vec<String> = (0..=MOST_NAMES).map(|at| format!("f{at}")).collect();
        let many: Vec<(&str, &[u8])> = many.iter().map(|name| (name.as_str(), &b""[..])).collect();
        let many = desk.zip("tanti.zip", &many);
        assert!(matches!(desk.open(&many), Err(PackageError::TooMany)));
    }

    #[test]
    fn the_zip_github_gives_has_the_package_inside_and_its_print() {
        let desk = Desk::new("github");
        let sheet = sheet(1, &[CREDITS]);
        let inner = desk.zip(
            "dentro-prova.zip",
            &[("m/pacchetto.json", &sheet), ("m/CREDITI.md", CREDITS.1)],
        );
        let inner = std::fs::read(inner).expect("a zip");
        let print = format!("{}  rimini-mappa.zip\n", print_of(&inner));
        let right: &[(&str, &[u8])] = &[
            ("rimini-mappa.zip", &inner),
            ("rimini-mappa.zip.sha256", print.as_bytes()),
        ];
        let right = desk.zip("giusto.zip", right);
        let mut package = desk.open(&right).expect("a package");
        assert_eq!(package.file("CREDITI.md").expect("credits"), CREDITS.1);
        drop(package);
        std::fs::remove_file(desk.0.join("dentro.zip")).expect("it was put aside");
        let wrong: &[(&str, &[u8])] = &[
            ("rimini-mappa.zip", &inner),
            ("rimini-mappa.zip.sha256", b"00  rimini-mappa.zip"),
        ];
        let wrong = desk.zip("sbagliato.zip", wrong);
        assert!(matches!(desk.open(&wrong), Err(PackageError::Wrong(_))));
    }
}
