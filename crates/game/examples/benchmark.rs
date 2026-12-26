//! Measures how fast the game is. Run it alone:
//! cargo run --release --example benchmark -- [jihlava, brno, station or film]

#[allow(dead_code, reason = "each example uses other parts of it")]
mod common;

use bevy::prelude::*;
use common::measure::{headline, measure, pace, redraws, time, watch};
use common::player::Step::{self, Click, Point, Tap, Wait};
use common::player::{act, play, then};
use common::scenes::{self, build, building, place, platform};
use game::camera_rig::CameraRig;
use game::clock::Clock;
use game::film::{Film, Shot};
use game::railway::Railway;
use sim::map::plan_many;
use sim::stations::{BuildingKind, PlatformWish, StationStyle};
use sim::tracks::{Catenary, TrackAnchor, TrackCurve, TrackEquipment, TrackJob, TrackNetwork};
use sim::trains::{BPEE, Destination, ESO_CESKE_DRAHY, Fleet};
use std::time::{Duration, Instant};

fn main() {
    let clock = Instant::now();
    let (railway, steps) = match std::env::args().nth(1).as_deref() {
        None | Some("jihlava") => jihlava(),
        Some("brno") => brno(),
        Some("station") => station(),
        Some("film") => film(),
        Some(other) => panic!("there is no benchmark called {other}"),
    };
    println!("loaded in {:.0} ms", clock.elapsed().as_secs_f32() * 1000.0);
    let mut app = common::app(1920, 1020);
    app.insert_resource(railway).insert_resource(game::sound::Speakers::silent());
    watch(&mut app);
    play(&mut app, std::env::temp_dir(), steps);
    app.run();
}

fn look(x: f32, z: f32, size: f32) -> Step {
    act(move |world| {
        let mut rig = world.query::<&mut CameraRig>().single_mut(world).expect("there is a camera");
        rig.jump_to(Vec2::new(x, z), Some(size));
    })
}

fn fleet(world: &mut World) -> &mut Fleet {
    &mut world.resource_mut::<Railway>().into_inner().fleet
}

fn speed(times: u32) -> Step {
    act(move |world| world.resource_mut::<Clock>().set_speed(times))
}

/// Does something so many times, given its number. What it changes is drawn in the frame after it.
fn every_other_frame(times: usize, act_once: impl Fn(&mut World, usize) + Copy + Send + Sync + 'static) -> Vec<Step> {
    (0..times).flat_map(|i| [act(move |world| act_once(world, i)), Step::Frame]).collect()
}

/// The largest station there is, from near to far, and with trips being planned.
fn jihlava() -> (Railway, Vec<Step>) {
    let railway = scenes::jihlava();
    let near = || look(-40.0, -150.0, 190.0);
    let mut steps = vec![pace(), headline()];
    for size in [60.0, 190.0, 320.0, 600.0, 1000.0] {
        steps.extend([look(-40.0, -150.0, size), Wait(1.5)]);
        steps.extend(measure(format!("{size} m high"), vec![Wait(3.0)]));
    }
    steps.extend([near(), Wait(1.5)]);
    for icon in ["362_cd", "754_cd"] {
        let train = railway.fleet.trains().values().find(|t| t.cars()[0].vehicle.icon == icon).expect("it is there");
        let id = train.id();
        steps.extend([Click(railway.fleet.stances_of(train)[0].middle()), Wait(0.2), Tap(KeyCode::KeyJ)]);
        steps.extend(measure(format!("planning for {icon}"), vec![wander(0.0, None)]));
        steps.push(Tap(KeyCode::Escape));
        steps.push(time("  one plan", 60, move |world, i| {
            let i = i as f32;
            let fleet = fleet(world);
            let place = Vec2::new(-40.0 + 60.0 * i.sin(), -150.0 + 60.0 * (i * 0.37).cos());
            if let Some(place) = fleet.network().find(place, 10.0) {
                fleet.plan_trip(id, &Destination::on_track(fleet.network(), place));
            }
        }));
    }
    steps.extend(measure(
        "signals changing",
        every_other_frame(10, |world, i| {
            let control = fleet(world).control_mut();
            let first = *control.network().segments().keys().next().expect("there is track");
            control.mark_occupied(&[first], i % 2 == 0);
        }),
    ));
    steps.push(time("one step of the trains", 4, |world, _| {
        fleet(world).advance(0.02);
    }));
    steps.extend([near(), Step::MoveTo(None), speed(1), Wait(0.5)]);
    steps.extend(measure("a train arriving", vec![Wait(6.0)]));
    steps.push(pace());
    (railway, steps)
}

/// The largest scenario, from near to far, with its trains under way.
fn brno() -> (Railway, Vec<Step>) {
    let (railway, _) = game::scenarios::SCENARIOS.last().expect("there are scenarios").begin();
    let mut steps = vec![pace(), headline(), speed(1)];
    for size in [60.0, 190.0, 420.0, 1000.0, 3000.0] {
        steps.extend([look(-690.0, -930.0, size), Wait(1.5)]);
        steps.extend(measure(format!("{size} m high"), vec![Wait(3.0)]));
    }
    steps.push(time("one step of the trains", 60, |world, _| {
        fleet(world).advance(0.02);
    }));
    steps.extend(measure(
        "laying tracks",
        every_other_frame(10, |world, i| {
            let z = 200.0 + i as f32 * 20.0;
            let (from, to) = (Vec2::new(-2500.0, z), Vec2::new(-2400.0, z));
            let curves = vec![TrackCurve::straight(from, to)];
            fleet(world).edit(|network| {
                network.build(TrackAnchor::free(from), TrackAnchor::free(to), curves, TrackEquipment::default());
            });
        }),
    ));
    steps.push(pace());
    (railway, steps)
}

/// The mouse going to and fro over the tracks, a little in every frame.
fn wander(turn: f32, until: Option<Instant>) -> Step {
    then(move |_| {
        let until = until.unwrap_or_else(|| Instant::now() + Duration::from_secs(2));
        if Instant::now() >= until {
            return Vec::new();
        }
        let place = Vec2::new(-40.0 + 60.0 * turn.sin(), -150.0 + 60.0 * (turn * 0.37).cos());
        vec![Point(place), wander(turn + 0.13, Some(until))]
    })
}

/// Ten electrified tracks of 1.2 km, straight in the middle and with bends towards both ends, and what
/// building there takes.
fn station() -> (Railway, Vec<Step>) {
    fn view(name: &str, size: f32) -> Vec<Step> {
        let mut steps = vec![look(0.0, 0.0, size), Wait(0.8)];
        steps.extend(measure(name, vec![Wait(1.5)]));
        steps
    }
    fn with_msaa(msaa: Msaa) -> [Step; 2] {
        let set = act(move |world| {
            let camera = world.query_filtered::<Entity, With<CameraRig>>().single(world).expect("there is a camera");
            world.entity_mut(camera).insert(msaa);
        });
        // Its shaders have to be made.
        [set, Wait(2.0)]
    }
    fn show_ground(is_seen: bool) -> Step {
        act(move |world| {
            for (name, mut seen) in world.query::<(&Name, &mut Visibility)>().iter_mut(world) {
                if name.as_str() == "Ground" {
                    *seen = if is_seen { Visibility::Inherited } else { Visibility::Hidden };
                }
            }
        })
    }
    const USUAL: f32 = 90.0;
    let mut steps = vec![headline()];
    steps.extend(view("empty map", USUAL));
    steps.push(act(|world| fleet(world).edit(build_station)));
    steps.push(Wait(0.5));
    steps.extend(view("station", USUAL));
    steps.extend(view("station, zoomed out", 1000.0));
    steps.extend(view("station, zoomed in", 20.0));
    steps.extend(with_msaa(Msaa::Off));
    steps.extend(view("station, no MSAA", USUAL));
    steps.extend(with_msaa(Msaa::Sample4));
    steps.push(show_ground(false));
    steps.extend(view("station, no ground", USUAL));
    steps.push(show_ground(true));
    for (key, name) in [(KeyCode::KeyT, "laying, still mouse"), (KeyCode::KeyX, "removing, still mouse")] {
        steps.extend([Tap(key), Point(Vec2::new(10.0, 0.0)), Wait(0.4)]);
        steps.extend(measure(name, vec![Wait(1.5)]));
    }
    steps.extend(redraws("still mouse over a tool"));
    steps.push(Tap(KeyCode::Escape));
    steps.extend(redraws("nothing happening"));
    // Then it wakes only for the clock.
    steps.push(act(|world| world.resource_mut::<Clock>().set_speed(1)));
    steps.extend(redraws("nothing happening, time goes on"));
    steps.push(act(|world| world.resource_mut::<Clock>().set_speed(0)));
    // Standing trains, one of them selected, and the list of vehicles.
    steps.push(then(|world| {
        let fleet = fleet(world);
        let at = fleet.network().find(Vec2::new(10.0, 0.0), 5.0).expect("there is track");
        let train = fleet.place(at, true, &[&ESO_CESKE_DRAHY, &BPEE]).expect("there is room");
        vec![Click(fleet.stances_of(fleet.train(train))[0].middle()), Tap(KeyCode::KeyF)]
    }));
    steps.extend(redraws("windows open"));
    steps.extend(measure(
        "laying tracks",
        every_other_frame(10, |world, i| {
            let z = 200.0 + i as f32 * 20.0;
            let (from, to) = (Vec2::new(-900.0, z), Vec2::new(-800.0, z));
            let curves = vec![TrackCurve::straight(from, to)];
            fleet(world).edit(|network| {
                network.build(TrackAnchor::free(from), TrackAnchor::free(to), curves, TrackEquipment::default());
            });
        }),
    ));
    steps.extend(measure(
        "planting trees, 50 m wide",
        every_other_frame(10, |world, i| {
            fleet(world).edit(|network| {
                let plants = plan_many(network, &[], None, Vec2::new(-700.0 + i as f32 * 60.0, 420.0), 50.0);
                network.change_plants(&plants, &[], i > 0);
            });
        }),
    ));
    (Railway::default(), steps)
}

fn build_station(network: &mut TrackNetwork) {
    let track = |i: i32| {
        let (mut at, mut heading) = (Vec2::new(-600.0, (i - 5) as f32 * 6.0), 0.0);
        let piece = |k| {
            let curvature = match k {
                1 | 9 => 1.0 / 900.0,
                2 | 10 => -1.0 / 900.0,
                _ => 0.0,
            };
            let curve = TrackCurve::new(at, heading, 100.0, curvature);
            (at, heading) = (curve.end(), curve.end_heading());
            curve
        };
        let curves: Vec<_> = (0..12).map(piece).collect();
        TrackJob { start: TrackAnchor::free(curves[0].start), end: TrackAnchor::free(at), curves }
    };
    let jobs: Vec<_> = (0..10).map(track).collect();
    network.build_all(&jobs, TrackEquipment::wired(Catenary::Ac25kV).with_etcs());
}

/// The shots of a film while a train runs through a station and woods. What stutters shows in the
/// slowest frames, not in the average.
fn film() -> (Railway, Vec<Step>) {
    // Two tracks across the map, eight more in the station.
    let mut railway = build(|network| {
        let equipment = TrackEquipment::wired(Catenary::Ac25kV).with_etcs();
        for i in 0..10 {
            let (reach, z) = if i < 2 { (1900.0, i as f32 * -10.0) } else { (500.0, i as f32 * 6.0) };
            let start = |k: i32| Vec2::new(-reach + k as f32 * 100.0, z);
            let count = (reach / 50.0) as i32;
            let pieces = (0..count).map(|k| TrackCurve::new(start(k), 0.0, 100.0, 0.0)).collect();
            network.build(TrackAnchor::free(start(0)), TrackAnchor::free(start(count)), pieces, equipment);
        }
        let modern = PlatformWish { style: StationStyle::Modern, has_roof: true, width: None };
        platform(network, (-150.0, 0.0), (150.0, 0.0), -3.0, modern);
        building(network, (0.0, -30.0), BuildingKind::Town);
    });
    let train = place(&mut railway, (-1500.0, 0.0), true, &[&ESO_CESKE_DRAHY, &BPEE, &BPEE, &BPEE, &BPEE]);
    let target = railway.network().find(Vec2::new(1850.0, 0.0), 2.0).expect("there is track");
    let target = Destination::on_track(railway.network(), target);
    let plan = railway.fleet.send(train, &target);
    assert!(plan.is_valid(), "{:?}", plan.problem);

    let mut steps = vec![headline(), speed(10), Wait(3.0), speed(1), Wait(0.4)];
    steps.extend(measure("from above", vec![Wait(1.5)]));
    // The first film needs shaders of its own.
    steps.extend([act(move |world| world.resource_mut::<Film>().start(train)), Wait(4.0)]);
    for shot in [Shot::Cab, Shot::Chase, Shot::Side, Shot::Trackside, Shot::Drone] {
        let cut = act(move |world| world.resource_mut::<Film>().show(shot));
        steps.extend(measure(format!("  cut to {shot:?}"), vec![cut, Wait(0.4)]));
        steps.extend(measure(format!("{shot:?}"), vec![Wait(1.5)]));
    }
    steps.push(act(move |world| {
        println!("the train went {:.0} km/h", fleet(world).train(train).speed() * 3.6);
    }));
    (railway, steps)
}
