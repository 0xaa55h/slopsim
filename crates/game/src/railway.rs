//! The game being played.

use bevy::prelude::*;
use sim::map::generate_tunnels;
use sim::saves::{SaveError, SavedGame, SavedView};
use sim::tracks::{TrackEquipment, TrackNetwork};
use sim::trains::Fleet;

/// Decides where the map's tunnels and woods are in a new game.
const DEFAULT_SEED: i32 = 1;

#[derive(Resource)]
pub struct Railway {
    pub fleet: Fleet,
    pub seed: i32,
}

impl Default for Railway {
    fn default() -> Self {
        Self::new(DEFAULT_SEED)
    }
}

impl Railway {
    /// An empty map, but for the tunnels at its edges and the track that leads into them.
    pub fn new(seed: i32) -> Self {
        let mut fleet = Fleet::default();
        fleet.edit(|network| {
            for tunnel in generate_tunnels(seed) {
                network.add_obstacle(tunnel.hill());
                for track in tunnel.tracks() {
                    network.add_fixed(track, TrackEquipment::default());
                }
            }
        });
        Self { fleet, seed }
    }

    /// Reads a saved game, and where its player was looking.
    pub fn read(text: &str) -> Result<(Self, Option<SavedView>), SaveError> {
        let saved = SavedGame::read(text)?;
        let view = saved.view;
        let mut railway = Self::new(saved.seed);
        saved.play(&mut railway.fleet);
        Ok((railway, view))
    }

    pub fn network(&self) -> &TrackNetwork {
        self.fleet.network()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_map_has_tunnels() {
        let railway = Railway::default();
        assert_eq!(railway.network().segments().len(), 4);
        assert_eq!(railway.network().obstacles().len(), 2);
    }

    #[test]
    fn jihlava_is_read() {
        let (railway, _) = Railway::read(include_str!("../../../tests/golden/jihlava_start.json")).unwrap();
        assert_eq!(railway.network().segments().len(), 1218);
        assert_eq!(railway.fleet.trains().len(), 14);
        assert!(Railway::read("{}").is_err());
    }
}
