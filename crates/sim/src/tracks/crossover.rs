//! Joins two parallel tracks with a pair of switches and an S-curve between them.

use super::planner::{self, CLEARANCE};
use super::{Catenary, TrackAnchor, TrackCurve, TrackEquipment, TrackJob, TrackNetwork, TrackPosition, TrackTravel};
use crate::math::{Vec2, direction, right_of};
use crate::signals::SignalAspect;
use std::collections::HashSet;
use std::f32::consts::PI;

/// A connection between two parallel tracks. Without a job there is nothing to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Crossover {
    pub job: Option<TrackJob>,
    pub equipment: TrackEquipment,
    pub problem: Option<String>,
}

impl Crossover {
    pub fn is_valid(&self) -> bool {
        self.problem.is_none()
    }

    pub fn length(&self) -> f32 {
        self.job.as_ref().map_or(0.0, |job| planner::length_of(&job.curves))
    }

    /// What signals show for a route over it, in km/h.
    pub fn speed(&self) -> i32 {
        self.job.as_ref().map_or(0, |job| SignalAspect::speed_for_radius(planner::min_radius_of(&job.curves)))
    }

    fn refused(problem: &str) -> Self {
        Self { job: None, equipment: TrackEquipment::default(), problem: Some(problem.into()) }
    }
}

/// Speeds to choose from, each with a radius that allows it with a little to spare.
pub const CHOICES: [(i32, f32); 3] = [(40, 195.0), (60, 440.0), (80, 780.0)];

const PICK_RANGE: f32 = 8.0;
const MAX_SPACING: f32 = 15.0;
const JOINT_SNAP: f32 = 0.5;
const MAX_ANGLE: f32 = 0.5 * PI / 180.0;

/// Plans a crossover centred on a point beside or between two parallel tracks.
/// `flipped` picks the other diagonal.
pub fn plan(network: &TrackNetwork, point: Vec2, radius: f32, flipped: bool) -> Crossover {
    let tracks = network.find(point, PICK_RANGE).and_then(|near| Some((near, neighbour(network, near, point)?)));
    let Some((mut first, mut second)) = tracks else {
        return Crossover::refused("Ukaž mezi dvě rovnoběžné koleje");
    };

    // The same diagonal whichever of the two tracks the mouse is nearer to.
    let heading = eastward(network.heading_at(first));
    let gap = (network.point_at(second) - network.point_at(first)).dot(right_of(heading));
    if (gap < 0.0) != flipped {
        (first, second) = (second, first);
    }

    // Beside a bend the crossover curves relative to it, so it has less curvature to spare.
    let bend = network.curve(first.segment_id).curvature.abs().max(network.curve(second.segment_id).curvature.abs());
    let spare = 1.0 / radius - bend;
    if spare <= 0.0 {
        return Crossover::refused("Koleje jsou tu na tuhle rychlost moc v oblouku");
    }
    let relative_radius = 1.0 / spare;
    let reach = relative_radius * (1.0 - (gap.abs() / (2.0 * relative_radius)).min(1.0)).acos().sin();

    let first_forward = (network.heading_at(first) - heading).cos() > 0.0;
    let second_forward = (network.heading_at(second) - heading).cos() > 0.0;
    let mut passed = HashSet::new();
    let walks = [(first, !first_forward), (first, first_forward), (second, !second_forward), (second, second_forward)]
        .map(|(from, forward)| walk(network, from, forward, reach, &mut passed));
    let (from, to) = match walks {
        [Ok(from), Ok(_), Ok(_), Ok(to)] => (from, to),
        walks => return Crossover::refused(walks.into_iter().find_map(Result::err).expect("one of them failed")),
    };

    let (Some(start), Some(end)) = (anchor_for(network, from, heading), anchor_for(network, to, heading + PI)) else {
        return Crossover::refused("Tady už je výhybka nebo návěstidlo");
    };
    let Some(curves) = planner::two_arcs(start.position, start.headings[0], end.position, end.headings[0] + PI) else {
        return Crossover::refused("Takový oblouk nejde položit");
    };
    let problem = planner::find_problem(network, &start, &end, &curves)
        .or_else(|| fouls_others(network, &curves, &passed).then(|| "Příliš blízko jiné koleje".into()));
    Crossover {
        job: Some(TrackJob { start, end, curves }),
        equipment: shared_equipment(network, first, second),
        problem,
    }
}

/// The nearest parallel track, preferably on the side the point lies.
fn neighbour(network: &TrackNetwork, near: TrackPosition, point: Vec2) -> Option<TrackPosition> {
    let foot = network.point_at(near);
    let heading = network.heading_at(near);
    let right = right_of(heading);
    let wanted = (point - foot).dot(right);

    let mut candidates = Vec::new();
    for segment in network.segments().values() {
        if segment.id == near.segment_id || !segment.curve.may_be_within(foot, MAX_SPACING) {
            continue;
        }
        let position = TrackPosition::new(segment.id, segment.curve.closest_distance(foot));
        let offset = network.point_at(position) - foot;
        let side = offset.dot(right);
        let is_parallel = (network.heading_at(position) - heading).sin().abs() < MAX_ANGLE.sin();
        let is_abreast = offset.dot(direction(heading)).abs() < 0.2;
        if is_parallel && is_abreast && (CLEARANCE..=MAX_SPACING).contains(&side.abs()) {
            candidates.push((position, side));
        }
    }
    candidates
        .into_iter()
        .min_by(|(_, a), (_, b)| (a * wanted < 0.0).cmp(&(b * wanted < 0.0)).then(a.abs().total_cmp(&b.abs())))
        .map(|(position, _)| position)
}

/// Follows a track for some metres. Track that ends or has a switch before that is a problem.
fn walk(
    network: &TrackNetwork,
    from: TrackPosition,
    forward: bool,
    mut metres: f32,
    passed: &mut HashSet<i32>,
) -> Result<TrackPosition, &'static str> {
    let mut travel = TrackTravel::new(from.segment_id, forward);
    let mut at = from.distance;
    loop {
        passed.insert(travel.segment_id);
        let length = network.length_of(travel);
        let left = if travel.forward { length - at } else { at };
        if metres <= left {
            return Ok(TrackPosition::new(travel.segment_id, if travel.forward { at + metres } else { at - metres }));
        }
        // Ending exactly at a joint may miss it by a rounding error.
        if metres - left < JOINT_SNAP {
            return Ok(TrackPosition::new(travel.segment_id, if travel.forward { length } else { 0.0 }));
        }

        let next = network.continuations(travel);
        let only = match next[..] {
            [] => return Err("Koleje jsou tu na spojku moc krátké"),
            [only] if network.continuations(only.reversed()).len() == 1 => only,
            _ => return Err("V cestě je jiná výhybka"),
        };
        metres -= left;
        travel = only;
        at = if travel.forward { 0.0 } else { network.length_of(travel) };
    }
}

/// Where a switch leaves the track with roughly this heading, or none if none can.
fn anchor_for(network: &TrackNetwork, position: TrackPosition, heading: f32) -> Option<TrackAnchor> {
    let anchor = network.anchor_at(network.point_at(position), JOINT_SNAP);
    let possible = anchor.headings.iter().copied().find(|h| (h - heading).cos() > 0.0)?;
    Some(TrackAnchor { headings: vec![possible], ..anchor })
}

/// The usual check is lenient near switches, so look at the middle part on its own.
fn fouls_others(network: &TrackNetwork, curves: &[TrackCurve], joined: &HashSet<i32>) -> bool {
    let (first, last) = (&curves[0], &curves[curves.len() - 1]);
    let middle =
        [(first, 0.5), (first, 0.75), (first, 1.0), (last, 0.25), (last, 0.5)].map(|(c, t)| c.point_at(c.length * t));
    network.segments().values().any(|s| {
        !joined.contains(&s.id)
            && middle.iter().any(|p| s.curve.may_be_within(*p, CLEARANCE) && s.curve.distance_to(*p) < CLEARANCE)
    })
}

/// Looks like the first track, but has only the wiring that both have, so it never joins two voltages.
fn shared_equipment(network: &TrackNetwork, first: TrackPosition, second: TrackPosition) -> TrackEquipment {
    let a = network.segment(first.segment_id).equipment;
    let b = network.segment(second.segment_id).equipment;
    TrackEquipment {
        catenary: if a.catenary == b.catenary { a.catenary } else { Catenary::None },
        etcs: a.etcs && b.etcs,
        ..a
    }
}

fn eastward(heading: f32) -> f32 {
    let ahead = direction(heading);
    let is_back = if ahead.x.abs() > 0.01 { ahead.x < 0.0 } else { ahead.y < 0.0 };
    if is_back { heading + PI } else { heading }
}
