//! Platforms, buildings and ways for people, and the stations they belong to.

mod area;
pub mod beyond;
mod building;
mod crosswalk;
pub mod diagram;
pub mod layout;
mod named_station;
pub mod platform;
pub mod platform_planner;

pub use area::StationArea;
pub use beyond::{LENGTH_BEYOND, LineEnd, add_tunnel, lay_beyond};
pub use building::{BuildingKind, BuildingPlan, StationBuilding, plan_building};
pub use crosswalk::{Crosswalk, CrosswalkPlan, TrackMeeting, plan_crosswalk};
pub use layout::{StationLayout, StationTrack};
pub use named_station::{NamedStation, next_station_name, station_near};
pub use platform::{FarSide, FarSides, OnPlatform, Platform, StationStyle, ground_height_at, room_at};
pub use platform_planner::{PlatformPlan, PlatformWish, plan_platform};

/// Metres from the end of a track to the buffers of the buffer stop there.
pub const BUFFER_STOP_REACH: f32 = 3.0;
