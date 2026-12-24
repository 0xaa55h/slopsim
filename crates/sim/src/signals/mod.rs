//! Signals, what they show, and what keeps trains apart.

mod aspect;
pub mod electric_signs;
mod interlocking;
mod signal;

pub use aspect::{Lamp, SignalAspect};
pub use electric_signs::{ElectricSign, ElectricSignKind};
pub use interlocking::*;
pub use signal::{SignalType, TrackSignal};
