//! Builds the main station of Jihlava with its real track, signals and platforms, from what
//! tools/osm made of OpenStreetMap, puts trains there and saves it as a game:
//! cargo run --example build_jihlava -- game.json

use game::railway::Railway;
use serde::Deserialize;
use sim::map::{Vegetation, WOOD_SQUARE, cell_of, square_at};
use sim::math::{Rect, Vec2, max_by_key, right_of};
use sim::saves::SavedGame;
use sim::signals::{NamedPlace, SignalType, TrackSignal};
use sim::stations::{BuildingKind, PlatformWish, StationStyle, plan_building, plan_platform};
use sim::tracks::{Catenary, Sleepers, TrackCurve, TrackEquipment, TrackNetwork, TrackNode, TrackSegment};
use sim::trains::{self, Destination, Vehicle};
use std::collections::{BTreeSet, HashMap};

/// In its place stands one of the game's own station buildings.
const STATION_BUILDING: i64 = 37_604_098;

/// What tools/osm/import_station.py writes.
#[derive(Deserialize)]
struct Station {
    /// Place and heading.
    joints: Vec<[f32; 3]>,
    segments: Vec<Piece>,
    signals: Vec<Signal>,
    /// The numbered tracks, and a place on each.
    tracks: Vec<(String, f32, f32)>,
    platforms: Vec<Outlined>,
    buildings: Vec<House>,
}

/// Numbers of its joints, start, heading, length, curvature, and whether it has a wire and wooden sleepers.
#[derive(Deserialize)]
struct Piece(usize, usize, f32, f32, f32, f32, f32, u8, u8);

/// Number of its joint, direction, type and name.
#[derive(Deserialize)]
struct Signal(usize, bool, SignalType, String);

#[derive(Deserialize)]
struct Outlined {
    roof: bool,
    outline: Vec<Vec2>,
}

#[derive(Deserialize)]
struct House {
    id: i64,
    outline: Vec<Vec2>,
}

#[allow(dead_code, reason = "a test uses the rest")]
fn main() {
    let path = std::env::args_os().nth(1).expect("a file for the game");
    let railway = build(include_str!("../../../tests/data/jihlava.json"));
    let game = SavedGame::of(railway.seed, None, &railway.fleet);
    std::fs::write(&path, game.write()).expect("the file can be written");
}

/// Everything has to fit, as the track is known.
pub fn build(text: &str) -> Railway {
    let station: Station = serde_json::from_str(text).expect("it is a station");
    let mut railway = Railway::default();
    let seed = railway.seed;
    let named_signals = railway.fleet.edit(|network| {
        let signals = lay_track(network, &station, seed);
        for platform in &station.platforms {
            add_platform(network, platform);
        }
        let old = station.buildings.iter().find(|house| house.id == STATION_BUILDING).expect("the station is there");
        let building = plan_building(network, bounds(&old.outline).center(), BuildingKind::Town, 0);
        assert!(building.is_valid(), "station building: {:?}", building.problem);
        network.add_building(building.building);
        for id in network.stations().keys().copied().collect::<Vec<_>>() {
            network.rename_station(id, "Jihlava");
        }
        signals
    });
    place_trains(&mut railway, &station);
    // The express from the north comes in on track 1.
    let coach = &trains::BMPZ;
    let express =
        place(&mut railway, Vec2::new(-331.0, -1310.0), true, &[&trains::VECTRON, coach, coach, coach, coach]);
    let plan = railway.fleet.send(express, &Destination::joint(named_signals["S1"]));
    assert!(plan.is_valid(), "express: {:?}", plan.problem);
    railway
}

/// Returns the joints of the signals by their names.
fn lay_track(network: &mut TrackNetwork, station: &Station, seed: i32) -> HashMap<String, i32> {
    // The map's own track into its tunnels stays.
    let mut saved = network.save();
    let mut next_id = || {
        saved.next_id += 1;
        saved.next_id - 1
    };
    let joint = |&[x, z, heading]: &[f32; 3]| TrackNode { id: next_id(), position: Vec2::new(x, z), heading };
    let nodes: Vec<_> = station.joints.iter().map(joint).collect();
    let segment = |&Piece(from, to, x, z, heading, length, curvature, is_wired, is_wooden): &Piece| TrackSegment {
        id: next_id(),
        curve: TrackCurve::new(Vec2::new(x, z), heading, length, curvature),
        start_node: nodes[from].id,
        end_node: nodes[to].id,
        equipment: TrackEquipment {
            catenary: if is_wired > 0 { Catenary::Ac25kV } else { Catenary::None },
            sleepers: if is_wooden > 0 { Sleepers::Wood } else { Sleepers::Concrete },
            ..TrackEquipment::default()
        },
        fixed: false,
    };
    let segments: Vec<_> = station.segments.iter().map(segment).collect();
    let mut named = HashMap::new();
    let mut signals = Vec::new();
    for Signal(joint, ahead, kind, name) in &station.signals {
        let node_id = nodes[*joint].id;
        signals.push(TrackSignal { id: next_id(), node_id, ahead: *ahead, kind: *kind, speed: 0, is_hung: false });
        if !name.is_empty() {
            saved.signal_names.push((signals[signals.len() - 1].id, name.clone()));
        }
        // The next station has an S of its own.
        named.entry(name.clone()).or_insert(node_id);
    }
    saved.felled = Some(trees_in_houses(&station.buildings, seed));
    saved.nodes.extend(nodes);
    saved.segments.extend(segments);
    saved.signals.extend(signals);
    let named_track = |(name, x, z): &(String, f32, f32)| NamedPlace { name: name.clone(), place: Vec2::new(*x, *z) };
    saved.track_names = station.tracks.iter().map(named_track).collect();
    network.load(saved);
    named
}

/// No tree grows through a roof.
fn trees_in_houses(houses: &[House], seed: i32) -> Vec<Vec2> {
    let areas: Vec<_> = houses.iter().map(|house| bounds(&house.outline).grow(2.0)).collect();
    let corners = areas.iter().flat_map(|area| {
        let (from, to) = (area.position, area.end());
        [from, to, Vec2::new(from.x, to.y), Vec2::new(to.x, from.y)]
    });
    let squares: BTreeSet<_> = corners.map(|corner| square_at(corner, WOOD_SQUARE)).collect();
    let trees = squares.into_iter().flat_map(|square| Vegetation { seed }.trees_in(square));
    let felled: BTreeSet<_> = trees
        .filter(|tree| areas.iter().any(|area| area.contains(tree.place)))
        .map(|tree| cell_of(tree.place))
        .collect();
    felled.into_iter().map(|(x, y)| Vec2::new(x as f32, y as f32)).collect()
}

fn add_platform(network: &mut TrackNetwork, Outlined { roof, outline }: &Outlined) {
    // Along its longest direction, from a little inside one end to the other.
    let pairs = outline.iter().flat_map(|a| outline.iter().map(move |b| (*a, *b)));
    let (first, last) = max_by_key(pairs, |(a, b)| a.distance_squared(*b)).expect("it has corners");
    let along = (last - first).normalize();
    let across = |metres: f32| {
        let side = right_of(along.to_angle());
        let near = outline.iter().map(|p| *p - first).filter(|p| (p.dot(along) - metres).abs() < 25.0);
        let (least, most) = near
            .map(|p| p.dot(side))
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(least, most), at| (least.min(at), most.max(at)));
        first + along * metres + side * (most + least) / 2.0
    };
    // Beside a single track it is as wide as it really is; between two it fills the room.
    let length = first.distance(last);
    let next = outline.iter().cycle().skip(1);
    let area = outline.iter().zip(next).map(|(a, b)| a.perp_dot(*b)).sum::<f32>().abs() / 2.0;
    let width = Some((area / length).clamp(2.5, 8.0));
    // Where the tracks come together at its ends, the game's platforms need more room than there is.
    let wishes = [StationStyle::Modern, StationStyle::Old]
        .into_iter()
        .flat_map(|style| [4.0, 12.0, 20.0, 30.0, 45.0].map(|cut| (style, cut)));
    let platform = wishes
        .filter_map(|(style, cut)| {
            let from = across(cut);
            let beside = network.find(from, 12.0)?;
            let start = network.point_at(beside);
            let wish = PlatformWish { style, has_roof: *roof && style == StationStyle::Modern, width };
            let plan = plan_platform(network, start, from - start, across(length - cut), wish);
            plan.is_valid().then_some(plan.platform).flatten()
        })
        .next();
    network.add_platform(platform.unwrap_or_else(|| panic!("no platform fits at {first}")));
}

fn place_trains(railway: &mut Railway, station: &Station) {
    use trains::*;
    let (coach, open, flat): (Vehicle, Vehicle, Vehicle) = (&BPEE, &OPEN_WAGON, &FLAT_WAGON);
    let trains: [(&str, &[Vehicle]); 13] = [
        ("5b", &[&ORCHESTRION, &TRAILER_010]),
        ("7", &[&ESO_CESKE_DRAHY, coach, coach, coach]),
        ("9", &REGIONOVA_TRIO.unit()),
        ("11", &REGIONOVA_814.unit()),
        ("13", &[&BREJLOVEC_CESKE_DRAHY, coach, coach]),
        ("6", &[&VECTRON_DB, open, open, open, open, open, open]),
        ("8", &[flat; 6]),
        ("12", &[open; 9]),
        ("14", &[open, open, flat, flat, open]),
        ("18", &[&KOCOUR]),
        ("16a", &[&KOCOUR_REBUILT]),
        ("17", &[&ESO_ORIGINAL]),
        ("3a", &[&BREJLOVEC_WHITE_CABS]),
    ];
    for (track, vehicles) in trains {
        let (_, x, z) = station.tracks.iter().find(|(name, ..)| name == track).expect("there is such a track");
        place(railway, Vec2::new(*x, *z), true, vehicles);
    }
}

/// `is_south` tells which way the first vehicle looks.
fn place(railway: &mut Railway, near: Vec2, is_south: bool, vehicles: &[Vehicle]) -> i32 {
    let at = railway.network().find(near, 5.0).expect("there is track");
    let leads_south = railway.network().heading_at(at).sin() > 0.0;
    let placed = railway.fleet.place(at, leads_south == is_south, vehicles);
    placed.unwrap_or_else(|problem| panic!("{} at {near}: {problem}", vehicles[0].icon))
}

fn bounds(outline: &[Vec2]) -> Rect {
    let first = Rect { position: outline[0], size: Vec2::ZERO };
    outline.iter().fold(first, |area, point| area.expand(*point))
}
