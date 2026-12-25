//! Plants one metre tall, in few faces, as thousands of them are seen at once. Their green parts are
//! white and get their colour with each plant.

use crate::model::{Model, Place};
use crate::model_builder::ModelBuilder;
use crate::tones::{Tones, linear};
use bevy::color::Color;
use glam::{Affine3A, Mat3, Vec3, vec3};
use sim::map::{Plant, PlantKind};
use sim::math::lerp;
use std::array::from_fn;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::LazyLock;

const BARK: Color = Color::srgb(0.34, 0.25, 0.18);
const BIRCH_BARK: Color = Color::srgb(0.86, 0.85, 0.80);

const KINDS: [PlantKind; 5] = [PlantKind::Spruce, PlantKind::Oak, PlantKind::Birch, PlantKind::Bush, PlantKind::Grass];

pub fn detailed(kind: PlantKind) -> &'static Model {
    static MODELS: LazyLock<[Model; 5]> = LazyLock::new(|| KINDS.map(build));
    &MODELS[kind as usize]
}

/// In even fewer faces, for when a whole wood is a few pixels wide.
pub fn simple(kind: PlantKind) -> &'static Model {
    static MODELS: LazyLock<[Model; 5]> = LazyLock::new(|| KINDS.map(build_simple));
    &MODELS[kind as usize]
}

/// A model in the shape and the colour of one plant.
pub fn place_of(plant: &Plant) -> Place {
    // A little wider or slimmer, each its own way.
    let wide = plant.size * (0.88 + 0.24 * plant.tone);
    let size = Mat3::from_diagonal(vec3(wide, plant.size, wide));
    let place = vec3(plant.place.x, 0.0, plant.place.y);
    let (dark, light) = tones_of(plant.kind);
    Place {
        at: Affine3A::from_mat3_translation(Mat3::from_rotation_y(plant.turn) * size, place),
        tint: linear(dark.toward(light, plant.tone)),
    }
}

/// The darkest and the lightest green of a kind.
fn tones_of(kind: PlantKind) -> (Color, Color) {
    match kind {
        PlantKind::Spruce => (Color::srgb(0.15, 0.27, 0.16), Color::srgb(0.24, 0.38, 0.20)),
        PlantKind::Oak => (Color::srgb(0.24, 0.40, 0.14), Color::srgb(0.40, 0.54, 0.20)),
        PlantKind::Birch => (Color::srgb(0.42, 0.55, 0.22), Color::srgb(0.56, 0.66, 0.28)),
        PlantKind::Bush => (Color::srgb(0.22, 0.37, 0.14), Color::srgb(0.40, 0.50, 0.21)),
        PlantKind::Grass => (Color::srgb(0.27, 0.42, 0.14), Color::srgb(0.50, 0.58, 0.24)),
    }
}

fn build(kind: PlantKind) -> Model {
    let mut b = ModelBuilder::new();
    match kind {
        PlantKind::Spruce => {
            trunk(&mut b, 0.022, 0.3, BARK);
            cone(&mut b, (0.10, 0.52), 0.21, 0.82, 0.0, 6);
            cone(&mut b, (0.33, 0.76), 0.165, 0.92, 0.5, 6);
            cone(&mut b, (0.57, 1.0), 0.115, 1.0, 0.0, 6);
        }
        PlantKind::Oak => {
            trunk(&mut b, 0.032, 0.42, BARK);
            crown(&mut b, vec3(0.0, 0.66, 0.0), vec3(0.33, 0.34, 0.31), 1.0, 0.2, 4, 6);
            crown(&mut b, vec3(0.17, 0.52, 0.08), vec3(0.21, 0.20, 0.21), 0.92, 1.1, 3, 6);
            crown(&mut b, vec3(-0.15, 0.56, -0.10), vec3(0.22, 0.22, 0.20), 0.95, 2.3, 3, 6);
        }
        PlantKind::Birch => {
            trunk(&mut b, 0.018, 0.5, BIRCH_BARK);
            crown(&mut b, vec3(0.0, 0.68, 0.0), vec3(0.19, 0.32, 0.19), 1.0, 0.4, 4, 6);
            crown(&mut b, vec3(0.06, 0.48, 0.04), vec3(0.17, 0.18, 0.16), 0.93, 1.7, 3, 6);
        }
        PlantKind::Bush => {
            crown(&mut b, vec3(0.0, 0.42, 0.0), vec3(0.62, 0.56, 0.56), 1.0, 0.0, 4, 6);
            crown(&mut b, vec3(0.45, 0.28, 0.2), vec3(0.42, 0.38, 0.40), 0.92, 0.9, 3, 6);
        }
        PlantKind::Grass => tuft(&mut b),
    }
    b.build()
}

fn build_simple(kind: PlantKind) -> Model {
    let mut b = ModelBuilder::new();
    match kind {
        PlantKind::Spruce => {
            cone(&mut b, (0.10, 0.72), 0.20, 0.86, 0.0, 4);
            cone(&mut b, (0.42, 1.0), 0.14, 0.96, 0.5, 4);
        }
        PlantKind::Oak => crown(&mut b, vec3(0.0, 0.62, 0.0), vec3(0.38, 0.38, 0.36), 0.97, 0.2, 3, 4),
        PlantKind::Birch => crown(&mut b, vec3(0.0, 0.65, 0.0), vec3(0.22, 0.35, 0.22), 0.97, 0.4, 3, 4),
        PlantKind::Bush => crown(&mut b, vec3(0.0, 0.40, 0.0), vec3(0.70, 0.56, 0.64), 0.97, 0.0, 3, 4),
        PlantKind::Grass => tuft(&mut b),
    }
    b.build()
}

fn white(brightness: f32) -> Color {
    Color::srgb(brightness, brightness, brightness)
}

/// On a level circle of so many metres.
fn round(angle: f32, radius: f32, up: f32) -> Vec3 {
    vec3(angle.cos() * radius, up, angle.sin() * radius)
}

fn trunk(b: &mut ModelBuilder, radius: f32, top: f32, color: Color) {
    for i in 0..4 {
        let (here, next) = (i as f32 * FRAC_PI_2, (i + 1) as f32 * FRAC_PI_2);
        let (foot, neck) = (radius * 1.3, radius * 0.8);
        let corners = [round(here, foot, 0.0), round(next, foot, 0.0), round(next, neck, top), round(here, neck, top)];
        b.face(corners, round(here, 1.0, 0.0) + round(next, 1.0, 0.0), color);
    }
}

fn cone(b: &mut ModelBuilder, (low, high): (f32, f32), radius: f32, brightness: f32, turn: f32, sides: i32) {
    let rim = |i: i32| round((i as f32 + turn) * TAU / sides as f32, radius, low);
    let tip = Vec3::Y * high;
    for i in 0..sides {
        let (here, next) = (rim(i), rim(i + 1));
        let brightness = brightness * if i % 2 == 0 { 1.0 } else { 0.94 };
        b.face([here, next, tip, tip], here + next, white(brightness));
    }
}

/// A lumpy ball of leaves.
fn crown(b: &mut ModelBuilder, centre: Vec3, size: Vec3, brightness: f32, turn: f32, rings: i32, sides: i32) {
    let point = |(ring, i): (i32, i32)| {
        let i = (i % sides) as f32;
        let (sin, cos) = (PI * ring as f32 / rings as f32).sin_cos();
        let around = (i + (ring % 2) as f32 * 0.5) * TAU / sides as f32 + turn;
        let lump = 1.0 + 0.10 * (i * 2.4 + ring as f32 * 1.7 + turn).sin();
        centre + round(around, sin * lump, -cos) * size
    };
    let mut triangle = |corners: [(i32, i32); 3], shade: f32| {
        let [p, q, r] = corners.map(point);
        b.face([p, q, r, r], (p + q + r) / 3.0 - centre, white(brightness * shade));
    };
    for i in 0..sides {
        // Darker below, where little light comes.
        triangle([(0, 0), (1, i), (1, i + 1)], 0.72);
        for ring in 1..rings - 1 {
            let shade = lerp(0.82, 1.0, ring as f32 / (rings - 1) as f32);
            // Every other ring is turned by half a side.
            let ahead = ring % 2;
            triangle([(ring, i), (ring, i + 1), (ring + 1, i + ahead)], shade);
            triangle([(ring, i + 1 - ahead), (ring + 1, i), (ring + 1, i + 1)], shade * 1.03);
        }
        triangle([(rings - 1, i), (rings - 1, i + 1), (rings, 0)], 1.0);
    }
}

fn tuft(b: &mut ModelBuilder) {
    const BLADES: usize = 5;
    let blades: [Vec3; BLADES] = from_fn(|i| round(i as f32 * TAU / BLADES as f32, 1.0, 0.0));
    for (i, way) in blades.into_iter().enumerate() {
        let side = way.cross(Vec3::Y) * 0.075;
        let root = way * 0.10;
        let tip = way * (0.38 + 0.12 * (i % 2) as f32) + Vec3::Y * (1.0 - 0.2 * (i % 3) as f32);
        // Lit like the ground, from both sides.
        for (face, brightness) in [(-1.0, 0.85), (1.0, 1.0)] {
            b.face([root - side, root + side, tip, tip], (Vec3::Y - way) * face, white(brightness));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::check_faces;
    use glam::Vec2;

    #[test]
    fn plants_are_a_metre_tall() {
        for (i, kind) in KINDS.into_iter().enumerate() {
            assert_eq!(kind as usize, i);
            for model in [detailed(kind), simple(kind)] {
                assert_eq!(model.len(), 1);
                let (name, shape) = (format!("{kind:?}"), &model[0].1);
                check_faces(&name, shape);
                let height = shape.bounds().max().y;
                assert!((0.93..=1.01).contains(&height), "{name} is {height} m tall");
            }
        }
    }

    #[test]
    fn the_far_look_takes_fewer_faces() {
        for kind in [PlantKind::Spruce, PlantKind::Oak, PlantKind::Birch, PlantKind::Bush] {
            assert!(simple(kind)[0].1.indices.len() * 2 < detailed(kind)[0].1.indices.len());
        }
    }

    #[test]
    fn a_plant_stands_where_it_grows() {
        let plant = Plant { kind: PlantKind::Oak, place: Vec2::new(5.0, -7.0), size: 9.0, turn: 1.0, tone: 0.5 };
        let at = place_of(&plant).at;
        assert_eq!(at.transform_point3(Vec3::ZERO), vec3(5.0, 0.0, -7.0));
        assert!((at.transform_point3(Vec3::Y).y - 9.0).abs() < 1e-4);
        assert!((at.transform_vector3(Vec3::X).length() - 9.0).abs() < 1e-4);
    }
}
