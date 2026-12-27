//! Routes, blocks and what signals show.

use crate::station::{EAST, ESO, Station, WAGON, WEST, arrive, at, lay, nose, put, wait};
use sim::math::vec2;
use sim::signals::{Interlocking, Lamp, SignalAspect, SignalType, TrackSignal};
use sim::stations::{Platform, StationStyle};
use sim::tracks::{TrackCurve, TrackEquipment, TrackNetwork, TrackPosition, TrackTravel, path_finder};
use sim::trains::Destination;

const STOP: &str = "Stůj";
const CLEAR: &str = "Volno";
const CAUTION: &str = "Výstraha";
const REPEATED_CAUTION: &str = "Opakování návěsti Výstraha";

/// D1 articles 79 and 115, and picture A.10.
#[test]
fn short_distances() {
    let mut s = Station::new();
    s.lay(-1000.0, 300.0, 1500.0, 300.0);
    // 900, 800 and 600 m apart, the last one at stop.
    let a = s.signal(-900.0, 300.0, EAST, SignalType::Block);
    let b = s.signal(0.0, 300.0, EAST, SignalType::Block);
    let c = s.signal(800.0, 300.0, EAST, SignalType::Block);
    s.signal(1400.0, 300.0, EAST, SignalType::Entry);
    let board = s.board(-950.0, 300.0, 100);
    let far = s.at(1000.0, 300.0).segment_id;
    let speeds = [true, false].map(|forward| s.control().line_speed_on(TrackTravel::new(far, forward)));
    assert!(speeds.contains(&100), "a board holds far along the line");
    assert_eq!(s.shows(c), REPEATED_CAUTION, "600 m is too short at 100 km/h");
    let aspect = s.control().aspect_of(&c);
    assert_eq!(
        (aspect.upper_yellow, aspect.white, aspect.green),
        (Lamp::On, Lamp::On, Lamp::Off),
        "which white under yellow tells"
    );
    assert_eq!(s.shows(b), CAUTION, "so the signal before warns of the stop as well");
    assert_eq!(s.shows(a), CLEAR, "and the one before that is clear");
    s.change(board, SignalType::SpeedBoard, 60);
    assert_eq!((s.shows(c).as_str(), s.shows(b).as_str()), (CAUTION, CLEAR), "at 60 km/h 600 m is enough");
    s.edit(|n| n.remove_signal(board.id));
    assert!(
        [CAUTION, REPEATED_CAUTION].contains(&s.shows(b).as_str()),
        "without a board the line counts as a fast one"
    );
    assert_eq!(s.shows(c), REPEATED_CAUTION, "which needs a kilometre");
}

#[test]
fn faults() {
    let mut s = Station::new();
    let fault = |s: &Station, signal: TrackSignal| s.control().find_fault(&signal);
    assert_eq!((fault(&s, s.entry), fault(&s, s.block1)), (None, None), "nothing wrong with the station");
    assert!(
        fault(&s, TrackSignal { kind: SignalType::Block, ..s.entry }).is_some(),
        "a block signal must not guard a switch"
    );
    assert_eq!(
        fault(&s, TrackSignal { kind: SignalType::EtcsBlock, ..s.block2 }),
        None,
        "that is only about block signals"
    );
    let distant = s.signal(-900.0, 0.0, EAST, SignalType::Distant);
    assert!(fault(&s, distant).is_some(), "a distant 300 m before its signal should be a repeater");
    let repeater = s.signal(-900.0, 0.0, EAST, SignalType::Repeater);
    assert_eq!(fault(&s, repeater), None, "a repeater may be there");

    let marker = s.signal(-600.0, 0.0, EAST, SignalType::EtcsStop);
    assert_eq!(
        s.control().aspect_of(&marker),
        SignalAspect::SHUNTING_FORBIDDEN,
        "an ETCS marker at stop shows steady blue"
    );
    s.set(marker, s.exit_main);
    assert_eq!(s.control().aspect_of(&marker), SignalAspect::ETCS_PROCEED, "and flashes for a train");
}

#[test]
fn changing() {
    let mut s = Station::new();
    s.set(s.entry, s.exit_main);
    s.change(s.entry, SignalType::Entry, 60);
    assert_eq!(s.control().routes().len(), 1, "changing the speed keeps the route");
    assert_eq!(s.shows(s.now(s.entry)), "Rychlost 40 km/h a opakování návěsti Výstraha", "60 never shines with white");
    s.edit(TrackNetwork::undo);
    assert_eq!(s.now(s.entry).speed, 0, "a change can be undone");
    s.change(s.exit_main, SignalType::Distant, 0);
    assert_eq!(s.now(s.exit_main).kind, SignalType::Distant);
    assert!(s.control().routes().is_empty(), "a route that ends at no signal dissolves");

    let mut s = Station::new();
    s.set(s.entry, s.exit_main);
    let entry = s.entry;
    let turned = s.edit(|n| n.turn_signal(entry.id));
    assert!(turned.ahead != entry.ahead && turned.node_id == entry.node_id);
    assert!(s.control().routes().is_empty(), "turning a signal drops its route");
    s.signal(-600.0, 0.0, EAST, SignalType::Distant);
    assert!(!s.network().can_turn_signal(turned.id), "it cannot turn where another one stands");
}

#[test]
fn placing() {
    let mut s = Station::new();
    let segments = s.network().segments().len();
    let west = s.signal(700.0, 0.0, WEST, SignalType::Block);
    assert_eq!(s.network().segments().len(), segments, "a second signal at a joint does not split the track");
    assert!(west.node_id == s.block1.node_id && west.ahead != s.block1.ahead, "both directions share a joint");
    let again = s.signal(700.0, 0.0, WEST, SignalType::Distant);
    assert_eq!(s.network().signals_at(west.node_id).len(), 2, "placing again replaces the signal");
    let can_place = |x: f32, z: f32| s.network().can_place_signal(&s.network().anchor_at(vec2(x, z), 1.0));
    assert!(!can_place(-400.0, 0.0), "no signal on a switch");
    assert!(s.network().anchor_at(vec2(700.0, 0.0), 1.0).headings.is_empty(), "no switch at a signal");
    assert!(!can_place(0.0, 300.0), "no signal away from track");

    let count = s.network().signals().len();
    s.edit(|n| n.remove_signal(again.id));
    assert_eq!(s.network().signals().len(), count - 1, "signal is removed");
    s.edit(TrackNetwork::undo);
    assert_eq!(s.network().signals().len(), count, "undo restores a signal");
}

#[test]
fn speeds() {
    for (radius, speed) in
        [(190.0, 40), (300.0, 50), (500.0, 60), (600.0, 70), (760.0, 80), (1200.0, 100), (1750.0, 120), (4000.0, 0)]
    {
        assert_eq!(SignalAspect::speed_for_radius(radius), speed, "radius {radius} m");
    }

    // D1 article 113.
    let aspect = SignalAspect::expecting(false, 80).with_speed(40);
    let lamps = (aspect.green, aspect.lower_yellow, aspect.upper_yellow, aspect.red);
    assert_eq!(lamps, (Lamp::Slow, Lamp::On, Lamp::Off, Lamp::Off), "speed 40, expect 80");
    let aspect = SignalAspect::expecting(true, 0).with_speed(60);
    assert_eq!(
        (aspect.upper_yellow, aspect.lower_yellow, aspect.speed),
        (Lamp::On, Lamp::On, 60),
        "speed 60 and caution"
    );
    let aspect = SignalAspect::expecting(false, 120);
    assert_eq!((aspect.green, aspect.expect_120), (Lamp::Fast, true), "expect 120");
    let announced = TrackSignal::LIGHT_SPEEDS.map(|speed| SignalAspect::expecting(false, speed).describe());
    let expected = [40, 40, 40, 60, 60, 80, 80, 100, 100, 120].map(|speed| format!("Očekávejte rychlost {speed} km/h"));
    assert_eq!(announced, expected, "30, 50, 70, 90 and 110 have no light of their own to announce them");
    assert_eq!(SignalAspect::expecting(true, 0).with_speed(30).describe(), "Rychlost 30 km/h a výstraha");
}

/// D1 article 115.
#[test]
fn white_under_another_light_repeats() {
    let caution = SignalAspect::expecting(true, 0).with_speed(40);
    assert!(SignalAspect { white: Lamp::On, ..caution }.is_repeated(), "yellow, white, yellow");
    let others = [caution, SignalAspect::SHUNTING_ALLOWED, SignalAspect::call_on(false), SignalAspect::STOP];
    assert!(others.iter().all(|aspect| !aspect.is_repeated()), "white alone or flashing means something else");
}

/// TNŽ 34 2620, 4.15.7 and 4.15.8.
#[test]
fn white_never_shines_with_a_number() {
    let shown = |own: i32, next: Option<i32>, is_far: bool| {
        let mut s = Station::new();
        if is_far {
            s.board(-950.0, 0.0, 60);
        }
        s.change(s.entry, SignalType::Entry, own);
        s.change(s.exit_main, SignalType::Exit, next.unwrap_or(0));
        s.set(s.entry, s.exit_main);
        if next.is_some() {
            // Far enough from its next signal to warn of nothing itself.
            s.edit(|n| n.remove_signal(s_block(n, 700.0)));
            s.edit(|n| n.remove_signal(s_block(n, 1000.0)));
            assert!(s.set(s.exit_main, s.far_entry).is_valid());
        }
        let entry = s.now(s.entry);
        (s.control().speed_at(&entry), s.shows(entry))
    };
    let of = |speed: i32, name: &str| (speed, name.to_owned());
    let stops = "Rychlost 40 km/h a opakování návěsti Výstraha";
    for own in [40, 50, 80, 120] {
        assert_eq!(shown(own, None, false), of(40, stops), "{own} before a signal at stop");
    }
    assert_eq!(shown(30, None, false), of(30, "Rychlost 30 km/h a opakování návěsti Výstraha"));
    assert_eq!(shown(0, None, false), of(0, REPEATED_CAUTION), "without a number it may");
    assert_eq!(shown(80, None, true), of(80, "Rychlost 80 km/h a výstraha"), "nor is it needed far enough");
    let expect = |given: i32, next: i32| of(given, &format!("Rychlost {given} km/h a očekávejte rychlost {next} km/h"));
    assert_eq!(shown(100, Some(60), false), expect(60, 60), "as slow as the next signal");
    assert_eq!(shown(100, Some(70), false), expect(70, 60));
    assert_eq!(shown(100, Some(30), false), expect(40, 40), "but never less than 40");
    assert_eq!(shown(40, Some(30), false), expect(40, 40), "30 after 40 is not warned of");
    assert_eq!(shown(50, Some(40), false), expect(50, 40), "nor 40 after 50");
    assert_eq!(shown(50, Some(30), true), expect(40, 40), "50 and 30 look the same from afar");
    assert_eq!(shown(60, Some(80), false), expect(60, 80), "a higher speed is no reason");
    assert_eq!(shown(0, Some(60), false), of(0, "Opakování návěsti Očekávejte rychlost 60 km/h"));
}

fn s_block(network: &TrackNetwork, x: f32) -> i32 {
    let is_there = |signal: &&TrackSignal| network.nodes()[&signal.node_id].position.distance(vec2(x, 0.0)) < 1.0;
    network.signals().values().find(is_there).expect("there is a block signal").id
}

/// TNŽ 34 2620, 9.3.1 and 9.3.3.
#[test]
fn vehicles_too_close_to_a_switch() {
    // On the leg to the loop, its far end this many metres before the clear place.
    let with_wagon = |further: f32| {
        let mut s = Station::new();
        let leg = s.segment_at(-398.0);
        let network = s.network();
        let side = network.segments().values().find(|segment| {
            segment.id != leg && !segment.curve.is_straight() && segment.curve.may_be_within(vec2(-395.0, 0.5), 3.0)
        });
        let side = side.expect("there is a leg to the loop").id;
        let towards = [true, false].map(|forward| TrackTravel::new(side, forward));
        let towards =
            towards.into_iter().find(|t| s.control().fouling_length(*t) > 0.0).expect("it ends at the switch");
        let clear = s.control().fouling_length(towards);
        let length = s.network().length_of(towards);
        assert!(clear > 15.0 && clear < length, "{clear} of {length} m");
        let from_switch = clear + further + WAGON.length / 2.0;
        let distance = if towards.forward { length - from_switch } else { from_switch };
        put(&mut s, TrackPosition { segment_id: side, distance }, true, &[&WAGON]);
        s
    };
    let mut s = with_wagon(-1.0);
    let plan = s.set(s.entry, s.exit_main);
    assert_eq!(plan.problem.as_deref(), Some("Vozidlo na sousední koleji stojí příliš blízko výhybky"));
    let wagon = *s.trains().keys().next().expect("it is there");
    s.remove(wagon);
    assert!(s.set(s.entry, s.exit_main).is_valid(), "until it is gone");

    let mut s = with_wagon(1.0);
    assert_eq!(s.set(s.entry, s.exit_main).problem, None, "a little further it is in nobody's way");
    assert_eq!(s.shows(s.entry), REPEATED_CAUTION);
}

/// TNŽ 34 2620, 8.1.4 and 8.1.5.
#[test]
fn shunting_against_a_train_that_has_not_stopped() {
    let set_up = || {
        let mut s = Station::new();
        s.signal(-250.0, 0.0, WEST, SignalType::Exit);
        let west = s.signal(450.0, 0.0, WEST, SignalType::Shunting);
        let train = s.put(-900.0, true, &[&ESO]);
        let exit = s.exit_main.node_id;
        s.send(train, &Destination::joint(exit));
        // The whole train is past the switch, so its route has dissolved.
        assert!(wait(&mut s, 200.0, |fleet| nose(fleet, train).x > -200.0 && fleet.control().routes().is_empty()));
        assert!(s.train(train).speed() > 1.0);
        (s, west, train)
    };
    let end = |s: &Station| s.node_at(-250.0);
    let plan = |s: &Station, west: TrackSignal| s.control().plan(west.id, end(s), false).problem;
    let (mut s, west, train) = set_up();
    assert_eq!(plan(&s, west).as_deref(), Some("Proti jede vlak, který ještě nezastavil"));
    assert!(arrive(&mut s, train, 200.0));
    assert_eq!(plan(&s, west), None, "it has stopped, so shunting may come to it");

    let (s, _, _) = set_up();
    let saved = s.control().save();
    let [arrival] = &saved.arrivals[..] else { panic!("one train is coming: {:?}", saved.arrivals) };
    let length: f32 = arrival.track.iter().map(|t| s.network().length_of(*t)).sum();
    assert!(arrival.left < length / 10.0 + 25.0 && arrival.left > 0.0, "{} s for {length} m", arrival.left);
}

/// TNŽ 34 2620, 4.4.5, 4.5.1, 4.5.2, 4.7.2, 4.10.2 and 4.12.2.
#[test]
fn warnings() {
    let has = |s: &Station, signal: TrackSignal, text: &str| {
        s.control().find_warnings(&signal).iter().any(|warning| warning.contains(text))
    };
    let mut s = Station::new();
    assert!(!has(&s, s.entry, "Výhybka"), "200 m before the switch");
    let near = s.signal(-440.0, 0.0, EAST, SignalType::Entry);
    assert!(has(&s, near, "Výhybka je jen 40 m"), "{:?}", s.control().find_warnings(&near));
    let trailing = s.signal(260.0, 0.0, EAST, SignalType::Entry);
    assert!(!has(&s, trailing, "Výhybka"), "140 m before it");
    let trailing = s.signal(320.0, 0.0, EAST, SignalType::Entry);
    assert!(has(&s, trailing, "Výhybka"), "80 m before it, but less to where the loop comes close");

    assert!(has(&s, s.block1, "Další návěstidlo je 300 m daleko") && has(&s, s.block2, "zábrzdná vzdálenost"));
    assert!(!has(&s, s.exit_main, "Další"), "from an exit signal it is allowed");
    assert!(!has(&s, s.block2, "Chybí"), "the block signal before announces it");

    let mut s = Station::new();
    s.lay(-1900.0, 300.0, 1900.0, 300.0);
    let entry = s.signal(1500.0, 300.0, EAST, SignalType::Entry);
    assert!(has(&s, entry, "Chybí předvěst, do 2000 m"));
    let distant = s.signal(-400.0, 300.0, EAST, SignalType::Distant);
    assert!(!has(&s, entry, "Chybí") && s.control().find_warnings(&distant).is_empty());
    s.edit(|n| n.remove_signal(distant.id));
    let distant = s.signal(-600.0, 300.0, EAST, SignalType::Distant);
    assert!(has(&s, entry, "Chybí") && has(&s, distant, "nejvýš 2000 m"));
    s.board(-1850.0, 300.0, 60);
    assert!(has(&s, distant, "nejvýš 800 m"), "slower lines need less");

    assert!(!has(&s, entry, "nástupiště"));
    let platform =
        Platform::new(vec![TrackCurve::new(vec2(1450.0, 300.0), 0.0, 100.0, 0.0)], 1, 3.0, None, StationStyle::Modern);
    s.edit(|n| n.add_platform(platform));
    assert!(has(&s, entry, "nástupiště"), "no entry signal beside a platform");
    s.change(entry, SignalType::Exit, 0);
    assert!(s.control().find_warnings(&s.now(entry)).is_empty(), "exit signals belong there");
}

#[test]
fn station_routes() {
    let mut s = Station::new();
    assert_eq!(s.shows(s.entry), STOP, "entry is at stop without a route");
    assert_eq!(s.set(s.entry, s.exit_main).problem, None);
    assert_eq!(s.shows(s.entry), REPEATED_CAUTION, "straight route, exit at stop");
    assert!(!s.set(s.entry, s.exit_loop).is_valid(), "conflicting route is refused");
    assert!(s.set(s.exit_main, s.block1).is_valid());
    assert_eq!(s.shows(s.entry), CLEAR, "exit clears, entry follows");

    let mut s = Station::new();
    assert_eq!(s.set(s.entry, s.exit_loop).problem, None);
    assert!(s.shows(s.entry).starts_with("Rychlost "), "route into the loop is slower: {}", s.shows(s.entry));
    assert!(s.control().aspect_of(&s.entry).speed >= 40, "loop speed is signalled");
    assert!(s.set(s.exit_main, s.block1).is_valid(), "a route on the main beyond the loop's entry does not conflict");
    assert!(!s.set(s.exit_loop, s.block1).is_valid(), "two exits onto the same line conflict");
    let route = s.control().route_from(s.entry.id).expect("it is set").id;
    s.control_mut().cancel(route);
    assert_eq!(s.shows(s.entry), STOP, "cancelled route goes to stop");

    let mut s = Station::new();
    let plan = s.set(s.entry, s.block1);
    assert!(plan.is_valid() && plan.routes.len() == 2, "passing through sets both routes");
    let mut s = Station::new();
    s.occupy(s.segment_at(500.0), true);
    assert!(
        !s.set(s.entry, s.block1).is_valid() && s.control().routes().is_empty(),
        "a blocked exit sets nothing at all"
    );
    let is_possible = |from: TrackSignal, to: TrackSignal| s.control().plan(from.id, to.node_id, false).is_valid();
    assert!(!is_possible(s.exit_main, s.entry), "no route backwards");
    assert!(!is_possible(s.block1, s.block2), "block signals take no routes");

    let mut s = Station::new();
    s.set(s.entry, s.exit_loop);
    s.set(s.exit_loop, s.block1);
    let speed = s.control().aspect_of(&s.entry).speed;
    let distant = s.signal(-900.0, 0.0, EAST, SignalType::Distant);
    assert_eq!(s.shows(distant), format!("Očekávejte rychlost {speed} km/h"), "distant announces the entry's speed");
}

fn way_from(s: &Station, signal: TrackSignal) -> Vec<i32> {
    s.control().route_from(signal.id).expect("it is set").path.iter().map(|t| t.segment_id).collect()
}

#[test]
fn releasing() {
    let mut s = Station::new();
    s.set(s.entry, s.exit_main);
    let way = way_from(&s, s.entry);
    assert_eq!(way.len(), 2, "route runs over the switch");
    s.occupy(way[0], true);
    assert_eq!(s.shows(s.entry), STOP, "signal drops as the train passes");
    s.occupy(way[1], true);
    assert!(s.control().is_locked(way[0]), "track under the train stays locked");
    s.occupy(way[0], false);
    assert!(!s.control().is_locked(way[0]) && s.control().routes().is_empty(), "route is released behind the train");
    s.occupy(way[1], false);
    assert_eq!(s.shows(s.entry), STOP, "signal does not clear again by itself");
    assert!(s.set(s.entry, s.exit_loop).is_valid(), "released track can be used again");
}

#[test]
fn block_line() {
    let mut s = Station::new();
    assert_eq!(s.shows(s.block1), REPEATED_CAUTION, "blocks clear up to the far entry at stop");
    assert_eq!(s.shows(s.block2), REPEATED_CAUTION);
    s.occupy(s.segment_at(1100.0), true);
    assert_eq!(
        (s.shows(s.block2).as_str(), s.shows(s.block1).as_str()),
        (STOP, REPEATED_CAUTION),
        "occupied block protects itself"
    );
    s.set(s.exit_main, s.block1);
    assert_eq!(s.shows(s.exit_main), REPEATED_CAUTION, "a second train may follow");
    s.occupy(s.segment_at(800.0), true);
    assert_eq!(s.shows(s.exit_main), REPEATED_CAUTION, "exit warns of the block at stop");
    s.occupy(s.segment_at(1100.0), false);
    assert_eq!(s.shows(s.block2), REPEATED_CAUTION, "block clears behind the train");
}

#[test]
fn opposing_trains() {
    let mut s = Station::new();
    let west_block = s.signal(850.0, 0.0, WEST, SignalType::Block);
    let west_entry = s.signal(600.0, 0.0, WEST, SignalType::Entry);
    assert!(s.set(s.exit_main, s.block1).is_valid(), "first departure gets the line");
    assert_eq!(s.shows(west_block), STOP, "opposing block signal is held");
    assert!(!s.set(s.far_exit, west_block).is_valid(), "opposing departure is refused");

    // The train runs out onto the line and its route dissolves.
    let way = way_from(&s, s.exit_main);
    for id in &way {
        s.occupy(*id, true);
    }
    s.occupy(s.segment_at(800.0), true);
    for id in &way {
        s.occupy(*id, false);
    }
    assert!(s.control().routes().is_empty(), "departure route has dissolved");
    assert!(!s.set(s.far_exit, west_block).is_valid(), "still refused while the train is on the line");
    s.occupy(s.segment_at(800.0), false);
    assert!(s.set(s.far_exit, west_block).is_valid(), "allowed once the line is empty");
    assert_eq!(
        (s.shows(s.block1).as_str(), s.shows(west_block).as_str()),
        (STOP, REPEATED_CAUTION),
        "line has turned around"
    );
    assert!(!s.set(s.exit_main, s.block1).is_valid(), "now the first station is refused");
    assert!(west_entry.is_controlled(), "line ends at the entry signal");
}

#[test]
fn other_signals() {
    let mut s = Station::new();
    let shunt = s.signal(-500.0, 0.0, EAST, SignalType::Shunting);
    assert_eq!(s.shows(shunt), "Posun zakázán", "shunting signal is blue by default");
    s.set(s.entry, s.exit_main);
    assert_eq!(s.control().routes().len(), 1);
    assert_eq!(s.shows(shunt), "Posun zakázán", "the route of a train does not allow shunting");
    let route = s.control().routes()[0].id;
    s.control_mut().cancel(route);
    s.occupy(s.segment_at(0.0), true);
    assert!(!s.set(s.entry, s.exit_main).is_valid(), "train route onto occupied track is refused");
    assert!(s.set(shunt, s.exit_main).is_valid(), "shunting onto occupied track is allowed");
    assert_eq!(s.shows(shunt), "Posun dovolen");

    let mut s = Station::new();
    let shunt = s.signal(-500.0, 0.0, EAST, SignalType::Shunting);
    s.set(s.entry, shunt);
    assert_eq!(s.shows(s.entry), "Posun dovolen", "main signal shows white for a shunting route");

    let mut s = Station::new();
    let repeater = s.signal(-50.0, 0.0, EAST, SignalType::Repeater);
    s.set(s.exit_main, s.block1);
    assert_eq!(s.shows(repeater), "Opakování návěsti Volno", "repeater adds a white light");
    assert!(s.set(s.entry, s.exit_main).is_valid() && s.control().routes().len() == 2, "routes run past repeaters");
    let marker = s.signal(1000.0, 0.0, EAST, SignalType::EtcsBlock);
    assert_eq!(s.control().aspect_of(&marker), SignalAspect::ETCS_PROCEED, "free ETCS block marker flashes blue");
    s.occupy(s.segment_at(1100.0), true);
    assert_eq!(s.control().aspect_of(&marker), SignalAspect::DARK, "occupied ETCS block marker is dark");
    assert_eq!(s.shows(s.block1), REPEATED_CAUTION, "a light signal warns of an ETCS marker at stop");
}

#[test]
fn editing() {
    let mut s = Station::new();
    s.set(s.entry, s.exit_main);
    let route = s.control().routes()[0].id;
    let before = s.segment_at(-100.0);
    s.control_mut().mark_occupied(&[before], true);
    s.signal(-550.0, 0.0, EAST, SignalType::Distant);
    s.signal(-50.0, 0.0, EAST, SignalType::SpeedBoard);
    let kept = s.control().route(route).expect("a board or distant under a route leaves it set");
    assert!(kept.path.iter().all(|t| s.network().has_segment(t.segment_id)));
    for x in [-100.0, 0.0] {
        assert!(
            s.control().occupied().contains(&s.segment_at(x)),
            "occupied track stays occupied when a board splits it"
        );
    }
    s.edit(TrackNetwork::undo);
    s.edit(TrackNetwork::undo);
    assert!(s.control().route(route).is_some() && s.control().occupied().len() == 1, "and when that is undone");
    let occupied: Vec<i32> = s.control().occupied().iter().copied().collect();
    s.control_mut().mark_occupied(&occupied, false);
    assert_eq!(s.shows(s.entry), REPEATED_CAUTION, "the route still clears its signal");
    s.signal(-100.0, 0.0, EAST, SignalType::Route);
    assert!(s.control().routes().is_empty(), "a main signal in the middle cancels the route");
    assert_eq!(s.shows(s.entry), STOP);
    s.edit(TrackNetwork::undo);
    s.set(s.entry, s.exit_main);
    let end = s.exit_main.id;
    s.edit(|n| n.remove_signal(end));
    assert!(s.control().routes().is_empty(), "removing the end signal cancels the route");
}

#[test]
fn a_closed_circle_does_not_run_forever() {
    let mut network = TrackNetwork::new();
    let corners = [(0.0, 0.0), (100.0, 0.0), (400.0, 300.0), (100.0, 600.0), (0.0, 600.0), (-300.0, 300.0), (0.0, 0.0)];
    for pair in corners.windows(2) {
        lay(&mut network, pair[0].into(), pair[1].into());
    }
    let signal = network.place_signal(&network.anchor_at(vec2(50.0, 0.0), 1.0), EAST, SignalType::Block, 0, false);
    assert_eq!(network.nodes().len(), network.segments().len(), "circle is closed");
    let control = Interlocking::new(network);
    assert_eq!(control.aspect_of(&signal).describe(), CLEAR, "block signal on a circle sees itself");
}

#[test]
fn paths() {
    let s = Station::new();
    let between = |from: f32, eastwards: bool, to| {
        let from = s.at(from, 0.0);
        let is_along = s.network().heading_at(from).cos() > 0.0;
        path_finder::between(s.network(), from, is_along == eastwards, to)
    };
    let main = between(-900.0, true, s.at(1200.0, 0.0)).expect("there is a way");
    assert!((main.length - 2100.0).abs() < 0.5, "shortest way takes the main track ({} m)", main.length);
    assert_eq!(between(-900.0, false, s.at(1200.0, 0.0)), None, "no way in the wrong direction");
    let near = between(1150.0, true, s.at(1250.0, 0.0)).expect("there is a way");
    assert!((near.length - 100.0).abs() < 0.5, "way within one segment");
    let on_loop = s.network().nodes()[&s.exit_loop.node_id].position;
    let around = between(-900.0, true, s.at(on_loop.x, on_loop.y)).expect("a point on the loop can be reached");
    assert!(around.travels.len() > 2);
}

#[test]
fn sections() {
    let mut s = Station::new();
    s.signal(-800.0, 0.0, EAST, SignalType::SpeedBoard);
    s.signal(-900.0, 0.0, EAST, SignalType::Distant);
    assert_eq!(s.network().stretch_at(s.segment_at(-700.0)).len(), 3, "boards and distants do not divide track");
    let reaches =
        |s: &Station, from: f32, to: f32| s.control().section_at(s.segment_at(from)).contains(&s.segment_at(to));
    assert!(reaches(&s, -950.0, -610.0), "a section reaches the next signal");
    assert!(!reaches(&s, -700.0, -500.0), "a signal divides sections");
    assert!(reaches(&s, 800.0, 990.0) && !reaches(&s, 800.0, 1010.0), "blocks are sections");
    assert!(reaches(&s, -500.0, 0.0), "a section runs through a switch");
    s.set(s.entry, s.exit_loop);
    let throat = s.control().section_at(s.segment_at(-500.0));
    assert!(!throat.contains(&s.segment_at(0.0)), "and follows the switch when it is thrown");
    assert!(way_from(&s, s.entry).iter().all(|id| throat.contains(id)));

    s.control_mut().mark_occupied(&throat, true);
    assert_eq!(
        (s.shows(s.entry).as_str(), s.control().routes().len()),
        (STOP, 1),
        "marking a section occupied holds the signal, not the route"
    );
    s.control_mut().mark_occupied(&throat, false);
    assert!(
        s.shows(s.entry) != STOP && s.control().routes().len() == 1,
        "marking it free keeps the route and clears the signal"
    );
}

#[test]
fn stretches() {
    let mut network = TrackNetwork::new();
    for x in [0.0, 100.0, 200.0] {
        lay(&mut network, vec2(x, 0.0), vec2(x + 100.0, 0.0));
    }
    let middle = at(&network, 150.0, 0.0).segment_id;
    let stretch = network.stretch_at(middle);
    assert_eq!(stretch.len(), 3, "track laid in several clicks is one piece");
    network.set_equipment(&stretch, TrackEquipment::default().with_etcs());
    assert!(network.segments().values().all(|x| x.equipment.etcs), "refitting covers the whole piece");
    network.undo();
    assert!(network.segments().values().all(|x| !x.equipment.etcs), "and is undone in one step");
    network.remove(&network.stretch_at(middle));
    assert!(network.segments().is_empty() && network.nodes().is_empty(), "removing takes the whole piece");
}

#[test]
fn set_speeds() {
    let set_speed = |s: &mut Station, signal: TrackSignal, speed: i32| {
        s.edit(|n| {
            let anchor = n.anchor_at_node(&n.nodes()[&signal.node_id]);
            n.place_signal(&anchor, n.heading_of(&signal), signal.kind, speed, false)
        })
    };
    let mut s = Station::new();
    s.set(s.entry, s.exit_main);
    let (first, exit) = (s.entry, s.exit_main);
    let entry = set_speed(&mut s, first, 80);
    assert!(entry.id == first.id && s.control().routes().len() == 1, "changing a speed keeps the signal and its route");
    assert_eq!(
        s.shows(entry),
        "Rychlost 40 km/h a opakování návěsti Výstraha",
        "no more than what may shine with white"
    );
    let distant = s.signal(-900.0, 0.0, EAST, SignalType::Distant);
    assert_eq!(s.shows(distant), CAUTION, "the distant already warns when the signal behind it is too near the next");
    set_speed(&mut s, exit, 60);
    s.set(s.exit_main, s.block1);
    assert_eq!(
        s.shows(entry),
        "Rychlost 60 km/h a očekávejte rychlost 60 km/h",
        "or than the next signal gives, which leaves white out"
    );

    let mut s = Station::new();
    s.set(s.entry, s.exit_loop);
    let curve = s.control().aspect_of(&s.entry).speed;
    let first = s.entry;
    set_speed(&mut s, first, 120);
    assert!(curve < 120 && s.control().aspect_of(&s.now(first)).speed == curve, "a tighter switch still slows it");
    s.edit(TrackNetwork::undo);
    assert_eq!(s.now(first).speed, 0, "undo restores the speed");

    let mut s = Station::new();
    let board = s.signal(800.0, 0.0, EAST, SignalType::SpeedBoard);
    assert!(s.shows(s.block1) == REPEATED_CAUTION && !board.divides_track(), "a speed board leaves blocks alone");
    assert!(!s.control().plan(s.exit_main.id, board.node_id, false).is_valid(), "no route ends at a speed board");
}
