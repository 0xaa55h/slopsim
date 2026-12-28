//! What the player has chosen for the things built next.

use sim::map::PlantKind;
use sim::signals::{SignalType, TrackSignal};
use sim::stations::{BuildingKind, PlatformWish, StationStyle};
use sim::tile_grid::GroundType;
use sim::tracks::{TrackEquipment, crossover};
use sim::trains::{ALL_VEHICLES, Car, Vehicle};

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// How many parallel tracks to lay at once, and metres between their centres.
    pub track_count: i32,
    pub track_spacing: f32,
    pub equipment: TrackEquipment,
    /// Curve radius of a crossover, in metres.
    pub crossover_radius: f32,
    pub platform: PlatformWish,
    pub crosswalk: StationStyle,
    pub building: BuildingKind,
    /// What to plant; none for a mixture of trees.
    pub plant: Option<PlantKind>,
    /// Radius of the circle in which trees are planted or felled, or 0 for one at a time.
    pub plant_reach: f32,
    /// What to paint the ground with.
    pub ground: GroundType,
    /// Radius of the brush for it, or 0 for one tile at a time.
    pub ground_reach: f32,
    /// The train put together in the planner. Its vehicles have no numbers yet.
    pub cars: Vec<Car>,
    pub signal: SignalWish,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            track_count: 1,
            track_spacing: 5.0,
            equipment: TrackEquipment::default(),
            crossover_radius: crossover::CHOICES[0].1,
            platform: PlatformWish { style: StationStyle::Modern, has_roof: false, width: None },
            crosswalk: StationStyle::Modern,
            building: BuildingKind::Country,
            plant: None,
            plant_reach: 0.0,
            ground: GroundType::Dirt,
            ground_reach: 0.0,
            cars: vec![Car::new(ALL_VEHICLES[0])],
            signal: SignalWish::default(),
        }
    }
}

impl Options {
    /// Those of the planned train.
    pub fn vehicles(&self) -> Vec<Vehicle> {
        self.cars.iter().map(|car| car.vehicle).collect()
    }
}

/// Type and speed of a signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignalWish {
    pub kind: SignalType,
    /// In km/h for signals with lights; 0 leaves it to the switches.
    pub light_speed: i32,
    pub board_speed: i32,
    /// Whether it is to hang from the catenary's masts.
    pub is_hung: bool,
}

impl Default for SignalWish {
    fn default() -> Self {
        Self { kind: SignalType::Entry, light_speed: 0, board_speed: 80, is_hung: false }
    }
}

impl SignalWish {
    /// What a signal is like that stands already.
    pub fn of(signal: &TrackSignal) -> Self {
        let speeds = if signal.kind.is_speed_board() {
            Self { board_speed: signal.speed, ..Self::default() }
        } else {
            Self { light_speed: signal.speed, ..Self::default() }
        };
        Self { kind: signal.kind, is_hung: signal.is_hung, ..speeds }
    }

    /// In km/h, or 0 where the type has none or it is left to the switches.
    pub fn speed(&self) -> i32 {
        if self.kind.is_speed_board() {
            self.board_speed
        } else if self.kind.can_show_speed() {
            self.light_speed
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_some_signals_have_a_speed() {
        let wish = SignalWish { light_speed: 60, board_speed: 120, ..SignalWish::default() };
        let speed = |kind| SignalWish { kind, ..wish }.speed();
        assert_eq!(speed(SignalType::Exit), 60);
        assert_eq!(speed(SignalType::SpeedBoard), 120);
        assert_eq!(speed(SignalType::Block), 0);
        let signal =
            TrackSignal { id: 1, node_id: 2, ahead: true, kind: SignalType::SpeedWarning, speed: 50, is_hung: true };
        let wish = SignalWish::of(&signal);
        assert_eq!((wish.kind, wish.speed(), wish.is_hung), (signal.kind, 50, true));
    }
}
