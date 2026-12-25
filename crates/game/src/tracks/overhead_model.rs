//! Builds the wires, arms, lattice masts and gantries of segments that are near each other.

use super::mesher::{Ends, place, sweep, turned, upright};
use crate::detail::rows;
use crate::model::{Model, Part, Seen};
use crate::model_builder::{ModelBuilder, at};
use crate::paint::Paint;
use bevy::color::Color;
use glam::{Affine3A, Mat3, Vec2, Vec3};
use sim::math::round_to_int;
use sim::tracks::overhead::{HANGER_OFFSET, OverheadLine, POLE_OFFSET, WireSupport};
use sim::tracks::{Catenary, TrackCurve, WIRE_HEIGHT};
use std::sync::LazyLock;

/// The underside of a beam, where signals hang.
pub const BEAM_BOTTOM: f32 = 8.1;
pub const BEAM_DEPTH: f32 = 0.5;
/// The upper wire, which carries the one that trains touch.
pub const CARRIER_HEIGHT: f32 = 7.4;
pub const BEAM_TOP: f32 = 8.65;
pub const POLE_HEIGHT: f32 = 8.2;

const POLE_WIDTH: f32 = 0.38;
const TOWER_HEIGHT: f32 = 9.3;
const TOWER_WIDTH: f32 = 0.56;
const BEAM_MODULE: f32 = 1.2;
/// Beside a mast that keeps wires taut, along the track.
const WHEEL_OFFSET: f32 = 0.55;
const ANCHOR_SPAN: f32 = 20.0;
const ANCHOR_CONTACT: f32 = 6.5;
const ANCHOR_THICKNESS: f32 = 0.05;
/// A neutral section's insulators, from its end.
const CUT_FROM: f32 = 1.5;
const CUT_LENGTH: f32 = 1.4;
/// Metres from which plain bars stand for all the lattice.
const LATTICE_SEEN: f32 = 260.0;

const MAST_DC: Color = Color::srgb(0.36, 0.45, 0.40);
const MAST_AC: Color = Color::srgb(0.62, 0.66, 0.69);
const CONCRETE: Color = Color::srgb(0.68, 0.67, 0.63);
const STEEL: Color = Color::srgb(0.45, 0.47, 0.49);
const INSULATOR: Color = Color::srgb(0.45, 0.20, 0.13);
const WARNING_YELLOW: Color = Color::srgb(0.95, 0.78, 0.08);
const WARNING_BLACK: Color = Color::srgb(0.08, 0.08, 0.08);

/// What something looks like, and what stands for it far away.
struct Piece {
    near: Model,
    far: Model,
}

impl Piece {
    fn new(near: impl FnOnce(&mut ModelBuilder), far: impl FnOnce(&mut ModelBuilder)) -> Self {
        Self { near: ModelBuilder::make(near), far: ModelBuilder::make(far) }
    }
}

/// The pieces of one power system. Every mast of a kind shares a model.
struct Pieces {
    pole: Piece,
    tower: Piece,
    taut_tower: Piece,
    beam: Piece,
    pole_arm: Piece,
    beam_arm: Piece,
}

static DC: LazyLock<Pieces> = LazyLock::new(|| Pieces::new(MAST_DC, 0.35));
// Higher voltage needs longer insulators.
static AC: LazyLock<Pieces> = LazyLock::new(|| Pieces::new(MAST_AC, 0.75));

static CUT: LazyLock<Model> = LazyLock::new(|| {
    ModelBuilder::make(|b| {
        for height in [WIRE_HEIGHT + 0.025, CARRIER_HEIGHT + 0.025] {
            b.cylinder(at(0.0, height, 0.0), at(0.0, height, CUT_LENGTH), 0.06, 6, INSULATOR);
            for along in steps(0.1, CUT_LENGTH, 0.2) {
                b.cylinder(at(0.0, height, along), at(0.0, height, along + 0.08), 0.14, 8, INSULATOR);
            }
        }
    })
});

/// A wire one metre long and thick, to be stretched between two points.
static ANCHOR_WIRE: LazyLock<Model> = LazyLock::new(|| {
    let mut model = ModelBuilder::make(|b| b.block(Vec3::ZERO, Vec3::ONE, Color::WHITE));
    (model[0].0, model[0].1.colors) = (Paint::Wire, Vec::new());
    model
});

pub fn build(lines: &[OverheadLine]) -> Vec<Part> {
    let mut parts = Vec::new();
    for is_dc in [true, false] {
        let system: Vec<_> =
            lines.iter().filter(|l| (l.segment.equipment.catenary == Catenary::Dc3kV) == is_dc).collect();
        if !system.is_empty() {
            add_system(&mut parts, &system, is_dc);
        }
    }

    let mut cuts = Vec::new();
    for line in lines {
        let curve = &line.segment.curve;
        if line.is_cut_at_start {
            cuts.push(place(curve, CUT_FROM, 0.0, 0.0));
        }
        if line.is_cut_at_end {
            cuts.push(place(curve, curve.length - CUT_FROM - CUT_LENGTH, 0.0, 0.0));
        }
    }
    if !cuts.is_empty() {
        parts.push(Part::shared(&CUT, cuts));
    }
    parts
}

/// All that belongs to one power system.
fn add_system(parts: &mut Vec<Part>, lines: &[&OverheadLine], is_dc: bool) {
    let pieces: &'static Pieces = if is_dc { &DC } else { &AC };
    let wires: Vec<_> = lines
        .iter()
        .filter(|l| l.wire_to - l.wire_from > 0.1)
        .map(|l| l.segment.curve.slice(l.wire_from, l.wire_to))
        .collect();
    if !wires.is_empty() {
        let outlines = wire_outlines(is_dc);
        let outlines: Vec<&[Vec2]> = outlines.iter().map(|o| o.as_slice()).collect();
        parts.push(Part::own(Paint::Wire, sweep(&wires, Ends::Open, &outlines)).shadowless());
    }

    let mut add = |piece: &'static Piece, places: &dyn Fn(&OverheadLine) -> Vec<(f32, Affine3A)>| {
        let tracks: Vec<_> = lines.iter().map(|line| (line.segment.curve, places(line))).collect();
        for row in rows(&tracks) {
            parts.push(Part::shared(&piece.near, row.clone()).seen(Seen::Within(LATTICE_SEEN)));
            parts.push(Part::shared(&piece.far, row).seen(Seen::Beyond(LATTICE_SEEN)).shadowless());
        }
    };
    add(&pieces.pole_arm, &|line| arms(line, false));
    add(&pieces.beam_arm, &|line| arms(line, true));
    add(&pieces.pole, &|line| feet(line, |s| !s.has_beam() && s.tension == 0));
    add(&pieces.tower, &|line| feet(line, |s| s.has_beam() && s.tension == 0));
    add(&pieces.taut_tower, &|line| feet(line, |s| s.tension != 0));
    add(&pieces.beam, &|line| line.supports.iter().flat_map(|s| beam_places(&line.segment.curve, s)).collect());

    let anchors: Vec<_> = lines
        .iter()
        .flat_map(|line| {
            let taut = line.supports.iter().filter(|s| !s.has_beam() && s.tension != 0);
            taut.flat_map(|support| anchor_wires(line, support))
        })
        .collect();
    if !anchors.is_empty() {
        parts.push(Part::shared(&ANCHOR_WIRE, anchors).shadowless());
    }
}

fn wire_outlines(is_dc: bool) -> Vec<[Vec2; 4]> {
    // 3 kV carries far more current, hence the twin contact wire.
    if is_dc {
        vec![
            upright(-0.12, 0.05, WIRE_HEIGHT, WIRE_HEIGHT + 0.05),
            upright(0.12, 0.05, WIRE_HEIGHT, WIRE_HEIGHT + 0.05),
            upright(0.0, 0.07, CARRIER_HEIGHT, CARRIER_HEIGHT + 0.07),
        ]
    } else {
        vec![
            upright(0.0, 0.05, WIRE_HEIGHT, WIRE_HEIGHT + 0.05),
            upright(0.0, 0.05, CARRIER_HEIGHT, CARRIER_HEIGHT + 0.05),
        ]
    }
}

/// Models of arms have their holder on the right.
fn arms(line: &OverheadLine, from_beam: bool) -> Vec<(f32, Affine3A)> {
    let hangs = line.hangs.iter().filter(|h| h.is_from_beam == from_beam);
    hangs
        .map(|hang| {
            let there = place(&line.segment.curve, hang.along, 0.0, 0.0);
            (hang.along, if hang.holder < 0.0 { turned(there) } else { there })
        })
        .collect()
}

fn feet(line: &OverheadLine, which: impl Fn(&WireSupport) -> bool) -> Vec<(f32, Affine3A)> {
    let supports = line.supports.iter().filter(|s| which(s));
    supports
        .flat_map(|support| {
            support.feet.iter().map(|offset| {
                let there = place(&line.segment.curve, support.along, *offset, 0.0);
                (support.along, if support.tension < 0 { turned(there) } else { there })
            })
        })
        .collect()
}

/// Pieces of beam, stretched a little to fit.
fn beam_places(curve: &TrackCurve, support: &WireSupport) -> Vec<(f32, Affine3A)> {
    if !support.has_beam() {
        return Vec::new();
    }
    let length = support.beam_to - support.beam_from;
    let count = round_to_int(length / BEAM_MODULE).max(1);
    let stretch = Affine3A::from_scale(Vec3::new(length / count as f32 / BEAM_MODULE, 1.0, 1.0));
    (0..count)
        .map(|i| {
            let right = support.beam_from + length * (i as f32 + 0.5) / count as f32;
            (support.along, place(curve, support.along, right, 0.0) * stretch)
        })
        .collect()
}

/// The ends of the wires, which leave the track for the wheels on the last mast.
fn anchor_wires(line: &OverheadLine, support: &WireSupport) -> [Affine3A; 2] {
    let curve = &line.segment.curve;
    let tension = support.tension as f32;
    let span = ANCHOR_SPAN.min((line.wire_to - line.wire_from) * 0.8);
    [(CARRIER_HEIGHT, CARRIER_HEIGHT), (ANCHOR_CONTACT, WIRE_HEIGHT + 0.05)].map(|(on_mast, on_wire)| {
        let mast: Vec3 =
            place(curve, support.along - tension * WHEEL_OFFSET, support.feet[0], on_mast).translation.into();
        let wire: Vec3 = place(curve, support.along - tension * span, 0.0, on_wire).translation.into();
        let ahead = (wire - mast).normalize();
        let side = ahead.cross(Vec3::Y).normalize();
        let basis = Mat3::from_cols(
            side * ANCHOR_THICKNESS,
            side.cross(ahead) * ANCHOR_THICKNESS,
            -ahead * mast.distance(wire),
        );
        Affine3A::from_mat3_translation(basis, (mast + wire) / 2.0)
    })
}

impl Pieces {
    fn new(mast: Color, insulator: f32) -> Self {
        let pole_holder = POLE_OFFSET - POLE_WIDTH / 2.0;
        let post = |b: &mut ModelBuilder, height: f32, width: f32| {
            b.block(Vec3::new(0.0, height / 2.0, 0.0), Vec3::new(width, height, width), mast);
        };
        let tubes = |b: &mut ModelBuilder, holder: f32| {
            b.bar(Vec3::new(holder, 6.25, 0.0), Vec3::new(0.0, CARRIER_HEIGHT, 0.0), 0.09, mast);
            b.bar(Vec3::new(holder, 7.9, 0.0), Vec3::new(0.0, CARRIER_HEIGHT, 0.0), 0.06, mast);
        };
        Self {
            pole: Piece::new(
                |b| {
                    add_foundation(b, 0.8);
                    add_lattice(b, POLE_HEIGHT, POLE_WIDTH, 0.1, 0.055, 0.75, mast);
                },
                |b| post(b, POLE_HEIGHT, 0.26),
            ),
            tower: Piece::new(|b| add_tower(b, mast), |b| post(b, TOWER_HEIGHT, 0.38)),
            taut_tower: Piece::new(
                |b| {
                    add_tower(b, mast);
                    add_weights(b, mast);
                },
                |b| {
                    post(b, TOWER_HEIGHT, 0.38);
                    for side in [-1.0, 1.0] {
                        let middle = Vec3::new(0.0, 2.4, side * (WHEEL_OFFSET + 0.12));
                        b.block(middle, Vec3::new(0.5, 2.6, 0.5), CONCRETE);
                    }
                },
            ),
            beam: Piece::new(
                |b| add_beam(b, mast),
                |b| {
                    let middle = Vec3::new(0.0, (BEAM_BOTTOM + BEAM_TOP) / 2.0, 0.0);
                    b.block(middle, Vec3::new(BEAM_MODULE, 0.32, 0.32), mast);
                },
            ),
            pole_arm: Piece::new(|b| add_arm(b, pole_holder, insulator, mast), |b| tubes(b, pole_holder)),
            beam_arm: Piece::new(
                |b| {
                    let (low, high) = (6.15, BEAM_BOTTOM + 0.1);
                    b.bar(Vec3::new(HANGER_OFFSET, low, 0.0), Vec3::new(HANGER_OFFSET, high, 0.0), 0.12, mast);
                    add_arm(b, HANGER_OFFSET, insulator * 0.6, mast);
                },
                |b| tubes(b, HANGER_OFFSET),
            ),
        }
    }
}

fn add_foundation(b: &mut ModelBuilder, size: f32) {
    b.block(Vec3::new(0.0, 0.1, 0.0), Vec3::new(size, 0.4, size), CONCRETE);
}

/// Four posts with braces going to and fro between them.
fn add_lattice(b: &mut ModelBuilder, height: f32, width: f32, post: f32, brace: f32, panel: f32, color: Color) {
    let half = (width - post) / 2.0;
    for (x, z) in corners() {
        b.block(Vec3::new(x * half, height / 2.0, z * half), Vec3::new(post, height, post), color);
    }
    let panels = round_to_int((height - 0.5) / panel);
    let level = |i: i32| 0.4 + (height - 0.5) * i as f32 / panels as f32;
    for i in 0..panels {
        let (from, to) = (level(i), level(i + 1));
        let way = if i % 2 == 0 { half } else { -half };
        for side in [-half, half] {
            b.bar(Vec3::new(-way, from, side), Vec3::new(way, to, side), brace, color);
            b.bar(Vec3::new(side, from, -way), Vec3::new(side, to, way), brace, color);
        }
    }
    b.block(Vec3::new(0.0, height, 0.0), Vec3::new(width, 0.06, width), color);
}

fn add_tower(b: &mut ModelBuilder, mast: Color) {
    const STRIPE: f32 = 0.3;
    let half = (TOWER_WIDTH - 0.12) / 2.0;
    add_foundation(b, 1.0);
    add_lattice(b, TOWER_HEIGHT, TOWER_WIDTH, 0.12, 0.065, 0.85, mast);
    // Warning stripes on the posts.
    for i in 0..5 {
        let color = if i % 2 == 0 { WARNING_BLACK } else { WARNING_YELLOW };
        for (x, z) in corners() {
            let middle = Vec3::new(x * half, 0.45 + i as f32 * STRIPE, z * half);
            b.block(middle, Vec3::new(0.15, STRIPE, 0.15), color);
        }
    }
}

/// Concrete discs on both sides pull at the wires over wheels. The wires come from +Z.
fn add_weights(b: &mut ModelBuilder, mast: Color) {
    for (side, top) in [(-1.0, ANCHOR_CONTACT), (1.0, CARRIER_HEIGHT)] {
        let z = side * (WHEEL_OFFSET + 0.12);
        b.bar(Vec3::new(0.0, 1.0, z), Vec3::new(0.0, top, z), 0.05, STEEL);
        for i in 0..9 {
            let bottom = 1.1 + i as f32 * 0.3;
            b.cylinder(Vec3::new(0.0, bottom, z), Vec3::new(0.0, bottom + 0.26, z), 0.29, 10, CONCRETE);
        }
    }
    for height in [CARRIER_HEIGHT, ANCHOR_CONTACT] {
        let hub = Vec3::new(0.0, height, WHEEL_OFFSET);
        b.bar(Vec3::new(0.0, height, 0.0), hub, 0.1, mast);
        b.cylinder(hub - Vec3::X * 0.05, hub + Vec3::X * 0.05, 0.27, 14, STEEL);
        b.cylinder(hub - Vec3::X * 0.1, hub + Vec3::X * 0.1, 0.09, 8, mast);
    }
}

/// A piece of beam along X. Pieces are repeated and stretched a little to fit.
fn add_beam(b: &mut ModelBuilder, mast: Color) {
    const CHORD: f32 = 0.1;
    const HALF: f32 = BEAM_MODULE / 2.0;
    const DEEP: f32 = (BEAM_DEPTH - CHORD) / 2.0;
    const LOW: f32 = BEAM_BOTTOM + CHORD / 2.0;
    const HIGH: f32 = BEAM_TOP - CHORD / 2.0;
    for z in [-DEEP, DEEP] {
        for y in [LOW, HIGH] {
            b.block(Vec3::new(0.0, y, z), Vec3::new(BEAM_MODULE, CHORD, CHORD), mast);
        }
        b.bar(Vec3::new(-HALF, LOW, z), Vec3::new(0.0, HIGH, z), 0.06, mast);
        b.bar(Vec3::new(0.0, HIGH, z), Vec3::new(HALF, LOW, z), 0.06, mast);
    }
    for y in [LOW, HIGH] {
        b.bar(Vec3::new(-HALF, y, -DEEP), Vec3::new(0.0, y, DEEP), 0.05, mast);
        b.bar(Vec3::new(0.0, y, DEEP), Vec3::new(HALF, y, -DEEP), 0.05, mast);
    }
}

/// A slanting tube holds the carrier, a tie keeps it up, and a second tube pulls the contact wire into place.
fn add_arm(b: &mut ModelBuilder, holder: f32, insulator: f32, mast: Color) {
    let tip = Vec3::new(0.0, CARRIER_HEIGHT, 0.0);
    let foot = Vec3::new(holder, 6.25, 0.0);
    let tie = Vec3::new(holder, 7.9, 0.0);
    for (from, to, radius) in [(foot, tip, 0.05), (tie, tip + Vec3::Y * 0.08, 0.035)] {
        let ahead = (to - from).normalize();
        let live = from + ahead * (insulator + 0.1);
        b.cylinder(from, live, 0.06, 6, INSULATOR);
        for along in steps(0.1, insulator + 0.05, 0.13) {
            b.cylinder(from + ahead * along, from + ahead * (along + 0.06), 0.13, 8, INSULATOR);
        }
        b.cylinder(live, to, radius, 6, mast);
    }
    let bend = foot.lerp(tip, 0.45);
    let end = Vec3::new(-(holder * 0.35).min(0.6), 6.55, 0.0);
    b.cylinder(bend, end, 0.035, 6, mast);
    b.bar(end, Vec3::new(0.0, WIRE_HEIGHT + 0.06, 0.0), 0.04, mast);
}

fn corners() -> [(f32, f32); 4] {
    [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
}

/// From one number to below another.
fn steps(from: f32, to: f32, by: f32) -> impl Iterator<Item = f32> {
    std::iter::successors(Some(from), move |at| Some(at + by)).take_while(move |at| *at < to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Look, check_faces};
    use sim::tracks::overhead::WireHang;
    use sim::tracks::{TrackEquipment, TrackSegment};

    #[test]
    fn faces_look_outwards() {
        for pieces in [&DC, &AC] {
            let all =
                [&pieces.pole, &pieces.tower, &pieces.taut_tower, &pieces.beam, &pieces.pole_arm, &pieces.beam_arm];
            for (i, piece) in all.into_iter().enumerate() {
                for (paint, shape) in piece.near.iter().chain(&piece.far) {
                    check_faces(&format!("piece {i}, {paint:?}"), shape);
                }
            }
        }
        for model in [&CUT, &ANCHOR_WIRE] {
            check_faces("wire", &model[0].1);
        }
    }

    #[test]
    fn a_line_is_built_from_its_plan() {
        let curve = TrackCurve::new(Vec2::ZERO, 0.0, 100.0, 0.0);
        let equipment = TrackEquipment::wired(Catenary::Ac25kV);
        let segment = TrackSegment { id: 1, curve, start_node: 1, end_node: 2, equipment, fixed: false };
        let mast = |along, tension| WireSupport { along, feet: vec![2.9], beam_from: 0.0, beam_to: 0.0, tension };
        let gantry = WireSupport { along: 50.0, feet: vec![-3.0, 9.0], beam_from: -3.0, beam_to: 9.0, tension: 0 };
        let line = OverheadLine {
            segment,
            wire_from: 0.0,
            wire_to: 99.0,
            supports: vec![mast(20.0, 0), gantry, mast(99.5, 1)],
            hangs: vec![
                WireHang { along: 20.0, holder: 2.9, is_from_beam: false },
                WireHang { along: 50.0, holder: 1.1, is_from_beam: true },
            ],
            is_cut_at_start: true,
            is_cut_at_end: false,
        };
        let parts = build(&[line]);
        let count = |model: &'static Model| {
            let places = parts.iter().filter_map(|part| match &part.look {
                Look::Shared(shown, places, _) if std::ptr::eq(*shown, model) => Some(places.len()),
                _ => None,
            });
            places.sum::<usize>()
        };
        let pieces = [&AC.pole, &AC.tower, &AC.taut_tower, &AC.beam, &AC.pole_arm, &AC.beam_arm];
        assert_eq!(pieces.map(|p| count(&p.near)), [1, 2, 1, 10, 1, 1]);
        assert_eq!(pieces.map(|p| count(&p.far)), [1, 2, 1, 10, 1, 1]);
        assert_eq!((count(&CUT), count(&ANCHOR_WIRE), count(&DC.pole.near)), (1, 2, 0));
    }

    #[test]
    fn wires_end_at_the_wheels() {
        let curve = TrackCurve::new(Vec2::ZERO, 0.0, 100.0, 0.0);
        let equipment = TrackEquipment::wired(Catenary::Dc3kV);
        let segment = TrackSegment { id: 1, curve, start_node: 1, end_node: 2, equipment, fixed: false };
        let support = WireSupport { along: 99.5, feet: vec![2.9], beam_from: 0.0, beam_to: 0.0, tension: 1 };
        let line = OverheadLine {
            segment,
            wire_from: 0.0,
            wire_to: 80.0,
            supports: vec![support.clone()],
            hangs: Vec::new(),
            is_cut_at_start: false,
            is_cut_at_end: false,
        };
        let [carrier, contact] = anchor_wires(&line, &support);
        for (wire, height, end) in [(carrier, CARRIER_HEIGHT, CARRIER_HEIGHT), (contact, ANCHOR_CONTACT, 6.05)] {
            let on_mast = wire.transform_point3(Vec3::new(0.0, 0.0, 0.5));
            let on_wire = wire.transform_point3(Vec3::new(0.0, 0.0, -0.5));
            assert!(on_mast.distance(Vec3::new(98.95, height, 2.9)) < 1e-3, "{on_mast}");
            assert!(on_wire.distance(Vec3::new(79.5, end, 0.0)) < 1e-3, "{on_wire}");
        }
    }
}
