//! `cuoci PACCHETTO CARTELLA [DENTRO]`: makes the light city from the package
//! of the map, a folder or a zip. If the package was in another zip, it is left
//! in `DENTRO`, for who wants to give it to others as it is.
//!
//! `cuoci --gioco ZIP`: says, as JSON, which game for Windows is in a zip.
//!
//! The server runs it too, on what the administrator sends: it says what it
//! does a line at a time on the standard output (`passo 12 di 170: …`), and
//! why it gave up on the last line of the other.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use game_lite::cook::{self, Stage};
use game_lite::package::Package;
use game_lite::windows;

/// What is held besides the drawn city, in bytes, and how many tenths of it
/// are held at the most: measured, docs/adr/0010.
const BESIDES: u64 = 250 << 20;
const TENTHS: u64 = 13;

fn main() -> ExitCode {
    let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    // If memory runs out it is this program that goes, not the server.
    let _ = std::fs::write("/proc/self/oom_score_adj", "800");
    let done = match paths.as_slice() {
        [flag, zip] if flag.as_os_str() == "--gioco" => tell_game(zip),
        [package, folder] => {
            let aside = folder.with_extension("dentro");
            let done = run(package, folder, &aside);
            let _ = std::fs::remove_file(&aside);
            done
        }
        [package, folder, aside] => run(package, folder, aside),
        _ => Err("uso: cuoci PACCHETTO CARTELLA-DI-USCITA [DENTRO] | --gioco ZIP".to_owned()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

fn tell_game(zip: &Path) -> Result<(), String> {
    let game = windows::look(zip).map_err(|problem| problem.to_string())?;
    println!(
        "{}",
        serde_json::to_string(&game).map_err(|problem| problem.to_string())?
    );
    Ok(())
}

fn run(package: &Path, folder: &Path, aside: &Path) -> Result<(), String> {
    let mut package = Package::open(package, aside).map_err(|problem| problem.to_string())?;
    if let (Some(city), Some(free)) = (package.length("citta.glb"), free_memory()) {
        let needed = (city / 10).saturating_mul(TENTHS).saturating_add(BESIDES);
        if needed > free {
            return Err(format!(
                "per preparare questa mappa servono circa {} MB di memoria liberi, e ce ne sono {}",
                needed >> 20,
                free >> 20
            ));
        }
    }
    let mut out = std::io::stdout();
    let mut say = |stage| {
        // Nobody listens any more: it goes on all the same.
        let _ = writeln!(out, "{}", words(stage));
    };
    cook::cook(&mut package, folder, &mut say)
        .map(drop)
        .map_err(|problem| problem.to_string())
}

/// The zones are nearly all of the work: they give the count.
fn words(stage: Stage) -> String {
    match stage {
        Stage::Reading => {
            "passo 0 di 100: leggo il pacchetto e ne controllo le impronte".to_owned()
        }
        Stage::Zone(at, of) => format!("passo {at} di {}: preparo le zone", of + of / 8),
        Stage::Places => "provo i luoghi da cui si parte".to_owned(),
        Stage::Done([near, middle, far]) => {
            format!("fatto: {near} triangoli da vicino, {middle} da più in là, {far} da lontano")
        }
    }
}

/// Bytes of memory nobody uses, where the system says it.
fn free_memory() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text
        .lines()
        .find_map(|line| line.strip_prefix("MemAvailable:"))?;
    let kilobytes: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kilobytes << 10)
}
