//! Frames are only drawn when something happens. The graphics card may need a few more until
//! everything that was asked for is there: a model whose shader is not ready yet is left out.

use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::time::{TimeSystems, TimeUpdateStrategy};
use bevy::window::RequestRedraw;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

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
        add_clock(app);
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .insert_resource(is_preparing)
                .add_systems(Render, look_for_shaders.in_set(RenderSystems::Cleanup));
        }
    }
}

/// Bevy takes the time from the drawing, which runs behind. A pause would then come to light only
/// some frames after it, when things are moving already and would make up for all of it at once.
fn add_clock(app: &mut App) {
    let read = |mut clock: ResMut<TimeUpdateStrategy>| *clock = TimeUpdateStrategy::ManualInstant(Instant::now());
    app.add_systems(First, read.before(TimeSystems));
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

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::{TimePlugin, create_time_channels};
    use std::time::Duration;

    #[test]
    fn the_first_frame_after_a_pause_knows_of_it() {
        const PAUSE: Duration = Duration::from_millis(60);
        let (drawing, receiver) = create_time_channels();
        let mut app = App::new();
        app.add_plugins(TimePlugin).insert_resource(receiver);
        add_clock(&mut app);
        // The drawing tells when it drew the frame before.
        let mut drawn = Instant::now();
        let mut frame = || {
            drawing.0.try_send(drawn).unwrap();
            drawn = Instant::now();
            app.update();
            app.world().resource::<Time<Real>>().delta()
        };
        for _ in 0..3 {
            frame();
        }
        std::thread::sleep(PAUSE);
        assert!(frame() >= PAUSE);
        for _ in 0..3 {
            assert!(frame() < PAUSE / 2);
        }
    }
}
