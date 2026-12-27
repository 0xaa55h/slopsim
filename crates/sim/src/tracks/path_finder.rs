//! Finds the shortest way through the network without reversing.

use super::{Catenary, TrackNetwork, TrackPosition, TrackTravel};
use rustc_hash::FxHashMap;

/// Segments in travel order.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackPath {
    pub travels: Vec<TrackTravel>,
    pub length: f32,
}

/// From one place to another, setting off in the given direction. None if there is no way.
pub fn between(network: &TrackNetwork, from: TrackPosition, forward: bool, to: TrackPosition) -> Option<TrackPath> {
    let start = TrackTravel::new(from.segment_id, forward);
    let along = |travel: TrackTravel, distance: f32| travel.along(network.length_of(travel), distance);

    let passed = along(start, from.distance);
    if from.segment_id == to.segment_id && along(start, to.distance) >= passed {
        return Some(TrackPath { travels: vec![start], length: along(start, to.distance) - passed });
    }

    // The last segment is only travelled up to the destination.
    let mut path = search(
        network,
        network.continuations(start),
        |t| t.segment_id == to.segment_id,
        |_| false,
        |t| along(t, to.distance),
    )?;
    path.travels.insert(0, start);
    path.length += network.length_of(start) - passed;
    Some(path)
}

/// Asks for the shortest way that a train could take, whatever stands on it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Question {
    pub from: TrackTravel,
    /// Any of these will do.
    pub goals: Vec<TrackTravel>,
    /// If given, all of the way but its first segment has to be under one of these.
    pub wires: Option<Vec<Catenary>>,
}

impl Question {
    pub(super) fn answer(&self, network: &TrackNetwork) -> Option<TrackPath> {
        let is_blocked = |t: TrackTravel| {
            let wire = || network.segment(t.segment_id).equipment.catenary;
            t != self.from && self.wires.as_ref().is_some_and(|wires| !wires.contains(&wire()))
        };
        search(network, [self.from], |t| self.goals.contains(&t), is_blocked, |t| network.length_of(t))
    }
}

/// From any of the first segments to one that satisfies the goal, avoiding blocked ones.
/// `goal_length` tells how much of the last segment counts.
pub fn search(
    network: &TrackNetwork,
    first: impl IntoIterator<Item = TrackTravel>,
    is_goal: impl Fn(TrackTravel) -> bool,
    is_blocked: impl Fn(TrackTravel) -> bool,
    goal_length: impl Fn(TrackTravel) -> f32,
) -> Option<TrackPath> {
    explore(network, first, is_goal, |t, _| !is_blocked(t), goal_length)
}

/// Looks only at segments that are worth it, given how far it is up to them.
fn explore(
    network: &TrackNetwork,
    first: impl IntoIterator<Item = TrackTravel>,
    is_goal: impl Fn(TrackTravel) -> bool,
    is_worth: impl Fn(TrackTravel, f32) -> bool,
    goal_length: impl Fn(TrackTravel) -> f32,
) -> Option<TrackPath> {
    let mut open = Open::default();
    for travel in first {
        if is_worth(travel, 0.0) {
            open.reach(travel, 0.0, None);
        }
    }
    while let Some(Entry { travel, is_finished, distance }) = open.queue.pop() {
        if is_finished {
            return Some(TrackPath { travels: open.way_to(travel), length: distance });
        }
        if distance > open.best[&travel] {
            continue;
        }
        // Goals are queued a second time with their final length, so the shortest is found first.
        if is_goal(travel) {
            open.queue.push(Entry { travel, is_finished: true, distance: distance + goal_length(travel) });
        }
        let (onward, length) = network.onward(travel);
        let beyond = distance + length;
        for &next in onward {
            if is_worth(next, beyond) {
                open.reach(next, beyond, Some(travel));
            }
        }
    }
    None
}

/// The same as `search` to the end of one of these goals, unless that is further than `longest`. Far quicker, as it only
/// looks where it could still come to a goal in time.
pub fn search_within(
    network: &TrackNetwork,
    first: &[TrackTravel],
    goals: &[TrackTravel],
    is_blocked: impl Fn(TrackTravel) -> bool,
    longest: f32,
) -> Option<TrackPath> {
    let left = network.distances_to(goals);
    // The shortest way is no longer than any other.
    let some = some_way(network, &left, first, goals, &is_blocked, longest)?;
    let is_worth = |t: TrackTravel, before: f32| is_in_time(&left, t, before, some) && !is_blocked(t);
    explore(network, first.iter().copied(), |t| goals.contains(&t), is_worth, |t| network.length_of(t))
}

/// Whether one could still be at a goal after so many metres, if nothing stands in the way.
fn is_in_time(left: &Distances, travel: TrackTravel, before: f32, longest: f32) -> bool {
    // Adding up in another order may give a little more or less.
    const SLACK: f32 = 1.0;
    left.get(&travel).is_some_and(|left| before + left <= longest + SLACK)
}

/// The length of the first way that is found when always going on where the goal seems nearest.
fn some_way(
    network: &TrackNetwork,
    left: &Distances,
    first: &[TrackTravel],
    goals: &[TrackTravel],
    is_blocked: impl Fn(TrackTravel) -> bool,
    longest: f32,
) -> Option<f32> {
    let mut open = Open::default();
    let reach = |open: &mut Open, travel: TrackTravel, before: f32| {
        if !is_in_time(left, travel, before, longest)
            || is_blocked(travel)
            || open.best.get(&travel).is_some_and(|known| *known <= before)
        {
            return None;
        }
        open.best.insert(travel, before);
        open.queue.push(Entry { travel, is_finished: false, distance: before + left[&travel] });
        let length = before + network.length_of(travel);
        (goals.contains(&travel) && length <= longest).then_some(length)
    };
    if let Some(length) = first.iter().find_map(|travel| reach(&mut open, *travel, 0.0)) {
        return Some(length);
    }
    while let Some(Entry { travel, .. }) = open.queue.pop() {
        let (onward, length) = network.onward(travel);
        let beyond = open.best[&travel] + length;
        if let Some(length) = onward.iter().find_map(|next| reach(&mut open, *next, beyond)) {
            return Some(length);
        }
    }
    None
}

/// Metres from the start of every segment to the end of the nearest goal, whatever stands in the way.
pub type Distances = FxHashMap<TrackTravel, f32>;

pub(super) fn distances_to(network: &TrackNetwork, goals: &[TrackTravel]) -> Distances {
    let mut open = Open::default();
    for goal in goals {
        open.reach(*goal, network.length_of(*goal), None);
    }
    while let Some(Entry { travel, distance, .. }) = open.queue.pop() {
        if distance > open.best[&travel] {
            continue;
        }
        // What leads here is what goes on from here the other way.
        for back in network.onward(travel.reversed()).0 {
            let before = back.reversed();
            open.reach(before, distance + network.length_of(before), None);
        }
    }
    open.best
}

/// How far the search has come.
#[derive(Default)]
struct Open {
    queue: Queue,
    best: FxHashMap<TrackTravel, f32>,
    previous: FxHashMap<TrackTravel, TrackTravel>,
}

impl Open {
    fn reach(&mut self, travel: TrackTravel, before: f32, from: Option<TrackTravel>) {
        if self.best.get(&travel).is_some_and(|known| *known <= before) {
            return;
        }
        self.best.insert(travel, before);
        if let Some(from) = from {
            self.previous.insert(travel, from);
        }
        self.queue.push(Entry { travel, is_finished: false, distance: before });
    }

    fn way_to(&self, travel: TrackTravel) -> Vec<TrackTravel> {
        let mut way: Vec<_> = std::iter::successors(Some(travel), |t| self.previous.get(t).copied()).collect();
        way.reverse();
        way
    }
}

#[derive(Clone, Copy)]
struct Entry {
    travel: TrackTravel,
    is_finished: bool,
    distance: f32,
}

/// A heap with four children to every entry. Which of two equally long ways is found depends on
/// how it is ordered, so it stays as it is: saved games go on along the same ways.
#[derive(Default)]
struct Queue {
    entries: Vec<Entry>,
}

impl Queue {
    fn push(&mut self, entry: Entry) {
        let mut at = self.entries.len();
        self.entries.push(entry);
        while at > 0 {
            let parent = (at - 1) / 4;
            if entry.distance >= self.entries[parent].distance {
                break;
            }
            self.entries[at] = self.entries[parent];
            at = parent;
        }
        self.entries[at] = entry;
    }

    fn pop(&mut self) -> Option<Entry> {
        let last = self.entries.pop()?;
        let Some(first) = self.entries.first().copied() else {
            return Some(last);
        };
        let mut at = 0;
        loop {
            let children = 4 * at + 1..(4 * at + 5).min(self.entries.len());
            let mut least = None;
            for child in children {
                if least.is_none_or(|l: usize| self.entries[child].distance < self.entries[l].distance) {
                    least = Some(child);
                }
            }
            match least {
                Some(child) if self.entries[child].distance < last.distance => {
                    self.entries[at] = self.entries[child];
                    at = child;
                }
                _ => break,
            }
        }
        self.entries[at] = last;
        Some(first)
    }
}
