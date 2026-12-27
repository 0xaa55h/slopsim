//! What there is to see in pictures. Everything stands where it did in the scenes of the C# version.
#![allow(dead_code, reason = "measurements only need one of them")]

use super::trains;
use bevy::ecs::entity::Entity;
use bevy::transform::components::Transform;
use game::railway::Railway;
use game::scenery::Scenery;
use game::signals::signal_model::SignalLook;
use game::tracks::to_world;
use glam::{Quat, Vec2, Vec3};
use sim::map::{Map, Tunnel};
use sim::math::{direction, right_of, vec2};
use sim::signals::{Lamp, SignalAspect, SignalType, TrackSignal};
use sim::stations::{BuildingKind, PlatformWish, StationStyle, plan_building, plan_crosswalk, plan_platform};
use sim::tracks::overhead::SignalMount;
use sim::tracks::{Catenary, Sleepers, TrackAnchor, TrackBed, TrackCurve, TrackEquipment, TrackNetwork, planner};
use sim::trains::{BPEE, ESO_CESKE_DRAHY, ESO_ORIGINAL, ESO_REGIOJET, Vehicle};
use std::f32::consts::{FRAC_PI_4, PI};
use std::path::Path;

#[derive(Clone, Copy)]
pub enum View {
    Above {
        focus: Vec2,
        size: f32,
        quarters: i32,
    },
    /// The lens is given in degrees from top to bottom.
    Film {
        from: Vec3,
        to: Vec3,
        lens: f32,
    },
    /// Straight at the side of something, so many metres wide.
    Flat {
        middle: Vec3,
        distance: f32,
        width: f32,
    },
}

/// Things that are no part of a railway.
pub type Props = fn(&mut Scenery) -> Vec<Entity>;

#[derive(Clone)]
pub struct Scene {
    pub railway: fn() -> Railway,
    pub props: Props,
    pub views: Vec<(&'static str, View)>,
}

pub fn all() -> Vec<Scene> {
    let none: Props = |_| Vec::new();
    let mut scenes = vec![
        Scene {
            railway: tracks,
            props: none,
            views: vec![
                above("tracks_default", 0.0, 0.0, zoomed(0), 0),
                above("tracks_near", 0.0, 0.0, zoomed(-9), 0),
                above("tracks_ends", -185.0, 25.0, zoomed(-6), 0),
                above("tracks_far", 0.0, 0.0, zoomed(8), 0),
            ],
        },
        Scene {
            railway: tracks_with_signals,
            props: none,
            views: vec![
                above("tracks_gantry", -105.0, 48.0, zoomed(-6), 2),
                film("tracks_close_end", [-184.0, 3.0, 10.0], [-199.0, 5.0, 3.0], 50.0),
                film("tracks_close_poles", [-178.0, 2.5, 12.0], [-146.0, 5.0, 2.0], 50.0),
                film("tracks_close_pole_signal", [-160.0, 4.0, 5.0], [-150.0, 5.0, 6.5], 50.0),
                film("tracks_close_gantry", [-125.0, 3.0, 47.5], [-105.0, 6.0, 48.5], 50.0),
                film("tracks_close_gantry_end", [-180.0, 6.0, 34.0], [-199.0, 5.0, 47.0], 50.0),
                film("tracks_close_bed_end", [-203.5, 1.8, -3.0], [-199.0, 0.3, 1.5], 50.0),
                film("tracks_close_concrete", [-190.0, 1.6, -2.2], [-187.0, 0.4, 0.4], 50.0),
                film("tracks_close_wood", [60.0, 2.2, -23.0], [64.0, 0.4, -27.0], 50.0),
                film("tracks_close_switch", [-52.0, 4.0, -6.0], [-42.0, 0.3, -1.5], 50.0),
            ],
        },
        Scene {
            railway: signals,
            props: every_signal,
            views: vec![
                above("signals_station", 0.0, 0.0, zoomed(0), 0),
                above("signals_back", -160.0, 0.0, zoomed(-9), 0),
                above("signals_front", -160.0, 0.0, zoomed(-9), 2),
                above("signals_boards", -310.0, 0.0, zoomed(-9), 2),
                above("signals_gallery", GALLERY.x, GALLERY.z, zoomed(-9), 0),
                film("signals_close_lights", [-3.0, 5.0, 162.0], [-7.0, 3.0, 150.0], 40.0),
                film("signals_close_boards", [11.0, 5.0, 162.0], [7.0, 3.0, 150.0], 40.0),
                film("signals_close_rear", [-3.0, 5.0, 138.0], [-7.0, 3.0, 150.0], 40.0),
                film("signals_close_side", [-20.0, 3.0, 155.0], [-13.2, 4.2, 150.0], 40.0),
                film("signals_close_behind", [-12.6, 3.0, 143.0], [-12.0, 3.0, 150.0], 40.0),
                film("signals_close_hung", [-6.0, 3.0, 178.0], [-6.0, 3.0, 170.0], 40.0),
            ],
        },
        Scene {
            railway: stations,
            props: none,
            views: vec![
                above("station_game", -30.0, -45.0, zoomed(0), 0),
                above("station_game_old", -20.0, 4.0, zoomed(-6), 0),
                above("station_far", -20.0, -40.0, zoomed(-3), 0),
                film("station_signals", [42.0, 4.0, -68.0], [20.0, 2.6, -58.0], 40.0),
                film("station_modern", [-112.0, 3.0, -55.5], [-80.0, 3.4, -54.0], 60.0),
                film("station_open", [-90.0, 2.9, -45.8], [-40.0, 1.5, -45.0], 60.0),
                film("station_under", [-85.0, 2.8, -53.5], [-50.0, 2.6, -56.0], 60.0),
                film("station_crossing", [-70.0, 4.0, -31.0], [-58.0, 0.8, -46.0], 60.0),
                film("station_side", [10.0, 4.5, -22.0], [-10.0, 2.0, -40.0], 60.0),
                film("station_ends", [-128.0, 3.5, -34.0], [-116.0, 1.0, -46.0], 60.0),
                film("station_old", [-30.0, 2.4, 2.2], [20.0, 0.6, 3.6], 60.0),
                film("station_old_crossing", [-29.0, 3.0, -4.0], [-17.0, 0.4, 3.0], 60.0),
                film("station_old_ends", [-97.0, 3.0, 14.0], [-86.0, 1.0, 3.0], 60.0),
                film("station_bend", [-26.0, 4.0, 47.0], [20.0, 2.0, 60.0], 60.0),
                film("station_signal", [52.0, 3.0, -44.0], [62.0, 3.0, -47.5], 60.0),
            ],
        },
        Scene { railway: landscape, props: none, views: landscape_views() },
        Scene {
            railway: jihlava,
            props: none,
            views: vec![
                above("jihlava_start", -30.0, -60.0, 190.0, 0),
                above("jihlava_whole", -60.0, -300.0, 900.0, 0),
                above("jihlava_south", -20.0, 60.0, 130.0, 0),
                above("jihlava_north", -130.0, -600.0, 150.0, 0),
                above("jihlava_building", -20.0, -20.0, 60.0, 0),
                film("jihlava_near_throat", [66.0, 13.0, 262.0], [28.0, 0.0, 90.0], 55.0),
                film("jihlava_near_yard", [40.0, 12.0, -60.0], [-30.0, 0.0, -260.0], 55.0),
                film("jihlava_near_north", [-170.0, 16.0, -740.0], [-120.0, 0.0, -560.0], 55.0),
            ],
        },
        Scene {
            railway: || begin("Brno"),
            props: none,
            views: vec![
                above("brno_north", 1340.0, -3000.0, 220.0, 0),
                above("brno_south", -1058.0, 3010.0, 220.0, 0),
                film("brno_near_north", [1250.0, 14.0, -2925.0], [1335.0, 2.0, -3010.0], 55.0),
                film("brno_near_south", [-1062.0, 12.0, 2930.0], [-1055.0, 2.0, 3020.0], 55.0),
            ],
        },
        Scene {
            railway: change_of_engines,
            props: none,
            views: vec![
                above("engine_change", 510.0, -870.0, 160.0, 0),
                above("engine_change_town", -650.0, 600.0, 160.0, 0),
                film("engine_change_near", [535.0, 5.0, -800.0], [508.0, 2.0, -865.0], 50.0),
            ],
        },
        Scene {
            railway: train_from_tunnel,
            props: none,
            views: vec![
                above("beyond_north", 240.0, -1990.0, 130.0, 0),
                above("beyond_east", 1990.0, 278.0, 130.0, 0),
                above("beyond_west", -1990.0, -98.0, 130.0, 0),
                above("beyond_corner", 240.0, -2048.0, 700.0, 0),
                film("beyond_near_north", [252.0, 4.0, -1950.0], [240.0, 3.0, -2008.0], 55.0),
                film("beyond_near_behind", [200.0, 30.0, -1960.0], [240.0, 2.0, -2030.0], 55.0),
                film("beyond_near_east", [1940.0, 4.0, 270.0], [1990.0, 3.0, 278.0], 55.0),
            ],
        },
    ];
    scenes.extend(trains::all());
    scenes
}

fn landscape_views() -> Vec<(&'static str, View)> {
    let [first, second] = Map::default().tunnels()[..] else { unreachable!("it has two") };
    // Out of a tunnel, and to the right of the track.
    let before = |tunnel: Tunnel, beside: f32, up: f32| {
        let place = tunnel.portal + direction(tunnel.heading) * 32.0 + right_of(tunnel.heading) * beside;
        View::Film { from: to_world(place, up), to: to_world(tunnel.portal, 5.0), lens: 50.0 }
    };
    vec![
        above("land_station", 20.0, -45.0, 120.0, 0),
        above("land_town", -10.0, -60.0, 45.0, 0),
        above("land_country", 0.0, 50.0, 60.0, 0),
        above("land_far", 0.0, 0.0, 1000.0, 0),
        // To either side of where trees get simpler.
        above("land_woods", 300.0, 300.0, 325.0, 0),
        above("land_woods_simple", 300.0, 300.0, 335.0, 0),
        above("land_tunnel0", first.portal.x, first.portal.y, 60.0, 0),
        above("land_tunnel1", second.portal.x, second.portal.y, 60.0, 0),
        film("land_near_town", [30.0, 9.0, -30.0], [0.0, 5.0, -70.0], 50.0),
        film("land_near_modern", [105.0, 8.0, -36.0], [72.0, 4.0, -66.0], 50.0),
        film("land_near_platform", [28.0, 4.5, -47.5], [-10.0, 2.2, -46.0], 50.0),
        film("land_near_uneven", [75.0, 7.0, -14.0], [20.0, 0.0, -26.0], 50.0),
        film("land_near_country", [18.0, 5.0, 66.0], [-2.0, 3.0, 46.0], 50.0),
        film("land_near_box", [118.0, 6.0, -48.0], [132.0, 4.0, -62.0], 50.0),
        film("land_near_trees", [200.0, 14.0, 120.0], [320.0, 0.0, 260.0], 50.0),
        ("land_near_tunnel0", before(first, 14.0, 9.0)),
        ("land_near_tunnel1", before(second, -3.0, 3.5)),
    ]
}

pub fn above(name: &'static str, x: f32, z: f32, size: f32, quarters: i32) -> (&'static str, View) {
    (name, View::Above { focus: Vec2::new(x, z), size, quarters })
}

pub fn film(name: &'static str, from: [f32; 3], to: [f32; 3], lens: f32) -> (&'static str, View) {
    (name, View::Film { from: from.into(), to: to.into(), lens })
}

pub fn flat(name: &'static str, middle: [f32; 3], distance: f32, width: f32) -> (&'static str, View) {
    (name, View::Flat { middle: middle.into(), distance, width })
}

/// The height of the view after so many turns of the wheel.
pub fn zoomed(steps: i32) -> f32 {
    90.0 * 1.15f32.powi(steps)
}

fn begin(scenario: &str) -> Railway {
    game::scenarios::SCENARIOS.iter().find(|own| own.name == scenario).expect("it is there").begin().0
}

/// The express has just come out of the tunnel in the north of the scenario with both stations of Jihlava.
fn train_from_tunnel() -> Railway {
    both_of_jihlava_at(8 * 3600 + 18 * 60 + 5)
}

/// The locomotive that has brought an express has gone, and the one that takes it on comes to the coaches.
fn change_of_engines() -> Railway {
    both_of_jihlava_at(6 * 3600 + 21 * 60)
}

fn both_of_jihlava_at(seconds: i64) -> Railway {
    let mut railway = begin("Jihlava – obě nádraží");
    while railway.fleet.time().seconds() < seconds {
        railway.fleet.advance(0.1);
    }
    railway
}

/// The main station of Jihlava with its trains.
pub fn jihlava() -> Railway {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/jihlava_start.json");
    let text = std::fs::read_to_string(path).expect("the reference data is there");
    Railway::read(&text).expect("it is a saved game").0
}

pub fn lay(network: &mut TrackNetwork, from: (f32, f32), to: (f32, f32), equipment: TrackEquipment) {
    let start = network.anchor_at(from.into(), 1.0);
    let end = network.anchor_at(to.into(), 1.0);
    let plan = planner::plan(network, &start, &end, false);
    assert!(plan.is_valid(), "{from:?} to {to:?}: {:?}", plan.problem);
    network.build(start, end, plan.curves, equipment);
}

/// Puts a train on the track there is near a point.
pub fn place(railway: &mut Railway, near: (f32, f32), forward: bool, vehicles: &[Vehicle]) -> i32 {
    let position = railway.network().find(near.into(), 6.0).expect("there is track");
    railway.fleet.place(position, forward, vehicles).expect("there is room")
}

/// Track of every kind.
fn tracks() -> Railway {
    let dc = TrackEquipment::wired(Catenary::Dc3kV).with_etcs();
    let ac = TrackEquipment { bed: TrackBed::Slab, ..TrackEquipment::wired(Catenary::Ac25kV).with_etcs() };
    let old = TrackEquipment { sleepers: Sleepers::Wood, ..TrackEquipment::default() };
    build(|network| {
        lay(network, (-200.0, 0.0), (100.0, 0.0), dc);
        lay(network, (-200.0, 5.0), (100.0, 5.0), ac);
        lay(network, (100.0, 0.0), (300.0, 80.0), dc);
        lay(network, (100.0, 5.0), (296.0, 83.5), ac);
        lay(network, (-40.0, 0.0), (40.0, 5.0), dc);
        lay(network, (-60.0, 0.0), (20.0, -16.0), old);
        lay(network, (20.0, -16.0), (120.0, -40.0), old);
        for i in 0..4 {
            let z = 40.0 + i as f32 * 5.0;
            lay(network, (-200.0, z), (-60.0, z), ac);
        }
    })
}

pub fn build(edit: impl FnOnce(&mut TrackNetwork)) -> Railway {
    let mut railway = Railway::default();
    railway.fleet.edit(edit);
    railway
}

/// The same with signals on its gantries, which stand where the signals need them.
fn tracks_with_signals() -> Railway {
    let mut railway = tracks();
    railway.fleet.edit(|network| {
        let mut hang = |x, z, heading, kind, speed| {
            let anchor = network.anchor_at(vec2(x, z), 1.0);
            network.place_signal(&anchor, heading, kind, speed, true);
        };
        hang(-105.0, 45.0, 0.0, SignalType::Exit, 0);
        hang(-105.0, 50.0, 0.0, SignalType::Entry, 0);
        hang(-105.0, 50.0, PI, SignalType::Block, 0);
        hang(-105.0, 55.0, 0.0, SignalType::SpeedBoard, 120);
        hang(-150.0, 5.0, 0.0, SignalType::Exit, 0);
    });
    railway
}

/// A small station with signals and routes.
fn signals() -> Railway {
    let mut railway = build(|network| {
        for (from, to) in [
            ((-700.0, 0.0), (900.0, 0.0)),
            ((-140.0, 0.0), (-60.0, 15.0)),
            ((260.0, 0.0), (180.0, 15.0)),
            ((-60.0, 15.0), (180.0, 15.0)),
        ] {
            lay(network, from, to, TrackEquipment::default());
        }
    });
    let mut place = |x, z, heading, kind, range, speed| {
        railway.fleet.edit(|network| {
            let anchor = network.anchor_at(vec2(x, z), range);
            network.place_signal(&anchor, heading, kind, speed, false)
        })
    };
    let (east, west) = (0.0, PI);
    place(-500.0, 0.0, east, SignalType::Distant, 1.0, 0);
    let entry = place(-160.0, 0.0, east, SignalType::Entry, 1.0, 0);
    let exit_main = place(20.0, 0.0, east, SignalType::Exit, 1.0, 0);
    place(20.0, 0.0, west, SignalType::Exit, 1.0, 0);
    let exit_loop = place(60.0, 37.0, east, SignalType::Exit, 15.0, 0);
    place(-20.0, 0.0, east, SignalType::Repeater, 1.0, 0);
    place(-150.0, 0.0, west, SignalType::Shunting, 1.0, 0);
    let block = place(330.0, 0.0, east, SignalType::Block, 1.0, 0);
    place(350.0, 0.0, east, SignalType::EtcsBlock, 1.0, 0);
    place(360.0, 0.0, east, SignalType::EtcsLocation, 1.0, 0);
    place(370.0, 0.0, east, SignalType::EtcsStop, 1.0, 0);
    place(-300.0, 0.0, east, SignalType::SpeedBoard, 1.0, 100);
    place(-320.0, 0.0, east, SignalType::SpeedWarning, 1.0, 100);
    for (from, to) in [(entry, exit_loop.node_id), (exit_main, block.node_id)] {
        let plan = railway.fleet.control_mut().set_route(from.id, to, false);
        assert!(plan.is_valid(), "{:?}", plan.problem);
    }
    railway
}

/// A modern and an old station, and one round a curve.
pub fn stations() -> Railway {
    let mut railway = build(|network| {
        let wired = TrackEquipment::wired(Catenary::Dc3kV);
        let modern = |has_roof, width| PlatformWish { style: StationStyle::Modern, has_roof, width };
        // Three tracks that end here, with platforms between and beside them.
        for z in [-60.0, -50.0, -40.0] {
            lay(network, (-120.0, z), (160.0, z), wired);
        }
        platform(network, (-110.0, -60.0), (60.0, -51.0), 1.0, modern(true, None));
        platform(network, (-110.0, -50.0), (60.0, -41.0), 1.0, modern(false, None));
        platform(network, (-110.0, -40.0), (60.0, -33.0), 1.0, modern(true, Some(4.5)));
        crosswalk(network, (-60.0, -64.0), (-60.0, -36.0), StationStyle::Modern);
        for (x, z, kind) in [
            (62.0, -50.0, SignalType::Exit),
            (10.0, -60.0, SignalType::Entry),
            (18.0, -60.0, SignalType::Block),
            (26.0, -60.0, SignalType::Distant),
            (34.0, -60.0, SignalType::Shunting),
        ] {
            let anchor = network.anchor_at(vec2(x, z), 1.0);
            network.place_signal(&anchor, 0.0, kind, 0, false);
        }

        // Tracks close together, narrow gravel platforms.
        let old = TrackEquipment { sleepers: Sleepers::Wood, ..TrackEquipment::default() };
        let plain = PlatformWish { style: StationStyle::Old, has_roof: false, width: None };
        for z in [0.0, 5.0, 10.0] {
            lay(network, (-90.0, z), (120.0, z), old);
        }
        platform(network, (-80.0, 0.0), (60.0, -4.0), -1.0, plain);
        platform(network, (-60.0, 0.0), (60.0, 3.0), 1.0, plain);
        platform(network, (-60.0, 5.0), (60.0, 8.0), 1.0, plain);
        crosswalk(network, (-20.0, -4.0), (-20.0, 8.0), StationStyle::Old);

        lay(network, (-100.0, 60.0), (0.0, 60.0), wired);
        lay(network, (0.0, 60.0), (120.0, 85.0), wired);
        platform(network, (-20.0, 60.0), (80.0, 85.0), -1.0, modern(true, Some(4.5)));
    });
    place(&mut railway, (-15.0, -50.0), true, &[&ESO_CESKE_DRAHY, &BPEE, &BPEE]);
    place(&mut railway, (30.0, 10.0), true, &[&ESO_ORIGINAL, &BPEE]);
    place(&mut railway, (35.0, 63.3), true, &[&ESO_REGIOJET, &BPEE]);
    railway
}

/// Buildings of every kind beside platforms, in a map with woods.
pub fn landscape() -> Railway {
    let mut railway = build(|network| {
        let wired = TrackEquipment::wired(Catenary::Dc3kV);
        let modern = |has_roof, width| PlatformWish { style: StationStyle::Modern, has_roof, width };
        for z in [-50.0, -40.0, -30.0] {
            lay(network, (-300.0, z), (300.0, z), wired);
        }
        // Comes nearer to the outer track, with a platform between them all the same.
        let straight = TrackCurve::new(Vec2::new(-60.0, -20.0), 0.0, 60.0, 0.0);
        let bent =
            TrackCurve::tangent(Vec2::new(0.0, -20.0), 0.0, Vec2::new(120.0, -21.5)).expect("they can be joined");
        for curve in [straight, bent] {
            let (start, end) = (network.anchor_at(curve.start, 1.0), TrackAnchor::free(curve.end()));
            network.build(start, end, vec![curve], wired);
        }
        platform(network, (-90.0, -50.0), (90.0, -53.0), -1.0, modern(true, None));
        platform(network, (-90.0, -50.0), (90.0, -43.0), 1.0, modern(true, Some(3.0)));
        platform(network, (-50.0, -30.0), (90.0, -25.0), 1.0, modern(false, Some(3.0)));
        building(network, (0.0, -70.0), BuildingKind::Town);
        building(network, (75.0, -70.0), BuildingKind::Modern);
        building(network, (-75.0, -70.0), BuildingKind::Country);
        building(network, (130.0, -65.0), BuildingKind::SignalBox);

        let old = TrackEquipment { sleepers: Sleepers::Wood, ..TrackEquipment::default() };
        lay(network, (-200.0, 60.0), (200.0, 60.0), old);
        let plain = PlatformWish { style: StationStyle::Old, has_roof: false, width: None };
        platform(network, (-40.0, 60.0), (40.0, 57.0), -1.0, plain);
        building(network, (0.0, 45.0), BuildingKind::Country);
    });
    place(&mut railway, (0.0, -40.0), true, &[&ESO_CESKE_DRAHY, &BPEE, &BPEE]);
    place(&mut railway, (-20.0, -20.0), true, &[&ESO_REGIOJET]);
    railway
}

pub fn building(network: &mut TrackNetwork, place: (f32, f32), kind: BuildingKind) {
    let plan = plan_building(network, place.into(), kind, 0);
    assert!(plan.problem.is_none(), "{kind:?} at {place:?}: {:?}", plan.problem);
    network.add_building(plan.building);
}

pub fn platform(network: &mut TrackNetwork, from: (f32, f32), to: (f32, f32), side: f32, wish: PlatformWish) {
    let plan = plan_platform(network, from.into(), Vec2::Y * side, to.into(), wish);
    assert!(plan.is_valid(), "{from:?} to {to:?}: {:?}", plan.problem);
    network.add_platform(plan.platform.expect("it is valid"));
}

fn crosswalk(network: &mut TrackNetwork, from: (f32, f32), to: (f32, f32), style: StationStyle) {
    let plan = plan_crosswalk(network, from.into(), 0.0, to.into(), style);
    assert!(plan.is_valid(), "{from:?} to {to:?}: {:?}", plan.problem);
    network.add_crosswalk(plan.crosswalk);
}

const GALLERY: Vec3 = Vec3::new(0.0, 0.0, -150.0);
const TYPES: Vec3 = Vec3::new(0.0, 0.0, 150.0);

/// Every speed that a main signal can show, and every type side by side.
fn every_signal(scenery: &mut Scenery) -> Vec<Entity> {
    let mut props = Vec::new();
    let mut add = |kind, speed, mount, place: Transform, aspect: SignalAspect| {
        let look = SignalLook::new(kind, speed, mount, None, false);
        let prop = scenery.add_movable("Signal", &look.model().solid, place);
        if let Some(lights) = look.lights(&aspect) {
            scenery.dress(prop, lights);
        }
        props.push(prop);
    };
    let ground = SignalMount::Ground;
    let mut speeds = vec![0];
    speeds.extend(TrackSignal::LIGHT_SPEEDS);
    for (i, speed) in speeds.iter().enumerate() {
        let at = GALLERY + Vec3::new(1.0, 0.0, -1.0) * (i as f32 - (speeds.len() - 1) as f32 / 2.0) * 1.8;
        let place = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(FRAC_PI_4));
        let next = speeds[speeds.len() - 1 - i];
        add(SignalType::Entry, 0, ground, place, SignalAspect::expecting(false, next).with_speed(*speed));
    }
    for (i, kind) in SignalType::ALL.into_iter().enumerate() {
        let at = TYPES + Vec3::X * (i as f32 - (SignalType::ALL.len() - 1) as f32 / 2.0) * 2.4;
        let aspect = if i % 2 == 0 {
            SignalAspect { blue: Lamp::On, ..SignalAspect::STOP }
        } else {
            SignalAspect::expecting(false, 0).with_speed(60)
        };
        add(kind, 200, ground, Transform::from_translation(at), aspect);
    }
    for (i, kind) in
        [SignalType::Entry, SignalType::Exit, SignalType::Block, SignalType::EtcsStop].into_iter().enumerate()
    {
        let at = TYPES + Vec3::new(-9.6 + i as f32 * 2.4, 0.0, 20.0);
        let (mount, aspect) = if kind == SignalType::EtcsStop {
            (ground, SignalAspect::SHUNTING_ALLOWED)
        } else {
            let aspect = SignalAspect::expecting(true, 0).with_speed(40);
            (SignalMount::Beam, SignalAspect { white: Lamp::On, ..aspect })
        };
        add(kind, 0, mount, Transform::from_translation(at), aspect);
    }
    props
}
