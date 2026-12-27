//! What every station consists of. A station is what lies between entry signals (SŽ D1, article 11). Platforms without them are
//! a stop on the line.

use super::diagram::{self, Diagram};
use crate::math::{Vec2, most, sum};
use crate::signals::lines::{Chain, Lines};
use crate::signals::{Names, SignalType};
use crate::tracks::TrackNetwork;
use crate::trains::Train;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Metres from a place that a name was given to, or from the middle of a track under a platform, to that track.
const NEAR: f32 = 3.0;
/// The same from a building.
const NEAR_BUILDING: f32 = 250.0;

/// A station or a stop.
#[derive(Clone, Debug)]
pub struct StationLayout {
    /// That of the named station it is, or else of its first entry signal. No two things on the map share one.
    pub id: i32,
    /// None until somebody names it, or builds a platform.
    pub name: Option<String>,
    pub is_stop: bool,
    /// It lies off the map, behind a tunnel. Trains appear and vanish in it.
    pub is_beyond: bool,
    /// Entry signals, by their numbers.
    pub entries: Vec<i32>,
    pub segments: BTreeSet<i32>,
    /// From the left to the right on the way to the end of the line.
    pub tracks: Vec<StationTrack>,
    /// Along the line, in metres.
    pub length: f32,
    pub switches: usize,
    /// Without boards.
    pub signals: usize,
    pub platforms: Vec<i32>,
    pub buildings: Vec<i32>,
    pub diagram: Diagram,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StationTrack {
    pub name: String,
    pub segments: Vec<i32>,
    pub length: f32,
    /// Numbers of the platforms beside it.
    pub platforms: Vec<i32>,
    /// Somewhere in its middle.
    pub place: Vec2,
}

impl StationLayout {
    pub fn shown_name(&self) -> &str {
        self.name.as_deref().unwrap_or("Bez názvu")
    }

    /// Whether any of a train is in it.
    pub fn holds(&self, train: &Train) -> bool {
        train.segments().any(|segment| self.segments.contains(&segment))
    }

    /// Whether a train is on its way to it or through it.
    pub fn expects(&self, train: &Train) -> bool {
        let is_on_way =
            |trip: &crate::trains::Trip| trip.path.iter().any(|way| self.segments.contains(&way.segment_id));
        !self.holds(train) && train.trip().is_some_and(is_on_way)
    }

    /// The middle of its platforms, or else of its track.
    pub fn middle(&self, network: &TrackNetwork) -> Vec2 {
        let platforms = self.platforms.iter().map(|id| {
            let platform = &network.platforms()[id];
            platform.point_at(platform.length() / 2.0, 0.0)
        });
        let buildings = self.buildings.iter().map(|id| network.buildings()[id].place);
        let tracks = self.tracks.iter().map(|track| track.place);
        let segments = self.segments.iter().map(|id| network.curve(*id).point_at(network.curve(*id).length / 2.0));
        [platforms.collect::<Vec<_>>(), tracks.collect(), buildings.collect(), segments.collect()]
            .into_iter()
            .find(|places| !places.is_empty())
            .map_or(Vec2::ZERO, |places| places.iter().sum::<Vec2>() / places.len() as f32)
    }
}

/// All stations and stops, by their names. Those without one come last.
pub fn all(network: &TrackNetwork, names: &Names) -> Vec<StationLayout> {
    let lines = Lines::of(network);
    let mut entries: BTreeMap<usize, Vec<i32>> = BTreeMap::new();
    for signal in network.signals().values().filter(|signal| signal.kind == SignalType::Entry) {
        if let Some(inside) = network.departures(signal).first() {
            entries.entry(lines.regions[&inside.segment_id]).or_default().push(signal.id);
        }
    }
    let under = tracks_under_platforms(network);

    // How much of every named station is in which part of the track. The largest one gives its name to all of it.
    let mut shares: BTreeMap<usize, BTreeMap<i32, usize>> = BTreeMap::new();
    for platform in network.platforms().values() {
        if let Some(segment) = under[&platform.id].first() {
            *shares.entry(lines.regions[segment]).or_default().entry(platform.station_id).or_default() += 2;
        }
    }
    for building in network.buildings().values() {
        if let Some(track) = network.find(building.place, NEAR_BUILDING) {
            *shares.entry(lines.regions[&track.segment_id]).or_default().entry(building.station_id).or_default() += 1;
        }
    }
    let mut chosen: HashMap<i32, (usize, usize)> = HashMap::new();
    for region in entries.keys() {
        let found = shares.get(region).into_iter().flatten();
        let Some((station, share)) = found.max_by_key(|(station, share)| (**share, -**station)) else { continue };
        let known = chosen.entry(*station).or_insert((*region, *share));
        if *share > known.1 {
            *known = (*region, *share);
        }
    }
    let name_of: HashMap<usize, i32> = chosen.iter().map(|(station, (region, _))| (*region, *station)).collect();
    let mut given: HashMap<usize, &str> = HashMap::new();
    for named in network.station_names() {
        if let Some(track) = network.find(named.place, NEAR) {
            given.insert(lines.regions[&track.segment_id], &named.name);
        }
    }

    let mut segments: HashMap<usize, BTreeSet<i32>> = HashMap::new();
    for (segment, region) in &lines.regions {
        segments.entry(*region).or_default().insert(*segment);
    }
    let maker = Maker { network, names, lines: &lines, under: &under };
    let mut all: Vec<StationLayout> = Vec::new();
    for (region, entries) in entries {
        let station = name_of.get(&region).copied();
        let name = station.map(|id| network.stations()[&id].name.clone());
        let name = name.or_else(|| given.get(&region).map(|name| (*name).to_owned()));
        let id = station.unwrap_or(entries[0]);
        all.push(maker.make(id, name, entries, segments.remove(&region).unwrap_or_default()));
    }
    for station in network.stations().values().filter(|station| !chosen.contains_key(&station.id)) {
        let platforms = network.platforms().values().filter(|platform| platform.station_id == station.id);
        let segments = platforms.flat_map(|platform| under[&platform.id].iter().copied()).collect();
        all.push(maker.make(station.id, Some(station.name.clone()), Vec::new(), segments));
    }
    all.sort_by_key(|station| (station.name.is_none(), station.name.clone(), station.id));
    all
}

struct Maker<'a> {
    network: &'a TrackNetwork,
    names: &'a Names,
    lines: &'a Lines<'a>,
    under: &'a HashMap<i32, Vec<i32>>,
}

impl Maker<'_> {
    fn make(&self, id: i32, name: Option<String>, entries: Vec<i32>, segments: BTreeSet<i32>) -> StationLayout {
        let network = self.network;
        let list: Vec<i32> = segments.iter().copied().collect();
        let chains = self.lines.chains_of(&list);
        let platforms: Vec<i32> =
            network.platforms().values().filter(|platform| platform.station_id == id).map(|p| p.id).collect();
        let buildings =
            network.buildings().values().filter(|building| building.station_id == id).map(|b| b.id).collect();
        let nodes: BTreeSet<i32> =
            list.iter().flat_map(|id| [false, true].map(|end| network.segment(*id).node_at(end))).collect();
        let is_switch = |node: &&i32| {
            let ways = network
                .segments_at(**node)
                .iter()
                .flat_map(|segment| [true, false].map(|forward| crate::tracks::TrackTravel::new(segment.id, forward)));
            ways.filter(|way| network.node_at_end(*way).id == **node).any(|way| network.continuations(way).len() > 1)
        };
        let signals = nodes.iter().flat_map(|node| network.signals_at(*node));
        let course = |id: &i32| self.lines.courses[id];
        let from = list.iter().map(|id| course(id).from).fold(f32::INFINITY, f32::min);
        let to = most(list.iter().map(|id| course(id).from + network.length_of(course(id).onward)));
        StationLayout {
            id,
            name,
            is_stop: entries.is_empty(),
            is_beyond: super::beyond::is_beyond(network, &entries),
            tracks: self.tracks_of(&chains, &platforms),
            length: if list.is_empty() { 0.0 } else { to - from },
            switches: nodes.iter().filter(is_switch).count(),
            signals: signals.filter(|signal| !signal.kind.is_speed_board()).count(),
            diagram: diagram::draw(network, self.names, self.lines, &list, &chains, &platforms),
            entries,
            segments,
            platforms,
            buildings,
        }
    }

    fn tracks_of(&self, chains: &[Chain], platforms: &[i32]) -> Vec<StationTrack> {
        let network = self.network;
        let mut tracks: Vec<StationTrack> = Vec::new();
        for way in chains.iter().flat_map(|chain| &chain.ways) {
            let Some(name) = self.names.track(way.segment_id) else { continue };
            match tracks.iter_mut().find(|track| track.name == name) {
                Some(track) => track.segments.push(way.segment_id),
                None => tracks.push(StationTrack {
                    name: name.to_owned(),
                    segments: vec![way.segment_id],
                    length: 0.0,
                    platforms: Vec::new(),
                    place: Vec2::ZERO,
                }),
            }
        }
        for track in &mut tracks {
            track.length = sum(track.segments.iter().map(|id| network.curve(*id).length));
            let mut left = track.length / 2.0;
            for id in &track.segments {
                let curve = network.curve(*id);
                if left <= curve.length {
                    track.place = curve.point_at(left);
                    break;
                }
                left -= curve.length;
            }
            // Those between two tracks have an edge along both.
            let is_at_edge = |id: &i32| {
                let platform = &network.platforms()[id];
                points_of(network, &track.segments).any(|point| platform.is_beside(point))
            };
            let beside = platforms
                .iter()
                .filter(|id| self.under[id].iter().any(|s| track.segments.contains(s)) || is_at_edge(id));
            track.platforms = beside.map(|id| network.platforms()[id].number).collect();
            track.platforms.sort_unstable();
            track.platforms.dedup();
        }
        // 2 before 10, and 2a after 2.
        tracks.sort_by_key(|track| {
            let digits = track.name.find(|c: char| !c.is_ascii_digit()).unwrap_or(track.name.len());
            (track.name[..digits].parse::<i32>().unwrap_or(i32::MAX), track.name.clone())
        });
        tracks
    }
}

/// Places along track, not far from each other.
fn points_of<'a>(network: &'a TrackNetwork, segments: &'a [i32]) -> impl Iterator<Item = Vec2> + 'a {
    const STEP: f32 = 20.0;
    segments.iter().map(|id| network.curve(*id)).flat_map(|curve| {
        let steps = (curve.length / STEP).ceil().max(1.0) as i32;
        (0..steps).map(move |i| curve.point_at(curve.length * (i as f32 + 0.5) / steps as f32))
    })
}

/// The segments beside every platform, in the order it is walked along.
fn tracks_under_platforms(network: &TrackNetwork) -> HashMap<i32, Vec<i32>> {
    const STEP: f32 = 10.0;
    let along = |platform: &super::Platform| {
        let steps = (platform.length() / STEP).ceil().max(1.0) as i32;
        let mut found: Vec<i32> = (0..=steps)
            .filter_map(|i| {
                let (curve, at) = platform.curve_at(platform.length() * i as f32 / steps as f32);
                network.find(curve.point_at(at), NEAR).map(|track| track.segment_id)
            })
            .collect();
        found.dedup();
        found
    };
    network.platforms().values().map(|platform| (platform.id, along(platform))).collect()
}
