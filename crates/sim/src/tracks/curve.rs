use crate::math::{Vec2, direction, right_of, sign, whole_turn};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

const STRAIGHT_CURVATURE: f32 = 1e-6;

/// An exact straight or circular arc on the ground. Points are (world X, world Z),
/// headings are radians from +X towards +Z. Positive curvature bends right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f32; 5]", into = "[f32; 5]")]
pub struct TrackCurve {
    pub start: Vec2,
    pub heading: f32,
    pub length: f32,
    pub curvature: f32,
}

impl From<[f32; 5]> for TrackCurve {
    fn from([x, y, heading, length, curvature]: [f32; 5]) -> Self {
        Self::new(Vec2::new(x, y), heading, length, curvature)
    }
}

impl From<TrackCurve> for [f32; 5] {
    fn from(curve: TrackCurve) -> Self {
        [curve.start.x, curve.start.y, curve.heading, curve.length, curve.curvature]
    }
}

impl TrackCurve {
    pub const fn new(start: Vec2, heading: f32, length: f32, curvature: f32) -> Self {
        Self { start, heading, length, curvature }
    }

    pub fn straight(from: Vec2, to: Vec2) -> Self {
        Self::new(from, (to - from).to_angle(), from.distance(to), 0.0)
    }

    /// The one arc that leaves `start` along `heading` and reaches `end`, or none if the end is not ahead.
    pub fn tangent(start: Vec2, heading: f32, end: Vec2) -> Option<Self> {
        let offset = end - start;
        let ahead = offset.dot(direction(heading));
        let side = offset.dot(right_of(heading));
        if ahead <= 0.01 {
            return None;
        }
        let curvature = 2.0 * side / offset.length_squared();
        if curvature.abs() < STRAIGHT_CURVATURE {
            return Some(Self::new(start, heading, ahead, 0.0));
        }
        Some(Self::new(start, heading, 2.0 * side.atan2(ahead) / curvature, curvature))
    }

    pub fn is_straight(&self) -> bool {
        self.curvature.abs() < STRAIGHT_CURVATURE
    }

    pub fn radius(&self) -> f32 {
        if self.is_straight() { f32::INFINITY } else { 1.0 / self.curvature.abs() }
    }

    pub fn end(&self) -> Vec2 {
        self.point_at(self.length)
    }

    pub fn end_heading(&self) -> f32 {
        self.heading_at(self.length)
    }

    pub fn heading_at(&self, distance: f32) -> f32 {
        self.heading + self.curvature * distance
    }

    pub fn point_at(&self, distance: f32) -> Vec2 {
        // Chord form: stays accurate for very gentle curves.
        let half = self.curvature * distance / 2.0;
        let chord = if half.abs() < 1e-4 { distance } else { distance * half.sin() / half };
        self.start + direction(self.heading + half) * chord
    }

    pub fn reversed(&self) -> Self {
        Self::new(self.end(), self.end_heading() + PI, self.length, -self.curvature)
    }

    pub fn split(&self, distance: f32) -> (Self, Self) {
        (
            Self { length: distance, ..*self },
            Self::new(self.point_at(distance), self.heading_at(distance), self.length - distance, self.curvature),
        )
    }

    /// The part between two distances.
    pub fn slice(&self, from: f32, to: f32) -> Self {
        Self::new(self.point_at(from), self.heading_at(from), to - from, self.curvature)
    }

    /// The curve running alongside, metres to the right. None if it would lie beyond the arc's centre.
    pub fn offset(&self, right: f32) -> Option<Self> {
        let scale = 1.0 - self.curvature * right;
        (scale > 0.01).then(|| {
            Self::new(
                self.start + right_of(self.heading) * right,
                self.heading,
                self.length * scale,
                self.curvature / scale,
            )
        })
    }

    /// Distance along the curve of the point nearest to `point`.
    pub fn closest_distance(&self, point: Vec2) -> f32 {
        if self.is_straight() {
            return (point - self.start).dot(direction(self.heading)).clamp(0.0, self.length.max(0.0));
        }
        let centre = self.start + right_of(self.heading) / self.curvature;
        let turned = (point - centre).to_angle() - (self.start - centre).to_angle();
        let along = whole_turn(turned * sign(self.curvature)) * self.radius();
        if along <= self.length {
            along
        } else if point.distance_squared(self.start) < point.distance_squared(self.end()) {
            0.0
        } else {
            self.length
        }
    }

    /// How far a point is from the nearest one on the curve.
    pub fn distance_to(&self, point: Vec2) -> f32 {
        self.point_at(self.closest_distance(point)).distance(point)
    }

    /// Cheap test that never misses a curve within range.
    pub fn may_be_within(&self, point: Vec2, range: f32) -> bool {
        point.distance(self.point_at(self.length / 2.0)) <= self.length / 2.0 + range
    }
}
