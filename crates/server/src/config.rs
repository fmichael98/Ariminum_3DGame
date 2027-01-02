//! The config file: a handful of `key = value` lines (the part of TOML the
//! other services of the house use, so the same tools can read and edit it).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::locks;

/// Where the page and its data are, unless the config says otherwise.
const DEFAULT_WEB_DIR: &str = "/usr/local/share/ariminum/web";

/// Where the users and the maps that are sent are kept, unless it says otherwise.
const DEFAULT_DATA_DIR: &str = "/var/lib/ariminum";
/// The game for Windows that came with the application, unless it says otherwise.
const DEFAULT_WINDOWS: &str = "/usr/local/share/ariminum/windows";
/// The program that prepares a map, unless it says otherwise.
const DEFAULT_COOK: &str = "/usr/local/lib/ariminum/cuoci";

/// What is wrong with a config file.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The file cannot be read.
    #[error("non riesco a leggere {path}: {source}")]
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// A line that is not `key = value`.
    #[error("riga {0} del config: non è nella forma chiave = valore")]
    Line(usize),
    /// A key that must be there.
    #[error("nel config manca «{0}»")]
    Missing(&'static str),
    /// A value that is not what its key needs.
    #[error("nel config «{key}» non va: {value}")]
    Value {
        /// The key.
        key: &'static str,
        /// What was found.
        value: String,
    },
}

/// What the server needs to know, already checked.
#[derive(Debug)]
pub struct Config {
    /// Address and port to listen on.
    pub bind: SocketAddr,
    /// Folder with the page and its data.
    pub web_dir: PathBuf,
    /// Folder with the users and the maps that are sent: the only one written.
    pub data_dir: PathBuf,
    /// The program that prepares a map.
    pub cook: PathBuf,
    /// Folder with the game for Windows that came with the application.
    pub windows_dir: PathBuf,
    /// The Argon2 hash of the password of the first administrator. Only the
    /// first time: then the users are in `data_dir`.
    pub password_hash: String,
    /// How long one stays in without typing the password again.
    pub session: Duration,
    /// Wrong passwords in a row before who sends them has to wait.
    pub max_fails: u32,
    /// How long they wait.
    pub lock: Duration,
}

/// One `key = value` line, or nothing for a blank line or a comment.
fn line(number: usize, text: &str) -> Result<Option<(&str, &str)>, ConfigError> {
    let text = text.trim();
    if text.is_empty() || text.starts_with('#') {
        return Ok(None);
    }
    let (key, value) = text.split_once('=').ok_or(ConfigError::Line(number))?;
    let (key, value) = (key.trim(), value.trim());
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(ConfigError::Line(number));
    }
    let value = match value.strip_prefix('"') {
        // A quoted text: up to the closing quote; after it, only a comment.
        Some(quoted) => {
            let (inside, after) = quoted.split_once('"').ok_or(ConfigError::Line(number))?;
            let after = after.trim();
            if inside.contains('\\') || !(after.is_empty() || after.starts_with('#')) {
                return Err(ConfigError::Line(number));
            }
            inside
        }
        // A number: up to a comment, if any.
        None => value.split('#').next().unwrap_or_default().trim(),
    };
    Ok(Some((key, value)))
}

/// A path from the root: the service does not run from a folder of its own.
fn absolute(key: &'static str, value: &str) -> Result<PathBuf, ConfigError> {
    let path = PathBuf::from(value);
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(ConfigError::Value {
            key,
            value: value.to_owned(),
        })
    }
}

/// A whole number from 1 to the most that makes sense.
fn number(key: &'static str, value: &str, most: u32) -> Result<u32, ConfigError> {
    let number = value.parse().ok();
    number
        .filter(|number| (1..=most).contains(number))
        .ok_or_else(|| ConfigError::Value {
            key,
            value: value.to_owned(),
        })
}

impl Config {
    /// Reads and checks a config file.
    pub fn read(path: &Path) -> Result<Self, ConfigError> {
        let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
            path: path.to_owned(),
            source,
        })?;
        Self::parse(&text)
    }

    /// Checks the text of a config file. Keys it does not know are for
    /// somebody else (the public address is the reverse proxy's business).
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let (mut bind, mut password_hash) = (None, None);
        let mut web_dir = PathBuf::from(DEFAULT_WEB_DIR);
        let mut data_dir = PathBuf::from(DEFAULT_DATA_DIR);
        let mut cook = PathBuf::from(DEFAULT_COOK);
        let mut windows_dir = PathBuf::from(DEFAULT_WINDOWS);
        let (mut days, mut max_fails, mut minutes) = (30, 5, 15);
        for (index, text) in text.lines().enumerate() {
            let Some((key, value)) = line(index + 1, text)? else {
                continue;
            };
            match key {
                "bind" => {
                    let address = value.parse::<SocketAddr>();
                    bind = Some(address.map_err(|_| ConfigError::Value {
                        key: "bind",
                        value: value.to_owned(),
                    })?);
                }
                "web_dir" => web_dir = absolute("web_dir", value)?,
                "data_dir" => data_dir = absolute("data_dir", value)?,
                "windows_dir" => windows_dir = absolute("windows_dir", value)?,
                "cuoci" => cook = absolute("cuoci", value)?,
                "password_hash" if locks::is_hash(value) => {
                    password_hash = Some(value.to_owned());
                }
                // What was written there is not repeated: it may be a password.
                "password_hash" => {
                    return Err(ConfigError::Value {
                        key: "password_hash",
                        value: "non è un'impronta (ariminum hash-password)".to_owned(),
                    });
                }
                "session_days" => days = number("session_days", value, 365)?,
                "max_fails" => max_fails = number("max_fails", value, 1000)?,
                "lock_minutes" => minutes = number("lock_minutes", value, 1440)?,
                _ => {}
            }
        }
        Ok(Self {
            bind: bind.ok_or(ConfigError::Missing("bind"))?,
            web_dir,
            data_dir,
            cook,
            windows_dir,
            password_hash: password_hash.ok_or(ConfigError::Missing("password_hash"))?,
            session: Duration::from_secs(u64::from(days) * 24 * 60 * 60),
            max_fails,
            lock: Duration::from_secs(u64::from(minutes) * 60),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It has the shape of a hash; of what, nobody knows.
    const HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$c2FsZS1kaS1wcm92YQ$5nS5mYnVt0Tt4qDkXo0mZ1y1yq0o3g2Jm8l8rXr3Y1s";

    fn with(more: &str) -> String {
        format!("bind = \"127.0.0.1:8118\"\npassword_hash = \"{HASH}\"\n{more}")
    }

    #[test]
    fn a_config_like_the_installed_one_is_read() {
        // The last one is for SMonitor: who was installed before has not got it.
        let more = "public_host = \"esempio.example\"\npublic_port = 21443\n\nweb_dir = \"/srv/ariminum/web\"  # la pagina\nlock_minutes = 3\n\ngithub_repo = \"fmichael98/Ariminum_3DGame\"\n";
        let config = Config::parse(&with(more)).expect("a good config");
        assert_eq!(config.bind.to_string(), "127.0.0.1:8118");
        assert_eq!(config.web_dir, PathBuf::from("/srv/ariminum/web"));
        assert_eq!(config.lock, Duration::from_secs(180));
    }

    #[test]
    fn what_is_not_said_has_its_default_and_what_must_be_said_is_asked_for() {
        let config = Config::parse(&with("")).expect("a good config");
        assert_eq!(config.web_dir, PathBuf::from(DEFAULT_WEB_DIR));
        // The config of 0.1.0 had nothing else: it goes on being good.
        assert_eq!(config.data_dir, PathBuf::from(DEFAULT_DATA_DIR));
        assert_eq!(config.windows_dir, PathBuf::from(DEFAULT_WINDOWS));
        assert_eq!((config.max_fails, config.session.as_secs()), (5, 2_592_000));
        assert!(matches!(
            Config::parse("bind = \"127.0.0.1:8118\"\n"),
            Err(ConfigError::Missing("password_hash"))
        ));
        assert!(matches!(
            Config::parse(&format!("password_hash = \"{HASH}\"\n")),
            Err(ConfigError::Missing("bind"))
        ));
    }

    #[test]
    fn a_password_written_in_clear_is_refused_and_not_repeated() {
        let text = "bind = \"127.0.0.1:8118\"\npassword_hash = \"in chiaro\"\n";
        let error = Config::parse(text).expect_err("not a hash").to_string();
        assert!(
            error.contains("password_hash") && !error.contains("in chiaro"),
            "{error}"
        );
    }

    #[test]
    fn a_bad_config_says_what_is_wrong() {
        for (line, bad) in [
            (3, "questa riga non va\n"),
            (3, "web_dir = \"senza fine\n"),
            (3, "web_dir = \"/a\" e poi altro\n"),
        ] {
            assert!(matches!(
                Config::parse(&with(bad)),
                Err(ConfigError::Line(number)) if number == line
            ));
        }
        for (wrong, bad) in [
            ("web_dir", "web_dir = \"relativa/web\"\n"),
            ("data_dir", "data_dir = \"dati\"\n"),
            ("bind", "bind = \"casa:porta\"\n"),
            ("max_fails", "max_fails = 0\n"),
            ("session_days", "session_days = tanti\n"),
        ] {
            assert!(matches!(
                Config::parse(&with(bad)),
                Err(ConfigError::Value { key, .. }) if key == wrong
            ));
        }
        assert!(matches!(
            Config::read(Path::new("/non/esiste/config.toml")),
            Err(ConfigError::Read { .. })
        ));
    }
}
