use std::cmp::Reverse;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{fs, io};

pub const LONGEST_NAME: usize = 40;
const ENDING: &str = "json";

/// Saved games in a folder, one file each, named by the player.
#[derive(Clone, Debug)]
pub struct SaveFolder {
    folder: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedFile {
    pub name: String,
    pub saved: SystemTime,
}

impl SaveFolder {
    pub fn new(folder: impl AsRef<Path>) -> Self {
        Self { folder: folder.as_ref().to_owned() }
    }

    /// What there is, the newest first. Nothing if the folder cannot be read.
    pub fn list(&self) -> Vec<SavedFile> {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let mut files: Vec<SavedFile> = entries
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && path.extension().is_some_and(|e| e == ENDING))
            .filter_map(|path| {
                Some(SavedFile {
                    name: path.file_stem()?.to_string_lossy().into_owned(),
                    saved: path.metadata().and_then(|m| m.modified()).ok()?,
                })
            })
            .collect();
        files.sort_by_key(|file| Reverse(file.saved));
        files
    }

    pub fn has(&self, name: &str) -> bool {
        self.file_of(name).is_file()
    }

    /// Replaces an older one of the same name, which stays as it was if anything goes wrong.
    pub fn write(&self, name: &str, text: &str) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let file = self.file_of(name);
        let draft = file.with_added_extension("tmp");
        fs::write(&draft, text)?;
        fs::rename(draft, file)
    }

    pub fn read(&self, name: &str) -> io::Result<String> {
        fs::read_to_string(self.file_of(name))
    }

    pub fn delete(&self, name: &str) -> io::Result<()> {
        fs::remove_file(self.file_of(name))
    }

    fn file_of(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{}.{ENDING}", clean_name(name)))
    }
}

/// The name as it can be used for a file on any system. Empty if nothing is left of it.
pub fn clean_name(name: &str) -> String {
    let kept: String = name.chars().filter(|c| !c.is_control() && !"<>:\"/\\|?*".contains(*c)).collect();
    let kept = kept.trim().trim_matches('.').trim();
    kept.chars().take(LONGEST_NAME).collect::<String>().trim().to_owned()
}
