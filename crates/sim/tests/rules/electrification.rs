//! 3 kV and 25 kV are kept apart, and the signs that tell drivers so.

use crate::station::{EAST, WEST, at, line};
use sim::math::vec2;
use sim::signals::electric_signs::{self, ElectricSign, ElectricSignKind};
use sim::signals::{Interlocking, SignalType};
use sim::stations::{PlatformWish, StationStyle, plan_platform};
use sim::tracks::Catenary::{self, Ac25kV, Dc3kV, Neutral};
use sim::tracks::electrification::{self, RUN_UP, RefitPlan};
use sim::tracks::{TrackAnchor, TrackCurve, TrackEquipment, TrackJob, TrackNetwork, TrackSegment, overhead, planner};

fn wires(parts: &[(f32, Catenary)]) -> TrackNetwork {
    line(&parts.iter().map(|(length, wire)| (*length, TrackEquipment::wired(*wire))).collect::<Vec<_>>())
}

fn in_order(network: &TrackNetwork) -> Vec<TrackSegment> {
    let mut segments: Vec<TrackSegment> = network.segments().values().copied().collect();
    let middle = |s: &TrackSegment| s.curve.point_at(s.curve.length / 2.0).x;
    segments.sort_by(|a, b| middle(a).total_cmp(&middle(b)));
    segments
}

fn wires_of(network: &TrackNetwork) -> Vec<Catenary> {
    in_order(network).iter().map(|s| s.equipment.catenary).collect()
}

fn refit(network: &TrackNetwork, x: f32, wire: Catenary) -> RefitPlan {
    electrification::plan(network, at(network, x, 0.0), TrackEquipment::wired(wire))
}

fn place_signal(network: &mut TrackNetwork, x: f32, kind: SignalType, speed: i32) {
    network.place_signal(&network.anchor_at(vec2(x, 0.0), 1.0), EAST, kind, speed, false);
}

#[test]
fn joining() {
    let network = wires(&[(400.0, Dc3kV), (100.0, Neutral), (400.0, Ac25kV)]);
    let join = |x: f32, wire: Catenary, length: f32| {
        let curve = TrackCurve::new(vec2(x, 0.0), 0.0, length, 0.0);
        let job = TrackJob {
            start: network.anchor_at(curve.start, 0.5),
            end: TrackAnchor::free(curve.end()),
            curves: vec![curve],
        };
        electrification::find_problem(&network, &[job], wire)
    };
    assert!(
        join(900.0, Dc3kV, 200.0).is_some() && join(200.0, Ac25kV, 200.0).is_some(),
        "the other voltage cannot be joined"
    );
    assert_eq!(join(900.0, Ac25kV, 200.0), None, "the same can");
    assert_eq!(join(900.0, Catenary::None, 200.0), None, "or none");
    assert_eq!(join(200.0, Neutral, 200.0), None, "or a neutral section");
    assert!(join(900.0, Neutral, 40.0).is_some(), "which must not be too short");
    assert_eq!(
        join(450.0, Catenary::None, 200.0).as_deref(),
        Some("V neutrálním úseku nesmí být výhybka"),
        "nor have a switch"
    );
    assert_eq!(join(400.0, Dc3kV, 200.0), None, "one at its end is fine");
    let is_inside = |x: f32| electrification::is_inside_neutral(&network, &network.anchor_at(vec2(x, 0.0), 0.5));
    assert!(is_inside(450.0) && !is_inside(400.0), "its ends are not inside it");
    let wish = PlatformWish { style: StationStyle::Modern, has_roof: false, width: None };
    let platform = |from: f32, to: f32| plan_platform(&network, vec2(from, 0.0), vec2(0.0, 1.0), vec2(to, 0.0), wish);
    assert!(!platform(380.0, 460.0).is_valid() && platform(280.0, 390.0).is_valid(), "platforms stay away from it");
}

#[test]
fn inserting() {
    let mut network = wires(&[(600.0, Dc3kV)]);
    let is_usual = |plan: &RefitPlan| plan.is_valid() && plan.length() > 99.0 && plan.length() < 101.0;
    assert!(is_usual(&refit(&network, 300.0, Neutral)), "a neutral section is 100 m");
    let plan = refit(&network, 20.0, Neutral);
    assert!(plan.is_valid() && plan.parts.len() == 1 && plan.parts[0].from == 0.0, "at the end of a track it moves in");
    place_signal(&mut network, 300.0, SignalType::Exit, 0);
    assert!(
        !refit(&network, 320.0, Neutral).is_valid() && !refit(&network, 300.0, Neutral).is_valid(),
        "it keeps away from signals"
    );
    let plan = refit(&network, 420.0, Neutral);
    assert!(plan.is_valid() && plan.parts.len() == 1 && plan.parts[0].from > RUN_UP - 0.1, "with room to gain speed");
    network.undo();
    place_signal(&mut network, 300.0, SignalType::Distant, 0);
    let plan = refit(&network, 300.0, Neutral);
    assert!(is_usual(&plan) && plan.parts.len() == 2, "but not from those that never stop a train");
    network.undo();

    network.refit(&refit(&network, 300.0, Neutral).parts);
    assert_eq!(wires_of(&network), [Dc3kV, Neutral, Dc3kV], "it is put into the track");
    network.undo();
    assert_eq!(wires_of(&network), [Dc3kV], "and undone in one step");
    assert!(
        !refit(&wires(&[(600.0, Catenary::None)]), 300.0, Neutral).is_valid(),
        "track without a wire has no use for it"
    );
}

#[test]
fn changing() {
    let mut network =
        wires(&[(400.0, Dc3kV), (100.0, Neutral), (300.0, Dc3kV), (300.0, Dc3kV), (300.0, Catenary::None)]);
    place_signal(&mut network, 800.0, SignalType::Exit, 0);
    let plan = electrification::plan(&network, at(&network, 600.0, 0.0), TrackEquipment::wired(Ac25kV).with_etcs());
    network.refit(&plan.parts);
    assert_eq!(
        wires_of(&network),
        [Dc3kV, Neutral, Ac25kV, Ac25kV, Catenary::None],
        "a new voltage spreads up to the neutral section, past signals"
    );
    let etcs: Vec<bool> = in_order(&network).iter().map(|s| s.equipment.etcs).collect();
    assert_eq!(etcs, [true, true, true, false, false], "the rest is refitted up to the signal as ever");
    assert!(
        !refit(&network, 450.0, Dc3kV).is_valid() && !refit(&network, 450.0, Ac25kV).is_valid(),
        "between two voltages the neutral section cannot get either"
    );
    assert!(refit(&network, 450.0, Catenary::None).is_valid(), "but it can go");
    for (x, wire) in [(1000.0, Catenary::None), (600.0, Catenary::None), (1200.0, Dc3kV)] {
        network.refit(&refit(&network, x, wire).parts);
    }
    assert_eq!(wires_of(&network).last(), Some(&Dc3kV));
    assert!(refit(&network, 450.0, Dc3kV).is_valid(), "with one of them gone it can");

    let mut network = wires(&[(300.0, Dc3kV), (300.0, Catenary::None), (300.0, Ac25kV)]);
    place_signal(&mut network, 300.0, SignalType::Exit, 0);
    place_signal(&mut network, 600.0, SignalType::Exit, 0);
    for wire in [Dc3kV, Ac25kV, Neutral] {
        assert!(!refit(&network, 450.0, wire).is_valid(), "a gap between two voltages stays one");
    }
}

fn signs(network: TrackNetwork) -> Vec<ElectricSign> {
    let overheads = overhead::plan(&network);
    electric_signs::plan(&Interlocking::new(network), &overheads)
}

fn toward(signs: &[ElectricSign], heading: f32, kind: ElectricSignKind) -> Vec<ElectricSign> {
    signs.iter().copied().filter(|s| s.kind == kind && (s.heading - heading).cos() > 0.0).collect()
}

#[track_caller]
fn assert_only_at(signs: &[ElectricSign], heading: f32, kind: ElectricSignKind, from: f32, to: f32) {
    let found = toward(signs, heading, kind);
    assert_eq!(found.len(), 1, "one sign {kind:?}");
    let x = found[0].on_track.x;
    assert!(x >= from && x <= to, "{kind:?} at {x}");
}

fn boundary(length: f32) -> TrackNetwork {
    wires(&[(length, Dc3kV), (100.0, Neutral), (length, Ac25kV)])
}

#[test]
fn signs_at_neutral_sections() {
    use ElectricSignKind::*;
    let network = boundary(1200.0);
    let lines = overhead::plan(&network);
    let found = signs(network);
    assert_only_at(&found, EAST, Lower, 1199.0, 1201.0);
    assert_only_at(&found, WEST, Lower, 1299.0, 1301.0);
    assert_only_at(&found, EAST, Raise, 1299.0, 1301.0);
    assert_only_at(&found, WEST, Raise, 1199.0, 1201.0);
    assert_only_at(&found, EAST, StartOfAc, 1299.0, 1301.0);
    assert_only_at(&found, WEST, StartOfDc, 1199.0, 1201.0);
    let raise = toward(&found, EAST, Raise)[0];
    assert_eq!(
        (raise.slot, raise.slots, toward(&found, EAST, StartOfAc)[0].slot),
        (0, 2, 1),
        "the system's sign is the lower one"
    );
    assert_only_at(&found, EAST, PrepareToLower, 397.0, 400.0);
    assert_only_at(&found, WEST, PrepareToLower, 2100.0, 2103.0);
    assert_eq!(found.len(), 8, "that is all");
    let arms: Vec<_> = lines.values().flat_map(|l| l.hangs.iter().map(|h| l.segment.curve.point_at(h.along))).collect();
    assert!(found.iter().all(|s| arms.iter().all(|a| a.distance(s.on_track) > 0.9)), "none hangs in an arm of a mast");
}

#[test]
fn signs_on_slower_lines() {
    for (speed, from) in [(100, 597.0), (60, 797.0)] {
        let mut network = boundary(1200.0);
        place_signal(&mut network, 100.0, SignalType::SpeedBoard, speed);
        assert_only_at(&signs(network), EAST, ElectricSignKind::PrepareToLower, from, from + 3.0);
    }
    let found = signs(wires(&[(300.0, Dc3kV), (100.0, Neutral), (300.0, Ac25kV)]));
    assert_eq!(found.len(), 6);
    assert!(
        found.iter().all(|s| s.kind != ElectricSignKind::PrepareToLower),
        "none where the track before is shorter than that"
    );
}

#[test]
fn signs_at_the_end_of_a_wire() {
    let found = signs(wires(&[(1000.0, Dc3kV), (300.0, Catenary::None)]));
    assert_eq!(found.len(), 3);
    assert_only_at(&found, EAST, ElectricSignKind::NoWireStraight, 996.0, 1000.0);
    assert_only_at(&found, WEST, ElectricSignKind::Raise, 996.0, 1000.0);
    assert_only_at(&found, EAST, ElectricSignKind::PrepareToLower, 193.0, 200.0);
    assert!(signs(wires(&[(1000.0, Dc3kV)])).is_empty(), "but not at the end of a track");
}

#[test]
fn signs_at_switches() {
    for (z, straight, branch, expected) in [
        (30.0, Dc3kV, Catenary::None, Some(ElectricSignKind::NoWireRight)),
        (-30.0, Dc3kV, Catenary::None, Some(ElectricSignKind::NoWireLeft)),
        (30.0, Catenary::None, Dc3kV, Some(ElectricSignKind::NoWireStraight)),
        (30.0, Catenary::None, Catenary::None, Some(ElectricSignKind::NoWire)),
        (30.0, Dc3kV, Dc3kV, None),
    ] {
        let mut network = wires(&[(300.0, Dc3kV), (300.0, straight)]);
        let (start, end) = (network.anchor_at(vec2(300.0, 0.0), 1.0), TrackAnchor::free(vec2(450.0, z)));
        let curves = planner::plan(&network, &start, &end, true).curves;
        network.build(start, end, curves, TrackEquipment::wired(branch));
        let found: Vec<ElectricSign> = signs(network).into_iter().filter(|s| s.heading.cos() > 0.0).collect();
        let what = format!("a switch to {straight:?} and {branch:?}");
        assert_eq!(found.first().map(|s| s.kind), expected, "{what}");
        assert_eq!(found.len(), expected.iter().len(), "{what}");
        assert!(found.iter().all(|s| s.on_track.x > 295.0 && s.on_track.x < 300.0), "{what}");
    }
}
