use super::station_near;
use crate::math::{Vec2, ceil_to_int, direction, normalized, right_of};
use crate::tile_grid::TileGrid;
use crate::tracks::{TrackCurve, TrackNetwork};
use serde::{Deserialize, Serialize};
use std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildingKind {
    Country,
    Town,
    Modern,
    SignalBox,
}

impl BuildingKind {
    pub const ALL: [Self; 4] = [Self::Country, Self::Town, Self::Modern, Self::SignalBox];

    /// Metres along its front and from front to back, with everything that sticks out.
    pub fn size(self) -> Vec2 {
        match self {
            Self::Country => Vec2::new(20.0, 12.0),
            Self::Town => Vec2::new(46.0, 17.0),
            Self::Modern => Vec2::new(38.0, 17.0),
            Self::SignalBox => Vec2::new(7.5, 6.0),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Country => "Venkovské nádraží",
            Self::Town => "Městské nádraží",
            Self::Modern => "Moderní hala",
            Self::SignalBox => "Stavědlo",
        }
    }
}

/// A building of a station.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct StationBuilding {
    pub id: i32,
    pub kind: BuildingKind,
    pub place: Vec2,
    /// The way its front looks, towards the tracks.
    pub facing: f32,
    #[serde(default)]
    pub station_id: i32,
}

impl StationBuilding {
    pub fn size(&self) -> Vec2 {
        self.kind.size()
    }

    /// Out of its front.
    pub fn front(&self) -> Vec2 {
        direction(self.facing)
    }

    /// Along the front, to the right of one who looks at it.
    pub fn side(&self) -> Vec2 {
        -right_of(self.facing)
    }

    pub fn contains(&self, point: Vec2, margin: f32) -> bool {
        let offset = point - self.place;
        let size = self.size();
        offset.dot(self.side()).abs() <= size.x / 2.0 + margin
            && offset.dot(self.front()).abs() <= size.y / 2.0 + margin
    }

    /// Points all over it, at most this far apart.
    pub fn points(&self, step: f32) -> Vec<Vec2> {
        let size = self.size();
        let (along, across) = (ceil_to_int(size.x / step), ceil_to_int(size.y / step));
        let at = |i: i32, count: i32| i as f32 / count as f32 - 0.5;
        (0..=along)
            .flat_map(|i| (0..=across).map(move |j| (i, j)))
            .map(|(i, j)| self.place + self.side() * size.x * at(i, along) + self.front() * size.y * at(j, across))
            .collect()
    }

    /// Height of its floor: level with the platform before it, if there is one.
    pub fn floor(&self, network: &TrackNetwork) -> f32 {
        let front = self.place + self.front() * (self.size().y / 2.0 + 1.0);
        network.platforms().values().filter(|p| p.has(front)).map(|p| p.top()).reduce(f32::max).unwrap_or(0.2)
    }
}

/// A building to put up, if there is no problem.
#[derive(Clone, Debug, PartialEq)]
pub struct BuildingPlan {
    pub building: StationBuilding,
    pub problem: Option<String>,
}

impl BuildingPlan {
    pub fn is_valid(&self) -> bool {
        self.problem.is_none()
    }
}

// From the centre of a track, with room for masts and signals.
const TRACK_CLEARANCE: f32 = 4.5;
const TRACK_RANGE: f32 = 60.0;
const PLATFORM_RANGE: f32 = 14.0;
const GAP: f32 = 0.15;
const STEP: f32 = 2.0;

/// Finds the place for a building near the mouse: behind a platform, or beside a track.
/// `quarters` is how many times the player has turned it by 90 degrees.
pub fn plan_building(network: &TrackNetwork, mouse: Vec2, kind: BuildingKind, quarters: i32) -> BuildingPlan {
    let turned = quarters as f32 * FRAC_PI_2;
    let size = kind.size();
    // Half of what it takes up away from the track.
    let depth = if quarters % 2 == 0 { size.y } else { size.x } / 2.0;
    let (place, facing) = behind_platform(network, mouse, depth)
        .or_else(|| beside_track(network, mouse, depth))
        .unwrap_or((mouse, FRAC_PI_2));
    let station_id = station_near(network, &[place]).map_or(0, |s| s.id);
    let building = StationBuilding { id: 0, kind, place, facing: facing + turned, station_id };
    BuildingPlan { problem: find_problem(network, &building).map(str::to_owned), building }
}

fn beside_track(network: &TrackNetwork, mouse: Vec2, depth: f32) -> Option<(Vec2, f32)> {
    let near = network.find(mouse, TRACK_RANGE)?;
    let (foot, heading) = (network.point_at(near), network.heading_at(near));
    let right = right_of(heading);
    let outward = if (mouse - foot).dot(right) >= 0.0 { right } else { -right };
    // Beyond the end of a track the nearest point is not beside it.
    let away = (mouse - foot).dot(outward).max(depth + TRACK_CLEARANCE);
    let along = direction(heading);
    Some((foot + outward * away + along * (mouse - foot).dot(along), (-outward).to_angle()))
}

fn behind_platform(network: &TrackNetwork, mouse: Vec2, depth: f32) -> Option<(Vec2, f32)> {
    network.platforms().values().find_map(|platform| {
        let at = platform.locate(mouse, PLATFORM_RANGE + depth)?;
        let along = at.along.clamp(0.0, platform.length());
        let width = platform.width_at(along);
        if at.across < width / 2.0
            || at.across > width + depth + PLATFORM_RANGE
            || platform.far_side(network).has_track(along)
        {
            return None;
        }
        let back = platform.point_at(along, width);
        let outward = normalized(back - platform.point_at(along, 0.0));
        Some((back + outward * (depth + GAP), (-outward).to_angle()))
    })
}

fn find_problem(network: &TrackNetwork, made: &StationBuilding) -> Option<&'static str> {
    let reach = made.size().length() / 2.0;
    let tracks: Vec<&TrackCurve> = network
        .segments()
        .values()
        .map(|s| &s.curve)
        .filter(|c| c.may_be_within(made.place, reach + TRACK_CLEARANCE))
        .collect();
    let points = made.points(STEP);
    for &point in &points {
        if point.abs().max_element() > TileGrid::HALF_WORLD_SIZE {
            return Some("Mimo mapu");
        }
        if network.obstacles().iter().any(|o| o.contains(point)) {
            return Some("Stojí v kopci u tunelu");
        }
        if tracks.iter().any(|c| c.distance_to(point) < TRACK_CLEARANCE - 0.05) {
            return Some("Moc blízko koleje");
        }
        if network.platforms().values().any(|p| p.has(point)) {
            return Some("Stojí na nástupišti");
        }
        if network.crosswalks().values().any(|c| c.contains(point, 0.0)) {
            return Some("Stojí na přechodu");
        }
    }
    // Either may be too small to have a point of the other one's.
    let overlaps = |b: &StationBuilding| {
        b.points(STEP).iter().any(|p| made.contains(*p, 0.0)) || points.iter().any(|p| b.contains(*p, 0.0))
    };
    network.buildings().values().any(overlaps).then_some("Tady už budova stojí")
}
