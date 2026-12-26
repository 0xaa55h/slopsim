//! Tracks beside others, crossovers, tunnels and the masts over it all.

use crate::station::{EAST, WEST, at, lay};
use sim::map::{Map, Tunnel};
use sim::math::{Vec2, direction, max_by_key, right_of, vec2};
use sim::signals::{SignalType, TrackSignal};
use sim::tracks::crossover;
use sim::tracks::guides;
use sim::tracks::overhead::{self, OverheadLine, SignalMount, WireHang, WireSupport};
use sim::tracks::planner;
use sim::tracks::{Catenary, TrackAnchor, TrackCurve, TrackEquipment, TrackNetwork, path_finder};

const SPACING: f32 = 5.0;
const WIRED: TrackEquipment = TrackEquipment { catenary: Catenary::Dc3kV, ..BARE };
const BARE: TrackEquipment = TrackEquipment {
    catenary: Catenary::None,
    etcs: false,
    sleepers: sim::tracks::Sleepers::Concrete,
    bed: sim::tracks::TrackBed::Ballast,
};

fn pair(length: f32, spacing: f32, curvature: f32, opposite: bool) -> TrackNetwork {
    let mut made = TrackNetwork::new();
    let left = TrackCurve::new(vec2(-length / 2.0, 0.0), 0.0, length, curvature);
    let right = left.offset(spacing).expect("it is not too tight");
    for curve in [left, if opposite { right.reversed() } else { right }] {
        made.build(TrackAnchor::free(curve.start), TrackAnchor::free(curve.end()), vec![curve], WIRED);
    }
    made
}

#[test]
fn crossovers_of_every_kind() {
    for (speed, radius) in crossover::CHOICES {
        for spacing in [4.0, 4.75, 5.0, 6.0, 12.0] {
            for curvature in [0.0, 1.0 / 2000.0, -1.0 / 2000.0] {
                let mut made = pair(500.0, spacing, curvature, spacing == 6.0);
                let middle = made.segments().values().next().expect("there are two").curve;
                let point = middle.point_at(250.0) + right_of(middle.heading_at(250.0)) * spacing / 2.0;
                for flipped in [false, true] {
                    let what = format!("crossover {speed} km/h, {spacing} m apart, curvature {curvature}");
                    let plan = crossover::plan(&made, point, radius, flipped);
                    assert_eq!((plan.problem.as_deref(), plan.speed()), (None, speed), "{what}");
                    made.build_all(&[plan.job.expect("it is valid")], plan.equipment);
                    let switches = made.nodes().values().filter(|n| made.anchor_at_node(n).headings.is_empty()).count();
                    assert_eq!((made.segments().len(), switches), (6, 2), "{what} is joined by two switches");
                    made.undo();
                    assert_eq!(made.segments().len(), 2, "{what} is undone at once");
                }
            }
        }
    }
}

#[test]
fn crossovers() {
    let mut network = pair(300.0, 5.0, 0.0, false);
    let job = |network: &TrackNetwork, z: f32, flipped| {
        crossover::plan(network, vec2(0.0, z), 195.0, flipped).job.expect("it fits")
    };
    let (near, far) = (job(&network, 1.0, false), job(&network, 4.0, false));
    assert!(
        near.start.position.distance(far.start.position) < 0.01,
        "the diagonal does not depend on the nearer track"
    );
    assert!((near.start.position.x + near.end.position.x).abs() < 0.1, "it is centred on the mouse");
    let flipped = job(&network, 1.0, true);
    assert!((flipped.start.position.y - near.end.position.y).abs() < 0.01, "flipping starts from the other track");

    let plan = crossover::plan(&network, vec2(0.0, 2.0), 195.0, false);
    network.build_all(&[plan.job.expect("it fits")], plan.equipment);
    assert!(
        network.segments().values().all(|s| s.equipment.catenary == Catenary::Dc3kV),
        "it is electrified like its tracks"
    );
    let (from, to) = (at(&network, -140.0, 0.0), at(&network, 140.0, 5.0));
    assert!(path_finder::between(&network, from, true, to).is_some(), "a train can change tracks over it");
    let is_valid = |x: f32, flipped| crossover::plan(&network, vec2(x, 2.0), 195.0, flipped).is_valid();
    assert!(!is_valid(0.0, true), "no second one across it");
    assert!(!is_valid(8.0, false), "nor one overlapping it");
    assert!(is_valid(70.0, true), "but one right after it");
    assert!(!is_valid(140.0, false), "not past the end of the tracks");
    assert_eq!(crossover::plan(&network, vec2(-100.0, -30.0), 195.0, false).job, None, "none away from track");
    assert_eq!(
        crossover::plan(&pair(300.0, 30.0, 0.0, false), Vec2::ZERO, 195.0, false).job,
        None,
        "none between distant tracks"
    );
}

fn lay_straight(network: &mut TrackNetwork, from: f32, to: f32, side: f32, equipment: TrackEquipment) {
    let (a, b) = (vec2(from, side), vec2(to, side));
    network.build(network.anchor_at(a, 0.1), network.anchor_at(b, 0.1), vec![TrackCurve::straight(a, b)], equipment);
}

fn line_at(network: &TrackNetwork, x: f32, side: f32) -> OverheadLine {
    overhead::plan(network).remove(&at(network, x, side).segment_id).expect("every wired track has one")
}

/// The supports of tracks that start within these sides.
fn between(network: &TrackNetwork, from: f32, to: f32) -> Vec<WireSupport> {
    let lines = overhead::plan(network).into_values();
    lines
        .filter(|l| l.segment.curve.start.y >= from && l.segment.curve.start.y <= to)
        .flat_map(|l| l.supports)
        .collect()
}

#[test]
fn poles_of_a_single_track() {
    let mut network = TrackNetwork::new();
    lay_straight(&mut network, 0.0, 200.0, 0.0, WIRED);
    let line = line_at(&network, 100.0, 0.0);
    let ends = (line.hangs[0].along, line.hangs[line.hangs.len() - 1].along);
    assert_eq!((line.wire_from, line.wire_to), ends, "a lone wire runs from pole to pole");
    assert!(line.wire_from < 1.0 && line.wire_to > 199.0, "with poles right at the track's ends");
    let tensions: Vec<i32> = line.supports.iter().map(|x| x.tension).collect();
    assert!(tensions.first() == Some(&-1) && tensions.last() == Some(&1));
    assert_eq!(tensions.iter().filter(|t| **t != 0).count(), 2, "and only those two keep it taut");

    lay_straight(&mut network, 200.0, 400.0, 0.0, WIRED);
    let (first, second) = (line_at(&network, 100.0, 0.0), line_at(&network, 300.0, 0.0));
    assert_eq!((first.wire_to, second.wire_from), (200.0, 0.0), "the wire goes on over a joint");
    let along: Vec<f32> =
        first.hangs.iter().map(|h| h.along).chain(second.hangs.iter().map(|h| h.along + 200.0)).collect();
    assert!(along.windows(2).all(|p| p[1] - p[0] > 40.0 && p[1] - p[0] < 70.0), "with even poles across it: {along:?}");
    lay_straight(&mut network, 400.0, 600.0, 0.0, BARE);
    assert!(line_at(&network, 300.0, 0.0).wire_to < 200.0, "it ends at a pole where track without catenary begins");
    lay_straight(&mut network, 700.0, 712.0, 0.0, WIRED);
    let short = line_at(&network, 705.0, 0.0);
    assert!(short.supports.len() == 2 && short.wire_from < 1.0, "short track has a pole at both ends");
}

#[test]
fn gantries() {
    let mut network = TrackNetwork::new();
    for i in 1..=4 {
        lay_straight(&mut network, 0.0, 200.0, 100.0 + i as f32 * 5.0, WIRED);
    }
    for i in 1..=4 {
        let line = line_at(&network, 100.0, 100.0 + i as f32 * 5.0);
        assert!(
            line.hangs.len() > 1 && line.wire_from == line.hangs[0].along,
            "every track of a tight group has supports"
        );
        assert!(line.hangs.iter().all(|h| h.is_from_beam));
    }
    let shared = between(&network, 105.0, 120.0);
    assert_eq!(shared.len(), 4, "four tracks share one row of gantries");
    for support in &shared {
        let width = support.beam_to - support.beam_from;
        assert!(support.has_beam() && support.feet.len() == 2 && width > 20.0 && width < 22.0, "{support:?}");
    }
    assert_eq!(shared.iter().filter(|x| x.tension != 0).count(), 2, "whose first and last keep the wires taut");

    lay_straight(&mut network, 0.0, 200.0, 300.0, WIRED);
    lay_straight(&mut network, 0.0, 200.0, 305.0, WIRED);
    let two = between(&network, 300.0, 305.0);
    assert!(two.len() == 8 && two.iter().all(|x| !x.has_beam()), "two tracks have a mast beside each");
    lay_straight(&mut network, 0.0, 200.0, 310.0, WIRED);
    let three = between(&network, 300.0, 310.0);
    assert!(three.len() == 4 && three.iter().all(|x| x.has_beam()), "a third one makes them share gantries");
    for i in 0..12 {
        lay_straight(&mut network, 0.0, 200.0, 500.0 + i as f32 * 6.0, WIRED);
    }
    let wide = between(&network, 500.0, 566.0);
    assert!(wide.len() == 4 && wide.iter().all(|x| x.feet.len() == 4), "a wide gantry has masts between the tracks");

    lay_straight(&mut network, 0.0, 200.0, 700.0, BARE);
    lay_straight(&mut network, 0.0, 200.0, 705.0, WIRED);
    lay_straight(&mut network, 0.0, 200.0, 710.0, BARE);
    let alone = between(&network, 705.0, 705.0);
    assert!(
        alone.iter().all(|x| x.has_beam() && x.beam_from < -7.0 && x.beam_to > 7.0),
        "a track with no room beside it gets a gantry of its own"
    );
}

/// Four tracks in pieces that start in different places, like between the switches of a station.
#[test]
fn gantries_of_short_pieces() {
    let mut network = TrackNetwork::new();
    for i in 0..4 {
        let shift = |x: i32| if x == 0 || x == 200 { x as f32 } else { (x + i * 2) as f32 };
        for x in (0..200).step_by(10) {
            lay_straight(&mut network, shift(x), shift(x + 10), 800.0 + i as f32 * 5.0, WIRED);
        }
    }
    let rows = between(&network, 800.0, 815.0).len();
    assert!(rows == 4 || rows == 5, "track in short pieces needs no more gantries than in one piece ({rows})");
}

/// Where the first foot of every support stands, and the support.
fn masts(network: &TrackNetwork) -> Vec<(Vec2, WireSupport, TrackCurve)> {
    let lines = overhead::plan(network).into_values();
    let all = lines.flat_map(|l| l.supports.into_iter().map(move |s| (s, l.segment.curve)));
    all.map(|(s, curve)| (curve.point_at(s.along) + right_of(curve.heading_at(s.along)) * s.feet[0], s, curve))
        .collect()
}

fn hangs(network: &TrackNetwork) -> usize {
    overhead::plan(network).values().map(|l| l.hangs.len()).sum()
}

#[test]
fn removed_masts() {
    let mut network = TrackNetwork::new();
    lay_straight(&mut network, 0.0, 400.0, 0.0, WIRED);
    let (all, hung) = (masts(&network), hangs(&network));
    let (foot, support, owner) = all[all.len() / 2].clone();
    network.remove_mast(foot);
    assert_eq!(masts(&network).len(), all.len() - 1, "the player can take away a mast");
    assert!(masts(&network).iter().all(|m| m.0.distance(foot) > 20.0));
    let line = line_at(&network, 100.0, 0.0);
    assert!(
        hangs(&network) == hung - 1 && line.wire_from < 1.0 && line.wire_to > 399.0,
        "and the wire goes on without it"
    );
    let anchor = network.anchor_at(owner.point_at(support.along), 1.0);
    assert_eq!(overhead::mount_at(&network, &anchor, EAST), SignalMount::Ground, "nothing can be hung there");
    network.place_signal(&network.anchor_at(vec2(30.0, 0.0), 1.0), EAST, SignalType::Block, 0, false);
    assert!(masts(&network).iter().all(|m| m.0.distance(foot) > 8.0), "it stays away when the track is divided");
    network.undo();
    assert!(
        network.undo() && masts(&network).len() == all.len() && network.bare_spots().is_empty(),
        "undo puts it back"
    );

    let every = |network: &TrackNetwork| network.segments().keys().copied().collect::<Vec<i32>>();
    network.remove_mast(foot);
    network.set_equipment(&every(&network), WIRED);
    assert_eq!(masts(&network).len(), all.len(), "so does fitting the track with the same catenary again");
    network.remove_mast(foot);
    network.remove(&every(&network));
    assert!(network.bare_spots().is_empty(), "nothing is remembered once the track is gone");

    for i in 0..4 {
        lay_straight(&mut network, 0.0, 400.0, 100.0 + i as f32 * 5.0, WIRED);
    }
    let (all, hung) = (masts(&network), hangs(&network));
    network.remove_mast(all[all.len() / 2].0);
    assert!(all.iter().all(|m| m.1.has_beam()));
    assert_eq!(
        (masts(&network).len(), hangs(&network)),
        (all.len() - 1, hung - 4),
        "a gantry goes with all it carried"
    );
    for mast in masts(&network) {
        network.remove_mast(mast.0);
    }
    assert_eq!((masts(&network).len(), hangs(&network)), (0, 0), "all of them can go");
}

#[test]
fn hung_signals() {
    let mut network = TrackNetwork::new();
    let hang = |network: &mut TrackNetwork, x: f32, side: f32, heading: f32| {
        network.place_signal(&network.anchor_at(vec2(x, side), 1.0), heading, SignalType::Block, 0, true)
    };
    let hangs_at = |network: &TrackNetwork, signal: TrackSignal| -> Vec<WireHang> {
        let place = network.nodes()[&signal.node_id].position;
        let lines = overhead::plan(network).into_values();
        lines
            .flat_map(|l| l.hangs.into_iter().filter(move |h| l.segment.curve.point_at(h.along).distance(place) < 0.1))
            .collect()
    };
    let mount = |network: &TrackNetwork, x: f32, side: f32, heading: f32| {
        overhead::mount_at(network, &network.anchor_at(vec2(x, side), 1.0), heading)
    };
    let gantries = |network: &TrackNetwork| -> usize {
        overhead::plan(network).values().map(|l| l.supports.iter().filter(|x| x.has_beam()).count()).sum()
    };

    lay_straight(&mut network, 0.0, 400.0, 0.0, WIRED);
    assert_eq!(mount(&network, 90.0, 0.0, EAST), SignalMount::Pole, "a signal over a single track goes to a mast");
    let signal = hang(&mut network, 90.0, 0.0, EAST);
    let found = hangs_at(&network, signal);
    assert!(
        found.len() == 1 && found[0].holder > 0.0 && !found[0].is_from_beam,
        "which moves to the signal, on its right"
    );
    assert_eq!(mount(&network, 90.0, 0.0, WEST), SignalMount::Beam, "one more for the other direction needs a beam");
    hang(&mut network, 90.0, 0.0, WEST);
    let found = hangs_at(&network, signal);
    assert!(found.len() == 1 && found[0].is_from_beam, "and gets it");
    assert!(network.undo());
    let found = hangs_at(&network, signal);
    assert!(found.len() == 1 && !found[0].is_from_beam, "undo takes it back");

    for i in 0..3 {
        lay_straight(&mut network, 0.0, 400.0, 100.0 + i as f32 * 5.0, WIRED);
    }
    let before = gantries(&network);
    let gantry = line_at(&network, 100.0, 100.0).hangs[2].along;
    let inner = hang(&mut network, gantry, 105.0, EAST);
    let other = hang(&mut network, gantry, 110.0, WEST);
    for signal in [inner, other] {
        let found = hangs_at(&network, signal);
        assert!(!found.is_empty() && found.iter().all(|h| h.is_from_beam), "signals over a group hang from its gantry");
    }
    assert_eq!(gantries(&network), before, "and share it");

    lay_straight(&mut network, 0.0, 400.0, 200.0, BARE);
    assert_eq!(mount(&network, 100.0, 200.0, EAST), SignalMount::Ground, "without catenary it stands on the ground");
}

/// A straight, an arc and a straight, laid in three pieces.
fn bend() -> TrackNetwork {
    let mut network = TrackNetwork::new();
    lay(&mut network, vec2(-300.0, 0.0), Vec2::ZERO);
    lay(&mut network, Vec2::ZERO, vec2(300.0, 120.0));
    let curve = network.segment(at(&network, 300.0, 120.0).segment_id).curve;
    lay(&mut network, curve.end(), curve.end() + direction(curve.end_heading()) * 200.0);
    network
}

fn snap(network: &TrackNetwork, point: Vec2) -> TrackAnchor {
    guides::snap(network, point, 3.0, SPACING)
}

#[test]
fn snapping() {
    let network = bend();
    let anchor = snap(&network, vec2(-100.0, 6.0));
    assert!(anchor.guide.is_some() && anchor.position.distance(vec2(-100.0, 5.0)) < 0.01, "snaps beside a track");
    assert!(snap(&network, vec2(-100.0, 1.0)).segment_id.is_some(), "the track itself wins when nearer");
    assert!(snap(&network, vec2(-299.0, 1.0)).node_id.is_some(), "track ends are favoured");
    let far = snap(&network, vec2(-100.0, 40.0));
    assert!(far.guide.is_none() && !far.is_attached(), "far away nothing snaps");
}

#[test]
fn following_a_track() {
    let plan = |network: &TrackNetwork, start: &TrackAnchor, end: &TrackAnchor| {
        let plan = planner::plan(network, start, end, true);
        assert_eq!(plan.problem, None);
        plan
    };
    for side in [1.0, -1.0] {
        let mut network = bend();
        let far = max_by_key(network.nodes().values(), |n| n.position.x).expect("there are joints");
        let far_side = far.position + right_of(far.heading) * side * SPACING;
        let start = snap(&network, vec2(-300.0, side * SPACING));
        let whole = plan(&network, &start, &snap(&network, far_side));
        assert_eq!(whole.curves.len(), 3, "follows a bend on side {side}");
        for curve in &whole.curves {
            for part in [0.0, 0.3, 0.7, 1.0] {
                let point = curve.point_at(curve.length * part);
                let near = network.find(point, 50.0).expect("the track is near");
                assert!(
                    (network.point_at(near).distance(point) - SPACING).abs() < 0.02,
                    "keeps its distance all along"
                );
            }
        }

        // In two goes, the second from the end of the first, and once backwards.
        let middle = snap(&network, vec2(-50.0, side * SPACING));
        let first = plan(&network, &start, &middle);
        network.build(start, middle.clone(), first.curves, BARE);
        let joint = network.anchor_at(middle.position, 0.1);
        let rest = plan(&network, &joint, &snap(&network, far_side));
        assert_eq!(rest.curves.len(), 3, "a second piece goes on following");
        assert!((rest.curves[1].radius() - whole.curves[1].radius()).abs() < 0.1);
        let back = plan(&network, &snap(&network, far_side), &joint);
        assert!((back.length() - rest.length()).abs() < 0.1, "also from the far end back to it");
    }

    let network = bend();
    let bent = plan(&network, &TrackAnchor::free(vec2(-300.0, 60.0)), &snap(&network, vec2(-100.0, 5.0)));
    assert!(
        bent.curves[bent.curves.len() - 1].end_heading().sin().abs() < 0.001,
        "a track from elsewhere ends parallel"
    );
    let onwards = plan(&network, &snap(&network, vec2(-100.0, 5.0)), &TrackAnchor::free(vec2(-220.0, 40.0)));
    assert!(onwards.curves[0].heading.sin().abs() < 0.001, "a track from beside starts parallel");
}

#[test]
fn bundles() {
    let free = |x: f32, z: f32| TrackAnchor::free(vec2(x, z));
    let mut network = TrackNetwork::new();
    let bundle = planner::plan_bundle(&network, &free(0.0, 0.0), &free(200.0, 0.0), 4, SPACING, true);
    assert!(bundle.is_valid() && bundle.jobs.len() == 4, "four tracks at once");
    let end = network.build_all(&bundle.jobs, BARE);
    assert!(network.segments().len() == 4 && network.find(vec2(100.0, 15.0), 0.1).is_some(), "they lie side by side");

    let bundle = planner::plan_bundle(&network, &network.anchor_at_node(&end), &free(450.0, 80.0), 4, SPACING, true);
    assert_eq!(bundle.problem, None, "the bundle continues in a curve");
    network.build_all(&bundle.jobs, BARE);
    assert_eq!((network.segments().len(), network.nodes().len()), (8, 12), "every track is joined to its own");
    network.undo();
    network.undo();
    assert!(network.segments().is_empty(), "a bundle is one step to undo");

    let bundle = planner::plan_bundle(&network, &free(0.0, 0.0), &free(200.0, 0.0), 2, -SPACING, true);
    network.build_all(&bundle.jobs, BARE);
    assert!(network.find(vec2(100.0, -5.0), 0.1).is_some(), "a negative spacing lays them on the left");

    // 192 m passes alone, but not with a track inside it.
    let mut network = TrackNetwork::new();
    lay_straight(&mut network, 0.0, 100.0, 0.0, BARE);
    let start = network.anchor_at(vec2(100.0, 0.0), 0.1);
    let target = TrackAnchor::free(TrackCurve::new(vec2(100.0, 0.0), 0.0, 150.0, 1.0 / 192.0).end());
    let is_valid = |count| planner::plan_bundle(&network, &start, &target, count, SPACING, true).is_valid();
    assert!(is_valid(1), "a single track just fits");
    assert!(!is_valid(2), "the inner track counts too");
}

#[test]
fn directions() {
    let network = bend();
    let heading = |to: Vec2, align| {
        planner::plan(&network, &TrackAnchor::free(vec2(-280.0, 60.0)), &TrackAnchor::free(to), align).curves[0].heading
    };
    assert!(heading(vec2(-80.0, 65.0), true).sin().abs() < 0.0001, "a nearly parallel straight becomes parallel");
    assert!(heading(vec2(-283.0, 200.0), true).cos().abs() < 0.0001, "or square");
    assert!(heading(vec2(-80.0, 65.0), false).sin().abs() > 0.01, "unless snapping is off");
}

#[test]
fn tunnels() {
    let is_on_map = |point: Vec2| Map::of(1).has(point, 1.0);
    let pairs: Vec<Vec<Tunnel>> = (0..50).map(|seed| Map::of(seed).tunnels()).collect();
    for (seed, pair) in pairs.iter().enumerate() {
        assert!((pair[0].heading - pair[1].heading).cos() < -0.999, "seed {seed} gives two tunnels on opposite edges");
        let mut tracks = pair.iter().flat_map(|t| t.tracks());
        assert!(tracks.all(|c| is_on_map(c.start) && is_on_map(c.end())), "seed {seed}");
    }
    assert!(pairs.iter().any(|p| p[0].portal.x.abs() > 2000.0), "tunnels lie on either pair of edges");
    assert!(pairs.iter().any(|p| p[0].portal.y.abs() > 2000.0), "tunnels lie on either pair of edges");
    assert_eq!(Map::of(7).tunnels(), Map::of(7).tunnels(), "same seed, same tunnels");

    let mut network = TrackNetwork::new();
    let tunnel = Map::of(1).tunnels()[0];
    network.add_obstacle(tunnel.hill());
    for track in tunnel.tracks() {
        network.add_fixed(track, BARE);
    }
    assert!(!network.undo() && network.segments().len() == 2, "tunnel tracks cannot be undone");

    let ahead = direction(tunnel.heading);
    let mouth = tunnel.tracks()[0].end();
    let start = network.anchor_at(mouth, 0.1);
    let bundle = planner::plan_bundle(&network, &start, &TrackAnchor::free(mouth + ahead * 300.0), 2, SPACING, true);
    assert_eq!(bundle.problem, None, "both tunnel tracks can be continued together");
    network.build_all(&bundle.jobs, BARE);
    assert_eq!(network.nodes().len(), 6, "and are joined to them");
    let inside =
        network.find(tunnel.portal + right_of(tunnel.heading) * -2.5, 0.5).expect("the track is there").segment_id;
    assert_eq!(network.stretch_at(inside).len(), 1, "tunnel track is a piece of its own");
    network.remove(&network.segments().keys().copied().collect::<Vec<i32>>());
    assert!(
        network.segments().len() == 2 && network.segments().values().all(|s| s.fixed),
        "removing everything leaves the tunnels"
    );

    let across = right_of(tunnel.heading) * 60.0;
    let hill = tunnel.portal - ahead * 25.0;
    let plan = planner::plan(&network, &TrackAnchor::free(hill - across), &TrackAnchor::free(hill + across), true);
    assert!(!plan.is_valid(), "no track through the hill");
}

#[test]
fn a_line_joins_the_tunnels() {
    for (seed, tiles) in (0..40).flat_map(|seed| [1024, 1536, 2048].map(|tiles| (seed, tiles))) {
        let map = Map { tiles, ..Map::of(seed) };
        let mut network = TrackNetwork::new();
        network.set_map(map);
        map.tunnels().iter().for_each(|tunnel| network.add_obstacle(tunnel.hill()));
        for track in map.tunnels().iter().flat_map(Tunnel::tracks) {
            network.add_fixed(track, BARE);
        }
        for curves in map.main_line() {
            assert!(curves.iter().all(|c| c.curvature.abs() < 1.0 / 600.0), "map {seed} has a sharp bend");
            let ends = [curves[0].start, curves[curves.len() - 1].end()].map(|end| network.anchor_at(end, 0.2));
            assert!(
                ends.iter().all(|end| end.node_id.is_some()),
                "map {seed} of {tiles}: it begins and ends at a tunnel"
            );
            let [start, end] = ends;
            assert!(curves.iter().all(|c| map.has(c.start, 0.0)), "map {seed}: it stays on the map");
            network.build(start, end, curves, BARE);
        }
        assert!(network.dead_ends().is_empty(), "map {seed} of {tiles}: nothing ends in between");
    }
    assert!(Map { has_tunnels: false, ..Map::of(1) }.main_line().is_empty());
}
