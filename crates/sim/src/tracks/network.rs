use super::nearby::{SegmentSquares, Surroundings};
use super::path_finder::{self, Distances, Question, TrackPath};
use super::{TrackCurve, TrackEquipment, TrackGuide};
use crate::map::{Cell, Map, Plant, Tunnel, cell_of};
use crate::math::{Rect, Vec2, min_by_key};
use crate::signals::{NamedPlace, SignalType, TrackSignal};
use crate::stations::{Crosswalk, NamedStation, Platform, StationBuilding, next_station_name};
use crate::tile_grid::GroundType;
use imbl::{OrdMap, OrdSet};
use rustc_hash::{FxHashMap, FxHashSet};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::f32::consts::PI;
use std::sync::{Arc, Mutex, OnceLock};

/// A joint. Its heading splits it into two sides; trains pass from one side to the other.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct TrackNode {
    pub id: i32,
    pub position: Vec2,
    pub heading: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct TrackSegment {
    pub id: i32,
    pub curve: TrackCurve,
    pub start_node: i32,
    pub end_node: i32,
    pub equipment: TrackEquipment,
    /// Part of the map: the player cannot remove it.
    #[serde(default)]
    pub fixed: bool,
}

impl TrackSegment {
    pub fn touches(&self, node: i32) -> bool {
        self.start_node == node || self.end_node == node
    }

    /// The joint that travel in this direction leads to.
    pub fn node_at(&self, end: bool) -> i32 {
        if end { self.end_node } else { self.start_node }
    }
}

/// A place on the network: metres from the segment's start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct TrackPosition {
    pub segment_id: i32,
    pub distance: f32,
}

impl TrackPosition {
    pub const fn new(segment_id: i32, distance: f32) -> Self {
        Self { segment_id, distance }
    }
}

/// Travel along a segment, from its start to its end if forward.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct TrackTravel {
    pub segment_id: i32,
    pub forward: bool,
}

impl TrackTravel {
    pub const fn new(segment_id: i32, forward: bool) -> Self {
        Self { segment_id, forward }
    }

    pub const fn reversed(self) -> Self {
        Self { forward: !self.forward, ..self }
    }

    /// Turns metres from the segment's start into metres of this travel, and back.
    pub fn along(self, length: f32, distance: f32) -> f32 {
        if self.forward { distance } else { length - distance }
    }
}

/// Where a new track may start or end.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackAnchor {
    pub position: Vec2,
    /// The directions track may leave in; empty on free ground, where any will do.
    pub headings: Vec<f32>,
    pub node_id: Option<i32>,
    pub segment_id: Option<i32>,
    /// Keeps it beside other track.
    pub guide: Option<TrackGuide>,
}

impl TrackAnchor {
    pub fn free(position: Vec2) -> Self {
        Self { position, headings: Vec::new(), node_id: None, segment_id: None, guide: None }
    }

    /// A place beside other track, that new track leaves in line with it.
    pub fn beside(position: Vec2, heading: f32, guide: TrackGuide) -> Self {
        Self { headings: vec![heading, heading + PI], guide: Some(guide), ..Self::free(position) }
    }

    pub fn is_attached(&self) -> bool {
        self.node_id.is_some() || self.segment_id.is_some()
    }
}

/// A part of a segment, in metres from its start, and what it is to be fitted with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RefitPart {
    pub segment_id: i32,
    pub from: f32,
    pub to: f32,
    pub equipment: TrackEquipment,
}

/// One new track: where it starts and ends, and the curves between.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackJob {
    pub start: TrackAnchor,
    pub end: TrackAnchor,
    pub curves: Vec<TrackCurve>,
}

/// Where track just ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeadEnd {
    pub node: TrackNode,
    /// The direction of trains that arrive there.
    pub heading: f32,
    pub segment: TrackSegment,
}

/// Everything a network consists of, to be kept in a file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SavedNetwork {
    pub nodes: Vec<TrackNode>,
    pub segments: Vec<TrackSegment>,
    pub signals: Vec<TrackSignal>,
    pub platforms: Vec<Platform>,
    pub crosswalks: Vec<Crosswalk>,
    pub buildings: Vec<StationBuilding>,
    pub stations: Vec<NamedStation>,
    pub bare_spots: Vec<Vec2>,
    pub next_id: i32,
    pub planted: Option<Vec<Plant>>,
    pub felled: Option<Vec<Vec2>>,
    /// Those that are not called what the game would call them, by their numbers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub signal_names: Vec<(i32, String)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub track_names: Vec<NamedPlace>,
    /// Of stations without a platform or a building.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub station_names: Vec<NamedPlace>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tunnels: Vec<Tunnel>,
    /// Painted ground, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ground: Vec<GroundRun>,
}

/// So many tiles in a row with the same paint, by the number of the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct GroundRun {
    pub from: i32,
    pub count: i32,
    pub kind: GroundType,
}

fn runs_of(ground: &OrdMap<i32, GroundType>) -> Vec<GroundRun> {
    let mut runs: Vec<GroundRun> = Vec::new();
    for (&tile, &kind) in ground {
        match runs.last_mut() {
            Some(run) if run.kind == kind && run.from + run.count == tile => run.count += 1,
            _ => runs.push(GroundRun { from: tile, count: 1, kind }),
        }
    }
    runs
}

/// What happened to a network, for those who keep something about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkChange {
    /// A segment became two, given in order from its start. A [`NetworkChange::Edited`] follows.
    Split { whole: i32, first: i32, second: i32 },
    /// Everything is gone. What comes after may have the same numbers, but is something else.
    Cleared,
    /// One step of the player's, or undoing it, is complete.
    Edited,
}

#[derive(Clone, Default)]
struct State {
    nodes: OrdMap<i32, TrackNode>,
    segments: OrdMap<i32, TrackSegment>,
    signals: OrdMap<i32, TrackSignal>,
    platforms: OrdMap<i32, Platform>,
    crosswalks: OrdMap<i32, Crosswalk>,
    buildings: OrdMap<i32, StationBuilding>,
    stations: OrdMap<i32, NamedStation>,
    bare_spots: Vec<Vec2>,
    planted: OrdSet<Plant>,
    felled: OrdSet<Cell>,
    signal_names: OrdMap<i32, String>,
    track_names: Vec<NamedPlace>,
    station_names: Vec<NamedPlace>,
    tunnels: Vec<Tunnel>,
    ground: OrdMap<i32, GroundType>,
}

impl State {
    /// The station with this number, or a new one if there is none.
    fn station(&mut self, id: i32, next_id: &mut i32) -> i32 {
        if self.stations.contains_key(&id) {
            return id;
        }
        let id = take(next_id);
        let name = next_station_name(self.stations.values());
        self.stations.insert(id, NamedStation { id, name });
        id
    }

    fn drop_empty_stations(&mut self) {
        let used: HashSet<i32> = self
            .platforms
            .values()
            .map(|p| p.station_id)
            .chain(self.buildings.values().map(|b| b.station_id))
            .collect();
        self.stations =
            self.stations.iter().filter(|(id, _)| used.contains(id)).map(|(id, s)| (*id, s.clone())).collect();
    }
}

fn take(next_id: &mut i32) -> i32 {
    *next_id += 1;
    *next_id - 1
}

fn by_id<T>(items: Vec<T>, id: impl Fn(&T) -> i32) -> OrdMap<i32, T>
where
    T: Clone,
{
    items.into_iter().map(|item| (id(&item), item)).collect()
}

// From a track to the masts that belong to it.
const MAST_REACH: f32 = 4.0;

/// Joints, segments, signals and what belongs to stations, with undo.
///
/// Whoever owns a network passes on what [`TrackNetwork::take_changes`] tells after each edit.
#[derive(Default)]
pub struct TrackNetwork {
    map: Map,
    state: State,
    undo: Vec<State>,
    obstacles: Vec<Rect>,
    last_id: i32,
    changes: Vec<NetworkChange>,
    revision: u64,
    // Made when first needed after a change.
    segments_at: OnceLock<FxHashMap<i32, Vec<TrackSegment>>>,
    signals_at: OnceLock<FxHashMap<i32, Vec<TrackSignal>>>,
    squares: OnceLock<SegmentSquares>,
    ends: OnceLock<FxHashMap<TrackTravel, TravelEnd>>,
    // All track that can be reached from somewhere without turning round.
    reached: Mutex<FxHashMap<TrackTravel, Arc<FxHashSet<TrackTravel>>>>,
    // Trains that wait ask for the same ways again and again.
    ways: Mutex<FxHashMap<Question, Option<TrackPath>>>,
    // How far it is from everywhere to where trains go.
    distances: Mutex<FxHashMap<Vec<TrackTravel>, Arc<Distances>>>,
}

/// From so many places at once it is remembered what can be reached.
const MOST_REACHED: usize = 128;
/// So many ways are remembered.
const MOST_WAYS: usize = 2048;

/// What a train finds at the end of a segment.
struct TravelEnd {
    node: i32,
    /// On which side of the joint it goes on.
    ahead: bool,
    onward: Vec<TrackTravel>,
    /// Of the segment.
    length: f32,
}

impl TrackNetwork {
    pub fn new() -> Self {
        Self::default()
    }

    /// The ground it lies on.
    pub fn map(&self) -> &Map {
        &self.map
    }

    /// Puts it on other ground, whose tunnels have to be added.
    pub fn set_map(&mut self, map: Map) {
        self.map = map;
    }

    pub fn nodes(&self) -> &OrdMap<i32, TrackNode> {
        &self.state.nodes
    }

    pub fn segments(&self) -> &OrdMap<i32, TrackSegment> {
        &self.state.segments
    }

    pub fn signals(&self) -> &OrdMap<i32, TrackSignal> {
        &self.state.signals
    }

    pub fn platforms(&self) -> &OrdMap<i32, Platform> {
        &self.state.platforms
    }

    pub fn crosswalks(&self) -> &OrdMap<i32, Crosswalk> {
        &self.state.crosswalks
    }

    pub fn buildings(&self) -> &OrdMap<i32, StationBuilding> {
        &self.state.buildings
    }

    /// The names of stations, which come and go with their platforms and buildings.
    pub fn stations(&self) -> &OrdMap<i32, NamedStation> {
        &self.state.stations
    }

    /// Where the player wants no mast of the catenary.
    pub fn bare_spots(&self) -> &[Vec2] {
        &self.state.bare_spots
    }

    /// Trees and bushes the player has planted.
    pub fn planted(&self) -> &OrdSet<Plant> {
        &self.state.planted
    }

    /// The cells of those that grew by themselves until the player felled them.
    pub fn felled(&self) -> &OrdSet<Cell> {
        &self.state.felled
    }

    /// Tiles that the player has painted, by their number on the map. All others are grass.
    pub fn ground(&self) -> &OrdMap<i32, GroundType> {
        &self.state.ground
    }

    /// Ground no track may cross.
    pub fn obstacles(&self) -> &[Rect] {
        &self.obstacles
    }

    /// Goes up with every change.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// What has happened since this was last asked.
    pub fn take_changes(&mut self) -> Vec<NetworkChange> {
        std::mem::take(&mut self.changes)
    }

    /// What signals were named, by their numbers. All others are called by their place.
    pub fn signal_names(&self) -> &OrdMap<i32, String> {
        &self.state.signal_names
    }

    /// Names that tracks were given.
    pub fn track_names(&self) -> &[NamedPlace] {
        &self.state.track_names
    }

    /// Names of stations that have no platform or building, by a place on their track.
    pub fn station_names(&self) -> &[NamedPlace] {
        &self.state.station_names
    }

    /// Those that lines of real places leave the map through. The map may have others of its own.
    pub fn tunnels(&self) -> &[Tunnel] {
        &self.state.tunnels
    }

    /// Whether a segment lies off the map, where nobody sees it.
    pub fn is_beyond(&self, segment: &TrackSegment) -> bool {
        !self.map.has(segment.curve.point_at(segment.curve.length / 2.0), 0.0)
    }

    pub fn segment(&self, id: i32) -> &TrackSegment {
        &self.state.segments[&id]
    }

    pub fn has_segment(&self, id: i32) -> bool {
        self.state.segments.contains_key(&id)
    }

    pub fn curve(&self, id: i32) -> &TrackCurve {
        &self.segment(id).curve
    }

    pub fn point_at(&self, position: TrackPosition) -> Vec2 {
        self.curve(position.segment_id).point_at(position.distance)
    }

    pub fn heading_at(&self, position: TrackPosition) -> f32 {
        self.curve(position.segment_id).heading_at(position.distance)
    }

    pub fn length_of(&self, travel: TrackTravel) -> f32 {
        self.curve(travel.segment_id).length
    }

    pub fn add_obstacle(&mut self, area: Rect) {
        self.obstacles.push(area);
    }

    fn add_hill(&mut self, hill: Rect) {
        if !self.obstacles.contains(&hill) {
            self.obstacles.push(hill);
        }
    }

    pub(crate) fn add_tunnel(&mut self, tunnel: Tunnel) {
        self.state_mut().tunnels.push(tunnel);
        self.add_hill(tunnel.hill());
        self.announce();
    }

    /// Makes track a part of the map, so that the player cannot remove it.
    pub(crate) fn fix(&mut self, segments: &[i32]) {
        let state = self.state_mut();
        for id in segments {
            state.segments[id].fixed = true;
        }
        self.announce();
    }

    /// Adds track that belongs to the map. It cannot be undone or removed.
    pub fn add_fixed(&mut self, curve: TrackCurve, equipment: TrackEquipment) {
        assert!(self.undo.is_empty(), "Map track must come before the player's.");
        let from = self.add_node(curve.start, curve.heading);
        let to = self.add_node(curve.end(), curve.end_heading());
        self.add_segment(curve, from, to, equipment, true);
        self.announce();
    }

    pub fn save(&self) -> SavedNetwork {
        let state = &self.state;
        let names = state.signal_names.iter().filter(|(id, _)| state.signals.contains_key(*id));
        SavedNetwork {
            nodes: state.nodes.values().copied().collect(),
            segments: state.segments.values().copied().collect(),
            signals: state.signals.values().copied().collect(),
            platforms: state.platforms.values().cloned().collect(),
            crosswalks: state.crosswalks.values().copied().collect(),
            buildings: state.buildings.values().copied().collect(),
            stations: state.stations.values().cloned().collect(),
            bare_spots: state.bare_spots.clone(),
            next_id: self.last_id + 1,
            planted: Some(state.planted.iter().copied().collect()),
            felled: Some(state.felled.iter().map(|cell| Vec2::new(cell.0 as f32, cell.1 as f32)).collect()),
            signal_names: names.map(|(id, name)| (*id, name.clone())).collect(),
            track_names: state.track_names.clone(),
            station_names: state.station_names.clone(),
            tunnels: state.tunnels.clone(),
            ground: runs_of(&state.ground),
        }
    }

    /// Puts another network in the place of this one. There is no way back to it by undoing.
    pub fn load(&mut self, saved: SavedNetwork) {
        self.undo.clear();
        // Whoever shows it must not take new things for old ones that had the same number.
        self.changes.push(NetworkChange::Cleared);
        *self.state_mut() = State {
            nodes: by_id(saved.nodes, |n| n.id),
            segments: by_id(saved.segments, |s| s.id),
            signals: by_id(saved.signals, |s| s.id),
            platforms: by_id(saved.platforms, |p| p.id),
            crosswalks: by_id(saved.crosswalks, |c| c.id),
            buildings: by_id(saved.buildings, |b| b.id),
            stations: by_id(saved.stations, |s| s.id),
            bare_spots: saved.bare_spots,
            planted: saved.planted.unwrap_or_default().into_iter().collect(),
            felled: saved.felled.unwrap_or_default().into_iter().map(|cell| (cell.x as i32, cell.y as i32)).collect(),
            signal_names: saved.signal_names.into_iter().collect(),
            track_names: saved.track_names,
            station_names: saved.station_names,
            tunnels: saved.tunnels,
            ground: saved
                .ground
                .iter()
                .flat_map(|run| (run.from..run.from + run.count).map(|tile| (tile, run.kind)))
                .collect(),
        };
        for hill in self.state.tunnels.iter().map(Tunnel::hill).collect::<Vec<_>>() {
            self.add_hill(hill);
        }
        self.last_id = saved.next_id - 1;
        self.announce();
    }

    /// The nearest track position within range, if any.
    pub fn find(&self, point: Vec2, mut range: f32) -> Option<TrackPosition> {
        let mut best = None;
        for segment in self.segments_near(point, range) {
            if !segment.curve.may_be_within(point, range) {
                continue;
            }
            let along = segment.curve.closest_distance(point);
            let distance = segment.curve.point_at(along).distance(point);
            if distance > range {
                continue;
            }
            range = distance;
            best = Some(TrackPosition::new(segment.id, along));
        }
        best
    }

    /// Finds what a new track would attach to at a point: a joint, a track, or free ground.
    pub fn anchor_at(&self, point: Vec2, range: f32) -> TrackAnchor {
        let near = self.state.nodes.values().filter(|n| n.position.distance(point) <= range);
        if let Some(node) = min_by_key(near, |n| n.position.distance_squared(point)) {
            return self.anchor_at_node(node);
        }
        let Some(position) = self.find(point, range) else {
            return TrackAnchor::free(point);
        };
        let heading = self.heading_at(position);
        TrackAnchor {
            headings: vec![heading, heading + PI],
            segment_id: Some(position.segment_id),
            ..TrackAnchor::free(self.point_at(position))
        }
    }

    /// An existing joint. It has no headings if nothing more can be attached.
    pub fn anchor_at_node(&self, node: &TrackNode) -> TrackAnchor {
        let ahead = self.segments_on_side(node, true).len();
        let behind = self.segments_on_side(node, false).len();
        let mut headings = Vec::new();
        // A switch would leave it unclear which track a signal here is for.
        let passes_signal = ahead > 0 && behind > 0 && !self.signals_at(node.id).is_empty();
        if ahead + behind < 3 && !passes_signal {
            // New track must continue something on the other side.
            if behind > 0 && ahead < 2 {
                headings.push(node.heading);
            }
            if ahead > 0 && behind < 2 {
                headings.push(node.heading + PI);
            }
        }
        TrackAnchor { headings, node_id: Some(node.id), ..TrackAnchor::free(node.position) }
    }

    /// Every way a train can go on after leaving the end of a segment. Two at a switch, none at an open end.
    pub fn continuations(&self, travel: TrackTravel) -> Vec<TrackTravel> {
        self.end_of(travel).onward.clone()
    }

    /// The same without a copy, and the length of the segment.
    pub(super) fn onward(&self, travel: TrackTravel) -> (&[TrackTravel], f32) {
        let end = self.end_of(travel);
        (&end.onward, end.length)
    }

    /// Whether a train could get from one place to any of the others without turning round, whatever stands in its way.
    /// Quick if it is asked again for the same place.
    pub fn leads_to(&self, from: TrackTravel, goals: &[TrackTravel]) -> bool {
        let mut known = self.reached.lock().expect("never poisoned");
        if known.len() >= MOST_REACHED && !known.contains_key(&from) {
            known.clear();
        }
        let reached = Arc::clone(known.entry(from).or_insert_with(|| Arc::new(self.all_beyond(from))));
        drop(known);
        goals.iter().any(|goal| reached.contains(goal))
    }

    /// The shortest way, if there is any. Quick if the same has been asked for since the track was changed.
    pub fn shortest_way(&self, question: Question) -> Option<TrackPath> {
        if !self.leads_to(question.from, &question.goals) {
            return None;
        }
        if let Some(way) = self.ways.lock().expect("never poisoned").get(&question) {
            return way.clone();
        }
        let way = question.answer(self);
        let mut ways = self.ways.lock().expect("never poisoned");
        if ways.len() >= MOST_WAYS {
            ways.clear();
        }
        ways.insert(question, way.clone());
        way
    }

    /// Metres from everywhere to the nearest of some places. Quick if it is asked again for the same ones.
    pub fn distances_to(&self, goals: &[TrackTravel]) -> Arc<Distances> {
        if let Some(known) = self.distances.lock().expect("never poisoned").get(goals) {
            return Arc::clone(known);
        }
        let found = Arc::new(path_finder::distances_to(self, goals));
        let mut distances = self.distances.lock().expect("never poisoned");
        if distances.len() >= MOST_REACHED {
            distances.clear();
        }
        distances.insert(goals.to_vec(), Arc::clone(&found));
        found
    }

    fn all_beyond(&self, from: TrackTravel) -> FxHashSet<TrackTravel> {
        let mut reached = FxHashSet::from_iter([from]);
        let mut open = vec![from];
        while let Some(travel) = open.pop() {
            open.extend(self.onward(travel).0.iter().copied().filter(|next| reached.insert(*next)));
        }
        reached
    }

    /// The same track once more, to look at while this one changes. It shares what it consists of.
    pub(crate) fn snapshot(&self) -> Self {
        Self {
            map: self.map,
            state: self.state.clone(),
            obstacles: self.obstacles.clone(),
            last_id: self.last_id,
            revision: self.revision,
            ..Self::default()
        }
    }

    fn end_of(&self, travel: TrackTravel) -> &TravelEnd {
        let ends = self.ends.get_or_init(|| {
            let mut ends = FxHashMap::default();
            ends.reserve(2 * self.state.segments.len());
            for node in self.state.nodes.values() {
                let sides = [false, true].map(|ahead| self.segments_on_side(node, ahead));
                for segment in self.segments_at(node.id) {
                    for forward in [true, false].into_iter().filter(|forward| segment.node_at(*forward) == node.id) {
                        let travel = TrackTravel::new(segment.id, forward);
                        let ahead = is_ahead(node, self.heading_at_end(travel));
                        let onward = sides[ahead as usize].clone();
                        ends.insert(travel, TravelEnd { node: node.id, ahead, onward, length: segment.curve.length });
                    }
                }
            }
            ends
        });
        &ends[&travel]
    }

    /// The only way on after the end of a segment, if there is exactly one.
    pub fn only_continuation(&self, travel: TrackTravel) -> Option<TrackTravel> {
        match self.continuations(travel)[..] {
            [only] => Some(only),
            _ => None,
        }
    }

    pub fn node_at_end(&self, travel: TrackTravel) -> &TrackNode {
        &self.state.nodes[&self.segment(travel.segment_id).node_at(travel.forward)]
    }

    fn heading_at_end(&self, travel: TrackTravel) -> f32 {
        let curve = self.curve(travel.segment_id);
        if travel.forward { curve.end_heading() } else { curve.heading + PI }
    }

    /// Every joint where the track just ends. Not those where it leaves the map.
    pub fn dead_ends(&self) -> Vec<DeadEnd> {
        let mut ends = Vec::new();
        for node in self.state.nodes.values() {
            let ahead = self.segments_on_side(node, true);
            let behind = self.segments_on_side(node, false);
            let is_out = !self.map.has(node.position, 0.0) || self.obstacles.iter().any(|o| o.contains(node.position));
            if ahead.is_empty() == behind.is_empty() || is_out {
                continue;
            }
            let last = ahead.first().or(behind.first()).expect("one side has track");
            ends.push(DeadEnd {
                node: *node,
                heading: node.heading + if ahead.is_empty() { 0.0 } else { PI },
                segment: *self.segment(last.segment_id),
            });
        }
        ends
    }

    /// The signal a train meets on reaching the end of a segment, if one faces it.
    pub fn signal_at_end(&self, travel: TrackTravel) -> Option<&TrackSignal> {
        let end = self.end_of(travel);
        self.signals_at(end.node).iter().find(|s| s.ahead == end.ahead)
    }

    /// Ways on for a train that passes a signal.
    pub fn departures(&self, signal: &TrackSignal) -> Vec<TrackTravel> {
        self.segments_on_side(&self.state.nodes[&signal.node_id], signal.ahead)
    }

    /// The direction of trains a signal is for.
    pub fn heading_of(&self, signal: &TrackSignal) -> f32 {
        self.state.nodes[&signal.node_id].heading + if signal.ahead { 0.0 } else { PI }
    }

    pub fn can_place_signal(&self, anchor: &TrackAnchor) -> bool {
        let Some(id) = anchor.node_id else {
            return anchor.segment_id.is_some();
        };
        let node = &self.state.nodes[&id];
        [true, false].into_iter().all(|side| self.segments_on_side(node, side).len() < 2)
    }

    /// Track the player sees as one piece: up to the next dividing signal, switch or track end.
    pub fn stretch_at(&self, segment_id: i32) -> Vec<i32> {
        let mut stretch = vec![segment_id];
        for forward in [true, false] {
            let mut travel = TrackTravel::new(segment_id, forward);
            while !self.is_divided(self.node_at_end(travel).id) {
                let Some(next) = self.only_continuation(travel) else {
                    break;
                };
                if self.continuations(next.reversed()).len() != 1
                    || stretch.contains(&next.segment_id)
                    || self.segment(next.segment_id).fixed != self.segment(segment_id).fixed
                {
                    break;
                }
                travel = next;
                stretch.push(travel.segment_id);
            }
        }
        stretch
    }

    /// All that [`TrackCurve::may_be_within`] so many metres of a point, in the order of their numbers.
    pub fn segments_near(&self, point: Vec2, range: f32) -> impl Iterator<Item = &TrackSegment> {
        self.surroundings_near(point, range).into_iter().map(|near| &self.state.segments[&near.segment_id])
    }

    /// The same, for who has to look at them many times.
    pub(super) fn surroundings_near(&self, point: Vec2, range: f32) -> Vec<Surroundings> {
        self.squares.get_or_init(|| SegmentSquares::of(self.state.segments.values())).near(point, range)
    }

    /// Segments that touch a joint, from an index made anew whenever the track has changed.
    pub fn segments_at(&self, node_id: i32) -> &[TrackSegment] {
        let index = self.segments_at.get_or_init(|| {
            let mut index: FxHashMap<i32, Vec<TrackSegment>> = FxHashMap::default();
            for segment in self.state.segments.values() {
                index.entry(segment.start_node).or_default().push(*segment);
                if segment.end_node != segment.start_node {
                    index.entry(segment.end_node).or_default().push(*segment);
                }
            }
            index
        });
        index.get(&node_id).map_or(&[], Vec::as_slice)
    }

    /// The signals that stand at a joint, one for each direction at most.
    pub fn signals_at(&self, node_id: i32) -> &[TrackSignal] {
        let index = self.signals_at.get_or_init(|| {
            let mut index: FxHashMap<i32, Vec<TrackSignal>> = FxHashMap::default();
            for signal in self.state.signals.values() {
                index.entry(signal.node_id).or_default().push(*signal);
            }
            index
        });
        index.get(&node_id).map_or(&[], Vec::as_slice)
    }

    /// Whether a signal here separates the track on both sides.
    pub fn is_divided(&self, node_id: i32) -> bool {
        self.signals_at(node_id).iter().any(|s| s.divides_track())
    }

    /// Puts a signal on a track for trains with this heading, replacing any already there. The
    /// same type with another speed stays the same signal, so routes from it survive.
    pub fn place_signal(
        &mut self,
        anchor: &TrackAnchor,
        heading: f32,
        kind: SignalType,
        speed: i32,
        is_hung: bool,
    ) -> TrackSignal {
        assert!(self.can_place_signal(anchor), "No signal can stand here.");
        self.remember();
        let node_id = self.node_for(anchor, anchor.position, heading);
        let ahead = is_ahead(&self.state.nodes[&node_id], heading);
        let replaced = self.state.signals.values().find(|s| s.node_id == node_id && s.ahead == ahead).copied();
        let id = match replaced {
            Some(old) if old.kind == kind => old.id,
            _ => self.next_id(),
        };
        let signal = TrackSignal { id, node_id, ahead, kind, speed, is_hung };
        let state = self.state_mut();
        if let Some(old) = replaced {
            state.signals.remove(&old.id);
        }
        state.signals.insert(id, signal);
        self.announce();
        signal
    }

    /// Changes a standing signal in place. Routes that no longer make sense dissolve.
    pub fn change_signal(&mut self, signal_id: i32, kind: SignalType, speed: i32, is_hung: bool) {
        let old = self.state.signals[&signal_id];
        let changed = TrackSignal { kind, speed, is_hung, ..old };
        if changed == old {
            return;
        }
        self.remember();
        self.state_mut().signals.insert(signal_id, changed);
        self.announce();
    }

    /// Whether the place for the other direction is free.
    pub fn can_turn_signal(&self, signal_id: i32) -> bool {
        self.signals_at(self.state.signals[&signal_id].node_id).iter().all(|s| s.id == signal_id)
    }

    /// Makes a signal serve the other direction. It becomes a new one, so its routes dissolve.
    pub fn turn_signal(&mut self, signal_id: i32) -> TrackSignal {
        assert!(self.can_turn_signal(signal_id), "Another signal stands there.");
        self.remember();
        let old = self.state.signals[&signal_id];
        let turned = TrackSignal { id: self.next_id(), ahead: !old.ahead, ..old };
        let state = self.state_mut();
        state.signals.remove(&signal_id);
        state.signals.insert(turned.id, turned);
        self.announce();
        turned
    }

    pub fn remove_signal(&mut self, signal_id: i32) {
        self.change(|state| {
            state.signals.remove(&signal_id);
        });
    }

    /// An empty name gives it back the one it has by its place.
    pub fn name_signal(&mut self, id: i32, name: &str) {
        let name = name.trim();
        let is_same = self.state.signal_names.get(&id).map_or("", String::as_str) == name;
        if is_same || !self.state.signals.contains_key(&id) {
            return;
        }
        self.change(|state| {
            if name.is_empty() {
                state.signal_names.remove(&id);
            } else {
                state.signal_names.insert(id, name.to_owned());
            }
        });
    }

    /// Adds connected curves as one undoable step. Returns the joint at the far end.
    pub fn build(
        &mut self,
        start: TrackAnchor,
        end: TrackAnchor,
        curves: Vec<TrackCurve>,
        equipment: TrackEquipment,
    ) -> TrackNode {
        self.build_all(&[TrackJob { start, end, curves }], equipment)
    }

    /// Adds several tracks as one undoable step. Returns the far joint of the first.
    pub fn build_all(&mut self, jobs: &[TrackJob], equipment: TrackEquipment) -> TrackNode {
        assert!(!jobs.is_empty() && jobs.iter().all(|j| !j.curves.is_empty()), "Nothing to build.");
        self.remember();
        let ends: Vec<i32> = jobs.iter().map(|job| self.add_track(job, equipment)).collect();
        self.announce();
        self.state.nodes[&ends[0]]
    }

    fn add_track(&mut self, job: &TrackJob, equipment: TrackEquipment) -> i32 {
        let mut from = self.node_for(&job.start, job.curves[0].start, job.curves[0].heading);
        for (i, curve) in job.curves.iter().enumerate() {
            let to = if i == job.curves.len() - 1 {
                self.node_for(&job.end, curve.end(), curve.end_heading())
            } else {
                self.add_node(curve.end(), curve.end_heading())
            };
            self.add_segment(*curve, from, to, equipment, false);
            from = to;
        }
        from
    }

    /// Refits whole segments.
    pub fn set_equipment(&mut self, segment_ids: &[i32], equipment: TrackEquipment) {
        let parts: Vec<RefitPart> = segment_ids
            .iter()
            .map(|id| RefitPart { segment_id: *id, from: 0.0, to: self.curve(*id).length, equipment })
            .collect();
        self.refit(&parts);
    }

    /// Refits parts of different segments as one undoable step, dividing those that are not refitted
    /// whole. This also puts back masts that the player has taken away along them.
    pub fn refit(&mut self, parts: &[RefitPart]) {
        let is_kept = |spot: &Vec2| !parts.iter().any(|p| is_beside(self.segment(p.segment_id), *spot));
        let bare: Vec<Vec2> = self.state.bare_spots.iter().copied().filter(is_kept).collect();
        let changed: Vec<RefitPart> =
            parts.iter().copied().filter(|p| self.segment(p.segment_id).equipment != p.equipment).collect();
        if changed.is_empty() && bare.len() == self.state.bare_spots.len() {
            return;
        }
        self.remember();
        self.state_mut().bare_spots = bare;
        for part in changed {
            let mut id = part.segment_id;
            // From the far end, so that the other distance stays right.
            if part.to < self.curve(id).length {
                id = self.split(TrackPosition::new(id, part.to)).first;
            }
            if part.from > 0.0 {
                id = self.split(TrackPosition::new(id, part.from)).second;
            }
            let segment = TrackSegment { equipment: part.equipment, ..*self.segment(id) };
            self.state_mut().segments.insert(id, segment);
        }
        self.announce();
    }

    /// Removes track, except what belongs to the map.
    pub fn remove(&mut self, segment_ids: &[i32]) {
        let removed: Vec<TrackSegment> = segment_ids.iter().map(|id| *self.segment(*id)).filter(|s| !s.fixed).collect();
        if removed.is_empty() {
            return;
        }
        self.remember();
        let state = self.state_mut();
        for segment in &removed {
            state.segments.remove(&segment.id);
        }
        let used: HashSet<i32> = state.segments.values().flat_map(|s| [s.start_node, s.end_node]).collect();
        for node in removed.iter().flat_map(|s| [s.start_node, s.end_node]).filter(|id| !used.contains(id)) {
            state.nodes.remove(&node);
        }
        let (signals, nodes) = (&state.signals, &state.nodes);
        state.signals =
            signals.iter().filter(|(_, s)| nodes.contains_key(&s.node_id)).map(|(id, s)| (*id, *s)).collect();
        // New track there gets all its masts again.
        let segments = &state.segments;
        state.bare_spots.retain(|spot| {
            !removed.iter().any(|s| is_beside(s, *spot)) || segments.values().any(|s| is_beside(s, *spot))
        });
        self.announce();
    }

    /// Adds a planned platform. It gets its own id, and a new station if it belongs to none.
    pub fn add_platform(&mut self, planned: Platform) -> Platform {
        self.remember();
        let mut next = self.last_id + 1;
        let state = self.state_mut();
        let station_id = state.station(planned.station_id, &mut next);
        let mut platform = planned;
        (platform.id, platform.station_id) = (take(&mut next), station_id);
        state.platforms.insert(platform.id, platform.clone());
        self.last_id = next - 1;
        self.announce();
        platform
    }

    /// Adds a planned building in the same way.
    pub fn add_building(&mut self, planned: StationBuilding) -> StationBuilding {
        self.remember();
        let mut next = self.last_id + 1;
        let state = self.state_mut();
        let station_id = state.station(planned.station_id, &mut next);
        let building = StationBuilding { id: take(&mut next), station_id, ..planned };
        state.buildings.insert(building.id, building);
        self.last_id = next - 1;
        self.announce();
        building
    }

    pub fn rename_station(&mut self, id: i32, name: &str) {
        let name = name.trim();
        if !name.is_empty() && self.state.stations.get(&id).is_some_and(|s| s.name != name) {
            self.change(|state| {
                state.stations.insert(id, NamedStation { id, name: name.to_owned() });
            });
        }
    }

    pub fn set_station_names(&mut self, names: Vec<NamedPlace>) {
        if self.state.station_names != names {
            self.change(|state| state.station_names = names);
        }
    }

    /// Adds a planned crosswalk. It gets its own id.
    pub fn add_crosswalk(&mut self, planned: Crosswalk) -> Crosswalk {
        let crosswalk = Crosswalk { id: self.next_id(), ..planned };
        self.change(|state| {
            state.crosswalks.insert(crosswalk.id, crosswalk);
        });
        crosswalk
    }

    pub fn remove_platform(&mut self, id: i32) {
        self.change(|state| {
            state.platforms.remove(&id);
            state.drop_empty_stations();
        });
    }

    pub fn remove_building(&mut self, id: i32) {
        self.change(|state| {
            state.buildings.remove(&id);
            state.drop_empty_stations();
        });
    }

    pub fn remove_crosswalk(&mut self, id: i32) {
        self.change(|state| {
            state.crosswalks.remove(&id);
        });
    }

    /// Takes away the mast or gantry with a foot here.
    pub fn remove_mast(&mut self, foot: Vec2) {
        self.change(|state| state.bare_spots.push(foot));
    }

    /// Plants some trees and bushes and fells others. If it `continues` the last change, one step undoes both.
    pub fn change_plants(&mut self, planted: &[Plant], felled: &[Plant], continues: bool) {
        if !continues {
            self.remember();
        }
        let state = self.state_mut();
        for plant in felled {
            if state.planted.remove(plant).is_none() {
                state.felled.insert(cell_of(plant.place));
            }
        }
        state.planted.extend(planted.iter().copied());
        self.announce();
    }

    /// Paints tiles, and tells whether any of them was another ground before. If it `continues` the last change, one
    /// step undoes both. Nothing on the track depends on it, so it does not count as a change of that.
    pub fn paint_ground(&mut self, tiles: &[i32], kind: GroundType, continues: bool) -> bool {
        let is_new = |tile: &&i32| self.state.ground.get(*tile).copied().unwrap_or_default() != kind;
        let tiles: Vec<i32> = tiles.iter().filter(is_new).copied().collect();
        if tiles.is_empty() {
            return false;
        }
        if !continues {
            self.remember();
        }
        for tile in tiles {
            if kind == GroundType::Grass {
                self.state.ground.remove(&tile);
            } else {
                self.state.ground.insert(tile, kind);
            }
        }
        true
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        *self.state_mut() = previous;
        self.announce();
        true
    }

    /// Makes everything so far belong to the start of the game, which cannot be undone.
    pub fn forget_steps(&mut self) {
        self.undo.clear();
    }

    /// One undoable step.
    fn change(&mut self, edit: impl FnOnce(&mut State)) {
        self.remember();
        edit(self.state_mut());
        self.announce();
    }

    fn remember(&mut self) {
        self.undo.push(self.state.clone());
    }

    fn announce(&mut self) {
        self.revision += 1;
        self.changes.push(NetworkChange::Edited);
    }

    /// The only way to the state, as it makes the indices anew.
    fn state_mut(&mut self) -> &mut State {
        self.segments_at.take();
        self.signals_at.take();
        self.squares.take();
        self.ends.take();
        self.reached.get_mut().expect("never poisoned").clear();
        self.ways.get_mut().expect("never poisoned").clear();
        self.distances.get_mut().expect("never poisoned").clear();
        &mut self.state
    }

    fn next_id(&mut self) -> i32 {
        self.last_id += 1;
        self.last_id
    }

    /// Segments leaving a joint on one side, as travel away from the joint.
    fn segments_on_side(&self, node: &TrackNode, ahead: bool) -> Vec<TrackTravel> {
        let mut leaving = Vec::new();
        for segment in self.segments_at(node.id) {
            if segment.start_node == node.id && is_ahead(node, segment.curve.heading) == ahead {
                leaving.push(TrackTravel::new(segment.id, true));
            }
            if segment.end_node == node.id && is_ahead(node, segment.curve.end_heading() + PI) == ahead {
                leaving.push(TrackTravel::new(segment.id, false));
            }
        }
        leaving
    }

    fn node_for(&mut self, anchor: &TrackAnchor, position: Vec2, heading: f32) -> i32 {
        if let Some(id) = anchor.node_id {
            return id;
        }
        if anchor.segment_id.is_none() {
            return self.add_node(position, heading);
        }
        // Look the track up by place: the other end may have just split this segment.
        let found = self.find(anchor.position, 0.5).expect("The track to attach to is gone.");
        self.split(found).node
    }

    fn split(&mut self, position: TrackPosition) -> Halves {
        let segment = *self.segment(position.segment_id);
        let (first, second) = segment.curve.split(position.distance);
        let node = self.add_node(second.start, second.heading);
        self.state_mut().segments.remove(&segment.id);
        let first = self.add_segment(first, segment.start_node, node, segment.equipment, segment.fixed);
        let second = self.add_segment(second, node, segment.end_node, segment.equipment, segment.fixed);
        self.changes.push(NetworkChange::Split { whole: segment.id, first, second });
        Halves { node, first, second }
    }

    fn add_node(&mut self, position: Vec2, heading: f32) -> i32 {
        let id = self.next_id();
        self.state_mut().nodes.insert(id, TrackNode { id, position, heading });
        id
    }

    fn add_segment(
        &mut self,
        curve: TrackCurve,
        start_node: i32,
        end_node: i32,
        equipment: TrackEquipment,
        fixed: bool,
    ) -> i32 {
        let id = self.next_id();
        self.state_mut().segments.insert(id, TrackSegment { id, curve, start_node, end_node, equipment, fixed });
        id
    }
}

struct Halves {
    node: i32,
    first: i32,
    second: i32,
}

fn is_beside(segment: &TrackSegment, spot: Vec2) -> bool {
    segment.curve.may_be_within(spot, MAST_REACH) && segment.curve.distance_to(spot) < MAST_REACH
}

fn is_ahead(node: &TrackNode, heading: f32) -> bool {
    (heading - node.heading).cos() > 0.0
}
