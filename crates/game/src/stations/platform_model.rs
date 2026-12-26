//! The modern platform is made after a photograph of Brno main station, the old one after one of a
//! country station with gravel platforms.

use crate::lettering::Style;
use crate::model::{Part, Shape};
use crate::model_builder::{ModelBuilder, facing, moved};
use crate::paint::Paint;
use crate::tones::Tones;
use crate::tracks::to_world;
use bevy::color::Color;
use glam::{Affine3A, Mat3, Quat, Vec2, Vec3, vec3};
use sim::math::{ceil_to_int, direction, lerp, right_of, round_to_int};
use sim::random::SeededRandom;
use sim::stations::platform::{PILLAR_SPACING, ROOF_FROM, ROOF_INSET, ROOF_LOW, roof_edge};
use sim::stations::{FarSide, Platform, StationStyle};
use sim::tracks::spread;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// What lies across a modern platform from each edge along a track.
const COPING_WIDTH: f32 = 0.35;
const TACTILE_WIDTH: f32 = 0.40;
const LINE_WIDTH: f32 = 0.12;
const COPING_DEPTH: f32 = 0.14;
const OLD_COPING: f32 = 0.42;
const OLD_SLOPE: f32 = 0.6;

const ROOF_PIECE: f32 = 1.25;
/// Height of a name board for its width.
const BOARD_SHAPE: f32 = 0.30;

const COPING: Color = Color::srgb(0.80, 0.79, 0.75);
const TACTILE: Color = Color::srgb(0.68, 0.67, 0.63);
const YELLOW_LINE: Color = Color::srgb(0.96, 0.80, 0.08);
const WALL: Color = Color::srgb(0.60, 0.59, 0.56);
const OLD_EDGE: Color = Color::srgb(0.56, 0.51, 0.43);
const OLD_WALL: Color = Color::srgb(0.36, 0.33, 0.28);
const DARK: Color = Color::srgb(0.15, 0.16, 0.18);
const STEEL: Color = Color::srgb(0.62, 0.64, 0.66);
const SHEET: Color = Color::srgb(0.80, 0.80, 0.77);
const BLUE: Color = Color::srgb(0.12, 0.23, 0.47);
const WHITE: Color = Color::srgb(0.92, 0.93, 0.94);
const LIT: Color = Color::srgb(1.0, 0.98, 0.90);
const SCREEN: Color = Color::srgb(0.30, 0.45, 0.85);
const YELLOW: Color = Color::srgb(0.95, 0.82, 0.08);
const WOOD: Color = Color::srgb(0.50, 0.33, 0.19);
const JOINT: Color = Color::srgb(0.42, 0.41, 0.39);
const OLD_JOINT: Color = Color::srgb(0.33, 0.29, 0.23);
const GRASS: Color = Color::srgb(0.24, 0.40, 0.12);
const RUST: Color = Color::srgb(0.42, 0.24, 0.15);

/// Everything that decides what a platform looks like.
#[derive(Clone, Debug, PartialEq)]
pub struct PlatformLook {
    pub platform: Platform,
    /// Lowered parts, where people cross.
    pub dips: Vec<Vec2>,
    pub far: FarSide,
    /// The name on its signs.
    pub station: String,
}

impl PlatformLook {
    pub fn build(&self) -> Vec<Part> {
        let mut builder = Builder {
            platform: &self.platform,
            dips: &self.dips,
            far: &self.far,
            station: &self.station,
            length: self.platform.length(),
            random: SeededRandom::new(self.platform.id),
            paving: Shape::default(),
            gravel: Shape::default(),
            parts: ModelBuilder::new(),
        };
        match self.platform.style {
            StationStyle::Modern => builder.build_modern(),
            StationStyle::Old => builder.build_old(),
        }
        let mut model = builder.parts.build();
        model.extend([(Paint::Paving, builder.paving), (Paint::Gravel, builder.gravel)]);
        model.retain(|(_, shape)| !shape.is_empty());
        Part::all(model)
    }
}

/// Runs along the platform, so many metres from its near or its far edge.
#[derive(Clone, Copy)]
enum Line {
    Near(f32),
    Far(f32),
}

#[derive(Clone, Copy)]
enum Cover {
    Plain(Color),
    Paving,
    Gravel,
}

struct Builder<'a> {
    platform: &'a Platform,
    dips: &'a [Vec2],
    far: &'a FarSide,
    station: &'a str,
    length: f32,
    random: SeededRandom,
    paving: Shape,
    gravel: Shape,
    parts: ModelBuilder,
}

impl Builder<'_> {
    fn chance(&mut self) -> f32 {
        self.random.sample() as f32
    }

    fn width_at(&self, along: f32) -> f32 {
        self.platform.width_at(along)
    }

    fn middle_at(&self, along: f32) -> f32 {
        self.width_at(along) / 2.0
    }

    fn height_at(&self, along: f32) -> f32 {
        self.platform.height_at(along, self.dips)
    }

    /// Metres across.
    fn on(&self, line: Line, along: f32) -> f32 {
        match line {
            Line::Near(across) => across,
            Line::Far(across) => self.width_at(along) - across,
        }
    }

    /// Where furniture stands: in the middle between two tracks, otherwise along the back.
    fn behind(&self, along: f32, from_back: f32) -> f32 {
        if self.far.has_track(along) { self.middle_at(along) } else { self.width_at(along) - from_back }
    }

    fn is_lowered(&self, along: f32, margin: f32) -> bool {
        let reach = self.platform.ramp_length() + margin;
        self.dips.iter().any(|dip| along > dip.x - reach && along < dip.y + reach)
    }

    fn is_in_dip(&self, along: f32, margin: f32) -> bool {
        self.dips.iter().any(|dip| along > dip.x - margin && along < dip.y + margin)
    }

    /// A place beside a crosswalk instead of on it.
    fn clear_of_people(&self, along: f32) -> f32 {
        match self.dips.iter().find(|dip| along > dip.x - 0.3 && along < dip.y + 0.3) {
            None => along,
            Some(dip) if along < f32::midpoint(dip.x, dip.y) => (dip.x - 0.3).max(0.5),
            Some(dip) => (dip.y + 0.3).min(self.length - 0.5),
        }
    }

    fn at(&self, along: f32, across: f32, up: f32) -> Vec3 {
        to_world(self.platform.point_at(along, across), up)
    }

    /// Stands on the platform: X points away from the track, Y up.
    fn frame_at(&self, along: f32, across: f32, up: f32) -> Affine3A {
        let (curve, at) = self.platform.curve_at(along);
        let outward = to_world(right_of(curve.heading_at(at)) * self.platform.side as f32, 0.0);
        let basis = Mat3::from_cols(outward, Vec3::Y, outward.cross(Vec3::Y));
        Affine3A::from_mat3_translation(basis, self.at(along, across, up))
    }

    /// The platform cut where a track along its far edge begins or ends, and whether it has one there.
    fn cut(&self, stations: &[f32]) -> Vec<(Vec<f32>, bool)> {
        let mut cuts: Vec<f32> = self.far.tracks.iter().flat_map(|t| [t.x, t.y]).chain([0.0, self.length]).collect();
        cuts.sort_by(f32::total_cmp);
        let parts = cuts.windows(2).filter(|cut| cut[1] - cut[0] > 0.01);
        parts
            .map(|cut| {
                let (from, to) = (cut[0], cut[1]);
                let between = stations.iter().copied().filter(|s| *s > from + 0.005 && *s < to - 0.005);
                let part = [from].into_iter().chain(between).chain([to]).collect();
                (part, self.far.has_track(f32::midpoint(from, to)))
            })
            .collect()
    }

    /// Distances along the platform where its surface bends, and in curves often enough for them to look round.
    fn stations(&self) -> Vec<f32> {
        const MOST: f32 = 3.0;
        let mut stations = self.steps(|curve_length, is_straight| if is_straight { curve_length } else { MOST });
        if let Some(widths) = self.platform.widths() {
            stations.extend((0..widths.len()).map(|i| self.length * i as f32 / (widths.len() - 1) as f32));
        }
        let ramp = self.platform.ramp_length();
        stations.extend(self.dips.iter().flat_map(|dip| [dip.x - ramp, dip.x, dip.y, dip.y + ramp]));
        // Two dips near each other meet halfway up.
        stations.extend(self.dips.windows(2).map(|pair| f32::midpoint(pair[0].y, pair[1].x)));
        in_order(stations, 0.0, self.length)
    }

    /// Evenly along every curve, at most as far apart as given for its length.
    fn steps(&self, apart: impl Fn(f32, bool) -> f32) -> Vec<f32> {
        let mut stations = Vec::new();
        let mut before = 0.0;
        for curve in self.platform.path() {
            let steps = ceil_to_int(curve.length / apart(curve.length, curve.is_straight())).max(1);
            stations.extend((0..=steps).map(|i| before + curve.length * i as f32 / steps as f32));
            before += curve.length;
        }
        stations
    }

    /// Lies all along the platform between two lines, each so many metres below its surface, where
    /// none is the ground. `outward` is given across the platform and up.
    fn strip(&mut self, cover: Cover, stations: &[f32], a: (Line, Option<f32>), b: (Line, Option<f32>), outward: Vec2) {
        let top = self.platform.top();
        for pair in stations.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let point = |along: f32, (line, below): (Line, Option<f32>)| {
                self.at(along, self.on(line, along), below.map_or(0.0, |below| self.height_at(along) - below))
            };
            let corners = [point(from, a), point(to, a), point(to, b), point(from, b)];
            let outward = self.frame_at(from, 0.0, 0.0).transform_vector3(outward.extend(0.0));
            let start = self.on(a.0, from);
            let across = Vec2::new(self.on(b.0, from) - start, a.1.unwrap_or(top) - b.1.unwrap_or(top));
            let area = (Vec2::new(from, start), Vec2::new(to, start + across.length()));
            match cover {
                Cover::Plain(color) => self.parts.face(corners, outward, color),
                Cover::Paving => add_textured(&mut self.paving, corners, area, outward),
                Cover::Gravel => add_textured(&mut self.gravel, corners, area, outward),
            }
        }
    }

    fn end_walls(&mut self, color: Color, inset: f32) {
        for (along, way) in [(0.0, -1.0), (self.length, 1.0)] {
            let to = self.width_at(along) - if self.far.has_track(along) { inset } else { 0.0 };
            let (curve, at) = self.platform.curve_at(along);
            let outward = to_world(direction(curve.heading_at(at)), 0.0) * way;
            let height = self.height_at(along);
            let corners = [(inset, 0.0), (to, 0.0), (to, height), (inset, height)];
            self.parts.face(corners.map(|(across, up)| self.at(along, across, up)), outward, color);
        }
    }

    fn build_modern(&mut self) {
        const INNER: f32 = COPING_WIDTH + TACTILE_WIDTH + LINE_WIDTH;
        let stations = self.stations();
        self.modern_edge(&stations, Line::Near, -1.0);
        for (part, has_track) in self.cut(&stations) {
            if has_track {
                self.modern_edge(&part, Line::Far, 1.0);
            } else {
                let back = Line::Far(0.0);
                self.strip(Cover::Plain(WALL), &part, (back, Some(0.0)), (back, None), Vec2::X);
                let (from, to) = (part[0], part[part.len() - 1]);
                let posts = ceil_to_int((to - from) / 2.0);
                let post = |i: i32| from + (to - from) * i as f32 / posts as f32;
                let posts: Vec<_> = (0..=posts).map(post).map(|a| (a, self.width_at(a) - 0.08)).collect();
                self.railing(&posts, true);
            }
            let far = Line::Far(if has_track { INNER } else { 0.0 });
            self.strip(Cover::Paving, &part, (Line::Near(INNER), Some(0.0)), (far, Some(0.0)), Vec2::Y);
        }
        self.end_walls(WALL, 0.12);

        for along in [0.08, self.length - 0.08] {
            if !self.is_lowered(along, 0.0) {
                let last = self.width_at(along) - if self.far.has_track(along) { 0.95 } else { 0.08 };
                self.railing(&[(along, 0.95), (along, self.middle_at(along)), (along, last)], false);
            }
        }
        if self.platform.has_roof && self.length > 2.0 * ROOF_FROM + PILLAR_SPACING {
            self.build_roof();
        } else {
            self.furnish_open();
        }
        if !self.is_lowered(self.length * 0.3, 1.0) {
            self.grit_bin(self.length * 0.3);
        }
    }

    fn modern_edge(&mut self, stations: &[f32], line: fn(f32) -> Line, outward: f32) {
        let (level, below, out) = (Some(0.0), Some(COPING_DEPTH), Vec2::X * outward);
        let coping = Cover::Plain(COPING);
        self.strip(coping, stations, (line(0.0), level), (line(COPING_WIDTH), level), Vec2::Y);
        self.strip(coping, stations, (line(0.0), level), (line(0.0), below), out);
        self.strip(coping, stations, (line(0.0), below), (line(0.12), below), Vec2::NEG_Y);
        self.strip(Cover::Plain(WALL), stations, (line(0.12), below), (line(0.12), None), out);
        for i in 0..4 {
            let at = COPING_WIDTH + 0.1 * i as f32;
            self.strip(coping, stations, (line(at), level), (line(at + 0.06), level), Vec2::Y);
            self.strip(Cover::Plain(TACTILE), stations, (line(at + 0.06), level), (line(at + 0.1), level), Vec2::Y);
        }
        let from = COPING_WIDTH + TACTILE_WIDTH;
        let painted = Cover::Plain(YELLOW_LINE);
        self.strip(painted, stations, (line(from), level), (line(from + LINE_WIDTH), level), Vec2::Y);
        // Joints between the wall's blocks.
        for along in spread(self.length, 2.0).filter(|a| is_between(stations, *a)) {
            let height = self.height_at(along) - COPING_DEPTH;
            let place = self.frame_at(along, self.on(line(0.12), along), height / 2.0);
            self.parts.block_at(place, vec3(0.03, height, 0.05), JOINT);
        }
    }

    /// Posts with two rails, left out where people cross, given by where they stand along and across.
    /// Buildings may open onto the platform where it runs along the back.
    fn railing(&mut self, posts: &[(f32, f32)], has_doors: bool) {
        let is_open = |along: f32| {
            self.is_in_dip(along, 0.2)
                || has_doors && self.far.doors.iter().any(|door| along > door.x && along < door.y)
        };
        let mut bars = Vec::new();
        for (i, &(along, across)) in posts.iter().enumerate() {
            if is_open(along) {
                continue;
            }
            let foot = self.height_at(along);
            bars.push((self.at(along, across, foot), self.at(along, across, foot + 1.1)));
            if let Some(&(next, next_across)) = posts.get(i + 1).filter(|next| !is_open(next.0)) {
                bars.extend([0.55, 1.1].map(|up| {
                    (self.at(along, across, foot + up), self.at(next, next_across, self.height_at(next) + up))
                }));
            }
        }
        for (from, to) in bars {
            self.parts.bar(from, to, 0.05, STEEL);
        }
    }

    fn build_roof(&mut self) {
        const THICKNESS: f32 = 0.07;
        let (from, to) = (ROOF_FROM, self.length - ROOF_FROM);
        let stations = in_order(self.steps(|_, _| ROOF_PIECE).into_iter().chain([from, to]).collect(), from, to);
        let top = self.platform.top();
        let ridge = top + ROOF_LOW;
        for way in [-1.0, 1.0] {
            // The middle, the outer edge and the height there.
            let across = |builder: &Self, along: f32| {
                let middle = builder.middle_at(along);
                (middle, middle + way * (middle - ROOF_INSET), top + roof_edge(middle))
            };
            for (i, pair) in stations.windows(2).enumerate() {
                let (a, b) = (pair[0], pair[1]);
                let ((middle_a, outer_a, edge_a), (middle_b, outer_b, edge_b)) = (across(self, a), across(self, b));
                // Corrugated sheets, seen from afar as light and darker stripes.
                let color = if i % 2 == 0 { SHEET } else { SHEET.darkened(0.10) };
                for (lift, outward, tone) in [(THICKNESS, Vec3::Y, color), (0.0, Vec3::NEG_Y, color.darkened(0.12))] {
                    let sheet = [
                        self.at(a, middle_a, ridge + lift),
                        self.at(b, middle_b, ridge + lift),
                        self.at(b, outer_b, edge_b + lift),
                        self.at(a, outer_a, edge_a + lift),
                    ];
                    self.parts.face(sheet, outward, tone);
                }
                let rim = [
                    self.at(a, outer_a, edge_a),
                    self.at(b, outer_b, edge_b),
                    self.at(b, outer_b, edge_b + THICKNESS),
                    self.at(a, outer_a, edge_a + THICKNESS),
                ];
                let outward = self.frame_at(a, 0.0, 0.0).transform_vector3(Vec3::X * way);
                self.parts.face(rim, outward, STEEL);
                // Beams along the roof.
                let beam = |along: f32, (middle, outer, edge): (f32, f32, f32)| {
                    self.at(along, lerp(middle, outer, 0.6), lerp(ridge, edge, 0.6) - 0.05)
                };
                let (start, end) = (beam(a, (middle_a, outer_a, edge_a)), beam(b, (middle_b, outer_b, edge_b)));
                self.parts.bar(start, end, 0.10, DARK);
                if way > 0.0 {
                    self.parts.bar(self.at(a, middle_a, ridge), self.at(b, middle_b, ridge), 0.16, STEEL);
                }
            }
            for end in [from, to] {
                let (middle, outer, edge) = across(self, end);
                self.parts.bar(self.at(end, middle, ridge + 0.03), self.at(end, outer, edge + 0.03), 0.10, STEEL);
            }
        }

        let pillars: Vec<f32> = spread(to - from, PILLAR_SPACING).map(|a| self.clear_of_people(from + a)).collect();
        for (i, &along) in pillars.iter().enumerate() {
            self.pillar(i, along, pillars.get(i + 1).copied());
        }
        for along in [from + 0.1, to - 0.1] {
            const POST: f32 = 2.2;
            let board = (self.width_at(along) - 1.4).min(2.4);
            let frame = self.frame_at(along, self.middle_at(along), 0.0);
            self.name_board(frame, top + POST + board * BOARD_SHAPE / 2.0, board, 0.0);
            if !self.is_lowered(along, 0.0) {
                self.parts.block_at(moved(frame, 0.0, top + POST / 2.0, 0.0), vec3(0.18, POST, 0.10), WHITE);
            }
        }
    }

    /// A pillar of the roof and what hangs or stands between it and the next one.
    fn pillar(&mut self, i: usize, along: f32, next: Option<f32>) {
        let top = self.platform.top();
        let ridge = top + ROOF_LOW;
        let (foot, middle) = (self.height_at(along), self.middle_at(along));
        let edge = roof_edge(middle);
        let frame = self.frame_at(along, middle, 0.0);
        let post = moved(frame, 0.0, f32::midpoint(foot, ridge), 0.0);
        self.parts.block_at(post, vec3(0.20, ridge - foot, 0.26), DARK);
        self.parts.block_at(moved(frame, 0.0, foot + 0.08, 0.0), vec3(0.36, 0.16, 0.42), DARK);
        for way in [-1.0, 1.0] {
            let reach = way * (middle - ROOF_INSET - 0.25);
            self.bar(frame, vec3(0.0, ridge - 0.35, 0.0), vec3(reach, top + edge - 0.12, 0.0), 0.14, DARK);
            // Lamps halfway to the next pillar.
            if let Some(next) = next {
                let across = middle + way * (middle - ROOF_INSET) * 0.35;
                let place = self.frame_at(f32::midpoint(along, next), across, top + lerp(ROOF_LOW, edge, 0.35) - 0.04);
                self.lamp(place, Vec2::new(0.07, 0.6));
            }
        }
        // To be read from the trains.
        if let Some(next) = next.filter(|_| i % 3 == 1) {
            let between = f32::midpoint(along, next);
            let hung = self.frame_at(between, self.middle_at(between), 0.0);
            self.name_board(hung, top + 2.55, 2.4, FRAC_PI_2);
            for at in [-0.9, 0.9] {
                self.bar(hung, vec3(0.0, top + 2.85, at), vec3(0.0, ridge, at), 0.04, DARK);
            }
        }
        if i.is_multiple_of(2) {
            self.sector(frame, top, char::from(b'A' + (i / 2).min(25) as u8));
        } else if i % 4 == 1 && 2.0 * middle >= 4.5 {
            self.departures(along, top);
        }
        if i % 2 == 1 && !self.is_lowered(along - 2.2, 1.2) && along > 5.0 {
            self.bench(along - 2.2, self.middle_at(along - 2.2));
        }
    }

    fn bar(&mut self, frame: Affine3A, from: Vec3, to: Vec3, thickness: f32, color: Color) {
        self.parts.bar(frame.transform_point3(from), frame.transform_point3(to), thickness, color);
    }

    /// Shines down. Its size is given in halves.
    fn lamp(&mut self, place: Affine3A, half: Vec2) {
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let corners = corners.map(|(x, z)| place.transform_point3(vec3(x * half.x, 0.0, z * half.y)));
        self.parts.glowing_face(corners, Vec3::NEG_Y, LIT);
    }

    /// Letters on both sides of a pillar.
    fn sector(&mut self, frame: Affine3A, top: f32, letter: char) {
        for way in [-0.32, 0.32] {
            let sign = moved(frame, way, top + 2.35, 0.0);
            self.parts.block_at(sign, vec3(0.40, 0.44, 0.05), WHITE);
            for face in [0.0, PI] {
                let face = sign * facing(Vec3::ZERO, face);
                self.parts.block_at(moved(face, 0.0, 0.0, 0.02), vec3(0.36, 0.40, 0.03), BLUE);
                self.parts.write(moved(face, 0.0, -0.01, 0.045), &letter.to_string(), 0.34, WHITE, Style::USUAL);
            }
        }
    }

    /// Hanging boards with a screen on both faces and a clock beside it.
    fn departures(&mut self, along: f32, top: f32) {
        let middle = self.middle_at(along);
        for way in [-0.55, 0.55] {
            let board = self.frame_at(along, middle + way * (middle - ROOF_INSET), top + 2.55);
            self.parts.block_at(board, vec3(1.3, 0.42, 0.16), BLUE.darkened(0.35));
            for at in [-0.5, 0.5] {
                self.bar(board, vec3(at, 0.2, 0.0), vec3(at, ROOF_LOW - 2.35, 0.0), 0.04, DARK);
            }
            for face in [-1.0, 1.0] {
                let on = |x: f32, y: f32, out: f32| board.transform_point3(vec3(x, y, face * out));
                let screen = [(-0.24, -0.15), (0.60, -0.15), (0.60, 0.15), (-0.24, 0.15)].map(|(x, y)| on(x, y, 0.09));
                self.parts.glowing_face(screen, board.transform_vector3(Vec3::Z * face), SCREEN);
                self.parts.cylinder(on(-0.43, 0.0, 0.05), on(-0.43, 0.0, 0.10), 0.15, 16, WHITE);
                self.parts.bar(on(-0.43, 0.0, 0.105), on(-0.43, 0.11, 0.105), 0.015, DARK);
                self.parts.bar(on(-0.43, 0.0, 0.105), on(-0.36, 0.03, 0.105), 0.015, DARK);
            }
        }
    }

    /// Lamps, benches and signs of a platform without a roof.
    fn furnish_open(&mut self) {
        for along in spread(self.length, 25.0) {
            let along = self.clear_of_people(along);
            let frame = self.frame_at(along, self.behind(along, 0.5), self.height_at(along));
            let foot = Vec3::from(frame.translation);
            self.parts.cylinder(foot, foot + Vec3::Y * 5.0, 0.06, 8, STEEL);
            let ways: &[f32] = if self.far.has_track(along) { &[-1.0, 1.0] } else { &[-1.0] };
            for way in ways {
                self.bar(frame, vec3(0.0, 4.95, 0.0), vec3(way * 0.9, 5.05, 0.0), 0.06, STEEL);
                self.parts.block_at(moved(frame, way * 0.75, 5.03, 0.0), vec3(0.6, 0.07, 0.24), DARK);
                self.lamp(moved(frame, way * 0.75, 4.985, 0.0), Vec2::new(0.25, 0.09));
            }
            let bench = along + 6.0;
            if bench < self.length - 1.5 && !self.is_lowered(bench, 1.2) {
                self.bench(bench, self.behind(bench, 0.6));
            }
        }
        let signs = round_to_int(self.length / 80.0).max(1);
        for at in spread(self.length, self.length / signs as f32) {
            // Not at the lamp that may stand in the middle.
            let along = self.clear_of_people(at + 3.0);
            let frame = self.frame_at(along, self.behind(along, 0.5), self.height_at(along));
            for post in [-1.0, 1.0] {
                self.bar(frame, vec3(0.0, 0.0, post), vec3(0.0, 2.9, post), 0.08, STEEL);
            }
            self.name_board(frame, 2.6, 2.4, FRAC_PI_2);
        }
    }

    /// Blue with a pale rim, to be read from both sides: the station's name, and below it the
    /// platform's number.
    fn name_board(&mut self, frame: Affine3A, up: f32, width: f32, turn: f32) {
        let number = self.platform.number;
        let (name, note) = match self.platform.style {
            StationStyle::Old => (self.station.to_uppercase(), format!("nástupiště {}", roman(number))),
            StationStyle::Modern => (self.station.to_owned(), format!("Nástupiště {number}")),
        };
        // Letters are a little more than half as wide as they are tall.
        let tall = (width * 0.15).min((width - 0.2) / (0.62 * name.chars().count().max(1) as f32));
        let height = width * BOARD_SHAPE;
        let board = frame * facing(Vec3::Y * up, turn);
        self.parts.block_at(board, vec3(width, height, 0.06), WHITE);
        for face in [0.0, PI] {
            let face = board * facing(Vec3::ZERO, face);
            self.parts.block_at(moved(face, 0.0, 0.0, 0.025), vec3(width - 0.06, height - 0.06, 0.03), BLUE);
            self.parts.write(moved(face, 0.0, height * 0.13, 0.05), &name, tall, WHITE, Style::USUAL);
            self.parts.write(moved(face, 0.0, -height * 0.29, 0.05), &note, width * 0.07, WHITE, Style::USUAL);
        }
    }

    fn bench(&mut self, along: f32, across: f32) {
        let frame = self.frame_at(along, across, self.height_at(along));
        for at in [-0.7, 0.7] {
            self.parts.block_at(moved(frame, 0.0, 0.21, at), vec3(0.40, 0.42, 0.06), DARK);
            self.bar(frame, vec3(0.18, 0.42, at), vec3(0.26, 0.86, at), 0.05, DARK);
        }
        for at in [-0.15, 0.0, 0.15] {
            self.parts.block_at(moved(frame, at, 0.45, 0.0), vec3(0.12, 0.04, 1.7), WOOD);
        }
        for up in [0.62, 0.78] {
            let place = moved(frame, 0.20 + (up - 0.5) * 0.18, up, 0.0);
            self.parts.block_at(place, vec3(0.04, 0.11, 1.7), WOOD);
        }
    }

    fn grit_bin(&mut self, along: f32) {
        let frame = self.frame_at(along, self.middle_at(along), self.height_at(along));
        self.parts.block_at(moved(frame, 0.0, 0.36, 0.0), vec3(0.62, 0.64, 1.0), YELLOW);
        self.parts.block_at(moved(frame, 0.0, 0.74, 0.0), vec3(0.74, 0.14, 1.14), YELLOW.lightened(0.1));
    }

    fn build_old(&mut self) {
        let stations = self.stations();
        self.old_edge(&stations, Line::Near, -1.0);
        for (part, has_track) in self.cut(&stations) {
            let level = Some(0.0);
            if has_track {
                self.old_edge(&part, Line::Far, 1.0);
            } else {
                let foot = (Line::Far(-OLD_SLOPE), None);
                self.strip(Cover::Gravel, &part, (Line::Far(0.0), level), foot, Vec2::new(0.4, 1.0));
            }
            let far = Line::Far(if has_track { OLD_COPING } else { 0.0 });
            self.strip(Cover::Gravel, &part, (Line::Near(OLD_COPING), level), (far, level), Vec2::Y);
        }
        self.end_walls(OLD_WALL, 0.06);

        let room = self.platform.width - 2.0 * OLD_COPING;
        for _ in 0..ceil_to_int(self.length * room / 14.0) {
            let along = self.chance() * self.length;
            let across = OLD_COPING + self.chance() * room;
            let size = 0.8 + self.chance();
            self.tuft(along, across, size);
        }

        let lamps: Vec<f32> = spread(self.length, 35.0).map(|along| self.clear_of_people(along)).collect();
        for (i, &along) in lamps.iter().enumerate() {
            let frame = self.frame_at(along, self.behind(along, 0.4), self.height_at(along));
            let foot = Vec3::from(frame.translation);
            self.parts.cylinder(foot, foot + Vec3::Y * 4.4, 0.07, 8, STEEL);
            self.bar(frame, vec3(0.0, 4.4, 0.0), vec3(-0.35, 4.75, 0.0), 0.07, STEEL);
            self.bar(frame, vec3(-0.35, 4.75, 0.0), vec3(-0.95, 4.80, 0.0), 0.07, STEEL);
            self.parts.block_at(moved(frame, -0.95, 4.78, 0.0), vec3(0.60, 0.12, 0.28), WHITE);
            self.lamp(moved(frame, -0.95, 4.715, 0.0), Vec2::new(0.25, 0.1));
            if i == 0 || i == lamps.len() - 1 {
                self.name_board(frame, 3.0, 2.0, 0.0);
            }
            let bench = along + 5.0;
            if self.platform.width >= 2.2 && bench < self.length - 1.5 && !self.is_lowered(bench, 1.2) {
                self.bench(bench, self.behind(bench, 0.5));
            }
        }
        if *self.far == FarSide::default() && self.platform.width >= 2.0 {
            self.rusty_rail();
        }
    }

    fn old_edge(&mut self, stations: &[f32], line: fn(f32) -> Line, outward: f32) {
        let (level, below, out) = (Some(0.0), Some(0.16), Vec2::X * outward);
        let edge = Cover::Plain(OLD_EDGE);
        self.strip(edge, stations, (line(0.0), level), (line(OLD_COPING), level), Vec2::Y);
        self.strip(edge, stations, (line(0.0), level), (line(0.0), below), out);
        self.strip(edge, stations, (line(0.0), below), (line(0.06), below), Vec2::NEG_Y);
        self.strip(Cover::Plain(OLD_WALL), stations, (line(0.06), below), (line(0.06), None), out);
        // The blocks of the edge do not quite meet, and grass grows in some of the joints.
        for along in spread(self.length, 1.2).filter(|a| is_between(stations, *a)) {
            if self.is_in_dip(along, 0.0) {
                continue;
            }
            let frame = self.frame_at(along, self.on(line(OLD_COPING / 2.0), along), self.height_at(along));
            self.parts.block_at(moved(frame, 0.0, -0.075, 0.0), vec3(OLD_COPING + 0.01, 0.16, 0.035), OLD_JOINT);
            if self.chance() < 0.22 {
                let size = 0.5 + self.chance();
                self.tuft(along, self.on(line(OLD_COPING + 0.05), along), size);
            }
        }
    }

    /// A short piece of handrail behind the middle of the platform.
    fn rusty_rail(&mut self) {
        let from = self.length / 2.0 - 4.0;
        let posts: Vec<f32> = (0..5).map(|i| from + i as f32 * 2.0).collect();
        if posts.iter().any(|&a| a < 0.0 || a + 2.0 > self.length || self.is_lowered(a, 2.0)) {
            return;
        }
        let on = |builder: &Self, along: f32, up: f32| {
            builder.at(along, builder.width_at(along) - 0.1, builder.height_at(posts[0]) + up)
        };
        for &along in &posts {
            self.parts.bar(on(self, along, 0.0), on(self, along, 1.0), 0.05, RUST);
        }
        for pair in posts.windows(2) {
            for up in [0.5, 1.0] {
                self.parts.bar(on(self, pair[0], up), on(self, pair[1], up), 0.05, RUST);
            }
        }
    }

    /// A few blades of grass.
    fn tuft(&mut self, along: f32, across: f32, size: f32) {
        if along < 0.4 || along > self.length - 0.4 || self.is_in_dip(along, 0.0) {
            return;
        }
        let foot = self.at(along, across, self.height_at(along));
        for _ in 0..7 {
            let way = Quat::from_rotation_y(self.chance() * TAU) * Vec3::X;
            let side = way.cross(Vec3::Y) * 0.016 * size;
            let root = foot + way * 0.04 * size;
            let tip = foot + way * 0.12 * size + Vec3::Y * (0.06 + 0.12 * self.chance()) * size;
            // Seen from both sides.
            for face in [-1.0, 1.0] {
                let color = GRASS.lightened(self.chance() * 0.18);
                let blade = [root - side, root + side, tip + side * 0.4, tip - side * 0.4];
                self.parts.face(blade, (Vec3::Y - way) * face, color);
            }
        }
    }
}

fn is_between(stations: &[f32], along: f32) -> bool {
    along >= stations[0] && along <= stations[stations.len() - 1]
}

/// Sorted, without those that are outside or almost in the same place.
fn in_order(mut stations: Vec<f32>, from: f32, to: f32) -> Vec<f32> {
    stations.retain(|station| (from..=to).contains(station));
    stations.sort_by(f32::total_cmp);
    stations.dedup_by(|next, kept| *next - *kept <= 0.005);
    stations
}

/// The area is that of the texture at the first and the third corner.
fn add_textured(shape: &mut Shape, corners: [Vec3; 4], (from, to): (Vec2, Vec2), outward: Vec3) {
    let [a, b, c, d] = corners;
    let normal = (c - a).cross(d - b).normalize_or_zero();
    let mut all = [(a, from), (b, Vec2::new(to.x, from.y)), (c, to), (d, Vec2::new(from.x, to.y))];
    let is_turned = normal.dot(outward) < 0.0;
    if is_turned {
        all.swap(1, 3);
    }
    let first = shape.vertices.len() as u32;
    for (corner, uv) in all {
        shape.vertices.push(corner);
        shape.normals.push(if is_turned { -normal } else { normal });
        shape.uvs.push(uv);
    }
    shape.fan(first, 4);
}

fn roman(mut number: i32) -> String {
    let mut text = String::new();
    for (value, digits) in [(50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] {
        while number >= value {
            text.push_str(digits);
            number -= value;
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Look, check_faces};
    use sim::tracks::TrackCurve;

    fn check(style: StationStyle, has_roof: bool, far: FarSide, curvature: f32) {
        let path = vec![TrackCurve::new(Vec2::ZERO, 0.3, 60.0, 0.0), TrackCurve::new(Vec2::ONE, 0.3, 40.0, curvature)];
        let mut platform = Platform::new(path, 1, 5.0, Some(vec![5.0, 6.0, 4.0]), style);
        (platform.id, platform.has_roof) = (7, has_roof);
        let top = platform.top();
        let look = PlatformLook { platform, dips: vec![Vec2::new(30.0, 32.5)], far, station: "Žďár".into() };
        for part in look.build() {
            let Look::Own(paint, shape) = part.look else { panic!("it stands in one place") };
            check_faces(&format!("{style:?} {paint:?}"), &shape);
            assert!(shape.bounds().min().y > -0.01);
            if paint == Paint::Paving {
                assert!((shape.bounds().max().y - top).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn platforms_of_all_kinds_are_whole() {
        let between = FarSide { tracks: vec![Vec2::new(20.0, 100.0)], doors: Vec::new() };
        let beside = FarSide { tracks: Vec::new(), doors: vec![Vec2::new(50.0, 60.0)] };
        for style in [StationStyle::Modern, StationStyle::Old] {
            check(style, style == StationStyle::Modern, between.clone(), 0.002);
            check(style, false, beside.clone(), -0.002);
        }
    }

    #[test]
    fn a_very_long_platform_is_whole() {
        let path = vec![TrackCurve::new(Vec2::ZERO, 0.0, 3400.0, 0.0)];
        let mut platform = Platform::new(path, 1, 5.0, None, StationStyle::Modern);
        platform.has_roof = true;
        let far = FarSide { tracks: vec![Vec2::new(0.0, 3400.0)], doors: Vec::new() };
        let look = PlatformLook { platform, dips: Vec::new(), far, station: "Žďár".into() };
        for part in look.build() {
            let Look::Own(paint, shape) = part.look else { panic!("it stands in one place") };
            check_faces(&format!("{paint:?}"), &shape);
            if paint == Paint::Paving {
                assert!(shape.bounds().max().x - shape.bounds().min().x > 3399.0);
            }
        }
    }

    #[test]
    fn numbers_are_written_as_the_romans_did() {
        assert_eq!([1, 4, 9, 14, 40, 49].map(roman), ["I", "IV", "IX", "XIV", "XL", "XLIX"]);
    }
}
