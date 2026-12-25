//! Lighter and darker shades, reckoned the way people pick them: by their sRGB values.

use bevy::color::{Color, ColorToComponents, Srgba};
use glam::Vec4;

pub trait Tones: Sized {
    /// Takes this share of its brightness away.
    fn darkened(self, by: f32) -> Self;
    /// Brings it this share of the way to white.
    fn lightened(self, by: f32) -> Self;
    /// Goes this share of the way to another colour.
    fn toward(self, other: Self, by: f32) -> Self;
}

impl Tones for Color {
    fn darkened(self, by: f32) -> Self {
        self.toward(Color::BLACK, by)
    }

    fn lightened(self, by: f32) -> Self {
        self.toward(Color::WHITE, by)
    }

    fn toward(self, other: Self, by: f32) -> Self {
        let (from, to) = (self.to_srgba(), other.to_srgba());
        let part = |from: f32, to: f32| from + (to - from) * by;
        Srgba::new(part(from.red, to.red), part(from.green, to.green), part(from.blue, to.blue), from.alpha).into()
    }
}

/// The way vertices keep colours.
pub fn linear(color: Color) -> Vec4 {
    Vec4::from_array(color.to_linear().to_f32_array())
}
