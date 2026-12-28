//! Compares the simulation with what it computed before for the station of Jihlava, see tests/golden/README.md.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sim::map::{Clearing, GRASS_SQUARE, Map, Plant, PlantKind, Vegetation, WOOD_SQUARE};
use sim::math::{Vec2, right_of, vec2};
use sim::saves::SavedGame;
use sim::signals::SignalType;
use sim::tracks::overhead::{self, OverheadPlans};
use sim::tracks::{
    Catenary, TrackAnchor, TrackCurve, TrackEquipment, TrackNetwork, TrackPosition, TrackTravel, path_finder,
};
use sim::trains::{BPEE, BREJLOVEC_CESKE_DRAHY, Destination, Fleet, Train, TripKind};
use std::collections::{BTreeMap, BTreeSet};

const SEED: i32 = 1;
const TICK: f32 = 0.1;
const TICKS_PER_ROW: usize = 10;
const SAVED_ROW: usize = 60;
/// Metres closer to main signals that trains stopped in the C# version, which planned the trips.
const CLOSER: f32 = 5.0;
/// Metres along a track. Places on very gentle curves come from angles at a centre that is up to hundreds of kilometres
/// away. The last digit of those is worth centimetres, and sines and arctangents differ there between systems.
const NEAR_ALONG: f32 = 0.03;

fn file(name: &str) -> String {
    format!("{}/../../tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"))
}

fn text(name: &str) -> String {
    let file = file(name);
    std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{file}: {e}"))
}

fn golden<T: DeserializeOwned>(name: &str) -> T {
    serde_json::from_str(&text(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn load(name: &str) -> Fleet {
    let mut fleet = Fleet::default();
    SavedGame::read(&text(name)).expect("the saved game is whole").play(&mut fleet);
    fleet
}

#[track_caller]
fn assert_near(actual: f32, expected: f32, within: f32, what: &str) {
    assert!((actual - expected).abs() <= within, "{what}: {actual} instead of {expected}");
}

type Travel = (i32, bool);

fn listed(way: &[TrackTravel]) -> Vec<Travel> {
    way.iter().map(|t| (t.segment_id, t.forward)).collect()
}

#[test]
fn saved_games_come_out_as_they_went_in() {
    for name in ["jihlava_start", "jihlava_running"] {
        let whole = SavedGame::read(&text(name)).expect("the saved game is whole");
        let mut again = SavedGame::of(None, &load(name));
        let mut expected = whole.clone();
        // Sets come out in another order.
        for game in [&mut again, &mut expected] {
            for route in &mut game.control.routes {
                route.used.sort();
            }
            game.control.occupied.sort();
            let felled = game.network.felled.as_mut().expect("it knows of felled trees");
            felled.sort_by(|a, b| (a.x, a.y).partial_cmp(&(b.x, b.y)).expect("they are numbers"));
        }
        assert_eq!(again.network, expected.network, "{name}");
        assert_eq!(again.control, expected.control, "{name}");
        assert_eq!(again.fleet, expected.fleet, "{name}");
        assert_eq!(SavedGame::read(&again.write()).as_ref(), Ok(&again), "{name}");
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Way {
    track: String,
    from: Travel,
    to_node: i32,
    length: Option<f32>,
    travels: Option<Vec<Travel>>,
}

#[test]
fn shortest_ways_are_the_same() {
    let fleet = load("jihlava_start");
    let network = fleet.network();
    for way in golden::<Vec<Way>>("jihlava_paths") {
        let found = path_finder::search(
            network,
            [TrackTravel::new(way.from.0, way.from.1)],
            |t| network.node_at_end(t).id == way.to_node,
            |_| false,
            |t| network.length_of(t),
        );
        let what = format!("track {} {:?} to {}", way.track, way.from, way.to_node);
        assert_eq!(found.as_ref().map(|f| listed(&f.travels)), way.travels, "{what}");
        if let (Some(found), Some(length)) = (found, way.length) {
            assert_near(found.length, length, 0.01, &what);
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Plan {
    train: i32,
    signal: String,
    node: i32,
    problem: Option<String>,
    lacks_power: bool,
    reverses: bool,
    stop: f32,
    length: f32,
    path: Vec<Travel>,
}

#[test]
fn trips_are_planned_the_same() {
    let fleet = load("jihlava_start");
    for expected in golden::<Vec<Plan>>("jihlava_plans") {
        let plan = fleet.plan_trip(expected.train, &Destination::joint(expected.node));
        let what = format!("train {} to {:?}", expected.train, expected.signal);
        assert_eq!(plan.problem, expected.problem, "{what}");
        assert_eq!((plan.lacks_power, plan.reverses), (expected.lacks_power, expected.reverses), "{what}");
        assert_eq!(listed(&plan.path), expected.path, "{what}");
        let end = plan.path.last().and_then(|last| fleet.network().signal_at_end(*last));
        let is_main = end.is_some_and(|signal| signal.is_main());
        let closer = expected.stop - plan.stop;
        assert!(closer.abs() < 0.01 || is_main && closer > 0.0 && closer < CLOSER + 0.01, "{what}: {closer} m closer");
        assert_near(plan.length, expected.length - closer, 0.01, &what);
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    segment: i32,
    wire_from: f32,
    wire_to: f32,
    cut_at_start: bool,
    cut_at_end: bool,
    supports: Vec<Support>,
    hangs: Vec<Hang>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Support {
    along: f32,
    feet: Vec<f32>,
    beam_from: f32,
    beam_to: f32,
    tension: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hang {
    along: f32,
    holder: f32,
    from_beam: bool,
}

#[test]
fn masts_are_the_same_whether_places_are_remembered_or_not() {
    let mut fleet = load("jihlava_start");
    let mut plans = OverheadPlans::default();
    let mut compare = |fleet: &Fleet, what: &str| {
        assert!(plans.plan(fleet.network()) == overhead::plan(fleet.network()), "{what}");
    };
    compare(&fleet, "at first");
    let ids: Vec<i32> = fleet.network().segments().values().filter(|s| !s.fixed).map(|s| s.id).collect();
    let bare = TrackEquipment { catenary: Catenary::None, ..TrackEquipment::default() };
    for (i, id) in ids.iter().step_by(ids.len() / 12).enumerate() {
        let curve = *fleet.network().curve(*id);
        match i % 3 {
            0 => fleet.edit(|network| network.remove(&[*id])),
            1 => fleet.edit(|network| network.set_equipment(&[*id], bare)),
            _ => {
                let start = curve.point_at(curve.length / 2.0) + right_of(curve.heading) * 7.0;
                let beside = TrackCurve::new(start, curve.heading, 80.0, 0.0);
                let [from, to] = [beside.start, beside.end()].map(TrackAnchor::free);
                fleet.edit(|network| {
                    network.build(from, to, vec![beside], TrackEquipment::default());
                });
            }
        }
        compare(&fleet, &format!("after change {i}"));
        if i % 2 == 0 {
            fleet.edit(TrackNetwork::undo);
            compare(&fleet, &format!("after undoing change {i}"));
        }
    }
    let platform = *fleet.network().platforms().keys().next().expect("there is one");
    fleet.edit(|network| network.remove_platform(platform));
    compare(&fleet, "without a platform");
}

#[test]
fn masts_and_wires_are_the_same() {
    let lines = overhead::plan(load("jihlava_start").network());
    let expected: Vec<Line> = golden("jihlava_overhead");
    assert_eq!(lines.keys().copied().collect::<Vec<_>>(), expected.iter().map(|l| l.segment).collect::<Vec<_>>());
    for (line, expected) in lines.values().zip(&expected) {
        let what = format!("segment {}", expected.segment);
        assert_near(line.wire_from, expected.wire_from, NEAR_ALONG, &what);
        assert_near(line.wire_to, expected.wire_to, NEAR_ALONG, &what);
        assert_eq!((line.is_cut_at_start, line.is_cut_at_end), (expected.cut_at_start, expected.cut_at_end), "{what}");
        assert_eq!(line.supports.len(), expected.supports.len(), "{what}");
        for (support, expected) in line.supports.iter().zip(&expected.supports) {
            assert_near(support.along, expected.along, NEAR_ALONG, &what);
            assert_near(support.beam_from, expected.beam_from, 0.01, &what);
            assert_near(support.beam_to, expected.beam_to, 0.01, &what);
            assert_eq!(support.tension, expected.tension, "{what}");
            assert_eq!(support.feet.len(), expected.feet.len(), "{what}");
            for (foot, expected) in support.feet.iter().zip(&expected.feet) {
                assert_near(*foot, *expected, 0.01, &what);
            }
        }
        assert_eq!(line.hangs.len(), expected.hangs.len(), "{what}");
        for (hang, expected) in line.hangs.iter().zip(&expected.hangs) {
            assert_near(hang.along, expected.along, NEAR_ALONG, &what);
            assert_near(hang.holder, expected.holder, 0.01, &what);
            assert_eq!(hang.is_from_beam, expected.from_beam, "{what}");
        }
    }
}

/// Its kind, place (two numbers), size, turn and tone.
type SquarePlant = (PlantKind, f32, f32, f32, f32, f32);

#[derive(Deserialize)]
struct Square {
    kind: String,
    x: i32,
    y: i32,
    count: usize,
    free: usize,
    plants: Option<Vec<SquarePlant>>,
}

#[test]
fn the_same_plants_grow() {
    let fleet = load("jihlava_start");
    let vegetation = Vegetation { map: Map::of(SEED) };
    for expected in golden::<Vec<Square>>("vegetation") {
        let square = (expected.x, expected.y);
        let what = format!("{} {square:?}", expected.kind);
        let (plants, side) = match expected.kind.as_str() {
            "wood" => (vegetation.trees_in(square), WOOD_SQUARE),
            _ => (vegetation.grass_in(square), GRASS_SQUARE),
        };
        assert_eq!(plants.len(), expected.count, "{what}");
        let clearing = Clearing::in_square(fleet.network(), square, side);
        assert_eq!(plants.iter().filter(|p| clearing.is_free(p)).count(), expected.free, "{what}");
        for (plant, expected) in plants.iter().zip(expected.plants.iter().flatten()) {
            let Plant { kind, place, size, turn, tone } = *plant;
            assert_eq!(kind, expected.0, "{what}");
            assert!(place.distance(vec2(expected.1, expected.2)) < 0.001, "{what}: {place}");
            assert_near(size, expected.3, 0.0001, &what);
            assert_near(turn, expected.4, 0.0001, &what);
            assert_near(tone, expected.5, 0.0001, &what);
        }
    }
}

enum Entry {
    Send(Send),
    Row(Row),
}

#[derive(Clone, Deserialize, Serialize)]
struct Send {
    send: i32,
    node: i32,
    problem: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct Row {
    row: usize,
    routes: usize,
    signals: BTreeMap<i32, String>,
    trains: Vec<Driven>,
}

fn drive() -> impl Iterator<Item = Entry> {
    golden::<Vec<serde_json::Value>>("jihlava_drive").into_iter().map(|entry| {
        if entry.get("send").is_some() {
            Entry::Send(serde_json::from_value(entry).expect("it tells where a train is sent"))
        } else {
            Entry::Row(serde_json::from_value(entry).expect("it tells where all trains are"))
        }
    })
}

#[derive(Deserialize, Serialize)]
struct Driven {
    id: i32,
    on: Travel,
    front: f32,
    speed: f32,
    allowed: i32,
    reversed: bool,
    driven: f32,
    going: bool,
    waits: Option<String>,
    notice: Option<String>,
    middle: [f32; 2],
}

impl Driven {
    fn of(fleet: &Fleet, train: &Train) -> Self {
        let head = train.way().last().expect("it stands somewhere").travel;
        Self {
            id: train.id(),
            on: (head.segment_id, head.forward),
            front: train.front(),
            speed: train.speed(),
            allowed: train.allowed_speed(),
            reversed: train.is_reversed(),
            driven: train.driven(),
            going: train.trip().is_some(),
            waits: train.trip().and_then(|t| t.problem.clone()),
            notice: train.notice().map(str::to_owned),
            middle: fleet.stances_of(train)[0].middle().into(),
        }
    }
}

struct Follower {
    fleet: Fleet,
    shown: BTreeMap<i32, String>,
}

impl Follower {
    fn new(fleet: Fleet) -> Self {
        Self { fleet, shown: BTreeMap::new() }
    }

    /// Returns why it cannot go there. One that is under way is left alone.
    fn send(&mut self, train: i32, node: i32) -> Option<String> {
        let is_going = self.fleet.train(train).trip().is_some();
        if is_going { None } else { self.fleet.send(train, &Destination::joint(node)).problem }
    }

    fn advance_row(&mut self) {
        for _ in 0..TICKS_PER_ROW {
            self.fleet.advance(TICK);
        }
    }

    fn assert_as(&mut self, row: usize, routes: usize, trains: &[Driven]) {
        let fleet = &self.fleet;
        assert_eq!(fleet.control().routes().len(), routes, "routes in row {row}");
        let powered: Vec<_> = fleet.trains().values().filter(|t| t.is_powered()).collect();
        assert_eq!(powered.len(), trains.len(), "row {row}");
        for (train, expected) in powered.into_iter().zip(trains) {
            let what = format!("train {} in row {row}", expected.id);
            assert_eq!(train.id(), expected.id, "{what}");
            let actual = Driven::of(fleet, train);
            assert_eq!(actual.on, expected.on, "{what}");
            assert_near(actual.front, expected.front, 0.02, &what);
            assert_near(actual.speed, expected.speed, 0.005, &what);
            assert_near(actual.driven, expected.driven, 0.05, &what);
            let state = |train: &Driven| (train.allowed, train.reversed, train.going);
            assert_eq!(state(&actual), state(expected), "{what}");
            assert_eq!((&actual.waits, &actual.notice), (&expected.waits, &expected.notice), "{what}");
            assert!(Vec2::from(actual.middle).distance(Vec2::from(expected.middle)) < 0.05, "{what}");
        }
    }

    fn look_at_signals(&mut self) -> BTreeMap<i32, String> {
        let mut changed = BTreeMap::new();
        for signal in self.fleet.network().signals().values() {
            let aspect = self.fleet.control().aspect_of(signal).describe();
            if self.shown.get(&signal.id) != Some(&aspect) {
                self.shown.insert(signal.id, aspect.clone());
                changed.insert(signal.id, aspect);
            }
        }
        changed
    }
}

#[test]
fn trains_drive_the_same() {
    let mut follower = Follower::new(load("jihlava_start"));
    for entry in drive() {
        match entry {
            Entry::Send(Send { send, node, problem }) => {
                assert_eq!(follower.send(send, node), problem, "sending {send}");
            }
            Entry::Row(Row { row, routes, signals, trains }) => {
                if row > 0 {
                    follower.advance_row();
                }
                follower.assert_as(row, routes, &trains);
                assert_eq!(follower.look_at_signals(), signals, "signals in row {row}");
            }
        }
    }
}

/// Writes the drive anew, after a change on purpose: `cargo test --test golden record -- --ignored`.
#[test]
#[ignore = "it replaces what other tests compare with"]
fn record_the_drive() {
    let mut follower = Follower::new(load("jihlava_start"));
    let mut lines = Vec::new();
    for entry in drive() {
        let line = match entry {
            Entry::Send(mut send) => {
                send.problem = follower.send(send.send, send.node);
                serde_json::to_string(&send)
            }
            Entry::Row(Row { row, .. }) => {
                if row > 0 {
                    follower.advance_row();
                }
                if row == SAVED_ROW {
                    let game = SavedGame::of(None, &follower.fleet).write();
                    std::fs::write(file("jihlava_running"), game).expect("it can be written");
                }
                let powered = follower.fleet.trains().values().filter(|t| t.is_powered());
                let trains = powered.map(|train| Driven::of(&follower.fleet, train)).collect();
                let routes = follower.fleet.control().routes().len();
                serde_json::to_string(&Row { row, routes, signals: follower.look_at_signals(), trains })
            }
        };
        lines.push(line.expect("it can be written as JSON"));
    }
    std::fs::write(file("jihlava_drive"), format!("[\n{}\n]\n", lines.join(",\n"))).expect("it can be written");
}

#[test]
fn a_loaded_game_goes_on_the_same() {
    let mut follower = Follower::new(load("jihlava_running"));
    let mut shown = BTreeMap::new();
    for entry in drive() {
        let Entry::Row(Row { row, routes, signals, trains }) = entry else {
            continue;
        };
        shown.extend(signals);
        if row < SAVED_ROW {
            continue;
        }
        if row > SAVED_ROW {
            follower.advance_row();
        }
        follower.assert_as(row, routes, &trains);
        follower.look_at_signals();
        let known: BTreeSet<_> = follower.shown.keys().collect();
        assert_eq!(known, shown.keys().collect(), "row {row}");
        assert_eq!(follower.shown, shown, "signals in row {row}");
    }
}

/// A locomotive sent for a wagon gets there from everywhere, past all kinds of signals.
#[test]
fn wagons_are_fetched_all_over_a_station() {
    let base = load("jihlava_start");
    let tracks: Vec<i32> = base.network().segments().values().filter(|s| s.curve.length > 60.0).map(|s| s.id).collect();
    let (mut fetched, mut shunted) = (0, 0);
    for case in 0..150 {
        let mut fleet = load("jihlava_start");
        for id in fleet.trains().keys().copied().collect::<Vec<_>>() {
            fleet.remove(id);
        }
        let middle_of = |fleet: &Fleet, i: usize| {
            let segment = &fleet.network().segments()[&tracks[i % tracks.len()]];
            TrackPosition { segment_id: segment.id, distance: segment.curve.length / 2.0 }
        };
        let (from, to) = (middle_of(&fleet, case * 7), middle_of(&fleet, case * 31 + 5));
        let engine = fleet.place(from, case % 2 == 0, &[&BREJLOVEC_CESKE_DRAHY]);
        let (Ok(engine), Ok(wagon)) = (engine, fleet.place(to, true, &[&BPEE])) else { continue };
        let plan = fleet.plan_coupling(engine, wagon);
        if !plan.is_valid() {
            // It would have to change direction on the way.
            continue;
        }
        fleet.send(engine, &plan.destination);
        let mut is_shunting = false;
        for _ in 0..12000 {
            fleet.advance(0.1);
            if fleet.trains().len() == 1 {
                break;
            }
            is_shunting |= fleet.train(engine).trip().is_some_and(|trip| trip.is_shunting);
        }
        let problem = fleet.trains()[&engine].trip().and_then(|trip| trip.problem.as_deref());
        assert_eq!(fleet.trains().len(), 1, "from {from:?} to {to:?}: {problem:?}");
        assert!(fleet.control().routes().is_empty(), "no route is left");
        fetched += 1;
        shunted += is_shunting as i32;
    }
    assert!(fetched > 20 && shunted > 10, "{fetched} fetched, {shunted} of them by shunting");
}

#[test]
fn every_shunting_signal_can_be_shunted_to() {
    let mut fleet = load("jihlava_start");
    for id in fleet.trains().keys().copied().collect::<Vec<_>>() {
        fleet.remove(id);
    }
    let network = fleet.network();
    let is_shunting = |t: &TrackTravel| network.signal_at_end(*t).is_some_and(|s| s.kind == SignalType::Shunting);
    let ways = network.segments().keys().flat_map(|id| [true, false].map(|forward| TrackTravel::new(*id, forward)));
    let before: Vec<TrackTravel> = ways.filter(is_shunting).collect();
    let mut arrived = 0;
    for last in before {
        // Back from the signal to where an engine has room.
        let mut from = last;
        for _ in 0..12 {
            let back = fleet.network().continuations(from.reversed());
            from = back.first().map_or(from, |t| t.reversed());
        }
        let place = TrackPosition { segment_id: from.segment_id, distance: fleet.network().length_of(from) / 2.0 };
        let Ok(engine) = fleet.place(place, from.forward, &[&BREJLOVEC_CESKE_DRAHY]) else { continue };
        let node = fleet.network().node_at_end(last).id;
        let plan = fleet.send(engine, &Destination::joint(node));
        if plan.is_valid() && plan.kind == TripKind::Shunting {
            for _ in 0..6000 {
                fleet.advance(0.1);
            }
            assert!(fleet.train(engine).trip().is_none(), "{:?}", fleet.train(engine).trip());
            arrived += 1;
        }
        fleet.remove(engine);
    }
    assert!(arrived > 12, "{arrived} arrived");
}
