//! Saved games: that they are whole, that they go on as if nothing had happened, and that broken ones do no harm.

use crate::station::{Station, nose};
use sim::map::{Map, Plant, PlantKind};
use sim::math::vec2;
use sim::saves::{LONGEST_NAME, SaveError, SaveFolder, SavedGame, SavedView, clean_name};
use sim::stations::{BuildingKind, PlatformWish, StationStyle, plan_building, plan_crosswalk, plan_platform};
use sim::tracks::{Catenary, TrackEquipment, TrackNetwork};
use sim::trains::{BPEE, Destination, ESO_ORIGINAL, Fleet, TripKind, Vehicle, every_vehicle};
use std::fmt::Write;

const VIEW: SavedView = SavedView { focus: vec2(12.5, -3.0), size: 88.0 };

fn read(text: &str) -> SavedGame {
    SavedGame::read(text).unwrap_or_else(|_| panic!("a good file is read"))
}

fn reload(fleet: &Fleet) -> Fleet {
    let mut other = Fleet::default();
    read(&SavedGame::of(None, fleet).write()).play(&mut other);
    other
}

/// All that must be the same in two games.
fn describe(fleet: &Fleet) -> String {
    let mut text = String::new();
    for train in fleet.trains().values() {
        let cars: Vec<(i32, bool)> = train.cars().iter().map(|c| (c.id, c.is_turned)).collect();
        let problem = train.trip().and_then(|t| t.problem.as_deref());
        let (x, speed) = (nose(fleet, train.id()).x, train.speed());
        let (allowed, notice, driven) = (train.allowed_speed(), train.notice(), train.driven());
        writeln!(text, "{} {cars:?} {x:.2} {speed:.3} {allowed} {notice:?} {problem:?} {driven:.1}", train.name())
            .unwrap();
    }
    let signals = fleet.network().signals().values().map(|s| fleet.control().aspect_of(s).describe());
    write!(text, "{} routes, {}", fleet.control().routes().len(), signals.collect::<Vec<_>>().join(", ")).unwrap();
    text
}

/// Saved every few seconds of a trip, each copy has to finish just like the original.
fn compare(mut s: Station, every: f32) {
    let (mut copies, mut time) = (0, 0.0);
    while time < 300.0 && s.trains().values().any(|t| t.trip().is_some()) {
        let mut copy = reload(&s);
        copies += 1;
        // Not all the way each time, which would take long.
        for _ in 0..150 {
            s.advance(0.1);
            copy.advance(0.1);
            time += 0.1;
        }
        assert_eq!(describe(&copy), describe(&s), "goes on after loading as it would have, at {time} s");
        time += every;
    }
    assert!(copies >= 3, "saved {copies} times");
}

fn wired_station() -> Station {
    let mut s = Station::new();
    s.edit(|n| {
        n.set_equipment(&n.segments().keys().copied().collect::<Vec<i32>>(), TrackEquipment::wired(Catenary::Dc3kV))
    });
    s
}

#[test]
fn a_trip_goes_on() {
    let mut s = wired_station();
    let train = s.put(-900.0, true, &[&ESO_ORIGINAL, &BPEE]);
    let to = Destination::joint(s.exit_main.node_id);
    assert!(s.send(train, &to).is_valid());
    compare(s, 3.0);
}

#[test]
fn further_points_are_remembered() {
    let mut s = wired_station();
    let train = s.put(-200.0, false, &[&ESO_ORIGINAL]);
    let there = s.spot(-440.0);
    assert!(s.send_as(train, &there, TripKind::Shunting).is_valid());
    let beside = Destination::on_track(s.network(), s.on_loop(300.0));
    let next = s.plan_next(train, &beside, Some(TripKind::Shunting));
    assert!(s.send_next(train, &next));
    assert_eq!(reload(&s).train(train).orders(), s.train(train).orders());
    compare(s, 3.0);
}

#[test]
fn fetching_wagons_goes_on() {
    let mut s = wired_station();
    let train = s.put(-900.0, true, &[&ESO_ORIGINAL]);
    let wagons = s.put(200.0, true, &[&BPEE, &BPEE]);
    let to = s.plan_coupling(train, wagons).destination;
    assert!(s.send(train, &to).is_valid());
    compare(s, 2.0);
}

fn everything() -> Station {
    let mut s = Station::new();
    let wish = PlatformWish { style: StationStyle::Old, has_roof: false, width: None };
    let platform = plan_platform(s.network(), vec2(-100.0, 0.0), vec2(0.0, -3.0), vec2(100.0, -3.0), wish).platform;
    let platform = s.edit(|n| n.add_platform(platform.expect("there is room")));
    s.edit(|n| n.add_building(plan_building(n, vec2(0.0, -20.0), BuildingKind::Town, 0).building));
    s.edit(|n| {
        n.add_crosswalk(plan_crosswalk(n, vec2(50.0, -4.0), 0.0, vec2(50.0, 4.0), StationStyle::Modern).crosswalk)
    });
    s.edit(|n| n.rename_station(platform.station_id, "Žďár \"nad\" Sázavou"));
    s.edit(|n| n.remove_mast(vec2(3.0, 4.5)));
    let others = every_vehicle().count() - 20;
    let vehicles: Vec<Vehicle> =
        std::iter::once::<Vehicle>(&ESO_ORIGINAL).chain(every_vehicle().skip(others)).collect();
    s.put(-780.0, true, &vehicles);
    let first = *s.network().segments().keys().next().expect("there is track");
    s.control_mut().mark_occupied(&[first], true);
    let planted = Plant { kind: PlantKind::Oak, place: vec2(3.1, -77.7), size: 8.3, turn: 1.1, tone: 0.3 };
    let felled = Plant { kind: PlantKind::Birch, place: vec2(-300.0, 200.0), size: 8.0, turn: 0.0, tone: 0.0 };
    s.edit(|n| n.change_plants(&[planted], &[felled], false));
    s.edit(|n| n.set_map(Map::of(7)));
    s
}

#[test]
fn everything_is_saved() {
    let s = everything();
    let text = SavedGame::of(Some(VIEW), &s).write();
    let mut copy = reload(&s);
    assert_eq!(SavedGame::of(Some(VIEW), &copy).write(), text, "a game saved again is the same");
    let saved = read(&text);
    assert_eq!((saved.seed, saved.view), (7, Some(VIEW)), "with the map and the view it was saved with");
    assert_eq!(saved.map(), Map::of(7));
    let network = copy.network();
    let names: Vec<&str> = network.stations().values().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Žďár \"nad\" Sázavou"], "stations are in it with their names");
    assert!(network.platforms().values().all(|p| p.style == StationStyle::Old));
    assert_eq!((network.platforms().len(), network.buildings().len(), network.crosswalks().len()), (1, 1, 1));
    assert_eq!(
        (network.planted(), network.felled()),
        (s.network().planted(), s.network().felled()),
        "planted and felled trees too"
    );
    assert_eq!((network.planted().len(), network.felled().len()), (1, 1));
    assert!(!copy.edit(TrackNetwork::undo), "loading cannot be undone");

    let mut old: serde_json::Value = serde_json::from_str(&text).expect("it is JSON");
    for part in ["Planted", "Felled"] {
        assert!(old["Network"].as_object_mut().expect("it is an object").remove(part).is_some());
    }
    let old = read(&old.to_string());
    assert!(
        old.network.planted.is_none() && !old.network.segments.is_empty(),
        "games from before there were any can be read"
    );

    let next =
        copy.edit(|n| n.add_building(plan_building(n, vec2(500.0, 300.0), BuildingKind::Country, 0).building)).id;
    assert!(
        !copy.network().has_segment(next) && !copy.network().nodes().contains_key(&next),
        "new things get new numbers"
    );
    assert!(!s.network().buildings().contains_key(&next));
}

#[test]
fn loading_into_a_running_game() {
    let text = SavedGame::of(Some(VIEW), &everything()).write();
    let mut busy = wired_station();
    let going = busy.put(-900.0, true, &[&ESO_ORIGINAL]);
    let to = Destination::joint(busy.exit_main.node_id);
    assert!(busy.send(going, &to).is_valid());
    for _ in 0..200 {
        busy.advance(0.1);
    }
    read(&text).play(&mut busy);
    assert_eq!(SavedGame::of(Some(VIEW), &busy).write(), text, "nothing is left of the game before");
}

#[test]
fn broken_files() {
    let mut s = wired_station();
    let train = s.put(-900.0, true, &[&ESO_ORIGINAL]);
    let to = Destination::joint(s.exit_main.node_id);
    s.send(train, &to);
    for _ in 0..100 {
        s.advance(0.1);
    }
    let text = SavedGame::of(None, &s).write();
    let refusal = |text: &str| SavedGame::read(text).err().map(|e| e.to_string());
    assert_eq!(refusal(&text), None, "a good file is read");
    let half: String = text.chars().take(text.chars().count() / 2).collect();
    for broken in ["", "{}", "null", "[]", "hello", &half, &text.replace("\"Nodes\"", "\"Knots\"")] {
        assert_eq!(refusal(broken).as_deref(), Some("Soubor je poškozený"), "{broken:.40}");
    }
    let newer = text.replace("\"Version\":1", "\"Version\":99");
    assert!(matches!(SavedGame::read(&newer), Err(SaveError::TooNew)), "so is one from a later version");
    assert_eq!(refusal(&newer).as_deref(), Some("Hru uložila novější verze"));
    let unknown = text.replace(&format!("\"{}\"", ESO_ORIGINAL.icon), "\"363\"");
    assert!(unknown != text && refusal(&unknown).is_some(), "and one with an unknown vehicle");
    let segment = s.train(train).way().last().expect("it stands on track").travel.segment_id;
    let away = text.replace(&format!("\"SegmentId\":{segment},"), "\"SegmentId\":99999,");
    assert!(away != text && refusal(&away).is_some(), "or with a train on track that is not there");
}

#[test]
fn folder() {
    let root = std::env::temp_dir().join(format!("slopsim-test-{}", std::process::id()));
    let folder = SaveFolder::new(root.join("saves"));
    assert!(folder.list().is_empty(), "there are no saved games at first");
    folder.write("Hlavní trať", "a").unwrap();
    folder.write("Hlavní trať", "b").unwrap();
    folder.write("../jinam: *?", "c").unwrap();
    assert_eq!(folder.list().len(), 2);
    assert_eq!(folder.read("Hlavní trať").unwrap(), "b", "a game of the same name is replaced");
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1, "names cannot lead out of the folder");
    assert!(folder.has("jinam"));
    assert_eq!(clean_name(" .. "), "", "they are made fit for a file");
    assert_eq!(clean_name(&"x".repeat(99)).len(), LONGEST_NAME);
    folder.delete("Hlavní trať").unwrap();
    let names: Vec<String> = folder.list().into_iter().map(|f| f.name).collect();
    assert_eq!(names, ["jinam"], "and deleted");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn shunting_goes_on_after_loading() {
    let mut s = wired_station();
    s.signal(-100.0, 0.0, 0.0, sim::signals::SignalType::Route);
    s.signal(50.0, 0.0, 0.0, sim::signals::SignalType::Shunting);
    let train = s.put(-900.0, true, &[&BPEE, &ESO_ORIGINAL]);
    let there = Destination::joint(s.exit_main.node_id);
    assert!(s.send_as(train, &there, TripKind::Shunting).is_valid());
    compare(s, 3.0);
}

#[test]
fn maps_of_any_size() {
    let mut s = Station::new();
    let usual = SavedGame::of(None, &s).write();
    assert!(!usual.contains("Tiles") && !usual.contains("HasTunnels"), "games look as before on the usual map");
    let wide = Map { seed: 3, tiles: 1536, has_tunnels: false };
    s.edit(|n| n.set_map(wide));
    let mut game = read(&SavedGame::of(None, &s).write());
    assert_eq!(game.map(), wide);
    let mut copy = Fleet::default();
    game.clone().play(&mut copy);
    assert_eq!(*copy.network().map(), wide);
    game.tiles = 1_000_000;
    assert_eq!(SavedGame::read(&game.write()), Err(SaveError::Broken), "no computer has room for that");
}
