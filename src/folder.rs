//! The folder of who plays: what is meant to be found, changed and sent. It is
//! in their home, where one looks first, and not beside the program, which is
//! thrown away with every new one.

use std::path::PathBuf;

use game_app::ports::{Folder, SourceError};

/// What the names of its files end with.
const KIND: &str = "txt";

/// A folder of the computer.
#[derive(Debug)]
pub struct HomeFolder(pub PathBuf);

impl HomeFolder {
    /// The usual one; beside the program if the system names no home.
    pub fn usual() -> Self {
        let home = ["USERPROFILE", "HOME"]
            .into_iter()
            .filter_map(std::env::var_os)
            .find(|value| !value.is_empty());
        Self(home.map(PathBuf::from).unwrap_or_default().join("Ariminum"))
    }
}

impl Folder for HomeFolder {
    fn keep(&self, shelf: &str, name: &str, text: &str) -> Result<String, SourceError> {
        let told = |problem: std::io::Error| SourceError(problem.to_string());
        let shelf = self.0.join(shelf);
        std::fs::create_dir_all(&shelf).map_err(told)?;
        let file = shelf.join(name).with_extension(KIND);
        std::fs::write(&file, text).map_err(told)?;
        Ok(file.display().to_string())
    }

    fn names(&self, shelf: &str) -> Vec<String> {
        let files = std::fs::read_dir(self.0.join(shelf));
        let mut names: Vec<String> = files
            .into_iter()
            .flatten()
            .flatten()
            .map(|file| file.path())
            .filter(|file| file.extension().is_some_and(|kind| kind == KIND))
            .filter_map(|file| Some(file.file_stem()?.to_str()?.to_owned()))
            .collect();
        names.sort();
        names
    }

    fn take(&self, shelf: &str, name: &str) -> Option<String> {
        std::fs::read_to_string(self.0.join(shelf).join(name).with_extension(KIND)).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_kept_is_found_by_its_name() {
        let root = std::env::temp_dir().join("3dgame-cartella-prova");
        let folder = HomeFolder(root.clone());
        assert_eq!(folder.names("regolazioni"), Vec::<String>::new());
        let said = folder.keep("regolazioni", "Mia 1", "ciao").expect("kept");
        assert!(said.ends_with("Mia 1.txt"), "{said}");
        assert_eq!(folder.names("regolazioni"), ["Mia 1"]);
        assert_eq!(folder.take("regolazioni", "Mia 1").as_deref(), Some("ciao"));
        std::fs::remove_dir_all(&root).expect("removed");
    }
}
