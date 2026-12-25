//! Signals, what they show, and what keeps trains apart.

mod aspect;
pub mod electric_signs;
mod interlocking;
pub mod limit_signs;
pub(crate) mod lines;
mod names;
mod signal;

pub use aspect::{Lamp, SignalAspect};
pub use electric_signs::{ElectricSign, ElectricSignKind};
pub use interlocking::*;
pub use limit_signs::LimitSign;
pub use names::{LONGEST_SIGNAL_NAME, NamedPlace, Names};
pub use signal::{SignalType, TrackSignal};
