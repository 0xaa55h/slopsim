use crate::map::{Map, PlantKind};
use crate::math::Vec2;
use crate::signals::SavedControl;
use crate::tile_grid::GroundType;
use crate::tracks::{GroundRun, SavedNetwork, TrackTravel};
use crate::trains::{Fleet, SavedFleet, vehicle_named};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::{error, fmt};

/// Where the camera was.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SavedView {
    /// What it looks at.
    pub focus: Vec2,
    /// Metres of its view height.
    pub size: f32,
}

/// A whole game as it is written to a file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SavedGame {
    pub version: i32,
    /// Of the map it belongs to.
    pub seed: i32,
    #[serde(default = "usual_tiles", skip_serializing_if = "is_usual")]
    pub tiles: i32,
    #[serde(default = "yes", skip_serializing_if = "Clone::clone")]
    pub has_tunnels: bool,
    pub view: Option<SavedView>,
    pub network: SavedNetwork,
    pub control: SavedControl,
    pub fleet: SavedFleet,
}

fn usual_tiles() -> i32 {
    Map::TILES
}

fn is_usual(tiles: &i32) -> bool {
    *tiles == Map::TILES
}

fn yes() -> bool {
    true
}

/// Why a file cannot be played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveError {
    TooNew,
    Broken,
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::TooNew => "Hru uložila novější verze",
            Self::Broken => "Soubor je poškozený",
        })
    }
}

impl error::Error for SaveError {}

/// The version alone, which can be read from files of any version.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Header {
    version: i32,
}

impl SavedGame {
    /// Goes up when files of older games can no longer be read as they are.
    pub const CURRENT_VERSION: i32 = 1;

    pub fn of(view: Option<SavedView>, fleet: &Fleet) -> Self {
        let Map { seed, tiles, has_tunnels } = *fleet.network().map();
        Self {
            version: Self::CURRENT_VERSION,
            seed,
            tiles,
            has_tunnels,
            view,
            network: fleet.network().save(),
            control: fleet.control().save(),
            fleet: fleet.save(),
        }
    }

    pub fn write(&self) -> String {
        serde_json::to_string(self).expect("games consist of plain values only")
    }

    /// Reads a game and makes sure that it holds together, so that loading it cannot fail halfway.
    pub fn read(text: &str) -> Result<Self, SaveError> {
        if serde_json::from_str::<Header>(text).is_ok_and(|header| header.version > Self::CURRENT_VERSION) {
            return Err(SaveError::TooNew);
        }
        let game: Self = serde_json::from_str(text).map_err(|_| SaveError::Broken)?;
        if game.is_whole() { Ok(game) } else { Err(SaveError::Broken) }
    }

    /// The ground it is played on.
    pub fn map(&self) -> Map {
        Map { seed: self.seed, tiles: self.tiles, has_tunnels: self.has_tunnels }
    }

    /// Puts this game in the place of the one being played. The hills of its map have to be there.
    pub fn play(self, fleet: &mut Fleet) {
        fleet.clear();
        let map = self.map();
        fleet.edit(|network| {
            network.set_map(map);
            network.load(self.network);
        });
        fleet.control_mut().load(self.control);
        fleet.load(self.fleet);
    }

    /// Whether everything it refers to is in it.
    fn is_whole(&self) -> bool {
        (1..=Map::MOST_TILES).contains(&self.tiles)
            && self.is_network_whole()
            && self.is_control_whole()
            && self.is_fleet_whole()
    }

    fn is_network_whole(&self) -> bool {
        let network = &self.network;
        let is_unique = are_unique(network.nodes.iter().map(|n| n.id))
            && are_unique(network.segments.iter().map(|s| s.id))
            && are_unique(network.signals.iter().map(|s| s.id))
            && are_unique(network.platforms.iter().map(|p| p.id))
            && are_unique(network.crosswalks.iter().map(|c| c.id))
            && are_unique(network.buildings.iter().map(|b| b.id))
            && are_unique(network.stations.iter().map(|s| s.id));
        let nodes = self.nodes();
        let stations: HashSet<i32> = network.stations.iter().map(|s| s.id).collect();
        is_unique
            && are_apart(&network.ground, self.tiles * self.tiles)
            && network
                .segments
                .iter()
                .all(|s| nodes.contains(&s.start_node) && nodes.contains(&s.end_node) && s.curve.length > 0.0)
            && network.signals.iter().all(|s| nodes.contains(&s.node_id))
            && network.platforms.iter().all(|p| {
                !p.path().is_empty() && stations.contains(&p.station_id) && p.widths().is_none_or(|w| w.len() > 1)
            })
            && network.buildings.iter().all(|b| stations.contains(&b.station_id))
            && network.planted.iter().flatten().all(|p| p.kind != PlantKind::Grass && p.size > 0.0 && p.size < 50.0)
    }

    fn is_control_whole(&self) -> bool {
        let (nodes, segments) = (self.nodes(), self.segments());
        let signals: HashSet<i32> = self.network.signals.iter().map(|s| s.id).collect();
        let control = &self.control;
        control.routes.iter().all(|r| {
            !r.path.is_empty()
                && !r.locked.is_empty()
                && are_there(&segments, &r.path)
                && are_there(&segments, &r.line)
                && r.locked.iter().all(|id| segments.contains(id))
                && r.start_signal.is_none_or(|id| signals.contains(&id))
        }) && control.occupied.iter().all(|id| segments.contains(id))
            && control.switches.iter().all(|(node, leg)| nodes.contains(node) && segments.contains(leg))
            && control.directions.keys().all(|id| segments.contains(id))
    }

    fn is_fleet_whole(&self) -> bool {
        let trains = &self.fleet.trains;
        let segments = self.segments();
        let ids: HashSet<i32> = trains.iter().map(|t| t.id).collect();
        self.fleet.categories.as_ref().is_none_or(|list| list.is_whole())
            && self.fleet.time.is_none_or(|time| time.is_whole())
            && are_unique(self.fleet.timetables.iter().map(|timetable| timetable.id))
            && self.fleet.timetables.iter().flat_map(|own| &own.vehicles).all(|name| vehicle_named(name).is_some())
            && are_unique(trains.iter().map(|t| t.id))
            && are_unique(trains.iter().flat_map(|t| &t.cars).map(|c| c.id))
            && trains.iter().all(|t| {
                let Some(head) = t.steps.last() else {
                    return false;
                };
                !t.cars.is_empty()
                    && t.cars
                        .iter()
                        .all(|c| vehicle_named(&c.icon).is_some_and(|vehicle| !c.is_loaded || vehicle.load.is_some()))
                    && t.steps.iter().all(|s| segments.contains(&s.travel.segment_id))
                    && t.trip.as_ref().is_none_or(|trip| {
                        trip.path.first() == Some(&head.travel)
                            && are_there(&segments, &trip.path)
                            && trip.routes.iter().all(|i| *i < self.control.routes.len())
                            && (trip.is_cancelled
                                || trip.destination.couple_to.is_none_or(|other| ids.contains(&other)))
                    })
            })
    }

    fn nodes(&self) -> HashSet<i32> {
        self.network.nodes.iter().map(|n| n.id).collect()
    }

    fn segments(&self) -> HashSet<i32> {
        self.network.segments.iter().map(|s| s.id).collect()
    }
}

fn are_unique(ids: impl IntoIterator<Item = i32>) -> bool {
    let mut seen = HashSet::new();
    ids.into_iter().all(|id| seen.insert(id))
}

/// Whether runs of painted tiles follow each other within so many tiles.
fn are_apart(ground: &[GroundRun], tiles: i32) -> bool {
    let mut from = 0;
    ground.iter().all(|run| {
        let is_right = run.from >= from && (1..=tiles).contains(&run.count) && run.from <= tiles - run.count;
        from = if is_right { run.from + run.count } else { tiles };
        is_right && run.kind != GroundType::Grass
    })
}

fn are_there(segments: &HashSet<i32>, way: &[TrackTravel]) -> bool {
    way.iter().all(|t| segments.contains(&t.segment_id))
}
