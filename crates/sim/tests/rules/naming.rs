//! What signals and tracks are called.

use crate::station::*;
use sim::math::vec2;
use sim::saves::SavedGame;
use sim::signals::{NamedPlace, SignalType, TrackSignal};
use sim::trains::Fleet;

fn name(fleet: &Fleet, signal: TrackSignal) -> &str {
    fleet.control().names().signal(signal.id).unwrap_or("nothing")
}

/// Of the track nearest to a place.
fn track(s: &Station, x: f32, z: f32) -> Option<&str> {
    s.control().names().track(s.network().find(vec2(x, z), 40.0).expect("there is track").segment_id)
}

#[test]
fn a_station() {
    let mut s = Station::new();
    // The loop is to the right on the way east.
    assert_eq!((track(&s, 0.0, 0.0), track(&s, 0.0, 40.0)), (Some("1"), Some("2")));
    assert_eq!(
        (track(&s, -500.0, 0.0), track(&s, 850.0, 0.0)),
        (None, None),
        "neither before switches nor on the line"
    );
    let names = [s.entry, s.exit_main, s.exit_loop].map(|signal| name(&s, signal).to_owned());
    assert_eq!(names, ["L", "L1", "L2"]);
    let back = s.signal(-250.0, 0.0, WEST, SignalType::Route);
    let west = s.signal(-450.0, 0.0, WEST, SignalType::Exit);
    assert_eq!(
        (name(&s, back), name(&s, west)),
        ("Sc1", "S2-1"),
        "the last one is for both tracks, from left to right"
    );
    let shunting =
        [(-420.0, WEST), (430.0, EAST), (-550.0, EAST)].map(|(x, to)| s.signal(x, 0.0, to, SignalType::Shunting));
    assert_eq!(shunting.map(|signal| name(&s, signal).to_owned()), ["Se2", "Se3", "Se1"], "from the west");
    let distant = s.signal(-900.0, 0.0, EAST, SignalType::Distant);
    let repeaters = [-900.0 + 100.0, -700.0].map(|x| s.signal(x, 0.0, EAST, SignalType::Repeater));
    assert_eq!(name(&s, distant), "PřL");
    assert_eq!(repeaters.map(|signal| name(&s, signal).to_owned()), ["IIOPřL", "IOPřL"]);
    s.change(repeaters[1], SignalType::SpeedBoard, 80);
    assert_eq!(name(&s, repeaters[0]), "OPřL");
    assert_eq!(name(&s, repeaters[1]), "nothing");
}

#[test]
fn a_line() {
    let mut s = Station::new();
    // It begins at -1000.
    assert_eq!([s.block1, s.block2].map(|signal| name(&s, signal).to_owned()), ["17", "21"], "odd to the east");
    let back = s.signal(850.0, 0.0, WEST, SignalType::Block);
    assert_eq!(name(&s, back), "18", "even to the west");
    assert_eq!(name(&s, s.far_entry), "L");
}

#[test]
fn two_tracks_side_by_side() {
    let mut s = Station::new();
    s.lay(-1000.0, -20.0, 1500.0, -20.0);
    s.lay(-590.0, 0.0, -410.0, -20.0);
    let second = s.signal(-600.0, -20.0, EAST, SignalType::Entry);
    assert_eq!((name(&s, s.entry), name(&s, second)), ("2L", "1L"), "from the left");
}

#[test]
fn tracks_to_both_sides() {
    let mut s = Station::new();
    s.lay(-210.0, -20.0, 300.0, -20.0);
    s.lay(-390.0, 0.0, -210.0, -20.0);
    assert_eq!([-20.0, 0.0, 40.0].map(|z| track(&s, 100.0, z)), [Some("3"), Some("1"), Some("2")]);
}

#[test]
fn a_divided_track() {
    let mut s = Station::new();
    let first = s.signal(0.0, 0.0, EAST, SignalType::Exit);
    assert_eq!((name(&s, first), name(&s, s.exit_main)), ("L1a", "L1b"));
}

#[test]
fn given_names_stay() {
    let mut s = Station::new();
    let (entry, exit) = (s.entry, s.exit_main);
    s.edit(|n| n.name_signal(entry.id, " KL "));
    assert_eq!(name(&s, entry), "KL");
    let distant = s.signal(-900.0, 0.0, EAST, SignalType::Distant);
    assert_eq!(name(&s, distant), "PřKL", "others go by it");

    let text = SavedGame::of(1, None, &s).write();
    let mut copy = Fleet::default();
    SavedGame::read(&text).expect("it is whole").play(&mut copy);
    assert_eq!((name(&copy, entry), name(&copy, exit)), ("KL", "L1"), "also in saved games");

    let shunting = [100.0, 150.0].map(|x| s.signal(x, 0.0, WEST, SignalType::Shunting));
    s.edit(|n| n.name_signal(shunting[1].id, "Se1"));
    assert_eq!(name(&s, shunting[0]), "Se2", "no number is given twice");

    s.edit(|n| n.name_signal(entry.id, ""));
    assert_eq!(name(&s, entry), "L", "an empty one gives the usual back");
    s.edit(|n| n.undo());
    assert_eq!(name(&s, entry), "KL");
}

#[test]
fn given_track_names() {
    let mut s = Station::new();
    s.edit(|n| {
        let mut saved = n.save();
        saved.track_names = vec![NamedPlace { name: "7".into(), place: vec2(10.0, 0.0) }];
        n.load(saved);
    });
    assert_eq!(track(&s, -100.0, 0.0), Some("7"));
    assert_eq!(name(&s, s.exit_main), "L7");
    s.signal(100.0, 0.0, EAST, SignalType::EtcsLocation);
    assert_eq!((track(&s, -100.0, 0.0), track(&s, 200.0, 0.0)), (Some("7"), Some("7")), "when track is split too");
}
