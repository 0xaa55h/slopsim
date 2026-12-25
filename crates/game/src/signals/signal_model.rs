//! One signal: mast, head and lights, drawn larger than life to stay readable. Local -Z is the
//! direction of trains, so the lights face +Z and the track is towards -X. Lights and numbers can
//! only be seen from the front. Sizes in here are before the whole is scaled by its size.

use crate::lettering::Style;
use crate::model::{Model, Shape};
use crate::model_builder::{ModelBuilder, facing, moved, rounded, rounded_rect};
use crate::paint::Paint;
use crate::tones::linear;
use bevy::color::Color;
use glam::{Affine3A, Vec2, Vec3, Vec4};
use sim::math::lerp;
use sim::signals::{Lamp, SignalAspect, SignalType};
use sim::tracks::overhead::SignalMount;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::{LazyLock, Mutex};

const LAMP_SPACING: f32 = 0.62;
const HEAD_WIDTH: f32 = 0.85;
const HEAD_DEPTH: f32 = 0.26;
const FRONT: f32 = HEAD_DEPTH / 2.0 + 0.02;
const HOOD_LENGTH: f32 = 0.5;
/// Tall masts stand behind their heads.
pub const MAST_DEPTH: f32 = -0.5;
/// From a beam's face to the middle of a head that hangs from it.
pub const HANGER_DEPTH: f32 = 0.35;
const MAST_RADIUS: f32 = 0.12;
const USUAL_SIZE: f32 = 0.8;
/// With less room above than this, main signals are dwarf signals.
const ROOM_FOR_MAST: f32 = 5.0;
/// Where the heads of dwarf signals begin: right on their foot.
const DWARF_HEAD: f32 = 0.3;

const BLACK: Color = Color::srgb(0.06, 0.06, 0.07);
const HOOD: Color = Color::srgb(0.11, 0.11, 0.12);
const GLASS: Color = Color::srgb(0.2, 0.22, 0.24);
const GREY: Color = Color::srgb(0.52, 0.56, 0.59);
const CONCRETE: Color = Color::srgb(0.66, 0.66, 0.63);
const MAST_RED: Color = Color::srgb(0.82, 0.1, 0.1);
const MAST_WHITE: Color = Color::srgb(0.95, 0.95, 0.95);
const BOARD_YELLOW: Color = Color::srgb(1.0, 0.8, 0.05);
const PLATE_BLUE: Color = Color::srgb(0.1, 0.25, 0.75);

const YELLOW_LIGHT: Color = Color::srgb(1.0, 0.78, 0.1);
const GREEN_LIGHT: Color = Color::srgb(0.15, 1.0, 0.35);
const RED_LIGHT: Color = Color::srgb(1.0, 0.12, 0.1);
const WHITE_LIGHT: Color = Color::srgb(1.0, 1.0, 0.95);
const BLUE_LIGHT: Color = Color::srgb(0.25, 0.45, 1.0);

/// Everything that decides what a signal looks like, but for its lights.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SignalLook {
    kind: SignalType,
    /// Only for boards that show it all the time.
    speed: i32,
    mount: SignalMount,
    is_low: bool,
    /// A main signal for the other direction stands at the same place.
    is_faced: bool,
}

/// A lamp and what it shows.
type Light = (Color, fn(&SignalAspect) -> Lamp);

const YELLOW: Light = (YELLOW_LIGHT, |a| a.upper_yellow);
const GREEN: Light = (GREEN_LIGHT, |a| a.green);
const RED: Light = (RED_LIGHT, |a| a.red);
const WHITE: Light = (WHITE_LIGHT, |a| a.white);
const LOWER_YELLOW: Light = (YELLOW_LIGHT, |a| a.lower_yellow);
const BLUE: Light = (BLUE_LIGHT, |a| a.blue);

/// Room for a name.
#[derive(Clone, Copy)]
struct Plate {
    /// Its middle, facing whoever reads it.
    place: Affine3A,
    size: Vec2,
    color: Color,
}

/// A signal without its lights being lit.
pub struct SignalModel {
    pub mount: SignalMount,
    /// The height of its highest solid part, as if it stood on the ground at full size.
    pub top: f32,
    pub solid: Model,
    /// The number above a main head needs room too.
    highest: f32,
    /// Height, colour and what it shows for every lamp.
    lamps: Vec<(f32, Light)>,
    /// Where its name is written.
    plates: Vec<Plate>,
    /// Where a main head begins and ends, which has speeds below its lamps.
    main_head: Option<(f32, f32)>,
}

impl SignalLook {
    /// `room` is metres up to a roof above it, if there is one.
    pub fn new(kind: SignalType, speed: i32, mount: SignalMount, room: Option<f32>, is_faced: bool) -> Self {
        Self {
            kind,
            speed: if kind.is_speed_board() { speed } else { 0 },
            mount,
            is_low: mount == SignalMount::Ground && room.is_some_and(|room| room < ROOM_FOR_MAST),
            is_faced: is_faced && kind == SignalType::Entry,
        }
    }

    /// Built once for all signals that look the same.
    pub fn model(self) -> &'static SignalModel {
        static MODELS: LazyLock<Mutex<HashMap<SignalLook, &'static SignalModel>>> = LazyLock::new(Mutex::default);
        MODELS.lock().unwrap().entry(self).or_insert_with(|| Box::leak(Box::new(Builder::build(self))))
    }

    /// Its name on all of its plates, or none if it has no plates.
    pub fn lettering(self, name: &str) -> Option<&'static Model> {
        type Known = HashMap<(SignalLook, String), &'static Model>;
        static MODELS: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);
        let plates = &self.model().plates;
        if plates.is_empty() || name.is_empty() {
            return None;
        }
        let mut models = MODELS.lock().unwrap();
        Some(models.entry((self, name.to_owned())).or_insert_with(|| {
            let mut b = ModelBuilder::new();
            for Plate { place, size, color } in plates {
                b.write_within(*place, name, size.x * 0.88, size.y * 1.05, *color, Style::USUAL);
            }
            Box::leak(Box::new(b.build()))
        }))
    }

    /// The lights that are lit, or none if it is dark.
    pub fn lights(self, aspect: &SignalAspect) -> Option<&'static Model> {
        type Known = HashMap<(SignalLook, SignalAspect), &'static Model>;
        static MODELS: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);
        let model = self.model();
        let mut models = MODELS.lock().unwrap();
        let lights = models.entry((self, *aspect)).or_insert_with(|| Box::leak(Box::new(model.build_lights(aspect))));
        Some(*lights).filter(|lights| !lights.is_empty())
    }
}

impl SignalModel {
    /// What it has to be scaled by.
    pub fn size(&self, room: Option<f32>) -> f32 {
        match room {
            Some(room) if self.mount == SignalMount::Ground => USUAL_SIZE.min(room / self.highest),
            _ => USUAL_SIZE,
        }
    }

    fn build_lights(&self, aspect: &SignalAspect) -> Model {
        let mut lights = Lights::default();
        for (height, (color, read)) in &self.lamps {
            lights.add_lamp(*height, *color, read(aspect));
        }
        let mut b = ModelBuilder::new();
        if let Some((bottom, top)) = self.main_head {
            let color = if aspect.speed == 60 { YELLOW_LIGHT } else { GREEN_LIGHT };
            let stripes = match aspect.speed {
                100 => 2,
                60 | 80 => 1,
                _ => 0,
            };
            for i in 0..stripes {
                glowing_block(
                    &mut b,
                    Vec3::new(0.0, bottom + 0.48 - i as f32 * 0.25, FRONT),
                    Vec3::new(0.62, 0.13, 0.06),
                    color,
                );
            }
            if matches!(aspect.speed, 30 | 50 | 70 | 90 | 110 | 120) {
                number(&mut b, &(aspect.speed / 10).to_string(), bottom + 0.37, WHITE_LIGHT, 0.01);
            }
            if aspect.expect_120 {
                number(&mut b, "12", top + 0.3, YELLOW_LIGHT, 0.01);
            }
        }
        lights.build(b.build())
    }
}

/// Lights by how they flash.
#[derive(Default)]
struct Lights {
    lenses: [Shape; 3],
    halos: [Shape; 3],
}

impl Lights {
    fn add_lamp(&mut self, height: f32, color: Color, lamp: Lamp) {
        let flashing = match lamp {
            Lamp::Off => return,
            Lamp::On => 0,
            Lamp::Slow => 1,
            Lamp::Fast => 2,
        };
        // The lens bulges out of the front only. The halo is a flat glow, invisible from behind. It
        // hangs before the hood, which hides the lens from cameras above.
        add_ball(&mut self.lenses[flashing], Vec3::new(0.0, height, FRONT - 0.03), 0.21, linear(color));
        let halo = &mut self.halos[flashing];
        let first = halo.vertices.len() as u32;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            halo.vertices.push(Vec3::new(x * 0.9, height + y * 0.9, FRONT + HOOD_LENGTH + 0.03));
            halo.uvs.push(Vec2::new(0.5 + x / 2.0, 0.5 - y / 2.0));
            halo.normals.push(Vec3::Z);
            halo.colors.push(linear(color));
        }
        halo.fan(first, 4);
    }

    fn build(self, mut model: Model) -> Model {
        let [steady, slow, fast] = self.lenses;
        if let Some((_, glowing)) = model.iter_mut().find(|(paint, _)| *paint == Paint::Glowing) {
            glowing.append(steady);
        } else {
            model.push((Paint::Glowing, steady));
        }
        model.extend([(Paint::SlowLens, slow), (Paint::FastLens, fast)]);
        model.extend([Paint::Halo, Paint::SlowHalo, Paint::FastHalo].into_iter().zip(self.halos));
        model.retain(|(_, shape)| !shape.is_empty());
        model
    }
}

fn add_ball(shape: &mut Shape, centre: Vec3, radius: f32, color: Vec4) {
    const SIDES: u32 = 12;
    const RINGS: u32 = 7;
    let first = shape.vertices.len() as u32;
    for ring in 0..=RINGS {
        for side in 0..=SIDES {
            let (up, across) = (PI * ring as f32 / RINGS as f32).sin_cos();
            let (sin, cos) = (TAU * side as f32 / SIDES as f32).sin_cos();
            let normal = Vec3::new(up * sin, across, up * cos);
            shape.vertices.push(centre + normal * radius);
            shape.normals.push(normal);
            shape.colors.push(color);
        }
    }
    for ring in 0..RINGS {
        for side in 0..SIDES {
            let at = |ring: u32, side: u32| first + ring * (SIDES + 1) + side;
            let [a, b, c, d] = [at(ring, side), at(ring + 1, side), at(ring + 1, side + 1), at(ring, side + 1)];
            if ring > 0 {
                shape.indices.extend([a, b, d]);
            }
            if ring + 1 < RINGS {
                shape.indices.extend([b, c, d]);
            }
        }
    }
}

fn glowing_block(b: &mut ModelBuilder, centre: Vec3, size: Vec3, color: Color) {
    let half = size / 2.0;
    let front = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let at = |(x, y): (f32, f32), z: f32| centre + Vec3::new(x, y, z) * half;
    b.glowing_face(front.map(|corner| at(corner, 1.0)), Vec3::Z, color);
    for i in 0..4 {
        let (from, to) = (front[i], front[(i + 1) % 4]);
        let outward = Vec3::new(from.0 + to.0, from.1 + to.1, 0.0);
        b.glowing_face([at(from, -1.0), at(to, -1.0), at(to, 1.0), at(from, 1.0)], outward, color);
    }
}

/// Letters are given 64 pixels of so many metres each.
fn number(b: &mut ModelBuilder, text: &str, height: f32, color: Color, pixel: f32) {
    b.write(facing(Vec3::new(0.0, height, FRONT + 0.06), 0.0), text, 64.0 * pixel, color, Style::USUAL);
}

struct Builder {
    solid: ModelBuilder,
    mount: SignalMount,
    bottom: f32,
    top: f32,
    lamps: Vec<(f32, Light)>,
    plates: Vec<Plate>,
    main_head: Option<(f32, f32)>,
}

impl Builder {
    fn build(look: SignalLook) -> SignalModel {
        let SignalLook { kind, speed, mount, is_low, is_faced } = look;
        let mut b = Self {
            solid: ModelBuilder::new(),
            mount,
            bottom: f32::INFINITY,
            top: 0.0,
            lamps: Vec::new(),
            plates: Vec::new(),
            main_head: None,
        };
        let head = if is_low { DWARF_HEAD } else { 3.4 };
        match kind {
            SignalType::Entry => {
                let top = b.add_main_head(head);
                if is_low {
                    b.add_dwarf_foot(MAST_RED);
                } else {
                    b.add_mast(head, top);
                    b.add_name_plate(head, MAST_RED);
                    // From behind it marks the end of the station.
                    let back = if is_faced { GREY } else { BOARD_YELLOW };
                    b.add_bands(MAST_DEPTH, 0.75, 2.85, back, &[(0.5, MAST_RED), (0.5, MAST_WHITE)]);
                }
            }
            SignalType::Exit | SignalType::Route => {
                // Also valid for shunting: white bands are half as long as the red.
                let top = b.add_main_head(head);
                if is_low {
                    b.add_dwarf_foot(MAST_RED);
                } else {
                    b.add_mast(head, top);
                    b.add_name_plate(head, MAST_RED);
                    let (red, white) = ((0.25, MAST_RED), (0.125, MAST_WHITE));
                    b.add_bands(MAST_DEPTH, 0.75, 2.85, GREY, &[red, white, red, white, red]);
                }
            }
            SignalType::Block => {
                let top = b.add_head(head, 0.0, &[YELLOW, GREEN, RED, WHITE]);
                if is_low {
                    b.add_dwarf_foot(MAST_WHITE);
                } else {
                    b.add_mast(head, top);
                    b.add_name_plate(head, MAST_WHITE);
                    b.add_bands(MAST_DEPTH, 0.75, 2.85, GREY, &[(1.0, MAST_WHITE)]);
                }
            }
            SignalType::Distant => {
                let raised = if is_low { 2.2 } else { 3.0 };
                let top = b.add_head(raised, 0.0, &[YELLOW, GREEN]);
                b.add_mast(raised, top);
                let depth = if mount == SignalMount::Ground { MAST_DEPTH + MAST_RADIUS + 0.02 } else { 0.0 };
                b.add_crossed_plate(raised - 0.8, depth);
            }
            SignalType::Repeater => {
                let bottom = if is_low { head } else { 3.0 };
                let top = b.add_head(bottom, 0.0, &[YELLOW, GREEN, WHITE]);
                if is_low {
                    b.add_foot(0.0);
                } else {
                    b.add_mast(bottom, top);
                }
            }
            SignalType::Shunting => {
                b.add_head(DWARF_HEAD, 0.0, &[WHITE, BLUE]);
                if mount == SignalMount::Ground {
                    // A dwarf signal, which has no bands (SŽ D1, article 214).
                    b.add_dwarf_foot(PLATE_BLUE);
                } else {
                    b.add_bands(0.0, 0.0, 0.0, GREY, &[(0.5, PLATE_BLUE), (0.5, MAST_WHITE)]);
                }
            }
            SignalType::EtcsStop => b.add_marker(PLATE_BLUE, YELLOW_LIGHT, Some(MAST_RED), &[BLUE, WHITE]),
            SignalType::EtcsBlock => b.add_marker(PLATE_BLUE, YELLOW_LIGHT, Some(MAST_WHITE), &[BLUE]),
            SignalType::EtcsLocation => b.add_marker(MAST_WHITE, BLACK, None, &[]),
            SignalType::SpeedBoard => {
                b.add_post(2.7);
                b.add_board(Vec2::new(0.0, 2.3), Vec2::new(1.9, 1.2), FRONT - 0.03, BLACK);
                b.add_board(Vec2::new(0.0, 2.3), Vec2::new(1.78, 1.08), FRONT, MAST_WHITE);
                number(&mut b.solid, &speed.to_string(), 2.3, BLACK, 0.013);
            }
            SignalType::SpeedWarning => {
                b.add_post(2.7);
                b.add_triangle(2.1, FRONT - 0.03, BLACK);
                b.add_triangle(1.9, FRONT, BOARD_YELLOW);
                number(&mut b.solid, &(speed / 10).to_string(), 2.55, BLACK, 0.012);
            }
        }
        if mount != SignalMount::Ground {
            b.hold();
        }
        SignalModel {
            mount,
            top: b.top,
            solid: b.solid.build(),
            highest: b.top + if b.main_head.is_some() { 0.65 } else { 0.1 },
            lamps: b.lamps,
            plates: b.plates,
            main_head: b.main_head,
        }
    }

    /// The head of signals that also show speeds. Returns the height of its top.
    fn add_main_head(&mut self, bottom: f32) -> f32 {
        const STRIPE_ROOM: f32 = 0.7;
        let top = self.add_head(bottom, STRIPE_ROOM, &[YELLOW, GREEN, RED, WHITE, LOWER_YELLOW]);
        self.main_head = Some((bottom, top));
        top
    }

    /// A head with lights listed from the top. Returns the height of its top.
    fn add_head(&mut self, bottom: f32, room_below: f32, lamps: &[Light]) -> f32 {
        let height = lamps.len() as f32 * LAMP_SPACING + 0.2 + room_below;
        self.include(bottom, bottom + height);
        let middle = Vec2::new(0.0, bottom + height / 2.0);
        let front = rounded_rect(0.3, middle, Vec2::new(HEAD_WIDTH, height));
        self.solid.slab(&front, -HEAD_DEPTH / 2.0, HEAD_DEPTH / 2.0, BLACK);
        // The housing behind is a little smaller.
        let housing = rounded_rect(0.24, middle, Vec2::new(HEAD_WIDTH - 0.16, height - 0.16));
        self.solid.slab(&housing, -HEAD_DEPTH / 2.0 - 0.1, 0.0, HOOD);
        for (i, &light) in lamps.iter().enumerate() {
            let at = bottom + height - 0.1 - (i as f32 + 0.5) * LAMP_SPACING;
            self.add_hood(at);
            let lamp = Vec3::new(0.0, at, 0.0);
            self.solid.tipped_cylinder(lamp, lamp.with_z(FRONT), 0.21, 12, BLACK, GLASS, false);
            self.lamps.push((at, light));
        }
        bottom + height
    }

    /// Keeps rain and sun off a lens: a tube open at the bottom, longest at the top.
    fn add_hood(&mut self, height: f32) {
        const PIECES: usize = 10;
        const OUTER: f32 = 0.29;
        const INNER: f32 = 0.255;
        const OPEN_FROM: f32 = -0.45;
        let edge = |i: usize, radius: f32, is_far: bool| {
            let angle = lerp(OPEN_FROM, PI - OPEN_FROM, i as f32 / PIECES as f32);
            let length = if is_far { lerp(0.16, HOOD_LENGTH, angle.sin().max(0.0)) } else { 0.0 };
            // It droops a little, so that water runs off.
            let y = height + angle.sin() * radius - length * 0.08;
            Vec3::new(angle.cos() * radius, y, HEAD_DEPTH / 2.0 + length)
        };
        for i in 0..PIECES {
            let piece = |a: (f32, bool), b: (f32, bool)| {
                [edge(i, a.0, a.1), edge(i + 1, a.0, a.1), edge(i + 1, b.0, b.1), edge(i, b.0, b.1)]
            };
            let outward = edge(i, OUTER, false) + edge(i + 1, OUTER, false) - Vec3::new(0.0, 2.0 * height, HEAD_DEPTH);
            self.solid.face(piece((OUTER, false), (OUTER, true)), outward, HOOD);
            self.solid.face(piece((INNER, false), (INNER, true)), -outward, BLACK);
            self.solid.face(piece((OUTER, true), (INNER, true)), Vec3::Z, HOOD);
        }
    }

    /// A tall mast with rungs. An arm holds the head from below, a bent pipe from above.
    fn add_mast(&mut self, head_bottom: f32, head_top: f32) {
        if self.mount != SignalMount::Ground {
            return;
        }
        let at = |height: f32, depth: f32| Vec3::new(0.0, height, depth);
        let on = |height: f32| at(height, MAST_DEPTH);
        let collar = head_bottom + 0.75;
        self.add_foot(MAST_DEPTH);
        let b = &mut self.solid;
        b.cylinder(on(0.0), on(collar), MAST_RADIUS, 12, GREY);
        b.cylinder(on(collar - 0.12), on(collar + 0.06), MAST_RADIUS + 0.05, 12, GREY);
        let mut height = 0.8;
        while height < collar - 0.2 {
            b.bar(on(height) - Vec3::X * 0.3, on(height) + Vec3::X * 0.3, 0.045, GREY);
            height += 0.38;
        }
        b.bar(on(head_bottom + 0.3), at(head_bottom + 0.3, 0.0), 0.14, GREY);

        const PIPE: f32 = 0.055;
        const BEND: f32 = 0.26;
        let over = head_top + 0.04;
        let mut last = on(over - BEND);
        b.cylinder(on(collar), last, PIPE, 8, GREY);
        for i in 1..=4 {
            let (sin, cos) = (FRAC_PI_2 * i as f32 / 4.0).sin_cos();
            let next = at(over - BEND + sin * BEND, MAST_DEPTH + (1.0 - cos) * BEND);
            b.cylinder(last, next, PIPE, 8, GREY);
            last = next;
        }
        b.cylinder(last, at(head_top - 0.03, 0.0), PIPE, 8, GREY);
    }

    /// A plain mast right behind what it carries.
    fn add_post(&mut self, height: f32) {
        if self.mount == SignalMount::Ground {
            self.add_foot(0.0);
            self.solid.cylinder(Vec3::ZERO, Vec3::Y * height, 0.09, 12, GREY);
        }
    }

    fn add_foot(&mut self, depth: f32) {
        self.solid.block(Vec3::new(0.0, 0.12, depth), Vec3::new(0.75, 0.3, 0.6), CONCRETE);
        self.solid.cylinder(Vec3::new(0.0, 0.27, depth), Vec3::new(0.0, 0.42, depth), 0.17, 12, GREY);
    }

    /// The foot a head stands on without a mast, with plates for its name on the front and the back.
    fn add_dwarf_foot(&mut self, color: Color) {
        self.solid.block(Vec3::new(0.0, DWARF_HEAD / 2.0, -0.03), Vec3::new(0.95, DWARF_HEAD, 0.62), CONCRETE);
        let front = rounded_rect(0.04, Vec2::new(0.0, DWARF_HEAD / 2.0), Vec2::new(0.62, 0.22));
        self.solid.slab(&front, 0.27, 0.31, color);
        self.name_here(Vec3::new(0.0, DWARF_HEAD / 2.0, 0.31), 0.0, Vec2::new(0.62, 0.22), color);
        let housing = -HEAD_DEPTH / 2.0 - 0.1;
        self.solid.block(Vec3::new(0.0, DWARF_HEAD + 0.5, housing - 0.015), Vec3::new(0.5, 0.3, 0.05), color);
        self.name_here(Vec3::new(0.0, DWARF_HEAD + 0.5, housing - 0.04), PI, Vec2::new(0.5, 0.3), color);
    }

    /// The board that tells what a signal at stop means, beside the mast, or beside the head of one
    /// without a mast. Its bands are given from the bottom as shares of its height.
    fn add_bands(&mut self, mast: f32, mut bottom: f32, mut top: f32, back: Color, bands: &[(f32, Color)]) {
        // A lattice mast is thicker.
        let mut depth = if self.mount == SignalMount::Pole { MAST_DEPTH + 0.30 } else { mast + MAST_RADIUS + 0.05 };
        let mut side = -0.2;
        if self.mount == SignalMount::Beam {
            (bottom, top, depth, side) = (self.bottom + 0.1, self.top - 0.1, 0.0, HEAD_WIDTH / 2.0 + 0.2);
            let middle = (bottom + top) / 2.0;
            self.solid.bar(Vec3::new(0.0, middle, -0.05), Vec3::new(side, middle, -0.05), 0.06, GREY);
        }
        let height = top - bottom;
        let middle = (bottom + top) / 2.0;
        self.solid.block(Vec3::new(side, middle, depth - 0.045), Vec3::new(0.26, height, 0.03), back);
        for (share, color) in bands {
            let length = share * height;
            self.solid.block(Vec3::new(side, bottom + length / 2.0, depth), Vec3::new(0.26, length, 0.06), *color);
            bottom += length;
        }
    }

    /// An ETCS board. Those that stop trains have a plate right above, and lights on top.
    fn add_marker(&mut self, board: Color, arrow: Color, plate: Option<Color>, lamps: &[Light]) {
        const MIDDLE: f32 = 2.0;
        self.add_post(if plate.is_none() { 2.4 } else { 3.5 });
        self.add_board(Vec2::new(0.0, MIDDLE), Vec2::splat(1.5), FRONT, MAST_WHITE);
        self.add_board(Vec2::new(0.0, MIDDLE), Vec2::splat(1.38), FRONT + 0.02, board);
        // The arrow points at the track.
        self.solid.block(Vec3::new(0.27, MIDDLE, FRONT + 0.05), Vec3::new(0.55, 0.32, 0.1), arrow);
        let tip = [Vec2::new(-0.545, MIDDLE), Vec2::new(0.005, MIDDLE - 0.475), Vec2::new(0.005, MIDDLE + 0.475)];
        self.add_slab(&rounded(0.02, &tip), FRONT + 0.05, arrow);
        if let Some(color) = plate {
            self.add_board(Vec2::new(0.0, MIDDLE + 1.0), Vec2::new(1.5, 0.46), FRONT, color);
            self.name_here(Vec3::new(0.0, MIDDLE + 1.0, FRONT + 0.04), 0.0, Vec2::new(1.4, 0.4), color);
            self.add_head(MIDDLE + 1.28, 0.0, lamps);
        }
    }

    /// The name goes on a plate of this colour, whose front is there.
    fn name_here(&mut self, place: Vec3, turn: f32, size: Vec2, plate: Color) {
        let color = if plate == MAST_WHITE { BLACK } else { MAST_WHITE };
        self.plates.push(Plate { place: moved(facing(place, turn), 0.0, 0.0, 0.01), size, color });
    }

    /// Hangs from the head.
    fn add_name_plate(&mut self, head_bottom: f32, color: Color) {
        let plate = rounded_rect(0.05, Vec2::new(0.0, head_bottom - 0.14), Vec2::new(0.62, 0.34));
        self.solid.slab(&plate, -0.03, 0.03, color);
        self.name_here(Vec3::new(0.0, head_bottom - 0.18, 0.03), 0.0, Vec2::new(0.62, 0.26), color);
    }

    /// White with a black cross: the plate of a distant signal.
    fn add_crossed_plate(&mut self, height: f32, depth: f32) {
        let plate = Vec2::new(0.8, 0.9);
        self.include(height - plate.y / 2.0, height + plate.y / 2.0);
        self.solid.slab(&rounded_rect(0.06, Vec2::new(0.0, height), plate), depth, depth + 0.05, MAST_WHITE);
        for side in [-1.0, 1.0] {
            let corner = Vec3::new(side * plate.x / 2.0, plate.y / 2.0, 0.0) * 0.86;
            let middle = Vec3::new(0.0, height, depth + 0.05);
            self.solid.bar(middle - corner, middle + corner, 0.09, BLACK);
        }
    }

    /// A triangle standing on its tip.
    fn add_triangle(&mut self, size: f32, depth: f32, color: Color) {
        let half = size * 0.435;
        let corners = [(0.0, 2.4 - half), (size / 2.0, 2.4 + half), (-size / 2.0, 2.4 + half)].map(Vec2::from);
        self.add_slab(&rounded(0.08, &corners), depth, color);
    }

    fn add_board(&mut self, centre: Vec2, size: Vec2, depth: f32, color: Color) {
        self.add_slab(&rounded_rect(0.1, centre, size), depth, color);
    }

    fn add_slab(&mut self, outline: &[Vec2], depth: f32, color: Color) {
        let heights = || outline.iter().map(|point| point.y);
        self.include(heights().fold(f32::INFINITY, f32::min), heights().fold(f32::NEG_INFINITY, f32::max));
        self.solid.slab(outline, depth - 0.04, depth + 0.04, color);
    }

    fn include(&mut self, bottom: f32, top: f32) {
        (self.bottom, self.top) = (self.bottom.min(bottom), self.top.max(top));
    }

    /// Fixes everything to a catenary mast behind, or to a beam above.
    fn hold(&mut self) {
        let heights = [self.bottom + 0.3, self.top - 0.3];
        if self.mount == SignalMount::Pole {
            for height in heights {
                self.solid.bar(Vec3::new(0.0, height, MAST_DEPTH), Vec3::new(0.0, height, 0.0), 0.12, GREY);
            }
            return;
        }
        for side in [-0.22, 0.22] {
            let low = Vec3::new(side, self.bottom + 0.2, -HANGER_DEPTH + 0.06);
            self.solid.bar(low, low.with_y(self.top + 0.5), 0.09, GREY);
            for height in heights {
                self.solid.bar(low.with_y(height), Vec3::new(side, height, 0.0), 0.07, GREY);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::check_faces;
    use sim::signals::TrackSignal;

    #[test]
    fn every_signal_can_be_built() {
        for kind in SignalType::ALL {
            for mount in [SignalMount::Ground, SignalMount::Pole, SignalMount::Beam] {
                let look = SignalLook::new(kind, 100, mount, None, false);
                let model = look.model();
                for (paint, shape) in &model.solid {
                    check_faces(&format!("{kind:?} on {mount:?}, {paint:?}"), shape);
                }
                assert!(model.top > 1.5 && model.top < 8.0, "{kind:?}: {}", model.top);
            }
        }
    }

    #[test]
    fn dwarf_signals_stand_on_the_ground() {
        let shunting = SignalLook::new(SignalType::Shunting, 0, SignalMount::Ground, None, false).model();
        let below_roof = SignalLook::new(SignalType::Exit, 0, SignalMount::Ground, Some(3.0), false).model();
        for model in [shunting, below_roof] {
            let lowest = model.lamps.iter().map(|(height, _)| *height).fold(f32::INFINITY, f32::min);
            let stripes = if model.main_head.is_some() { 0.7 } else { 0.0 };
            assert!(lowest - stripes < 0.8, "{lowest}");
            for (_, shape) in &model.solid {
                check_faces("dwarf", shape);
            }
        }
    }

    #[test]
    fn lights_are_those_of_the_aspect() {
        let look = SignalLook::new(SignalType::Entry, 0, SignalMount::Ground, None, false);
        assert!(look.lights(&SignalAspect::DARK).is_none());
        let paints = |aspect| look.lights(&aspect).unwrap().iter().map(|(paint, _)| *paint).collect::<Vec<_>>();
        assert_eq!(paints(SignalAspect::STOP), [Paint::Glowing, Paint::Halo]);
        let slow = SignalAspect { green: Lamp::Slow, ..SignalAspect::DARK };
        assert_eq!(paints(slow), [Paint::SlowLens, Paint::SlowHalo]);
        let fast = SignalAspect { speed: 120, upper_yellow: Lamp::Fast, ..SignalAspect::STOP };
        assert_eq!(paints(fast), [Paint::Lettering, Paint::Glowing, Paint::FastLens, Paint::Halo, Paint::FastHalo]);
        for (paint, shape) in look.lights(&fast.with_speed(100)).unwrap() {
            check_faces(&format!("{paint:?}"), shape);
        }
        let has_number = |speed| paints(SignalAspect::STOP.with_speed(speed)).contains(&Paint::Lettering);
        let numbered: Vec<_> = TrackSignal::LIGHT_SPEEDS.into_iter().filter(|speed| has_number(*speed)).collect();
        assert_eq!(numbered, [30, 50, 70, 90, 110, 120], "the others have stripes, and 40 nothing");
    }

    #[test]
    fn names_fit_on_their_plates() {
        let dwarf = SignalLook::new(SignalType::Shunting, 0, SignalMount::Ground, None, false);
        assert_eq!(dwarf.model().plates.len(), 2, "one on the front and one on the back");
        for kind in SignalType::ALL {
            let look = SignalLook::new(kind, 0, SignalMount::Ground, None, false);
            let Some(lettering) = look.lettering("IILc10-18") else {
                continue;
            };
            let points = lettering.iter().flat_map(|(_, shape)| &shape.vertices);
            for point in points {
                let is_on = |plate: &Plate| {
                    let at = plate.place.inverse().transform_point3(*point);
                    at.x.abs() < plate.size.x / 2.0 && at.y.abs() < plate.size.y / 2.0 && at.z.abs() < 0.02
                };
                assert!(look.model().plates.iter().any(is_on), "{kind:?}: {point}");
            }
        }
        assert!(SignalLook::new(SignalType::SpeedBoard, 80, SignalMount::Ground, None, false).lettering("L").is_none());
    }

    #[test]
    fn signals_fit_below_roofs() {
        for room in [2.5, 3.0, 4.9, 6.0] {
            let look = SignalLook::new(SignalType::Exit, 0, SignalMount::Ground, Some(room), false);
            let model = look.model();
            assert!(model.top * model.size(Some(room)) < room, "{room}");
        }
    }
}
