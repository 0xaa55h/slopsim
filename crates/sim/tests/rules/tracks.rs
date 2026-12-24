//! Geometry, network and planner.

use crate::station::try_to_lay;
use sim::math::{Vec2, right_of, vec2};
use sim::tracks::planner::{self, TrackPlan};
use sim::tracks::{
    Catenary, NetworkChange, Sleepers, TrackBed, TrackCurve, TrackEquipment, TrackNetwork, TrackNode, TrackTravel,
};

const CLOSE: f32 = 0.02;

fn plan(network: &TrackNetwork, from: Vec2, to: Vec2) -> TrackPlan {
    planner::plan(network, &network.anchor_at(from, 0.5), &network.anchor_at(to, 0.5), true)
}

fn lay(network: &mut TrackNetwork, from: Vec2, to: Vec2) -> TrackPlan {
    let made = plan(network, from, to);
    if made.is_valid() {
        let (start, end) = (network.anchor_at(from, 0.5), network.anchor_at(to, 0.5));
        network.build(start, end, made.curves.clone(), TrackEquipment::default());
    }
    made
}

/// Every segment meets its joints in place and in line with them.
fn is_smooth(network: &TrackNetwork) -> bool {
    let fits = |node: &TrackNode, point: Vec2, heading: f32| {
        node.position.distance(point) < CLOSE && (heading - node.heading).sin().abs() < 0.002
    };
    network.segments().values().all(|s| {
        fits(&network.nodes()[&s.start_node], s.curve.start, s.curve.heading)
            && fits(&network.nodes()[&s.end_node], s.curve.end(), s.curve.end_heading())
    })
}

fn segment_at(network: &TrackNetwork, x: f32, z: f32) -> i32 {
    network.find(vec2(x, z), 0.5).expect("there is track").segment_id
}

fn next(network: &TrackNetwork, segment: i32, forward: bool) -> Vec<i32> {
    let mut ids: Vec<i32> =
        network.continuations(TrackTravel::new(segment, forward)).iter().map(|t| t.segment_id).collect();
    ids.sort();
    ids
}

fn switches(network: &TrackNetwork) -> usize {
    network.nodes().keys().filter(|id| network.segments_at(**id).len() == 3).count()
}

#[test]
fn curves() {
    let arc = TrackCurve::tangent(vec2(10.0, 5.0), 0.3, vec2(200.0, 150.0)).expect("there is an arc");
    assert!(arc.end().distance(vec2(200.0, 150.0)) < CLOSE, "arc reaches its end");
    assert!(arc.curvature > 0.0, "bending towards +Z from +X is right");
    let back = arc.reversed();
    assert!(back.end().distance(arc.start) < CLOSE, "reversed arc ends at the start");
    assert!(back.point_at(30.0).distance(arc.point_at(arc.length - 30.0)) < CLOSE, "and follows the same line");
    let (first, second) = arc.split(80.0);
    assert!(
        first.end().distance(second.start) < CLOSE && second.end().distance(arc.end()) < CLOSE,
        "split arcs line up"
    );
    let beside = arc.point_at(70.0) + right_of(arc.heading_at(70.0)) * 6.0;
    assert!((arc.closest_distance(beside) - 70.0).abs() < CLOSE, "closest point on a right-hand arc");
    let beside = back.point_at(70.0) - right_of(back.heading_at(70.0)) * 6.0;
    assert!((back.closest_distance(beside) - 70.0).abs() < CLOSE, "closest point on a left-hand arc");
    assert_eq!(TrackCurve::tangent(Vec2::ZERO, 0.0, vec2(-50.0, 10.0)), None, "no arc to a point behind");
}

#[test]
fn laying() {
    let mut network = TrackNetwork::new();
    let plan = lay(&mut network, vec2(0.0, 0.0), vec2(100.0, 0.0));
    assert!(plan.is_valid() && plan.curves.len() == 1 && plan.curves[0].is_straight(), "free track is straight");
    let plan = lay(&mut network, vec2(100.0, 0.0), vec2(200.0, 20.0));
    assert!(plan.is_valid() && plan.curves.len() == 1 && !plan.curves[0].is_straight(), "continuing track curves");
    assert_eq!((network.nodes().len(), network.segments().len()), (3, 2), "continuing shares the joint");
    assert!(is_smooth(&network), "curve leaves smoothly");

    let mut network = TrackNetwork::new();
    lay(&mut network, vec2(0.0, 0.0), vec2(100.0, 0.0));
    let plan = lay(&mut network, vec2(100.0, 0.0), vec2(200.0, 1.0));
    assert!(plan.is_valid() && plan.curves[0].is_straight(), "aiming almost straight gives a straight");
    let plan = lay(&mut network, vec2(-150.0, 30.0), vec2(0.0, 0.0));
    assert!(plan.is_valid() && is_smooth(&network), "free start joins an open end smoothly");
    assert_eq!(network.segments().len(), 3);
}

#[test]
fn laying_switches() {
    let mut network = TrackNetwork::new();
    lay(&mut network, vec2(0.0, 0.0), vec2(200.0, 0.0));
    let made = lay(&mut network, vec2(100.0, 0.0), vec2(180.0, 15.0));
    assert!(made.is_valid(), "{:?}", made.problem);
    assert_eq!((network.segments().len(), network.nodes().len()), (3, 4), "starting mid-track makes a switch");

    let west = segment_at(&network, 50.0, 0.0);
    let east = segment_at(&network, 150.0, 0.0);
    let branch = segment_at(&network, 180.0, 15.0);
    let mut both = vec![east, branch];
    both.sort();
    assert_eq!(next(&network, west, true), both, "switch leads both ways");
    assert_eq!(next(&network, east, false), [west], "main leads back to the single side");
    assert_eq!(next(&network, branch, false), [west], "branch leads back, never onto the main");
    assert!(next(&network, east, true).is_empty(), "open end leads nowhere");
    assert!(!plan(&network, vec2(100.0, 0.0), vec2(180.0, -15.0)).is_valid(), "second switch at a joint is refused");

    // Both ends on the same segment.
    let mut network = TrackNetwork::new();
    lay(&mut network, vec2(-400.0, 0.0), vec2(400.0, 0.0));
    lay(&mut network, vec2(-300.0, 0.0), vec2(-220.0, 15.0));
    let made = lay(&mut network, vec2(-220.0, 15.0), vec2(100.0, 0.0));
    assert!(made.is_valid() && is_smooth(&network), "loop closes onto the same track ({:?})", made.problem);
    assert_eq!(switches(&network), 2, "loop has two switches");
}

#[test]
fn joining() {
    let mut network = TrackNetwork::new();
    lay(&mut network, vec2(0.0, 0.0), vec2(50.0, 0.0));
    lay(&mut network, vec2(300.0, 250.0), vec2(300.0, 300.0));
    let plan = lay(&mut network, vec2(50.0, 0.0), vec2(300.0, 250.0));
    assert!(plan.is_valid() && is_smooth(&network), "corner joins two open ends ({:?})", plan.problem);

    let mut network = TrackNetwork::new();
    lay(&mut network, vec2(-200.0, 0.0), vec2(200.0, 0.0));
    lay(&mut network, vec2(-200.0, 5.0), vec2(200.0, 5.0));
    let plan = lay(&mut network, vec2(-40.0, 0.0), vec2(40.0, 5.0));
    assert!(plan.is_valid() && is_smooth(&network), "crossover between tracks 5 m apart ({:?})", plan.problem);
    assert_eq!(switches(&network), 2, "crossover has two switches");
    let plan = lay(&mut network, vec2(150.0, 0.0), vec2(70.0, 5.0));
    assert!(plan.is_valid() && is_smooth(&network), "opposite crossover ({:?})", plan.problem);
}

#[test]
fn refusals() {
    let mut network = TrackNetwork::new();
    lay(&mut network, vec2(0.0, 0.0), vec2(200.0, 0.0));
    for (from, to, name) in [
        (vec2(200.0, 0.0), vec2(250.0, 40.0), "tight curve"),
        (vec2(200.0, 0.0), vec2(205.0, 0.0), "tiny track"),
        (vec2(100.0, -50.0), vec2(100.0, 50.0), "crossing"),
        (vec2(0.0, 2.0), vec2(200.0, 2.0), "parallel track 2 m away"),
        (vec2(50.0, 0.0), vec2(150.0, 0.0), "laying along a track"),
        (vec2(50.0, 0.0), vec2(150.0, 1.0), "nearly laying along a track"),
        (vec2(1990.0, 0.0), vec2(2060.0, 0.0), "leaving the map"),
    ] {
        assert!(!plan(&network, from, to).is_valid(), "{name}");
    }
    lay(&mut network, vec2(100.0, 40.0), vec2(200.0, 40.0));
    assert!(!plan(&network, vec2(60.0, 0.0), vec2(190.0, 48.0)).is_valid(), "branch crossing a third track");
    assert!(plan(&network, vec2(0.0, 5.0), vec2(90.0, 5.0)).is_valid(), "parallel track 5 m away is fine");
}

#[test]
fn editing() {
    let mut network = TrackNetwork::new();
    lay(&mut network, vec2(0.0, 0.0), vec2(200.0, 0.0));
    lay(&mut network, vec2(100.0, 0.0), vec2(180.0, 15.0));
    network.undo();
    assert_eq!((network.segments().len(), network.nodes().len()), (1, 2), "undo removes the branch and its switch");

    let id = *network.segments().keys().next().expect("there is one");
    let fitted =
        TrackEquipment { catenary: Catenary::Ac25kV, etcs: true, sleepers: Sleepers::Wood, bed: TrackBed::Slab };
    network.set_equipment(&[id], fitted);
    lay(&mut network, vec2(100.0, 0.0), vec2(180.0, 15.0));
    assert_eq!(
        network.segments().values().filter(|s| s.equipment == fitted).count(),
        2,
        "split halves keep their equipment"
    );
    network.undo();
    network.undo();
    assert_eq!(network.segment(id).equipment, TrackEquipment::default(), "undo restores equipment");

    network.remove(&[id]);
    assert!(network.segments().is_empty() && network.nodes().is_empty(), "removing track removes unused joints");
    network.undo();
    assert_eq!((network.segments().len(), network.nodes().len()), (1, 2), "undo restores removed track");
    network.undo();
    assert!(!network.undo(), "nothing left to undo");
    let changes = network.take_changes().into_iter().filter(|c| *c == NetworkChange::Edited).count();
    assert_eq!(changes, 10, "every edit is announced");
}

#[test]
fn refused_track_is_not_laid() {
    let mut network = TrackNetwork::new();
    assert!(try_to_lay(&mut network, vec2(0.0, 0.0), vec2(5.0, 0.0), TrackEquipment::default()).is_some());
    assert!(network.segments().is_empty());
}
