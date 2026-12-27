//! What is remembered from one edit to the next, or found out beside the game, is the same as if it was made anew.

use crate::station::*;
use sim::math::vec2;
use sim::saves::SavedGame;
use sim::signals::Names;
use sim::stations::FarSides;
use sim::tracks::overhead::{self, OverheadPlans};
use sim::tracks::path_finder::{self, Question};
use sim::tracks::{Catenary, TrackAnchor, TrackCurve, TrackEquipment, TrackNetwork, TrackTravel};
use sim::trains::Fleet;

type Edit<'a> = &'a dyn Fn(&mut TrackNetwork);

fn brno() -> Fleet {
    let mut fleet = Fleet::default();
    SavedGame::read(include_str!("../../../../assets/scenarios/brno.json")).unwrap().play(&mut fleet);
    fleet
}

fn lay(network: &mut TrackNetwork, x: f32, z: f32, wire: Catenary) {
    let curve = TrackCurve::new(vec2(x, z), 0.0, 100.0, 0.0);
    let equipment = TrackEquipment { catenary: wire, ..TrackEquipment::default() };
    network.build(TrackAnchor::free(curve.start), TrackAnchor::free(curve.end()), vec![curve], equipment);
}

#[test]
fn masts_and_far_sides_follow_every_edit() {
    let mut fleet = brno();
    let (mut plans, mut sides) = (OverheadPlans::default(), FarSides::default());
    let mut lines = plans.plan_anew(fleet.network()).expect("nothing is known yet");
    let platform = fleet.network().platforms().values().next().unwrap().clone();
    let beside =
        platform.point_at(platform.length() / 2.0, platform.width_at(platform.length() / 2.0) + platform.edge());
    let edits: [(&str, bool, Edit); 6] = [
        ("far from everything", false, &|n| lay(n, -2500.0, 200.0, Catenary::None)),
        ("a wire", true, &|n| lay(n, -2500.0, 300.0, Catenary::Ac25kV)),
        ("beside that", true, &|n| lay(n, -2500.0, 306.0, Catenary::None)),
        ("at a platform", true, &|n| lay(n, beside.x - 50.0, beside.y, Catenary::None)),
        ("undone", true, &|n| assert!(n.undo())),
        ("a tree", false, &|n| n.change_plants(&[], &[], false)),
    ];
    for (name, is_planned, edit) in edits {
        fleet.edit(edit);
        let network = fleet.network();
        let anew = plans.plan_anew(network);
        assert_eq!(anew.is_some(), is_planned, "{name}");
        lines = anew.unwrap_or(lines);
        assert!(lines == overhead::plan(network), "{name}: the same masts");
        sides.update(network);
        for (id, platform) in network.platforms() {
            assert_eq!(*sides.of(*id), platform.far_side(network), "{name}: platform {id}");
        }
    }
}

#[test]
fn a_survey_finds_the_same_names() {
    let [mut fleet, mut known] = [brno(), brno()];
    // Its trains have asked for the stations already. Here all is to be forgotten again.
    for fleet in [&mut fleet, &mut known] {
        fleet.edit(|n| lay(n, -2500.0, 100.0, Catenary::None));
    }
    let findings = fleet.control().survey().expect("nothing is known yet").run();
    fleet.control().learn(findings);
    assert!(fleet.control().survey().is_none());
    assert!(*fleet.control().names() == Names::of(known.network()));
    let names = |fleet: &Fleet| -> Vec<_> {
        let stations = fleet.control().stations().iter();
        stations.map(|s| (s.id, s.name.clone(), s.segments.clone(), s.tracks.len(), s.signals)).collect()
    };
    assert_eq!(names(&fleet), names(&known));

    fleet.edit(|n| lay(n, -2500.0, 200.0, Catenary::None));
    let late = fleet.control().survey().expect("the track has changed").run();
    fleet.edit(|n| lay(n, -2500.0, 300.0, Catenary::None));
    fleet.control().learn(late);
    assert!(fleet.control().survey().is_some(), "it was of other track");
}

#[test]
fn track_leads_only_ahead() {
    let mut s = Station::new();
    let on = |s: &Station, x: f32, forward: bool| {
        let id = s.network().find(vec2(x, 0.0), 1.0).unwrap().segment_id;
        let curve = s.network().curve(id);
        TrackTravel::new(id, (curve.heading.cos() > 0.0) == forward)
    };
    let (west, east) = (on(&s, -900.0, true), on(&s, 1450.0, true));
    assert!(s.network().leads_to(west, &[east]));
    assert!(s.network().leads_to(west, &[west]), "it is there already");
    assert!(!s.network().leads_to(east, &[west]) && !s.network().leads_to(west, &[east.reversed()]));
    s.edit(|n| lay(n, 0.0, 500.0, Catenary::None));
    let alone = s.network().find(vec2(50.0, 500.0), 1.0).unwrap().segment_id;
    assert!(!s.network().leads_to(west, &[TrackTravel::new(alone, true), TrackTravel::new(alone, false)]));
}

#[test]
fn ways_are_forgotten_when_the_track_changes() {
    let mut s = Station::new();
    let on = |s: &Station, x: f32| {
        let id = s.network().find(vec2(x, 0.0), 1.0).unwrap().segment_id;
        TrackTravel::new(id, s.network().curve(id).heading.cos() > 0.0)
    };
    let ask = |s: &Station, wires: Option<Vec<Catenary>>| {
        let question = Question { from: on(s, -900.0), goals: vec![on(s, 1450.0)], wires };
        s.network().shortest_way(question)
    };
    let way = ask(&s, None).expect("the line goes on");
    assert_eq!(ask(&s, None), Some(way.clone()));
    assert_eq!(ask(&s, Some(vec![Catenary::None])), Some(way.clone()), "none of it has a wire");
    assert_eq!(ask(&s, Some(vec![Catenary::Dc3kV])), None);

    let middle = on(&s, 600.0).segment_id;
    assert!(way.travels.iter().any(|t| t.segment_id == middle));
    s.edit(|n| n.remove(&[middle]));
    assert_eq!(ask(&s, None), None, "it is interrupted");
}

/// Compares the quick search to the thorough one, all over a large map and with something in the way.
#[test]
fn looking_only_where_it_is_worth_finds_the_same_way() {
    let fleet = brno();
    let network = fleet.network();
    let ids: Vec<i32> = network.segments().keys().copied().collect();
    let pick = |i: usize| TrackTravel::new(ids[i * 7919 % ids.len()], i.is_multiple_of(2));
    let (mut found, mut missed) = (0, 0);
    for i in 0..1000 {
        let (from, goals) = ([pick(i), pick(3 * i + 1)], [pick(i / 20 + 5), pick(i / 20 + 900)]);
        let is_blocked = |t: TrackTravel| t.segment_id as usize % 97 == i % 97 && !from.contains(&t);
        let (is_goal, length) = (|t| goals.contains(&t), |t: TrackTravel| network.length_of(t));
        let free = path_finder::search(network, from, is_goal, |_| false, length);
        let nearest = network.distances_to(&goals);
        let least = from.iter().filter_map(|t| nearest.get(t)).copied().reduce(f32::min);
        assert_eq!(free.is_some(), least.is_some());
        let Some((free, least)) = free.zip(least) else { continue };
        assert!((free.length - least).abs() < 0.5, "{} is not {least}", free.length);
        let way = path_finder::search(network, from, is_goal, is_blocked, length);
        for longest in [free.length * 0.9, free.length, free.length * 1.3 + 100.0, f32::INFINITY] {
            let within = path_finder::search_within(network, &from, &goals, is_blocked, longest);
            assert_eq!(within, way.clone().filter(|way| way.length <= longest));
            *(if within.is_some() { &mut found } else { &mut missed }) += 1;
        }
    }
    assert!(found > 200 && missed > 200, "{found} and {missed}");
}
