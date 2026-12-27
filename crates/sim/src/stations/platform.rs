use super::{Crosswalk, StationBuilding};
use crate::math::{Rect, Vec2, ceil_to_int, direction, least, lerp, most, right_of, sum};
use crate::tracks::{RAIL_TOP, TrackCurve, TrackNetwork, TrackSegment};
use imbl::OrdMap;
use imbl::ordmap::DiffItem;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StationStyle {
    /// Paved, 550 mm above the rails, with a yellow line and tactile strips.
    Modern,
    /// Gravel behind low concrete edges, 250 mm above the rails.
    Old,
}

/// A place on a platform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnPlatform {
    /// Metres along the track from the platform's start.
    pub along: f32,
    /// Metres across from the edge at that track.
    pub across: f32,
}

/// The far sides of all platforms. Looks again only where something near has changed.
#[derive(Debug, Default)]
pub struct FarSides {
    known: BTreeMap<i32, (Platform, FarSide)>,
    segments: OrdMap<i32, TrackSegment>,
    buildings: OrdMap<i32, StationBuilding>,
}

impl FarSides {
    pub fn update(&mut self, network: &TrackNetwork) {
        if self.buildings != *network.buildings() {
            self.known.clear();
        }
        let mut changed: Vec<TrackCurve> = Vec::new();
        for change in self.segments.diff(network.segments()) {
            match change {
                DiffItem::Add(_, segment) | DiffItem::Remove(_, segment) => changed.push(segment.curve),
                DiffItem::Update { old, new } => changed.extend([old.1.curve, new.1.curve]),
            }
        }
        let mut before = std::mem::take(&mut self.known);
        for (id, platform) in network.platforms() {
            let same =
                before.remove(id).filter(|(same, _)| same == platform && !changed.iter().any(|c| same.is_near(c)));
            self.known.insert(*id, same.unwrap_or_else(|| (platform.clone(), platform.far_side(network))));
        }
        (self.segments, self.buildings) = (network.segments().clone(), network.buildings().clone());
    }

    /// Of a platform that was there at the last update.
    pub fn of(&self, platform: i32) -> &FarSide {
        &self.known[&platform].1
    }
}

/// A platform beside a track. It keeps the shape of the track it was built along, so it stays as
/// it is when that track is divided or removed. Places on it are metres along the track and
/// metres across from the edge at that track.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "SavedPlatform", into = "SavedPlatform")]
pub struct Platform {
    pub id: i32,
    pub number: i32,
    /// 1 if the platform is to the right of the path, -1 to the left.
    pub side: i32,
    /// Where it is narrowest.
    pub width: f32,
    pub style: StationStyle,
    pub has_roof: bool,
    pub station_id: i32,
    path: Vec<TrackCurve>,
    widths: Option<Vec<f32>>,
    // These follow from the rest.
    length: f32,
    edge: f32,
    bounds: Rect,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SavedPlatform {
    id: i32,
    number: i32,
    path: Vec<TrackCurve>,
    side: i32,
    width: f32,
    style: StationStyle,
    has_roof: bool,
    widths: Option<Vec<f32>>,
    #[serde(default)]
    station_id: i32,
}

impl From<SavedPlatform> for Platform {
    fn from(saved: SavedPlatform) -> Self {
        Self {
            id: saved.id,
            number: saved.number,
            has_roof: saved.has_roof,
            station_id: saved.station_id,
            ..Self::new(saved.path, saved.side, saved.width, saved.widths, saved.style)
        }
    }
}

impl From<Platform> for SavedPlatform {
    fn from(platform: Platform) -> Self {
        Self {
            id: platform.id,
            number: platform.number,
            path: platform.path,
            side: platform.side,
            width: platform.width,
            style: platform.style,
            has_roof: platform.has_roof,
            widths: platform.widths,
            station_id: platform.station_id,
        }
    }
}

const MODERN_HEIGHT: f32 = 0.55;
const OLD_HEIGHT: f32 = 0.25;
const RAMP_SLOPE: f32 = 0.125;

// The roof stands on pillars along the middle.
pub const PILLAR_SPACING: f32 = 9.0;
pub const ROOF_INSET: f32 = 0.3;
pub const ROOF_LOW: f32 = 3.25;
const ROOF_MOST: f32 = 4.0;
pub const ROOF_FROM: f32 = 3.0;

impl Platform {
    /// `path` is the centre of the track, in the order it is walked along. Between tracks that are not
    /// quite parallel, `widths` are those at even steps from its start to its end.
    pub fn new(path: Vec<TrackCurve>, side: i32, width: f32, widths: Option<Vec<f32>>, style: StationStyle) -> Self {
        let edge = Self::edge_beside(&path);
        let widest = widths.as_ref().map_or(width, |widths| most(widths.iter().copied()));
        Self {
            id: 0,
            number: 1,
            side,
            width,
            style,
            has_roof: false,
            station_id: 0,
            length: sum(path.iter().map(|c| c.length)),
            edge,
            bounds: bounds_of(&path, edge + widest),
            path,
            widths,
        }
    }

    pub fn path(&self) -> &[TrackCurve] {
        &self.path
    }

    pub fn widths(&self) -> Option<&[f32]> {
        self.widths.as_deref()
    }

    pub fn length(&self) -> f32 {
        self.length
    }

    /// From the centre of the track to the edge.
    pub fn edge(&self) -> f32 {
        self.edge
    }

    /// Longer vehicles reach further out in curves.
    pub fn edge_beside(path: &[TrackCurve]) -> f32 {
        1.67 + most(path.iter().map(|c| c.curvature.abs())).max(0.0) * 40.0
    }

    /// Metres from one edge to the other at a place along it.
    pub fn width_at(&self, along: f32) -> f32 {
        let Some(widths) = &self.widths else {
            return self.width;
        };
        let at = (along / self.length).clamp(0.0, 1.0) * (widths.len() - 1) as f32;
        let before = (at as usize).min(widths.len() - 2);
        lerp(widths[before], widths[before + 1], at - before as f32)
    }

    /// Height of the surface where nothing lowers it.
    pub fn top(&self) -> f32 {
        RAIL_TOP + if self.style == StationStyle::Modern { MODERN_HEIGHT } else { OLD_HEIGHT }
    }

    /// The curve at a distance from the start of the platform, and the distance along that curve.
    pub fn curve_at(&self, mut along: f32) -> (&TrackCurve, f32) {
        for curve in &self.path {
            if along <= curve.length {
                return (curve, along);
            }
            along -= curve.length;
        }
        let last = &self.path[self.path.len() - 1];
        (last, last.length + along)
    }

    pub fn point_at(&self, along: f32, across: f32) -> Vec2 {
        let (curve, at) = self.curve_at(along);
        curve.point_at(at) + right_of(curve.heading_at(at)) * self.side as f32 * (self.edge + across)
    }

    /// Where a point lies on the platform, or none if it is off it by more than the margin.
    pub fn locate(&self, point: Vec2, margin: f32) -> Option<OnPlatform> {
        if !self.bounds.grow(margin).contains(point) {
            return None;
        }
        let mut before = 0.0;
        for curve in &self.path {
            let along = curve.closest_distance(point);
            let heading = curve.heading_at(along);
            let away = point - curve.point_at(along);
            let across = away.dot(right_of(heading)) * self.side as f32 - self.edge;
            if away.dot(direction(heading)).abs() <= margin + 0.02
                && across >= -margin
                && across <= self.width_at(before + along) + margin
            {
                return Some(OnPlatform { along: before + along, across });
            }
            before += curve.length;
        }
        None
    }

    /// Whether a place in the middle of a track is at one of its edges.
    pub fn is_beside(&self, track: Vec2) -> bool {
        const MARGIN: f32 = 1.0;
        self.locate(track, self.edge + MARGIN).is_some()
    }

    pub fn has(&self, point: Vec2) -> bool {
        self.locate(point, 0.0).is_some()
    }

    /// Looks what there is along the far edge now. Tracks and buildings may have come or gone since it was built.
    pub fn far_side(&self, network: &TrackNetwork) -> FarSide {
        const BUILDING_WITHIN: f32 = 1.5;
        FarSide {
            tracks: self.parts_of_far_edge(|point| {
                let mut near = network.segments_near(point, self.edge + FarSide::TRACK_WITHIN);
                near.any(|s| (s.curve.distance_to(point) - self.edge).abs() < FarSide::TRACK_WITHIN)
            }),
            doors: self
                .parts_of_far_edge(|point| network.buildings().values().any(|b| b.contains(point, BUILDING_WITHIN))),
        }
    }

    /// Whether a track could be beside it. Never misses one that is.
    fn is_near(&self, track: &TrackCurve) -> bool {
        let middle = self.bounds.position + self.bounds.size / 2.0;
        track.may_be_within(middle, self.bounds.size.length() / 2.0 + self.edge + FarSide::TRACK_WITHIN)
    }

    fn parts_of_far_edge(&self, holds: impl Fn(Vec2) -> bool) -> Vec<Vec2> {
        const STEP: f32 = 1.0;
        let steps = ceil_to_int(self.length / STEP).max(1);
        let mut parts = Vec::new();
        let mut from = None;
        for i in 0..=steps {
            let along = self.length * i as f32 / steps as f32;
            let is_in = holds(self.point_at(along, self.width_at(along)));
            if is_in {
                from.get_or_insert(along);
            }
            if !is_in || i == steps {
                parts.extend(from.take().map(|start| Vec2::new(start, along)));
            }
        }
        parts
    }

    /// The parts lowered to the level of the rails, where crosswalks lead over the platform.
    pub fn dips_at<'a>(&self, crosswalks: impl IntoIterator<Item = &'a Crosswalk>) -> Vec<Vec2> {
        const STEP: f32 = 0.25;
        let mut dips = Vec::new();
        for crosswalk in crosswalks {
            let mut places = Vec::new();
            let mut along = 0.0;
            while along <= crosswalk.length() {
                places.extend(self.locate(crosswalk.point_at(along), 0.0).map(|place| place.along));
                along += STEP;
            }
            if places.is_empty() {
                continue;
            }
            let (from, to) = (least(places.iter().copied()), most(places));
            let beside = Crosswalk::HALF_WIDTH + 0.1;
            dips.push(Vec2::new((from - beside).max(0.0), (to + beside).min(self.length)));
        }
        dips.sort_by(|a, b| a.x.total_cmp(&b.x));
        dips
    }

    /// How far a ramp reaches from a lowered part.
    pub fn ramp_length(&self) -> f32 {
        (self.top() - Crosswalk::TOP) / RAMP_SLOPE
    }

    pub fn height_at(&self, along: f32, dips: &[Vec2]) -> f32 {
        dips.iter().fold(self.top(), |height, dip| {
            height.min(Crosswalk::TOP + (dip.x - along).max(along - dip.y).max(0.0) * RAMP_SLOPE)
        })
    }

    /// Height above the ground that is free below the roof and its beams, or none if no roof is there.
    pub fn roof_over(&self, place: OnPlatform) -> Option<f32> {
        const MARGIN: f32 = 1.0;
        const BEAMS: f32 = 0.55;
        let ends = ROOF_FROM - MARGIN..=self.length - ROOF_FROM + MARGIN;
        if !self.has_roof || self.length <= 2.0 * ROOF_FROM + PILLAR_SPACING || !ends.contains(&place.along) {
            return None;
        }
        let middle = self.width_at(place.along) / 2.0;
        let outwards = ((place.across - middle).abs() / (middle - ROOF_INSET)).clamp(0.0, 1.0);
        let edge = roof_edge(middle);
        Some(self.top() + lerp(ROOF_LOW, edge, outwards) - BEAMS)
    }
}

/// Metres from the surface to the edge of the roof, so far from the platform's middle.
pub fn roof_edge(middle: f32) -> f32 {
    ROOF_MOST.min(ROOF_LOW + (middle - ROOF_INSET) * 0.28)
}

fn bounds_of(path: &[TrackCurve], reach: f32) -> Rect {
    let mut bounds = Rect { position: path.first().map_or(Vec2::ZERO, |c| c.start), size: Vec2::ZERO };
    for curve in path {
        let steps = ceil_to_int(curve.length / 40.0).max(10);
        for i in 0..=steps {
            bounds = bounds.expand(curve.point_at(curve.length * i as f32 / steps as f32));
        }
    }
    bounds.grow(reach + 1.0)
}

/// Parts of a platform's far edge, as metres from its start: those with a track beside, and those that lead to a building.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FarSide {
    pub tracks: Vec<Vec2>,
    pub doors: Vec<Vec2>,
}

impl FarSide {
    /// How far a track may be from where trains would be right beside the edge.
    pub const TRACK_WITHIN: f32 = 0.5;

    pub fn has_track(&self, along: f32) -> bool {
        self.tracks.iter().any(|t| along >= t.x && along <= t.y)
    }
}

/// Height of what one stands on: a platform, or the ground.
pub fn ground_height_at(network: &TrackNetwork, point: Vec2) -> f32 {
    network
        .platforms()
        .values()
        .find_map(|platform| {
            Some(
                platform
                    .height_at(platform.locate(point, 0.0)?.along, &platform.dips_at(network.crosswalks().values())),
            )
        })
        .unwrap_or(0.0)
}

/// Metres from what one stands on up to a platform's roof, or none where there is none.
pub fn room_at(network: &TrackNetwork, point: Vec2) -> Option<f32> {
    network.platforms().values().find_map(|platform| {
        let place = platform.locate(point, 0.0)?;
        let roof = platform.roof_over(place)?;
        Some(roof - platform.height_at(place.along, &platform.dips_at(network.crosswalks().values())))
    })
}
