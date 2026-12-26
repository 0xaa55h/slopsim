//! Finds the shape of a platform along a track, from where the player began to where the mouse is.

use super::{Platform, StationStyle, named_station, station_near};
use crate::math::{Vec2, ceil_to_int, least, min_by_key, most, right_of, sum};
use crate::tile_grid::TileGrid;
use crate::tracks::{Catenary, TrackCurve, TrackNetwork, TrackPosition, TrackTravel};
use std::collections::HashSet;

/// A platform to build, if there is no problem. What there is of it can be shown in any case.
#[derive(Clone, Debug, PartialEq)]
pub struct PlatformPlan {
    pub platform: Option<Platform>,
    pub problem: Option<String>,
    /// It lies between two tracks, with an edge along both.
    pub is_island: bool,
}

impl PlatformPlan {
    pub fn is_valid(&self) -> bool {
        self.problem.is_none()
    }

    fn refused(problem: String) -> Self {
        Self { platform: None, problem: Some(problem), is_island: false }
    }
}

/// What the player wants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlatformWish {
    pub style: StationStyle,
    pub has_roof: bool,
    /// For platforms beside one track; between two they fill the room.
    pub width: Option<f32>,
}

pub const MIN_LENGTH: f32 = 10.0;

const SAMPLE_STEP: f32 = 3.0;
// Tracks further apart than this do not share a platform.
const WIDEST_ISLAND: f32 = 14.0;
const EVEN_WITHIN: f32 = 0.3;
// Sine of the angle within which two tracks run side by side.
const PARALLEL_WITHIN: f32 = 0.03;
// Metres it may get wider for every metre along.
const MOST_TAPER: f32 = 0.2;

pub fn least_width(style: StationStyle) -> f32 {
    if style == StationStyle::Modern { 2.4 } else { 1.2 }
}

fn usual_width(style: StationStyle) -> f32 {
    if style == StationStyle::Modern { 4.0 } else { 3.0 }
}

/// `start` is a place on a track, and `toward` points from the track to the side where the platform is to be.
pub fn plan_platform(
    network: &TrackNetwork,
    start: Vec2,
    toward: Vec2,
    mouse: Vec2,
    wish: PlatformWish,
) -> PlatformPlan {
    let Some(position) = network.find(start, 0.5) else {
        return PlatformPlan::refused("Kolej tu už není".into());
    };
    let Way { path, segments } = follow(network, position, mouse);
    if path.is_empty() || sum(path.iter().map(|c| c.length)) < MIN_LENGTH {
        return PlatformPlan::refused(format!("Kratší než {MIN_LENGTH:.0} m"));
    }

    let side = if toward.dot(right_of(path[0].heading)) >= 0.0 { 1 } else { -1 };
    let (widths, is_island) = measure(network, &path, &segments, side, wish);
    let (width, needed) = (least(widths.iter().copied()), least_width(wish.style));
    let mut problem = (width < needed)
        .then(|| format!("Není tu místo: {:.1} m, nejméně {needed:.1} m", width.max(0.0)).replace('.', ","));
    let is_even = most(widths.iter().copied()) - width < EVEN_WITHIN || problem.is_some();
    // Trains would have no power there to set off again.
    let is_neutral = segments
        .iter()
        .map(|id| network.segment(*id))
        .any(|s| s.equipment.catenary == Catenary::Neutral && is_along(&path, &s.curve));

    let widths = if is_even { None } else { Some(widths) };
    let mut platform = Platform::new(path, side, width.max(0.5), widths, wish.style);
    platform.has_roof = wish.has_roof;
    if let Some(station) = station_near(network, &named_station::points_of(&platform)) {
        platform.station_id = station.id;
        platform.number = next_number(network, station.id);
    }
    if corners(&platform).any(|p| p.abs().max_element() > TileGrid::HALF_WORLD_SIZE) {
        problem = Some("Mimo mapu".into());
    }
    if is_neutral {
        problem = Some("Nástupiště nesmí být u neutrálního úseku".into());
    }
    PlatformPlan { platform: Some(platform), problem, is_island }
}

fn is_along(path: &[TrackCurve], track: &TrackCurve) -> bool {
    path.iter().flat_map(|c| (0..=10).map(|i| c.point_at(c.length * i as f32 / 10.0))).any(|point| {
        let along = track.closest_distance(point);
        along > 0.5 && along < track.length - 0.5 && track.point_at(along).distance(point) < 0.1
    })
}

fn next_number(network: &TrackNetwork, station: i32) -> i32 {
    let taken: HashSet<i32> =
        network.platforms().values().filter(|p| p.station_id == station).map(|p| p.number).collect();
    (1..).find(|n| !taken.contains(n)).expect("numbers do not run out")
}

/// Places all along both edges.
fn corners(platform: &Platform) -> impl Iterator<Item = Vec2> + '_ {
    (0..=10).flat_map(|i| {
        let along = platform.length() * i as f32 / 10.0;
        [platform.point_at(along, 0.0), platform.point_at(along, platform.width_at(along))]
    })
}

#[derive(Default)]
struct Way {
    path: Vec<TrackCurve>,
    segments: HashSet<i32>,
}

struct Step {
    travel: TrackTravel,
    before: Vec<TrackCurve>,
    segments: Vec<i32>,
    length: f32,
}

/// The way along the tracks that ends nearest to the mouse. The mouse may well be closer to
/// another track, so only what can be reached from the start counts. Of ways to the same place it is the shortest.
fn follow(network: &TrackNetwork, start: TrackPosition, mouse: Vec2) -> Way {
    let mut best = Way::default();
    let (mut nearest, mut shortest) = (f32::INFINITY, f32::INFINITY);
    let mut seen = HashSet::new();
    let mut open: Vec<Step> = [true, false]
        .into_iter()
        .map(|forward| Step {
            travel: TrackTravel::new(start.segment_id, forward),
            before: Vec::new(),
            segments: Vec::new(),
            length: 0.0,
        })
        .collect();
    while let Some(next) = min_by_key(0..open.len(), |i| open[*i].length) {
        let Step { travel, before, mut segments, length } = open.remove(next);
        if !seen.insert(travel) {
            continue;
        }
        let whole = network.curve(travel.segment_id);
        let from = if segments.is_empty() { travel.along(whole.length, start.distance) } else { 0.0 };
        let curve = if travel.forward { *whole } else { whole.reversed() };
        let along = curve.closest_distance(mouse).max(from);
        let distance = curve.point_at(along).distance(mouse);
        segments.push(travel.segment_id);
        let up_to = |end: f32| {
            let mut path = before.clone();
            if end - from > 0.01 {
                path.push(curve.slice(from, end));
            }
            path
        };
        let reached = length + along - from;
        if distance < nearest - 0.01 || (distance < nearest + 0.01 && reached < shortest) {
            (nearest, shortest) = (distance, reached);
            best = Way { path: up_to(along), segments: segments.iter().copied().collect() };
        }
        for next in network.continuations(travel) {
            open.push(Step {
                travel: next,
                before: up_to(curve.length),
                segments: segments.clone(),
                length: length + curve.length - from,
            });
        }
    }
    best
}

/// Its width at even steps, and whether it lies between two tracks. There it reaches both, also
/// where one of them comes nearer; where the other one leads away it stays as wide as it was.
fn measure(
    network: &TrackNetwork,
    path: &[TrackCurve],
    own: &HashSet<i32>,
    side: i32,
    wish: PlatformWish,
) -> (Vec<f32>, bool) {
    // Only its line along the track matters here.
    let line = Platform::new(path.to_vec(), side, 1.0, None, wish.style);
    let (edge, length) = (line.edge(), line.length());
    let steps = ceil_to_int(length / SAMPLE_STEP).max(1);
    // Where the middle of each other curve is, and how far from there it may be in the way. A long platform has many
    // samples and a large station many curves.
    let others: Vec<(&TrackCurve, Vec2, f32)> = network
        .segments()
        .values()
        .filter(|s| !own.contains(&s.id))
        .map(|s| (&s.curve, s.curve.point_at(s.curve.length / 2.0), s.curve.length / 2.0 + WIDEST_ISLAND + 2.0 * edge))
        .collect();
    let rooms: Vec<(f32, bool)> = (0..=steps)
        .map(|i| {
            let (curve, along) = line.curve_at(length * i as f32 / steps as f32);
            let heading = curve.heading_at(along);
            let centre = curve.point_at(along);
            let outward = right_of(heading) * side as f32;
            let (room, is_track) = room_beside(network, centre, outward, edge, &others);
            let is_parallel = is_track
                && network
                    .find(centre + outward * (2.0 * edge + room), edge)
                    .is_some_and(|beside| (network.heading_at(beside) - heading).sin().abs() < PARALLEL_WITHIN);
            (room, is_parallel)
        })
        .collect();
    // A single place may be parallel by chance, as in the middle of a bend.
    let parallel: Vec<f32> = rooms.iter().filter(|(_, is_parallel)| *is_parallel).map(|(room, _)| *room).collect();
    if (parallel.len() as f32) < rooms.len() as f32 / 4.0 {
        let widest = wish.width.unwrap_or(usual_width(wish.style));
        return (vec![least(rooms.iter().map(|(room, _)| room.min(widest))); 2], false);
    }
    let widest = most(parallel);
    let mut widths: Vec<f32> = rooms.iter().map(|(room, _)| room.min(widest)).collect();
    let taper = MOST_TAPER * length / steps as f32;
    for i in 1..widths.len() {
        widths[i] = widths[i].min(widths[i - 1] + taper);
    }
    for i in (0..widths.len() - 1).rev() {
        widths[i] = widths[i].min(widths[i + 1] + taper);
    }
    (widths, true)
}

/// Metres from the edge to whatever is in the way on that side, and whether that is a track.
fn room_beside(
    network: &TrackNetwork,
    centre: Vec2,
    outward: Vec2,
    edge: f32,
    others: &[(&TrackCurve, Vec2, f32)],
) -> (f32, bool) {
    const STEP: f32 = 0.25;
    let near: Vec<&TrackCurve> = others
        .iter()
        .filter(|(_, middle, within)| centre.distance_squared(*middle) <= within * within)
        .map(|(curve, ..)| *curve)
        .filter(|curve| curve.distance_to(centre) <= WIDEST_ISLAND + 2.0 * edge)
        .collect();
    let is_by_track = |across: f32| {
        let point = centre + outward * (edge + across);
        near.iter().any(|c| c.distance_to(point) < edge - 0.01)
    };
    let is_built_up = |across: f32| {
        let point = centre + outward * (edge + across);
        network.platforms().values().any(|p| p.has(point))
            || network.buildings().values().any(|b| b.contains(point, 0.0))
            || network.obstacles().iter().any(|o| o.contains(point))
    };

    let mut across = 0.0;
    while across <= WIDEST_ISLAND {
        let is_track = is_by_track(across);
        if !is_track && !is_built_up(across) {
            across += STEP;
            continue;
        }
        if across == 0.0 {
            return (0.0, is_track);
        }
        let (mut free, mut taken) = (across - STEP, across);
        for _ in 0..10 {
            let middle = (free + taken) / 2.0;
            if if is_track { is_by_track(middle) } else { is_built_up(middle) } {
                taken = middle;
            } else {
                free = middle;
            }
        }
        return (free, is_track);
    }
    (WIDEST_ISLAND, false)
}
