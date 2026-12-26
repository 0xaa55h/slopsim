//! Who goes first: the list of categories, and trains that wait for more important ones.

use crate::station::*;
use sim::map::Map;
use sim::saves::SavedGame;
use sim::signals::SignalType;
use sim::trains::{Categories, Destination, Fleet, KOCOUR, TripKind, Vehicle, VehicleType};

fn names(categories: &Categories) -> Vec<&str> {
    categories.all().iter().map(|category| category.name.as_str()).collect()
}

fn id_of(fleet: &Fleet, name: &str) -> i32 {
    fleet.categories().all().iter().find(|category| category.name == name).expect("it is in the list").id
}

fn call(s: &mut Station, train: i32, name: &str) {
    let id = id_of(s, name);
    s.set_category(train, Some(id));
}

fn on_loop(s: &mut Station, before: f32, east: bool, vehicles: &[Vehicle]) -> i32 {
    let place = s.on_loop(before);
    put(s, place, east, vehicles)
}

fn send(s: &mut Station, train: i32, to: &Destination, kind: TripKind) {
    let plan = s.send_as(train, to, kind);
    assert!(plan.is_valid(), "{:?}", plan.problem);
}

/// Adds 3 km of line in the west.
fn lengthen(s: &mut Station) {
    s.edit(|n| n.set_map(Map { tiles: Map::MOST_TILES, ..Map::default() }));
    s.lay(-4000.0, 0.0, -1000.0, 0.0);
}

/// A locomotive in the loop that is to shunt past the western switch, onto the way of a train.
fn shunter(s: &mut Station) -> i32 {
    let train = on_loop(s, 400.0, false, &[&KOCOUR]);
    let there = s.spot(-440.0);
    send(s, train, &there, TripKind::Shunting);
    train
}

fn to_exit(s: &mut Station, train: i32) {
    let there = Destination::joint(s.exit_main.node_id);
    send(s, train, &there, TripKind::Train);
}

#[test]
fn the_list_can_be_changed() {
    let mut list = Categories::default();
    let first = ["IC", "EC", "SC", "RJ", "rj", "NJ", "EN", "R", "Sp", "Os", "Nákladní", "Samotná lokomotiva", "Posun"];
    assert_eq!(names(&list), first);
    let id = |list: &Categories, name: &str| list.all().iter().find(|c| c.name == name).unwrap().id;

    let os = id(&list, "Os");
    list.shift(os, true);
    assert_eq!(names(&list)[8..10], ["Os", "Sp"]);
    list.shift(os, false);
    assert_eq!(names(&list), first);
    list.shift(id(&list, "IC"), true);
    list.shift(id(&list, "Posun"), false);
    assert_eq!(names(&list), first, "there is nothing beyond the ends");

    let own = list.add("  Služ ").expect("it is a new name");
    assert_eq!(names(&list)[9..11], ["Služ", "Os"], "before those every train may have");
    assert!(list.add("Služ").is_none() && list.add(" ").is_none() && !list.rename(own, "Os"));
    assert!(list.rename(own, "Ex") && names(&list).contains(&"Ex"));
    assert!(list.rename(own, "ex"), "small letters make another name, as with RJ and rj");
    assert!(!list.can_remove(os) && list.can_remove(own));
}

#[test]
fn trains_without_a_category_go_by_what_they_are() {
    let mut s = Station::new();
    let mut of = |x: f32, vehicles: &[Vehicle]| {
        let train = s.put(x, true, vehicles);
        s.categories().get(s.category_of(s.train(train))).unwrap().name.clone()
    };
    assert_eq!(of(-200.0, &[&KOCOUR]), "Samotná lokomotiva");
    assert_eq!(of(0.0, &[&ESO, &WAGON]), "Os");
    assert_eq!(of(200.0, &[&KOCOUR, &sim::trains::OPEN_WAGON]), "Nákladní");
    let train = s.trains().keys().next().copied().unwrap();
    assert_eq!(s.name_of(s.train(train)), "Vlak 1");
    call(&mut s, train, "R");
    assert_eq!(s.name_of(s.train(train)), "R 1");
    let r = id_of(&s, "R");
    assert!(s.remove_category(r));
    assert_eq!(s.name_of(s.train(train)), "Vlak 1", "the category is gone");
}

#[test]
fn a_category_stays_with_the_locomotive() {
    let mut s = Station::new();
    let train = s.put(0.0, true, &[&ESO, &WAGON, &WAGON]);
    call(&mut s, train, "R");
    let category = s.train(train).category();
    let wagons = s.uncouple(train, 1).expect("it can be divided");
    assert_eq!((s.train(train).category(), s.train(wagons).category()), (category, None));
    let away = s.spot(200.0);
    send(&mut s, train, &away, TripKind::Train);
    assert!(arrive(&mut s, train, 200.0));
    let plan = s.plan_coupling(train, wagons);
    assert!(s.send(train, &plan.destination).is_valid());
    assert!(wait(&mut s, 400.0, |fleet| fleet.trains().len() == 1), "{:?}", problem(&s, train));
    assert_eq!(s.train(train).category(), category);
}

#[test]
fn shunting_waits_for_a_train() {
    let mut s = Station::new();
    lengthen(&mut s);
    let shunter = shunter(&mut s);
    // Too far for a route of its own yet.
    let train = s.put(-2500.0, true, &[&ESO, &WAGON]);
    to_exit(&mut s, train);
    let begun = nose(&s, shunter);
    pass_time(&mut s, 5.0);
    assert_eq!(problem(&s, shunter), Some("Přednost má Vlak 2"));
    assert!(follow(&mut s, train, 200.0, |fleet| {
        let is_past = nose(fleet, train).x > -400.0 + fleet.train(train).length();
        assert!(is_past || nose(fleet, shunter).distance(begun) < 0.1, "it stays until the train is past");
        assert!(is_past || problem(fleet, train).is_none(), "the train never waits for it");
    }));
    assert!(arrive(&mut s, shunter, 200.0), "{:?}", problem(&s, shunter));
}

#[test]
fn it_goes_if_there_is_time_enough() {
    let mut s = Station::new();
    lengthen(&mut s);
    let shunter = shunter(&mut s);
    static SLOW: VehicleType = VehicleType { top_speed: 50, ..KOCOUR };
    let train = s.put(-3900.0, true, &[&SLOW, &WAGON]);
    to_exit(&mut s, train);
    pass_time(&mut s, 10.0);
    assert!(s.train(shunter).speed() > 0.0, "{:?}", problem(&s, shunter));
}

#[test]
fn it_gets_out_of_the_way() {
    let mut s = Station::new();
    let shunter = s.put(-440.0, true, &[&KOCOUR]);
    let train = s.put(-950.0, true, &[&ESO, &WAGON]);
    to_exit(&mut s, train);
    let there = Destination::on_track(s.network(), s.on_loop(300.0));
    send(&mut s, shunter, &there, TripKind::Shunting);
    pass_time(&mut s, 5.0);
    assert!(s.train(shunter).speed() > 0.0, "{:?}", problem(&s, shunter));
    assert!(arrive(&mut s, shunter, 200.0) && arrive(&mut s, train, 200.0));
}

/// One in the loop and one before the station, both to the line behind it. Returns the one that left first.
fn race(change: impl FnOnce(&mut Station, i32, i32), vehicles: [&[Vehicle]; 2]) -> bool {
    let mut s = Station::new();
    let first = on_loop(&mut s, 60.0, true, vehicles[0]);
    let second = s.put(-950.0, true, vehicles[1]);
    change(&mut s, first, second);
    let there = Destination::joint(s.block2.node_id);
    for train in [first, second] {
        send(&mut s, train, &there, TripKind::Train);
    }
    let is_on_line = |fleet: &Fleet, train: i32| nose(fleet, train).x > 420.0;
    assert!(wait(&mut s, 400.0, |fleet| is_on_line(fleet, first) || is_on_line(fleet, second)), "one goes");
    let was_first = is_on_line(&s, first);
    let other = if was_first { second } else { first };
    assert!(wait(&mut s, 400.0, |fleet| is_on_line(fleet, other)), "{:?}", problem(&s, other));
    was_first
}

#[test]
fn the_higher_category_goes_first() {
    let same: [&[Vehicle]; 2] = [&[&ESO, &WAGON], &[&ESO, &WAGON]];
    let call_them = |s: &mut Station, first: i32, second: i32| {
        call(s, first, "Os");
        call(s, second, "R");
    };
    assert!(race(|_, _, _| (), same), "among equals the first one goes");
    assert!(!race(call_them, same), "the Os waits for the R");
    let changed = |s: &mut Station, first: i32, second: i32| {
        call_them(s, first, second);
        let os = id_of(s, "Os");
        s.change_categories(|list| {
            list.shift(os, true);
            list.shift(os, true);
        });
    };
    assert!(race(changed, same), "the other way round once the list is changed");
}

/// SŽ D1, article 285 (6).
#[test]
fn among_equals_the_faster_one_goes_first() {
    let vehicles: [&[Vehicle]; 2] = [&[&KOCOUR, &WAGON], &[&ESO, &WAGON]];
    assert!(!race(|_, _, _| (), vehicles));
}

/// The train waits at a signal for what the shunter is to clear, though it is not on its way.
#[test]
fn it_does_not_wait_for_one_that_waits_itself() {
    let mut s = Station::new();
    let shunter = shunter(&mut s);
    let blocked = s.segment_at(-100.0);
    s.occupy(blocked, true);
    let train = s.put(-950.0, true, &[&ESO, &WAGON]);
    to_exit(&mut s, train);
    assert!(wait(&mut s, 120.0, |fleet| { fleet.train(train).speed() == 0.0 && problem(fleet, train).is_some() }));
    assert!(arrive(&mut s, shunter, 120.0), "{:?}", problem(&s, shunter));
}

#[test]
fn saved_games_remember_the_list() {
    let mut s = Station::new();
    let train = s.put(0.0, true, &[&ESO]);
    let text = SavedGame::of(None, &s).write();
    assert!(!text.contains("Categor"), "the usual list is not written");
    call(&mut s, train, "EC");
    let ec = id_of(&s, "EC");
    s.change_categories(|list| list.shift(ec, true));
    let mut other = Fleet::default();
    SavedGame::read(&SavedGame::of(None, &s).write()).expect("it is whole").play(&mut other);
    assert_eq!(other.categories(), s.categories());
    assert_eq!(other.name_of(other.train(train)), "EC 1");
    SavedGame::read(&text).expect("it is whole").play(&mut other);
    assert_eq!(other.categories(), &Categories::default(), "another game has its own");
}

/// Shunters and trains of all kinds that cross each other's way: whoever waits, all get there.
#[test]
fn nobody_waits_for_ever() {
    for seed in 0..40_usize {
        let mut s = Station::new();
        s.signal(480.0, 0.0, WEST, SignalType::Entry);
        let through = s.put(-950.0, true, &[&ESO, &WAGON]);
        let other = on_loop(&mut s, 60.0, true, &[&KOCOUR, &WAGON]);
        let shunter = on_loop(&mut s, 400.0, false, &[&KOCOUR]);
        let list: Vec<i32> = s.categories().all().iter().map(|category| category.id).collect();
        s.set_category(through, Some(list[seed * 5 % 12]));
        s.set_category(other, Some(list[seed * 7 % 12]));
        let line = Destination::joint(s.block2.node_id);
        let west = s.spot(-440.0);
        let next = s.on_loop(380.0);
        let next = Destination::on_track(s.network(), next);
        send(&mut s, shunter, &west, TripKind::Shunting);
        let back = s.plan_next(shunter, &next, Some(TripKind::Shunting));
        assert!(s.send_next(shunter, &back), "{:?}", back.plan.problem);
        pass_time(&mut s, (seed % 8) as f32 * 4.0);
        to_exit(&mut s, through);
        pass_time(&mut s, (seed % 5) as f32 * 6.0);
        send(&mut s, other, &line, TripKind::Train);
        for train in [through, other, shunter] {
            assert!(arrive(&mut s, train, 900.0), "case {seed}, train {train}: {:?}", problem(&s, train));
        }
    }
}
