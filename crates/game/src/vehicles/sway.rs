//! How bodies swing on their springs when a train comes to a stand. They do not while it only speeds up
//! or slows down. Only films are near enough to show it.

use crate::clock::Clock;
use crate::film::Film;
use crate::railway::Railway;
use crate::settings::Settings;
use bevy::prelude::*;
use sim::trains::{Car, Train};
use std::collections::{HashMap, HashSet, VecDeque};
use std::f32::consts::TAU;

/// Swings per second, and how soon they fade: 0 is never, 1 without swinging at all.
const PACE: f32 = 1.1;
const FADING: f32 = 0.18;
/// How much of the braking that ends is felt as a jolt.
const JOLT: f32 = 0.083;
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

/// What the vehicles feel of their trains' stops, while a film runs.
#[derive(Resource, Debug, Default)]
pub struct Sway {
    /// By the numbers of the trains.
    trains: HashMap<i32, Pull>,
    /// By the numbers of the vehicles.
    cars: HashMap<i32, Spring>,
}

/// How a train stopped lately.
#[derive(Debug)]
struct Pull {
    speed: f32,
    /// How hard it braked in the last moment, in m/s².
    braking: f32,
    /// Seconds ago that it came to a stand, and how hard it was braking until then. Latest first.
    stops: VecDeque<(f32, f32)>,
}

impl Pull {
    fn new(speed: f32) -> Self {
        Self { speed, braking: 0.0, stops: VecDeque::new() }
    }

    /// Remembers what it has to for a train of so many vehicles.
    fn pass(&mut self, speed: f32, seconds: f32, cars: usize) {
        let longest = cars as f32 * DELAY;
        self.stops.retain(|(ago, _)| *ago <= longest);
        self.stops.iter_mut().for_each(|(ago, _)| *ago += seconds);
        let braking = ((self.speed - speed) / seconds).clamp(0.0, MOST);
        if speed == 0.0 && self.speed > 0.0 {
            // It may have stood for a part of this moment already.
            let braking = braking.max(self.braking);
            let ago = seconds - (self.speed / braking).min(seconds);
            self.stops.push_front((ago, braking));
        }
        (self.speed, self.braking) = (speed, braking);
    }

    /// The jolt that reached a vehicle in the last moment, if one did: seconds ago, and how hard.
    fn jolt(&self, delay: f32, seconds: f32) -> Option<(f32, f32)> {
        let since = self.stops.iter().map(|(ago, braking)| (ago - delay, *braking));
        since.into_iter().find(|(ago, _)| (0.0..seconds).contains(ago))
    }
}

/// Rests until it is given a jolt, and then swings.
#[derive(Clone, Copy, Debug, Default)]
struct Spring {
    felt: f32,
    change: f32,
}

impl Spring {
    fn pass(&mut self, seconds: f32, jolt: Option<(f32, f32)>) {
        let Some((ago, braking)) = jolt else {
            return self.swing(seconds);
        };
        self.swing(seconds - ago);
        self.change += JOLT * braking * PACE * TAU;
        self.swing(ago);
    }

    fn swing(&mut self, seconds: f32) {
        let steps = (seconds / STEP).ceil().max(1.0);
        let step = seconds / steps;
        let pace = PACE * TAU;
        for _ in 0..steps as u32 {
            self.change -= (pace * pace * self.felt + 2.0 * FADING * pace * self.change) * step;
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

    /// In m/s², more than nothing when it is thrown back.
    fn felt(&self, car: &Car) -> f32 {
        self.cars.get(&car.id).map_or(0.0, |spring| spring.felt)
    }

    /// `strength` is how much of the usual jolt is felt.
    fn pass<'a>(&mut self, trains: impl Iterator<Item = &'a Train>, seconds: f32, strength: f32) {
        let mut present = (HashSet::new(), HashSet::new());
        for train in trains {
            let pull = self.trains.entry(train.id()).or_insert_with(|| Pull::new(train.speed()));
            pull.pass(train.speed(), seconds, train.cars().len());
            present.0.insert(train.id());
            for (i, car) in train.cars().iter().enumerate() {
                let behind = if train.is_reversed() { train.cars().len() - 1 - i } else { i };
                let delay = behind as f32 * DELAY;
                let jolt = pull.jolt(delay, seconds).map(|(ago, braking)| (ago, braking * strength));
                self.cars.entry(car.id).or_default().pass(seconds, jolt);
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
    settings: Res<Settings>,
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
        sway.pass(railway.fleet.trains().values(), seconds, settings.jolt());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    /// What the first and the fifth vehicle feel in every frame while a train brakes from 10 m/s with 0.7 m/s² to a
    /// lower speed, and then keeps it.
    fn brake_to(least: f32, frame: f32) -> Vec<[f32; 2]> {
        let mut pull = Pull::new(10.0);
        let mut springs = [Spring::default(); 2];
        let mut speed = 10.0_f32;
        let mut felt = Vec::new();
        for _ in 0..(25.0 / frame) as u32 {
            speed = (speed - 0.7 * frame).max(least);
            pull.pass(speed, frame, 5);
            for (spring, delay) in springs.iter_mut().zip([0.0, 4.0 * DELAY]) {
                spring.pass(frame, pull.jolt(delay, frame));
            }
            felt.push(springs.map(|spring| spring.felt));
        }
        felt
    }

    #[test]
    fn bodies_swing_when_a_train_stops() {
        let felt = brake_to(0.0, FRAME);
        let stands = (10.0 / 0.7 / FRAME) as usize;
        assert!(felt[..stands - 1].iter().all(|cars| *cars == [0.0; 2]), "they rest while it brakes");
        let back = felt[stands..].iter().map(|cars| cars[0]).fold(0.0, f32::max);
        assert!((0.033..0.06).contains(&back), "then they are thrown back ({back})");
        assert!(felt[felt.len() - 60..].iter().all(|cars| cars[0].abs() < 0.01), "and settle");
    }

    #[test]
    fn nothing_swings_when_a_train_only_brakes() {
        assert!(brake_to(3.0, FRAME).iter().all(|cars| *cars == [0.0; 2]));
        let mut pull = Pull::new(0.0);
        for i in 1..200 {
            pull.pass(i as f32 * 0.01, FRAME, 1);
            assert_eq!(pull.jolt(0.0, FRAME), None, "nor when it sets off");
        }
    }

    #[test]
    fn it_goes_through_the_train() {
        let felt = brake_to(0.0, FRAME);
        let highest = |car: usize| (0..felt.len()).max_by(|a, b| felt[*a][car].total_cmp(&felt[*b][car])).unwrap();
        let later = (highest(1) - highest(0)) as f32 * FRAME;
        assert!((later - 4.0 * DELAY).abs() < 2.0 * FRAME, "{later} s");
    }

    #[test]
    fn long_frames_change_little() {
        let at = |frame: f32, car: usize| brake_to(0.0, frame)[(14.8 / frame).round() as usize - 1][car];
        for car in [0, 1] {
            let (long, short) = (at(0.4, car), at(FRAME, car));
            assert!((long - short).abs() < 0.005 && short.abs() > 0.003, "{long} and {short}");
        }
    }
}
