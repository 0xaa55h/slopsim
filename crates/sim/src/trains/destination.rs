use crate::math::{Vec2, min_by_key};
use crate::signals::TrackSignal;
use crate::stations::Platform;
use crate::tracks::{TrackNetwork, TrackPosition, TrackTravel};
use serde::{Deserialize, Serialize};
use std::iter;

/// Where the leading end of a train that comes this way stops.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct StopPoint {
    pub travel: TrackTravel,
    pub point: Vec2,
}

/// Where a trip ends: at a joint with a signal or a track end, or at a place on the track, which
/// may differ for each direction. Places are kept as points, so they stay when track is divided.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Destination {
    pub node_id: Option<i32>,
    pub stops: Vec<StopPoint>,
    pub platform_number: Option<i32>,
    /// The standing train to couple to. The stops are its two ends.
    pub couple_to: Option<i32>,
    /// The station the platform belongs to.
    pub station_id: Option<i32>,
}

// A train may stop at either end of a platform or in its middle if it leaves at least this much free.
const ROOM_TO_CHOOSE: f32 = 20.0;
// Metres beyond a signal within which a train stops before it instead.
const SIGNAL_SNAP: f32 = 20.0;
const SAME_TRACK: f32 = 0.5;

impl Destination {
    pub fn joint(node_id: i32) -> Self {
        Self { node_id: Some(node_id), ..Self::default() }
    }

    pub fn on_track(network: &TrackNetwork, place: TrackPosition) -> Self {
        let point = network.point_at(place);
        let stop = |forward| StopPoint { travel: TrackTravel::new(place.segment_id, forward), point };
        Self { stops: vec![stop(true), stop(false)], ..Self::default() }
    }

    /// A stop at the platform under a point, or beside a place on the track: the whole train at the
    /// end nearest to the point or in the middle, or the leading end at the platform's end if the
    /// train is longer. None if there is no platform or no track along it.
    pub fn at_platform(
        network: &TrackNetwork,
        point: Vec2,
        beside: Option<TrackPosition>,
        train_length: f32,
    ) -> Option<Self> {
        let along_edge =
            |platform: &Platform, is_far: bool, along: f32| along_edge(network, platform, is_far, along, train_length);
        if let Some((platform, on)) = network.platforms().values().find_map(|p| Some((p, p.locate(point, 0.0)?))) {
            let is_far = on.across > platform.width_at(on.along) / 2.0;
            let far = if is_far { along_edge(platform, true, on.along) } else { None };
            return far.or_else(|| along_edge(platform, false, on.along));
        }
        let track = network.point_at(beside?);
        for platform in network.platforms().values() {
            let Some(off) = platform.locate(track, platform.edge() + SAME_TRACK) else {
                continue;
            };
            let is_far = (off.across - platform.width_at(off.along) - platform.edge()).abs() < SAME_TRACK;
            if is_far || (off.across + platform.edge()).abs() < SAME_TRACK {
                return along_edge(platform, is_far, off.along);
            }
        }
        None
    }

    /// The stops of a train of this length in the middle of a platform, on each side that has a track. Where the track is beside
    /// only a part of the platform, as near the middle as it can stand there.
    pub(super) fn along(network: &TrackNetwork, platform: &Platform, train_length: f32) -> Vec<Self> {
        /// Metres from one place to the next that is tried.
        const STEP: f32 = 10.0;
        let middle = platform.length() / 2.0;
        let room = ((platform.length() - train_length) / 2.0).max(0.0);
        let steps = (room / STEP) as i32;
        let places = || iter::once(0).chain((1..=steps).flat_map(|i| [i, -i])).map(|i| middle + i as f32 * STEP);
        let stops_on = |is_far: bool| {
            let at = |middle: f32| edge_at(network, platform, is_far, middle, train_length);
            places().filter_map(at).find(|there| there.stops.len() == 2).or_else(|| at(middle))
        };
        [false, true].into_iter().filter_map(stops_on).collect()
    }
}

fn along_edge(
    network: &TrackNetwork,
    platform: &Platform,
    is_far: bool,
    along: f32,
    train_length: f32,
) -> Option<Destination> {
    let half = train_length / 2.0;
    let length = platform.length();
    let mut middle = length / 2.0;
    if length - train_length >= ROOM_TO_CHOOSE {
        middle = min_by_key([middle, half, length - half], |m| (m - along).abs()).expect("there are three");
    }
    edge_at(network, platform, is_far, middle, train_length)
}

/// With the middle of the train at a place along the platform.
fn edge_at(
    network: &TrackNetwork,
    platform: &Platform,
    is_far: bool,
    middle: f32,
    train_length: f32,
) -> Option<Destination> {
    let (half, length) = (train_length / 2.0, platform.length());
    let mut stops = Vec::new();
    for way in [1.0, -1.0] {
        let front = (middle + way * half).clamp(0.0, length);
        let across = if is_far { platform.width_at(front) + platform.edge() } else { -platform.edge() };
        let Some(place) = network.find(platform.point_at(front, across), SAME_TRACK) else {
            continue;
        };
        let (curve, at) = platform.curve_at(front);
        let forward = way * (curve.heading_at(at) - network.heading_at(place)).cos() > 0.0;
        stops.push(before_signal(network, TrackTravel::new(place.segment_id, forward), place.distance));
    }
    (!stops.is_empty()).then(|| Destination {
        stops,
        platform_number: Some(platform.number),
        station_id: Some(platform.station_id),
        ..Destination::default()
    })
}

/// Moves a stop that is just beyond a main signal to before it.
fn before_signal(network: &TrackNetwork, travel: TrackTravel, distance: f32) -> StopPoint {
    let curve = network.curve(travel.segment_id);
    if travel.along(curve.length, distance) <= SIGNAL_SNAP {
        for back in network.continuations(travel.reversed()) {
            let before = back.reversed();
            if network.signal_at_end(before).is_some_and(TrackSignal::is_main) {
                return StopPoint { travel: before, point: curve.point_at(travel.along(curve.length, 0.0)) };
            }
        }
    }
    StopPoint { travel, point: curve.point_at(distance) }
}
