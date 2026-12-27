//! Builds what track looks like: bed, rails, sleepers with their fastenings and balises.
//! The textures are made by tools/draw_track_textures.py.

use super::mesher::{Ends, place, sweep, upright};
use crate::detail::rows;
use crate::model::{Model, Part, Seen, Shape};
use crate::paint::Paint;
use glam::{Affine3A, Vec2, Vec3};
use sim::tracks::{RAIL_TOP, Sleepers, TrackBed, TrackCurve, TrackEquipment, TrackSegment, spread};
use std::sync::LazyLock;

const BED_TOP: f32 = 0.3;
const FOOT_TOP: f32 = 0.374;
const FOOT_WIDTH: f32 = 0.150;
const HEAD_WIDTH: f32 = 0.072;
const RAIL_BOTTOM: f32 = 0.36;
const RAIL_CENTRE: f32 = 0.75;
const SLEEPER_BOTTOM: f32 = 0.20;
const SLEEPER_SPACING: f32 = 0.65;
/// How far the ballast runs out beyond the end of a segment. Where track goes on it is under the next bed.
const END_SLOPE: f32 = 0.7;
/// Metres up to which sleepers can be told from the ballast.
const SLEEPERS_SEEN: f32 = 280.0;
/// Metres up to which clips and bolts are larger than a pixel.
const FASTENINGS_SEEN: f32 = 120.0;
/// The same in films, where it is measured to the nearest end of the track that is shown as one.
const SLEEPERS_IN_FILM: f32 = 220.0;
const FASTENINGS_IN_FILM: f32 = 60.0;
/// Further away in a film sleepers and fastenings have fewer faces, as what is left out is smaller than a pixel. Films see
/// a whole station at once, and that would be a million faces.
const EDGES_IN_FILM: f32 = 40.0;
const BALISE_SPACING: f32 = 100.0;
const BALISE_HEIGHT: f32 = 0.41;

const BALLAST: [Vec2; 4] =
    [Vec2::new(-2.3, 0.0), Vec2::new(-1.6, BED_TOP), Vec2::new(1.6, BED_TOP), Vec2::new(2.3, 0.0)];
const SLAB: [Vec2; 4] = upright(0.0, 3.0, 0.0, BED_TOP + 0.01);
/// Pale sleepers lighten the track also from where single ones cannot be told apart.
const FAR_SLEEPERS: [Vec2; 2] = flat(0.0, 1.3, BED_TOP + 0.02);

static CONCRETE_SLEEPER: LazyLock<Model> = LazyLock::new(concrete_sleeper);
static CLIPS: LazyLock<Model> = LazyLock::new(|| vec![(Paint::Rust, blocks(&beside_rails(clip)))]);
static WOODEN_SLEEPER: LazyLock<Model> =
    LazyLock::new(|| vec![(Paint::SleeperWood, blocks(&[beam()])), (Paint::Rust, blocks(&plates()))]);
static BOLTS: LazyLock<Model> = LazyLock::new(|| vec![(Paint::Rust, blocks(&beside_rails(bolt)))]);
static SIMPLE_CONCRETE_SLEEPER: LazyLock<Model> = LazyLock::new(|| {
    let whole = Block {
        centre: Vec2::ZERO,
        bottom: Vec2::new(2.60, 0.28),
        top: Vec2::new(2.56, 0.205),
        from: SLEEPER_BOTTOM,
        to: RAIL_BOTTOM - 0.01,
    };
    vec![(Paint::Concrete, blocks(&[whole]))]
});
static SIMPLE_CLIPS: LazyLock<Model> = LazyLock::new(|| vec![(Paint::Rust, tops(&beside_rails(clip)))]);
static SIMPLE_WOODEN_SLEEPER: LazyLock<Model> =
    LazyLock::new(|| vec![(Paint::SleeperWood, blocks(&[beam()])), (Paint::Rust, tops(&plates()))]);
static SIMPLE_BOLTS: LazyLock<Model> = LazyLock::new(|| vec![(Paint::Rust, tops(&beside_rails(bolt)))]);
static BALISE: LazyLock<Model> = LazyLock::new(|| {
    let size = Vec2::new(0.5, 0.7);
    vec![(Paint::Balise, blocks(&[Block { centre: Vec2::ZERO, bottom: size, top: size, from: -0.05, to: 0.05 }]))]
});

/// All track of segments that are near each other.
pub fn build(segments: &[TrackSegment]) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut add = |paint: Paint, ends: Ends, outlines: &[&[Vec2]], which: fn(&TrackEquipment) -> bool, seen: Seen| {
        let shape = sweep(segments.iter().filter(|s| which(&s.equipment)).map(|s| &s.curve), ends, outlines);
        if !shape.is_empty() {
            let part = Part::own(paint, shape).seen(seen).shadowless();
            parts.push(match seen {
                Seen::Within(_) => part.in_film(Seen::Within(SLEEPERS_IN_FILM)),
                Seen::Beyond(_) => part.in_film(Seen::Beyond(SLEEPERS_IN_FILM)),
                _ => part,
            });
        }
    };
    let (left, right) = (rail_sides(-RAIL_CENTRE), rail_sides(RAIL_CENTRE));
    let (left_head, right_head) = (rail_head(-RAIL_CENTRE), rail_head(RAIL_CENTRE));
    add(Paint::Ballast, Ends::Sloping(END_SLOPE), &[&BALLAST], |e| e.bed == TrackBed::Ballast, Seen::Always);
    add(Paint::Slab, Ends::Closed, &[&SLAB], |e| e.bed != TrackBed::Ballast, Seen::Always);
    add(Paint::Rust, Ends::Closed, &[&left, &right], |_| true, Seen::Within(SLEEPERS_SEEN));
    add(Paint::Running, Ends::Open, &[&left_head, &right_head], |_| true, Seen::Within(SLEEPERS_SEEN));
    // Thinner than a pixel from here on, so only as wide and as high as the foot and the head.
    let [left, right] = [-RAIL_CENTRE, RAIL_CENTRE].map(|centre| flat(centre, FOOT_WIDTH / 2.0, FOOT_TOP));
    add(Paint::Rust, Ends::Open, &[&left, &right], |_| true, Seen::Beyond(SLEEPERS_SEEN));
    let [left, right] = [-RAIL_CENTRE, RAIL_CENTRE].map(|centre| flat(centre, HEAD_WIDTH / 2.0, RAIL_TOP));
    add(Paint::Running, Ends::Open, &[&left, &right], |_| true, Seen::Beyond(SLEEPERS_SEEN));
    let is_pale: fn(&TrackEquipment) -> bool = |e| e.sleepers != Sleepers::Wood;
    add(Paint::FarSleepers, Ends::Open, &[&FAR_SLEEPERS], is_pale, Seen::Beyond(SLEEPERS_SEEN));

    let mut add_rows = |models: &[fn(Vec<Affine3A>) -> Part],
                        which: fn(&TrackEquipment) -> bool,
                        alongs: fn(&TrackCurve) -> Vec<f32>,
                        height| {
        let tracks: Vec<_> = segments
            .iter()
            .filter(|s| which(&s.equipment))
            .map(|s| {
                let places = alongs(&s.curve).into_iter().map(|at| (at, place(&s.curve, at, 0.0, height)));
                (s.curve, places.collect())
            })
            .collect();
        for row in rows(&tracks) {
            parts.extend(models.iter().map(|model| model(row.clone()).shadowless()));
        }
    };
    let sleepers: fn(&TrackCurve) -> Vec<f32> = |curve| spread(curve.length, SLEEPER_SPACING).collect();
    let wooden: [fn(Vec<Affine3A>) -> Part; 2] = [
        |places| sleeper(&WOODEN_SLEEPER, places).simpler(&SIMPLE_WOODEN_SLEEPER, EDGES_IN_FILM),
        |places| fastening(&BOLTS, places).simpler(&SIMPLE_BOLTS, EDGES_IN_FILM),
    ];
    add_rows(&wooden, |e| e.sleepers == Sleepers::Wood, sleepers, 0.0);
    let concrete: [fn(Vec<Affine3A>) -> Part; 2] = [
        |places| sleeper(&CONCRETE_SLEEPER, places).simpler(&SIMPLE_CONCRETE_SLEEPER, EDGES_IN_FILM),
        |places| fastening(&CLIPS, places).simpler(&SIMPLE_CLIPS, EDGES_IN_FILM),
    ];
    add_rows(&concrete, is_pale, sleepers, 0.0);
    add_rows(&[|places| sleeper(&BALISE, places)], |e| e.etcs, balises, BALISE_HEIGHT);
    parts
}

/// Sleepers, or what else is seen from as far away.
fn sleeper(model: &'static Model, places: Vec<Affine3A>) -> Part {
    Part::shared(model, places).seen(Seen::Within(SLEEPERS_SEEN)).in_film(Seen::Within(SLEEPERS_IN_FILM))
}

fn fastening(model: &'static Model, places: Vec<Affine3A>) -> Part {
    Part::shared(model, places).seen(Seen::Within(FASTENINGS_SEEN)).in_film(Seen::Within(FASTENINGS_IN_FILM))
}

/// Pairs, so a train can tell which way it is going.
fn balises(curve: &TrackCurve) -> Vec<f32> {
    spread(curve.length, BALISE_SPACING)
        .flat_map(|at| [at - 1.5, at + 1.5])
        .filter(|at| *at > 0.0 && *at < curve.length)
        .collect()
}

/// A flat-bottomed rail from its foot up over the web and head. The very top is covered by `rail_head`.
fn rail_sides(centre: f32) -> [Vec2; 12] {
    const RIGHT: [Vec2; 6] = [
        Vec2::new(HEAD_WIDTH / 2.0, RAIL_TOP - 0.002),
        Vec2::new(HEAD_WIDTH / 2.0, 0.485),
        Vec2::new(0.012, 0.470),
        Vec2::new(0.012, 0.390),
        Vec2::new(FOOT_WIDTH / 2.0, FOOT_TOP),
        Vec2::new(FOOT_WIDTH / 2.0, RAIL_BOTTOM),
    ];
    std::array::from_fn(|i| {
        let point = if i < 6 { RIGHT[5 - i] * Vec2::new(-1.0, 1.0) } else { RIGHT[i - 6] };
        point + Vec2::new(centre, 0.0)
    })
}

/// So much to either side of its middle.
const fn flat(centre: f32, half: f32, height: f32) -> [Vec2; 2] {
    [Vec2::new(centre - half, height), Vec2::new(centre + half, height)]
}

fn rail_head(centre: f32) -> [Vec2; 4] {
    let half = HEAD_WIDTH / 2.0;
    [(-half, -0.004), (0.01 - half, 0.0), (half - 0.01, 0.0), (half, -0.004)]
        .map(|(right, up)| Vec2::new(centre + right, RAIL_TOP + up))
}

/// High under the rails and lower between them, as cast ones are.
fn concrete_sleeper() -> Model {
    let under_rail = |side: f32| Block {
        centre: Vec2::new(side * 0.79, 0.0),
        bottom: Vec2::new(1.02, 0.30),
        top: Vec2::new(0.98, 0.22),
        from: SLEEPER_BOTTOM,
        to: RAIL_BOTTOM,
    };
    let middle = Block {
        centre: Vec2::ZERO,
        bottom: Vec2::new(0.62, 0.24),
        top: Vec2::new(0.62, 0.18),
        from: SLEEPER_BOTTOM,
        to: RAIL_BOTTOM - 0.025,
    };
    vec![(Paint::Concrete, blocks(&[under_rail(-1.0), under_rail(1.0), middle]))]
}

/// What holds the rails on concrete.
fn clip(centre: Vec2) -> Block {
    Block {
        centre,
        bottom: Vec2::new(0.085, 0.13),
        top: Vec2::new(0.055, 0.10),
        from: RAIL_BOTTOM,
        to: RAIL_BOTTOM + 0.035,
    }
}

/// What holds the rails on wood.
fn bolt(centre: Vec2) -> Block {
    Block {
        centre,
        bottom: Vec2::new(0.055, 0.09),
        top: Vec2::new(0.035, 0.05),
        from: RAIL_BOTTOM,
        to: RAIL_BOTTOM + 0.05,
    }
}

/// The same piece of steel on either side of each rail.
fn beside_rails(piece: impl Fn(Vec2) -> Block) -> Vec<Block> {
    let places = [-1.0, 1.0].map(|side| [-1.0, 1.0].map(|edge| Vec2::new(side * RAIL_CENTRE + edge * 0.105, 0.0)));
    places.into_iter().flatten().map(piece).collect()
}

/// A wooden sleeper.
fn beam() -> Block {
    Block {
        centre: Vec2::ZERO,
        bottom: Vec2::new(2.6, 0.26),
        top: Vec2::new(2.58, 0.235),
        from: SLEEPER_BOTTOM,
        to: RAIL_BOTTOM - 0.012,
    }
}

/// The steel between that and the rails.
fn plates() -> [Block; 2] {
    [-1.0, 1.0].map(|side| Block {
        centre: Vec2::new(side * RAIL_CENTRE, 0.0),
        bottom: Vec2::new(0.36, 0.17),
        top: Vec2::new(0.35, 0.16),
        from: RAIL_BOTTOM - 0.014,
        to: RAIL_BOTTOM + 0.003,
    })
}

/// Narrows towards the top. Sizes are (across the track, along it).
struct Block {
    centre: Vec2,
    bottom: Vec2,
    top: Vec2,
    from: f32,
    to: f32,
}

/// Blocks without the faces they stand on. Their texture coordinates are metres.
fn blocks(blocks: &[Block]) -> Shape {
    faces(blocks, true)
}

/// Only the faces on top of them, as wide as at the bottom.
fn tops(blocks: &[Block]) -> Shape {
    let whole: Vec<Block> = blocks.iter().map(|block| Block { top: block.bottom, ..*block }).collect();
    faces(&whole, false)
}

fn faces(blocks: &[Block], has_sides: bool) -> Shape {
    let mut shape = Shape::default();
    for block in blocks {
        let corner = |is_top: bool, x: f32, z: f32| {
            let (size, height) = if is_top { (block.top, block.to) } else { (block.bottom, block.from) };
            Vec3::new(block.centre.x + x * size.x / 2.0, height, block.centre.y + z * size.y / 2.0)
        };
        let mut face = |corners: [Vec3; 4]| {
            let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize();
            let is_end = normal.x.abs() > 0.7;
            let first = shape.vertices.len() as u32;
            for corner in corners {
                shape.vertices.push(corner);
                shape.normals.push(normal);
                shape.uvs.push(if is_end {
                    Vec2::new(corner.y, corner.z)
                } else {
                    Vec2::new(corner.x, corner.z + corner.y)
                });
            }
            shape.fan(first, 4);
        };
        face([corner(true, -1.0, 1.0), corner(true, 1.0, 1.0), corner(true, 1.0, -1.0), corner(true, -1.0, -1.0)]);
        if !has_sides {
            continue;
        }
        let round = [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)];
        for side in round.windows(2) {
            let ((x1, z1), (x2, z2)) = (side[0], side[1]);
            face([corner(true, x1, z1), corner(false, x1, z1), corner(false, x2, z2), corner(true, x2, z2)]);
        }
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Look, check_faces};
    use sim::tracks::Catenary;

    fn segment(equipment: TrackEquipment) -> TrackSegment {
        let curve = TrackCurve::new(Vec2::new(-30.0, 8.0), 0.4, 65.0, 0.002);
        TrackSegment { id: 1, curve, start_node: 1, end_node: 2, equipment, fixed: false }
    }

    fn count(parts: &[Part], model: &'static Model) -> usize {
        let places = parts.iter().map(|part| match &part.look {
            Look::Shared(shown, places, _) if std::ptr::eq(*shown, model) => places.len(),
            _ => 0,
        });
        places.sum()
    }

    #[test]
    fn faces_look_outwards() {
        let simple = [&SIMPLE_CONCRETE_SLEEPER, &SIMPLE_CLIPS, &SIMPLE_WOODEN_SLEEPER, &SIMPLE_BOLTS];
        for model in [&CONCRETE_SLEEPER, &CLIPS, &WOODEN_SLEEPER, &BOLTS, &BALISE].into_iter().chain(simple) {
            for (paint, shape) in model.iter() {
                check_faces(&format!("{paint:?}"), shape);
            }
        }
        let slab = TrackEquipment { bed: TrackBed::Slab, ..TrackEquipment::default() };
        for equipment in [TrackEquipment::default(), slab] {
            for part in build(&[segment(equipment)]) {
                if let Look::Own(paint, shape) = part.look {
                    check_faces(&format!("{paint:?}"), &shape);
                }
            }
        }
    }

    #[test]
    fn simple_versions_have_the_same_paints() {
        let old = TrackEquipment { sleepers: Sleepers::Wood, ..TrackEquipment::default() };
        for part in [TrackEquipment::default(), old].iter().flat_map(|equipment| build(&[segment(*equipment)])) {
            let (Look::Shared(model, ..), Some((simple, _))) = (part.look, part.simple) else { continue };
            let paints = |model: &Model| model.iter().map(|(paint, _)| *paint as usize).collect::<Vec<_>>();
            let faces = |model: &Model| model.iter().map(|(_, shape)| shape.indices.len()).sum::<usize>();
            assert_eq!(paints(model), paints(simple));
            assert!(faces(simple) * 2 < faces(model), "that is worth it");
        }
    }

    #[test]
    fn equipment_decides_what_lies_there() {
        let wired = segment(TrackEquipment::wired(Catenary::Ac25kV).with_etcs());
        let old = segment(TrackEquipment { sleepers: Sleepers::Wood, ..TrackEquipment::default() });
        let parts = build(&[wired]);
        assert_eq!(
            (count(&parts, &CONCRETE_SLEEPER), count(&parts, &WOODEN_SLEEPER), count(&parts, &BALISE)),
            (100, 0, 2)
        );
        let parts = build(&[old]);
        assert_eq!(
            (count(&parts, &CONCRETE_SLEEPER), count(&parts, &WOODEN_SLEEPER), count(&parts, &BALISE)),
            (0, 100, 0)
        );
        // Dark wood does not lighten the track from afar.
        assert!(!parts.iter().any(|p| matches!(p.look, Look::Own(Paint::FarSleepers, _))));
    }
}
