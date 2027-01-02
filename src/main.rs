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
use game_app::atlas::Atlas;
use game_app::domain::mind::Level;
use game_app::domain::skirmish::Format;
use game_app::ports::{Drawer, Version};
use game_app::reel::Tape;
use game_app::settings::{Foes, Resolution, Somewhere};
use game_client::config::{Hour, Leaf, Play, Quality, Script, Settings};
use game_client::marks::Marks;
use game_client::{Capture, ClientConfig, Viewpoint, WindowChoice};
use game_map::Package;
use larder::FolderLarder;

/// From what this program was made. Who builds it says so in the environment
/// (see `.github/workflows`): at home there need not be any git.
fn version() -> Version {
    let told = |what: Option<&str>| what.unwrap_or_default().to_owned();
    Version {
        branch: told(option_env!("ARIMINUM_RAMO")),
        commit: told(option_env!("ARIMINUM_COMMIT")),
        date: told(option_env!("ARIMINUM_DATA")),
    }
}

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
    /// Il luogo, come si chiama nella mappa o fra i tuoi; «tutta» per tutta la
    /// città.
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
    /// 90 = est), sguardo in su, in gradi; per le schermate anche i metri da
    /// terra a cui tenere gli occhi, fermi e senza scritte.
    #[arg(long, value_name = "EST,NORD,DIREZIONE,SU,ALTO", value_parser = parse_view, allow_hyphen_values = true)]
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
    /// La pagina da fotografare: del menu, o della pausa se si gioca.
    #[arg(long, value_enum)]
    page: Option<PageArg>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum PageArg {
    Prima,
    Audio,
    Video,
    Comandi,
    Luoghi,
    Nome,
    Mappa,
    MappaIntera,
    Crediti,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ModeArg {
    Guida,
    Esplora,
    /// Lo sparatutto, tutti contro tutti.
    Tutti,
    /// Lo sparatutto, a squadre.
    Squadre,
    /// Lo sparatutto contro i bersagli.
    Poligono,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum LevelArg {
    Bersagli,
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
    Fly,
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
            if rest.len() <= 3 && numbers.iter().all(|number| number.is_finite()) =>
        {
            Ok(Viewpoint {
                east: *east,
                north: *north,
                bearing: rest.first().copied().unwrap_or(0.0),
                pitch: rest.get(1).copied().unwrap_or(0.0),
                above: rest.get(2).copied(),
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
fn settings(cli: &Cli, drawer: &FileDrawer, atlas: &Atlas) -> Settings {
    let kept = drawer.read().filter(|_| cli.capture.is_none());
    let mut chosen = Settings::read(&kept.unwrap_or_default());
    if let Some(level) = cli.level {
        chosen.foes = match level {
            LevelArg::Bersagli => Foes::Targets,
            LevelArg::Facili => Foes::Fighters(Level::Easy),
            LevelArg::Normali => Foes::Fighters(Level::Normal),
            LevelArg::Difficili => Foes::Fighters(Level::Hard),
        };
    }
    if let Some(mode) = cli.mode {
        chosen.play = match mode {
            ModeArg::Guida => Play::Drive,
            ModeArg::Esplora => Play::Explore,
            ModeArg::Tutti | ModeArg::Squadre | ModeArg::Poligono => Play::Shooter,
        };
        match mode {
            ModeArg::Tutti => chosen.format = Format::Everyone,
            ModeArg::Squadre => chosen.format = Format::Sides,
            ModeArg::Poligono => chosen.foes = Foes::Targets,
            ModeArg::Guida | ModeArg::Esplora => {}
        }
        // Who asks for a match by its name wants somebody in it.
        let a_match = matches!(mode, ModeArg::Tutti | ModeArg::Squadre);
        if a_match && cli.level.is_none() && chosen.foes == Foes::Targets {
            chosen.foes = Foes::default();
        }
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
        chosen.place = if place.eq_ignore_ascii_case("tutta") {
            Somewhere::Everywhere
        } else if atlas.berth(place).is_some() {
            Somewhere::Mine(place.clone())
        } else {
            Somewhere::Place(place.clone())
        };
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
    let folder_of_who_plays = HomeFolder::usual();
    let marks = Marks::from(&folder_of_who_plays);
    let mut settings = settings(&cli, &drawer, &marks.0);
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
        (None, true) => {
            let (width, height) = match settings.resolution {
                Resolution::Of(width, height) => (width, height),
                Resolution::Screen => (1280, 720),
            };
            WindowChoice::Windowed { width, height }
        }
        (None, false) => WindowChoice::Fullscreen,
    };
    let config = ClientConfig {
        assets_dir: folder(cli.assets, "assets"),
        window,
        version: version(),
        settings,
        straight_in: cli.now || replay.is_some(),
        replay,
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
                ScriptArg::Fly => Script::Fly,
            },
            page: cli.page.map(|page| match page {
                PageArg::Prima => Leaf::First,
                PageArg::Audio => Leaf::Sound,
                PageArg::Video => Leaf::Picture,
                PageArg::Comandi => Leaf::Hands,
                PageArg::Luoghi => Leaf::Places,
                PageArg::Nome => Leaf::Name,
                PageArg::Mappa => Leaf::Map,
                PageArg::MappaIntera => Leaf::WholeMap,
                PageArg::Crediti => Leaf::Credits,
            }),
        }),
    };
    if game_client::run(
        Box::new(package),
        Box::new(drawer),
        Box::new(FolderLarder::usual()),
        Box::new(folder_of_who_plays),
        config,
    )
    .is_success()
    {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
