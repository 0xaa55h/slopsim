//! The time of day in the game.

use serde::{Deserialize, Serialize};
use std::fmt;

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// Games begin at six in the morning.
const BEGINNING: i64 = 6 * HOUR;

/// Seconds since the midnight before the game began.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct GameTime {
    /// Whole ones, as a single number would get too coarse after a few days.
    seconds: i64,
    rest: f32,
}

impl Default for GameTime {
    fn default() -> Self {
        Self::at(BEGINNING)
    }
}

impl GameTime {
    pub fn at(seconds: i64) -> Self {
        Self { seconds, rest: 0.0 }
    }

    pub fn seconds(self) -> i64 {
        self.seconds
    }

    /// 1 for the day the game began.
    pub fn day(self) -> i64 {
        self.seconds.div_euclid(DAY) + 1
    }

    /// Whole minutes since the first midnight.
    pub fn minute(self) -> i64 {
        self.seconds.div_euclid(MINUTE)
    }

    pub fn until_next_minute(self) -> f32 {
        (MINUTE - self.seconds.rem_euclid(MINUTE)) as f32 - self.rest
    }

    /// Returns whether another whole second has begun.
    pub(super) fn pass(&mut self, seconds: f32) -> bool {
        self.rest += seconds;
        let whole = self.rest.floor();
        self.seconds += whole as i64;
        self.rest -= whole;
        whole > 0.0
    }

    /// Whether a saved one is what it says.
    pub(crate) fn is_whole(self) -> bool {
        (0.0..1.0).contains(&self.rest)
    }
}

impl fmt::Display for GameTime {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&show_minute(self.minute()))
    }
}

/// Minutes since a midnight as on a clock, such as 6:05.
pub fn show_minute(minute: i64) -> String {
    let minute = minute.rem_euclid(DAY / MINUTE);
    format!("{}:{:02}", minute / 60, minute % 60)
}

/// Reads what somebody wrote, such as 6:05, 6.05 or 605. None if it is no time of day.
pub fn read_minute(text: &str) -> Option<i64> {
    let text = text.trim();
    let (hours, minutes) = match text.split_once([':', '.', ',', ' ']) {
        Some(parts) => parts,
        None if text.len() > 2 && text.is_ascii() => text.split_at(text.len() - 2),
        None => (text, "0"),
    };
    let number = |text: &str| text.trim().parse::<u8>().ok().map(i64::from);
    let (hours, minutes) = (number(hours)?, number(minutes)?);
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}
