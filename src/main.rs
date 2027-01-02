//! The game executable: the composition root.
//!
//! The only place that knows every part of the hexagon: it says where the
//! map is and starts the client on top.

// No console window next to the game on Windows (debug builds keep it).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod drawer;
mod folder;
mod larder;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use drawer::FileDrawer;
use folder::HomeFolder;
use game_app::domain::mind::Level;
use game_app::ports::Drawer;
use game_app::reel::Tape;
use game_app::settings::EVERYWHERE;
use game_client::config::{Hour, Play, Quality, Script, Settings};
use game_client::{Capture, ClientConfig, Viewpoint, WindowChoice};
use game_map::Package;
use larder::FolderLarder;

/// The commit this program was built from, when GitHub builds it.
const COMMIT: &str = match option_env!("GITHUB_SHA") {
    Some(commit) => commit,
    None => "in casa",
};

/// The folder of the package of the map, beside the program.
const MAP_FOLDER: &str = "rimini-mappa";

/// Ariminum: si gioca dentro il centro storico di Rimini.
#[derive(Debug, Parser)]
#[command(
    about = "Ariminum — si gioca dentro il centro storico di Rimini",
    version
)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a switch of the command line"
)]
struct Cli {
    /// La cartella del pacchetto della mappa (se non è accanto al programma).
    #[arg(long, value_name = "CARTELLA")]
    map: Option<PathBuf>,
    /// Salta il menu e comincia subito.
    #[arg(long)]
    now: bool,
    /// Che cosa si gioca (senza: come l'ultima volta).
    #[arg(long, value_enum)]
    mode: Option<ModeArg>,
    /// Il luogo, come si chiama nella mappa; «tutta» per tutta la città.
    #[arg(long)]
    place: Option<String>,
    /// Quanto sono bravi gli avversari.
    #[arg(long, value_enum)]
    level: Option<LevelArg>,
    /// Il seme: lo stesso seme dà gli stessi bersagli e gli stessi avversari.
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// Finestra invece che schermo intero.
    #[arg(long)]
    windowed: bool,
    /// Dimensioni della finestra, per esempio 1920x1080.
    #[arg(long, value_parser = parse_size)]
    size: Option<(u32, u32)>,
    /// Aspetta lo schermo prima di mostrare un fotogramma.
    #[arg(long)]
    vsync: bool,
    /// Qualità grafica (senza: come l'ultima volta).
    #[arg(long, value_enum)]
    quality: Option<QualityArg>,
    /// L'ora, di notte o di giorno (senza: come l'ultima volta).
    #[arg(long, value_enum)]
    hour: Option<HourArg>,
    /// Fa saltare alla scheda ciò che sta dietro una casa (in prova: con
    /// Bevy 0.20 ciò che si muove a tratti sparisce).
    #[arg(long)]
    skip_hidden: bool,
    /// Cartella con i caratteri (se non è accanto al programma).
    #[arg(long)]
    assets: Option<PathBuf>,
    /// Dove stare all'inizio: metri a est, a nord, direzione (0 = nord,
    /// 90 = est), sguardo in su, in gradi.
    #[arg(long, value_name = "EST,NORD,DIREZIONE,SU", value_parser = parse_view, allow_hyphen_values = true)]
    start: Option<Viewpoint>,
    /// Riguida una registrazione fatta con F8.
    #[arg(long, value_name = "FILE")]
    replay: Option<PathBuf>,
    /// Salva delle schermate in questa cartella ed esce.
    #[arg(long, value_name = "CARTELLA")]
    capture: Option<PathBuf>,
    /// Momenti delle schermate, in secondi da quando appare la città.
    #[arg(long, value_delimiter = ',', default_value = "1")]
    capture_at: Vec<f32>,
    /// Invece dei momenti: una schermata per ogni fotogramma, per tanti
    /// secondi. Ne esce un filmato.
    #[arg(long, value_name = "SECONDI")]
    capture_all: Option<f32>,
    /// Fotogrammi disegnati per ogni secondo di gioco durante le schermate.
    #[arg(long, value_name = "FPS", default_value_t = 30, value_parser = clap::value_parser!(u32).range(1..=60))]
    capture_fps: u32,
    /// Che cosa fanno le mani intanto.
    #[arg(long, value_enum, default_value_t = ScriptArg::Look)]
    script: ScriptArg,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ModeArg {
    Tutti,
    Squadre,
    Poligono,
    Guida,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum LevelArg {
    Facili,
    Normali,
    Difficili,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum QualityArg {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum HourArg {
    Notte,
    Giorno,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ScriptArg {
    Look,
    Fire,
    Aim,
    Burst,
    Pistol,
    Reload,
    Run,
    Bot,
    Watch,
    Drive,
    Burn,
    Crash,
    Bend,
    Behind,
    Over,
    Slide,
    Back,
    Tune,
    Walk,
    Climb,
}

fn parse_size(text: &str) -> Result<(u32, u32), String> {
    let (width, height) = text
        .split_once('x')
        .ok_or("larghezza x altezza, per esempio 1280x720")?;
    let parse = |part: &str| {
        part.parse::<u32>()
            .map_err(|error| format!("`{part}`: {error}"))
    };
    Ok((parse(width)?, parse(height)?))
}

fn parse_view(text: &str) -> Result<Viewpoint, String> {
    let numbers = text
        .split(',')
        .map(|part| {
            part.trim()
                .parse::<f32>()
                .map_err(|error| format!("`{part}`: {error}"))
        })
        .collect::<Result<Vec<f32>, String>>()?;
    match numbers.as_slice() {
        [east, north, rest @ ..]
            if rest.len() <= 2 && numbers.iter().all(|number| number.is_finite()) =>
        {
            Ok(Viewpoint {
                east: *east,
                north: *north,
                bearing: rest.first().copied().unwrap_or(0.0),
                pitch: rest.get(1).copied().unwrap_or(0.0),
            })
        }
        _ => Err("EST,NORD e poi, se serve, DIREZIONE,SU: per esempio -110,-5,250".to_owned()),
    }
}

/// A folder given by hand, or beside the program, or in the repository when
/// run from it with `cargo run`.
fn folder(given: Option<PathBuf>, name: &str) -> PathBuf {
    if let Some(given) = given {
        // Bevy resolves relative paths against the program: make it whole.
        return std::path::absolute(&given).unwrap_or(given);
    }
    let beside = std::env::current_exe()
        .ok()
        .and_then(|program| program.parent().map(|folder| folder.join(name)));
    let here = std::env::var_os("CARGO_MANIFEST_DIR").map(|root| PathBuf::from(root).join(name));
    beside
        .into_iter()
        .chain(here)
        .find(|folder| folder.is_dir())
        .unwrap_or_else(|| std::path::absolute(name).unwrap_or_else(|_| PathBuf::from(name)))
}

/// The choices of the last time, and over them those of the command line.
/// Pictures start from the usual ones: they must not depend on who played.
fn settings(cli: &Cli, drawer: &FileDrawer) -> Settings {
    let kept = drawer.read().filter(|_| cli.capture.is_none());
    let mut chosen = Settings::read(&kept.unwrap_or_default());
    if let Some(mode) = cli.mode {
        chosen.play = match mode {
            ModeArg::Tutti => Play::Everyone,
            ModeArg::Squadre => Play::Sides,
            ModeArg::Poligono => Play::Range,
            ModeArg::Guida => Play::Drive,
        };
    }
    if let Some(level) = cli.level {
        chosen.level = match level {
            LevelArg::Facili => Level::Easy,
            LevelArg::Normali => Level::Normal,
            LevelArg::Difficili => Level::Hard,
        };
    }
    if let Some(quality) = cli.quality {
        chosen.quality = match quality {
            QualityArg::Low => Quality::Low,
            QualityArg::Medium => Quality::Medium,
            QualityArg::High => Quality::High,
        };
    }
    if let Some(hour) = cli.hour {
        chosen.hour = match hour {
            HourArg::Notte => Hour::Night,
            HourArg::Giorno => Hour::Day,
        };
    }
    if let Some(place) = &cli.place {
        // «tutta»: the whole city.
        if place.eq_ignore_ascii_case("tutta") {
            EVERYWHERE.clone_into(&mut chosen.place);
        } else {
            chosen.place.clone_from(place);
        }
    }
    chosen.vsync |= cli.vsync;
    chosen.fullscreen &= !cli.windowed && cli.size.is_none();
    chosen
}

/// Reads what a player has sent.
fn tape(file: &Path) -> Result<Tape, String> {
    let text = std::fs::read_to_string(file).map_err(|problem| problem.to_string())?;
    let (tape, _) = Tape::read(&text).map_err(|problem| problem.to_string())?;
    Ok(tape)
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let drawer = FileDrawer::usual();
    let mut settings = settings(&cli, &drawer);
    let replay = match cli.replay.as_deref().map(tape) {
        None => None,
        Some(Ok(tape)) => Some(tape),
        Some(Err(problem)) => {
            eprintln!("{problem}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(drive) = replay.as_ref().and_then(Tape::start) {
        settings.play = Play::Drive;
        settings.tuning = *drive.car().tuning();
    }
    let package = Package(folder(cli.map, MAP_FOLDER));
    let window = match (cli.size, !settings.fullscreen || cli.capture.is_some()) {
        (Some((width, height)), _) => WindowChoice::Windowed { width, height },
        (None, true) => WindowChoice::Windowed {
            width: 1280,
            height: 720,
        },
        (None, false) => WindowChoice::Fullscreen,
    };
    let config = ClientConfig {
        assets_dir: folder(cli.assets, "assets"),
        window,
        settings,
        straight_in: cli.now || replay.is_some(),
        replay,
        commit: COMMIT.to_owned(),
        skip_hidden: cli.skip_hidden,
        seed: cli.seed,
        viewpoint: cli.start,
        capture: cli.capture.map(|folder| Capture {
            folder,
            at_seconds: match cli.capture_all {
                None => cli.capture_at,
                Some(seconds) => (0..(seconds * cli.capture_fps as f32) as u32)
                    .map(|frame| frame as f32 / cli.capture_fps as f32)
                    .collect(),
            },
            frames_per_second: cli.capture_fps,
            script: match cli.script {
                ScriptArg::Look => Script::Look,
                ScriptArg::Fire => Script::Fire,
                ScriptArg::Aim => Script::Aim,
                ScriptArg::Burst => Script::Burst,
                ScriptArg::Pistol => Script::Pistol,
                ScriptArg::Reload => Script::Reload,
                ScriptArg::Run => Script::Run,
                ScriptArg::Bot => Script::Bot,
                ScriptArg::Watch => Script::Watch,
                ScriptArg::Drive => Script::Drive,
                ScriptArg::Burn => Script::Burn,
                ScriptArg::Crash => Script::Crash,
                ScriptArg::Bend => Script::Bend,
                ScriptArg::Behind => Script::Behind,
                ScriptArg::Over => Script::Over,
                ScriptArg::Slide => Script::Slide,
                ScriptArg::Back => Script::Back,
                ScriptArg::Tune => Script::Tune,
                ScriptArg::Walk => Script::Walk,
                ScriptArg::Climb => Script::Climb,
            },
        }),
    };
    if game_client::run(
        Box::new(package),
        Box::new(drawer),
        Box::new(FolderLarder::usual()),
        Box::new(HomeFolder::usual()),
        config,
    )
    .is_success()
    {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
