//! Lets trains wait for more important ones that need the same track soon.

use super::{Categories, Fleet, Role, Timetable, Train, Trip, VehicleKind};
use std::collections::{HashMap, HashSet};

/// Seconds between a train that has cleared some track and a more important one that comes there.
const SPARE: f32 = 60.0;
/// The same if the train stays there.
const STAYS: f32 = 180.0;
// Metres per second squared, to guess how long a train takes to gain speed.
const GAIN: f32 = 0.5;
const KMH_PER_MS: f32 = 3.6;

/// When a train comes to some track and when it has left it, in seconds from now.
struct Passing {
    segment_id: i32,
    comes: f32,
    leaves: f32,
}

impl Fleet {
    pub fn categories(&self) -> &Categories {
        &self.categories
    }

    /// Changes the list of categories in place, other than by taking one away.
    pub fn change_categories<T>(&mut self, change: impl FnOnce(&mut Categories) -> T) -> T {
        change(&mut self.categories)
    }

    /// Takes a category away. Its trains go by what they are again. False if it has to stay.
    pub fn remove_category(&mut self, id: i32) -> bool {
        let is_gone = self.categories.remove(id);
        if is_gone {
            for train in self.trains_mut().filter(|train| train.category == Some(id)) {
                train.category = None;
            }
            let usual = self.categories.of_role(Role::Passenger);
            for timetable in self.timetables.values_mut().filter(|timetable| timetable.category == id) {
                timetable.category = usual;
            }
        }
        is_gone
    }

    /// Gives a train a category, or lets it go by what it is.
    pub fn set_category(&mut self, id: i32, category: Option<i32>) {
        self.train_mut(id).category = category.filter(|category| self.categories.get(*category).is_some());
    }

    /// The category of a train while it does not shunt: that of its timetable, or its own.
    pub fn category_of(&self, train: &Train) -> i32 {
        let given = self.run_of(train).map(|(timetable, ..)| timetable.category).or(train.category);
        given.unwrap_or_else(|| self.categories.of_role(role_of(train)))
    }

    /// What a train is called: by its timetable, or by its category if the player has given it one.
    pub fn name_of(&self, train: &Train) -> String {
        if let Some((timetable, ..)) = self.run_of(train) {
            return self.name_of_timetable(timetable);
        }
        let category = train.category.filter(|_| train.is_powered()).and_then(|id| self.categories.get(id));
        category.map_or_else(|| train.name(), |category| format!("{} {}", category.name, train.id))
    }

    /// Such as R 660.
    pub fn name_of_timetable(&self, timetable: &Timetable) -> String {
        let category = self.categories.get(timetable.category).map_or("?", |category| &category.name);
        format!("{category} {}", timetable.number)
    }

    /// Smaller for those that go first: by category, then the faster ones, then those with more delay in minutes
    /// (SŽ D1, article 285). Shunting is all alike.
    pub(super) fn importance(&self, train: &Train, is_shunting: bool) -> (usize, i32, i64) {
        if is_shunting {
            (self.categories.rank(self.categories.of_role(Role::Shunting)), 0, 0)
        } else {
            (self.categories.rank(self.category_of(train)), -train.top_speed(), -self.delay_of(train).unwrap_or(0) / 60)
        }
    }

    /// A more important train that needs track on this part of a trip's path before it would be clear again, if there
    /// is one to wait for.
    pub(super) fn find_preferred(
        &self,
        train: &Train,
        trip: &Trip,
        (from, to): (usize, usize),
        is_shunting: bool,
    ) -> Option<i32> {
        let own = self.importance(train, is_shunting);
        let mut preferred = self
            .trains()
            .values()
            .filter_map(|other| Some((other, other.trip.as_ref().filter(|trip| !trip.is_cancelled)?)))
            // One that waits for something else may wait for this very train.
            .filter(|(other, trip)| other.speed > 0.0 || trip.problem.is_none() || trip.gives_way)
            .filter(|(other, trip)| other.id != train.id && self.importance(other, trip.is_shunting) < own)
            .peekable();
        preferred.peek()?;

        let here: HashSet<i32> = train.segments().chain(self.control().fouled_by(train.id)).collect();
        let wanted: HashMap<i32, f32> = self.passings(train, trip)[from..=to]
            .iter()
            .filter(|passing| !here.contains(&passing.segment_id))
            .map(|passing| (passing.segment_id, passing.leaves))
            .collect();
        preferred
            .filter(|(_, trip)| {
                // It gets out of the way by going on.
                !trip.path.iter().any(|travel| here.contains(&travel.segment_id))
                    && trip.path.iter().any(|travel| wanted.contains_key(&travel.segment_id))
            })
            .find(|(other, trip)| {
                let is_too_late = |p: &Passing| wanted.get(&p.segment_id).is_some_and(|leaves| p.comes < *leaves);
                self.passings(other, trip).iter().any(is_too_late)
            })
            .map(|(other, _)| other.id)
    }

    /// When a train comes to each segment of its path and leaves it, if nothing stops it.
    fn passings(&self, train: &Train, trip: &Trip) -> Vec<Passing> {
        let shunting = self.shunting_part(trip);
        let speed_on = |i: usize| {
            let limits = [self.control().speed_on(trip.path[i]), train.line_speed];
            let shunts = shunting.is_some_and(|from| i >= from).then(|| train.shunting_speed());
            let limits = limits.into_iter().filter(|limit| *limit > 0).chain(shunts);
            limits.fold(train.top_speed(), i32::min) as f32 / KMH_PER_MS
        };
        // Metres and seconds until its leading end is at the end of each.
        let mut ends: Vec<(f32, f32)> = Vec::new();
        let mut metres = -train.front;
        let mut seconds = (speed_on(0) - train.speed).max(0.0) / (2.0 * GAIN);
        for (i, travel) in trip.path.iter().enumerate() {
            let to = if i + 1 == trip.path.len() { trip.stop } else { self.length_of(*travel) };
            let gone = metres.max(0.0);
            metres += to;
            seconds += (metres - gone).max(0.0) / speed_on(i);
            ends.push((metres, seconds));
        }
        let passing = |(i, travel): (usize, &crate::tracks::TrackTravel)| {
            let cleared = ends[i].0 + train.length();
            let leaves = ends[i..].iter().find(|(metres, _)| *metres >= cleared).map(|(_, seconds)| seconds + SPARE);
            Passing {
                segment_id: travel.segment_id,
                comes: if i == 0 { 0.0 } else { ends[i - 1].1 },
                leaves: leaves.unwrap_or(seconds + STAYS),
            }
        };
        trip.path.iter().enumerate().map(passing).collect()
    }
}

/// What a train is by its vehicles.
pub(super) fn role_of(train: &Train) -> Role {
    let is_engine = |kind: VehicleKind| matches!(kind, VehicleKind::Electric | VehicleKind::Diesel);
    if train.vehicles().any(|vehicle| vehicle.kind == VehicleKind::Freight) {
        Role::Freight
    } else if train.vehicles().all(|vehicle| is_engine(vehicle.kind)) {
        Role::Engine
    } else {
        Role::Passenger
    }
}
