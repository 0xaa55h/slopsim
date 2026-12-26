//! Finds track by its place without looking at all of it.

use super::TrackSegment;
use crate::map::square_at;
use crate::math::Vec2;
use std::collections::HashMap;

/// Metres. A few times as long as most segments.
const SIDE: f32 = 128.0;
/// Rounding must not leave out what just touches.
const MARGIN: f32 = 0.1;

/// The circle that a segment lies in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surroundings {
    pub segment_id: i32,
    middle: Vec2,
    half: f32,
}

impl Surroundings {
    pub(super) fn of(segment: &TrackSegment) -> Self {
        let half = segment.curve.length / 2.0;
        Self { segment_id: segment.id, middle: segment.curve.point_at(half), half }
    }

    /// The same as [`super::TrackCurve::may_be_within`], but quicker.
    pub fn may_be_within(&self, point: Vec2, range: f32) -> bool {
        point.distance(self.middle) <= self.half + range
    }

    /// Whether it may come this near to an endless line through a point.
    pub fn may_reach_line(&self, point: Vec2, square_to_line: Vec2, range: f32) -> bool {
        (self.middle - point).dot(square_to_line).abs() <= self.half + range
    }
}

/// Segments by the squares of the map that they may reach into.
#[derive(Default)]
pub struct SegmentSquares {
    all: Vec<Surroundings>,
    /// Places in the list of all.
    squares: HashMap<(i32, i32), Vec<usize>>,
}

impl SegmentSquares {
    pub fn of<'a>(segments: impl IntoIterator<Item = &'a TrackSegment>) -> Self {
        let all: Vec<_> = segments.into_iter().map(Surroundings::of).collect();
        let mut squares: HashMap<_, Vec<usize>> = HashMap::new();
        for (i, segment) in all.iter().enumerate() {
            for square in squares_around(segment.middle, segment.half) {
                squares.entry(square).or_default().push(i);
            }
        }
        Self { all, squares }
    }

    /// All segments that may be this near to a point, in the order they were given.
    pub fn near(&self, point: Vec2, range: f32) -> Vec<Surroundings> {
        const FAR: f32 = SIDE * 8.0;
        if range > FAR {
            // To look at every segment is quicker than to look at every square.
            return self.all.iter().filter(|segment| segment.may_be_within(point, range)).copied().collect();
        }
        let squares = squares_around(point, range).filter_map(|square| self.squares.get(&square));
        let mut found: Vec<usize> =
            squares.flatten().copied().filter(|i| self.all[*i].may_be_within(point, range)).collect();
        found.sort_unstable();
        found.dedup();
        found.into_iter().map(|i| self.all[i]).collect()
    }
}

fn squares_around(point: Vec2, range: f32) -> impl Iterator<Item = (i32, i32)> {
    let reach = Vec2::splat(range + MARGIN);
    let (from, to) = (square_at(point - reach, SIDE), square_at(point + reach, SIDE));
    (from.0..=to.0).flat_map(move |x| (from.1..=to.1).map(move |y| (x, y)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracks::{TrackCurve, TrackEquipment};

    #[test]
    fn nothing_near_is_missed() {
        let segments: Vec<TrackSegment> = (0..400)
            .map(|i| {
                let turn = i as f32 * 2.4;
                let start = Vec2::from_angle(turn) * 45.0 * (i as f32).sqrt();
                let curve = TrackCurve::new(start, turn * 3.0, 5.0 + (i % 40) as f32 * 9.0, (i % 5) as f32 * 0.001);
                TrackSegment {
                    id: i,
                    start_node: 0,
                    end_node: 0,
                    curve,
                    equipment: TrackEquipment::default(),
                    fixed: false,
                }
            })
            .collect();
        let squares = SegmentSquares::of(&segments);
        for i in 0..300 {
            let point = Vec2::from_angle(i as f32) * i as f32 * 4.0;
            for range in [0.0, 1.0, 60.0, 128.0, 700.0, 5000.0, f32::INFINITY] {
                let near: Vec<i32> = squares.near(point, range).iter().map(|s| s.segment_id).collect();
                let all = segments.iter().filter(|s| s.curve.may_be_within(point, range));
                assert_eq!(near, all.map(|s| s.id).collect::<Vec<_>>(), "{range} m around {point}");
            }
        }
    }
}
