//! Vehicles, the trains they form, and how those find their way and drive.

mod category;
mod destination;
mod dispatcher;
mod driver;
mod fleet;
mod game_time;
mod meeting;
mod orders;
mod power_supply;
mod precedence;
mod running;
mod timetable;
mod train;
mod vehicle_type;

pub use category::{Categories, Category, LONGEST_CATEGORY_NAME, Role};
pub use destination::{Destination, StopPoint};
pub use fleet::{Fleet, NextSignal, SavedCar, SavedFleet, SavedLimit, SavedTrain, SavedTrip, find_uncoupling_problem};
pub use game_time::{GameTime, read_minute, show_minute};
pub use orders::{NextPlan, Order};
pub use running::{Departure, NextStop};
pub use timetable::{Call, Run, Timetable};
pub use train::{Car, Train, TrainStep, Trip, TripKind, TripPlan};
pub use vehicle_type::*;
