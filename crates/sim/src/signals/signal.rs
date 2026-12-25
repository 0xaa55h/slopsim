use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SignalType {
    Entry,
    Exit,
    Route,
    Block,
    Distant,
    Repeater,
    Shunting,
    EtcsStop,
    EtcsBlock,
    EtcsLocation,
    /// Rychlostník: line speed from here on.
    SpeedBoard,
    /// Předvěstník: announces a lower line speed ahead.
    SpeedWarning,
}

impl SignalType {
    pub const ALL: [Self; 12] = [
        Self::Entry,
        Self::Exit,
        Self::Route,
        Self::Block,
        Self::Distant,
        Self::Repeater,
        Self::Shunting,
        Self::EtcsStop,
        Self::EtcsBlock,
        Self::EtcsLocation,
        Self::SpeedBoard,
        Self::SpeedWarning,
    ];

    pub fn is_speed_board(self) -> bool {
        matches!(self, Self::SpeedBoard | Self::SpeedWarning)
    }

    /// Block signals only have single lights, so they cannot show a speed.
    pub fn can_show_speed(self) -> bool {
        matches!(self, Self::Entry | Self::Exit | Self::Route)
    }

    /// Needs a route to clear.
    pub fn is_controlled(self) -> bool {
        matches!(self, Self::Entry | Self::Exit | Self::Route | Self::EtcsStop)
    }

    /// Clears by itself when the line ahead is free.
    pub fn is_automatic(self) -> bool {
        matches!(self, Self::Block | Self::EtcsBlock)
    }
}

/// A signal or board on a joint, for trains heading to the joint's ahead side, or its other side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct TrackSignal {
    pub id: i32,
    pub node_id: i32,
    pub ahead: bool,
    #[serde(rename = "Type")]
    pub kind: SignalType,
    /// In km/h, for the section behind a signal or the line behind a board; 0 leaves it to the switches.
    #[serde(default)]
    pub speed: i32,
    /// It is fixed to the catenary's masts, if the track has any.
    #[serde(default)]
    pub is_hung: bool,
}

impl TrackSignal {
    /// Speeds the lights can show (SŽ D1, article 113).
    pub const LIGHT_SPEEDS: [i32; 10] = [30, 40, 50, 60, 70, 80, 90, 100, 110, 120];

    /// Needs a route to clear.
    pub fn is_controlled(&self) -> bool {
        self.kind.is_controlled()
    }

    /// Clears by itself when the line ahead is free.
    pub fn is_automatic(&self) -> bool {
        self.kind.is_automatic()
    }

    /// Can stop trains, so it bounds blocks and train routes.
    pub fn is_main(&self) -> bool {
        self.is_controlled() || self.is_automatic()
    }

    /// Ends a section of track, for both directions. Everything else merely stands beside it.
    pub fn divides_track(&self) -> bool {
        self.is_main() || self.kind == SignalType::Shunting
    }

    /// A route may begin here.
    pub fn can_start_route(&self) -> bool {
        self.is_controlled() || self.kind == SignalType::Shunting
    }
}
