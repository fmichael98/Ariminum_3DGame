//! `ariminum`: the little server that hands the light edition of the game
//! (the page in `lite/pagina`, the city cooked by `game-lite`) to a browser.
//!
//! It serves the files of one folder to who knows the password, and writes
//! nothing anywhere. It knows nothing of the game.
//!
//! ```text
//! ariminum [--config FILE]     serve (default: /etc/ariminum/config.toml)
//! ariminum --version
//! ariminum check-config FILE   say whether a config file is good
//! ariminum hash-password       read a password from the input, print its hash
//! ```

use std::io::BufRead;
use std::path::Path;
use std::process::ExitCode;

mod config;
mod files;
mod password;
mod serve;

use config::Config;

/// The version of this program, the one `/api/version` answers.
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Where the config is, unless `--config` says otherwise.
const DEFAULT_CONFIG: &str = "/etc/ariminum/config.toml";
const USAGE: &str = "uso: ariminum [--config FILE] | --version | check-config FILE | hash-password";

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
            if typed.chars().count() < password::SHORTEST {
                return Err(format!("servono almeno {} caratteri", password::SHORTEST));
            }
            let hash = password::hash(typed).map_err(|error| error.to_string())?;
            println!("password_hash = \"{hash}\"");
        }
        [] | ["--config", _] => {
            let file = words.get(1).copied().unwrap_or(DEFAULT_CONFIG);
            let config = Config::read(Path::new(file)).map_err(|error| error.to_string())?;
            serve::run(config).map_err(|error| error.to_string())?;
        }
        _ => return Err(USAGE.to_owned()),
    }
    Ok(())
}
