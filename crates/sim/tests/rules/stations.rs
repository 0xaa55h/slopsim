//! Platforms, crosswalks, buildings and buffer stops.

use crate::station::{EAST, WEST, at, lay, try_to_lay};
use sim::math::{Rect, Vec2, direction, right_of, sign, vec2};
use sim::signals::SignalType;
use sim::stations::{
    BuildingKind, Crosswalk, CrosswalkPlan, Platform, PlatformPlan, PlatformWish, StationStyle, ground_height_at,
    plan_building, plan_crosswalk, plan_platform, room_at,
};
use sim::tracks::overhead::{self, OverheadLine, WireSupport};
use sim::tracks::{Catenary, TrackAnchor, TrackCurve, TrackEquipment, TrackNetwork, guides};
use sim::trains::{Destination, ESO_ORIGINAL, Fleet};

const MODERN: PlatformWish = PlatformWish { style: StationStyle::Modern, has_roof: false, width: None };
const OLD: PlatformWish = PlatformWish { style: StationStyle::Old, ..MODERN };
// Where the edge of a platform beside a straight track is.
const EDGE: f32 = 1.67;

fn lines(offsets: &[f32]) -> TrackNetwork {
    let mut network = TrackNetwork::new();
    for z in offsets {
        lay(&mut network, vec2(-200.0, *z), vec2(200.0, *z));
    }
    network
}

fn may_lay(network: &mut TrackNetwork, from: Vec2, to: Vec2) -> bool {
    try_to_lay(network, from, to, TrackEquipment::default()).is_none()
}

fn plan(network: &TrackNetwork, from: Vec2, to: Vec2, side: f32, wish: PlatformWish) -> PlatformPlan {
    plan_platform(network, from, vec2(0.0, side), to, wish)
}

fn add(network: &mut TrackNetwork, from: Vec2, to: Vec2, side: f32, wish: PlatformWish) -> Platform {
    let plan = plan(network, from, to, side, wish);
    assert_eq!(plan.problem, None);
    network.add_platform(plan.platform.expect("it is valid"))
}

#[test]
fn platforms_of_any_length() {
    let mut network = TrackNetwork::new();
    for z in [0.0, 10.0] {
        for x in [-1800.0, -600.0, 600.0] {
            lay(&mut network, vec2(x, z), vec2(x + 1200.0, z));
        }
    }
    let planned = plan(&network, vec2(-1700.0, 0.0), vec2(1700.0, 3.0), 1.0, PlatformWish { has_roof: true, ..MODERN });
    assert!(planned.is_valid() && planned.is_island, "{:?}", planned.problem);
    let platform = network.add_platform(planned.platform.expect("it is valid"));
    assert!((platform.length() - 3400.0).abs() < 0.5, "{} m", platform.length());
    assert!([-1690.0, 0.0, 1690.0].iter().all(|x| platform.has(vec2(*x, 3.0))));
    let stop = Destination::at_platform(&network, vec2(1500.0, 3.0), None, 500.0).expect("it is on the platform");
    assert!(!stop.stops.is_empty(), "trains stop there");
}

#[test]
fn edges_of_islands() {
    // The second track comes nearer by a metre, as after a bend.
    let mut uneven = lines(&[0.0]);
    lay(&mut uneven, vec2(-200.0, 9.0), vec2(0.0, 9.0));
    // Not through the planner, which would keep it parallel.
    let bend = TrackCurve::tangent(vec2(0.0, 9.0), 0.0, vec2(100.0, 8.0)).expect("there is an arc");
    uneven.build(
        uneven.anchor_at(bend.start, 1.0),
        TrackAnchor::free(bend.end()),
        vec![bend],
        TrackEquipment::default(),
    );
    let planned = plan(&uneven, vec2(-80.0, 0.0), vec2(80.0, 6.0), 1.0, MODERN);
    assert!(planned.is_valid() && planned.is_island);
    let built = uneven.add_platform(planned.platform.expect("it is valid"));
    assert!(
        built.width_at(0.0) > built.width_at(built.length()) + 0.3,
        "between tracks that come nearer it gets narrower"
    );
    let far = built.far_side(&uneven).tracks;
    assert!(
        far.len() == 1 && far[0].x == 0.0 && far[0].y > built.length() - 0.1,
        "with an edge along both, all the way"
    );
    let is_on = |x: f32| built.locate(vec2(x, 7.2), 0.0).is_some();
    assert!(is_on(-60.0) && !is_on(75.0), "and is no wider than there is room");

    let mut siding = lines(&[0.0]);
    lay(&mut siding, vec2(-200.0, 9.0), vec2(0.0, 9.0));
    let half = add(&mut siding, vec2(-80.0, 0.0), vec2(80.0, 6.0), 1.0, MODERN);
    let far = half.far_side(&siding).tracks;
    assert!(
        far.len() == 1 && far[0].x == 0.0 && far[0].y > 75.0 && far[0].y < 85.0,
        "where the other track ends, so does its edge"
    );
}

#[test]
fn track_along_the_back() {
    let mut network = lines(&[0.0]);
    let lone = add(&mut network, vec2(-80.0, 0.0), vec2(80.0, 3.0), 1.0, MODERN);
    assert!(lone.far_side(&network).tracks.is_empty(), "beside one track there is one edge");
    let anchor = guides::snap(&network, vec2(-90.0, 7.6), 3.0, 5.0);
    assert!(
        anchor.guide.is_none() || anchor.position.y.abs() < 5.1,
        "past its end a new track keeps the usual distance"
    );
    let anchor = guides::snap(&network, vec2(-70.0, 7.9), 3.0, 5.0);
    let back = 4.0 + 2.0 * EDGE;
    assert!(
        anchor.guide.is_some() && (anchor.position.y - back).abs() < 0.01,
        "but along its back it snaps to where trains can stop"
    );
    lay(&mut network, vec2(-200.0, back), vec2(200.0, back));
    let far = lone.far_side(&network).tracks;
    assert!(far.len() == 1 && far[0].y - far[0].x > lone.length() - 0.1, "then the platform serves both");
    let stop = Destination::at_platform(&network, vec2(0.0, 5.4), None, 40.0).expect("it is on the platform");
    assert!(stop.stops.iter().all(|s| (s.point.y - back).abs() < 0.02), "and trains stop at either");
}

#[test]
fn names() {
    let mut network = lines(&[0.0, 10.0]);
    let first = add(&mut network, vec2(-50.0, 0.0), vec2(50.0, 9.0), 1.0, MODERN);
    let second = add(&mut network, vec2(-50.0, 0.0), vec2(50.0, -3.0), -1.0, MODERN);
    assert_eq!((network.stations().len(), second.number), (1, 2), "platforms near each other are one station");
    assert_eq!(first.station_id, second.station_id);
    lay(&mut network, vec2(700.0, 0.0), vec2(1000.0, 0.0));
    let far = add(&mut network, vec2(750.0, 0.0), vec2(850.0, 3.0), 1.0, OLD);
    let name = |network: &TrackNetwork, id: i32| network.stations()[&id].name.clone();
    assert_eq!((network.stations().len(), far.number), (2, 1), "one far away has its own numbers");
    assert_ne!(name(&network, first.station_id), name(&network, far.station_id), "and its own name");
    network.rename_station(far.station_id, "  Horní Dolní ");
    assert_eq!(name(&network, far.station_id), "Horní Dolní", "it can be renamed");
    assert!(network.undo() && name(&network, far.station_id) != "Horní Dolní", "which undoes");
    network.rename_station(far.station_id, " ");
    assert_ne!(name(&network, far.station_id).trim(), "", "but not to nothing");
    network.remove_platform(far.id);
    assert_eq!(network.stations().len(), 1, "a station goes with the last thing in it");
}

#[test]
fn buildings() {
    let mut network = lines(&[0.0]);
    let platform = add(&mut network, vec2(-60.0, 0.0), vec2(60.0, 3.0), 1.0, MODERN);
    for kind in BuildingKind::ALL {
        let plan = plan_building(&network, vec2(0.0, 12.0), kind, 0);
        assert_eq!((plan.problem, plan.building.station_id), (None, platform.station_id), "{kind:?}");
        let front = plan.building.place.y - plan.building.size().y / 2.0;
        assert!((front - 5.82).abs() < 0.02, "{kind:?} stands right behind the platform ({front})");
        assert!(direction(plan.building.facing).y < -0.99, "{kind:?} faces the platform");
    }
    let house = network.add_building(plan_building(&network, vec2(0.0, 12.0), BuildingKind::Country, 0).building);
    assert_eq!(house.floor(&network), platform.top(), "its floor is level with the platform");
    let doors = platform.far_side(&network).doors;
    assert!(
        doors.len() == 1 && (doors[0].y - doors[0].x - house.size().x).abs() < 3.5,
        "and the railing is open in front of it"
    );
    assert!(house.contains(vec2(9.0, 12.0), 0.0) && !house.contains(vec2(11.0, 12.0), 0.0), "it covers its ground");
    assert!(house.points(2.0).iter().all(|p| house.contains(*p, 0.01)));
    let plan = |x: f32, z: f32, kind, quarters| plan_building(&network, vec2(x, z), kind, quarters);
    assert!(!plan(8.0, 13.0, BuildingKind::SignalBox, 0).is_valid(), "two do not overlap");
    let alone = plan(150.0, -3.0, BuildingKind::SignalBox, 0);
    assert!(alone.is_valid() && alone.building.place.y < -7.0, "beside a track it keeps clear of it");
    assert!(direction(alone.building.facing).y > 0.99, "and faces it");
    let turned = plan(150.0, -30.0, BuildingKind::Country, 1);
    assert!(turned.is_valid() && direction(turned.building.facing).x.abs() > 0.99, "it can be turned");
    let far = plan(500.0, 500.0, BuildingKind::Town, 0);
    assert!(far.is_valid() && far.building.station_id == 0, "far from everything it begins a new station");
    assert!(!may_lay(&mut network, vec2(-100.0, 14.0), vec2(100.0, 14.0)), "no track leads through it");
    network.remove_building(house.id);
    assert!(network.buildings().is_empty() && network.undo() && network.buildings().len() == 1, "removing it undoes");
}

#[test]
fn roofs() {
    let mut network = lines(&[0.0]);
    add(&mut network, vec2(-150.0, 0.0), vec2(50.0, 3.0), 1.0, PlatformWish { has_roof: true, ..MODERN });
    // Where signals stand beside the track.
    let room = |x: f32, heading: f32| room_at(&network, vec2(x, 0.0) + right_of(heading) * 2.5);
    let below = room(-50.0, EAST).expect("there is a roof");
    assert!(below > 2.0 && below < 4.0, "there is room for a signal below a roof ({below} m)");
    assert_eq!((room(-50.0, WEST), room(150.0, EAST)), (None, None), "but only there");
}

#[test]
fn shapes() {
    let single = lines(&[0.0]);
    let planned = plan(&single, vec2(-50.0, 0.0), vec2(50.0, 7.0), 1.0, MODERN);
    assert!(planned.is_valid() && !planned.is_island);
    let platform = planned.platform.expect("it is valid");
    assert!(platform.width == 4.0 && (platform.length() - 100.0).abs() < 0.1, "a platform beside one track");
    let place = platform.locate(vec2(0.0, 3.0), 0.0).expect("it is on the platform");
    assert!(
        (place.along - 50.0).abs() < 0.1 && (place.across - (3.0 - EDGE)).abs() < 0.01,
        "places on it are measured from its start and edge"
    );
    assert_eq!(platform.locate(vec2(0.0, -3.0), 0.0), None, "it is only on its side");
    assert_eq!(platform.locate(vec2(60.0, 3.0), 0.0), None, "and as long as it is");
    let back = plan(&single, vec2(50.0, 0.0), vec2(-50.0, 7.0), 1.0, MODERN).platform.expect("it is valid");
    assert!(back.side == -1 && back.has(vec2(0.0, 3.0)), "drawn the other way it lies on the same side");
    assert!(!plan(&single, vec2(0.0, 0.0), vec2(5.0, 3.0), 1.0, MODERN).is_valid(), "a very short one is refused");
    let wide = plan(&single, vec2(0.0, 0.0), vec2(50.0, 3.0), 1.0, PlatformWish { width: Some(6.0), ..MODERN });
    assert_eq!(wide.platform.expect("it is valid").width, 6.0, "its width can be chosen");

    let mut pair = lines(&[0.0, 10.0]);
    let between = plan(&pair, vec2(-50.0, 0.0), vec2(50.0, 9.0), 1.0, MODERN);
    assert!(between.is_island);
    let island = between.platform.expect("it is valid");
    assert!(
        (island.width - (10.0 - 2.0 * EDGE)).abs() < 0.02,
        "it fills the room between two tracks ({} m)",
        island.width
    );
    let near = lines(&[0.0, 5.0]);
    let modern = plan(&near, vec2(-50.0, 0.0), vec2(50.0, 3.0), 1.0, MODERN);
    assert!(!modern.is_valid(), "a modern one needs more than 5 m between the tracks");
    let old = plan(&near, vec2(-50.0, 0.0), vec2(50.0, 3.0), 1.0, OLD);
    assert!(old.is_valid() && old.is_island, "an old one fits there");
    let full = plan(&pair, vec2(-50.0, 0.0), vec2(50.0, 3.0), 1.0, PlatformWish { width: Some(3.0), ..MODERN });
    assert!(full.is_island && full.platform.expect("it is valid").width == island.width, "whatever width was chosen");

    let first = pair.add_platform(island);
    let next = plan(&pair, vec2(-50.0, 10.0), vec2(50.0, 13.0), 1.0, MODERN).platform.expect("it is valid");
    assert_eq!(next.number, 2, "platforms are numbered");
    pair.remove(&pair.segments().keys().copied().collect::<Vec<i32>>());
    assert_eq!(pair.platforms().values().collect::<Vec<_>>(), [&first], "it stays when the track is removed");
}

#[test]
fn following_a_curve() {
    let mut bent = TrackNetwork::new();
    lay(&mut bent, vec2(0.0, 0.0), vec2(100.0, 0.0));
    lay(&mut bent, vec2(100.0, 0.0), vec2(200.0, 20.0));
    bent.place_signal(&bent.anchor_at(vec2(50.0, 0.0), 1.0), EAST, SignalType::Exit, 0, false);
    let curved = add(&mut bent, vec2(20.0, 0.0), vec2(190.0, 21.0), -1.0, MODERN);
    assert!(
        curved.path().len() == 3 && curved.edge() > EDGE,
        "it follows a track over joints and round a curve, further away"
    );
    assert_eq!(bent.platforms().len(), 1);
    assert!(bent.undo() && bent.platforms().is_empty(), "undo takes it away");
}

#[test]
fn obstacles() {
    let mut network = lines(&[0.0]);
    add(&mut network, vec2(-50.0, 0.0), vec2(50.0, 3.0), 1.0, MODERN);
    assert!(!may_lay(&mut network, vec2(-100.0, 0.0), vec2(0.0, 12.0)), "no track leads through a platform");
    assert!(!may_lay(&mut network, vec2(0.0, -40.0), vec2(0.0, 40.0)), "nor across it");
    assert!(may_lay(&mut network, vec2(-100.0, 20.0), vec2(100.0, 20.0)), "but it may pass by");
    assert!(!plan(&network, vec2(0.0, 0.0), vec2(80.0, 3.0), 1.0, MODERN).is_valid(), "platforms do not overlap");
    assert!(plan(&network, vec2(0.0, 0.0), vec2(80.0, -3.0), -1.0, MODERN).is_valid(), "one on the other side is fine");
    let mut branching = lines(&[0.0]);
    lay(&mut branching, vec2(0.0, 0.0), vec2(80.0, 10.0));
    let is_valid = |x: f32, z: f32| plan(&branching, vec2(-50.0, 0.0), vec2(x, z), 1.0, MODERN).is_valid();
    assert!(!is_valid(60.0, -1.0), "nor does one stand on a branching track");
    assert!(is_valid(60.0, 8.0), "but it can follow the branch");
    assert!(is_valid(-5.0, 3.0), "it may end before the switch");
}

#[test]
fn dips() {
    let mut network = lines(&[0.0, 10.0]);
    let platform = add(&mut network, vec2(-50.0, 0.0), vec2(50.0, 9.0), 1.0, MODERN);
    let height = |network: &TrackNetwork, x: f32, z: f32| ground_height_at(network, vec2(x, z));
    assert!((height(&network, 0.0, 5.0) - 1.07).abs() < 0.001, "one stands on a platform");
    assert_eq!(height(&network, 0.0, -5.0), 0.0, "or on the ground");
    network
        .add_crosswalk(plan_crosswalk(&network, vec2(0.0, -4.0), 0.0, vec2(0.0, 5.0), StationStyle::Modern).crosswalk);
    assert_eq!(height(&network, 0.0, 3.0), Crosswalk::TOP, "a crosswalk lowers it to the rails");
    assert_eq!(height(&network, 30.0, 3.0), platform.top(), "but not elsewhere");
    let half = height(&network, 1.3 + platform.ramp_length() / 2.0, 3.0);
    assert!(half > Crosswalk::TOP + 0.2 && half < platform.top() - 0.2, "with ramps beside it");
    network.undo();
    assert_eq!(height(&network, 0.0, 3.0), platform.top(), "without the crosswalk it is level again");
}

#[test]
fn crosswalks() {
    let mut network = lines(&[0.0, 5.0, 15.0]);
    let over = |network: &TrackNetwork, from: f32, to: f32, x: f32| -> CrosswalkPlan {
        plan_crosswalk(network, vec2(x, from), 0.0, vec2(x + 7.0, to), StationStyle::Old)
    };
    let plan = over(&network, -4.0, 19.0, 0.0);
    assert!(
        plan.is_valid() && plan.tracks == 3 && plan.crosswalk.to.x.abs() < 0.01,
        "a crosswalk leads square over the tracks"
    );
    let short = over(&network, -0.5, 5.5, 0.0).crosswalk;
    assert!(short.from.y < -2.5 && short.to.y > 7.5, "it always reaches clear of the outer tracks");
    assert!(!over(&network, 7.0, 10.0, 0.0).is_valid(), "one over no track is refused");
    network.add_crosswalk(plan.crosswalk);
    assert!(
        !over(&network, -4.0, 8.0, 2.0).is_valid() && over(&network, -4.0, 8.0, 10.0).is_valid(),
        "two do not overlap"
    );

    network.place_signal(&network.anchor_at(vec2(0.0, 5.0), 1.0), EAST, SignalType::Exit, 0, false);
    assert_eq!(plan.crosswalk.meetings(&network).len(), 3, "a joint right on it does not matter");
    let mut branching = lines(&[0.0]);
    lay(&mut branching, vec2(0.0, 0.0), vec2(80.0, 10.0));
    let plan = plan_crosswalk(&branching, vec2(12.0, -4.0), 0.0, vec2(12.0, 5.0), StationStyle::Modern);
    assert!(!plan.is_valid(), "none leads over a switch");
}

#[test]
fn dead_ends() {
    let mut network = lines(&[0.0]);
    let ends = network.dead_ends();
    assert_eq!(ends.len(), 2, "a track has a buffer stop at both ends");
    assert!(ends.iter().all(|e| direction(e.heading).x * e.node.position.x > 0.0));
    lay(&mut network, vec2(200.0, 0.0), vec2(300.0, 0.0));
    assert_eq!(network.dead_ends().len(), 2, "where it goes on there is none");
    lay(&mut network, vec2(0.0, 0.0), vec2(80.0, 10.0));
    assert_eq!(network.dead_ends().len(), 3, "a branch has its own");
    let mut tunnel = TrackNetwork::new();
    tunnel.add_obstacle(Rect::new(-20.0, -10.0, 20.0, 20.0));
    tunnel.add_fixed(TrackCurve::new(vec2(-15.0, 0.0), 0.0, 45.0, 0.0), TrackEquipment::default());
    let ends = tunnel.dead_ends();
    assert!(ends.len() == 1 && ends[0].node.position.x > 0.0, "nor is there one where the track leaves the map");

    let fleet = Fleet::new(lines(&[0.0]));
    let problem = |x: f32| fleet.find_problem(at(fleet.network(), x, 0.0), &[&ESO_ORIGINAL]);
    assert!(problem(190.0).is_some() && problem(187.0).is_none(), "vehicles are not put into a buffer stop");
}

#[test]
fn masts() {
    let mut network = TrackNetwork::new();
    try_to_lay(&mut network, vec2(-200.0, 0.0), vec2(200.0, 0.0), TrackEquipment::wired(Catenary::Dc3kV));
    let only_line = |network: &TrackNetwork| -> OverheadLine {
        let mut lines = overhead::plan(network).into_values();
        assert_eq!(lines.len(), 1);
        lines.next().expect("there is one")
    };
    let side_of = |support: &WireSupport| {
        assert_eq!(support.feet.len(), 1);
        sign(support.feet[0])
    };
    let before = only_line(&network);
    let side = side_of(&before.supports[3]);
    add(&mut network, vec2(-180.0, 0.0), vec2(180.0, side * 3.0), side, MODERN);
    let after = only_line(&network);
    assert_eq!(after.supports.len(), before.supports.len());
    let inner = &after.supports[1..after.supports.len() - 1];
    assert!(inner.iter().all(|s| side_of(s) == -side), "masts move to the side without a platform");
    let x = -200.0 + after.supports[3].along;
    network.add_crosswalk(plan_crosswalk(&network, vec2(x, -4.0), 0.0, vec2(x, 4.0), StationStyle::Modern).crosswalk);
    let supports = only_line(&network).supports;
    assert!(
        supports.iter().all(|s| (-200.0 + s.along - x).abs() > Crosswalk::HALF_WIDTH),
        "and out of the way of people"
    );
}
