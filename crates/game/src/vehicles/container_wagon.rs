//! Container wagon Sgnss of ČD Cargo for 60 feet of containers, empty or with one of 20 and one of 40 feet. Heights are above
//! the rail top. 19.64 m over buffers, pivots 14.2 m apart, the frame 18.4 m long and 1.155 m high and where its pins
//! are is from a dimensioned drawing; colours and lettering are after a picture of a model of 31 54 4575 062-0.

use crate::lettering::{Style, Weight};
use crate::model_builder::{ModelBuilder, at, end_wall, moved, side_wall};
use crate::tones::Tones;
use crate::vehicles::{LoadModel, VehicleModel, cargo_logo, steps};
use bevy::color::Color;
use glam::{Affine3A, Vec2, Vec3, vec2, vec3};

use super::freight_parts::{BOGIE, add_brake_gear, add_end_gear, add_hand_wheel, add_hook};

const LENGTH: f32 = 19.64;
const HALF_FRAME: f32 = 9.2;
const HALF_WIDTH: f32 = 1.22;
const DECK: f32 = 1.155;
/// Where the pins are that hold containers, counted from the middle.
const PINS: [f32; 14] = [-9.0, -7.36, -5.91, -3.17, -2.85, -1.60, -0.14, 0.14, 1.60, 2.85, 3.17, 5.91, 7.36, 9.0];
const RUST_RED: Color = Color::srgb_u8(0x9c, 0x47, 0x35);
const BLACK: Color = Color::srgb(0.10, 0.10, 0.11);
const PIN: Color = Color::srgb(0.88, 0.60, 0.12);
const YELLOW: Color = Color::srgb(0.95, 0.80, 0.12);
const WHITE: Color = Color::srgb(0.90, 0.91, 0.92);
const STEEL: Color = Color::srgb(0.52, 0.53, 0.54);

pub fn build() -> VehicleModel {
    let body = ModelBuilder::make(|b| {
        build_body(b);
        add_text(b);
    });
    let full = ModelBuilder::make(|b| {
        add_msc(b);
        add_p_and_o(b);
    });
    VehicleModel { body, bogie: &BOGIE, pantograph: None, load: Some(LoadModel { empty: Vec::new(), full }) }
}

fn build_body(b: &mut ModelBuilder) {
    let inside = RUST_RED.darkened(0.25);
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, HALF_WIDTH);
        b.block_at(moved(wall, 0.0, 1.035, -0.06), vec3(2.0 * HALF_FRAME, 0.24, 0.12), RUST_RED);
        let belly = [vec2(-5.4, 0.92), vec2(5.4, 0.92), vec2(3.27, 0.36), vec2(-3.27, 0.36)];
        b.slab_at(wall, &belly, -0.09, -0.02, RUST_RED, true);
        b.block_at(moved(wall, 0.0, 0.37, -0.09), vec3(6.56, 0.03, 0.20), inside);
        for along in [-3.2, -1.62, 1.62, 3.2] {
            b.block_at(moved(wall, along, 0.64, -0.01), vec3(0.06, 0.53, 0.05), RUST_RED.darkened(0.10));
        }
        // Steps up to the deck.
        let place = |along: f32, height: f32| wall.transform_point3(vec3(along, height, 0.02));
        for along in [-0.70, -0.36] {
            b.bar(place(along, 0.42), place(along, 1.10), 0.035, RUST_RED.lightened(0.08));
        }
        for height in [0.45, 0.67, 0.89] {
            b.bar(place(-0.70, height), place(-0.36, height), 0.03, RUST_RED.lightened(0.08));
        }
        for along in PINS {
            b.block(at(side * (HALF_WIDTH - 0.03), DECK - 0.005, along), vec3(0.16, 0.10, 0.13), PIN);
        }
        for end in [-1.0, 1.0] {
            add_hook(b, wall, end * 7.1, 0.84);
        }
        add_hand_wheel(b, wall, 2.4, 0.68, 0.06);
    }
    // Plates over the bogies, beams between, and a grating to stand on.
    for end in [-1.0, 1.0] {
        b.block(at(0.0, 1.09, end * 7.55), vec3(2.0 * HALF_WIDTH - 0.24, 0.10, 3.1), inside);
        for side in [-1.0, 1.0] {
            b.bar(at(side * 1.05, 1.06, end * 4.4), at(side * 0.3, 1.06, end * 6.0), 0.14, inside);
        }
        add_end_gear(b, end, HALF_FRAME, LENGTH / 2.0, RUST_RED);
    }
    for along in [-4.4, -2.95, -1.5, 0.0, 1.5, 2.95, 4.4] {
        b.block(at(0.0, 1.02, along), vec3(2.0 * HALF_WIDTH - 0.24, 0.20, 0.14), inside);
    }
    b.block(at(0.0, 0.86, 0.0), vec3(0.40, 0.12, 12.0), inside.darkened(0.2));
    b.block(at(0.0, 1.13, -0.75), vec3(2.0 * HALF_WIDTH - 0.26, 0.02, 1.30), STEEL.darkened(0.35));
    add_brake_gear(b);
}

fn add_text(b: &mut ModelBuilder) {
    const NARROW: Style = Style::narrow(0.88);
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, HALF_WIDTH);
        let write = |b: &mut ModelBuilder, text: &str, x: f32, y: f32, height: f32, out: f32| {
            b.write(moved(wall, x, y, out), text, height, WHITE, NARROW.left())
        };
        write(b, "31  54  4575 062-0", -4.95, 1.085, 0.11, 0.006);
        write(b, "RIV  CZ-ČDC  Sgnss", -4.95, 0.965, 0.11, 0.006);
        for (text, x, y) in [
            ("          A     B     C", -3.10, 0.84),
            ("S     44,0  52,0  62,0", -3.10, 0.75),
            ("120         0,0 t", -3.10, 0.66),
            ("20 000 kg", -1.45, 0.80),
            ("18,4 m", -1.45, 0.70),
            ("|← 14,20 m →|", 0.35, 0.78),
        ] {
            write(b, text, x, y, 0.08, -0.012);
        }
        write(b, "UIC", 1.75, 0.50, 0.10, -0.012);
        cargo_logo(b, moved(wall, 3.45, 0.80, -0.012), 0.24, WHITE, WHITE);
        write(b, "Cargo", 3.62, 0.80, 0.18, -0.012);
    }
}

/// A container on its pins, 2.438 m wide and 2.896 m high.
struct Container {
    /// Of its middle, along the wagon.
    place: f32,
    length: f32,
    color: Color,
    roof: Color,
}

impl Container {
    const HALF_WIDTH: f32 = 1.219;
    const BOTTOM: f32 = DECK + 0.02;
    const TOP: f32 = Self::BOTTOM + 2.896;

    fn wall(&self, side: f32) -> Affine3A {
        moved(side_wall(side, Self::HALF_WIDTH), side * self.place, 0.0, 0.0)
    }

    fn build(&self, b: &mut ModelBuilder) {
        const DEPTH: f32 = 0.035;
        const MIDDLE: f32 = (Container::BOTTOM + Container::TOP) / 2.0;
        const HEIGHT: f32 = Container::TOP - Container::BOTTOM;
        let half = self.length / 2.0;
        let core = vec3(2.0 * (Self::HALF_WIDTH - DEPTH), HEIGHT - 0.10, self.length - 2.0 * DEPTH);
        b.block(at(0.0, MIDDLE, self.place), core, self.color.darkened(0.14));
        for side in [-1.0, 1.0] {
            let wall = self.wall(side);
            let beam = |b: &mut ModelBuilder, x: f32, y: f32, width: f32, height: f32| {
                b.block_at(moved(wall, x, y, -0.05), vec3(width, height, 0.10), self.color);
            };
            for x in steps(-half + 0.30, 0.28, half - 0.22) {
                beam(b, x, MIDDLE, 0.17, HEIGHT - 0.2);
            }
            beam(b, 0.0, Self::BOTTOM + 0.08, self.length - 0.02, 0.16);
            beam(b, 0.0, Self::TOP - 0.06, self.length - 0.02, 0.12);
            for end in [-1.0, 1.0] {
                beam(b, end * (half - 0.09), MIDDLE, 0.16, HEIGHT - 0.02);
                for height in [Self::BOTTOM + 0.06, Self::TOP - 0.06] {
                    let corner = moved(wall, end * (half - 0.089), height, -0.08);
                    b.block_at(corner, vec3(0.178, 0.122, 0.166), self.color.darkened(0.25));
                }
                // Warning stripes where it is grabbed.
                for i in 0..4 {
                    let x = end * (half - 0.26 - i as f32 * 0.13);
                    let (low, high) = (Self::TOP - 0.105, Self::TOP - 0.015);
                    let stripe = [vec2(x - 0.03, low), vec2(x + 0.03, low), vec2(x + 0.07, high), vec2(x + 0.01, high)];
                    b.face(on(wall, stripe, 0.004), at(side, 0.0, 0.0), if i % 2 == 0 { YELLOW } else { BLACK });
                }
            }
        }
        for along in steps(-half + 0.2, 0.28, half - 0.15) {
            let place = at(0.0, Self::TOP - 0.035, self.place + along);
            b.block(place, vec3(2.0 * Self::HALF_WIDTH - 0.22, 0.03, 0.17), self.roof);
        }
        b.block(at(0.0, Self::TOP - 0.06, self.place), vec3(2.3, 0.03, self.length - 0.2), self.roof.darkened(0.15));
        for end in [-1.0, 1.0] {
            let wall = moved(end_wall(end, half), 0.0, 0.0, end * self.place);
            for (y, height) in [(Self::BOTTOM + 0.08, 0.16), (Self::TOP - 0.06, 0.12)] {
                b.block_at(moved(wall, 0.0, y, -0.05), vec3(2.10, height, 0.09), self.color);
            }
        }
    }

    /// Two doors with the bars that lock them.
    fn add_doors(&self, b: &mut ModelBuilder, end: f32) {
        let wall = moved(end_wall(end, self.length / 2.0), 0.0, 0.0, end * self.place);
        for half in [-1.0, 1.0] {
            let door = moved(wall, half * 0.53, (Self::BOTTOM + Self::TOP) / 2.0, -0.03);
            b.block_at(door, vec3(1.02, 2.58, 0.03), self.color);
            for x in [0.26, 0.76] {
                let place = |height: f32| wall.transform_point3(vec3(half * x, height, 0.0));
                b.bar(place(Self::BOTTOM + 0.10), place(Self::TOP - 0.10), 0.035, STEEL);
                b.bar(place(2.25), wall.transform_point3(vec3(half * (x - 0.18), 2.25, 0.0)), 0.03, STEEL);
            }
        }
    }
}

/// Corners in a plane, so far in front of it.
fn on(place: Affine3A, corners: [Vec2; 4], out: f32) -> [Vec3; 4] {
    corners.map(|corner| place.transform_point3(corner.extend(out)))
}

/// A cooled one of 20 feet. Its machine is at the end of the wagon.
fn add_msc(b: &mut ModelBuilder) {
    let color = Color::srgb_u8(0xe2, 0xe4, 0xe4);
    let container = Container { place: -6.07, length: 6.058, color, roof: Color::srgb_u8(0xd8, 0xcf, 0xb8) };
    container.build(b);
    container.add_doors(b, 1.0);
    let machine = moved(end_wall(-1.0, 6.058 / 2.0), 0.0, 0.0, 6.07);
    for (y, height, color) in [(3.45, 0.80, WHITE.darkened(0.2)), (2.55, 0.72, BLACK), (1.80, 0.60, STEEL)] {
        b.block_at(moved(machine, 0.0, y, -0.03), vec3(1.90, height, 0.04), color);
    }
    b.block_at(moved(machine, 0.0, 2.98, -0.02), vec3(1.90, 0.10, 0.05), Color::srgb(0.15, 0.30, 0.60));
    for across in [-0.5, 0.5] {
        let place = |out: f32| machine.transform_point3(vec3(across, 3.45, out));
        b.tipped_cylinder(place(-0.03), place(0.0), 0.30, 18, STEEL, BLACK, false);
    }
    for side in [-1.0, 1.0] {
        let wall = container.wall(side);
        let place = |x: f32, y: f32| moved(wall, x, y, 0.006);
        b.write(place(0.25, 3.24), "m", 1.55, BLACK, Style { width: 1.12, ..Style::heavy() });
        b.write(place(0.25, 2.22), "sc", 1.05, BLACK, Style { width: 1.0, ..Style::heavy() });
        let wave = [(-0.62, 2.60), (-0.30, 2.54), (0.25, 2.60), (0.80, 2.54), (1.12, 2.60)];
        for ends in wave.windows(2) {
            let [(x0, y0), (x1, y1)] = [ends[0], ends[1]];
            let line = [vec2(x0, y0 - 0.025), vec2(x1, y1 - 0.025), vec2(x1, y1 + 0.025), vec2(x0, y0 + 0.025)];
            b.face(on(wall, line, 0.005), at(side, 0.0, 0.0), BLACK);
        }
        for (x, text) in [(-1.95, "MEDITERRANEAN"), (-1.55, "SHIPPING CO")] {
            let column = text.chars().map(String::from).collect::<Vec<_>>().join("\n");
            b.write(place(x, 2.60), &column, 0.115, BLACK, Style { weight: Weight::Bold, ..Style::USUAL });
        }
        b.write(place(1.75, 3.68), "MSCU 361969 3\n25R1", 0.13, BLACK, Style::narrow(0.88).left());
        add_warnings(b, wall, 1.95);
    }
}

fn add_p_and_o(b: &mut ModelBuilder) {
    let color = Color::srgb_u8(0x24, 0x3f, 0x7c);
    let container = Container { place: 3.08, length: 12.192, color, roof: Color::srgb_u8(0x4a, 0x50, 0x5c) };
    container.build(b);
    container.add_doors(b, 1.0);
    container.add_doors(b, -1.0);
    for side in [-1.0, 1.0] {
        let wall = container.wall(side);
        b.write(moved(wall, 0.35, 2.30, 0.006), "P&O", 1.30, WHITE, Style { width: 0.95, ..Style::heavy() });
        // Their flag is divided by its diagonals.
        let corners = [vec2(-0.32, 2.86), vec2(1.12, 2.98), vec2(0.98, 3.76), vec2(-0.46, 3.70)];
        let middle = corners.iter().sum::<Vec2>() / 4.0;
        let colors = [YELLOW, Color::srgb(0.80, 0.13, 0.13), WHITE, Color::srgb(0.13, 0.36, 0.72)];
        for (i, color) in colors.into_iter().enumerate() {
            let part = [corners[i], corners[(i + 1) % 4], middle, middle];
            b.face(on(wall, part, 0.005), at(side, 0.0, 0.0), color);
        }
        b.write(moved(wall, 4.20, 3.68, 0.006), "POCU 707957 0\n45G1", 0.13, WHITE, Style::narrow(0.88).left());
        add_warnings(b, wall, 5.30);
    }
}

fn add_warnings(b: &mut ModelBuilder, wall: Affine3A, x: f32) {
    let outward = wall.transform_vector3(Vec3::Z);
    let square = |x: f32, y: f32| [vec2(x, y), vec2(x + 0.2, y), vec2(x + 0.2, y + 0.2), vec2(x, y + 0.2)];
    b.face(on(wall, square(x, 1.62), 0.005), outward, YELLOW);
    let triangle = [vec2(x - 0.32, 1.62), vec2(x - 0.10, 1.62), vec2(x - 0.21, 1.82), vec2(x - 0.21, 1.82)];
    b.face(on(wall, triangle, 0.005), outward, YELLOW);
}
