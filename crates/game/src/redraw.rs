//! Frames are only drawn when something happens. The graphics card may need a few more until
//! everything that was asked for is there: a model whose shader is not ready yet is left out.

use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::time::{TimeSystems, TimeUpdateStrategy};
use bevy::window::RequestRedraw;
use bevy::winit::{UpdateMode, WinitSettings};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Seconds without a frame while nothing changes.
pub const LONGEST_WAIT: f32 = 60.0;
/// Drawing runs a frame or two behind the game.
pub const FRAMES_AFTER: u32 = 5;

/// Whether shaders are still being made. The game and the drawing, which run side by side, share it.
#[derive(Resource, Clone, Default)]
pub struct IsPreparing(Arc<AtomicBool>);

impl IsPreparing {
    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Seconds until something has to be done again even if the player does nothing.
#[derive(Resource)]
pub struct NextFrame(f32);

impl Default for NextFrame {
    fn default() -> Self {
        Self(LONGEST_WAIT)
    }
}

impl NextFrame {
    /// Asks for a frame after so many seconds at the latest. It has to be asked for again in every frame.
    pub fn within(&mut self, seconds: f32) {
        self.0 = self.0.min(seconds);
    }
}

pub struct RedrawPlugin;

impl Plugin for RedrawPlugin {
    fn build(&self, app: &mut App) {
        let is_preparing = IsPreparing::default();
        app.insert_resource(is_preparing.clone())
            .init_resource::<NextFrame>()
            .add_systems(Last, (keep_drawing, set_alarm));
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

/// Bevy draws again whenever the time to wait is another one than before. One that gets shorter with every frame would
/// keep it drawing, so there are only few lengths, none longer than what is asked for.
fn step_of(seconds: f32) -> f32 {
    const SHORTEST: f32 = 1.0 / 64.0;
    if seconds >= LONGEST_WAIT { LONGEST_WAIT } else { seconds.max(SHORTEST).log2().floor().exp2() }
}

/// Sets how long the game may sleep.
pub fn set_alarm(mut next_frame: ResMut<NextFrame>, mut settings: ResMut<WinitSettings>) {
    let wait = Duration::from_secs_f32(step_of(std::mem::take(&mut *next_frame).0));
    let settings = settings.bypass_change_detection();
    for mode in [&mut settings.focused_mode, &mut settings.unfocused_mode] {
        if let UpdateMode::Reactive { wait: until, .. } = mode {
            *until = wait;
        }
    }
}

fn keep_drawing(
    is_preparing: Res<IsPreparing>,
    mut frames_drawn: Local<u32>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    if is_preparing.get() {
        *frames_drawn = 0;
    }
    if *frames_drawn < FRAMES_AFTER {
        *frames_drawn += 1;
        redraw.write(RequestRedraw);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_wait_that_gets_shorter_changes_only_a_few_times() {
        let steps: Vec<f32> = (0..=6000).rev().map(|i| super::step_of(i as f32 / 100.0)).collect();
        for (i, step) in steps.iter().enumerate() {
            let asked = (6000 - i) as f32 / 100.0;
            assert!(*step <= asked.max(1.0 / 64.0) && *step >= asked / 2.0, "{step} for {asked}");
        }
        let changes = steps.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert!(changes <= 13, "{changes} changes in a minute");
    }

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
