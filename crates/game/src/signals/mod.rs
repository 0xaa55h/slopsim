//! Signals, set routes and the signs for electric locomotives.

pub mod electric_signs;
pub mod limit_signs;
pub mod signal_model;
mod view;

pub use signal_model::SignalLook;
pub use view::{ElectricSigns, LimitSigns, SIDE_OFFSET, SignalsPlugin, foot_of, place_for};
