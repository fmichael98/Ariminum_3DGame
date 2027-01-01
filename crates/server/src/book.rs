//! Small things written on the disk: the users, and which map is in use. A
//! file each, as JSON, written beside and then put in its place: it is
//! always whole, whatever happens in the middle.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use ariminum_core::ports::{Book, Outside};
use ariminum_core::user::{Password, Role, User, Username};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

fn told(file: &Path, problem: &dyn core::fmt::Display) -> Outside {
    Outside(format!("{}: {problem}", file.display()))
}

/// Reads a file; nothing if it is not there.
pub fn read<T: DeserializeOwned>(file: &Path) -> Result<Option<T>, Outside> {
    match std::fs::read(file) {
        Ok(text) => serde_json::from_slice(&text)
            .map(Some)
            .map_err(|problem| told(file, &problem)),
        Err(problem) if problem.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(problem) => Err(told(file, &problem)),
    }
}

/// Writes a file, all or nothing; nobody else may read it.
pub fn write<T: Serialize>(file: &Path, what: &T) -> Result<(), Outside> {
    let text = serde_json::to_vec_pretty(what).map_err(|problem| told(file, &problem))?;
    let beside = file.with_extension("nuovo");
    let put = || -> io::Result<()> {
        let mut new = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&beside)?;
        new.write_all(&text)?;
        new.sync_all()?;
        std::fs::rename(&beside, file)?;
        // The name too has to reach the disk.
        file.parent()
            .map_or(Ok(()), |folder| File::open(folder)?.sync_all())
    };
    put().map_err(|problem| told(file, &problem))
}

#[derive(Debug, Serialize, Deserialize)]
struct Line {
    nome: String,
    admin: bool,
    impronta: String,
    /// The password was given: another is to be chosen.
    provvisoria: bool,
    #[serde(default)]
    sospeso: bool,
    #[serde(default)]
    ultimo_accesso: Option<u64>,
}

/// The file of the users.
#[derive(Debug)]
pub struct UserFile(pub PathBuf);

impl Book for UserFile {
    fn read(&self) -> Result<Option<Vec<User>>, Outside> {
        let Some(lines) = read::<Vec<Line>>(&self.0)? else {
            return Ok(None);
        };
        let users = lines.into_iter().map(|line| {
            let name = Username::parse(&line.nome).map_err(|problem| told(&self.0, &problem))?;
            Ok(User {
                name,
                role: if line.admin {
                    Role::Admin
                } else {
                    Role::Player
                },
                password: if line.provvisoria {
                    Password::Given(line.impronta)
                } else {
                    Password::Own(line.impronta)
                },
                suspended: line.sospeso,
                last_in: line.ultimo_accesso,
            })
        });
        users.collect::<Result<_, _>>().map(Some)
    }

    fn write(&self, users: &[User]) -> Result<(), Outside> {
        let lines: Vec<Line> = users
            .iter()
            .map(|user| Line {
                nome: user.name.to_string(),
                admin: user.role == Role::Admin,
                impronta: user.password.hash().to_owned(),
                provvisoria: user.must_choose(),
                sospeso: user.suspended,
                ultimo_accesso: user.last_in,
            })
            .collect();
        write(&self.0, &lines)
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn what_is_written_is_read_back_and_nobody_else_reads_it() {
        let folder = std::env::temp_dir().join(format!("ariminum-libro-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let book = UserFile(folder.join("utenti.json"));
        assert_eq!(book.read(), Ok(None));
        let user = |name: &str, password, suspended| User {
            name: Username::parse(name).expect("a name"),
            role: Role::Player,
            password,
            suspended,
            last_in: Some(3),
        };
        let users = vec![
            user("luisa", Password::Own("$a".to_owned()), false),
            user("piero", Password::Given("$b".to_owned()), true),
        ];
        book.write(&users).expect("written");
        assert_eq!(book.read(), Ok(Some(users)));
        let mode = std::fs::metadata(&book.0).expect("a file").permissions();
        assert_eq!(mode.mode() & 0o777, 0o600);
        std::fs::write(&book.0, "{rotto").expect("a file");
        assert!(book.read().is_err(), "a broken book is not an empty one");
        std::fs::remove_dir_all(&folder).expect("cleaned");
    }
}
