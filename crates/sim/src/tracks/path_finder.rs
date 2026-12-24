//! Finds the shortest way through the network without reversing.

use super::{TrackNetwork, TrackPosition, TrackTravel};
use std::collections::HashMap;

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

/// From any of the first segments to one that satisfies the goal, avoiding blocked ones.
/// `goal_length` tells how much of the last segment counts.
pub fn search(
    network: &TrackNetwork,
    first: impl IntoIterator<Item = TrackTravel>,
    is_goal: impl Fn(TrackTravel) -> bool,
    is_blocked: impl Fn(TrackTravel) -> bool,
    goal_length: impl Fn(TrackTravel) -> f32,
) -> Option<TrackPath> {
    let mut open = Open::default();
    for travel in first {
        if !is_blocked(travel) {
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
        let beyond = distance + network.length_of(travel);
        for next in network.continuations(travel) {
            if !is_blocked(next) {
                open.reach(next, beyond, Some(travel));
            }
        }
    }
    None
}

/// How far the search has come.
#[derive(Default)]
struct Open {
    queue: Queue,
    best: HashMap<TrackTravel, f32>,
    previous: HashMap<TrackTravel, TrackTravel>,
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
