//! How bodies lean on their springs while trains speed up and brake, and swing when they stop. Only
//! films are near enough to show it.

use crate::clock::Clock;
use crate::film::Film;
use crate::railway::Railway;
use bevy::prelude::*;
use sim::trains::{Car, Train};
use std::collections::{HashMap, HashSet, VecDeque};
use std::f32::consts::TAU;

/// Swings per second, and how soon they fade: 0 is never, 1 without swinging at all.
const PACE: f32 = 1.1;
const FADING: f32 = 0.18;
/// Seconds from one vehicle to the next, as couplers have some play.
const DELAY: f32 = 0.09;
/// Metres that the ends of a body rise or sink, and that it slides on its bogies, for every m/s². More
/// than real ones do, to be seen.
const LEAN: f32 = 0.13;
const SLIDE: f32 = 0.08;
/// Height that bodies lean around.
const AXIS: f32 = 1.0;
/// Radians that a driver's head nods, and metres that it moves, for every m/s².
const NOD: f32 = 0.022;
const DUCK: f32 = 0.06;
/// Whatever happens, nobody is thrown about by more than this, in m/s².
const MOST: f32 = 2.0;
/// Swings are worked out in steps no longer than this, in seconds.
const STEP: f32 = 1.0 / 120.0;

/// Runs once all trains have moved. Afterwards everybody knows how much they sway.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SwaySystems;

/// What the vehicles feel of their trains' speeding up, while a film runs.
#[derive(Resource, Debug, Default)]
pub struct Sway {
    /// By the numbers of the trains.
    trains: HashMap<i32, Pull>,
    /// By the numbers of the vehicles.
    cars: HashMap<i32, Spring>,
}

/// How a train sped up lately.
#[derive(Debug)]
struct Pull {
    speed: f32,
    /// Seconds ago that each part of it began, and the m/s² since then. Latest first.
    parts: VecDeque<(f32, f32)>,
}

impl Pull {
    fn new(speed: f32) -> Self {
        Self { speed, parts: VecDeque::from([(0.0, 0.0)]) }
    }

    /// Remembers what it has to for a train of so many vehicles.
    fn pass(&mut self, speed: f32, seconds: f32, cars: usize) {
        let pull = ((speed - self.speed) / seconds).clamp(-MOST, MOST);
        self.speed = speed;
        self.parts.iter_mut().for_each(|part| part.0 += seconds);
        self.parts.push_front((seconds, pull));
        let longest = cars as f32 * DELAY + seconds;
        while self.parts.len() > 1 && self.parts[self.parts.len() - 2].0 > longest {
            self.parts.pop_back();
        }
    }

    /// In m/s², so many seconds ago.
    fn at(&self, ago: f32) -> f32 {
        let part = self.parts.iter().find(|part| part.0 >= ago);
        part.or(self.parts.back()).map_or(0.0, |part| part.1)
    }
}

/// Follows what pulls at it, but swings.
#[derive(Clone, Copy, Debug, Default)]
struct Spring {
    felt: f32,
    change: f32,
}

impl Spring {
    fn pass(&mut self, seconds: f32, pull: impl Fn(f32) -> f32) {
        let steps = (seconds / STEP).ceil().max(1.0);
        let step = seconds / steps;
        let pace = PACE * TAU;
        for i in 0..steps as u32 {
            let ago = seconds - (i as f32 + 0.5) * step;
            self.change += (pace * pace * (pull(ago) - self.felt) - 2.0 * FADING * pace * self.change) * step;
            self.felt += self.change * step;
        }
    }
}

impl Sway {
    /// Where a body is from where it would be at rest, seen from the vehicle's own front.
    pub fn of(&self, train: &Train, car: &Car) -> Transform {
        let felt = self.felt(car) * if car.is_turned == train.is_reversed() { 1.0 } else { -1.0 };
        let turn = Quat::from_rotation_x(LEAN * felt / (car.vehicle.length / 2.0));
        let axis = Vec3::Y * AXIS;
        Transform { translation: axis - turn * axis + Vec3::Z * SLIDE * felt, rotation: turn, ..default() }
    }

    /// The same for the head of somebody in that vehicle who looks ahead.
    pub fn of_head(&self, car: &Car) -> Transform {
        let felt = self.felt(car);
        Transform::from_xyz(0.0, 0.0, DUCK * felt).with_rotation(Quat::from_rotation_x(NOD * felt))
    }

    /// In m/s², less than nothing while braking.
    fn felt(&self, car: &Car) -> f32 {
        self.cars.get(&car.id).map_or(0.0, |spring| spring.felt)
    }

    fn pass<'a>(&mut self, trains: impl Iterator<Item = &'a Train>, seconds: f32) {
        let mut present = (HashSet::new(), HashSet::new());
        for train in trains {
            let pull = self.trains.entry(train.id()).or_insert_with(|| Pull::new(train.speed()));
            pull.pass(train.speed(), seconds, train.cars().len());
            present.0.insert(train.id());
            for (i, car) in train.cars().iter().enumerate() {
                let behind = if train.is_reversed() { train.cars().len() - 1 - i } else { i };
                let delay = behind as f32 * DELAY;
                self.cars.entry(car.id).or_default().pass(seconds, |ago| pull.at(ago + delay));
                present.1.insert(car.id);
            }
        }
        self.trains.retain(|id, _| present.0.contains(id));
        self.cars.retain(|id, _| present.1.contains(id));
    }
}

pub fn feel(
    railway: Res<Railway>,
    clock: Res<Clock>,
    film: Res<Film>,
    time: Res<Time<Real>>,
    mut game: Local<Option<u64>>,
    mut sway: ResMut<Sway>,
) {
    let now = railway.network_version().0;
    // In another game the same numbers belong to other vehicles.
    if !film.is_on() || game.replace(now) != Some(now) {
        if !sway.cars.is_empty() {
            *sway = Sway::default();
        }
        return;
    }
    let seconds = time.delta_secs().min(crate::clock::LONGEST_FRAME) * clock.speed() as f32;
    if seconds > 0.0 {
        sway.pass(railway.fleet.trains().values(), seconds);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    /// What the first and the fifth vehicle feel in every frame of a stop from 10 m/s with 0.7 m/s².
    fn stop() -> Vec<[f32; 2]> {
        let mut pull = Pull::new(10.0);
        let mut springs = [Spring::default(); 2];
        let mut speed = 10.0_f32;
        let mut felt = Vec::new();
        for _ in 0..(25.0 / FRAME) as u32 {
            speed = (speed - 0.7 * FRAME).max(0.0);
            pull.pass(speed, FRAME, 5);
            for (spring, delay) in springs.iter_mut().zip([0.0, 4.0 * DELAY]) {
                spring.pass(FRAME, |ago| pull.at(ago + delay));
            }
            felt.push(springs.map(|spring| spring.felt));
        }
        felt
    }

    #[test]
    fn bodies_swing_back_when_a_train_stops() {
        let felt = stop();
        let stands = (10.0 / 0.7 / FRAME) as usize;
        let before = felt[stands - 10][0];
        assert!((before + 0.7).abs() < 0.03, "they lean forward while it brakes ({before})");
        let back = felt[stands..].iter().map(|cars| cars[0]).fold(0.0, f32::max);
        assert!((0.25..0.6).contains(&back), "then swing past the middle ({back})");
        assert!(felt[felt.len() - 60..].iter().all(|cars| cars[0].abs() < 0.01), "and settle");
    }

    #[test]
    fn it_goes_through_the_train() {
        let felt = stop();
        let highest = |car: usize| (0..felt.len()).max_by(|a, b| felt[*a][car].total_cmp(&felt[*b][car])).unwrap();
        let later = (highest(1) - highest(0)) as f32 * FRAME;
        assert!((later - 4.0 * DELAY).abs() < 2.0 * FRAME, "{later} s");
    }

    #[test]
    fn long_frames_change_little() {
        let run = |frame: f32| {
            let mut pull = Pull::new(0.0);
            let mut spring = Spring::default();
            for i in 1..=(1.2 / frame).round() as u32 {
                pull.pass(0.5 * i as f32 * frame, frame, 1);
                spring.pass(frame, |ago| pull.at(ago));
            }
            spring.felt
        };
        assert!((run(0.4) - run(FRAME)).abs() < 0.02, "{} and {}", run(0.4), run(FRAME));
    }
}
