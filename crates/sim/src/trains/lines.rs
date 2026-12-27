//! The lines that trains run on by their timetables, with the stations along them.

use super::timetable::{Call, DAY, Timetable};
use super::{Destination, Fleet};
use std::collections::BTreeMap;

/// Metres between two stations if there is no way between them.
const UNKNOWN: f32 = 1000.0;

/// Stations in the order in which trains come through them.
#[derive(Clone, Debug, PartialEq)]
pub struct ServedLine {
    /// Their numbers, and how many metres of track they are from the first one.
    pub stations: Vec<(i32, f32)>,
    /// How many trains a day run on some of it.
    pub trains: i64,
}

impl ServedLine {
    pub fn place_of(&self, station: i32) -> Option<f32> {
        self.stations.iter().find(|(own, _)| *own == station).map(|(_, at)| *at)
    }

    /// Whether all of the other one is a part of it, in either direction.
    fn includes(&self, other: &[i32]) -> bool {
        let own: Vec<i32> = self.stations.iter().map(|(station, _)| *station).collect();
        let back: Vec<i32> = other.iter().rev().copied().collect();
        own.windows(other.len()).any(|part| part == other || part == back)
    }
}

impl Fleet {
    /// All lines that no other one includes, those with the most trains first. It looks for ways, so it takes a while.
    pub fn served_lines(&self) -> Vec<ServedLine> {
        let mut ways: BTreeMap<(i32, i32), Vec<(i32, f32)>> = BTreeMap::new();
        let mut parts: Vec<(Vec<(i32, f32)>, i64)> = Vec::new();
        for timetable in self.timetables.values().filter(|timetable| timetable.find_problem().is_none()) {
            let trains = DAY / timetable.period().min(DAY) * if timetable.goes_back { 2 } else { 1 };
            for part in self.stations_along(timetable, &mut ways) {
                parts.push((part, trains));
            }
        }
        let mut longest: Vec<&Vec<(i32, f32)>> = parts.iter().map(|(part, _)| part).collect();
        longest.sort_by_key(|part| std::cmp::Reverse(part.len()));
        let mut lines: Vec<ServedLine> = Vec::new();
        let numbers = |part: &[(i32, f32)]| part.iter().map(|(station, _)| *station).collect::<Vec<i32>>();
        for part in longest {
            if !lines.iter().any(|line| line.includes(&numbers(part))) {
                lines.push(ServedLine { stations: part.clone(), trains: 0 });
            }
        }
        for line in &mut lines {
            line.trains = parts
                .iter()
                .filter(|(part, _)| part.iter().filter(|(station, _)| line.place_of(*station).is_some()).count() > 1)
                .map(|(_, trains)| trains)
                .sum();
        }
        lines.sort_by_key(|line| std::cmp::Reverse(line.trains));
        lines
    }

    /// The stations a train comes through, in pieces that have none of them twice.
    fn stations_along(
        &self,
        timetable: &Timetable,
        ways: &mut BTreeMap<(i32, i32), Vec<(i32, f32)>>,
    ) -> Vec<Vec<(i32, f32)>> {
        let mut parts = Vec::new();
        let mut part: Vec<(i32, f32)> = vec![(timetable.calls[0].station, 0.0)];
        for pair in timetable.calls.windows(2) {
            let way = ways
                .entry((pair[0].station, pair[1].station))
                .or_insert_with(|| self.stations_between(&pair[0], &pair[1]));
            let mut before = 0.0;
            for (station, at) in way.iter() {
                let mut last = part[part.len() - 1];
                if part.iter().any(|(own, _)| own == station) {
                    last.1 = 0.0;
                    parts.push(std::mem::replace(&mut part, vec![last]));
                }
                part.push((*station, last.1 + at - before));
                before = *at;
            }
        }
        parts.push(part);
        parts.retain(|part| part.len() > 1);
        parts
    }

    /// The named stations on the shortest way between two calls and the last of them, with their distance from the first.
    fn stations_between(&self, from: &Call, to: &Call) -> Vec<(i32, f32)> {
        let any = |call: &Call| Call { platform: None, ..*call };
        let begins: Vec<Destination> = self.places_from(&any(from), 0.0, false);
        let starts = begins.iter().flat_map(|place| place.stops.iter().map(|stop| stop.travel));
        let Some(way) = self.search_goal(starts, &self.places_at(&any(to), 0.0, false), |_| false, f32::INFINITY)
        else {
            return vec![(to.station, UNKNOWN)];
        };
        // Added up in the same order as below, so that it is the same number.
        let whole = way.travels.iter().fold(0.0, |gone, travel| gone + self.length_of(*travel));
        let mut passed: Vec<(i32, f32)> = Vec::new();
        for station in self.control().stations() {
            if station.name.is_none() || [from.station, to.station].contains(&station.id) {
                continue;
            }
            // Where the way enters it and where it leaves it.
            let (mut gone, mut within) = (0.0, None::<(f32, f32)>);
            for travel in &way.travels {
                let length = self.length_of(*travel);
                if station.segments.contains(&travel.segment_id) {
                    within = Some((within.map_or(gone, |(enters, _)| enters), gone + length));
                }
                gone += length;
            }
            // One stop may lie within the limits of a larger station, which a train does not come through then.
            let within = within.filter(|(enters, leaves)| *enters > 0.0 && *leaves < whole);
            passed.extend(within.map(|(enters, leaves)| (station.id, (enters + leaves) / 2.0)));
        }
        passed.sort_by(|a, b| a.1.total_cmp(&b.1));
        passed.push((to.station, whole.max(1.0)));
        passed
    }
}
