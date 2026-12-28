//! Tries a timetable, written as `trains/timetable_file.rs` reads it, in a saved game: it takes the place of what runs there,
//! and what is late or stuck is told.
//! cargo run --release --example try_timetable -- game.json timetable.txt [first hour] [hours] [minutes of delay to tell]

use sim::saves::SavedGame;
use sim::trains::{Fleet, GameTime, show_minute};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

const TICK: f32 = 0.1;

/// What became of the trains of one timetable.
#[derive(Default)]
struct Tale {
    turns: BTreeSet<i64>,
    worst: i64,
    /// When it was so late, where, and what it waited for.
    told: String,
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [game, table, numbers @ ..] = &arguments[..] else { panic!("a game and a timetable") };
    let number = |i: usize, usual: i64| numbers.get(i).map_or(usual, |text| text.parse().expect("a number"));
    let (first, hours, least) = (number(0, 3), number(1, 24), number(2, 3));
    let read = |path: &String| std::fs::read_to_string(path).unwrap_or_else(|why| panic!("{path}: {why}"));
    let mut fleet = Fleet::default();
    SavedGame::read(&read(game)).expect("it is a saved game").play(&mut fleet);
    clear(&mut fleet);
    fleet.set_time(GameTime::at(first * 3600));
    let notes = fleet.read_timetables(&read(table)).unwrap_or_else(|why| panic!("{why}"));
    for timetable in fleet.timetables().values() {
        let next = timetable.next.and_then(|next| fleet.timetables().get(&next));
        let next = next.map_or_else(String::new, |next| format!(", then {}", fleet.name_of_timetable(next)));
        let calls = timetable.calls.iter().map(|call| {
            let platform = call.platform.map_or_else(String::new, |number| format!(" [{number}]"));
            let name = fleet.station_named(call.station).unwrap_or("?");
            format!("{name} {}/{}{platform}", show_minute(call.arrival), show_minute(call.departure))
        });
        println!("{}: {}{next}", fleet.name_of_timetable(timetable), calls.collect::<Vec<_>>().join(", "));
    }
    notes.iter().for_each(|note| println!("! {note}"));

    let mut tales: BTreeMap<i32, Tale> = BTreeMap::new();
    let mut ticks: Vec<(f32, i64)> = Vec::new();
    let clock = Instant::now();
    for _ in 0..hours * 60 {
        for _ in 0..600 {
            let tick = Instant::now();
            fleet.advance(TICK);
            ticks.push((tick.elapsed().as_secs_f32() * 1000.0, fleet.time().seconds()));
        }
        for train in fleet.trains().values() {
            let Some(run) = train.run() else { continue };
            let tale = tales.entry(run.timetable).or_default();
            tale.turns.insert(run.turn);
            let delay = fleet.delay_of(train).unwrap_or(0);
            if delay > tale.worst {
                let why = train.trip().and_then(|trip| trip.problem.clone()).or_else(|| run.problem.clone());
                let at = fleet.stances_of(train)[0].middle().round();
                tale.worst = delay;
                tale.told = format!("{} at {at}, {}", fleet.time(), why.unwrap_or_else(|| "on its way".into()));
            }
        }
    }
    println!("{hours} hours in {:.1} s, {} trains are there now", clock.elapsed().as_secs_f32(), fleet.trains().len());
    ticks.sort_by(|a, b| b.0.total_cmp(&a.0));
    let slow = |least: f32| ticks.iter().take_while(|(took, _)| *took > least).count();
    let (slowest, at) = ticks[0];
    let at = show_minute(at / 60);
    println!(
        "slowest tick {slowest:.1} ms at {at}, over 2 ms: {}, over 8 ms: {} of {}",
        slow(2.0),
        slow(8.0),
        ticks.len()
    );
    for timetable in fleet.timetables().values() {
        let name = fleet.name_of_timetable(timetable);
        match tales.get(&timetable.id) {
            None => println!("! {name} never came"),
            Some(tale) if tale.worst >= least * 60 => {
                println!("! {name}: {} trains, up to {} min late: {}", tale.turns.len(), tale.worst / 60, tale.told);
            }
            Some(tale) => println!("  {name}: {} trains, up to {} s late", tale.turns.len(), tale.worst),
        }
    }
}

/// Takes away the timetables, and the trains that run by them.
fn clear(fleet: &mut Fleet) {
    let running: Vec<i32> =
        fleet.trains().values().filter(|t| t.run().is_some() || t.is_spare()).map(|t| t.id()).collect();
    running.into_iter().for_each(|id| fleet.remove(id));
    let timetables: Vec<i32> = fleet.timetables().keys().copied().collect();
    timetables.into_iter().for_each(|id| fleet.remove_timetable(id));
}
