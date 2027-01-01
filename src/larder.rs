//! Shelves on the disk for what has been worked out of a map: a folder for
//! each shelf, in the place the system gives to what can be made again.

use std::path::PathBuf;

use game_app::ports::{Larder, SourceError};

/// A folder with the shelves in it.
#[derive(Debug)]
pub struct FolderLarder(pub PathBuf);

impl FolderLarder {
    /// The usual one.
    pub fn usual() -> Self {
        let folder = |name| std::env::var_os(name).filter(|value| !value.is_empty());
        let root = folder("LOCALAPPDATA")
            .or_else(|| folder("XDG_CACHE_HOME"))
            .map(PathBuf::from)
            .or_else(|| folder("HOME").map(|home| PathBuf::from(home).join(".cache")))
            .unwrap_or_else(std::env::temp_dir);
        Self(root.join("Ariminum").join("pronto"))
    }
}

impl Larder for FolderLarder {
    fn take(&self, shelf: &str, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(shelf).join(name)).ok()
    }

    fn put(&self, shelf: &str, name: &str, bytes: &[u8]) -> Result<(), SourceError> {
        let told = |problem: std::io::Error| SourceError(problem.to_string());
        let shelf = self.0.join(shelf);
        std::fs::create_dir_all(&shelf).map_err(told)?;
        // Whole or not at all: under its name it comes only when finished,
        // and two games at once do not write in the same file.
        let half = shelf.join(format!("{name}.{}", std::process::id()));
        let done = std::fs::write(&half, bytes)
            .and_then(|()| std::fs::rename(&half, shelf.join(name)))
            .map_err(told);
        if done.is_err() {
            drop(std::fs::remove_file(&half));
        }
        done
    }

    fn keep_only(&self, shelf: &str) {
        let Ok(all) = std::fs::read_dir(&self.0) else {
            return;
        };
        for old in all.flatten().filter(|one| one.file_name() != shelf) {
            // What cannot be thrown away now will be the next time.
            drop(std::fs::remove_dir_all(old.path()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shelf_keeps_what_it_is_given_until_another_takes_its_place() {
        let folder = std::env::temp_dir().join("ariminum-dispensa-prova");
        drop(std::fs::remove_dir_all(&folder));
        let larder = FolderLarder(folder.clone());
        larder.keep_only("a");
        assert_eq!(larder.take("a", "pianta"), None);
        larder.put("a", "pianta", b"uno").expect("put");
        larder.put("a", "pianta", b"due").expect("put again");
        larder.keep_only("a");
        assert_eq!(larder.take("a", "pianta").as_deref(), Some(&b"due"[..]));
        let files = std::fs::read_dir(folder.join("a")).expect("the shelf");
        assert_eq!(files.count(), 1, "nothing half done is left");
        larder.keep_only("b");
        assert_eq!(larder.take("a", "pianta"), None);
        // Where nothing can be written it is said, and nothing breaks.
        std::fs::write(folder.join("c"), b"a file").expect("written");
        assert!(larder.put("c", "pianta", b"uno").is_err());
        std::fs::remove_dir_all(&folder).expect("removed");
    }
}
