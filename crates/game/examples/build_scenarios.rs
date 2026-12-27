//! Builds real stations with their track, signals and platforms, from what tools/osm made of OpenStreetMap,
//! puts trains there and saves them as the scenarios that come with the game:
//! cargo run --release --example build_scenarios -- assets/scenarios

use game::railway::Railway;
use serde::Deserialize;
use sim::map::{Map, Vegetation, WOOD_SQUARE, cell_of, square_at};
use sim::math::{Rect, Vec2, direction, max_by_key, min_by_key, right_of};
use sim::saves::{SavedGame, SavedView};
use sim::signals::{NamedPlace, SignalType, TrackSignal};
use sim::stations::{
    BuildingKind, LENGTH_BEYOND, LineEnd, PlatformWish, StationStyle, add_tunnel, lay_beyond, plan_building,
    plan_platform,
};
use sim::tracks::{Catenary, Sleepers, TrackCurve, TrackEquipment, TrackNetwork, TrackNode, TrackSegment};
use sim::trains::{self, Destination, GameTime, Vehicle};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

/// In its place stands one of the game's own station buildings.
const STATION_BUILDING: i64 = 37_604_098;

/// What tools/osm/import_station.py writes.
#[derive(Deserialize)]
struct Station {
    /// Names of the stations and where they are, if it is more than one.
    #[serde(default)]
    stations: Vec<(String, f32, f32)>,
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
    let folder = PathBuf::from(std::env::args_os().nth(1).expect("a folder for the games"));
    let write = |name: &str, railway: Railway, view: Option<SavedView>| {
        let game = SavedGame::of(view, &railway.fleet).write();
        println!("{name}: {} trains, {} kB", railway.fleet.trains().len(), game.len() / 1000);
        for station in railway.fleet.control().stations() {
            let platforms: BTreeSet<_> = station.tracks.iter().flat_map(|track| &track.platforms).collect();
            println!("  {}: {} tracks, {} platforms", station.shown_name(), station.tracks.len(), platforms.len());
        }
        std::fs::write(folder.join(name), game).expect("the file can be written");
    };
    write("jihlava.json", jihlava(include_str!("../../../tests/data/jihlava.json")), None);
    let (railway, view) = both_of_jihlava(
        include_str!("../../../tests/data/jihlava_mesto.json"),
        include_str!("../../../tests/data/jihlava_mesto_timetable.txt"),
    );
    write("jihlava_mesto.json", railway, Some(view));
    let (railway, view) =
        brno(include_str!("../../../tests/data/brno.json"), include_str!("../../../tests/data/brno_timetable.txt"));
    write("brno.json", railway, Some(view));
}

/// Seconds that trains run before the game begins.
const WARM_UP: i64 = 3 * 3600;

/// Several stations on ground of their own.
struct Place {
    railway: Railway,
    station: Station,
}

impl Place {
    fn new(text: &str, tiles: i32) -> Self {
        let station: Station = serde_json::from_str(text).expect("it is a station");
        let map = Map { tiles, has_tunnels: false, ..Map::of(1) };
        let mut railway = Railway::new(map);
        railway.fleet.edit(|network| {
            lay_track(network, &station, map);
            for platform in &station.platforms {
                if let Err(at) = add_platform(network, platform) {
                    println!("no platform fits at {at}");
                }
            }
        });
        Self { railway, station }
    }

    /// Puts up a station building, and calls every station what it is called.
    fn finish(&mut self, buildings: &[(Vec2, BuildingKind)]) {
        let stations = &self.station.stations;
        self.railway.fleet.edit(|network| {
            for (at, kind) in buildings {
                // The game's own are of another size, so they may have to stand a little aside.
                let around = (0..40).map(|i| *at + Vec2::from_angle(i as f32 * 2.4) * 3.0 * (i as f32).sqrt());
                let plan = around.map(|at| plan_building(network, at, *kind, 0)).find(|plan| plan.is_valid());
                network.add_building(plan.unwrap_or_else(|| panic!("no building fits at {at}")).building);
            }
            let platforms = network.platforms().values().map(|p| (p.station_id, p.point_at(p.length() / 2.0, 0.0)));
            let places: Vec<_> =
                platforms.chain(network.buildings().values().map(|b| (b.station_id, b.place))).collect();
            for (id, place) in places {
                let (name, ..) =
                    min_by_key(stations, |(_, x, z)| place.distance(Vec2::new(*x, *z))).expect("there are");
                network.rename_station(id, name);
            }
        });
    }

    fn middle_of(&self, station: &str) -> Vec2 {
        let (_, x, z) = self.station.stations.iter().find(|(name, ..)| name == station).expect("it is there");
        Vec2::new(*x, *z)
    }

    /// The middle of a track of a station.
    fn track(&self, station: &str, name: &str) -> Vec2 {
        let middle = self.middle_of(station);
        let named = self.station.tracks.iter().filter(|(track, ..)| track == name).map(|(_, x, z)| Vec2::new(*x, *z));
        min_by_key(named, |at| at.distance(middle)).unwrap_or_else(|| panic!("{station} has no track {name}"))
    }

    /// Adds a platform beside the track at one place, on this side of it, up to another place.
    fn add_narrow_platform(&mut self, begin: Vec2, side: Vec2, end: Vec2) {
        self.railway.fleet.edit(|network| {
            let start = network.point_at(network.find(begin, 3.0).expect("there is track"));
            let wish = PlatformWish { style: StationStyle::Old, has_roof: false, width: None };
            let plan = plan_platform(network, start, side, end, wish);
            assert!(plan.is_valid(), "{:?}", plan.problem);
            network.add_platform(plan.platform.expect("it is valid"));
        });
    }

    fn put(&mut self, station: &str, track: &str, is_south: bool, vehicles: &[Vehicle]) -> i32 {
        let middle = self.track(station, track);
        let network = self.railway.network();
        let ahead = direction(network.heading_at(network.find(middle, 5.0).expect("there is track")));
        // Where the middle is on a switch, or something stands there, it goes a little further.
        let places = (0..50).map(|i| middle + ahead * (i / 2) as f32 * if i % 2 == 0 { 8.0 } else { -8.0 });
        let mut problem = String::new();
        for at in places {
            let Some(at) = self.railway.network().find(at, 1.5) else { continue };
            let leads_south = self.railway.network().heading_at(at).sin() > 0.0;
            match self.railway.fleet.place(at, leads_south == is_south, vehicles) {
                Ok(id) => return id,
                Err(why) => problem = why.to_string(),
            }
        }
        panic!("{station}, {track}: {problem}")
    }

    /// Lets lines leave the map through tunnels, each of which is for some tracks.
    fn lay_lines(&mut self, lines: &[LineEnd], tunnels: &[&[Vec2]]) {
        self.railway.fleet.edit(|network| {
            for line in lines {
                lay_beyond(network, line).unwrap_or_else(|why| panic!("{why}"));
            }
            for tracks in tunnels {
                add_tunnel(network, tracks).unwrap_or_else(|why| panic!("{why}"));
            }
        });
    }

    /// Lets trains run by a timetable. The game begins in the morning, when some of them are under way already.
    fn run_all(&mut self, timetable: &str) {
        let fleet = &mut self.railway.fleet;
        let begins = fleet.time();
        fleet.set_time(GameTime::at(begins.seconds() - WARM_UP));
        let notes = fleet.read_timetables(timetable).unwrap_or_else(|why| panic!("{why}"));
        notes.iter().for_each(|note| println!("  {note}"));
        while fleet.time().seconds() < begins.seconds() {
            fleet.advance(0.1);
        }
        fleet.set_time(begins);
    }
}

/// The main station and that of the town, with the line between them and the lines out of both. The trains run by a timetable
/// from tests/data.
fn both_of_jihlava(text: &str, timetable: &str) -> (Railway, SavedView) {
    let mut place = Place::new(text, Map::TILES);
    let main = "Jihlava";
    // By the timetable passengers board at tracks 1 and 4 of the main station, and at four tracks in the town. The survey
    // knows no platforms there, or too few.
    let begin = place.track(main, "1");
    place.add_narrow_platform(begin, Vec2::X, begin + Vec2::new(35.0, 170.0));
    place.add_narrow_platform(Vec2::new(-735.0, 609.0), -Vec2::Y, Vec2::new(-605.0, 577.0));
    let old = place.station.buildings.iter().find(|house| house.id == STATION_BUILDING).expect("the station is there");
    place.finish(&[
        (bounds(&old.outline).center(), BuildingKind::Town),
        (Vec2::new(-565.0, 597.0), BuildingKind::Country),
    ]);
    let [north, east, west] = [(236.8, -2029.3), (2027.2, 293.1), (-2026.1, -105.7)].map(|(x, z)| [Vec2::new(x, z)]);
    // It runs beside the line to the north and ends there.
    let siding = Vec2::new(242.5, -2038.0);
    let line = |name, ends| LineEnd { name, ends, aside: 0.0, after: 0.0 };
    let lines = [line("Havlíčkův Brod", &north), line("Třebíč", &east), line("Horní Cerekev", &west)];
    place.lay_lines(&lines, &[&[north[0], siding], &east, &west]);
    // The trains of the timetable need the tracks at the platforms.
    let is_in_way = |track: &str| ["5b", "7", "9", "11", "13"].contains(&track);
    for (track, vehicles) in trains_of_jihlava().into_iter().filter(|(track, _)| !is_in_way(track)) {
        place.put(main, track, true, &vehicles);
    }
    // Trains that go empty to where they are needed.
    place.railway.fleet.change_categories(|list| list.add("Sv")).expect("there is no such category");
    place.run_all(timetable);
    (place.railway, SavedView { focus: Vec2::new(520.0, -640.0), size: 420.0 })
}

/// The lines out of Brno. In the north that to Královo Pole has its tracks on both sides of that to Adamov.
fn lay_lines_of_brno(place: &mut Place) {
    let at = |x: f32, z: f32| Vec2::new(x, z);
    let tisnov = [at(1324.4, -3038.6), at(1335.0, -3029.7)];
    let trebova = [at(1328.1, -3035.4), at(1331.4, -3032.8)];
    let goods_north = [at(1341.9, -3029.3), at(1390.5, -3057.5)];
    let modrice = [at(-1074.2, 2969.1), at(-1070.0, 2969.0)];
    let goods_south = [at(-1045.2, 3051.9)];
    let strelice = [at(-2996.0, 2153.9), at(-2995.6, 2158.1)];
    let chrlice = [at(1958.1, 3037.9)];
    let slatina = [at(3055.0, -181.3), at(3057.7, -184.6)];
    let line = |name, ends| LineEnd { name, ends, aside: 0.0, after: 0.0 };
    let lines = [
        line("Adamov", &trebova),
        LineEnd { after: LENGTH_BEYOND, ..line("Brno-Královo Pole", &tisnov) },
        line("Brno-Maloměřice", &goods_north),
        line("Modřice", &modrice),
        line("Modřice, nákladní kolej", &goods_south),
        line("Střelice", &strelice),
        line("Chrlice", &chrlice),
        line("Brno-Slatina", &slatina),
    ];
    // Sidings end in some of the tunnels.
    let north = [&tisnov[..], &trebova, &goods_north, &[at(1399.5, -3045.3)]].concat();
    let south = [&goods_south[..], &[at(-1040.0, 3052.0), at(-1037.3, 3059.4)]].concat();
    place.lay_lines(&lines, &[&north, &modrice, &south, &strelice, &chrlice, &slatina]);
}

/// From Židenice through the main and the lower station to Horní Heršpice, and the lines out of the city. The trains run by a
/// timetable from tests/data.
fn brno(text: &str, timetable: &str) -> (Railway, SavedView) {
    let mut place = Place::new(text, 1536);
    let (lower, north, south) = ("Brno dolní nádraží", "Brno-Židenice", "Brno-Horní Heršpice");
    place.finish(&[
        (Vec2::new(-610.0, -1032.0), BuildingKind::Town),
        (Vec2::new(-483.0, -96.0), BuildingKind::Country),
        (Vec2::new(1116.0, -2484.0), BuildingKind::Modern),
        (Vec2::new(-1100.0, 1601.0), BuildingKind::SignalBox),
    ]);
    lay_lines_of_brno(&mut place);
    use trains::*;
    let (open, flat): (Vehicle, Vehicle) = (&OPEN_WAGON, &FLAT_WAGON);
    place.put(lower, "12", true, &[flat; 8]);
    place.put(lower, "14", true, &[open, open, flat, flat, open, open]);
    place.put(lower, "26", true, &[&KOCOUR_REBUILT]);
    place.put(north, "6", true, &[&ESO_ORIGINAL, flat, flat, flat, flat, flat]);
    place.put(south, "711", true, &[&KOCOUR]);
    place.run_all(timetable);
    (place.railway, SavedView { focus: Vec2::new(-700.0, -920.0), size: 500.0 })
}

/// The main station of Jihlava alone. Everything has to fit, as the track is known.
pub fn jihlava(text: &str) -> Railway {
    let station: Station = serde_json::from_str(text).expect("it is a station");
    let mut railway = Railway::default();
    let map = *railway.map();
    let named_signals = railway.fleet.edit(|network| {
        let signals = lay_track(network, &station, map);
        for platform in &station.platforms {
            add_platform(network, platform).unwrap_or_else(|at| panic!("no platform fits at {at}"));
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
fn lay_track(network: &mut TrackNetwork, station: &Station, map: Map) -> HashMap<String, i32> {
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
    saved.felled = Some(trees_in_houses(&station.buildings, map));
    saved.nodes.extend(nodes);
    saved.segments.extend(segments);
    saved.signals.extend(signals);
    let named_track = |(name, x, z): &(String, f32, f32)| NamedPlace { name: name.clone(), place: Vec2::new(*x, *z) };
    saved.track_names = station.tracks.iter().map(named_track).collect();
    network.load(saved);
    named
}

/// No tree grows through a roof.
fn trees_in_houses(houses: &[House], map: Map) -> Vec<Vec2> {
    let areas: Vec<_> = houses.iter().map(|house| bounds(&house.outline).grow(2.0)).collect();
    let corners = areas.iter().flat_map(|area| {
        let (from, to) = (area.position, area.end());
        [from, to, Vec2::new(from.x, to.y), Vec2::new(to.x, from.y)]
    });
    let squares: BTreeSet<_> = corners.map(|corner| square_at(corner, WOOD_SQUARE)).collect();
    let trees = squares.into_iter().flat_map(|square| Vegetation { map }.trees_in(square));
    let felled: BTreeSet<_> = trees
        .filter(|tree| areas.iter().any(|area| area.contains(tree.place)))
        .map(|tree| cell_of(tree.place))
        .collect();
    felled.into_iter().map(|(x, y)| Vec2::new(x as f32, y as f32)).collect()
}

/// Tells where there is no room for it.
fn add_platform(network: &mut TrackNetwork, Outlined { roof, outline }: &Outlined) -> Result<(), Vec2> {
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
    network.add_platform(platform.ok_or(first)?);
    Ok(())
}

/// The tracks of the main station they stand on, and their vehicles.
fn trains_of_jihlava() -> Vec<(&'static str, Vec<Vehicle>)> {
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
    trains.into_iter().map(|(track, vehicles)| (track, vehicles.to_vec())).collect()
}

fn place_trains(railway: &mut Railway, station: &Station) {
    for (track, vehicles) in trains_of_jihlava() {
        let (_, x, z) = station.tracks.iter().find(|(name, ..)| name == track).expect("there is such a track");
        place(railway, Vec2::new(*x, *z), true, &vehicles);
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
