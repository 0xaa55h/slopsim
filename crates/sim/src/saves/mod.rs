//! Games in files.

mod folder;
mod game;

pub use folder::{LONGEST_NAME, SaveFolder, SavedFile, clean_name};
pub use game::{SaveError, SavedGame, SavedView};
