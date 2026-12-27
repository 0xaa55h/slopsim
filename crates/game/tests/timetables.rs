//! A day of the timetables that come with scenarios.

use game::scenarios::SCENARIOS;
use sim::math::{Vec2, max_by_key};
use sim::saves::SavedGame;
use sim::trains::{Fleet, Train, show_minute};
use std::collections::{BTreeMap, BTreeSet};

const TICK: f32 = 0.1;
/// Minutes.
const MOST_DELAY: i64 = 5;

const JIHLAVA: &str = "Jihlava – obě nádraží";

fn begin(name: &str) -> Fleet {
    let scenario = SCENARIOS.iter().find(|scenario| scenario.name == name).expect("it is there");
    scenario.begin().0.fleet
}

#[test]
fn trains_of_jihlava_keep_to_it_for_a_day() {
    play(JIHLAVA, 24);
}

#[test]
fn trains_of_brno_keep_to_it_through_the_morning() {
    play("Brno", 6);
}

fn play(name: &str, hours: i64) {
    let mut fleet = begin(name);
    let parked = fleet.trains().values().filter(|train| train.run().is_none()).count();
    // The last turns that were seen, and the worst delay.
    let mut turns: BTreeMap<i32, BTreeSet<i64>> = BTreeMap::new();
    let mut worst: BTreeMap<i32, i64> = BTreeMap::new();
    for _ in 0..hours * 60 {
        for _ in 0..600 {
            fleet.advance(TICK);
        }
        for train in fleet.trains().values() {
            let Some(run) = train.run() else { continue };
            turns.entry(run.timetable).or_default().insert(run.turn);
            let delay = fleet.delay_of(train).expect("it has a timetable");
            let most = worst.entry(run.timetable).or_default();
            *most = delay.max(*most);
            assert!(
                delay <= MOST_DELAY * 60,
                "{} at {} is {delay} s late: {:?}, {:?}",
                fleet.name_of(train),
                show_minute(fleet.time().minute()),
                train.trip().and_then(|trip| trip.problem.as_ref()),
                run
            );
        }
    }
    for timetable in fleet.timetables().values() {
        let seen = turns.get(&timetable.id).map_or(0, BTreeSet::len) as i64;
        println!("{}: {seen} trains, at most {} s late", fleet.name_of_timetable(timetable), worst[&timetable.id]);
        assert!(seen >= hours * 60 / timetable.period(), "all of its trains came");
    }
    let left = fleet.trains().values().filter(|train| train.run().is_none()).count();
    assert!(left <= parked + 1, "{left} trains stand there without a timetable, and there were {parked}");
}

/// A local train turns round on the open line while a goods train comes towards it: both have to get past each other in the
/// station of the town, where one of them waits on the track the other one was to take.
const AWKWARD: &str = "
stock Os = 8142_cd
stock Nákladní = 193_db eas_cdc eas_cdc eas_cdc eas_cdc eas_cdc eas_cdc
train Os 1
Jihlava 7:02
Jihlava-Staré Hory 7:05
Jihlava město 7:08
train Os 2
Jihlava město 7:14
Jihlava 7:20
train Nákladní 3
Jihlava 7:03 5
Horní Cerekev
";

/// The scenario with only these trains in it.
fn only(timetables: &str) -> Fleet {
    let mut fleet = begin(JIHLAVA);
    let is_running = |train: &&Train| train.run().is_some() || train.is_spare();
    let running: Vec<i32> = fleet.trains().values().filter(is_running).map(Train::id).collect();
    running.into_iter().for_each(|id| fleet.remove(id));
    fleet.timetables().keys().copied().collect::<Vec<_>>().into_iter().for_each(|id| fleet.remove_timetable(id));
    let notes = fleet.read_timetables(timetables).expect("it can be read");
    assert!(notes.is_empty(), "{notes:?}");
    fleet
}

fn pass(fleet: &mut Fleet, minutes: i64) {
    for _ in 0..minutes * 600 {
        fleet.advance(TICK);
    }
}

#[test]
fn trains_in_the_way_of_each_other_get_past() {
    let mut fleet = only(AWKWARD);
    let trains = fleet.trains().len();
    pass(&mut fleet, 100);
    assert_eq!(fleet.trains().len(), trains - 1, "the goods train has left the map");
    let local = fleet.timetables().values().find(|timetable| timetable.number == 1).expect("it is there");
    let on_way = |train: &&Train| train.run().is_some_and(|run| run.timetable == local.id && run.turn == 0);
    assert!(!fleet.trains().values().any(|train| on_way(&train)), "the local train has arrived");
}

/// The express that comes from Brno with a diesel locomotive and goes on with an electric one, by way of the station of the
/// town, and one the other way. Both turn round in the main station.
const EXPRESSES: &str = "
stock R 1 = 754_cd bpee_cd bpee_cd bpee_cd
stock R 2 = 362_cd bpee_cd bpee_cd bpee_cd
train R 1
Třebíč
Jihlava 7:15 7:25 2
engine 362_cd
Jihlava město 7:29 7:30
Horní Cerekev
train R 2
Horní Cerekev
Jihlava město 8:11 8:14
Jihlava 8:18 8:28 2
engine 754_cd
Třebíč
";

fn icons(train: &Train) -> Vec<&'static str> {
    train.vehicles().map(|vehicle| vehicle.icon).collect()
}

fn train_of(fleet: &Fleet, number: i32) -> Option<&Train> {
    let own = fleet.timetables().values().find(|timetable| timetable.number == number).expect("it is there").id;
    fleet.trains().values().find(|train| train.run().is_some_and(|run| run.timetable == own))
}

/// Lets time pass until something is so, for so many minutes at most.
fn wait(fleet: &mut Fleet, minutes: i64, what: &str, is_so: impl Fn(&Fleet) -> bool) {
    for _ in 0..minutes * 60 {
        if is_so(fleet) {
            return;
        }
        for _ in 0..10 {
            fleet.advance(TICK);
        }
    }
    panic!("{what} did not come about until {}", fleet.time());
}

#[test]
fn expresses_change_their_locomotives() {
    let mut fleet = only(EXPRESSES);
    let engines = |fleet: &Fleet| fleet.trains().values().filter(|train| train.is_spare()).count();
    assert_eq!(engines(&fleet), 1, "the electric one waits, and the first train brings the diesel one");
    for (number, brought, taken) in [(1, "754_cd", "362_cd"), (2, "362_cd", "754_cd")] {
        let leads = |fleet: &Fleet, engine: &str| {
            train_of(fleet, number).is_some_and(|train| icons(train).contains(&engine) && train.cars().len() == 4)
        };
        wait(&mut fleet, 100, "the train", |fleet| leads(fleet, brought));
        let id = train_of(&fleet, number).unwrap().id();
        wait(&mut fleet, 20, "uncoupling", |fleet| train_of(fleet, number).unwrap().cars().len() == 3);
        let coaches = train_of(&fleet, number).unwrap();
        assert_eq!((coaches.id(), icons(coaches)), (id, vec!["bpee_cd"; 3]), "the coaches stay the train");
        assert_eq!(engines(&fleet), 2);

        // It goes on in a game that has been saved just then.
        let game = SavedGame::of(None, &fleet).write();
        SavedGame::read(&game).expect("it is whole").play(&mut fleet);
        wait(&mut fleet, 10, "coupling", |fleet| leads(fleet, taken));
        let train = train_of(&fleet, number).unwrap();
        assert_eq!((train.id(), icons(train).contains(&brought)), (id, false));
        assert_eq!(engines(&fleet), 1);
        wait(&mut fleet, 15, "leaving", |fleet| train_of(fleet, number).unwrap().trip().is_some());
        // Which vehicle is in front is told by where it goes.
        let places = |fleet: &Fleet| -> Vec<Vec2> {
            fleet.stances_of(train_of(fleet, number).unwrap()).iter().map(|stance| stance.middle()).collect()
        };
        pass(&mut fleet, 1);
        let before = places(&fleet);
        fleet.advance(TICK);
        let ahead = places(&fleet)[0] - before[0];
        let first = max_by_key(0..before.len(), |i| before[*i].dot(ahead)).unwrap();
        let train = train_of(&fleet, number).unwrap();
        assert_eq!(icons(train)[first], taken, "it leads");
        assert!(fleet.delay_of(train).unwrap() < 120, "{:?}", fleet.delay_of(train));
    }
    pass(&mut fleet, 20);
    assert!(train_of(&fleet, 1).is_none() && train_of(&fleet, 2).is_none(), "both have left the map");
    let spare = fleet.trains().values().find(|train| train.is_spare()).expect("one is left");
    assert!(spare.trip().is_none());
    let tracks = fleet.control().stations().iter().flat_map(|station| &station.tracks);
    let mut own = tracks.filter(|track| spare.segments().all(|segment| track.segments.contains(&segment)));
    assert!(own.next().is_some_and(|track| track.platforms.is_empty()), "it waits where nobody gets on");
}

/// Three railcars at a platform with two tracks. The first two stay for more than an hour.
const RAILCARS: &str = "
stock Os = 814_cd
train Os 1
Třebíč
Jihlava 7:12 5
then Os 4
train Os 2
Třebíč
Jihlava 7:24 5
then Os 5
train Os 3
Třebíč
Jihlava 7:50 5
then Os 6
train Os 4
Jihlava 9:00 5
Třebíč
train Os 5
Jihlava 9:20 5
Třebíč
train Os 6
Jihlava 8:10 5
Třebíč
";

#[test]
fn trains_that_wait_long_make_room_at_the_platform() {
    let mut fleet = only(RAILCARS);
    wait(&mut fleet, 100, "making room", |fleet| fleet.trains().values().any(|train| train.is_spare()));
    let mut worst = 0;
    for _ in 0..150 {
        pass(&mut fleet, 1);
        worst = worst.max(fleet.trains().values().filter_map(|train| fleet.delay_of(train)).max().unwrap_or(0));
    }
    assert!(worst < 120, "one was {worst} s late");
    let left: Vec<_> = fleet.trains().values().filter_map(|train| Some((fleet.name_of(train), train.run()?))).collect();
    assert!(left.is_empty(), "at {} there are {left:?}", fleet.time());
}
