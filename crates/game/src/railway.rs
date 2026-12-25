//! The game being played.

use bevy::prelude::*;
use sim::map::generate_tunnels;
use sim::saves::{SaveError, SavedGame, SavedView};
use sim::tracks::{TrackEquipment, TrackNetwork};
use sim::trains::Fleet;
use std::sync::atomic::{AtomicU64, Ordering};

/// Decides where the map's tunnels and woods are in a new game.
const DEFAULT_SEED: i32 = 1;

#[derive(Resource)]
pub struct Railway {
    pub fleet: Fleet,
    pub seed: i32,
    /// Tells games apart that are played one after the other.
    number: u64,
}

/// Which game it is, and how often something in it has changed. What was built for one version is
/// right as long as it stays the same.
pub type Version = (u64, u64);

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
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self { fleet, seed, number: NEXT.fetch_add(1, Ordering::Relaxed) }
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

    /// Of everything that is built.
    pub fn network_version(&self) -> Version {
        (self.number, self.network().revision())
    }

    /// Of routes and occupied track.
    pub fn control_version(&self) -> Version {
        (self.number, self.fleet.control().revision())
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
