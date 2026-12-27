use super::{Lamp, Names, SignalAspect, SignalType, TrackSignal};
use crate::math::sum;
use crate::stations::{StationLayout, layout};
use crate::tracks::planner::CLEARANCE;
use crate::tracks::{Catenary, NetworkChange, TrackNetwork, TrackTravel, electrification, path_finder};
use indexmap::IndexSet;
use rustc_hash::FxHashSet;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

/// Tells a set route from all others there have been. Kept by trips.
pub type RouteId = u64;

/// A locked way from one signal to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    /// 0 until it is set.
    pub id: RouteId,
    /// None for a route that starts where a train stands.
    pub start_signal: Option<i32>,
    pub path: Vec<TrackTravel>,
    pub is_shunting: bool,
    /// It leads to taken track, so its signal stays at stop and calls the train on.
    pub is_call_on: bool,
    /// Signalled speed the switches allow; 0 means no restriction.
    pub switch_speed: i32,
    /// Open line beyond the end that this route claims the direction of.
    pub line: Vec<TrackTravel>,
    /// It ends on open track, for a train that stops there.
    pub is_open: bool,
    /// A train has passed the start signal.
    pub is_entered: bool,
    /// A shunting movement is passing the start signal, which stays white for it.
    is_passing: bool,
    /// Segments not yet released, in travel order.
    locked: Vec<i32>,
    used: BTreeSet<i32>,
}

/// What the interlocking remembers, to be kept in a file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SavedControl {
    pub routes: Vec<SavedRoute>,
    pub occupied: Vec<i32>,
    pub switches: BTreeMap<i32, i32>,
    pub directions: BTreeMap<i32, bool>,
    /// What segments were split into.
    pub halves: BTreeMap<i32, [i32; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arrivals: Vec<Arrival>,
}

/// Station track that a train has come onto and may not have stopped on yet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Arrival {
    /// The way the train goes.
    pub track: Vec<TrackTravel>,
    /// Seconds after which it must have stopped.
    pub left: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SavedRoute {
    pub start_signal: Option<i32>,
    pub path: Vec<TrackTravel>,
    pub is_shunting: bool,
    pub is_call_on: bool,
    pub switch_speed: i32,
    pub line: Vec<TrackTravel>,
    pub is_open: bool,
    pub locked: Vec<i32>,
    pub used: Vec<i32>,
    pub is_entered: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_passing: bool,
}

/// Routes that would be set together, or why they cannot be.
#[derive(Clone, Debug, PartialEq)]
pub struct RoutePlan {
    pub routes: Vec<Route>,
    pub path: Vec<TrackTravel>,
    pub problem: Option<String>,
}

impl RoutePlan {
    pub fn is_valid(&self) -> bool {
        self.problem.is_none()
    }

    fn refused(path: Vec<TrackTravel>, problem: &str) -> Self {
        Self { routes: Vec::new(), path, problem: Some(problem.into()) }
    }
}

/// What a route is wanted for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RouteUse {
    #[default]
    Train,
    /// It may end on taken track.
    Shunting,
    /// Shunting that goes on beyond the end of the route.
    ShuntingThrough,
    /// Main signals call trains on where the track is taken.
    CallOn,
}

/// In km/h. Drivers cannot read signals reliably at more than this, so track needs ETCS for it.
pub const MOST_WITHOUT_ETCS: i32 = 160;
/// For trains that go on sight, in km/h (SŽ D1, article 23).
pub const SPEED_ON_SIGHT: i32 = 40;

/// Metres that an entry signal must have before the first switch.
const BEFORE_SWITCH: f32 = 50.0;
/// White may shine together with this speed, but not with a higher one that needs a number or stripes.
const MOST_WITH_WHITE: i32 = 40;

/// Whether a signal has to warn of a lower speed that comes suddenly. It does not between 50, 40 and 30 km/h (SŽ TNŽ 34
/// 2620, 4.15.8).
fn is_much_slower(speed: i32, before: i32) -> bool {
    speed > 0 && slower(speed, before) != before && !(1..=50).contains(&before)
}

/// The lower speed, where 0 means unrestricted.
pub fn slower(a: i32, b: i32) -> i32 {
    match (a, b) {
        (0, other) | (other, 0) => other,
        _ => a.min(b),
    }
}

/// The higher speed, where 0 means unrestricted.
pub fn faster(a: i32, b: i32) -> i32 {
    if a == 0 || b == 0 { 0 } else { a.max(b) }
}

/// Metres that signals must have between them on a line with this speed, where 0 is unrestricted (SŽ D1, article 79).
pub fn braking_distance_for(line_speed: i32) -> f32 {
    match line_speed {
        0 | 101.. => 1000.0,
        61.. => 700.0,
        _ => 400.0,
    }
}

/// Seconds after which a train must have stopped on station track of this length, from when it came there (SŽ TNŽ 34
/// 2620, 8.1.4).
fn time_to_stop(metres: f32) -> f32 {
    metres / 10.0 + 25.0
}

/// What a main signal tells: the speed from there on, what to expect ahead, and in how many metres.
#[derive(Clone, Copy)]
struct News {
    /// What the lower light gives; 0 means no restriction.
    given: i32,
    stops: bool,
    speed: i32,
    distance: f32,
    /// It is slower than allowed until then, and nearer than the braking distance.
    is_sudden: bool,
}

impl News {
    fn aspect(self) -> SignalAspect {
        SignalAspect::expecting(self.stops, self.speed)
    }
}

/// How far from a switch vehicles on one of its legs are in the way of the other one.
#[derive(Clone, Debug, Default)]
struct Fouling {
    metres: f32,
    others: Vec<i32>,
}

/// A segment on which nothing can pass, because a vehicle on another one stands too close to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Fouled {
    pub segment_id: i32,
    pub by: i32,
}

/// The track as it is at one moment. To name everything on it takes longer than a frame may on a large map, so that can
/// be done beside the game.
pub struct Survey(TrackNetwork);

/// What a survey has found out.
pub struct Findings {
    revision: u64,
    names: Names,
    stations: Vec<StationLayout>,
}

impl Survey {
    pub fn run(self) -> Findings {
        let names = Names::of(&self.0);
        Findings { revision: self.0.revision(), stations: layout::all(&self.0, &names), names }
    }
}

/// Keeps trains apart: sets and releases routes, holds switches, watches occupancy and
/// decides what every signal shows. Has no visuals, so schedules can use it directly.
///
/// It owns the track, as nothing may change there without it.
#[derive(Default)]
pub struct Interlocking {
    network: TrackNetwork,
    routes: Vec<Route>,
    last_route: RouteId,
    occupied: BTreeSet<i32>,
    standing: HashSet<i32>,
    // What the vehicles of each train are in the way of.
    fouled: BTreeMap<i32, Vec<Fouled>>,
    arrivals: Vec<Arrival>,
    // At a switch joint: the segment chosen on the side with two.
    switches: BTreeMap<i32, i32>,
    // The direction trains were last let onto a segment.
    directions: BTreeMap<i32, bool>,
    // Remembers splits, so routes and occupancy follow the track when it is split or that is undone.
    halves: BTreeMap<i32, [i32; 2]>,
    wholes: HashMap<i32, i32>,
    // Finding these means following the line back a long way.
    line_speeds: Mutex<HashMap<TrackTravel, i32>>,
    // By travel towards the switch.
    foulings: Mutex<HashMap<TrackTravel, Fouling>>,
    // Made anew when the network has changed and somebody asks.
    names: OnceLock<Names>,
    stations: OnceLock<Vec<StationLayout>>,
    revision: u64,
}

impl Interlocking {
    pub fn new(network: TrackNetwork) -> Self {
        let mut control = Self { network, ..Self::default() };
        control.follow_changes();
        control
    }

    pub fn network(&self) -> &TrackNetwork {
        &self.network
    }

    /// Changes the track, and then everything here that has to do with it.
    pub(crate) fn edit<T>(&mut self, edit: impl FnOnce(&mut TrackNetwork) -> T) -> T {
        let result = edit(&mut self.network);
        self.follow_changes();
        result
    }

    /// What signals and tracks are called.
    pub fn names(&self) -> &Names {
        self.names.get_or_init(|| Names::of(&self.network))
    }

    /// All stations and stops, by their names.
    pub fn stations(&self) -> &[StationLayout] {
        self.stations.get_or_init(|| layout::all(&self.network, self.names()))
    }

    /// What there is to find out about names and stations, or none if all of that is known.
    pub fn survey(&self) -> Option<Survey> {
        (self.names.get().is_none() || self.stations.get().is_none()).then(|| Survey(self.network.snapshot()))
    }

    /// Takes over what a survey of this track has found, unless the track has changed since then or somebody could not
    /// wait for it.
    pub fn learn(&self, findings: Findings) {
        if findings.revision == self.network.revision() {
            self.names.get_or_init(|| findings.names);
            self.stations.get_or_init(|| findings.stations);
        }
    }

    pub fn station(&self, id: i32) -> Option<&StationLayout> {
        self.stations().iter().find(|station| station.id == id)
    }

    /// Goes up whenever a signal may show something else.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn routes(&self) -> &[Route] {
        &self.routes
    }

    pub fn route(&self, id: RouteId) -> Option<&Route> {
        self.routes.iter().find(|r| r.id == id)
    }

    /// Track marked by hand or by [`Interlocking::set_occupied`], without standing vehicles.
    pub fn occupied(&self) -> &BTreeSet<i32> {
        &self.occupied
    }

    pub fn save(&self) -> SavedControl {
        let saved = |r: &Route| SavedRoute {
            start_signal: r.start_signal,
            path: r.path.clone(),
            is_shunting: r.is_shunting,
            is_call_on: r.is_call_on,
            switch_speed: r.switch_speed,
            line: r.line.clone(),
            is_open: r.is_open,
            locked: r.locked.clone(),
            used: r.used.iter().copied().collect(),
            is_entered: r.is_entered,
            is_passing: r.is_passing,
        };
        SavedControl {
            routes: self.routes.iter().map(saved).collect(),
            occupied: self.occupied.iter().copied().collect(),
            // Some may still name a leg that is gone.
            switches: self
                .switches
                .iter()
                .filter(|(_, leg)| self.network.has_segment(**leg))
                .map(|(n, s)| (*n, *s))
                .collect(),
            directions: self.directions.clone(),
            halves: self.halves.clone(),
            arrivals: self.arrivals.clone(),
        }
    }

    /// Forgets everything, before the network is replaced.
    pub(crate) fn clear(&mut self) {
        self.routes.clear();
        self.occupied.clear();
        self.standing.clear();
        self.fouled.clear();
        self.arrivals.clear();
        self.switches.clear();
        self.directions.clear();
        self.halves.clear();
        self.wholes.clear();
        self.forget_found();
        self.announce();
    }

    /// Continues from what was saved. The network has to be loaded already.
    pub(crate) fn load(&mut self, saved: SavedControl) {
        self.clear();
        for r in saved.routes {
            let route = Route {
                id: self.next_route_id(),
                start_signal: r.start_signal,
                path: r.path,
                is_shunting: r.is_shunting,
                is_call_on: r.is_call_on,
                switch_speed: r.switch_speed,
                line: r.line,
                is_open: r.is_open,
                is_entered: r.is_entered,
                is_passing: r.is_passing,
                locked: r.locked,
                used: r.used.into_iter().collect(),
            };
            self.routes.push(route);
        }
        self.occupied.extend(saved.occupied);
        self.switches = saved.switches;
        self.directions = saved.directions;
        for (whole, halves) in &saved.halves {
            self.wholes.extend(halves.iter().map(|half| (*half, *whole)));
        }
        self.halves = saved.halves;
        self.arrivals = saved.arrivals;
        self.announce();
    }

    /// Forgets what follows from how the track is laid and how switches lie.
    fn forget_found(&mut self) {
        self.line_speeds.get_mut().expect("never poisoned").clear();
        self.foulings.get_mut().expect("never poisoned").clear();
    }

    pub fn is_locked(&self, segment_id: i32) -> bool {
        self.routes.iter().any(|r| r.locked.contains(&segment_id))
    }

    pub fn route_from(&self, signal_id: i32) -> Option<&Route> {
        self.routes.iter().find(|r| r.start_signal == Some(signal_id) && !r.is_entered)
    }

    /// Works out routes from a signal to a joint that has a signal for the same direction, or is
    /// a track end. Main signals on the way get a route each.
    pub fn plan(&self, start_signal: i32, end_node: i32, call_on: bool) -> RoutePlan {
        let start = self.network.signals()[&start_signal];
        if !start.can_start_route() {
            return RoutePlan::refused(
                Vec::new(),
                "Cesta začíná u vjezdového, cestového, odjezdového nebo seřaďovacího návěstidla či u stop značky",
            );
        }

        let first = self.network.departures(&start);
        let search = |is_blocked: &dyn Fn(TrackTravel) -> bool| {
            path_finder::search(
                &self.network,
                first.iter().copied(),
                |t| self.network.node_at_end(t).id == end_node && self.is_route_end(t),
                is_blocked,
                |t| self.network.length_of(t),
            )
        };
        // Prefer a free way; otherwise find any, to explain what is in the way.
        let is_taken = |t: TrackTravel| self.is_taken(t.segment_id);
        let Some(path) = search(&is_taken).or_else(|| search(&|_| false)) else {
            return RoutePlan::refused(Vec::new(), "Tímto směrem tam žádná kolej nevede");
        };

        let last = path.travels[path.travels.len() - 1];
        let is_shunting = start.kind == SignalType::Shunting
            || self.network.signal_at_end(last).is_some_and(|s| s.kind == SignalType::Shunting);
        let usage = match (is_shunting, call_on) {
            (true, _) => RouteUse::Shunting,
            (false, true) => RouteUse::CallOn,
            (false, false) => RouteUse::Train,
        };
        self.plan_train_route(Some(&start), &path.travels, &HashSet::new(), usage)
    }

    /// Sets every route of the plan for these two places, or none. Returns the plan.
    pub fn set_route(&mut self, start_signal: i32, end_node: i32, call_on: bool) -> RoutePlan {
        let mut plan = self.plan(start_signal, end_node, call_on);
        if plan.is_valid() {
            self.set(&mut plan);
        }
        plan
    }

    /// Sets train routes along exactly this way. Without a start signal the way begins under a
    /// standing train, whose own segments are not in its way. Shunting routes may end on taken track.
    pub fn set_train_route(
        &mut self,
        start: Option<&TrackSignal>,
        path: &[TrackTravel],
        own: &HashSet<i32>,
        usage: RouteUse,
    ) -> RoutePlan {
        let mut plan = self.plan_train_route(start, path, own, usage);
        if !plan.is_valid() {
            return plan;
        }
        if start.is_none() {
            plan.routes[0].is_entered = true;
            plan.routes[0].used.extend(own);
        }
        self.set(&mut plan);
        plan
    }

    /// Sets a train route from where a train stands in place of these routes, or leaves them if it cannot be set.
    pub fn replace_with_train_route(
        &mut self,
        replaced: &[RouteId],
        path: &[TrackTravel],
        own: &HashSet<i32>,
        usage: RouteUse,
    ) -> RoutePlan {
        let (given_up, kept) = std::mem::take(&mut self.routes).into_iter().partition(|r| replaced.contains(&r.id));
        self.routes = kept;
        let plan = self.set_train_route(None, path, own, usage);
        if !plan.is_valid() {
            self.routes.extend::<Vec<Route>>(given_up);
        }
        plan
    }

    /// What [`Interlocking::set_train_route`] would do.
    pub fn plan_train_route(
        &self,
        start: Option<&TrackSignal>,
        path: &[TrackTravel],
        own: &HashSet<i32>,
        usage: RouteUse,
    ) -> RoutePlan {
        let is_shunting = matches!(usage, RouteUse::Shunting | RouteUse::ShuntingThrough);
        let mut routes = Vec::new();
        let mut from = start.copied();
        let mut leg = Vec::new();
        for (i, travel) in path.iter().enumerate() {
            leg.push(*travel);
            let signal = self.network.signal_at_end(*travel).copied();
            let is_last = i == path.len() - 1;
            let splits = signal.is_some_and(|s| s.is_main() || (is_shunting && s.kind == SignalType::Shunting));
            if !is_last && !splits {
                continue;
            }
            if from.is_none_or(|s| s.can_start_route()) {
                let line = match &signal {
                    Some(signal) if !is_shunting && signal.is_automatic() => self.line_from(signal),
                    _ => Vec::new(),
                };
                let free = if usage == RouteUse::Shunting && is_last { leg.len() - 1 } else { leg.len() };
                let mut problem = self.find_conflict(&leg, &line, free, own);
                let is_call_on =
                    problem.is_some() && usage == RouteUse::CallOn && from.is_some_and(|s| s.is_controlled());
                if is_call_on {
                    problem = self.find_conflict(&leg, &line, self.after_last_switch(&leg), own);
                }
                if let Some(problem) = problem {
                    return RoutePlan::refused(path.to_vec(), problem);
                }
                routes.push(Route {
                    id: 0,
                    start_signal: from.map(|s| s.id),
                    is_shunting,
                    is_call_on,
                    switch_speed: self.speed_over(&leg),
                    line,
                    is_open: !self.is_route_end(*travel),
                    is_entered: false,
                    is_passing: false,
                    locked: leg.iter().map(|t| t.segment_id).collect(),
                    used: BTreeSet::new(),
                    path: std::mem::take(&mut leg),
                });
            }
            from = signal;
            leg.clear();
        }
        let distinct: HashSet<i32> = path.iter().map(|t| t.segment_id).collect();
        if distinct.len() != path.len() {
            return RoutePlan::refused(path.to_vec(), "Cesta kříží sama sebe");
        }
        RoutePlan { routes, path: path.to_vec(), problem: None }
    }

    fn set(&mut self, plan: &mut RoutePlan) {
        for route in &mut plan.routes {
            route.id = self.next_route_id();
            self.routes.push(route.clone());
            self.set_switches(&route.path);
            if !route.is_shunting {
                self.directions.extend(route.path.iter().chain(&route.line).map(|t| (t.segment_id, t.forward)));
            }
        }
        self.announce();
    }

    fn next_route_id(&mut self) -> RouteId {
        self.last_route += 1;
        self.last_route
    }

    pub fn cancel(&mut self, id: RouteId) {
        if let Some(at) = self.routes.iter().position(|r| r.id == id) {
            self.routes.remove(at);
            self.announce();
        }
    }

    /// The speed a route allows: the slower of its signal's setting and its switches. The signal may show less.
    pub fn speed_of(&self, route: &Route) -> i32 {
        let signalled = route.start_signal.map_or(0, |id| self.network.signals()[&id].speed);
        let speed = slower(signalled, route.switch_speed);
        if route.is_call_on {
            return slower(speed, SPEED_ON_SIGHT);
        }
        // Both 30 and 50 are announced as 40, so they never follow each other (SŽ TNŽ 34 2620, 4.15.7).
        let end = route.path.last().and_then(|t| self.network.signal_at_end(*t));
        if speed == 50 && end.is_some_and(|end| end.speed == 30) { 40 } else { speed }
    }

    /// The speed in km/h that a segment's curve and equipment allow; 0 means no restriction.
    pub fn speed_on(&self, travel: TrackTravel) -> i32 {
        let segment = self.network.segment(travel.segment_id);
        let equipped = if segment.equipment.etcs { 0 } else { MOST_WITHOUT_ETCS };
        if segment.curve.is_straight() {
            return equipped;
        }
        let radius = segment.curve.radius();
        // Plain curves are canted, so they can be taken faster than switches.
        if !self.is_on_switch(travel) {
            return slower(equipped, ((4.3 * radius.sqrt() / 5.0) as i32 * 5).max(20));
        }
        // Lights cannot show the speed of the fastest switches, but it holds all the same.
        let signalled = SignalAspect::speed_for_radius(radius);
        let known = if signalled > 0 { signalled } else { (SignalAspect::switch_speed(radius) / 10.0) as i32 * 10 };
        slower(equipped, known)
    }

    /// Whether the switches between two adjoining segments lie for passing from one to the other.
    pub fn is_connected(&self, from: TrackTravel, to: TrackTravel) -> bool {
        self.next_on(from) == Some(to) && self.next_on(to.reversed()) == Some(from.reversed())
    }

    /// Whether the switches lie for the whole of a way.
    pub fn is_way_laid(&self, way: &[TrackTravel]) -> bool {
        way.windows(2).all(|pair| self.is_connected(pair[0], pair[1]))
    }

    /// Sets switches that no route takes care of, on a way beyond an automatic signal. False if
    /// they lie wrong and cannot be moved now.
    pub fn lay_switches(&mut self, way: &[TrackTravel]) -> bool {
        if self.is_way_laid(way) {
            return true;
        }
        if self.find_conflict(way, &[], way.len(), &HashSet::new()).is_some() {
            return false;
        }
        self.set_switches(way);
        self.directions.extend(way.iter().map(|t| (t.segment_id, t.forward)));
        self.announce();
        true
    }

    /// What travel over a segment became after the track was split or that was undone; empty if it is gone.
    pub fn current(&self, travel: TrackTravel) -> Vec<TrackTravel> {
        if self.network.has_segment(travel.segment_id) {
            return vec![travel];
        }
        let mut parts = self.successors(travel.segment_id);
        if !travel.forward {
            parts.reverse();
        }
        parts.into_iter().map(|segment_id| TrackTravel { segment_id, ..travel }).collect()
    }

    /// The section around a segment: up to dividing signals, through switches as they lie.
    pub fn section_at(&self, segment_id: i32) -> Vec<i32> {
        let mut section = vec![segment_id];
        for forward in [true, false] {
            let mut travel = TrackTravel::new(segment_id, forward);
            while !self.network.is_divided(self.network.node_at_end(travel).id) {
                // It may come from the leg the switch is not set for.
                let next = self.next_on(travel).filter(|next| {
                    self.next_on(next.reversed()).is_some_and(|back| back.segment_id == travel.segment_id)
                });
                let Some(next) = next.filter(|next| !section.contains(&next.segment_id)) else {
                    break;
                };
                travel = next;
                section.push(travel.segment_id);
            }
        }
        section
    }

    /// Where a train goes after a segment with the switches as they lie, or none at an open end.
    pub fn next_on(&self, travel: TrackTravel) -> Option<TrackTravel> {
        self.choose(self.network.node_at_end(travel).id, &self.network.continuations(travel))
    }

    /// Tells which segments have vehicles standing on them. Like marking by hand, this holds
    /// signals at stop but leaves routes alone.
    pub fn set_standing(&mut self, segment_ids: impl IntoIterator<Item = i32>) {
        let standing = segment_ids.into_iter().collect();
        if self.standing != standing {
            self.standing = standing;
            self.announce();
        }
    }

    /// Reports a train that has driven onto new segments, and all segments with vehicles on them
    /// now. Releases routes behind it.
    pub fn move_train(&mut self, entered: &[i32], standing: impl IntoIterator<Item = i32>) {
        self.standing = standing.into_iter().collect();
        self.release(entered);
    }

    /// Tells what a train is in the way of beside its own track.
    pub(crate) fn set_fouled(&mut self, train: i32, fouled: Vec<Fouled>) {
        if self.fouled.get(&train).map_or(&[][..], Vec::as_slice) == fouled {
            return;
        }
        if fouled.is_empty() {
            self.fouled.remove(&train);
        } else {
            self.fouled.insert(train, fouled);
        }
        self.announce();
    }

    /// The segments beside a train that nothing can pass on because of it.
    pub(crate) fn fouled_by(&self, train: i32) -> impl Iterator<Item = i32> + '_ {
        self.fouled.get(&train).into_iter().flatten().map(|fouled| fouled.segment_id)
    }

    /// Forgets what trains are in the way of.
    pub(crate) fn clear_fouled(&mut self) {
        self.fouled.clear();
    }

    /// Whether a vehicle on neighbouring track stands too close to a segment to pass it.
    pub fn is_fouled(&self, segment_id: i32) -> bool {
        self.fouled.values().flatten().any(|f| f.segment_id == segment_id)
    }

    /// Whether anything keeps a route from being set over a segment.
    pub fn is_taken(&self, segment_id: i32) -> bool {
        self.is_locked(segment_id) || self.is_occupied(segment_id) || self.is_fouled(segment_id)
    }

    /// Every segment that is taken, to look at many of them.
    pub(crate) fn all_taken(&self) -> FxHashSet<i32> {
        let locked = self.routes.iter().flat_map(|route| &route.locked);
        let fouled = self.fouled.values().flatten().map(|fouled| &fouled.segment_id);
        locked.chain(fouled).chain(&self.occupied).chain(&self.standing).copied().collect()
    }

    /// Metres from a switch within which vehicles on a leg are in the way of the other leg. The leg is given as travel
    /// towards the switch. 0 if there is none at its end.
    pub fn fouling_length(&self, leg: TrackTravel) -> f32 {
        self.with_fouling(leg, |fouling| fouling.metres)
    }

    /// Adds what a vehicle is in the way of when it stands this many metres from the end of a segment.
    pub(crate) fn add_fouled(&self, leg: TrackTravel, metres: f32, fouled: &mut Vec<Fouled>) {
        self.with_fouling(leg, |fouling| {
            if metres < fouling.metres {
                fouled.extend(fouling.others.iter().map(|id| Fouled { segment_id: *id, by: leg.segment_id }));
            }
        });
    }

    fn with_fouling<T>(&self, leg: TrackTravel, read: impl FnOnce(&Fouling) -> T) -> T {
        let mut known = self.foulings.lock().expect("never poisoned");
        read(known.entry(leg).or_insert_with(|| self.find_fouling(leg)))
    }

    fn find_fouling(&self, leg: TrackTravel) -> Fouling {
        const STEP: f32 = 5.0;
        const PRECISION: f32 = 0.05;
        if !self.is_switch_leg(leg) {
            return Fouling::default();
        }
        let network = &self.network;
        let others: Vec<i32> = network
            .continuations(leg)
            .into_iter()
            .flat_map(|beyond| network.continuations(beyond.reversed()))
            .map(|other| other.segment_id)
            .filter(|id| *id != leg.segment_id)
            .collect();
        let curve = network.curve(leg.segment_id);
        let is_clear = |metres: f32| {
            let point = curve.point_at(leg.along(curve.length, curve.length - metres));
            others.iter().all(|id| network.curve(*id).distance_to(point) >= CLEARANCE)
        };
        let mut clear = STEP;
        while clear < curve.length && !is_clear(clear) {
            clear += STEP;
        }
        if clear >= curve.length {
            return Fouling { metres: curve.length, others };
        }
        let mut taken = clear - STEP;
        while clear - taken > PRECISION {
            let middle = (clear + taken) / 2.0;
            if is_clear(middle) { clear = middle } else { taken = middle }
        }
        Fouling { metres: clear, others }
    }

    /// Lets time pass for trains that are coming to a stop on station track.
    pub(crate) fn pass_time(&mut self, seconds: f32) {
        for arrival in &mut self.arrivals {
            arrival.left -= seconds;
        }
        self.arrivals.retain(|arrival| arrival.left > 0.0);
    }

    /// Reports that a train on these segments has stopped.
    pub(crate) fn note_stop(&mut self, segment_ids: impl Iterator<Item = i32> + Clone) {
        self.arrivals.retain(|arrival| !arrival.track.iter().any(|t| segment_ids.clone().any(|id| id == t.segment_id)));
    }

    /// Marked by hand, or with a vehicle on it.
    pub fn is_occupied(&self, segment_id: i32) -> bool {
        self.occupied.contains(&segment_id) || self.standing.contains(&segment_id)
    }

    /// Marks track by hand. Unlike a passing train this leaves routes alone: their signals
    /// drop to stop while the track is occupied and clear again after.
    pub fn mark_occupied(&mut self, segment_ids: &[i32], occupied: bool) {
        for id in segment_ids {
            if occupied {
                self.occupied.insert(*id);
            } else {
                self.occupied.remove(id);
            }
        }
        self.announce();
    }

    /// Reports a train on, or gone from, a segment. Releases routes behind it.
    pub fn set_occupied(&mut self, segment_id: i32, occupied: bool) {
        if occupied {
            if self.occupied.insert(segment_id) {
                self.release(&[segment_id]);
            }
        } else if self.occupied.remove(&segment_id) {
            self.release(&[]);
        }
    }

    fn release(&mut self, entered: &[i32]) {
        self.note_arrivals(entered);
        let (occupied, standing, network) = (&self.occupied, &self.standing, &self.network);
        let is_occupied = |id: &i32| occupied.contains(id) || standing.contains(id);
        for route in &mut self.routes {
            route.used.extend(entered.iter().filter(|id| route.locked.contains(id)));
            if !route.is_entered && entered.contains(&route.path[0].segment_id) {
                route.is_entered = true;
                route.is_passing = route.is_shunting;
            }
            let is_left = |id: &i32| route.used.contains(id) && !is_occupied(id);
            let left = route.locked[..route.locked.len().saturating_sub(1)].iter().take_while(|id| is_left(id)).count();
            route.locked.drain(..left);
            // Until the whole of it has left the track before the signal, or at least the track right behind it, if
            // vehicles have stayed there (SŽ TNŽ 34 2620, 9.4.1).
            route.is_passing = route.is_passing
                && !is_left(&route.path[0].segment_id)
                && network.continuations(route.path[0].reversed()).iter().any(|t| is_occupied(&t.segment_id));
        }
        // Done once the whole train stands on the last segment.
        self.routes
            .retain(|r| !(r.is_entered && !r.is_passing && r.locked.len() == 1 && r.used.contains(&r.locked[0])));
        self.announce();
    }

    /// Remembers trains that come onto the track their routes end with. Shunting must not come against them until they
    /// have stopped (SŽ TNŽ 34 2620, 8.1.4 and 8.1.5).
    fn note_arrivals(&mut self, entered: &[i32]) {
        let mut arrivals = std::mem::take(&mut self.arrivals);
        arrivals.retain(|arrival| arrival.track.iter().any(|t| self.is_occupied(t.segment_id)));
        for route in self.routes.iter().filter(|r| !r.is_shunting && r.line.is_empty()) {
            let track = &route.path[self.after_last_switch(&route.path)..];
            let first = track[0].segment_id;
            if entered.contains(&first) && !route.used.contains(&first) {
                arrivals.push(Arrival { track: track.to_vec(), left: time_to_stop(self.length_of(track)) });
            }
        }
        self.arrivals = arrivals;
    }

    pub fn aspect_of(&self, signal: &TrackSignal) -> SignalAspect {
        match signal.kind {
            SignalType::EtcsLocation | SignalType::SpeedBoard | SignalType::SpeedWarning => return SignalAspect::DARK,
            SignalType::Distant => return self.news_at(signal).aspect(),
            SignalType::Repeater => return SignalAspect { white: Lamp::On, ..self.news_at(signal).aspect() },
            SignalType::Shunting if self.allows_shunting(signal) => return SignalAspect::SHUNTING_ALLOWED,
            SignalType::Shunting => return SignalAspect::SHUNTING_FORBIDDEN,
            _ => {}
        }

        if self.is_calling_on(signal) {
            return SignalAspect::call_on(signal.kind == SignalType::EtcsStop);
        }
        if self.is_being_passed(signal) {
            return SignalAspect::SHUNTING_ALLOWED;
        }
        if !self.may_pass(signal) {
            return match signal.kind {
                SignalType::EtcsStop => SignalAspect::SHUNTING_FORBIDDEN,
                SignalType::EtcsBlock => SignalAspect::DARK,
                _ => SignalAspect::STOP,
            };
        }
        if self.route_from(signal.id).is_some_and(|r| r.is_shunting) {
            return SignalAspect::SHUNTING_ALLOWED;
        }
        if matches!(signal.kind, SignalType::EtcsStop | SignalType::EtcsBlock) {
            return SignalAspect::ETCS_PROCEED;
        }
        let news = self.news_at(signal);
        let white = if news.is_sudden { Lamp::On } else { Lamp::Off };
        SignalAspect { white, ..news.aspect() }.with_speed(news.given)
    }

    /// The speed in km/h that a main signal's lower light gives now; 0 means no restriction.
    pub fn speed_at(&self, signal: &TrackSignal) -> i32 {
        let Some(route) = self.route_from(signal.id) else { return 0 };
        let speed = self.speed_of(route);
        // Only that much is ever lowered.
        if speed <= MOST_WITH_WHITE || route.is_shunting { speed } else { self.news_at(signal).given }
    }

    /// The speed allowed past the switches behind a main signal, up to the next one: the one its
    /// upper light tells to expect if that is higher than the lower light's (SŽ D1, article 125).
    pub fn speed_beyond_switches(&self, signal: &TrackSignal) -> i32 {
        let news = self.news_at(signal);
        if news.stops { news.given } else { faster(news.given, SignalAspect::announced(news.speed)) }
    }

    /// The speed of the last board before a place, or 0 if there is none.
    pub fn line_speed_on(&self, travel: TrackTravel) -> i32 {
        if let Some(known) = self.line_speeds.lock().expect("never poisoned").get(&travel) {
            return *known;
        }
        let speed = self.last_board_before(travel).map_or(0, |board| board.speed);
        self.line_speeds.lock().expect("never poisoned").insert(travel, speed);
        speed
    }

    fn last_board_before(&self, travel: TrackTravel) -> Option<TrackSignal> {
        let mut seen = HashSet::new();
        let mut back = travel.reversed();
        while seen.insert(back) {
            back = self.next_on(back)?;
            let signal = self.network.signal_at_end(back.reversed());
            if let Some(board) = signal.filter(|s| s.kind == SignalType::SpeedBoard) {
                return Some(*board);
            }
        }
        None
    }

    /// What is wrong with where a signal stands, or none if nothing is.
    pub fn find_fault(&self, signal: &TrackSignal) -> Option<String> {
        if signal.kind == SignalType::Block && self.guards_switch(self.network.departures(signal)) {
            return Some("Před výhybkou nesmí stát oddílové návěstidlo, patří sem vjezdové".into());
        }
        if signal.is_main() && self.metres_to_neutral(signal) < electrification::RUN_UP {
            let least = electrification::RUN_UP;
            return Some(format!("Neutrální úsek začíná blíž než {least:.0} m, vlak se k němu nemusí stihnout rozjet"));
        }
        if signal.kind != SignalType::Distant {
            return None;
        }
        let way = self.way_to_next_main(signal);
        let least = self.braking_distance_before(signal);
        let meets_main = way.last().and_then(|t| self.network.signal_at_end(*t)).is_some_and(TrackSignal::is_main);
        (meets_main && self.length_of(&way) < least)
            .then(|| format!("Hlavní návěstidlo je blíž než {least:.0} m, patří sem opakovací předvěst"))
    }

    /// What else is against the rules about where a signal stands (SŽ TNŽ 34 2620). Everything works all the same.
    pub fn find_warnings(&self, signal: &TrackSignal) -> Vec<String> {
        let mut warnings = Vec::new();
        let is_entry = signal.kind == SignalType::Entry;
        if !is_entry && !matches!(signal.kind, SignalType::Block | SignalType::Distant) {
            return warnings;
        }
        // 4.4.5
        if is_entry && let Some(metres) = self.metres_to_switch(signal).filter(|metres| *metres < BEFORE_SWITCH) {
            warnings.push(format!("Výhybka je jen {:.0} m za návěstidlem, má být aspoň {BEFORE_SWITCH:.0} m", metres));
        }
        let least = self.braking_distance_before(signal);
        let way = self.way_to_next_main(signal);
        let distance = self.length_of(&way);
        let next = way.last().and_then(|t| self.network.signal_at_end(*t)).filter(|next| next.is_main());
        // 4.12.2
        if signal.kind == SignalType::Distant {
            if next.is_some() && distance > 2.0 * least {
                let most = 2.0 * least;
                warnings
                    .push(format!("Hlavní návěstidlo je {distance:.0} m daleko, předvěst smí být nejvýš {most:.0} m"));
            }
            return warnings;
        }
        // 4.7.2 and 4.10.2
        let place = self.network.nodes()[&signal.node_id].position;
        if self.network.platforms().values().any(|p| p.locate(place, p.edge() + 0.3).is_some()) {
            warnings.push("U nástupiště nesmí stát vjezdové ani oddílové návěstidlo".into());
        }
        // 4.5.2
        let is_block = signal.kind == SignalType::Block;
        if is_block
            && distance < least
            && next.is_some_and(|next| matches!(next.kind, SignalType::Block | SignalType::Entry))
        {
            warnings
                .push(format!("Další návěstidlo je {distance:.0} m daleko, zábrzdná vzdálenost je tu {least:.0} m"));
        }
        // 4.5.1
        if let Some(most) = self.lacks_announcement(signal) {
            warnings.push(format!("Chybí předvěst, do {most:.0} m před návěstidlem ho nic nepředvěstí"));
        }
        warnings
    }

    /// Metres to the first switch before the next main signal: to its point, or to where the other leg comes too close.
    fn metres_to_switch(&self, signal: &TrackSignal) -> Option<f32> {
        let mut seen = HashSet::new();
        let mut metres = 0.0;
        let mut travel = *self.network.departures(signal).first()?;
        while seen.insert(travel) {
            metres += self.network.length_of(travel);
            if self.network.signal_at_end(travel).is_some_and(TrackSignal::is_main) {
                return None;
            }
            match self.network.continuations(travel)[..] {
                [] => return None,
                [next] if self.is_switch_leg(travel) => {
                    debug_assert!(self.network.continuations(next.reversed()).len() > 1);
                    return Some(metres - self.fouling_length(travel));
                }
                [next] => travel = next,
                _ => return Some(metres),
            }
        }
        None
    }

    /// In how many metres before a signal there is no other one that would announce it, or none if there is. Neither has
    /// one to be where drivers see it in the cab, or where the track is too short.
    fn lacks_announcement(&self, signal: &TrackSignal) -> Option<f32> {
        let ahead = self.network.departures(signal).first()?.reversed();
        let first = *self.network.continuations(ahead).first()?;
        if self.network.segment(first.segment_id).equipment.etcs {
            return None;
        }
        let least = braking_distance_for(self.line_speed_on(first.reversed()));
        let mut longest = 0.0_f32;
        let mut seen = HashSet::new();
        let mut ways = vec![(first, 0.0)];
        while let Some((back, before)) = ways.pop() {
            if !seen.insert(back) {
                continue;
            }
            let metres = before + self.network.length_of(back);
            longest = longest.max(metres);
            if metres > 2.0 * least {
                continue;
            }
            for next in self.network.continuations(back) {
                let at_joint = self.network.signal_at_end(next.reversed());
                if at_joint.is_some_and(|s| s.is_main() || s.kind == SignalType::Distant) {
                    return None;
                }
                ways.push((next, metres));
            }
        }
        (longest >= least).then_some(2.0 * least)
    }

    fn metres_to_neutral(&self, signal: &TrackSignal) -> f32 {
        let mut metres = 0.0;
        for travel in self.way_to_next_main(signal) {
            let segment = self.network.segment(travel.segment_id);
            if segment.equipment.catenary == Catenary::Neutral {
                return metres;
            }
            metres += segment.curve.length;
        }
        f32::INFINITY
    }

    /// Whether there is a switch on the way before the next main signal. Block signals must not guard any.
    pub fn guards_switch(&self, departures: Vec<TrackTravel>) -> bool {
        let mut seen = HashSet::new();
        let mut options = departures;
        while let [travel] = options[..] {
            if !seen.insert(travel) || self.network.signal_at_end(travel).is_some_and(TrackSignal::is_main) {
                return false;
            }
            options = self.network.continuations(travel);
            if let [next] = options[..]
                && self.network.continuations(next.reversed()).len() > 1
            {
                return true;
            }
        }
        options.len() > 1
    }

    /// Whether a main signal lets a train pass at stop, on sight.
    pub fn is_calling_on(&self, signal: &TrackSignal) -> bool {
        self.route_from(signal.id).is_some_and(|r| r.is_call_on)
    }

    /// Whether a train, or a shunting movement, may pass a main signal now. One that calls a train on is still at stop.
    pub fn may_pass(&self, signal: &TrackSignal) -> bool {
        if signal.is_automatic() {
            let block = self.way_to_next_main(signal);
            return !block.is_empty()
                && block.iter().all(|t| {
                    !self.is_occupied(t.segment_id)
                        && !self.is_fouled(t.segment_id)
                        && self.directions.get(&t.segment_id).is_none_or(|d| *d == t.forward)
                });
        }
        self.route_from(signal.id).is_some_and(|route| {
            let needed = &route.path[..route.path.len() - route.is_shunting as usize];
            !route.is_call_on
                && needed.iter().all(|t| !self.is_occupied(t.segment_id))
                && route.path.iter().all(|t| !self.is_fouled(t.segment_id))
        })
    }

    /// The index of the first segment from which on there is no switch any more.
    fn after_last_switch(&self, leg: &[TrackTravel]) -> usize {
        let mut first = leg.len() - 1;
        while first > 0
            && self.network.continuations(leg[first - 1]).len() == 1
            && self.network.continuations(leg[first].reversed()).len() == 1
        {
            first -= 1;
        }
        first
    }

    /// `free` is how many segments from the start of the leg must not have a vehicle on them.
    fn find_conflict(
        &self,
        leg: &[TrackTravel],
        line: &[TrackTravel],
        free: usize,
        own: &HashSet<i32>,
    ) -> Option<&'static str> {
        for (i, travel) in leg.iter().enumerate() {
            if own.contains(&travel.segment_id) {
                continue;
            }
            if self.is_locked(travel.segment_id) {
                return Some("Kolej je v jiné postavené cestě");
            }
            if i < free && self.is_occupied(travel.segment_id) {
                return Some("Kolej je obsazená");
            }
            let mut fouled = self.fouled.values().flatten();
            if fouled.any(|f| f.segment_id == travel.segment_id && !own.contains(&f.by)) {
                return Some("Vozidlo na sousední koleji stojí příliš blízko výhybky");
            }
            if self.arrivals.iter().any(|a| a.track.contains(&travel.reversed())) {
                return Some("Proti jede vlak, který ještě nezastavil");
            }
        }

        let claimed: HashSet<TrackTravel> =
            self.routes.iter().filter(|r| !r.is_shunting).flat_map(|r| r.line.iter().chain(&r.path)).copied().collect();
        if leg.iter().chain(line).any(|t| claimed.contains(&t.reversed())) {
            return Some("Trať má souhlas pro opačný směr");
        }
        let is_opposed = |t: &TrackTravel| {
            self.is_occupied(t.segment_id) && self.directions.get(&t.segment_id).is_some_and(|d| *d != t.forward)
        };
        line.iter().any(is_opposed).then_some("Proti jede vlak")
    }

    fn news_at(&self, signal: &TrackSignal) -> News {
        self.news_within(signal, f32::INFINITY, &mut HashSet::new())
    }

    /// What both lights tell. The upper one is about the next main signal, unless that one has news which
    /// come too suddenly: then this one tells them already (SŽ D1, picture A.10).
    /// `within` is in metres; nothing beyond matters to who asks. Track may run in a circle, so it knows what it has
    /// `seen`.
    fn news_within(&self, signal: &TrackSignal, within: f32, seen: &mut HashSet<i32>) -> News {
        let way = self.route_from(signal.id).map_or_else(|| self.way_to_next_main(signal), |r| r.path.clone());
        let distance = self.length_of(&way);
        let set = self.route_from(signal.id).map_or(0, |route| self.speed_of(route));
        if distance >= within || !seen.insert(signal.id) {
            return News { given: set, stops: false, speed: 0, distance, is_sudden: false };
        }
        let least = self.braking_distance_before(signal);
        let tell = |stops: bool, speed: i32, metres: f32| {
            let is_sudden = metres < least && (stops || is_much_slower(speed, set));
            let news = News { given: set, stops, speed, distance: metres, is_sudden };
            if !is_sudden || set <= MOST_WITH_WHITE || !signal.kind.can_show_speed() {
                return news;
            }
            // White never shines with a number or stripes (SŽ TNŽ 34 2620, 4.15.8).
            let given = if stops { MOST_WITH_WHITE } else { speed.max(MOST_WITH_WHITE) };
            News { given, is_sudden: stops, ..news }
        };

        // Track that just ends counts as a signal at stop.
        let next = way.last().and_then(|t| self.network.signal_at_end(*t)).filter(|next| {
            next.is_main() && self.may_pass(next) && !self.route_from(next.id).is_some_and(|r| r.is_shunting)
        });
        let Some(next) = next else {
            return tell(true, 0, distance);
        };
        let beyond = self.news_within(next, self.braking_distance_before(next), seen);
        let about_next = tell(false, beyond.given, distance);
        if !beyond.is_sudden {
            return about_next;
        }
        let about_beyond = tell(beyond.stops, beyond.speed, distance + beyond.distance);
        News {
            given: slower(about_next.given, about_beyond.given),
            is_sudden: about_next.is_sudden || about_beyond.is_sudden,
            ..about_beyond
        }
    }

    fn braking_distance_before(&self, signal: &TrackSignal) -> f32 {
        let departure = self.network.departures(signal).first().copied();
        braking_distance_for(departure.map_or(0, |t| self.line_speed_on(t)))
    }

    fn length_of(&self, way: &[TrackTravel]) -> f32 {
        sum(way.iter().map(|t| self.network.length_of(*t)))
    }

    /// Whether a shunting signal lies on a route for shunting, and has not been passed whole there yet. It is valid for
    /// shunting only (SŽ D1, articles 213 and 220), so on the route of a train it stays as it is, wherever that begins
    /// (SŽ TNŽ 34 2620, 4.15.2 and 9.3.3).
    fn allows_shunting(&self, signal: &TrackSignal) -> bool {
        if self.route_from(signal.id).is_some() {
            return self.may_pass(signal);
        }
        if self.is_being_passed(signal) {
            return true;
        }
        let beyond = self.network.departures(signal);
        let mut shunting = self.routes.iter().filter(|r| r.is_shunting);
        shunting.any(|r| {
            let is_left = |id: i32| r.used.contains(&id) && !self.is_occupied(id);
            let is_before = |pair: &[TrackTravel]| {
                beyond.contains(&pair[1]) && r.locked.contains(&pair[0].segment_id) && !is_left(pair[1].segment_id)
            };
            r.path.windows(2).any(is_before)
        })
    }

    /// Whether a shunting movement has passed a signal, but not the whole of it.
    fn is_being_passed(&self, signal: &TrackSignal) -> bool {
        self.routes.iter().any(|r| r.is_passing && r.start_signal == Some(signal.id))
    }

    /// Segments up to the next main signal for the same direction, as the switches lie.
    fn way_to_next_main(&self, signal: &TrackSignal) -> Vec<TrackTravel> {
        self.follow_line(signal, TrackSignal::is_main)
    }

    /// Open line up to the next signal that is not automatic.
    fn line_from(&self, signal: &TrackSignal) -> Vec<TrackTravel> {
        self.follow_line(signal, TrackSignal::is_controlled)
    }

    fn follow_line(&self, signal: &TrackSignal, ends_at: impl Fn(&TrackSignal) -> bool) -> Vec<TrackTravel> {
        let mut way = Vec::new();
        // Track may run in a circle.
        let mut seen = HashSet::new();
        let mut next = self.choose(signal.node_id, &self.network.departures(signal));
        while let Some(travel) = next {
            if !seen.insert(travel) {
                break;
            }
            way.push(travel);
            if self.network.signal_at_end(travel).is_some_and(&ends_at) {
                break;
            }
            next = self.next_on(travel);
        }
        way
    }

    /// The way a switch lies for, or the straightest one if it has never been set.
    fn choose(&self, node: i32, options: &[TrackTravel]) -> Option<TrackTravel> {
        if options.len() < 2 {
            return options.first().copied();
        }
        let chosen = self.switches.get(&node).and_then(|leg| options.iter().copied().find(|o| o.segment_id == *leg));
        chosen
            .or_else(|| crate::math::max_by_key(options.iter().copied(), |t| self.network.curve(t.segment_id).radius()))
    }

    fn set_switches(&mut self, way: &[TrackTravel]) {
        self.line_speeds.get_mut().expect("never poisoned").clear();
        for pair in way.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let node = self.network.node_at_end(from).id;
            if self.network.continuations(from).len() > 1 {
                self.switches.insert(node, to.segment_id);
            } else if self.network.continuations(to.reversed()).len() > 1 {
                self.switches.insert(node, from.segment_id);
            }
        }
    }

    /// The lowest speed over the curved switch legs of a way.
    fn speed_over(&self, way: &[TrackTravel]) -> i32 {
        way.iter().fold(0, |slowest, travel| {
            let curve = self.network.curve(travel.segment_id);
            if curve.is_straight() || !self.is_on_switch(*travel) {
                slowest
            } else {
                slower(slowest, SignalAspect::speed_for_radius(curve.radius()))
            }
        })
    }

    /// Whether a route may end with this segment.
    pub fn is_route_end(&self, travel: TrackTravel) -> bool {
        self.network.signal_at_end(travel).is_some_and(TrackSignal::divides_track)
            || self.network.continuations(travel).is_empty()
    }

    fn is_on_switch(&self, travel: TrackTravel) -> bool {
        self.is_switch_leg(travel) || self.is_switch_leg(travel.reversed())
    }

    /// Whether the segment ends on the two-way side of a switch.
    fn is_switch_leg(&self, travel: TrackTravel) -> bool {
        self.network
            .only_continuation(travel)
            .is_some_and(|beyond| self.network.continuations(beyond.reversed()).len() > 1)
    }

    /// Something about signals or track has changed.
    fn announce(&mut self) {
        self.revision += 1;
    }

    fn follow_changes(&mut self) {
        let mut is_edited = false;
        for change in self.network.take_changes() {
            match change {
                NetworkChange::Split { whole, first, second } => {
                    self.halves.insert(whole, [first, second]);
                    self.wholes.extend([(first, whole), (second, whole)]);
                }
                NetworkChange::Cleared => self.clear(),
                NetworkChange::Edited => is_edited = true,
            }
        }
        if is_edited {
            self.follow_edit();
        }
    }

    fn follow_edit(&mut self) {
        self.names.take();
        self.stations.take();
        self.forget_found();
        let occupied = std::mem::take(&mut self.occupied);
        self.occupied = occupied.into_iter().flat_map(|id| self.kept_or_successors(id)).collect();
        let directions = std::mem::take(&mut self.directions);
        self.directions = directions
            .into_iter()
            .flat_map(|(id, forward)| self.kept_or_successors(id).into_iter().map(move |id| (id, forward)))
            .collect();
        let mut arrivals = std::mem::take(&mut self.arrivals);
        for arrival in &mut arrivals {
            arrival.track = arrival.track.iter().flat_map(|t| self.current(*t)).collect();
        }
        arrivals.retain(|arrival| !arrival.track.is_empty());
        self.arrivals = arrivals;
        let mut routes = std::mem::take(&mut self.routes);
        for route in &mut routes {
            self.follow_route(route);
        }
        let network = &self.network;
        self.switches.retain(|node, _| network.nodes().contains_key(node));
        routes.retain(|r| self.is_intact(r));
        self.routes = routes;
        self.announce();
    }

    fn kept_or_successors(&self, id: i32) -> Vec<i32> {
        if self.network.has_segment(id) { vec![id] } else { self.successors(id) }
    }

    /// What a vanished segment became: its halves, or the whole it was split from.
    fn successors(&self, id: i32) -> Vec<i32> {
        if let Some(parts) = self.parts_of(id) {
            return parts;
        }
        let mut id = id;
        while let Some(whole) = self.wholes.get(&id) {
            if self.network.has_segment(*whole) {
                return vec![*whole];
            }
            id = *whole;
        }
        Vec::new()
    }

    fn parts_of(&self, id: i32) -> Option<Vec<i32>> {
        if self.network.has_segment(id) {
            return Some(vec![id]);
        }
        // Losing one half means the track was removed, not split.
        let [first, second] = *self.halves.get(&id)?;
        let mut parts = self.parts_of(first)?;
        parts.extend(self.parts_of(second)?);
        Some(parts)
    }

    /// Moves a route onto the segments its track now consists of.
    fn follow_route(&mut self, route: &mut Route) {
        if route.path.iter().chain(&route.line).all(|t| self.network.has_segment(t.segment_id)) {
            return;
        }

        // Kept as it is when gone, so the route is seen to be broken.
        let current = |travel: &TrackTravel| {
            let parts = self.current(*travel);
            if parts.is_empty() { vec![*travel] } else { parts }
        };
        let followed = |way: &[TrackTravel]| -> Vec<TrackTravel> {
            way.iter().flat_map(current).collect::<IndexSet<_>>().into_iter().collect()
        };
        let ids_of = |is_wanted: &dyn Fn(i32) -> bool| -> IndexSet<i32> {
            route.path.iter().filter(|t| is_wanted(t.segment_id)).flat_map(current).map(|t| t.segment_id).collect()
        };
        let locked = ids_of(&|id| route.locked.contains(&id)).into_iter().collect();
        let used = ids_of(&|id| route.used.contains(&id)).into_iter().collect();
        let (path, line) = (followed(&route.path), followed(&route.line));
        (route.locked, route.used, route.path, route.line) = (locked, used, path, line);
        if self.is_intact(route) {
            self.set_switches(&route.path);
        }
    }

    fn is_intact(&self, route: &Route) -> bool {
        if let Some(id) = route.start_signal
            && !self.network.signals().get(&id).is_some_and(TrackSignal::can_start_route)
        {
            return false;
        }
        if route.path.iter().chain(&route.line).any(|t| !self.network.has_segment(t.segment_id)) {
            return false;
        }
        // A new main signal on the way, or a missing one at its end, makes it a different route.
        let (last, before) = route.path.split_last().expect("a route has a way");
        !before.iter().any(|t| self.network.signal_at_end(*t).is_some_and(TrackSignal::is_main))
            && (route.is_open || self.is_route_end(*last))
    }
}
