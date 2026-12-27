//! Remembers when trains really came and went, to compare it with their timetables.

use super::Fleet;
use serde::{Deserialize, Serialize};

/// Seconds after which it is forgotten.
const REMEMBERED_FOR: i64 = 24 * 3600;

/// A stop a train of a timetable has made. Times are in seconds of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct PassedStop {
    /// Which call of the turn it was.
    pub call: usize,
    /// Kept as well, since the timetable can be changed later.
    pub station: i32,
    pub arrived: i64,
    /// When it began to move again. None while it stands there, and after its last stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<i64>,
}

/// All that is remembered of one train of a timetable.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Passage {
    pub timetable: i32,
    pub turn: i64,
    pub stops: Vec<PassedStop>,
}

impl Fleet {
    /// The stops that trains of a timetable have made within the last day, by their turns.
    pub fn passages_of(&self, timetable: i32) -> impl Iterator<Item = (i64, &[PassedStop])> {
        let own = self.passages.range((timetable, i64::MIN)..=(timetable, i64::MAX));
        own.map(|((_, turn), stops)| (*turn, stops.as_slice()))
    }

    /// The train has come to the call it was on the way to.
    pub(super) fn remember_arrival(&mut self, id: i32) {
        let now = self.time().seconds();
        let Some((_, run, Some(call))) = self.run_of(self.train(id)) else { return };
        let (key, stop) =
            ((run.timetable, run.turn), PassedStop { call: run.call, station: call.station, arrived: now, left: None });
        self.passages.retain(|_, stops| {
            stops.last().is_some_and(|last| last.left.unwrap_or(last.arrived) > now - REMEMBERED_FOR)
        });
        let stops = self.passages.entry(key).or_default();
        // It may begin anew, as when it has waited aside.
        stops.retain(|known| known.call < stop.call);
        stops.push(stop);
    }

    /// Looks for trains that have begun to move from a stop. To be called once a second.
    pub(super) fn remember_departures(&mut self) {
        let now = self.time().seconds();
        let runs = self.trains().values().filter(|train| train.speed > 0.0).filter_map(|train| train.run.as_ref());
        let on_way = runs.filter(|run| run.arrived.is_none());
        let on_way: Vec<_> = on_way.map(|run| ((run.timetable, run.turn), run.call)).collect();
        for (key, call) in on_way {
            let last = self.passages.get_mut(&key).and_then(|stops| stops.last_mut());
            if let Some(last) = last.filter(|last| last.left.is_none() && last.call < call) {
                last.left = Some(now);
            }
        }
    }
}
