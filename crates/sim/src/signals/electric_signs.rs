//! Works out which signs the catenary needs. They hang in it, above the middle of the track.

use super::Interlocking;
use crate::math::{Vec2, most};
use crate::tracks::overhead::OverheadLine;
use crate::tracks::{Catenary, TrackNetwork, TrackTravel};
use indexmap::IndexMap;
use std::collections::{BTreeMap, HashSet};
use std::f32::consts::PI;

/// Signs for drivers of electric locomotives (SŽ D1, article 396).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ElectricSignKind {
    PrepareToLower,
    Lower,
    Raise,
    StartOfDc,
    StartOfAc,
    /// No track beyond a switch has a wire.
    NoWire,
    NoWireStraight,
    NoWireLeft,
    NoWireRight,
}

/// A blue diamond for trains with this heading.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElectricSign {
    pub kind: ElectricSignKind,
    pub on_track: Vec2,
    pub heading: f32,
    /// Its place among the signs there, the highest first.
    pub slot: i32,
    pub slots: i32,
}

impl ElectricSignKind {
    pub const ALL: [Self; 9] = [
        Self::PrepareToLower,
        Self::Lower,
        Self::Raise,
        Self::StartOfDc,
        Self::StartOfAc,
        Self::NoWire,
        Self::NoWireStraight,
        Self::NoWireLeft,
        Self::NoWireRight,
    ];
}

// From a joint, where a mast often stands, and from any other arm that holds the wire.
const CLEAR: f32 = 1.0;
const SAME_PLACE: f32 = 0.5;

/// Metres from the announcement of a lowered pantograph to its sign, where 0 is unrestricted speed.
pub fn warning_distance(line_speed: i32) -> f32 {
    match line_speed {
        0 | 101.. => 800.0,
        61.. => 600.0,
        _ => 400.0,
    }
}

impl ElectricSign {
    /// The name of a sign and what it is for.
    pub fn describe(&self) -> &'static str {
        match self.kind {
            ElectricSignKind::PrepareToLower => {
                "Připravte se ke stažení sběrače: vpředu je neutrální úsek nebo konec troleje"
            }
            ElectricSignKind::Lower => "Stáhněte sběrač: začíná neutrální úsek, vlak ho projede setrvačností",
            ElectricSignKind::Raise => "Zdvihněte sběrač: odsud je v troleji zase napětí",
            ElectricSignKind::StartOfDc => "Začátek stejnosměrné trakční soustavy: 3 kV",
            ElectricSignKind::StartOfAc => "Začátek jednofázové trakční soustavy: 25 kV",
            ElectricSignKind::NoWire => "Všechny koleje bez trakčního vedení: elektrická lokomotiva dál nesmí",
            ElectricSignKind::NoWireLeft => {
                "Kolej ve směru doleva bez trakčního vedení: elektrická lokomotiva tam nesmí"
            }
            ElectricSignKind::NoWireRight => {
                "Kolej ve směru doprava bez trakčního vedení: elektrická lokomotiva tam nesmí"
            }
            ElectricSignKind::NoWireStraight => {
                "Kolej v přímém směru bez trakčního vedení: elektrická lokomotiva tam nesmí"
            }
        }
    }
}

struct Planner<'a> {
    control: &'a Interlocking,
    overheads: &'a BTreeMap<i32, OverheadLine>,
    signs: Vec<ElectricSign>,
}

pub fn plan(control: &Interlocking, overheads: &BTreeMap<i32, OverheadLine>) -> Vec<ElectricSign> {
    if overheads.is_empty() {
        return Vec::new();
    }
    let network = control.network();
    let mut planner = Planner { control, overheads, signs: Vec::new() };
    for node in network.nodes().keys() {
        let around = network.segments_at(*node);
        // Most joints lie between equal wires.
        if around.iter().all(|s| s.equipment.catenary == around[0].equipment.catenary) {
            continue;
        }
        // Trains that arrive on the same side have the same ways on.
        let mut arrivals: IndexMap<TrackTravel, (Vec<TrackTravel>, Vec<TrackTravel>)> = IndexMap::new();
        for segment in around {
            for forward in [true, false] {
                let travel = TrackTravel::new(segment.id, forward);
                if segment.node_at(forward) != *node {
                    continue;
                }
                let onward = network.continuations(travel);
                if let Some(first) = onward.first() {
                    arrivals.entry(*first).or_insert_with(|| (Vec::new(), onward.clone())).0.push(travel);
                }
            }
        }
        for (from, onward) in arrivals.values() {
            planner.plan_side(from, onward);
        }
    }
    arrange(planner.signs)
}

impl Planner<'_> {
    fn wire_of(&self, travel: TrackTravel) -> Catenary {
        self.control.network().segment(travel.segment_id).equipment.catenary
    }

    fn is_live(&self, travel: &TrackTravel) -> bool {
        self.wire_of(*travel).is_live()
    }

    /// The signs for trains that come from any of these segments and go on to any of the others.
    fn plan_side(&mut self, from: &[TrackTravel], onward: &[TrackTravel]) {
        let next = onward[0];
        if onward.iter().all(|t| self.is_live(t)) {
            if from.iter().any(|t| self.wire_of(*t) == Catenary::Neutral) {
                let is_dc = self.wire_of(next) == Catenary::Dc3kV;
                let start = if is_dc { ElectricSignKind::StartOfDc } else { ElectricSignKind::StartOfAc };
                self.add_at_end(ElectricSignKind::Raise, from[0], next);
                self.add_at_end(start, from[0], next);
            } else if from.iter().all(|t| self.wire_of(*t) == Catenary::None) {
                self.add_at_end(ElectricSignKind::Raise, from[0], next);
            }
            return;
        }
        let live: Vec<TrackTravel> = from.iter().copied().filter(|t| self.is_live(t)).collect();
        let Some(arrival) = live.first().copied() else {
            return;
        };
        if onward.len() == 1 {
            let is_neutral = self.wire_of(next) == Catenary::Neutral;
            let kind = if is_neutral { ElectricSignKind::Lower } else { ElectricSignKind::NoWireStraight };
            self.add_at_end(kind, arrival, next);
        } else if let Some(dark) = onward.iter().copied().find(|t| !self.is_live(t))
            && onward.iter().any(|t| self.is_live(t))
        {
            let other = onward.iter().copied().find(|t| *t != dark).expect("one of them is live");
            self.add_at_end(side_of(self.control.network(), dark, other), arrival, next);
            // The way on under the wire goes on, so nothing is announced.
            return;
        } else {
            self.add_at_end(ElectricSignKind::NoWire, arrival, next);
        }
        for arrival in live {
            self.announce(arrival, warning_distance(self.control.line_speed_on(arrival)));
        }
    }

    /// Metres are along the travel. An arm in the way moves the sign back.
    fn sign_on(&self, kind: ElectricSignKind, travel: TrackTravel, mut along: f32) -> Option<ElectricSign> {
        let line = self.overheads.get(&travel.segment_id)?;
        let curve = &line.segment.curve;
        let turned = |metres: f32| travel.along(curve.length, metres);
        let mut arms: Vec<f32> = line.hangs.iter().map(|h| turned(h.along)).collect();
        arms.sort_by(|a, b| b.total_cmp(a));
        for arm in arms {
            if (arm - along).abs() < CLEAR {
                along = arm - CLEAR;
            }
        }
        let ends = [turned(line.wire_from), turned(line.wire_to)];
        let (first, last) = (ends[0].min(ends[1]) + CLEAR, most(ends) - CLEAR);
        let at = turned(if first < last { along.clamp(first, last) } else { (first + last) / 2.0 });
        let heading = curve.heading_at(at) + if travel.forward { 0.0 } else { PI };
        Some(ElectricSign { kind, on_track: curve.point_at(at), heading, slot: 0, slots: 1 })
    }

    /// Right before a joint, or beyond it if the wire only starts there.
    fn add_at_end(&mut self, kind: ElectricSignKind, arrival: TrackTravel, departure: TrackTravel) {
        let end = self.control.network().length_of(arrival) - CLEAR;
        let sign = self.sign_on(kind, arrival, end).or_else(|| self.sign_on(kind, departure, CLEAR));
        self.signs.extend(sign);
    }

    /// Back from the end of a segment, along every track that leads there under a live wire.
    fn announce(&mut self, arrival: TrackTravel, metres: f32) {
        let network = self.control.network();
        let mut seen = HashSet::new();
        let mut open = vec![(arrival, metres)];
        while let Some((travel, left)) = open.pop() {
            if !self.is_live(&travel) || !seen.insert(travel) {
                continue;
            }
            let along = network.length_of(travel) - left;
            if along >= 0.0 {
                self.signs.extend(self.sign_on(ElectricSignKind::PrepareToLower, travel, along));
            } else {
                open.extend(
                    network.continuations(travel.reversed()).into_iter().map(|before| (before.reversed(), -along)),
                );
            }
        }
    }
}

/// Signs that share a place go above each other.
fn arrange(mut signs: Vec<ElectricSign>) -> Vec<ElectricSign> {
    signs.sort_by_key(|s| s.kind);
    let mut arranged: Vec<ElectricSign> = Vec::new();
    for sign in signs {
        let is_here = |s: &ElectricSign| {
            s.on_track.distance(sign.on_track) < SAME_PLACE && (s.heading - sign.heading).cos() > 0.0
        };
        if arranged.iter().any(|s| is_here(s) && s.kind == sign.kind) {
            continue;
        }
        let count = arranged.iter().filter(|s| is_here(s)).count() as i32;
        for other in arranged.iter_mut().filter(|s| is_here(s)) {
            other.slots = count + 1;
        }
        arranged.push(ElectricSign { slot: count, slots: count + 1, ..sign });
    }
    arranged
}

/// Which way a leg of a switch goes, beside the other one.
fn side_of(network: &TrackNetwork, leg: TrackTravel, other: TrackTravel) -> ElectricSignKind {
    let turn_of = |t: TrackTravel| network.curve(t.segment_id).curvature * if t.forward { 1.0 } else { -1.0 };
    let (turn, other_turn) = (turn_of(leg), turn_of(other));
    if turn.abs() < other_turn.abs() - 1e-5 {
        ElectricSignKind::NoWireStraight
    } else if turn > other_turn {
        ElectricSignKind::NoWireRight
    } else {
        ElectricSignKind::NoWireLeft
    }
}
