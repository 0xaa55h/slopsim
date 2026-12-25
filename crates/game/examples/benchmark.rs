//! Measures the largest station there is with the frame rate uncapped, from near to far:
//! cargo run --example benchmark

#[allow(dead_code, reason = "each example uses other parts of it")]
mod common;

use bevy::prelude::*;
use game::camera_rig::CameraRig;
use std::time::{Duration, Instant};

const SIZES: [f32; 5] = [60.0, 190.0, 320.0, 600.0, 1000.0];
const SETTLE: Duration = Duration::from_millis(1500);
const MEASURE: Duration = Duration::from_secs(3);

struct Measuring {
    started: Instant,
    case: usize,
    since: Instant,
    last: Instant,
    frames: u32,
    worst: Duration,
}

fn main() {
    let started = Instant::now();
    let mut app = common::app(1920, 1020);
    app.insert_resource(common::scenes::jihlava());
    pace();
    println!("{:<12}{:>7}{:>10}", "case", "fps", "worst ms");
    let mut state = None;
    app.add_systems(
        First,
        move |rig: Single<&mut CameraRig>, things: Query<(), With<Mesh3d>>, exit: MessageWriter<AppExit>| {
            measure(started, &mut state, rig, things, exit);
        },
    );
    app.run();
    pace();
}

fn measure(
    started: Instant,
    state: &mut Option<Measuring>,
    mut rig: Single<&mut CameraRig>,
    things: Query<(), With<Mesh3d>>,
    mut exit: MessageWriter<AppExit>,
) {
    let now = Instant::now();
    let look = |rig: &mut CameraRig, case: usize| rig.jump_to(Vec2::new(-40.0, -150.0), Some(SIZES[case]));
    let Some(state) = state else {
        look(&mut rig, 0);
        *state =
            Some(Measuring { started: now, case: 0, since: now + SETTLE, last: now, frames: 0, worst: Duration::ZERO });
        return;
    };
    if state.frames == 0 && state.case == 0 && now >= state.since {
        println!(
            "first frame after {:?}, second {:?} later, {} things",
            state.started - started,
            state.last - state.started,
            things.iter().len()
        );
    }
    if now >= state.since {
        if state.frames > 0 {
            state.worst = state.worst.max(now - state.last);
        }
        state.frames += 1;
    }
    state.last = now;
    if now < state.since + MEASURE {
        return;
    }
    let seconds = (now - state.since).as_secs_f32();
    let name = format!("{} m high", SIZES[state.case]);
    println!("{name:<12}{:>7.0}{:>10.1}", (state.frames - 1) as f32 / seconds, state.worst.as_secs_f32() * 1000.0);
    (state.case, state.frames, state.worst, state.since) = (state.case + 1, 0, Duration::ZERO, now + SETTLE);
    if state.case == SIZES.len() {
        exit.write(AppExit::Success);
    } else {
        look(&mut rig, state.case);
    }
}

/// The same work every time, to tell a slower game from a busier computer.
fn pace() {
    let clock = Instant::now();
    let sum: f64 = (0..20_000_000).map(|i| f64::from(i).sqrt()).sum();
    println!("pace of the computer: {:?} for the same work ({sum:.0})", clock.elapsed());
}
