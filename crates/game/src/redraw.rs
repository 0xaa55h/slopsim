//! Frames are only drawn when something happens. The graphics card may need a few more until
//! everything that was asked for is there: a model whose shader is not ready yet is left out.

use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::window::RequestRedraw;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Drawing runs a frame or two behind the game.
const FRAMES_AFTER: u32 = 5;

/// Whether shaders are still being made. The game and the drawing, which run side by side, share it.
#[derive(Resource, Clone, Default)]
struct IsPreparing(Arc<AtomicBool>);

pub struct RedrawPlugin;

impl Plugin for RedrawPlugin {
    fn build(&self, app: &mut App) {
        let is_preparing = IsPreparing::default();
        app.insert_resource(is_preparing.clone()).add_systems(Last, keep_drawing);
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .insert_resource(is_preparing)
                .add_systems(Render, look_for_shaders.in_set(RenderSystems::Cleanup));
        }
    }
}

fn look_for_shaders(cache: Res<PipelineCache>, is_preparing: Res<IsPreparing>) {
    is_preparing.0.store(cache.waiting_pipelines().next().is_some(), Ordering::Relaxed);
}

fn keep_drawing(
    is_preparing: Res<IsPreparing>,
    mut frames_drawn: Local<u32>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    if is_preparing.0.load(Ordering::Relaxed) {
        *frames_drawn = 0;
    }
    if *frames_drawn < FRAMES_AFTER {
        *frames_drawn += 1;
        redraw.write(RequestRedraw);
    }
}
