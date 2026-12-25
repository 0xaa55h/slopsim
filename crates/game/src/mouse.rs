//! Knows where the mouse is, and whether it is over the map.

use bevy::prelude::*;
use bevy::window::{CursorLeft, CursorMoved};
use bevy_egui::egui::{Order, pos2};
use bevy_egui::{EguiContexts, EguiPreUpdateSet};

pub struct MousePlugin;

impl Plugin for MousePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Mouse>().add_systems(PreUpdate, follow.after(EguiPreUpdateSet::BeginPass));
    }
}

/// Where the mouse is, in pixels of the interface.
#[derive(Resource, Debug, Default)]
pub struct Mouse {
    at: Option<Vec2>,
    /// Whether it points at a window or a bar, or drags one.
    is_on_interface: bool,
}

impl Mouse {
    pub fn at(&self) -> Option<Vec2> {
        self.at
    }

    /// None while it is not over the map.
    pub fn on_map(&self) -> Option<Vec2> {
        self.at.filter(|_| !self.is_on_interface)
    }
}

fn follow(
    mut mouse: ResMut<Mouse>,
    mut moved: MessageReader<CursorMoved>,
    mut left: MessageReader<CursorLeft>,
    mut contexts: EguiContexts,
) {
    if left.read().last().is_some() {
        mouse.at = None;
    }
    if let Some(moved) = moved.read().last() {
        mouse.at = Some(moved.position);
    }
    let (at, context) = (mouse.at, contexts.ctx_mut());
    mouse.is_on_interface = context.is_ok_and(|context| {
        // The background is there everywhere.
        let is_over =
            |at: Vec2| context.layer_id_at(pos2(at.x, at.y)).is_some_and(|layer| layer.order != Order::Background);
        at.is_some_and(is_over) || context.egui_is_using_pointer()
    });
}
