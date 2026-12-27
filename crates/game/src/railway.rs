//! The game being played.

use bevy::prelude::*;
use sim::map::{Map, Tunnel};
use sim::saves::{SaveError, SavedGame, SavedView};
use sim::tracks::{Catenary, TrackEquipment, TrackNetwork};
use sim::trains::Fleet;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Resource)]
pub struct Railway {
    pub fleet: Fleet,
    /// Tells games apart that are played one after the other.
    number: u64,
}

/// Which game it is, and how often something in it has changed. What was built for one version is
/// right as long as it stays the same.
pub type Version = (u64, u64);

/// Lets what a new game looks like be built one part after the other, as all of it in one frame would hold everything up.
/// Every system that builds a part has one of its own.
#[derive(Default)]
pub struct Turn {
    game: Option<u64>,
    waited: u32,
}

impl Turn {
    /// Whether so many frames have been drawn of this game. To be asked in every frame until it says so.
    pub fn has_come(&mut self, version: Version, after: u32) -> bool {
        if self.game != Some(version.0) {
            *self = Self { game: Some(version.0), waited: 0 };
        } else if self.waited < after {
            self.waited += 1;
        }
        self.waited >= after
    }
}

impl Default for Railway {
    fn default() -> Self {
        Self::new(Map::default())
    }
}

impl Railway {
    /// An empty map, but for the tunnels at its edges and the track that leads into them.
    pub fn new(map: Map) -> Self {
        Self::with_tunnels(map, TrackEquipment::default())
    }

    /// The same with a line of two tracks from one tunnel to the other, for a new game.
    pub fn with_line(map: Map, catenary: Catenary) -> Self {
        let equipment = TrackEquipment { catenary, ..TrackEquipment::default() };
        let mut railway = Self::with_tunnels(map, equipment);
        railway.fleet.edit(|network| {
            for curves in map.main_line() {
                let [start, end] =
                    [curves[0].start, curves[curves.len() - 1].end()].map(|at| network.anchor_at(at, 0.2));
                network.build(start, end, curves, equipment);
            }
            // The player may change it, but not by undoing what they have not done.
            network.forget_steps();
        });
        railway
    }

    fn with_tunnels(map: Map, equipment: TrackEquipment) -> Self {
        let mut fleet = Fleet::default();
        fleet.edit(|network| {
            network.set_map(map);
            let tunnels = map.tunnels();
            tunnels.iter().for_each(|tunnel| network.add_obstacle(tunnel.hill()));
            for track in tunnels.iter().flat_map(Tunnel::tracks) {
                network.add_fixed(track, equipment);
            }
        });
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self { fleet, number: NEXT.fetch_add(1, Ordering::Relaxed) }
    }

    /// Reads a saved game, and where its player was looking.
    pub fn read(text: &str) -> Result<(Self, Option<SavedView>), SaveError> {
        let saved = SavedGame::read(text)?;
        let view = saved.view;
        let mut railway = Self::new(saved.map());
        saved.play(&mut railway.fleet);
        Ok((railway, view))
    }

    pub fn map(&self) -> &Map {
        self.network().map()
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
    fn parts_of_a_new_game_wait_for_their_turn() {
        let mut turn = Turn::default();
        let mut come = |version| turn.has_come(version, 2);
        assert_eq!([come((7, 0)), come((7, 0)), come((7, 1)), come((7, 2))], [false, false, true, true]);
        assert_eq!([come((8, 0)), come((8, 0)), come((8, 0))], [false, false, true]);
        assert!(Turn::default().has_come((7, 0), 0));
    }

    #[test]
    fn a_new_map_has_tunnels() {
        let railway = Railway::default();
        assert_eq!(railway.network().segments().len(), 4);
        assert_eq!(railway.network().obstacles().len(), 2);
    }

    #[test]
    fn a_new_game_has_a_line_between_them() {
        let mut railway = Railway::with_line(Map::of(5), Catenary::Ac25kV);
        assert!(railway.network().dead_ends().is_empty());
        assert!(railway.network().segments().values().all(|s| s.equipment.catenary == Catenary::Ac25kV));
        assert!(!railway.fleet.edit(TrackNetwork::undo), "there is nothing to undo yet");
    }

    #[test]
    fn jihlava_is_read() {
        let (railway, _) = Railway::read(include_str!("../../../tests/golden/jihlava_start.json")).unwrap();
        assert_eq!(railway.network().segments().len(), 1218);
        assert_eq!(railway.fleet.trains().len(), 14);
        assert!(Railway::read("{}").is_err());
    }
}
