//! The time of day.

use crate::station::*;
use sim::saves::SavedGame;
use sim::trains::{Fleet, GameTime, read_minute, show_minute};

#[test]
fn games_begin_at_six() {
    let mut s = Station::new();
    assert_eq!((s.time().to_string().as_str(), s.time().day()), ("6:00", 1));
    s.advance(59.5);
    assert_eq!(s.time().to_string(), "6:00");
    assert!((s.time().until_next_minute() - 0.5).abs() < 0.01);
    s.advance(0.6);
    assert_eq!(s.time().to_string(), "6:01", "it goes on while no train is under way");
}

#[test]
fn midnight_begins_another_day() {
    let mut s = Station::new();
    s.set_time(GameTime::at(24 * 3600 - 1));
    assert_eq!((s.time().to_string().as_str(), s.time().day()), ("23:59", 1));
    s.advance(1.5);
    assert_eq!((s.time().to_string().as_str(), s.time().day()), ("0:00", 2));
}

#[test]
fn it_does_not_matter_in_which_steps_time_passes() {
    let passed = |step: f32, is_driving: bool| {
        let mut s = Station::new();
        if is_driving {
            let train = s.put(-900.0, true, &[&ESO]);
            let there = s.spot(1400.0);
            assert!(s.send(train, &there).is_valid());
        }
        for _ in 0..(3600.0 / step).round() as i32 {
            s.advance(step);
        }
        s.time().seconds() - 6 * 3600
    };
    for step in [1.0 / 64.0, 0.4, 10.0] {
        for is_driving in [false, true] {
            assert!((passed(step, is_driving) - 3600).abs() <= 1, "in steps of {step} s");
        }
    }
}

#[test]
fn times_are_read_as_people_write_them() {
    for (text, minute) in [("6:05", 365), ("6.05", 365), ("605", 365), ("0605", 365), (" 23:59 ", 1439), ("7", 420)] {
        assert_eq!(read_minute(text), Some(minute), "{text}");
    }
    for text in ["", "24:00", "6:60", "six", "6:5:1", "-1:00", "+6:00:"] {
        assert_eq!(read_minute(text), None, "{text}");
    }
    assert_eq!((show_minute(365).as_str(), show_minute(1445).as_str()), ("6:05", "0:05"));
}

#[test]
fn saved_games_remember_the_time() {
    let mut s = Station::new();
    let text = SavedGame::of(None, &s).write();
    assert!(!text.contains("\"Time\""), "older games had none and begin at six");
    s.advance(4000.25);
    let mut other = Fleet::default();
    SavedGame::read(&SavedGame::of(None, &s).write()).expect("it is whole").play(&mut other);
    assert_eq!(other.time(), s.time());
    SavedGame::read(&text).expect("it is whole").play(&mut other);
    assert_eq!(other.time().to_string(), "6:00", "another game has its own");
}
