//! When a train is to be where.

use super::{Destination, Trip};
use serde::{Deserialize, Serialize};

/// Minutes.
pub const DAY: i64 = 24 * 60;

/// A stop of a train in a station.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Call {
    /// The number of a named station.
    pub station: i32,
    /// The number of the platform, or none if any will do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<i32>,
    /// Minutes since the midnight before the train sets off, so they may be more than a day has.
    pub arrival: i64,
    pub departure: i64,
    /// The least it stays when it is late, in seconds.
    pub stay: i64,
}

impl Call {
    pub const USUAL_STAY: i64 = 30;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Timetable {
    pub id: i32,
    /// From the list of categories.
    pub category: i32,
    /// That of the train, as in R 660.
    pub number: i32,
    pub calls: Vec<Call>,
    /// Minutes from one train to the next, or none for one a day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<i64>,
    /// From the last station it goes back to the first one the same way.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub goes_back: bool,
}

impl Timetable {
    /// Minutes from one train to the next.
    pub fn period(&self) -> i64 {
        self.every.filter(|every| *every > 0).unwrap_or(DAY)
    }

    /// All calls of one turn, with those on the way back.
    pub fn turn(&self) -> Vec<Call> {
        let mut calls = self.calls.clone();
        if let Some(first) = calls.first_mut() {
            first.arrival = first.departure;
        }
        let Some(last) = calls.last().copied() else { return calls };
        if self.goes_back {
            let back = calls[..calls.len() - 1].iter().rev().map(|call| Call {
                arrival: last.departure + last.arrival - call.departure,
                departure: last.departure + last.arrival - call.arrival,
                ..*call
            });
            calls.extend(back.collect::<Vec<_>>());
        }
        let end = calls.len() - 1;
        calls[end].departure = calls[end].arrival;
        calls
    }

    /// How many trains it takes to keep to it all day.
    pub fn trains_needed(&self) -> i64 {
        let turn = self.turn();
        let Some((first, last)) = turn.first().zip(turn.last()) else { return 0 };
        ((last.arrival - first.departure).max(0) / self.period()) + 1
    }

    /// The number of the station a train goes to after a call of its turn.
    pub fn target_after(&self, call: usize) -> Option<i32> {
        let is_back = self.goes_back && call + 1 >= self.calls.len();
        let target = if is_back { self.calls.first() } else { self.calls.last() };
        target.map(|call| call.station)
    }

    /// Why no train can run by it. With the number of the call it is about.
    pub fn find_problem(&self) -> Option<(usize, &'static str)> {
        if self.calls.len() < 2 {
            return Some((0, "Přidej aspoň dvě stanice"));
        }
        let last = self.calls.len() - 1;
        for (i, call) in self.calls.iter().enumerate() {
            if i > 0 && self.calls[i - 1].station == call.station {
                return Some((i, "Dvakrát po sobě stejná stanice"));
            }
            if i > 0 && call.arrival < self.calls[i - 1].departure {
                return Some((i, "Příjezd je dřív než odjezd z předchozí stanice"));
            }
            if i > 0 && (i < last || self.goes_back) && call.departure < call.arrival {
                return Some((i, "Odjezd je dřív než příjezd"));
            }
        }
        None
    }
}

/// The way to a further call, as far as it can be told.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Leg {
    pub trip: Trip,
    /// All places that would do for the call.
    pub goals: Vec<Destination>,
}

/// How far a train has got with its timetable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Run {
    pub timetable: i32,
    /// Which of its trains it is, counted from the first day on.
    pub turn: i64,
    /// The call it is at or on the way to.
    pub call: usize,
    /// When it came to a stand there, in seconds of the game. None while it is on the way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrived: Option<i64>,
    /// How much later than planned it last came or left, in seconds.
    #[serde(default)]
    pub late: i64,
    /// The player has sent it elsewhere.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_aside: bool,
    /// Why it cannot go on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    /// All places that would do for the call it is on the way to.
    #[serde(skip)]
    pub(super) goals: Vec<Destination>,
    /// The ways it is going to take after the one it is on, for others that would meet it.
    #[serde(skip)]
    pub(super) ahead: Vec<Leg>,
    /// When it looks for a way again, in seconds of the game.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(super) again_at: i64,
}

fn is_zero(seconds: &i64) -> bool {
    *seconds == 0
}

impl Run {
    pub(super) fn new(timetable: i32, turn: i64) -> Self {
        Self {
            timetable,
            turn,
            call: 0,
            arrived: None,
            late: 0,
            is_aside: false,
            problem: None,
            goals: Vec::new(),
            ahead: Vec::new(),
            again_at: 0,
        }
    }
}
