//! Signals, what they show, and what keeps trains apart.

mod aspect;
pub mod electric_signs;
mod interlocking;
pub mod limit_signs;
mod signal;

pub use aspect::{Lamp, SignalAspect};
pub use electric_signs::{ElectricSign, ElectricSignKind};
pub use interlocking::*;
pub use limit_signs::LimitSign;
pub use signal::{SignalType, TrackSignal};
