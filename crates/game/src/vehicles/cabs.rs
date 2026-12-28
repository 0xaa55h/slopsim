//! The insides of cabs, for looking out of them: walls with the openings of the windows and nothing
//! in the way of the view. The outer shell of a vehicle can only be seen from outside.

use super::{
    class_210, class_362, class_742, class_742_rebuilt, class_754, class_810, comfort_jet, regionova, traxx, vectron,
};
use crate::daylight::SKY;
use crate::model::Model;
use crate::model_builder::{ModelBuilder, at};
use crate::paint::Paint;
use crate::tones::{Tones, linear};
use bevy::color::Color;
use glam::{Affine3A, Quat, Vec2, Vec3, Vec4};
use sim::math::Rect;
use sim::trains::{Vehicle, every_vehicle};
use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

const FLOOR: f32 = 1.30;
const LINING: f32 = 0.06;
/// How many degrees the driver looks down.
const LOOKING_DOWN: f32 = 3.0;

const WALL: Color = Color::srgb(0.70, 0.71, 0.66);
const FRAME: Color = Color::srgb(0.45, 0.47, 0.46);
const RUBBER: Color = Color::srgb(0.10, 0.10, 0.11);
const BLIND: Color = Color::srgb(0.42, 0.45, 0.44);

/// How much of the sky's light comes in, and the lamp that stands for what comes in under the roof:
/// its height, how far it is before the back wall, its strength and its reach.
const FROM_SKY: f32 = 0.5;
const LAMP_HEIGHT: f32 = 3.25;
const LAMP_AHEAD: f32 = 0.6;
const LAMP_STRENGTH: f32 = 0.45;
const LAMP_REACH: f32 = 2.2;

/// What differs between the cabs of locomotives. Heights are above the rail top.
#[derive(Clone)]
struct CabShape {
    /// Half width and half length of the body at a height.
    shell_at: fn(f32) -> (f32, f32),
    /// Heights at which the shell bends.
    bends: Vec<f32>,
    ceiling: f32,
    back: f32,
    /// Openings as metres right and height, the left one first.
    windscreens: Vec<Rect>,
    /// Openings as metres from the middle of the locomotive and height.
    side_windows: Vec<Rect>,
    /// How far the driver's eyes are behind the windscreen: near enough for a wide view, and far
    /// enough for the window's edge to show around it.
    from_glass: f32,
}

/// The inside of a cab, placed like the body of its vehicle.
pub struct Cab {
    /// Its light is painted on, as the sun's shadows are too coarse for things this near.
    pub model: Model,
    /// Where the driver's eyes are, and which way they look.
    pub eye: Affine3A,
}

/// The cab at the front or the rear end of a vehicle, if there is one. It is built when it is
/// needed for the first time.
pub fn cab_of(vehicle: Vehicle, is_at_rear: bool) -> Option<&'static Cab> {
    type Ends = [OnceLock<Option<Cab>>; 2];
    static CABS: LazyLock<HashMap<&'static str, Ends>> =
        LazyLock::new(|| every_vehicle().map(|vehicle| (vehicle.icon, Ends::default())).collect());
    CABS[vehicle.icon][usize::from(is_at_rear)].get_or_init(|| shape_of(vehicle.icon, is_at_rear).map(build)).as_ref()
}

fn shape_of(icon: &str, is_at_rear: bool) -> Option<CabShape> {
    let rects = |openings: &[[f32; 4]]| openings.iter().map(|[x, y, w, h]| Rect::new(*x, *y, *w, *h)).collect();
    let shape =
        |shell_at, bends: &[f32], ceiling, back, windscreens: &[[f32; 4]], side_windows: &[[f32; 4]]| CabShape {
            shell_at,
            bends: bends.to_vec(),
            ceiling,
            back,
            windscreens: rects(windscreens),
            side_windows: rects(side_windows),
            from_glass: 0.65,
        };
    // A single cab has the front wall for one way and the back wall for the other.
    let either = |shape: CabShape, backwards: fn(f32) -> (f32, f32)| {
        if is_at_rear { shape.reversed(backwards) } else { shape }
    };
    Some(match icon {
        "362_original" | "362_cd" | "362_regiojet" | "163_green" | "163_cd" => shape(
            class_362::cab_at,
            &[class_362::WAIST, class_362::WALL_TOP],
            3.42,
            5.60,
            &[[-1.23, 2.68, 1.12, 0.65], [0.11, 2.68, 1.12, 0.65]],
            &[[6.23, 2.63, 0.42, 0.59], [7.04, 2.59, 0.38, 0.62]],
        ),
        "754_cd" | "754_white" => shape(
            class_754::cab_at,
            &[],
            3.52,
            5.78,
            &[[-1.21, 2.78, 1.15, 0.63], [0.06, 2.78, 1.15, 0.63]],
            &[[5.90, 2.79, 0.42, 0.58], [6.58, 2.79, 0.88, 0.58]],
        ),
        // Its only side windows are in the doors.
        "384_cd" | "193_cd" | "193_db" | "383_cdc" => shape(
            vectron::cab_at,
            &[2.36, 2.86, 3.16, vectron::WALL_TOP],
            3.48,
            6.20,
            &[[-1.0, 2.55, 0.96, 0.82], [0.04, 2.55, 0.96, 0.82]],
            &[[6.73, 2.525, 0.40, 0.60]],
        ),
        "388_cdc" | "388_regiojet" => shape(
            traxx::cab_at,
            &[traxx::LIP_BOTTOM, traxx::GLASS_BOTTOM, 2.64, 3.17, traxx::WALL_TOP],
            3.48,
            6.20,
            &[[-1.0, 2.55, 2.0, 0.74]],
            &[[7.33, 2.67, 0.50, 0.59]],
        ),
        "afmpz_cd" if !is_at_rear => shape(
            comfort_jet::cab_at,
            &comfort_jet::CAB_BENDS,
            3.44,
            10.75,
            &[[-1.05, 2.55, 1.00, 0.84], [0.05, 2.55, 1.00, 0.84]],
            &[[11.17, 2.45, 0.50, 0.63]],
        ),
        // With the hood between its windscreens.
        "742_red" => {
            let front = shape(
                |height| (class_742::cab_width(height), class_742::CAB_FRONT),
                &[],
                3.54,
                class_742::CAB_BACK,
                &[[-1.38, 2.72, 0.36, 0.76], [1.02, 2.72, 0.36, 0.76]],
                &[[2.49, 2.73, 0.52, 0.76], [3.10, 2.73, 0.49, 0.76], [3.68, 2.73, 0.52, 0.76]],
            );
            either(CabShape { from_glass: 0.30, ..front }, |height| {
                (class_742::cab_width(height), -class_742::CAB_BACK)
            })
        }
        "7427_cdc" => either(
            shape(
                |height| (class_742_rebuilt::cab_width(height), class_742_rebuilt::CAB_FRONT),
                &[class_742_rebuilt::WAIST],
                3.86,
                class_742_rebuilt::CAB_BACK,
                &[[-1.14, 3.42, 1.09, 0.40], [0.05, 3.42, 1.09, 0.40]],
                &[[2.05, 3.12, 0.62, 0.68], [2.79, 3.12, 0.62, 0.68], [3.53, 3.12, 0.62, 0.68]],
            ),
            |height| (class_742_rebuilt::cab_width(height), -class_742_rebuilt::CAB_BACK),
        ),
        // In the middle of the locomotive, so the same for both ways.
        "210_cdc" | "210_red" | "111_cdc" => shape(
            class_210::cab_at,
            &[class_210::WAIST],
            3.76,
            -1.18,
            &[[-1.14, 3.04, 1.08, 0.60], [0.06, 3.04, 1.08, 0.60]],
            &[[-1.06, 3.04, 0.30, 0.56], [-0.60, 3.04, 0.42, 0.54], [0.02, 3.04, 0.50, 0.58], [0.60, 3.04, 0.46, 0.58]],
        ),
        "810_cd" => shape(
            class_810::cab_at,
            &[1.95],
            3.02,
            5.45,
            &[[-1.30, 2.04, 1.21, 0.89], [0.09, 2.04, 1.21, 0.89]],
            &[[5.60, 2.06, 0.40, 0.88]],
        ),
        _ if regionova::has_cab(icon, is_at_rear) => shape(
            regionova::cab_at,
            &[2.05, 2.60],
            3.04,
            5.40,
            // The driver sits in the middle.
            &[[-1.05, 2.15, 2.10, 0.84]],
            &[[5.58, 2.02, 0.36, 0.86]],
        ),
        _ => return None,
    })
}

impl CabShape {
    /// The same cab for someone who drives the other way.
    fn reversed(self, shell_at: fn(f32) -> (f32, f32)) -> Self {
        let mirrored = |window: &Rect| Rect { position: Vec2::new(-window.end().x, window.position.y), ..*window };
        Self {
            shell_at,
            back: -(self.shell_at)(self.ceiling).1,
            side_windows: self.side_windows.iter().map(mirrored).collect(),
            ..self
        }
    }

    fn width_at(&self, height: f32) -> f32 {
        (self.shell_at)(height).0
    }

    fn length_at(&self, height: f32) -> f32 {
        (self.shell_at)(height).1
    }

    /// Behind the right windscreen or the only one.
    fn eye(&self) -> Affine3A {
        let glass = self.windscreens[self.windscreens.len() - 1].center();
        Affine3A::from_rotation_translation(
            Quat::from_rotation_x(-LOOKING_DOWN.to_radians()),
            at(glass.x, glass.y, self.length_at(glass.y) - self.from_glass),
        )
    }
}

fn build(shape: CabShape) -> Cab {
    let mut model = ModelBuilder::make(|b| add_walls(b, &shape));
    let lamp = at(0.0, LAMP_HEIGHT, shape.back + LAMP_AHEAD);
    for (paint, part) in &mut model {
        *paint = Paint::Glowing;
        for ((color, place), normal) in part.colors.iter_mut().zip(&part.vertices).zip(&part.normals) {
            *color *= light_at(*place, *normal, lamp);
        }
    }
    Cab { model, eye: shape.eye() }
}

/// What a surface inside gives back of its colour.
fn light_at(place: Vec3, normal: Vec3, lamp: Vec3) -> Vec4 {
    let away = lamp.distance(place).max(0.05);
    let fades = (1.0 - (away / LAMP_REACH).powi(4)).max(0.0).powi(2) / away;
    let from_lamp = (lamp - place).normalize_or_zero().dot(normal).max(0.0) * fades * LAMP_STRENGTH;
    (linear(SKY) * FROM_SKY + from_lamp).with_w(1.0)
}

fn add_walls(b: &mut ModelBuilder, shape: &CabShape) {
    let CabShape { ceiling: top, back, .. } = *shape;
    let heights = shape.bends.iter().copied().chain([FLOOR, top]);
    let longest = heights.map(|height| shape.length_at(height)).fold(f32::NEG_INFINITY, f32::max);
    add_wall(b, shape, (-1.41, 1.41), &shape.windscreens, at(0.0, 0.0, -1.0), &|across, up, inset| {
        let wide = shape.width_at(up);
        at(across.clamp(-wide, wide), up, shape.length_at(up) - inset)
    });
    for side in [-1.0, 1.0] {
        add_wall(b, shape, (back, longest), &shape.side_windows, at(-side, 0.0, 0.0), &|along, up, inset| {
            // The end leans back, so the walls are shorter higher up.
            at(side * (shape.width_at(up) - inset), up, along.min(shape.length_at(up)))
        });
    }

    const WIDE: f32 = 1.45;
    let half = shape.width_at(top).min(WIDE);
    let front = shape.length_at(top);
    let level =
        |half: f32, up: f32| [at(-half, up, back), at(half, up, back), at(half, up, front), at(-half, up, front)];
    b.face(level(half, top), Vec3::NEG_Y, WALL.lightened(0.25));
    b.face(level(WIDE, FLOOR), Vec3::Y, RUBBER);
    let behind = [at(-WIDE, FLOOR, back), at(WIDE, FLOOR, back), at(half, top, back), at(-half, top, back)];
    b.face(behind, at(0.0, 0.0, 1.0), WALL);
    // Rolled-up blinds over the windscreens.
    for side in [-1.0, 1.0] {
        let end = |across: f32| at(side * across, top - 0.06, front - 0.12);
        b.cylinder(end(0.12), end(1.22), 0.03, 12, BLIND);
    }
}

/// Everything at which a wall is cut, from one end to the other.
fn cuts(first: f32, last: f32, more: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut cuts: Vec<f32> = more.chain([first, last]).filter(|cut| (first..=last).contains(cut)).collect();
    cuts.sort_by(f32::total_cmp);
    cuts.dedup();
    cuts
}

/// A lined wall with openings. Its points are given by a place along it, a height and how far inside
/// the shell they are.
fn add_wall(
    b: &mut ModelBuilder,
    shape: &CabShape,
    (from, to): (f32, f32),
    openings: &[Rect],
    inward: Vec3,
    place: &dyn Fn(f32, f32, f32) -> Vec3,
) {
    let along = cuts(from, to, openings.iter().flat_map(|o| [o.position.x, o.end().x]));
    let edges = openings.iter().flat_map(|o| [o.position.y, o.end().y]);
    let heights = cuts(FLOOR, shape.ceiling, edges.chain(shape.bends.iter().copied()));
    for x in along.windows(2) {
        for y in heights.windows(2) {
            let middle = Vec2::new(x[0] + x[1], y[0] + y[1]) / 2.0;
            let corners = [(x[0], y[0]), (x[1], y[0]), (x[1], y[1]), (x[0], y[1])].map(|(x, y)| place(x, y, LINING));
            // Where the end leans back, nothing is left of the last piece higher up.
            let is_there = (corners[2] - corners[0]).cross(corners[3] - corners[1]).length() > 1e-5;
            if is_there && !openings.iter().any(|opening| opening.contains(middle)) {
                b.face(corners, inward, WALL);
            }
        }
    }

    for opening in openings {
        let (low, high) = (opening.position, opening.end());
        let corners = [low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)];
        let centre = place(opening.center().x, opening.center().y, LINING / 2.0);
        for (i, a) in corners.into_iter().enumerate() {
            let c = corners[(i + 1) % 4];
            let middle = (a + c) / 2.0;
            let side = place(middle.x, middle.y, LINING / 2.0);
            let frame = [place(a.x, a.y, 0.0), place(c.x, c.y, 0.0), place(c.x, c.y, LINING), place(a.x, a.y, LINING)];
            b.face(frame, centre - side, FRAME);
            // Rubber around the glass.
            b.bar(place(a.x, a.y, 0.01), place(c.x, c.y, 0.01), 0.022, RUBBER);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::check_faces;

    #[test]
    fn drivers_look_out_through_a_window() {
        for vehicle in every_vehicle() {
            for is_at_rear in [false, true] {
                let Some(shape) = shape_of(vehicle.icon, is_at_rear) else { continue };
                let cab = cab_of(vehicle, is_at_rear).expect("it has a shape");
                for (_, part) in &cab.model {
                    check_faces(&format!("cab of {}", vehicle.icon), part);
                }
                let eye = cab.eye.translation;
                let ahead = -eye.z;
                assert!(ahead > shape.back && ahead < shape.length_at(eye.y), "{}: {eye}", vehicle.icon);
                assert!(shape.windscreens.iter().any(|w| w.contains(Vec2::new(eye.x, eye.y))), "{}", vehicle.icon);
            }
        }
    }

    #[test]
    fn whatever_drives_has_a_cab() {
        for vehicle in every_vehicle().filter(|vehicle| vehicle.is_powered()) {
            assert!([false, true].into_iter().any(|end| cab_of(vehicle, end).is_some()), "{}", vehicle.icon);
        }
        for icon in ["bpee_cd", "bmpz_cd", "eas_cdc", "010_cd"] {
            assert!(shape_of(icon, false).is_none(), "{icon}");
        }
    }
}
