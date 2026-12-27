//! Timetables of real places, read from a text.

use crate::beyond::{Through, number_of, until};
use sim::trains::{Fleet, GameTime, Timetable};

const STOCK: &str = "stock R = 754_cd bpee_cd bpee_cd\nstock Os = 814_cd\n";

fn read(fleet: &mut Fleet, trains: &str) -> Vec<String> {
    fleet.read_timetables(&format!("{STOCK}{trains}")).expect("it can be read")
}

fn numbered(fleet: &Fleet, number: i32) -> &Timetable {
    fleet.timetables().values().find(|timetable| timetable.number == number).expect("it is there")
}

#[test]
fn a_train_through_the_map_gets_its_times_beyond() {
    let mut fleet = Through::new().fleet;
    let notes = read(&mut fleet, "train R 1 # with a remark\nZápad\nStřed 6:20 6:22\nVýchod\n");
    assert!(notes.is_empty(), "{notes:?}");
    let timetable = numbered(&fleet, 1);
    assert_eq!(timetable.vehicles, ["754_cd", "bpee_cd", "bpee_cd"]);
    let [first, middle, last] = timetable.calls[..] else { panic!("it has three calls") };
    assert_eq!((middle.arrival, middle.departure), (380, 382));
    assert!((373..380).contains(&first.departure), "it sets out at {}", first.departure);
    assert!((383..390).contains(&last.arrival), "it arrives at {}", last.arrival);
    assert!(fleet.trains().is_empty());
    until(&mut fleet, 21);
    assert_eq!(fleet.trains().len(), 1);
    until(&mut fleet, 35);
    assert!(fleet.trains().is_empty(), "it has left the map");
}

#[test]
fn trains_that_end_go_on_as_those_that_begin() {
    let mut fleet = Through::new().fleet;
    let notes = read(
        &mut fleet,
        "train Os 1\nZápad\nStřed 6:20\ntrain R 3\nStřed 6:24\nVýchod\ntrain Os 5\nStřed 6:22\nVýchod\n\
         train Os 7\nStřed 6:40\nZápad\n",
    );
    // Two minutes are not enough to turn round, and the express has other vehicles.
    let next = numbered(&fleet, 1).next;
    assert_eq!(next, Some(numbered(&fleet, 7).id));
    assert_eq!(numbered(&fleet, 7).next, None);
    // The others stand there from the beginning, or tell that they find no room.
    assert_eq!(fleet.trains().len() + notes.len(), 2, "{notes:?}");
    assert!(numbered(&fleet, 7).vehicles.is_empty(), "it does not come out of a tunnel");
}

#[test]
fn trains_can_be_told_what_they_go_on_as() {
    let mut fleet = Through::new().fleet;
    read(
        &mut fleet,
        "train Os 1\nZápad\nStřed 6:20\nthen Os 9\ntrain Os 7\nStřed 6:40\nZápad\ntrain Os 9\nStřed 7:40\nZápad\n",
    );
    assert_eq!(numbered(&fleet, 1).next, Some(numbered(&fleet, 9).id));
}

#[test]
fn a_repeated_train_shuttles() {
    let mut fleet = Through::new().fleet;
    let shuttle = "train Os 1\nevery 60\nStřed 6:10\nVýchod\ntrain Os 2\nevery 60\nVýchod\nStřed 6:50\n";
    let notes = read(&mut fleet, shuttle);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(numbered(&fleet, 2).next, Some(numbered(&fleet, 1).id));
    assert_eq!(fleet.trains().len(), 1, "one waits for the first turn");
    for hour in 0..3 {
        until(&mut fleet, hour * 60 + 30);
        assert!(fleet.trains().is_empty(), "it is beyond the map in hour {hour}");
        until(&mut fleet, hour * 60 + 58);
        assert_eq!(fleet.trains().len(), 1, "it is back in hour {hour}");
    }
}

#[test]
fn a_train_goes_on_after_midnight() {
    let mut fleet = Through::new().fleet;
    fleet.set_time(GameTime::at(23 * 3600));
    read(&mut fleet, "train R 1\nZápad\nStřed 23:58 0:03\nVýchod\n");
    let calls = &numbered(&fleet, 1).calls;
    assert_eq!((calls[1].arrival, calls[1].departure), (24 * 60 - 2, 24 * 60 + 3));
    assert_eq!(number_of(&fleet, "Východ"), calls[2].station);
}

#[test]
fn it_tells_what_is_wrong() {
    let cases = [
        ("train R 1\nNikde\nStřed 6:20\n", "line 4: there is no station Nikde"),
        ("train R 1\nZápad\nStřed 6:77\n", "line 5: this is no time"),
        ("train R 1\nZápad\nStřed\n", "line 5: only stations beyond the map"),
        ("train R 1\nZápad\nVýchod\n", "one of them with a time"),
        ("train R x\n", "line 3: this is no number"),
        ("train Xy 1\nZápad\nStřed 6:20\n", "no stock"),
        ("Střed 6:20\n", "a train has to come first"),
        ("stock Sp = nothing\n", "there is no such vehicle"),
        ("train R 1\nZápad\nStřed 6:20\nengine nothing\nVýchod\n", "there is no such locomotive"),
        ("train R 1\nengine 362_cd\nZápad\n", "a station has to come first"),
        ("train R 1\nZápad\nStřed 6:20\nengine 362_cd\n", "it ends where it is to get another locomotive"),
        ("train R 1\nZápad\nStřed 6:20\nthen R 2\n", "there is no train R 2"),
        ("train R 1\nZápad\nStřed 6:20\ntrain R 1\nZápad\nStřed 7:20\n", "is there twice"),
    ];
    for (trains, problem) in cases {
        let mut fleet = Through::new().fleet;
        let told = fleet.read_timetables(&format!("{STOCK}{trains}")).expect_err(trains);
        assert!(told.contains(problem), "{told} should tell {problem}");
    }
}
