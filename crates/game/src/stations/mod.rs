//! What platforms, crosswalks, buildings and buffer stops look like.

mod buffer_stop;
mod building_model;
pub mod crosswalk_model;
mod platform_model;
mod view;

pub use building_model::build as build_building;
pub use view::StationsPlugin;
