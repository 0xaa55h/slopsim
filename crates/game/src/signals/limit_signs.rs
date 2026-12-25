//! The posts that tell shunting where the station ends. They stand on the right, as signals do.

use super::view::SIDE_OFFSET;
use crate::model::{Model, Part};
use crate::model_builder::ModelBuilder;
use crate::tracks::place;
use bevy::color::Color;
use glam::{Affine3A, Vec3};
use sim::signals::LimitSign;
use sim::tracks::TrackCurve;
use std::sync::LazyLock;

pub const HEIGHT: f32 = 1.3;
const HEAD: f32 = 0.4;
const RADIUS: f32 = 0.11;
const SIDES: usize = 12;

const WHITE: Color = Color::srgb(0.96, 0.96, 0.95);
const BLUE: Color = Color::srgb(0.10, 0.35, 0.78);

pub fn build(signs: &[LimitSign]) -> Vec<Part> {
    static POST: LazyLock<Model> = LazyLock::new(|| {
        ModelBuilder::make(|b| {
            let neck = Vec3::Y * (HEIGHT - HEAD);
            b.cylinder(Vec3::ZERO, neck, RADIUS, SIDES, WHITE);
            b.cylinder(neck, Vec3::Y * HEIGHT, RADIUS * 1.15, SIDES, BLUE);
        })
    });
    if signs.is_empty() { Vec::new() } else { vec![Part::shared(&POST, signs.iter().map(place_of).collect())] }
}

/// The foot of a post.
pub fn place_of(sign: &LimitSign) -> Affine3A {
    place(&TrackCurve::new(sign.on_track, sign.heading, 0.0, 0.0), 0.0, SIDE_OFFSET, 0.0)
}
