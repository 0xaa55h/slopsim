//! A day of the timetable that comes with the scenario of Jihlava.

use game::scenarios::SCENARIOS;
use sim::trains::{Fleet, show_minute};
use std::collections::BTreeMap;

const TICK: f32 = 0.1;
/// Minutes.
const MOST_DELAY: i64 = 5;

fn begin() -> Fleet {
    let scenario = SCENARIOS.iter().find(|scenario| scenario.name == "Jihlava – obě nádraží").expect("it is there");
    scenario.begin().0.fleet
}

#[test]
fn all_trains_keep_to_it_for_a_day() {
    let mut fleet = begin();
    let trains: Vec<i32> = fleet.trains().values().filter(|train| train.run().is_some()).map(|t| t.id()).collect();
    assert_eq!(trains.len(), fleet.timetables().len(), "each has its train");
    let first =
        trains.iter().map(|id| (*id, fleet.train(*id).run().expect("it has one").turn)).collect::<BTreeMap<_, _>>();
    let mut worst: BTreeMap<i32, i64> = BTreeMap::new();
    for _ in 0..24 * 60 {
        for _ in 0..600 {
            fleet.advance(TICK);
        }
        for id in &trains {
            let train = fleet.train(*id);
            let delay = fleet.delay_of(train).expect("it has a timetable");
            let most = worst.entry(*id).or_default();
            *most = delay.max(*most);
            assert!(
                delay <= MOST_DELAY * 60,
                "{} at {} is {delay} s late: {:?}, {:?}",
                fleet.name_of(train),
                show_minute(fleet.time().minute()),
                train.trip().and_then(|trip| trip.problem.as_ref()),
                train.run()
            );
        }
    }
    for id in trains {
        let (timetable, run, _) = fleet.run_of(fleet.train(id)).expect("it still has one");
        println!("{}: at most {} s late", fleet.name_of(fleet.train(id)), worst[&id]);
        assert_eq!((run.turn - first[&id]) * timetable.period(), 24 * 60, "it has done all of its turns");
    }
}
