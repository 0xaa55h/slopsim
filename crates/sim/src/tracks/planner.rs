//! Finds a smooth track between two anchors and checks that it fits.

use super::{TrackAnchor, TrackCurve, TrackJob, TrackNetwork, guides};
use crate::math::{Vec2, ceil_to_int, direction, least, max_by_key, min_by_key, right_of, sum};
use crate::tile_grid::TileGrid;
use std::f32::consts::PI;

pub const MIN_RADIUS: f32 = 190.0;
pub const MIN_LENGTH: f32 = 10.0;
/// Least distance between the centres of separate tracks.
pub const CLEARANCE: f32 = 3.5;
// A little less than where platforms have their edge.
const PLATFORM_CLEARANCE: f32 = 1.6;
const BUILDING_CLEARANCE: f32 = 3.0;

// Tracks sharing a joint start out on top of each other; let them part within this length.
const PARTING_LENGTH: f32 = 100.0;
const MIN_MIDDLE_GAP: f32 = 1.4;
const RADIUS_TOLERANCE: f32 = 0.01;
const STRAIGHT_SNAP: f32 = PI / 180.0;

/// Curves for a new track. It can be built only if there is no problem.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackPlan {
    pub curves: Vec<TrackCurve>,
    pub problem: Option<String>,
}

impl TrackPlan {
    pub fn is_valid(&self) -> bool {
        self.problem.is_none()
    }

    pub fn length(&self) -> f32 {
        length_of(&self.curves)
    }

    pub fn min_radius(&self) -> f32 {
        if self.curves.is_empty() { 0.0 } else { min_radius_of(&self.curves) }
    }

    fn impossible(start: &TrackAnchor, end: &TrackAnchor, problem: impl Into<String>) -> Self {
        let curves = if start.position.distance(end.position) < 0.1 {
            Vec::new()
        } else {
            vec![TrackCurve::straight(start.position, end.position)]
        };
        Self { curves, problem: Some(problem.into()) }
    }
}

/// Several parallel tracks laid together. The first is the one the player aims.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackBundle {
    pub jobs: Vec<TrackJob>,
    pub main: TrackPlan,
    pub problem: Option<String>,
}

impl TrackBundle {
    pub fn is_valid(&self) -> bool {
        self.problem.is_none()
    }
}

/// Plans a track with others beside it. They lie to the right of travel, or to the left if
/// the spacing is negative, and join tracks that already end there.
pub fn plan_bundle(
    network: &TrackNetwork,
    start: &TrackAnchor,
    end: &TrackAnchor,
    count: i32,
    spacing: f32,
    align: bool,
) -> TrackBundle {
    let main = plan(network, start, end, align);
    let mut jobs = vec![TrackJob { start: start.clone(), end: end.clone(), curves: main.curves.clone() }];
    let mut problem = main.problem.clone();
    for i in 1..count {
        if main.curves.is_empty() {
            break;
        }
        let beside: Option<Vec<TrackCurve>> = main.curves.iter().map(|c| c.offset(i as f32 * spacing)).collect();
        let Some(curves) = beside else {
            problem.get_or_insert_with(|| "Vnitřní kolej by měla příliš ostrý oblouk".into());
            break;
        };
        let last = curves[curves.len() - 1];
        let from = join_at(network, curves[0].start, curves[0].heading);
        let to = join_at(network, last.end(), last.end_heading() + PI);
        problem = problem.or_else(|| find_problem(network, &from, &to, &curves));
        jobs.push(TrackJob { start: from, end: to, curves });
    }
    TrackBundle { jobs, main, problem }
}

/// A joint at exactly this place that a track leaving with this heading can continue, or free ground.
fn join_at(network: &TrackNetwork, position: Vec2, heading: f32) -> TrackAnchor {
    let anchor = network.anchor_at(position, 0.1);
    if anchor.node_id.is_some() && anchor.headings.iter().any(|h| (h - heading).cos() > 0.9999) {
        anchor
    } else {
        TrackAnchor::free(position)
    }
}

/// Without `align`, a free straight keeps exactly the direction the player gave it.
pub fn plan(network: &TrackNetwork, start: &TrackAnchor, end: &TrackAnchor, align: bool) -> TrackPlan {
    if [start, end].into_iter().any(|a| a.is_attached() && a.headings.is_empty()) {
        return TrackPlan::impossible(start, end, "Tady už je výhybka nebo návěstidlo");
    }
    if start.position.distance(end.position) < MIN_LENGTH {
        return TrackPlan::impossible(start, end, format!("Kratší než {MIN_LENGTH:.0} m"));
    }

    // Beside other track, keeping the distance beats any shorter way.
    if let Some(curves) = guides::follow(network, start, end) {
        let problem = find_problem(network, start, end, &curves);
        return TrackPlan { curves, problem };
    }

    let aligned;
    let mut end = end;
    if align && start.headings.is_empty() && end.headings.is_empty() {
        aligned = TrackAnchor::free(guides::align_end(network, start.position, end.position));
        end = &aligned;
    }
    let options = options_between(start, end);
    if options.is_empty() {
        return TrackPlan::impossible(start, end, "Takový oblouk nejde položit");
    }

    // The shortest that is gentle enough, or else the gentlest.
    let curves = min_by_key(options.iter().filter(|o| is_gentle(o)), |o| length_of(o))
        .or_else(|| max_by_key(&options, |o| min_radius_of(o)))
        .expect("there are options")
        .clone();
    let problem = find_problem(network, start, end, &curves);
    TrackPlan { curves, problem }
}

pub(crate) fn length_of(curves: &[TrackCurve]) -> f32 {
    sum(curves.iter().map(|c| c.length))
}

pub(crate) fn min_radius_of(curves: &[TrackCurve]) -> f32 {
    least(curves.iter().map(TrackCurve::radius))
}

fn is_gentle(curves: &[TrackCurve]) -> bool {
    curves.iter().all(|c| c.radius() >= MIN_RADIUS - RADIUS_TOLERANCE)
}

fn options_between(start: &TrackAnchor, end: &TrackAnchor) -> Vec<Vec<TrackCurve>> {
    match (&start.headings[..], &end.headings[..]) {
        ([], []) => vec![vec![TrackCurve::straight(start.position, end.position)]],
        (leaving, []) => leaving
            .iter()
            .filter_map(|heading| tangent_or_straight(start.position, *heading, end.position))
            .map(|curve| vec![curve])
            .collect(),
        ([], arriving) => arriving
            .iter()
            .filter_map(|heading| TrackCurve::tangent(end.position, *heading, start.position))
            .map(|curve| vec![curve.reversed()])
            .collect(),
        (leaving, back) => leaving
            .iter()
            .flat_map(|leaving| back.iter().map(move |back| (*leaving, back + PI)))
            .flat_map(|(leaving, arriving)| {
                [
                    arc_and_straight(start.position, leaving, end.position, arriving),
                    two_arcs(start.position, leaving, end.position, arriving),
                ]
            })
            .flatten()
            .collect(),
    }
}

/// Aiming almost straight ahead gives an exactly straight track.
fn tangent_or_straight(start: Vec2, heading: f32, end: Vec2) -> Option<TrackCurve> {
    let offset = end - start;
    let ahead = offset.dot(direction(heading));
    let side = offset.dot(right_of(heading));
    if ahead > 0.0 && side.atan2(ahead).abs() < STRAIGHT_SNAP {
        return Some(TrackCurve::new(start, heading, ahead, 0.0));
    }
    TrackCurve::tangent(start, heading, end)
}

/// One arc rounding the corner where the two directions meet, plus a straight for the rest.
fn arc_and_straight(start: Vec2, leaving: f32, end: Vec2, arriving: f32) -> Option<Vec<TrackCurve>> {
    let (from, to) = (direction(leaving), direction(arriving));
    let cross = from.perp_dot(to);
    if cross.abs() < 1e-4 {
        return None;
    }
    let before_corner = (end - start).perp_dot(to) / cross;
    let after_corner = (end - (start + from * before_corner)).dot(to);
    if before_corner <= 0.0 || after_corner <= 0.0 {
        return None;
    }

    let mut curves = Vec::new();
    let straight = before_corner - after_corner;
    let mut arc_start = start;
    if straight > 0.05 {
        arc_start = start + from * straight;
        curves.push(TrackCurve::new(start, leaving, straight, 0.0));
    }
    let arc_end = if straight < -0.05 { end + to * straight } else { end };
    curves.push(TrackCurve::tangent(arc_start, leaving, arc_end)?);
    if straight < -0.05 {
        curves.push(TrackCurve::new(arc_end, arriving, -straight, 0.0));
    }
    Some(curves)
}

/// Two arcs meeting smoothly, for S-bends and parallel shifts.
pub(crate) fn two_arcs(start: Vec2, leaving: f32, end: Vec2, arriving: f32) -> Option<Vec<TrackCurve>> {
    let (from, to) = (direction(leaving), direction(arriving));
    let offset = end - start;
    let along = offset.dot(from + to);
    let turn = 2.0 * (1.0 - from.dot(to));
    let reach = if turn < 1e-5 {
        if along <= 0.0 {
            return None;
        }
        offset.length_squared() / (2.0 * along)
    } else {
        (-along + (along * along + turn * offset.length_squared()).sqrt()) / turn
    };

    let middle = (start + end + (from - to) * reach) / 2.0;
    let first = TrackCurve::tangent(start, leaving, middle)?;
    let second = TrackCurve::tangent(middle, first.end_heading(), end)?;
    // Both straight: a single piece is cleaner.
    if first.is_straight() && second.is_straight() {
        return Some(vec![TrackCurve::new(start, leaving, first.length + second.length, 0.0)]);
    }
    Some(vec![first, second])
}

pub(crate) fn find_problem(
    network: &TrackNetwork,
    start: &TrackAnchor,
    end: &TrackAnchor,
    curves: &[TrackCurve],
) -> Option<String> {
    if !is_gentle(curves) {
        return Some(format!("Příliš ostrý oblouk: {:.0} m, nejméně {MIN_RADIUS:.0} m", min_radius_of(curves)));
    }
    find_obstacle(network, start, end, curves).map(str::to_owned)
}

fn find_obstacle(
    network: &TrackNetwork,
    start: &TrackAnchor,
    end: &TrackAnchor,
    curves: &[TrackCurve],
) -> Option<&'static str> {
    let total = length_of(curves);
    let samples = sample(curves);
    let any = |is_hit: &dyn Fn(Vec2) -> bool| samples.iter().any(|(point, _)| is_hit(*point));
    if any(&|p| p.abs().max_element() > TileGrid::HALF_WORLD_SIZE) {
        return Some("Mimo mapu");
    }
    if network.obstacles().iter().any(|o| any(&|p| o.contains(p))) {
        return Some("Vede do kopce u tunelu");
    }
    if network.platforms().values().any(|o| any(&|p| o.locate(p, PLATFORM_CLEARANCE).is_some())) {
        return Some("Vede přes nástupiště");
    }
    if network.buildings().values().any(|b| any(&|p| b.contains(p, BUILDING_CLEARANCE))) {
        return Some("Vede přes budovu");
    }

    for segment in network.segments().values() {
        let curve = &segment.curve;
        let mut previous_side = 0.0;
        for &(point, distance) in &samples {
            if !curve.may_be_within(point, CLEARANCE) {
                previous_side = 0.0;
                continue;
            }
            let along = curve.closest_distance(point);
            let nearest = curve.point_at(along);
            let gap = nearest.distance(point);

            let is_parting = start.is_attached() && distance < PARTING_LENGTH;
            let is_joining = end.is_attached() && total - distance < PARTING_LENGTH;
            if gap < CLEARANCE && !is_parting && !is_joining {
                return Some("Příliš blízko jiné koleje");
            }

            let is_beside = along > 0.0 && along < curve.length;
            let side = if is_beside { (point - nearest).dot(right_of(curve.heading_at(along))) } else { 0.0 };
            if side.abs() > 0.02 {
                if previous_side * side < 0.0 && f32::abs(previous_side) < 1.5 && gap < 1.5 {
                    return Some("Kříží jinou kolej");
                }
                previous_side = side;
            }
        }
    }

    if !end.is_attached() && network.find(samples[samples.len() - 1].0, CLEARANCE).is_some() {
        return Some("Musí končit dál od jiných kolejí");
    }
    if !start.is_attached() && network.find(samples[0].0, CLEARANCE).is_some() {
        return Some("Musí začínat dál od jiných kolejí");
    }
    // Catches laying along an existing track between two of its points.
    if network.find(samples[samples.len() / 2].0, MIN_MIDDLE_GAP).is_some() {
        return Some("Vede po jiné koleji");
    }
    None
}

/// Points at most a metre apart, and how far along they lie.
fn sample(curves: &[TrackCurve]) -> Vec<(Vec2, f32)> {
    let mut points = Vec::new();
    let mut before = 0.0;
    for curve in curves {
        let steps = ceil_to_int(curve.length).max(1);
        for i in 0..steps {
            let along = curve.length * i as f32 / steps as f32;
            points.push((curve.point_at(along), before + along));
        }
        before += curve.length;
    }
    points.push((curves[curves.len() - 1].end(), before));
    points
}
