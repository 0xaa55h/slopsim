//! Keeps 3 kV and 25 kV apart. Wires of both must never meet at a joint; there has to be a neutral
//! section between them, which has no switch, platform or main signal in it.

use super::{
    Catenary, RefitPart, TrackAnchor, TrackCurve, TrackEquipment, TrackJob, TrackNetwork, TrackPosition, TrackTravel,
    planner,
};
use crate::math::{right_of, sum};
use indexmap::{IndexMap, IndexSet};

/// Track to refit, or why it cannot be done.
#[derive(Clone, Debug, PartialEq)]
pub struct RefitPlan {
    pub parts: Vec<RefitPart>,
    pub problem: Option<String>,
}

impl RefitPlan {
    pub fn is_valid(&self) -> bool {
        self.problem.is_none()
    }

    pub fn length(&self) -> f32 {
        sum(self.parts.iter().map(|p| p.to - p.from))
    }

    fn refused(problem: String) -> Self {
        Self { parts: Vec::new(), problem: Some(problem) }
    }
}

/// Longer than any locomotive, so that none bridges it.
pub const LEAST_NEUTRAL: f32 = 60.0;
pub const USUAL_NEUTRAL: f32 = 100.0;
/// Metres trains get to gain speed before they have to coast.
pub const RUN_UP: f32 = 60.0;

const STEP: f32 = 2.0;
// No shorter piece of track is left over beside a neutral section.
const LEAST_REST: f32 = 3.0;
// Beside the track, on any platform there.
const BESIDE_TRACK: f32 = 2.3;

const CLASH: &str = "3 kV a 25 kV se nesmí dotýkat, patří mezi ně neutrální úsek";

/// Works out what refitting changes. A new voltage spreads along the wire up to the next neutral
/// section, and a neutral section takes a short piece around the place.
pub fn plan(network: &TrackNetwork, at: TrackPosition, wanted: TrackEquipment) -> RefitPlan {
    let is_neutral = is_neutral(network, at.segment_id);
    if wanted.catenary == Catenary::Neutral && !is_neutral {
        return plan_neutral(network, at);
    }

    let stretch = network.stretch_at(at.segment_id);
    // Beyond a neutral section, or beside one, the wire stays as it is.
    let mut zone = IndexSet::from([at.segment_id]);
    let mut done = 0;
    while done < zone.len() {
        for next in neighbours_of(network, zone[done]) {
            if stretch.contains(&next) && self::is_neutral(network, next) == is_neutral {
                zone.insert(next);
            }
        }
        done += 1;
    }
    let mut parts: IndexMap<i32, TrackEquipment> = stretch
        .iter()
        .map(|id| {
            let catenary = if zone.contains(id) { wanted.catenary } else { network.segment(*id).equipment.catenary };
            (*id, TrackEquipment { catenary, ..wanted })
        })
        .collect();

    let mut problem = None;
    if wanted.catenary.is_live() {
        let other = other_voltage(wanted.catenary);
        let is_change = zone.iter().any(|id| network.segment(*id).equipment.catenary == other);
        let mut open: Vec<i32> = zone.into_iter().collect();
        let mut done = 0;
        while done < open.len() {
            for next in neighbours_of(network, open[done]) {
                let equipment = parts.get(&next).copied().unwrap_or(network.segment(next).equipment);
                if equipment.catenary != other {
                    continue;
                }
                if !is_change {
                    problem = Some(CLASH.into());
                }
                parts.insert(next, TrackEquipment { catenary: wanted.catenary, ..equipment });
                open.push(next);
            }
            done += 1;
        }
    }
    let parts = parts
        .into_iter()
        .map(|(id, equipment)| RefitPart { segment_id: id, from: 0.0, to: network.curve(id).length, equipment })
        .collect();
    RefitPlan { parts, problem }
}

/// Why new track with this wire cannot be joined to what is there, or none if it can.
pub fn find_problem(network: &TrackNetwork, jobs: &[TrackJob], wire: Catenary) -> Option<String> {
    for job in jobs {
        let mut wires = Vec::new();
        for anchor in [&job.start, &job.end] {
            if is_inside_neutral(network, anchor) {
                return Some("V neutrálním úseku nesmí být výhybka".into());
            }
            match (anchor.segment_id, anchor.node_id) {
                (Some(id), _) => wires.push(network.segment(id).equipment.catenary),
                (None, Some(node)) => wires.extend(network.segments_at(node).iter().map(|s| s.equipment.catenary)),
                _ => {}
            }
        }
        if wire.is_live() && wires.contains(&other_voltage(wire)) {
            return Some(CLASH.into());
        }
        let length = planner::length_of(&job.curves);
        if wire == Catenary::Neutral && !wires.contains(&Catenary::Neutral) && length > 0.0 && length < LEAST_NEUTRAL {
            return Some(format!("Neutrální úsek musí mít aspoň {LEAST_NEUTRAL:.0} m"));
        }
    }
    None
}

/// Whether a place is in a neutral section, not just at its end.
pub fn is_inside_neutral(network: &TrackNetwork, anchor: &TrackAnchor) -> bool {
    match (anchor.segment_id, anchor.node_id) {
        (Some(id), _) => is_neutral(network, id),
        (None, Some(node)) => {
            let around = network.segments_at(node);
            around.len() > 1 && around.iter().all(|s| s.equipment.catenary == Catenary::Neutral)
        }
        _ => false,
    }
}

fn plan_neutral(network: &TrackNetwork, at: TrackPosition) -> RefitPlan {
    if !network.segment(at.segment_id).equipment.catenary.is_live() {
        return RefitPlan::refused("Neutrální úsek patří do troleje, tady žádná není".into());
    }
    let (ahead, behind) = (room_from(network, at, true), room_from(network, at, false));
    if ahead + behind < LEAST_NEUTRAL {
        return RefitPlan::refused(format!(
            "Neutrální úsek se sem nevejde: {LEAST_NEUTRAL:.0} m bez výhybky a nástupiště, od návěstidel ještě {RUN_UP:.0} m na rozjezd"
        ));
    }
    // In the middle if there is room, otherwise moved a little.
    let length = USUAL_NEUTRAL.min(ahead + behind);
    let forward = (length / 2.0).max(length - behind).min(ahead);

    let mut parts: IndexMap<i32, (f32, f32)> = IndexMap::new();
    for (is_forward, metres) in [(true, forward), (false, length - forward)] {
        let mut left = metres;
        let mut travel = TrackTravel::new(at.segment_id, is_forward);
        let mut from = at.distance;
        loop {
            let whole = network.length_of(travel);
            let mut end = if travel.forward { whole.min(from + left) } else { (from - left).max(0.0) };
            left -= (end - from).abs();
            if whole - end < LEAST_REST && travel.forward {
                end = whole;
            }
            if end < LEAST_REST && !travel.forward {
                end = 0.0;
            }
            let (low, high) = (from.min(end), from.max(end));
            let part = parts.entry(travel.segment_id).or_insert((low, high));
            *part = (part.0.min(low), part.1.max(high));
            if left < LEAST_REST {
                break;
            }
            let Some(next) = network.only_continuation(travel) else {
                break;
            };
            travel = next;
            from = if travel.forward { 0.0 } else { network.length_of(travel) };
        }
    }
    let parts = parts
        .into_iter()
        .filter(|(_, (from, to))| to > from)
        .map(|(id, (from, to))| {
            let equipment = TrackEquipment { catenary: Catenary::Neutral, ..network.segment(id).equipment };
            RefitPart { segment_id: id, from, to, equipment }
        })
        .collect();
    RefitPlan { parts, problem: None }
}

/// Metres a neutral section may reach in one direction, no more than it needs. Negative if the place itself is too near a signal.
fn room_from(network: &TrackNetwork, at: TrackPosition, forward: bool) -> f32 {
    let mut room = 0.0;
    let mut travel = TrackTravel::new(at.segment_id, forward);
    let mut along = travel.along(network.length_of(travel), at.distance);
    loop {
        let curve = network.curve(travel.segment_id);
        while along < curve.length {
            if has_platform_beside(network, curve, travel.along(curve.length, along)) {
                return f32::max(0.0, room - STEP);
            }
            if room >= USUAL_NEUTRAL + RUN_UP {
                return USUAL_NEUTRAL;
            }
            room += STEP.min(curve.length - along);
            along += STEP;
        }
        // Signals for both directions: trains also wait at the one that is passed the other way.
        let node = network.node_at_end(travel).id;
        if network.signals_at(node).iter().any(|s| s.is_main()) {
            return if room < RUN_UP { f32::NEG_INFINITY } else { USUAL_NEUTRAL.min(room - RUN_UP) };
        }
        let next = network.only_continuation(travel).filter(|next| {
            network.segments_at(node).len() == 2 && network.segment(next.segment_id).equipment.catenary.is_live()
        });
        let Some(next) = next else {
            return USUAL_NEUTRAL.min(room);
        };
        travel = next;
        along = 0.0;
    }
}

fn has_platform_beside(network: &TrackNetwork, curve: &TrackCurve, along: f32) -> bool {
    if network.platforms().is_empty() {
        return false;
    }
    let point = curve.point_at(along);
    let right = right_of(curve.heading_at(along)) * BESIDE_TRACK;
    network
        .platforms()
        .values()
        .any(|p| p.locate(point + right, 0.0).is_some() || p.locate(point - right, 0.0).is_some())
}

fn is_neutral(network: &TrackNetwork, segment_id: i32) -> bool {
    network.segment(segment_id).equipment.catenary == Catenary::Neutral
}

fn other_voltage(live: Catenary) -> Catenary {
    if live == Catenary::Dc3kV { Catenary::Ac25kV } else { Catenary::Dc3kV }
}

fn neighbours_of(network: &TrackNetwork, segment_id: i32) -> impl Iterator<Item = i32> + '_ {
    let segment = network.segment(segment_id);
    let around = network.segments_at(segment.start_node).iter().chain(network.segments_at(segment.end_node));
    around.map(|s| s.id).filter(move |id| *id != segment_id)
}
