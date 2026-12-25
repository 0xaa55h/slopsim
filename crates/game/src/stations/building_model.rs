//! Buildings of a station. In their models X runs along the front and Z out of it.

use crate::lettering::Style;
use crate::model::{Model, put};
use crate::model_builder::{ModelBuilder, facing, moved, rounded};
use crate::tones::Tones;
use crate::tracks::to_world;
use bevy::color::Color;
use glam::{Affine3A, Mat3, Vec2, Vec3, vec2, vec3};
use sim::math::{lerp, round_to_int};
use sim::stations::{BuildingKind, StationBuilding};
use std::f32::consts::{FRAC_PI_2, PI};

// Walls of a house, by how many quarters they are turned.
const FRONT: usize = 0;
const RIGHT: usize = 1;
const BACK: usize = 2;
const LEFT: usize = 3;

const GLASS: Color = Color::srgb(0.20, 0.29, 0.35);
const WHITE: Color = Color::srgb(0.92, 0.92, 0.89);
const PLINTH: Color = Color::srgb(0.47, 0.46, 0.43);
const TERRACE: Color = Color::srgb(0.62, 0.61, 0.58);
const BLUE: Color = Color::srgb(0.12, 0.23, 0.47);
const DARK: Color = Color::srgb(0.15, 0.16, 0.18);
const STEEL: Color = Color::srgb(0.62, 0.64, 0.66);
const BRICK: Color = Color::srgb(0.55, 0.29, 0.21);
const WOOD: Color = Color::srgb(0.36, 0.24, 0.15);
const LIT: Color = Color::srgb(1.0, 0.98, 0.90);

/// The floor is as high as the platform it stands behind. The name is written on its boards.
pub fn build(building: &StationBuilding, floor: f32, name: &str) -> Model {
    let mut b = Builder { parts: ModelBuilder::new(), floor, name };
    let size = building.size();
    b.parts.block(Vec3::Y * floor / 2.0, vec3(size.x, floor, size.y), TERRACE);
    // Down to the street behind it.
    let steps = (1..).map(|i| (i, floor - 0.17 * i as f32)).take_while(|(_, height)| *height > 0.05);
    for (i, height) in steps {
        let place = vec3(0.0, height / 2.0, -size.y / 2.0 - 0.32 * i as f32 + 0.16);
        b.parts.block(place, vec3(3.2, height, 0.32), TERRACE.darkened(0.06 * (i % 2 + 1) as f32));
    }
    match building.kind {
        BuildingKind::Country => b.build_country(),
        BuildingKind::Town => b.build_town(),
        BuildingKind::Modern => b.build_modern(),
        BuildingKind::SignalBox => b.build_signal_box(),
    }
    let basis = Mat3::from_cols(to_world(building.side(), 0.0), Vec3::Y, to_world(building.front(), 0.0));
    let place = Affine3A::from_mat3_translation(basis, to_world(building.place, 0.0));
    put(b.parts.build(), place)
}

/// Walls on a rectangle, given by its middle and its size.
#[derive(Clone, Copy)]
struct House {
    x: f32,
    z: f32,
    width: f32,
    depth: f32,
    foot: f32,
    top: f32,
}

impl House {
    fn middle(&self) -> Vec3 {
        vec3(self.x, f32::midpoint(self.foot, self.top), self.z)
    }

    fn size(&self) -> Vec3 {
        vec3(self.width, self.top - self.foot, self.depth)
    }

    /// How long a wall is.
    fn length(&self, wall: usize) -> f32 {
        if wall.is_multiple_of(2) { self.width } else { self.depth }
    }

    /// The foot of a wall: X along it, Y up, Z out of it.
    fn wall(&self, wall: usize) -> Affine3A {
        let place = facing(vec3(self.x, self.foot, self.z), wall as f32 * FRAC_PI_2);
        moved(place, 0.0, 0.0, self.length(wall + 1) / 2.0)
    }

    /// Relative to the middle of its foot, but at any height.
    fn at(&self, x: f32, up: f32, z: f32) -> Vec3 {
        vec3(self.x + x, up, self.z + z)
    }
}

/// A window or a glazed door.
#[derive(Clone, Copy)]
struct Opening {
    size: Vec2,
    frame: Color,
    is_arched: bool,
    /// How many panes lie side by side and one above the other.
    panes: (i32, i32),
}

const fn opening(width: f32, height: f32, frame: Color, panes: (i32, i32)) -> Opening {
    Opening { size: vec2(width, height), frame, is_arched: false, panes }
}

const fn arched(width: f32, height: f32, frame: Color, panes: (i32, i32)) -> Opening {
    Opening { is_arched: true, ..opening(width, height, frame, panes) }
}

struct Builder<'a> {
    parts: ModelBuilder,
    floor: f32,
    name: &'a str,
}

impl Builder<'_> {
    fn house(&self, x: f32, z: f32, width: f32, depth: f32, height: f32) -> House {
        House { x, z, width, depth, foot: self.floor, top: self.floor + height }
    }

    fn build_country(&mut self) {
        const PLASTER: Color = Color::srgb(0.86, 0.74, 0.50);
        const TILES: Color = Color::srgb(0.60, 0.26, 0.17);
        const DOOR: Opening = opening(1.3, 2.3, WOOD, (2, 3));
        const WINDOW: Opening = opening(1.1, 1.6, WHITE, (2, 2));
        let floor = self.floor;
        let middle = self.house(0.0, -1.4, 9.6, 8.2, 6.9);
        self.walls(&middle, PLASTER);
        self.gable(&middle, 3.1, 0.55, TILES, PLASTER);
        for wall in [FRONT, BACK] {
            self.row(&middle, wall, 4, 5.35, WINDOW);
            for i in [0, 3] {
                self.one_of(&middle, wall, i, 4, 1.75, WINDOW);
            }
            self.one_of(&middle, wall, 1, 3, 1.15, DOOR);
        }
        for (side, outer) in [(-1.0, LEFT), (1.0, RIGHT)] {
            let wing = self.house(side * 7.1, -1.4, 4.6, 6.6, 3.7);
            self.walls(&wing, PLASTER);
            self.hip(&wing, 1.8, 0.45, TILES);
            for wall in [FRONT, BACK, outer] {
                self.row(&wing, wall, 2, 1.75, WINDOW);
            }
            // A chimney.
            self.parts.block(vec3(side * 2.4, floor + 9.7, -2.6), vec3(0.6, 1.7, 0.6), BRICK);
            self.parts.block(vec3(side * 2.4, floor + 10.6, -2.6), vec3(0.76, 0.14, 0.76), PLINTH);
        }
        // Attic windows.
        for wall in [LEFT, RIGHT] {
            self.window(middle.wall(wall), 0.0, 7.6 - 0.35, arched(0.9, 1.1, WHITE, (2, 1)));
        }

        // A roof on wooden posts to wait below.
        const LOW: f32 = 3.0;
        const HIGH: f32 = 3.7;
        const TO: f32 = 5.4;
        const POSTS: f32 = TO - 0.3;
        let from = middle.z + middle.depth / 2.0;
        let roof = [(-6.0, HIGH, from), (6.0, HIGH, from), (6.0, LOW, TO), (-6.0, LOW, TO)];
        self.plate(roof.map(|(x, up, z)| vec3(x, floor + up, z)), 0.1, TILES);
        for i in 0..5 {
            let x = -5.7 + i as f32 * 2.85;
            self.parts.bar(vec3(x, floor, POSTS), vec3(x, floor + LOW + 0.05, POSTS), 0.17, WOOD);
            for (side, is_there) in [(-0.65, i > 0), (0.65, i < 4)] {
                if is_there {
                    let brace = (vec3(x, floor + LOW - 0.75, POSTS), vec3(x + side, floor + LOW - 0.05, POSTS));
                    self.parts.bar(brace.0, brace.1, 0.1, WOOD);
                }
            }
        }
        let beam = floor + LOW - 0.02;
        self.parts.bar(vec3(-6.0, beam, POSTS), vec3(6.0, beam, POSTS), 0.17, WOOD);
        self.board(middle.wall(FRONT), 4.0, 3.4);
        self.board(middle.wall(BACK), 3.6, 3.4);
        self.clock(moved(middle.wall(FRONT), 0.0, 5.5, 0.0), 0.42);
        self.bench(vec3(-2.6, floor, from + 0.45));
        self.bench(vec3(2.6, floor, from + 0.45));
    }

    fn build_town(&mut self) {
        const PLASTER: Color = Color::srgb(0.87, 0.81, 0.67);
        const TRIM: Color = Color::srgb(0.95, 0.92, 0.85);
        const SLATE: Color = Color::srgb(0.33, 0.36, 0.39);
        const TALL: Opening = arched(2.5, 4.6, WHITE, (3, 4));
        const WINDOW: Opening = opening(1.25, 2.1, WHITE, (2, 3));
        const LOW: Opening = arched(1.3, 2.4, WHITE, (2, 2));
        const DOOR: Opening = arched(2.1, 3.1, WOOD, (2, 2));
        const Z: f32 = -2.4;
        let floor = self.floor;
        let hall = self.house(0.0, Z, 14.0, 12.0, 10.8);
        self.walls(&hall, PLASTER);
        self.trim(&hall, TRIM, [5.2, 10.5]);
        self.mansard(&hall, 2.8, 2.0, SLATE);
        for way in [FRONT, BACK] {
            self.row(&hall, way, 3, 5.6 + 2.4, TALL);
            self.row(&hall, way, 3, 1.55, DOOR);
            // Pillars between the great windows, and a gable with a clock above them.
            let wall = hall.wall(way);
            for x in [-6.5, -2.35, 2.35, 6.5] {
                self.parts.block_at(moved(wall, x, 5.4, 0.08), vec3(0.6, 10.8, 0.3), TRIM);
            }
            let gable = rounded(0.3, &[vec2(-3.6, 10.6), vec2(3.6, 10.6), vec2(2.3, 12.9), vec2(-2.3, 12.9)]);
            self.parts.slab_at(wall, &gable, -0.6, 0.2, TRIM, true);
            self.clock(moved(wall, 0.0, 11.75, 0.2), 0.85);
        }
        for (side, outer) in [(-1.0, LEFT), (1.0, RIGHT)] {
            let wing = self.house(side * 12.6, Z, 11.2, 9.4, 7.4);
            self.walls(&wing, PLASTER);
            self.trim(&wing, TRIM, [3.75, 7.2]);
            self.hip(&wing, 2.6, 0.4, SLATE);
            let end = self.house(side * 20.4, Z, 4.6, 10.6, 8.3);
            self.walls(&end, PLASTER);
            self.trim(&end, TRIM, [3.75, 8.1]);
            self.mansard(&end, 2.2, 1.2, SLATE);
            for way in [FRONT, BACK] {
                self.row(&wing, way, 4, 5.5, WINDOW);
                self.row(&wing, way, 4, 1.75, LOW);
                self.row(&end, way, 1, 5.6, opening(2.0, 2.1, WHITE, (3, 3)));
                self.row(&end, way, 1, 1.75, arched(2.0, 2.4, WHITE, (3, 2)));
            }
            self.row(&end, outer, 3, 1.75, LOW);
            self.row(&end, outer, 3, 5.6, WINDOW);
            for x in [9.6, 15.4] {
                self.parts.block(vec3(side * x, floor + 10.0, Z), vec3(0.7, 1.8, 1.1), BRICK);
                self.parts.block(vec3(side * x, floor + 10.95, Z), vec3(0.86, 0.16, 1.26), PLINTH);
            }
        }

        // A glazed iron roof all along the tracks.
        const FROM: f32 = 3.6;
        const TO: f32 = 8.2;
        const POSTS: f32 = TO - 0.5;
        let low = floor + 4.55;
        for i in 0..22 {
            let x = -22.0 + i as f32 * 2.0;
            let color = if i % 2 == 0 { Color::srgb(0.50, 0.58, 0.60) } else { Color::srgb(0.55, 0.63, 0.65) };
            let pane =
                [vec3(x, low + 0.55, FROM), vec3(x + 2.0, low + 0.55, FROM), vec3(x + 2.0, low, TO), vec3(x, low, TO)];
            self.plate(pane, 0.08, color);
        }
        for i in 0..9 {
            let x = -21.6 + i as f32 * 5.4;
            self.parts.cylinder(vec3(x, floor, POSTS), vec3(x, low, POSTS), 0.11, 8, DARK);
            self.parts.block(vec3(x, floor + 0.2, POSTS), Vec3::splat(0.4), DARK);
            self.parts.bar(vec3(x, low - 0.05, TO), vec3(x, low + 0.45, FROM), 0.12, DARK);
            if i % 2 == 1 {
                self.bench(vec3(x, floor, FROM - 0.35));
            }
        }
        self.parts.bar(vec3(-22.0, low, TO), vec3(22.0, low, TO), 0.16, DARK);
        self.board(facing(vec3(0.0, floor, TO + 0.05), 0.0), 4.55 + 0.25, 6.4);
        self.board(hall.wall(BACK), 4.35, 7.2);
    }

    fn build_modern(&mut self) {
        const PALE: Color = Color::srgb(0.90, 0.91, 0.91);
        const GRAPHITE: Color = Color::srgb(0.24, 0.26, 0.28);
        const PANEL: Color = Color::srgb(0.66, 0.42, 0.26);
        const PANE: Color = Color::srgb(0.32, 0.47, 0.54);
        const Z: f32 = -1.6;
        let floor = self.floor;
        // The hall: glass between slim columns, below a roof that reaches far out.
        let hall = self.house(-6.2, Z, 22.0, 10.4, 7.4);
        self.parts.block(hall.middle(), hall.size(), PANE);
        for way in [FRONT, RIGHT, BACK, LEFT] {
            let (wall, width) = (hall.wall(way), hall.length(way));
            let bays = round_to_int(width / 2.2);
            for i in 0..=bays {
                let thickness = if i % 2 == 0 { 0.16 } else { 0.08 };
                let place = moved(wall, width * (i as f32 / bays as f32 - 0.5), 3.7, 0.05);
                self.parts.block_at(place, vec3(thickness, 7.4, 0.14), GRAPHITE);
            }
            for (up, height) in [(0.1, 0.12), (2.9, 0.22), (5.2, 0.12), (7.3, 0.12)] {
                self.parts.block_at(moved(wall, 0.0, up, 0.04), vec3(width, height, 0.12), GRAPHITE);
            }
            if way == LEFT || way == RIGHT {
                continue;
            }
            // Sliding doors with light behind them.
            self.parts.block_at(moved(wall, 0.0, 1.4, 0.12), vec3(4.4, 2.8, 0.2), GRAPHITE);
            for x in [-1.05, 1.05] {
                self.parts.block_at(moved(wall, x, 1.35, 0.2), vec3(1.9, 2.5, 0.1), PANE.lightened(0.35));
            }
        }
        self.parts.block(vec3(hall.x, floor + 7.75, Z + 0.3), vec3(24.6, 0.7, 13.4), PALE);
        self.parts.block(vec3(hall.x, floor + 7.38, Z + 0.3), vec3(24.2, 0.06, 13.0), GRAPHITE);
        // Windows in its roof.
        for x in [-7.0, 0.0, 7.0] {
            self.parts.block(vec3(hall.x + x, floor + 8.2, Z), vec3(4.2, 0.24, 5.2), PANE.lightened(0.15));
        }

        // Offices and shops, clad in warm panels.
        let side = self.house(11.8, Z - 0.4, 13.4, 9.6, 4.6);
        self.parts.block(side.middle(), side.size(), PANEL);
        for way in [FRONT, RIGHT, BACK, LEFT] {
            let (wall, width) = (side.wall(way), side.length(way));
            let mut x = -width / 2.0 + 0.6;
            while x < width / 2.0 - 0.1 {
                self.parts.block_at(moved(wall, x, 2.3, 0.0), vec3(0.04, 4.6, 0.03), PANEL.darkened(0.25));
                x += 0.6;
            }
            if way == LEFT {
                continue;
            }
            let glazed = width - 2.0;
            self.parts.block_at(moved(wall, 0.0, 1.75, 0.03), vec3(glazed, 2.3, 0.1), GRAPHITE);
            let panes = round_to_int(glazed / 1.6);
            let pane = glazed / panes as f32;
            for i in 0..panes {
                let x = (i as f32 - (panes - 1) as f32 / 2.0) * pane;
                self.parts.block_at(moved(wall, x, 1.75, 0.07), vec3(pane - 0.12, 2.1, 0.08), PANE);
            }
        }
        let cover = vec3(side.width + 0.3, 0.35, side.depth + 0.3);
        self.parts.block(vec3(side.x, floor + 4.75, side.z), cover, GRAPHITE);
        for (x, width) in [(9.5, 1.6), (14.0, 2.4)] {
            self.parts.block(vec3(x, floor + 5.4, side.z - 1.0), vec3(width, 1.0, 1.6), STEEL);
        }

        // A thin roof to the platform.
        const FROM: f32 = Z + 5.2;
        const TO: f32 = 8.2;
        const MIDDLE: f32 = f32::midpoint(FROM, TO);
        let height = floor + 3.55;
        self.parts.block(vec3(0.0, height, MIDDLE), vec3(37.0, 0.22, TO - FROM), PALE);
        self.parts.block(vec3(0.0, height - 0.13, MIDDLE), vec3(36.6, 0.04, TO - FROM - 0.4), GRAPHITE);
        for i in 0..7 {
            let x = -17.4 + i as f32 * 5.8;
            self.parts.cylinder(vec3(x, floor, TO - 0.7), vec3(x, height, TO - 0.7), 0.09, 10, GRAPHITE);
            if i < 6 {
                let lamp = [(-1.0, -0.1), (1.0, -0.1), (1.0, 0.1), (-1.0, 0.1)];
                let lamp = lamp.map(|(dx, dz)| vec3(x + 2.9 + dx, height - 0.16, TO - 2.4 + dz));
                self.parts.glowing_face(lamp, Vec3::NEG_Y, LIT);
            }
        }
        for x in [-13.0, 0.5, 7.0] {
            self.bench(vec3(x, floor, Z + 5.9));
        }

        // Big letters on both edges of the roof, and a tall clock.
        let roof = vec3(hall.x, floor + 8.75, Z + 0.3);
        let tower = vec3(hall.x + 11.6, floor + 9.5, 5.3);
        for turn in [0.0, PI] {
            self.letters(moved(facing(roof, turn), 0.0, 0.0, 6.4), 1.25, 21.0, GRAPHITE);
            self.clock(moved(facing(tower, turn), 0.0, 0.0, 0.25), 0.52);
        }
        self.parts.block(tower.with_y(floor + 5.2), vec3(1.3, 10.4, 0.5), BLUE);
    }

    /// Where a signalman looked over the tracks from above.
    fn build_signal_box(&mut self) {
        const PLASTER: Color = Color::srgb(0.84, 0.80, 0.70);
        const ROOF: Color = Color::srgb(0.36, 0.33, 0.31);
        const FRAME: Color = Color::srgb(0.24, 0.38, 0.29);
        let floor = self.floor;
        let foot = self.house(-0.6, -0.3, 5.2, 4.2, 3.6);
        self.walls(&foot, BRICK);
        self.row(&foot, FRONT, 2, 1.7, arched(1.0, 1.2, WHITE, (2, 2)));
        self.one_of(&foot, BACK, 0, 2, 1.15, opening(1.0, 2.1, FRAME, (1, 3)));
        let top = House { x: -0.6, z: -0.1, width: 5.8, depth: 4.8, foot: floor + 3.6, top: floor + 6.5 };
        self.parts.block(vec3(top.x, floor + 3.65, top.z), vec3(6.1, 0.24, 5.1), FRAME.darkened(0.2));
        self.parts.block(top.middle(), top.size(), PLASTER);
        self.hip(&top, 1.5, 0.6, ROOF);
        // Glass almost all the way round.
        for (way, count, width) in [(FRONT, 4, 1.25), (RIGHT, 3, 1.3), (LEFT, 3, 1.3)] {
            self.row(&top, way, count, 1.75, opening(width, 1.7, WHITE, (2, 2)));
            let panel = vec3(top.length(way), 0.66, 0.06);
            self.parts.block_at(moved(top.wall(way), 0.0, 0.45, 0.03), panel, FRAME);
        }
        self.board(top.wall(FRONT), 0.45, 3.2);

        // Stairs up the side.
        const STEPS: i32 = 14;
        let right = top.x + top.width / 2.0;
        for i in 0..STEPS {
            let up = floor + 3.7 * (i + 1) as f32 / STEPS as f32;
            self.parts.block(vec3(right + 0.55, up, 2.4 - i as f32 * 0.29), vec3(0.9, 0.06, 0.30), STEEL);
        }
        for x in [0.1, 1.0] {
            self.parts.bar(vec3(right + x, floor, 2.55), vec3(right + x, floor + 3.65, -1.4), 0.1, FRAME);
        }
        self.parts.bar(vec3(right + 1.0, floor + 1.0, 2.55), vec3(right + 1.0, floor + 4.7, -1.4), 0.05, STEEL);
        self.parts.block(vec3(right + 0.55, floor + 3.68, -1.9), vec3(1.1, 0.1, 1.1), STEEL);
        self.parts.bar(vec3(right + 1.05, floor, -2.4), vec3(right + 1.05, floor + 4.7, -2.4), 0.08, FRAME);
    }

    fn walls(&mut self, house: &House, color: Color) {
        self.parts.block(house.middle(), house.size(), color);
        let plinth = vec3(house.width + 0.14, 0.6, house.depth + 0.14);
        self.parts.block(house.at(0.0, house.foot + 0.3, 0.0), plinth, PLINTH);
    }

    /// Ledges round a house, given by their height above its foot.
    fn trim(&mut self, house: &House, color: Color, heights: [f32; 2]) {
        for up in heights {
            let ledge = vec3(house.width + 0.3, 0.3, house.depth + 0.3);
            self.parts.block(house.at(0.0, house.foot + up, 0.0), ledge, color);
        }
    }

    /// Openings at even distances along a wall.
    fn row(&mut self, house: &House, wall: usize, count: i32, up: f32, opening: Opening) {
        for i in 0..count {
            self.one_of(house, wall, i, count, up, opening);
        }
    }

    /// The place in a row of so many.
    fn one_of(&mut self, house: &House, wall: usize, i: i32, count: i32, up: f32, opening: Opening) {
        let x = (i as f32 - (count - 1) as f32 / 2.0) * house.length(wall) / count as f32;
        self.window(house.wall(wall), x, up, opening);
    }

    /// Around a height above the wall's foot.
    fn window(&mut self, wall: Affine3A, x: f32, up: f32, Opening { size, frame, is_arched, panes }: Opening) {
        const RIM: f32 = 0.14;
        const BAR: f32 = 0.06;
        let place = moved(wall, x, up, 0.0);
        let outline = |size: Vec2| {
            let half = size / 2.0;
            if is_arched { arch(size) } else { vec![-half, vec2(half.x, -half.y), half, vec2(-half.x, half.y)] }
        };
        self.parts.slab_at(place, &outline(size + 2.0 * RIM), 0.0, 0.07, frame, false);
        self.parts.slab_at(place, &outline(size), 0.05, 0.09, GLASS, false);
        let height = size.y * if is_arched { 0.92 } else { 1.0 };
        for i in 1..panes.0 {
            let place = moved(place, size.x * (i as f32 / panes.0 as f32 - 0.5), 0.0, 0.1);
            self.parts.block_at(place, vec3(BAR, height, 0.04), frame);
        }
        for i in 1..panes.1 {
            let place = moved(place, 0.0, size.y * (i as f32 / panes.1 as f32 - 0.5), 0.1);
            self.parts.block_at(place, vec3(size.x, BAR, 0.04), frame);
        }
        let sill = moved(place, 0.0, -size.y / 2.0 - RIM, 0.1);
        self.parts.block_at(sill, vec3(size.x + 0.4, 0.1, 0.24), frame);
    }

    /// Thin and seen from both sides, given by its upper corners.
    fn plate(&mut self, corners: [Vec3; 4], thickness: f32, color: Color) {
        let down = Vec3::NEG_Y * thickness;
        let middle = corners.iter().sum::<Vec3>() / 4.0;
        self.parts.face(corners, Vec3::Y, color);
        self.parts.face(corners.map(|corner| corner + down), Vec3::NEG_Y, color.darkened(0.2));
        for i in 0..4 {
            let (from, to) = (corners[i], corners[(i + 1) % 4]);
            let outward = from.midpoint(to) - middle;
            self.parts.face([from, to, to + down, from + down], outward, color.darkened(0.12));
        }
    }

    /// A roof falling to both long sides, with walls below its ends.
    fn gable(&mut self, house: &House, height: f32, beyond: f32, color: Color, wall: Color) {
        let (x, z) = (house.width / 2.0, house.depth / 2.0);
        let (ridge, low) = (house.top + height, house.top - beyond * height / z);
        for side in [-1.0, 1.0] {
            let (long, out) = (x + beyond, side * (z + beyond));
            let slope = [(-long, ridge, 0.0), (long, ridge, 0.0), (long, low, out), (-long, low, out)];
            self.plate(slope.map(|(x, up, z)| house.at(x, up + 0.14, z)), 0.14, color);
            let (top, bottom) = (house.at(0.0, ridge + 0.15, 0.0), house.at(0.0, low + 0.15, out));
            self.courses((top, long), (bottom, long), Vec3::X, color);
            let end = [(-z, house.top), (z, house.top), (0.0, ridge), (0.0, ridge)];
            self.parts.face(end.map(|(z, up)| house.at(side * x, up, z)), Vec3::X * side, wall);
        }
        let along = |x: f32| house.at(x, ridge + 0.14, 0.0);
        self.parts.bar(along(-x - beyond), along(x + beyond), 0.2, color.darkened(0.2));
    }

    /// A roof falling to all four sides.
    fn hip(&mut self, house: &House, height: f32, beyond: f32, color: Color) {
        let outer = vec2(house.width, house.depth) / 2.0 + beyond;
        let low = house.top + 0.1;
        let ridge = ridge_above(outer);
        self.tier(house, (outer, low), (ridge, low + height), color);
        self.parts.block(house.at(0.0, house.top, 0.0), vec3(2.0 * outer.x, 0.2, 2.0 * outer.y), color.darkened(0.25));
        let along = |side: f32| house.at(side * (ridge.x + 0.05), low + height, side * (ridge.y + 0.05));
        self.parts.bar(along(-1.0), along(1.0), 0.2, color.darkened(0.2));
    }

    /// A steep roof with an almost flat one on top of it.
    fn mansard(&mut self, house: &House, height: f32, inset: f32, color: Color) {
        let outer = vec2(house.width, house.depth) / 2.0 + 0.3;
        let inner = outer - inset;
        let edge = house.top + height;
        self.tier(house, (outer, house.top + 0.1), (inner, edge), color);
        self.tier(house, (inner, edge), (ridge_above(inner), edge + 0.7), color.lightened(0.08));
        let gutter = vec3(2.0 * outer.x + 0.1, 0.24, 2.0 * outer.y + 0.1);
        self.parts.block(house.at(0.0, house.top, 0.0), gutter, color.darkened(0.25));
    }

    /// Four slopes between two rectangles, given by half of their sizes and their heights.
    fn tier(&mut self, house: &House, (outer, low): (Vec2, f32), (inner, high): (Vec2, f32), color: Color) {
        for side in [-1.0, 1.0] {
            let along_x = [(outer, low, -1.0), (outer, low, 1.0), (inner, high, 1.0), (inner, high, -1.0)];
            let slope = along_x.map(|(half, up, x)| house.at(half.x * x, up, half.y * side));
            self.parts.face(slope, vec3(0.0, 0.5, side), color);
            let slope = along_x.map(|(half, up, z)| house.at(half.x * side, up, half.y * z));
            self.parts.face(slope, vec3(side, 0.5, 0.0), color);
            let edge = |half: Vec2, up: f32| (house.at(0.0, up + 0.02, half.y * side), half.x);
            self.courses(edge(inner, high), edge(outer, low), Vec3::X, color);
            let edge = |half: Vec2, up: f32| (house.at(half.x * side, up + 0.02, 0.0), half.y);
            self.courses(edge(inner, high), edge(outer, low), Vec3::Z, color);
        }
    }

    /// Darker lines across a slope, so that it does not look like one sheet. Its top and its bottom
    /// are given by their middles and half of their lengths.
    fn courses(&mut self, (top, half_top): (Vec3, f32), (bottom, half_bottom): (Vec3, f32), along: Vec3, color: Color) {
        const APART: f32 = 0.55;
        const WIDE: f32 = 0.09;
        let length = top.distance(bottom);
        let down = (bottom - top) / length;
        let outward = along.cross(down);
        let outward = outward * outward.y.signum();
        let mut from = APART;
        while from < length - 0.1 {
            let corners = [(-1.0, from), (1.0, from), (1.0, from + WIDE), (-1.0, from + WIDE)].map(|(side, at)| {
                top + down * at + along * side * lerp(half_top, half_bottom, at / length) + outward * 0.015
            });
            self.parts.face(corners, outward, color.darkened(0.16));
            from += APART;
        }
    }

    /// The station's name on a blue board.
    fn board(&mut self, wall: Affine3A, up: f32, width: f32) {
        let height = (width * 0.2).min(0.85);
        let place = moved(wall, 0.0, up, 0.0);
        self.parts.block_at(moved(place, 0.0, 0.0, 0.1), vec3(width, height, 0.1), WHITE);
        self.parts.block_at(moved(place, 0.0, 0.0, 0.12), vec3(width - 0.1, height - 0.1, 0.1), BLUE);
        self.letters(moved(place, 0.0, 0.0, 0.18), height * 0.62, width - 0.4, WHITE);
    }

    /// The name, made smaller if there is no room for it.
    fn letters(&mut self, place: Affine3A, height: f32, room: f32, color: Color) {
        let height = height.min(room / (0.62 * self.name.chars().count().max(1) as f32));
        self.parts.write(place, self.name, height, color, Style::USUAL);
    }

    fn clock(&mut self, wall: Affine3A, radius: f32) {
        let on = |x: f32, y: f32, out: f32| wall.transform_point3(vec3(x * radius, y * radius, out));
        self.parts.cylinder(on(0.0, 0.0, 0.0), on(0.0, 0.0, 0.1), radius * 1.12, 20, DARK);
        self.parts.cylinder(on(0.0, 0.0, 0.05), on(0.0, 0.0, 0.13), radius, 20, WHITE);
        self.parts.bar(on(0.0, 0.0, 0.15), on(0.0, 0.78, 0.15), radius * 0.08, DARK);
        self.parts.bar(on(0.0, 0.0, 0.15), on(0.48, 0.24, 0.15), radius * 0.11, DARK);
    }

    fn bench(&mut self, foot: Vec3) {
        for x in [-0.7, 0.7] {
            self.parts.block(foot + vec3(x, 0.21, 0.0), vec3(0.06, 0.42, 0.4), DARK);
        }
        for z in [-0.14, 0.0, 0.14] {
            self.parts.block(foot + vec3(0.0, 0.45, z), vec3(1.7, 0.04, 0.11), WOOD.lightened(0.15));
        }
        self.parts.block(foot + vec3(0.0, 0.72, -0.22), vec3(1.7, 0.24, 0.04), WOOD.lightened(0.15));
    }
}

/// Half of the ridge that is left when a rectangle's four sides rise equally steeply.
fn ridge_above(half: Vec2) -> Vec2 {
    vec2(half.x - half.y, half.y - half.x).max(Vec2::ZERO)
}

fn arch(size: Vec2) -> Vec<Vec2> {
    const PIECES: i32 = 7;
    let radius = size.x / 2.0;
    let rise = radius * 0.7;
    let spring = size.y / 2.0 - rise;
    let top = (0..=PIECES).map(|i| {
        let (sin, cos) = (PI * i as f32 / PIECES as f32).sin_cos();
        vec2(cos * radius, spring + sin * rise)
    });
    [vec2(-radius, -size.y / 2.0), vec2(radius, -size.y / 2.0)].into_iter().chain(top).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::check_faces;

    #[test]
    fn every_building_stands_on_the_ground_in_its_place() {
        for kind in BuildingKind::ALL {
            let building = StationBuilding { id: 1, kind, place: vec2(100.0, 50.0), facing: 0.4, station_id: 0 };
            let model = build(&building, 0.7, "Jihlava");
            for (paint, shape) in &model {
                check_faces(&format!("{kind:?} {paint:?}"), shape);
            }
            let bounds = model[0].1.bounds();
            assert!(bounds.min().y.abs() < 1e-3, "{kind:?}");
            let away = (Vec3::from(bounds.center) - vec3(100.0, 0.0, 50.0)).with_y(0.0).length();
            assert!(away < 2.5, "{kind:?} is {away} m off");
        }
    }
}
