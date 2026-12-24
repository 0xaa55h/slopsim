use super::StationStyle;
use crate::math::{Vec2, ceil_to_int, direction, normalized, right_of};
use crate::tracks::TrackNetwork;
use serde::{Deserialize, Serialize};

/// A straight way for people over the tracks, level with the rails.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Crosswalk {
    pub id: i32,
    pub from: Vec2,
    pub to: Vec2,
    pub style: StationStyle,
}

/// Where a crosswalk meets the centre of a track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackMeeting {
    /// Metres along the crosswalk.
    pub along: f32,
    /// Sine of the angle between the two: 1 if square.
    pub squareness: f32,
}

// Two segments that meet right on the crosswalk are one track; at a switch they are further apart.
const SAME_TRACK: f32 = 0.05;

impl Crosswalk {
    pub const HALF_WIDTH: f32 = 1.2;
    /// Just under the top of the rails.
    pub const TOP: f32 = 0.50;

    pub fn length(&self) -> f32 {
        self.from.distance(self.to)
    }

    pub fn direction(&self) -> Vec2 {
        normalized(self.to - self.from)
    }

    pub fn point_at(&self, along: f32) -> Vec2 {
        self.from + self.direction() * along
    }

    pub fn contains(&self, point: Vec2, margin: f32) -> bool {
        let away = point - self.from;
        let along = away.dot(self.direction());
        along >= -margin
            && along <= self.length() + margin
            && away.perp_dot(self.direction()).abs() <= Self::HALF_WIDTH + margin
    }

    /// Where it meets the centre of each track, in order.
    pub fn meetings(&self, network: &TrackNetwork) -> Vec<TrackMeeting> {
        let mut found: Vec<TrackMeeting> = Vec::new();
        let length = self.length();
        let middle = self.point_at(length / 2.0);
        for segment in network.segments().values() {
            let curve = &segment.curve;
            if !curve.may_be_within(middle, length / 2.0 + 1.0) {
                continue;
            }
            let side = |along: f32| {
                let nearest = curve.closest_distance(self.point_at(along));
                (self.point_at(along) - curve.point_at(nearest)).dot(right_of(curve.heading_at(nearest)))
            };
            let steps = ceil_to_int(length);
            for i in 0..steps {
                let mut low = length * i as f32 / steps as f32;
                let mut high = length * (i + 1) as f32 / steps as f32;
                let before = side(low);
                if before * side(high) > 0.0 {
                    continue;
                }
                for _ in 0..16 {
                    let half = (low + high) / 2.0;
                    if before * side(half) > 0.0 {
                        low = half;
                    } else {
                        high = half;
                    }
                }
                let along = (low + high) / 2.0;
                let at = curve.closest_distance(self.point_at(along));
                // Otherwise it only crosses what would be the track, gone on beyond its end.
                if curve.point_at(at).distance(self.point_at(along)) < 0.3
                    && !found.iter().any(|m| (m.along - along).abs() < SAME_TRACK)
                {
                    let squareness = self.direction().perp_dot(direction(curve.heading_at(at))).abs();
                    found.push(TrackMeeting { along, squareness });
                }
            }
        }
        found.sort_by(|a, b| a.along.total_cmp(&b.along));
        found
    }
}

/// A crosswalk to build, if there is no problem.
#[derive(Clone, Debug, PartialEq)]
pub struct CrosswalkPlan {
    pub crosswalk: Crosswalk,
    pub problem: Option<String>,
    pub tracks: usize,
}

impl CrosswalkPlan {
    pub fn is_valid(&self) -> bool {
        self.problem.is_none()
    }
}

const MAX_LENGTH: f32 = 120.0;
// Beyond the outermost track, clear of trains.
const LEAST_BEYOND: f32 = 2.6;
const LEAST_APART: f32 = 3.0;
const LEAST_SQUARENESS: f32 = 0.9;

/// Plans one square to the track nearest to its start, as far as the mouse.
pub fn plan_crosswalk(
    network: &TrackNetwork,
    start: Vec2,
    track_heading: f32,
    mouse: Vec2,
    style: StationStyle,
) -> CrosswalkPlan {
    let mut across = right_of(track_heading);
    let mut reach = (mouse - start).dot(across);
    if reach < 0.0 {
        (across, reach) = (-across, -reach);
    }
    let made = Crosswalk { id: 0, from: start, to: start + across * reach.max(0.5), style };
    let meetings = made.meetings(network);
    let (Some(first), Some(last)) = (meetings.first(), meetings.last()) else {
        return CrosswalkPlan { crosswalk: made, problem: Some("Táhni přes koleje".into()), tracks: 0 };
    };

    // It has to reach clear of the outermost tracks.
    let before = (LEAST_BEYOND - first.along).max(0.0);
    let after = (LEAST_BEYOND - (made.length() - last.along)).max(0.0);
    let made = Crosswalk { from: made.from - across * before, to: made.to + across * after, ..made };
    let meetings = made.meetings(network);
    let problem = if made.length() > MAX_LENGTH {
        Some(format!("Nejvíc {MAX_LENGTH:.0} m"))
    } else {
        find_problem(network, &made, &meetings).map(str::to_owned)
    };
    CrosswalkPlan { crosswalk: made, problem, tracks: meetings.len() }
}

fn find_problem(network: &TrackNetwork, made: &Crosswalk, meetings: &[TrackMeeting]) -> Option<&'static str> {
    if meetings.iter().any(|m| m.squareness < LEAST_SQUARENESS) {
        return Some("Některé koleje vedou moc šikmo");
    }
    if meetings.windows(2).any(|pair| pair[1].along - pair[0].along < LEAST_APART) {
        return Some("Přes výhybku přechod nejde");
    }
    // The outermost track may have a neighbour that only the longer one reaches.
    let is_free = |beyond: Option<f32>| beyond.is_some_and(|metres| metres >= 1.5);
    if !is_free(meetings.first().map(|m| m.along)) || !is_free(meetings.last().map(|m| made.length() - m.along)) {
        return Some("Musí končit mezi kolejemi");
    }
    let ends = [made.from, made.to];
    if network.obstacles().iter().any(|o| ends.iter().any(|end| o.contains(*end))) {
        return Some("Vede do kopce u tunelu");
    }
    if network.buildings().values().any(|b| ends.iter().any(|end| b.contains(*end, 0.0))) {
        return Some("Vede do budovy");
    }
    let mut along = 0.0;
    while along <= made.length() {
        let point = made.point_at(along);
        if network.crosswalks().values().any(|c| c.contains(point, Crosswalk::HALF_WIDTH + 0.1)) {
            return Some("Tady už přechod je");
        }
        along += 0.5;
    }
    None
}
