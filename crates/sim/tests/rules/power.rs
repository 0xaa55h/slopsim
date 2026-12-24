//! Electric locomotives go only where a wire has a voltage they are made for.

use crate::station::*;
use sim::math::vec2;
use sim::signals::SignalType;
use sim::tracks::Catenary::{self, Ac25kV, Dc3kV, Neutral};
use sim::tracks::TrackEquipment;
use sim::tracks::electrification::RUN_UP;
use sim::trains::{
    BPEE, BREJLOVEC_CESKE_DRAHY, Destination, ESO_CESKE_DRAHY, Fleet, PERSHING_GREEN, TripPlan, VECTRON, Vehicle,
    ZEHLICKA_111, ZEHLICKA_210,
};

const PERSHING: Vehicle = &PERSHING_GREEN;
const BOTH: Vehicle = &ESO_CESKE_DRAHY;
const DIESEL: Vehicle = &BREJLOVEC_CESKE_DRAHY;
const COACH: Vehicle = &BPEE;
const ARRIVED: Option<&str> = Some("V cíli");
// Where the second part of `halves` begins.
const MIDDLE: f32 = 300.0;

/// 600 m of track, the second half fitted differently.
fn halves(first: Catenary, second: Catenary) -> Fleet {
    Fleet::new(line(&[(MIDDLE, TrackEquipment::wired(first)), (MIDDLE, TrackEquipment::wired(second))]))
}

/// 500 m under 3 kV, 100 m neutral and 700 m under 25 kV.
fn neutral() -> Fleet {
    Fleet::new(line(
        &[(500.0, Dc3kV), (100.0, Neutral), (700.0, Ac25kV)].map(|(m, wire)| (m, TrackEquipment::wired(wire))),
    ))
}

fn on(fleet: &Fleet, x: f32) -> Destination {
    Destination::on_track(fleet.network(), at(fleet.network(), x, 0.0))
}

fn place(fleet: &mut Fleet, x: f32, vehicles: &[Vehicle]) -> i32 {
    let place = at(fleet.network(), x, 0.0);
    put(fleet, place, true, vehicles)
}

fn plan(fleet: &Fleet, train: i32, x: f32) -> TripPlan {
    fleet.plan_trip(train, &on(fleet, x))
}

fn send(fleet: &mut Fleet, train: i32, x: f32) -> bool {
    let there = on(fleet, x);
    fleet.send(train, &there).is_valid()
}

fn has_power(fleet: &Fleet, train: i32) -> bool {
    fleet.has_power(fleet.train(train))
}

fn wire(s: &mut Station, segments: &[i32], catenary: Catenary) {
    s.edit(|n| n.set_equipment(segments, TrackEquipment::wired(catenary)));
}

fn wire_all(s: &mut Station, catenary: Catenary) {
    let all: Vec<i32> = s.network().segments().keys().copied().collect();
    wire(s, &all, catenary);
}

#[test]
fn voltages() {
    let works: [(Catenary, &[Vehicle]); 3] = [
        (Catenary::None, &[DIESEL]),
        (Dc3kV, &[DIESEL, PERSHING, BOTH, &VECTRON, &ZEHLICKA_111]),
        (Ac25kV, &[DIESEL, BOTH, &VECTRON, &ZEHLICKA_210]),
    ];
    for (catenary, fit) in works {
        for vehicle in [DIESEL, PERSHING, BOTH, &VECTRON, &ZEHLICKA_111, &ZEHLICKA_210] {
            let mut s = Station::new();
            wire_all(&mut s, catenary);
            let train = s.put(-900.0, true, &[vehicle, COACH]);
            let there = Destination::joint(s.exit_main.node_id);
            let plan = s.send(train, &there);
            let may = fit.contains(&vehicle);
            let what = format!("{} and {catenary:?}: {:?}", vehicle.class, plan.problem);
            assert_eq!((plan.is_valid(), plan.lacks_power, has_power(&s, train)), (may, !may, may), "{what}");
            if may {
                assert!(arrive(&mut s, train, 150.0) && s.train(train).notice() == ARRIVED, "{what}, and gets there");
            }
        }
    }
}

#[test]
fn from_one_voltage_to_the_other() {
    let mut fleet = halves(Dc3kV, Ac25kV);
    let both = place(&mut fleet, 100.0, &[BOTH]);
    assert!(send(&mut fleet, both, 550.0) && arrive(&mut fleet, both, 100.0), "one for both goes from 3 kV to 25 kV");
    assert!(nose(&fleet, both).x > MIDDLE + 200.0);
    let pershing = place(&mut fleet, 100.0, &[PERSHING]);
    let refused = plan(&fleet, pershing, 400.0);
    assert!(!refused.is_valid() && refused.lacks_power, "one for 3 kV does not");
    assert!(refused.problem.is_some_and(|p| p.ends_with("pod trolejí 3 kV")));
    assert!(plan(&fleet, pershing, 250.0).is_valid(), "but it goes up to there");
    let missing = |vehicles: &[Vehicle]| fleet.find_missing_supply(at(fleet.network(), 400.0, 0.0), vehicles);
    assert_eq!(
        missing(&[PERSHING]).as_deref(),
        Some("3 kV"),
        "the planner warns where one is about to be put without power"
    );
    assert_eq!((missing(&[PERSHING, DIESEL]), missing(&[COACH])), (None, None));
}

#[test]
fn detour() {
    let mut s = Station::new();
    wire_all(&mut s, Dc3kV);
    let straight = s.segment_at(0.0);
    wire(&mut s, &[straight], Catenary::None);
    let train = s.put(-900.0, true, &[PERSHING, COACH]);
    let there = Destination::joint(s.block1.node_id);
    let plan = s.send(train, &there);
    assert!(
        plan.is_valid() && plan.path.iter().all(|t| t.segment_id != straight),
        "it goes round track without a wire"
    );
    assert!(arrive(&mut s, train, 300.0) && s.train(train).notice() == ARRIVED, "and arrives");
}

#[test]
fn pushing() {
    let mut fleet = halves(Dc3kV, Catenary::None);
    // Three coaches of 24.5 m go first, the locomotive's middle is 81.9 m behind.
    let pushing = place(&mut fleet, 150.0, &[COACH, COACH, COACH, PERSHING]);
    let is_valid = |fleet: &Fleet, train: i32, x: f32| plan(fleet, train, x).is_valid();
    assert!(
        is_valid(&fleet, pushing, MIDDLE + 60.0) && is_valid(&fleet, pushing, MIDDLE + 81.0),
        "coaches can be pushed where there is no wire"
    );
    let further = plan(&fleet, pushing, MIDDLE + 84.0);
    assert!(!further.is_valid() && further.lacks_power, "as far as the locomotive stays under it");
    assert!(send(&mut fleet, pushing, MIDDLE + 60.0) && arrive(&mut fleet, pushing, 120.0));
    assert!((nose(&fleet, pushing).x - MIDDLE - 60.0).abs() < 0.2, "and it does that");
    assert!(is_valid(&fleet, pushing, 100.0), "it can pull them out again");
    fleet.remove(pushing);
    let pulling = place(&mut fleet, 150.0, &[PERSHING, COACH, COACH, COACH]);
    assert!(
        !is_valid(&fleet, pulling, MIDDLE + 60.0) && is_valid(&fleet, pulling, MIDDLE - 5.0),
        "one that pulls them stops at the end of the wire"
    );

    fleet.remove(pulling);
    let towed = place(&mut fleet, MIDDLE + 100.0, &[DIESEL, PERSHING]);
    assert!(has_power(&fleet, towed) && is_valid(&fleet, towed, 100.0), "a diesel tows an electric one anywhere");
    assert_eq!(fleet.train(towed).needed_supply(), None);
    let dead = place(&mut fleet, MIDDLE + 200.0, &[PERSHING]);
    let problem = plan(&fleet, dead, 100.0).problem;
    assert_eq!(
        problem.as_deref(),
        Some("Vlak tu nemá proud, potřebuje trolej 3 kV"),
        "one without a wire does not move"
    );
}

#[test]
fn refitting() {
    let mut fleet = halves(Dc3kV, Dc3kV);
    let train = place(&mut fleet, 40.0, &[PERSHING]);
    assert!(send(&mut fleet, train, 550.0));
    pass_time(&mut fleet, 5.0);
    let ahead = [at(fleet.network(), MIDDLE + 100.0, 0.0).segment_id];
    let is_cancelled = |fleet: &Fleet| fleet.train(train).trip().map(|t| t.is_cancelled);
    fleet.edit(|n| n.set_equipment(&ahead, TrackEquipment::wired(Dc3kV).with_etcs()));
    assert_eq!(is_cancelled(&fleet), Some(false), "other changes to the track do not matter");
    fleet.edit(|n| n.set_equipment(&ahead, TrackEquipment::wired(Ac25kV)));
    assert_eq!(is_cancelled(&fleet), Some(true), "a train brakes when its wire ahead is changed");
    assert!(arrive(&mut fleet, train, 60.0));
    assert_eq!(fleet.train(train).notice(), Some("Cesta dál není pod trolejí 3 kV"), "and says why");
    fleet.edit(|n| n.set_equipment(&ahead, TrackEquipment::wired(Dc3kV)));
    assert!(send(&mut fleet, train, 550.0), "it goes on once that is put right");
}

#[test]
fn coasting() {
    for vehicle in [BOTH, &VECTRON, DIESEL] {
        let needs_wire = vehicle != DIESEL;
        let mut fleet = neutral();
        let train = place(&mut fleet, 60.0, &[vehicle, COACH, COACH]);
        assert!(send(&mut fleet, train, 1100.0), "{} may go through a neutral section", vehicle.class);
        let (mut was_fed, mut was_dead) = (false, false);
        follow(&mut fleet, train, 120.0, |fleet| {
            let front = nose(fleet, train).x;
            let rear = front - vehicle.length;
            let is_fed = has_power(fleet, train);
            let is_under = front > 500.1 && rear < 599.9;
            let is_out = front < 499.9 || rear > 600.1;
            assert!(
                !needs_wire || !(is_under && is_fed) && !(is_out && !is_fed),
                "power of {} at {front}",
                vehicle.class
            );
            was_fed |= is_fed;
            was_dead |= !is_fed;
        });
        assert_eq!((fleet.train(train).notice(), was_fed, was_dead), (ARRIVED, true, needs_wire), "{}", vehicle.class);
    }
}

#[test]
fn stopping_at_neutral_sections() {
    let mut fleet = neutral();
    let both = place(&mut fleet, 300.0, &[BOTH]);
    let is_valid = |fleet: &Fleet, x: f32| plan(fleet, both, x).is_valid();
    let problem = plan(&fleet, both, 550.0).problem;
    assert_eq!(problem.as_deref(), Some("Vlak by zastavil v neutrálním úseku bez proudu"), "no train is sent into it");
    assert!(
        is_valid(&fleet, 499.0) && !is_valid(&fleet, 610.0) && is_valid(&fleet, 620.0),
        "but right before it and beyond it"
    );
    let pershing = place(&mut fleet, 200.0, &[PERSHING]);
    let refused = plan(&fleet, pershing, 700.0);
    assert!(!refused.is_valid() && refused.lacks_power, "one for 3 kV must not go to the other side");

    // Cancelling a trip must not leave it inside.
    fleet.remove(pershing);
    assert!(send(&mut fleet, both, 1100.0));
    wait(&mut fleet, 60.0, |fleet| nose(fleet, both).x > 480.0);
    fleet.stop(both);
    assert!(
        arrive(&mut fleet, both, 90.0) && has_power(&fleet, both) && nose(&fleet, both).x > 600.0,
        "a cancelled trip ends beyond it"
    );

    // Two locomotives far apart keep each other going.
    let mut fleet = neutral();
    let pair = place(&mut fleet, 100.0, &[BOTH, COACH, COACH, COACH, COACH, COACH, BOTH]);
    assert!(plan(&fleet, pair, 560.0).is_valid(), "one end may stop there if the locomotive at the other has power");

    let mut fleet = neutral();
    let inside = place(&mut fleet, 550.0, &[BOTH]);
    let refused = plan(&fleet, inside, 700.0);
    assert!(
        !has_power(&fleet, inside) && !refused.is_valid() && refused.lacks_power,
        "one put inside it cannot set off"
    );
}

/// The signal beyond is so close that a train standing at it would not have got out.
#[test]
fn waiting() {
    let mut fleet = neutral();
    for x in [610.0, 900.0] {
        fleet.edit(|n| n.place_signal(&n.anchor_at(vec2(x, 0.0), 0.5), EAST, SignalType::Block, 0, false));
    }
    let ahead = place(&mut fleet, 700.0, &[BOTH]);
    let train = place(&mut fleet, 200.0, &[BOTH, COACH]);
    assert!(send(&mut fleet, train, 850.0), "a trip after another train");
    assert!(!wait(&mut fleet, 60.0, |fleet| nose(fleet, train).x > 500.0) && fleet.train(train).speed() == 0.0);
    let front = nose(&fleet, train).x;
    assert!((front - (500.0 - RUN_UP)).abs() < 1.0, "it waits where it has room to gain speed again, at {front}");
    assert_eq!(problem(&fleet, train), Some("Čeká před neutrálním úsekem, až za ním bude volno"), "and says why");
    assert!(send(&mut fleet, ahead, 1200.0));
    assert!(
        arrive(&mut fleet, train, 200.0) && fleet.train(train).notice() == ARRIVED,
        "it goes on once there is room"
    );
}
