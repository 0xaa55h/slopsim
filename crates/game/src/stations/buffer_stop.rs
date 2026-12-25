//! What stands at the end of every track that leads nowhere. Its middle is the very end of the track.

use crate::model::Model;
use crate::model_builder::{ModelBuilder, at};
use crate::tones::Tones;
use bevy::color::Color;
use glam::vec3;
use sim::stations::BUFFER_STOP_REACH;
use sim::tracks::RAIL_TOP;
use std::sync::LazyLock;

const RAIL_CENTRE: f32 = 0.75;
const BUFFER_SPREAD: f32 = 0.875;
const BUFFER_HEIGHT: f32 = RAIL_TOP + 1.06;

const RED: Color = Color::srgb(0.78, 0.10, 0.09);
const WHITE: Color = Color::srgb(0.92, 0.92, 0.90);
const FRAME: Color = Color::srgb(0.25, 0.26, 0.28);
const RUST: Color = Color::srgb(0.38, 0.23, 0.16);
const TIMBER: Color = Color::srgb(0.36, 0.26, 0.18);
const STEEL: Color = Color::srgb(0.46, 0.46, 0.47);
const BLACK: Color = Color::srgb(0.09, 0.09, 0.10);

/// Forward in the model is the way trains arrive.
pub fn model(is_old: bool) -> &'static Model {
    static MODERN: LazyLock<Model> = LazyLock::new(|| build(false));
    static OLD: LazyLock<Model> = LazyLock::new(|| build(true));
    if is_old { &OLD } else { &MODERN }
}

fn build(is_old: bool) -> Model {
    const BEAM: f32 = -2.35;
    const TOP: f32 = BUFFER_HEIGHT + 0.12;
    const FACE: f32 = -BUFFER_STOP_REACH;
    let mut b = ModelBuilder::new();
    let frame = if is_old { RUST } else { FRAME };
    for side in [-1.0, 1.0] {
        // An upright on each rail, held from behind and from the front.
        let x = side * RAIL_CENTRE;
        b.bar(at(x, RAIL_TOP, BEAM + 0.22), at(x, TOP, BEAM + 0.22), 0.16, frame);
        b.bar(at(x, TOP - 0.12, BEAM + 0.25), at(x, RAIL_TOP + 0.06, -0.35), 0.13, frame);
        b.bar(at(x, BUFFER_HEIGHT - 0.25, BEAM + 0.15), at(x, RAIL_TOP + 0.05, BEAM - 0.45), 0.10, frame);
        b.block(at(x, RAIL_TOP + 0.04, -1.35), vec3(0.18, 0.08, 2.3), frame);
        let buffer = |forward: f32| at(side * BUFFER_SPREAD, BUFFER_HEIGHT, forward);
        if is_old {
            b.block(buffer(BEAM - 0.38), vec3(0.36, 0.36, 0.46), TIMBER.darkened(0.2));
            b.block(buffer(FACE + 0.02), vec3(0.42, 0.42, 0.04), RUST);
            continue;
        }
        b.cylinder(buffer(BEAM - 0.1), buffer(FACE + 0.25), 0.13, 12, FRAME);
        b.cylinder(buffer(FACE + 0.25), buffer(FACE + 0.05), 0.09, 12, STEEL);
        b.cylinder(buffer(FACE + 0.06), buffer(FACE), 0.23, 16, BLACK);
    }
    b.bar(at(-RAIL_CENTRE, RAIL_TOP + 0.3, -0.9), at(RAIL_CENTRE, RAIL_TOP + 0.3, -0.9), 0.10, frame);

    // The beam trains run up against, striped so that it can be seen from afar.
    const STRIPES: usize = 9;
    const WIDTH: f32 = 2.7;
    const PIECE: f32 = WIDTH / STRIPES as f32;
    let colors = if is_old { [TIMBER, TIMBER.lightened(0.08)] } else { [RED, WHITE] };
    for i in 0..STRIPES {
        let x = -WIDTH / 2.0 + (i as f32 + 0.5) * PIECE;
        b.block(at(x, BUFFER_HEIGHT, BEAM), vec3(PIECE, 0.38, 0.24), colors[i % 2]);
    }
    if is_old {
        // The old one has a painted board on top instead.
        b.bar(at(0.0, BUFFER_HEIGHT, BEAM), at(0.0, BUFFER_HEIGHT + 0.95, BEAM), 0.07, RUST);
        b.block(at(0.0, BUFFER_HEIGHT + 0.80, BEAM), vec3(0.95, 0.40, 0.04), WHITE);
        for side in [-0.33, 0.33] {
            b.block(at(side, BUFFER_HEIGHT + 0.80, BEAM), vec3(0.24, 0.40, 0.05), RED);
        }
    }
    b.build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::check_faces;

    #[test]
    fn it_ends_where_trains_have_to_stop() {
        for is_old in [false, true] {
            let shape = &model(is_old)[0].1;
            check_faces("buffer stop", shape);
            assert!((shape.bounds().max().z - BUFFER_STOP_REACH).abs() < 0.011);
        }
    }
}
