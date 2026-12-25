//! Measures the shots of a film while a train runs through a station and woods. What stutters shows in
//! the slowest frames, not in the average:
//! cargo run --release --example film_benchmark

#[allow(dead_code, reason = "each example uses other parts of it")]
mod common;

use bevy::prelude::*;
use common::scenes::{build, building, place, platform};
use game::clock::Clock;
use game::film::{Film, Shot};
use game::railway::Railway;
use sim::stations::{BuildingKind, PlatformWish, StationStyle};
use sim::tracks::{Catenary, TrackAnchor, TrackCurve, TrackEquipment};
use sim::trains::{BPEE, Destination, ESO_CESKE_DRAHY};
use std::time::Instant;

/// None is the view from above.
const CASES: [Option<Shot>; 6] =
    [None, Some(Shot::Cab), Some(Shot::Chase), Some(Shot::Side), Some(Shot::Trackside), Some(Shot::Drone)];
/// Seconds until everything has been drawn once, for the train to get going, for all shaders of a film,
/// after each cut, and of measuring.
const FIRST_WAIT: f32 = 3.0;
const RUN_UP: f32 = 3.0;
const FIRST_FILM: f32 = 4.0;
const CUT: f32 = 0.4;
const MEASURE: f32 = 1.5;

struct Measuring {
    case: usize,
    /// When what is going on now began.
    since: Instant,
    last: Instant,
    /// How long the frames took, in milliseconds.
    frames: Vec<f32>,
    /// The slowest frame of the cut itself.
    cut: f32,
}

fn main() {
    let (railway, train) = station();
    let mut app = common::app(1920, 1020);
    app.insert_resource(railway).insert_resource(Clock::default());
    let now = Instant::now();
    let mut state = Measuring { case: 0, since: now, last: now, frames: Vec::new(), cut: 0.0 };
    println!("{:<12}{:>6}{:>7}{:>9}{:>8}{:>6}{:>9}", "shot", "fps", "p50", "p99 ms", "worst", "km/h", "cut ms");
    app.add_systems(First, move |world: &mut World| measure(world, &mut state, train));
    app.run();
}

/// Two tracks across the map, eight more in the station.
fn station() -> (Railway, i32) {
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
    (railway, train)
}

fn measure(world: &mut World, state: &mut Measuring, train: i32) {
    let now = Instant::now();
    let frame = (now - state.last).as_secs_f32() * 1000.0;
    state.last = now;
    let passed = (now - state.since).as_secs_f32();
    let wait = match state.case {
        0 => {
            let is_running_up = passed > FIRST_WAIT && passed < FIRST_WAIT + RUN_UP;
            world.resource_mut::<Clock>().set_speed(if is_running_up { 10 } else { 1 });
            FIRST_WAIT + RUN_UP + CUT
        }
        1 => FIRST_FILM,
        _ => CUT,
    };
    if passed < wait {
        // The first frame still shows what was before.
        if passed > 0.0 {
            state.cut = state.cut.max(frame);
        }
        return;
    }
    state.frames.push(frame);
    if passed < wait + MEASURE {
        return;
    }
    report(world, state, train);
    state.case += 1;
    (state.since, state.cut) = (now, 0.0);
    state.frames.clear();
    let mut film = world.resource_mut::<Film>();
    match CASES.get(state.case) {
        Some(Some(shot)) => {
            if !film.is_on() {
                film.start(train);
            }
            film.show(*shot);
        }
        _ => {
            world.write_message(AppExit::Success);
        }
    }
}

fn report(world: &World, state: &mut Measuring, train: i32) {
    let frames = &mut state.frames;
    frames.sort_by(f32::total_cmp);
    let count = frames.len();
    let at = |share: f32| frames[((count as f32 * share) as usize).min(count - 1)];
    let name = CASES[state.case].map_or("from above".into(), |shot| format!("{shot:?}"));
    let fps = count as f32 / frames.iter().sum::<f32>() * 1000.0;
    let speed = world.resource::<Railway>().fleet.train(train).speed() * 3.6;
    let (middle, slow, worst) = (at(0.5), at(0.99), at(1.0));
    println!("{name:<12}{fps:>6.0}{middle:>7.1}{slow:>9.1}{worst:>8.1}{speed:>6.0}{:>9.1}", state.cut);
}
