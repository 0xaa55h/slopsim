//! Helps new track line up with existing track.

use super::path_finder;
use super::{TrackAnchor, TrackCurve, TrackNetwork, TrackPosition};
use crate::math::{Vec2, direction, right_of, wrap};
use std::f32::consts::{FRAC_PI_4, PI};

/// A line beside existing track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackGuide {
    pub reference: TrackPosition,
    /// Metres to the right of the reference segment, seen from its start.
    pub offset: f32,
}

const ON_LINE: f32 = 0.1;
// Ends are what the player most often aims for.
const NODE_ADVANTAGE: f32 = 1.0;
const PLATFORM_ADVANTAGE: f32 = 0.5;
const DIRECTION_RANGE: f32 = 300.0;
const DIRECTION_SNAP: f32 = 2.5 * PI / 180.0;

/// The nearest of a joint, a track, or a place beside a track at the given spacing.
pub fn snap(network: &TrackNetwork, point: Vec2, range: f32, spacing: f32) -> TrackAnchor {
    let mut best = TrackAnchor::free(point);
    let mut best_distance = range;

    for node in network.nodes().values() {
        let distance = node.position.distance(point);
        if distance > range || distance - NODE_ADVANTAGE >= best_distance {
            continue;
        }
        best_distance = distance - NODE_ADVANTAGE;
        best = network.anchor_at_node(node);
    }
    for segment in network.segments().values() {
        let curve = &segment.curve;
        if !curve.may_be_within(point, spacing + range) {
            continue;
        }
        let along = curve.closest_distance(point);
        let foot = curve.point_at(along);
        let distance = foot.distance(point);
        if distance < best_distance {
            best_distance = distance;
            best = network.anchor_at(foot, 0.01);
        }

        let heading = curve.heading_at(along);
        let right = right_of(heading);
        let offset = if (point - foot).dot(right) >= 0.0 { spacing } else { -spacing };
        let beside = foot + right * offset;
        let distance = beside.distance(point);
        // Where a track already lies beside, that one is found on its own.
        if distance >= best_distance || network.find(beside, 1.0).is_some() {
            continue;
        }
        best_distance = distance;
        let reference = TrackPosition::new(segment.id, along);
        best = TrackAnchor::beside(beside, heading, TrackGuide { reference, offset });
    }
    // Along the back of a platform, so that trains stop at both of its edges.
    for platform in network.platforms().values() {
        if platform.widths().is_some() {
            continue;
        }
        let Some(at) = platform.locate(point, platform.edge() + range) else {
            continue;
        };
        if at.along < 0.0 || at.along > platform.length() {
            continue;
        }
        let across = platform.width + platform.edge();
        let beside = platform.point_at(at.along, across);
        let distance = beside.distance(point);
        if distance - PLATFORM_ADVANTAGE >= best_distance || network.find(beside, 1.0).is_some() {
            continue;
        }
        let Some(reference) = network.find(platform.point_at(at.along, -platform.edge()), ON_LINE) else {
            continue;
        };
        best_distance = distance - PLATFORM_ADVANTAGE;
        let heading = network.heading_at(reference);
        let offset = (beside - network.point_at(reference)).dot(right_of(heading));
        best = TrackAnchor::beside(beside, heading, TrackGuide { reference, offset });
    }
    best
}

/// Track from one anchor to the other that keeps its distance from the guiding track all the
/// way. None if they are not on one line beside connected track.
pub fn follow(network: &TrackNetwork, start: &TrackAnchor, end: &TrackAnchor) -> Option<Vec<TrackCurve>> {
    if let Some(guide) = &end.guide {
        return follow_to(network, start.position, guide);
    }
    let backwards = follow_to(network, end.position, start.guide.as_ref()?)?;
    Some(backwards.iter().rev().map(TrackCurve::reversed).collect())
}

/// Turns a free straight parallel or square to track nearby, if it nearly is.
pub fn align_end(network: &TrackNetwork, start: Vec2, end: Vec2) -> Vec2 {
    let wanted = (end - start).to_angle();
    let mut best = None;
    let mut best_turn = DIRECTION_SNAP;
    for point in [start, end] {
        let Some(near) = network.find(point, DIRECTION_RANGE) else {
            continue;
        };
        let turn = wrap(wanted - network.heading_at(near), -FRAC_PI_4, FRAC_PI_4);
        if turn.abs() >= best_turn {
            continue;
        }
        best_turn = turn.abs();
        best = Some(wanted - turn);
    }
    let Some(aligned) = best else {
        return end;
    };
    let along = direction(aligned);
    start + along * (end - start).dot(along)
}

fn follow_to(network: &TrackNetwork, from: Vec2, to: &TrackGuide) -> Option<Vec<TrackCurve>> {
    let mut best: Option<(super::TrackPath, f32, TrackPosition)> = None;
    let reach = to.offset.abs() + ON_LINE;
    for segment in network.segments().values() {
        let curve = &segment.curve;
        if !curve.may_be_within(from, reach) {
            continue;
        }
        let foot = TrackPosition::new(segment.id, curve.closest_distance(from));
        let away = from - curve.point_at(foot.distance);
        let side = away.dot(right_of(curve.heading_at(foot.distance)));
        if (side.abs() - to.offset.abs()).abs() > ON_LINE || away.length() > reach {
            continue;
        }

        for forward in [true, false] {
            let Some(path) = path_finder::between(network, foot, forward, to.reference) else {
                continue;
            };
            // Offsets are seen from the segments; compare them as seen when travelling.
            let offset = if forward { side } else { -side };
            let last = path.travels.last().expect("a path has at least one segment");
            let at_end = if last.forward { to.offset } else { -to.offset };
            if (offset - at_end).abs() > ON_LINE
                || best.as_ref().is_some_and(|(shortest, ..)| path.length >= shortest.length)
            {
                continue;
            }
            best = Some((path, at_end, foot));
        }
    }
    let (path, offset, foot) = best?;

    let mut curves = Vec::new();
    for (i, travel) in path.travels.iter().enumerate() {
        let whole = network.curve(travel.segment_id);
        let way = if travel.forward { *whole } else { whole.reversed() };
        let first = if i == 0 { travel.along(whole.length, foot.distance) } else { 0.0 };
        let last =
            if i == path.travels.len() - 1 { travel.along(whole.length, to.reference.distance) } else { way.length };
        if last - first < 0.01 {
            continue;
        }
        curves.push(way.slice(first, last).offset(offset)?);
    }
    (!curves.is_empty()).then_some(curves)
}
