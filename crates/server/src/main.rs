//! `ariminum`: the little server that hands the light edition of the game
//! (the page in `lite/pagina`, the city cooked by `game-lite`) to a browser.
//!
//! It serves the page and the map in use to who comes in with a name and a
//! password, and the game for Windows with its map to who wants to take them
//! home; who looks after it makes users and sends new maps from the panel. It writes only in its own folder, and knows nothing of the game:
//! the rules are in `ariminum-core`, here is the outside.
//!
//! ```text
//! ariminum [--config FILE]     serve (default: /etc/ariminum/config.toml)
//! ariminum --version
//! ariminum check-config FILE   say whether a config file is good
//! ariminum hash-password       read a password from the input, print its hash
//! ariminum new-password NAME   give somebody a password to change at the next
//!                              access, for who has forgotten all of them;
//!                              with the service stopped, that keeps the users
//! ```

use std::io::BufRead;
use std::path::Path;
use std::process::ExitCode;

mod book;
mod config;
mod files;
mod locks;
mod serve;
mod shelf;
mod site;
mod workshop;

use ariminum_core::accounts::Accounts;
use ariminum_core::user::{SHORTEST, Username};
use book::UserFile;
use config::Config;
use locks::Locks;
use shelf::Shelf;
use site::Site;
use workshop::{Places, Workshop};

/// The version of this program, the one `/api/version` answers.
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Where the config is, unless `--config` says otherwise.
const DEFAULT_CONFIG: &str = "/etc/ariminum/config.toml";
const USAGE: &str = "uso: ariminum [--config FILE] | --version | check-config FILE | hash-password | new-password NOME";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match run(&words) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("ariminum: {problem}");
            ExitCode::FAILURE
        }
    }
}

fn run(words: &[&str]) -> Result<(), String> {
    match words {
        ["--version" | "-V"] => println!("ariminum {VERSION}"),
        ["check-config", file] => {
            let config = Config::read(Path::new(file)).map_err(|error| error.to_string())?;
            println!(
                "ok: ascolto su {}, pagine in {}",
                config.bind,
                config.web_dir.display()
            );
        }
        ["hash-password"] => {
            let mut line = String::new();
            let read = std::io::stdin().lock().read_line(&mut line);
            read.map_err(|error| error.to_string())?;
            let typed = line.trim_end_matches(['\r', '\n']);
            if typed.chars().count() < SHORTEST {
                return Err(format!("servono almeno {SHORTEST} caratteri"));
            }
            let hash = locks::hash(typed).map_err(|error| error.to_string())?;
            println!("password_hash = \"{hash}\"");
        }
        ["new-password", name] => {
            let config = read(DEFAULT_CONFIG)?;
            let name = Username::parse(name).map_err(|error| error.to_string())?;
            let given = accounts(&config)?
                .reset_anybody(&name)
                .map_err(|error| error.to_string())?;
            println!("password provvisoria di {name}: {given}");
            println!("ora riavvia il servizio: sudo systemctl start ariminum");
        }
        [] | ["--config", _] => {
            let config = read(words.get(1).copied().unwrap_or(DEFAULT_CONFIG))?;
            let accounts = accounts(&config)?;
            let workshop = Workshop::open(Places {
                of_the_game: config.web_dir.join("dati"),
                data: config.data_dir.clone(),
                cook: config.cook.clone(),
            });
            let workshop = workshop.map_err(|error| error.to_string())?;
            let shelf = Shelf::open(
                &config.windows_dir,
                config.data_dir.join("windows"),
                config.cook.clone(),
            );
            let shelf = shelf.map_err(|error| error.to_string())?;
            let bind = config.bind;
            let site = Site::new(config, accounts, workshop, shelf, serve::now());
            serve::run(bind, site).map_err(|error| error.to_string())?;
        }
        _ => return Err(USAGE.to_owned()),
    }
    Ok(())
}

fn read(file: &str) -> Result<Config, String> {
    Config::read(Path::new(file)).map_err(|error| error.to_string())
}

fn accounts(config: &Config) -> Result<Accounts, String> {
    let book = UserFile(config.data_dir.join("utenti.json"));
    Accounts::open(Box::new(book), Box::new(Locks), &config.password_hash)
        .map_err(|error| error.to_string())
}
