//! Maths on the ground. Points are (world X, world Z), headings are radians from +X towards +Z.

pub use glam::Vec2;
use std::f32::consts::TAU;

pub const fn vec2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// One metre along a heading.
pub fn direction(heading: f32) -> Vec2 {
    let (sin, cos) = heading.sin_cos();
    Vec2::new(cos, sin)
}

/// Points to the right of travel.
pub fn right_of(heading: f32) -> Vec2 {
    Vec2::new(-heading.sin(), heading.cos())
}

/// The same direction with a length of 1, or zero if there is none.
pub fn normalized(vector: Vec2) -> Vec2 {
    let length = vector.length();
    if length == 0.0 { Vec2::ZERO } else { vector / length }
}

pub fn lerp(from: f32, to: f32, weight: f32) -> f32 {
    from + (to - from) * weight
}

/// The remainder, which has the sign of the divisor.
pub fn pos_mod(a: f32, b: f32) -> f32 {
    let rest = a % b;
    if (rest < 0.0 && b > 0.0) || (rest > 0.0 && b < 0.0) { rest + b } else { rest }
}

/// Brings a value into a range by whole lengths of it.
pub fn wrap(value: f32, min: f32, max: f32) -> f32 {
    min + pos_mod(value - min, max - min)
}

/// An angle between 0 and a whole turn.
pub fn whole_turn(angle: f32) -> f32 {
    pos_mod(angle, TAU)
}

pub fn round_to_int(value: f32) -> i32 {
    value.round_ties_even() as i32
}

pub fn ceil_to_int(value: f32) -> i32 {
    value.ceil() as i32
}

pub fn floor_to_int(value: f32) -> i32 {
    value.floor() as i32
}

/// -1, 0 or 1.
pub fn sign(value: f32) -> f32 {
    if value > 0.0 {
        1.0
    } else if value < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// Adds up exactly enough that the order hardly matters.
pub fn sum(values: impl IntoIterator<Item = f32>) -> f32 {
    values.into_iter().map(f64::from).sum::<f64>() as f32
}

/// The least of some numbers, or infinity if there are none.
pub fn least(values: impl IntoIterator<Item = f32>) -> f32 {
    values.into_iter().fold(f32::INFINITY, f32::min)
}

/// The greatest of some numbers, or minus infinity if there are none.
pub fn most(values: impl IntoIterator<Item = f32>) -> f32 {
    values.into_iter().fold(f32::NEG_INFINITY, f32::max)
}

/// The first of those with the least key.
pub fn min_by_key<T>(items: impl IntoIterator<Item = T>, key: impl Fn(&T) -> f32) -> Option<T> {
    let mut best: Option<(T, f32)> = None;
    for item in items {
        let value = key(&item);
        if best.as_ref().is_none_or(|(_, least)| value < *least) {
            best = Some((item, value));
        }
    }
    best.map(|(item, _)| item)
}

/// The first of those with the greatest key.
pub fn max_by_key<T>(items: impl IntoIterator<Item = T>, key: impl Fn(&T) -> f32) -> Option<T> {
    min_by_key(items, |item| -key(item))
}

/// An area on the ground whose sides follow the axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub position: Vec2,
    pub size: Vec2,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { position: Vec2::new(x, y), size: Vec2::new(width, height) }
    }

    pub fn end(&self) -> Vec2 {
        self.position + self.size
    }

    pub fn center(&self) -> Vec2 {
        self.position + self.size * 0.5
    }

    /// Points on the far sides are outside, so that areas beside each other share none.
    pub fn contains(&self, point: Vec2) -> bool {
        let end = self.end();
        point.x >= self.position.x && point.y >= self.position.y && point.x < end.x && point.y < end.y
    }

    /// The same area with this much more on every side.
    pub fn grow(&self, by: f32) -> Self {
        Self { position: self.position - Vec2::splat(by), size: self.size + Vec2::splat(by * 2.0) }
    }

    /// The least area that has this point as well.
    pub fn expand(&self, to: Vec2) -> Self {
        let (from, end) = (self.position.min(to), self.end().max(to));
        Self { position: from, size: end - from }
    }

    pub fn intersects(&self, other: &Rect) -> bool {
        let (end, other_end) = (self.end(), other.end());
        self.position.x < other_end.x
            && end.x > other.position.x
            && self.position.y < other_end.y
            && end.y > other.position.y
    }
}
