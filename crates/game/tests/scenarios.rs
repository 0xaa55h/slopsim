//! Plays the scenarios that come with the game until every train is where it was sent. Those with a timetable never are: they
//! have a test of their own.

use game::scenarios::SCENARIOS;
use std::time::Instant;

const TICK: f32 = 0.1;
const MOST_MINUTES: usize = 20;

#[test]
fn every_train_arrives() {
    let mut ok = true;
    for scenario in &SCENARIOS {
        let clock = Instant::now();
        let (mut railway, _) = scenario.begin();
        let fleet = &mut railway.fleet;
        if !fleet.timetables().is_empty() {
            continue;
        }
        let sent: Vec<i32> = fleet.trains().values().filter(|t| t.trip().is_some()).map(|t| t.id()).collect();
        println!("{}: loaded in {:.0} ms, {} trips", scenario.name, clock.elapsed().as_secs_f32() * 1000.0, sent.len());
        assert!(!sent.is_empty(), "{} has trains under way", scenario.name);
        let (clock, mut slowest, mut minutes) = (Instant::now(), 0.0_f32, 0);
        while minutes < MOST_MINUTES && fleet.trains().values().any(|train| train.trip().is_some()) {
            for _ in 0..600 {
                let tick = Instant::now();
                fleet.advance(TICK);
                slowest = slowest.max(tick.elapsed().as_secs_f32() * 1000.0);
            }
            minutes += 1;
        }
        let each = clock.elapsed().as_secs_f32() * 1000.0 / (minutes * 600) as f32;
        println!("  {minutes} minutes, {each:.3} ms a tick, at most {slowest:.1} ms");
        for train in fleet.trains().values().filter(|t| t.trip().is_some()) {
            println!(
                "  {} waits at {:?}: {:?}",
                train.name(),
                fleet.stances_of(train)[0].middle(),
                train.trip().and_then(|trip| trip.problem.clone())
            );
        }
        for id in sent {
            let train = fleet.train(id);
            let notice = train.notice();
            println!("  {}: {notice:?}, {:?}", train.name(), train.trip().map(|_| "still under way"));
            ok &= notice.is_some_and(|notice| notice == "V cíli" || notice.starts_with("Stojí u nástupiště"));
        }
    }
    assert!(ok, "some trains did not arrive, see above");
}
