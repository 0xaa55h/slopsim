//! What belongs to a station, where it ends, and how it is drawn.

use crate::station::*;
use sim::math::vec2;
use sim::saves::SavedGame;
use sim::signals::SignalType;
use sim::stations::{PlatformWish, StationArea, StationLayout, StationStyle, plan_platform};
use sim::trains::{Destination, Fleet};

fn first(fleet: &Fleet, entry: i32) -> &StationLayout {
    let stations = fleet.control().stations();
    stations.iter().find(|station| station.entries.contains(&entry)).expect("there is a station behind the signal")
}

fn build_platform(s: &mut Station, from: f32, to: f32) {
    s.edit(|network| {
        let wish = PlatformWish { width: Some(3.0), style: StationStyle::Modern, has_roof: false };
        let plan = plan_platform(network, vec2(from, 0.0), vec2(0.0, -1.0), vec2(to, 0.0), wish);
        assert!(plan.is_valid(), "{:?}", plan.problem);
        network.add_platform(plan.platform.expect("it is planned"));
    });
}

#[test]
fn between_entry_signals() {
    let s = Station::new();
    let stations = s.control().stations();
    assert_eq!(stations.len(), 2);
    let station = first(&s, s.entry.id);
    assert_eq!((station.name.as_deref(), station.is_stop, station.id), (None, false, s.entry.id));
    let tracks: Vec<_> = station.tracks.iter().map(|track| track.name.as_str()).collect();
    assert_eq!(tracks, ["1", "2"]);
    assert_eq!((station.switches, station.entries.len()), (2, 1));
    // From the entry signal to the first block signal.
    assert!((station.length - 1300.0).abs() < 2.0, "{}", station.length);
    assert!(!station.segments.contains(&s.segment_at(-800.0)) && station.segments.contains(&s.segment_at(-500.0)));
}

#[test]
fn names() {
    let mut s = Station::new();
    let (entry, far) = (s.entry.id, s.far_entry.id);
    s.name_station(entry, " Kostelec ");
    assert_eq!(first(&s, entry).name.as_deref(), Some("Kostelec"));
    assert_eq!(first(&s, far).name, None);
    s.name_station(entry, "Dobronín");
    assert_eq!((first(&s, entry).name.as_deref(), s.network().station_names().len()), (Some("Dobronín"), 1));

    let mut copy = Fleet::default();
    SavedGame::read(&SavedGame::of(1, None, &s).write()).expect("it is whole").play(&mut copy);
    assert_eq!(first(&copy, entry).name.as_deref(), Some("Dobronín"), "also in saved games");

    s.name_station(entry, "");
    assert_eq!(first(&s, entry).name, None);
    s.edit(|network| network.undo());
    assert_eq!(first(&s, entry).name.as_deref(), Some("Dobronín"));

    build_platform(&mut s, -100.0, 50.0);
    let station = first(&s, entry).clone();
    let named = s.network().stations().values().next().expect("the platform has begun one").clone();
    assert_eq!((station.id, station.name), (named.id, Some(named.name)), "it goes by its platforms");
    assert_eq!((station.platforms.len(), station.tracks[0].platforms.len()), (1, 1));
    s.name_station(named.id, "Batelov");
    assert_eq!(s.network().stations()[&named.id].name, "Batelov");
}

#[test]
fn stops() {
    let mut s = Station::new();
    build_platform(&mut s, 800.0, 900.0);
    let stop = s.control().stations().iter().find(|station| station.is_stop).expect("it is on the open line");
    assert!(stop.name.is_some() && stop.entries.is_empty() && stop.platforms.len() == 1);
    assert!(stop.segments.contains(&s.segment_at(850.0)));
    assert_eq!((s.control().stations().len(), stop.diagram.platforms.len()), (3, 1));
}

#[test]
fn trains() {
    let mut s = Station::new();
    let train = s.put(-700.0, true, &[&ESO]);
    let is = |s: &Station| {
        let station = first(s, s.entry.id);
        (station.holds(s.train(train)), station.expects(s.train(train)))
    };
    assert_eq!(is(&s), (false, false));
    let exit = Destination::joint(s.exit_main.node_id);
    assert!(s.send(train, &exit).is_valid());
    assert_eq!(is(&s), (false, true));
    for _ in 0..3000 {
        s.advance(0.1);
    }
    assert_eq!(is(&s), (true, false));
}

#[test]
fn ground() {
    let mut s = Station::new();
    let area = |s: &Station| StationArea::of(s.network(), first(s, s.entry.id));
    let before = area(&s);
    assert_eq!(before.borders.len(), 1, "it is in one piece");
    let has = |x: f32, z: f32| before.contains(vec2(x, z));
    assert!(has(0.0, 0.0) && has(0.0, 7.0) && has(0.0, -7.0), "also between its tracks and a bit around them");
    assert!(!has(0.0, -15.0) && !has(-700.0, 0.0));
    assert!(has(-598.0, 0.0) && !has(-602.0, 0.0), "it ends right at the entry signal");
    // Triangles cover the same ground as the line goes around.
    let covered: f32 = before.triangles.iter().map(|[a, b, c]| ((b - a).perp_dot(c - a) / 2.0).abs()).sum();
    let line = &before.borders[0];
    let around: f32 = (0..line.len()).map(|i| line[i].perp_dot(line[(i + 1) % line.len()]) / 2.0).sum();
    assert!((covered - around.abs()).abs() < covered * 0.01, "{covered} and {around}");

    build_platform(&mut s, -100.0, 50.0);
    assert!(area(&s).contains(vec2(0.0, -10.0)), "platforms are a part of it");
}

#[test]
fn drawings() {
    let mut s = Station::new();
    build_platform(&mut s, -100.0, 50.0);
    let station = first(&s, s.entry.id);
    let drawing = &station.diagram;
    assert_eq!(drawing.pieces.len(), station.segments.len(), "every segment is there");
    let height = |name: &str| drawing.names.iter().find(|drawn| drawn.name == name).expect("it has a number").at.y;
    assert!(height("2") > height("1") + 10.0, "the right track is below");
    let on_page = |p: &sim::math::Vec2| p.x >= 0.0 && p.y >= 0.0 && p.x <= drawing.size.x && p.y <= drawing.size.y;
    assert!(drawing.pieces.iter().flat_map(|piece| &piece.points).all(on_page));
    let exits = [s.exit_main, s.exit_loop].map(|exit| drawing.signals.iter().find(|drawn| drawn.id == exit.id));
    assert!(exits.iter().all(|exit| exit.is_some_and(|exit| exit.is_onward)));
    assert_eq!(drawing.platforms[0].side, -1.0, "the platform is to the left");

    // Pieces that meet on the map meet in the drawing.
    let ends = |id: i32| {
        let piece = drawing.pieces.iter().find(|piece| piece.segment_id == id).expect("it is drawn");
        [piece.points[0], piece.points[piece.points.len() - 1]]
    };
    let network = s.network();
    for id in &station.segments {
        for forward in [true, false] {
            for next in network.continuations(sim::tracks::TrackTravel::new(*id, forward)) {
                if station.segments.contains(&next.segment_id) {
                    let is_met = ends(*id).iter().any(|a| ends(next.segment_id).iter().any(|b| a.distance(*b) < 0.1));
                    assert!(is_met, "{id} and {}", next.segment_id);
                }
            }
        }
    }
}

#[test]
fn a_ring_can_be_drawn() {
    let mut s = Station::new();
    // Anything that leads back must not keep it from ending.
    s.signal(0.0, 0.0, WEST, SignalType::Entry);
    s.signal(100.0, 0.0, EAST, SignalType::Entry);
    assert!(s.control().stations().iter().all(|station| !station.diagram.pieces.is_empty()));
}
