//! Saves the game and loads it again for the player. Ctrl+S saves it under the name used last.

use crate::camera_rig::CameraRig;
use crate::railway::Railway;
use crate::tools::Tools;
use crate::ui::{Interface, SavesWindow, begun_small};
use bevy::prelude::*;
use sim::saves::{SaveFolder, SavedGame, SavedView};
use std::env;
use std::path::PathBuf;

/// What the player wants done with saved games.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileWish {
    ToggleWindow,
    /// For the main menu.
    List,
    /// Under the name used last. Asks for one if there is none.
    SaveAgain,
    Save(String),
    Load(String),
    Delete(String),
}

#[derive(Resource, Debug)]
pub struct Saves {
    folder: SaveFolder,
    /// The name used last.
    name: String,
}

impl Default for Saves {
    fn default() -> Self {
        Self::within(home_of_data().join("slopsim").join("saves"))
    }
}

/// Where programs of this system keep what belongs to the player.
pub(crate) fn home_of_data() -> PathBuf {
    let folder = |name: &str| env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let known = if cfg!(windows) {
        folder("APPDATA")
    } else if cfg!(target_os = "macos") {
        folder("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        folder("XDG_DATA_HOME").or_else(|| folder("HOME").map(|home| home.join(".local/share")))
    };
    known.unwrap_or_else(|| PathBuf::from("."))
}

impl Saves {
    /// Keeps the files in this folder.
    pub fn within(folder: PathBuf) -> Self {
        Self { folder: SaveFolder::new(folder), name: String::new() }
    }

    pub fn perform(
        &mut self,
        wish: FileWish,
        railway: &mut Railway,
        tools: &mut Tools,
        interface: &mut Interface,
        rig: &mut CameraRig,
    ) {
        match wish {
            FileWish::SaveAgain if !self.name.is_empty() => {
                self.save(self.name.clone(), railway, tools, interface, rig)
            }
            FileWish::SaveAgain | FileWish::ToggleWindow => {
                interface.saves = if interface.is_saving() {
                    None
                } else {
                    let name = if self.name.is_empty() { self.free_name() } else { self.name.clone() };
                    Some(SavesWindow::new(self.folder.list(), name))
                };
            }
            FileWish::List => interface.saves = Some(SavesWindow::new(self.folder.list(), String::new())),
            FileWish::Save(name) => self.save(name, railway, tools, interface, rig),
            FileWish::Load(name) => self.load(name, railway, tools, interface, rig),
            FileWish::Delete(name) => {
                let news = match self.folder.delete(&name) {
                    Ok(()) => Ok(format!("„{name}“ je smazaná")),
                    Err(error) => Err(self.failed("Smazat se nepovedlo", &error)),
                };
                if let Err(problem) = &news {
                    interface.announce(problem.clone(), tools.mode());
                }
                self.tell(interface, news);
            }
        }
    }

    /// Another game has begun, which has not been saved yet.
    pub fn forget_name(&mut self) {
        self.name.clear();
    }

    fn free_name(&self) -> String {
        let names = (1..).map(|i| format!("Hra {i}"));
        names.into_iter().find(|name| !self.folder.has(name)).expect("there are enough numbers")
    }

    fn save(&mut self, name: String, railway: &Railway, tools: &Tools, interface: &mut Interface, rig: &CameraRig) {
        let view = SavedView { focus: rig.target_focus(), size: rig.target_size() };
        let text = SavedGame::of(Some(view), &railway.fleet).write();
        let news = match self.folder.write(&name, &text) {
            Ok(()) => {
                interface.announce(format!("Hra je uložená jako „{name}“."), tools.mode());
                let news = format!("Uloženo jako „{name}“");
                self.name = name;
                Ok(news)
            }
            Err(error) => {
                let problem = self.failed("Uložit se nepovedlo", &error);
                interface.announce(problem.clone(), tools.mode());
                Err(problem)
            }
        };
        self.tell(interface, news);
    }

    fn load(
        &mut self,
        name: String,
        railway: &mut Railway,
        tools: &mut Tools,
        interface: &mut Interface,
        rig: &mut CameraRig,
    ) {
        const FAILURE: &str = "Načíst se nepovedlo";
        // Read whole first: a broken file must not cost the player the game being played.
        let read = self.folder.read(&name).map_err(|error| self.failed(FAILURE, &error)).and_then(|text| {
            let broken = |problem: &str| format!("{FAILURE}: {}", begun_small(problem));
            Railway::read(&text).map_err(|error| broken(&error.to_string()))
        });
        match read {
            Ok((game, view)) => {
                *railway = game;
                tools.reset();
                rig.enter(railway.map(), view);
                interface.begin_anew();
                interface.announce(format!("Načtená hra „{name}“."), tools.mode());
                self.name = name;
            }
            Err(problem) => {
                interface.announce(problem.clone(), tools.mode());
                self.tell(interface, Err(problem));
            }
        }
    }

    /// What the system has to say goes to the log, as the player cannot do much about it.
    fn failed(&self, failure: &str, error: &std::io::Error) -> String {
        warn!("{failure}: {error}");
        failure.into()
    }

    /// Says in the window how it went.
    fn tell(&self, interface: &mut Interface, news: Result<String, String>) {
        if let Some(window) = &mut interface.saves {
            window.list(self.folder.list());
            let is_good = news.is_ok();
            window.news = Some((news.unwrap_or_else(|problem| problem), is_good));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::tracks::{TrackCurve, TrackEquipment};
    use sim::trains::ALL_VEHICLES;

    #[test]
    fn a_game_is_saved_and_loaded() {
        let folder = env::temp_dir().join(format!("slopsim-saves-{}", std::process::id()));
        let mut saves = Saves::within(folder.clone());
        let (mut railway, mut tools) = (Railway::default(), Tools::default());
        let (mut interface, mut rig) = (Interface::default(), CameraRig::default());
        let mut perform = |wish, railway: &mut Railway, interface: &mut Interface| {
            saves.perform(wish, railway, &mut tools, interface, &mut rig);
        };

        // Without a name it has to be asked for.
        perform(FileWish::SaveAgain, &mut railway, &mut interface);
        assert_eq!(interface.saves.as_ref().unwrap().name, "Hra 1");
        perform(FileWish::Save("Hra 1".into()), &mut railway, &mut interface);
        assert_eq!(interface.saves.as_ref().unwrap().games.len(), 1);

        let place = railway.fleet.edit(|network| {
            let curve = TrackCurve::new(Vec2::ZERO, 0.0, 100.0, 0.0);
            let (start, end) = (network.anchor_at(curve.start, 1.0), network.anchor_at(curve.end(), 1.0));
            network.build(start, end, vec![curve], TrackEquipment::default());
            network.find(Vec2::new(50.0, 0.0), 1.0).unwrap()
        });
        railway.fleet.place(place, true, &[ALL_VEHICLES[0]]).unwrap();
        perform(FileWish::SaveAgain, &mut railway, &mut interface);
        railway = Railway::default();
        perform(FileWish::Load("Hra 1".into()), &mut railway, &mut interface);
        assert_eq!(railway.fleet.trains().len(), 1);
        assert!(!interface.is_saving());

        // What cannot be read leaves the game as it was.
        std::fs::write(folder.join("Vadná.json"), "{").unwrap();
        perform(FileWish::ToggleWindow, &mut railway, &mut interface);
        perform(FileWish::Load("Vadná".into()), &mut railway, &mut interface);
        assert_eq!(railway.fleet.trains().len(), 1);
        let news = interface.saves.as_ref().unwrap().news.clone();
        assert_eq!(news, Some(("Načíst se nepovedlo: soubor je poškozený".into(), false)));
        perform(FileWish::Delete("Vadná".into()), &mut railway, &mut interface);
        assert_eq!(interface.saves.as_ref().unwrap().games.len(), 1);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
