//! Steps for the simulated player that measure how fast the game is.

use super::player::{Step, act};
use bevy::prelude::*;
use std::time::Instant;

/// How long each frame took, in milliseconds, since this was last cleared.
#[derive(Resource)]
struct Frames {
    last: Instant,
    took: Vec<f32>,
}

pub fn watch(app: &mut App) {
    app.insert_resource(Frames { last: Instant::now(), took: Vec::new() }).add_systems(PreUpdate, count);
}

fn count(mut frames: ResMut<Frames>) {
    let now = Instant::now();
    let took = (now - frames.last).as_secs_f32() * 1000.0;
    frames.last = now;
    frames.took.push(took);
}

pub fn headline() -> Step {
    act(|_| println!("{:<28}{:>6}{:>7}{:>9}{:>8}", "case", "fps", "p50", "p99 ms", "worst"))
}

/// Measures all that happens during some steps.
pub fn measure(name: impl Into<String>, during: Vec<Step>) -> Vec<Step> {
    let name = name.into();
    let mut steps = vec![act(|world| world.resource_mut::<Frames>().took.clear())];
    steps.extend(during);
    steps.push(act(move |world| {
        let mut took = std::mem::take(&mut world.resource_mut::<Frames>().took);
        // The first frame began before.
        took.remove(0);
        took.sort_by(f32::total_cmp);
        let at = |share: f32| took[((took.len() as f32 * share) as usize).min(took.len() - 1)];
        let fps = took.len() as f32 / took.iter().sum::<f32>() * 1000.0;
        println!("{name:<28}{fps:>6.0}{:>7.1}{:>9.1}{:>8.1}", at(0.5), at(0.99), at(1.0));
    }));
    steps
}

/// How often the screen is drawn in normal play.
pub fn redraws(name: &'static str) -> Vec<Step> {
    // Whatever still moves comes to rest before.
    const REST: f32 = 1.0;
    const SECONDS: f32 = 2.0;
    let report = act(move |world| {
        let took = &world.resource::<Frames>().took;
        // The last frame only ends the sleep.
        let ages = took.iter().rev().scan(0.0, |age, took| {
            *age += took / 1000.0;
            Some(*age)
        });
        let count = ages.take_while(|age| *age < SECONDS).count();
        println!("{name}: {:.0} redraws per second", count as f32 / SECONDS);
    });
    vec![Step::Rest(REST + SECONDS), report]
}

/// How long something takes that is done this many times, given its number.
pub fn time(
    name: &'static str,
    times: usize,
    mut act_once: impl FnMut(&mut World, usize) + Send + Sync + 'static,
) -> Step {
    act(move |world| {
        let took: Vec<_> = (0..times)
            .map(|i| {
                let clock = Instant::now();
                act_once(world, i);
                clock.elapsed().as_secs_f32() * 1000.0
            })
            .collect();
        let worst = took.iter().copied().fold(0.0, f32::max);
        println!("{name}: {:.2} ms, at most {worst:.2} ms", took.iter().sum::<f32>() / times as f32);
    })
}

/// The same work every time, to tell a slower game from a busier computer.
pub fn pace() -> Step {
    act(|_| {
        let clock = Instant::now();
        let sum: f64 = (0..20_000_000).map(|i| f64::from(i).sqrt()).sum();
        println!("pace of the computer: {:.0} ms for the same work ({sum:.0})", clock.elapsed().as_secs_f32() * 1000.0);
    })
}
