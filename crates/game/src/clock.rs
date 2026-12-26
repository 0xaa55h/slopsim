//! Lets time pass for the trains, as fast as the player wants.

use crate::film::Film;
use crate::railway::Railway;
use crate::redraw::NextFrame;
use crate::ui::Interface;
use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::window::RequestRedraw;
use bevy_egui::input::EguiWantsInput;

/// How many times faster than real the time may pass. The first one is a pause.
pub const TIME_SPEEDS: [u32; 4] = [0, 1, 3, 10];

/// Seconds between looks at trains that all wait for something. Nothing is seen meanwhile.
const WAITING: f32 = 0.2;
/// The longest a frame may take without the trains falling behind.
pub const LONGEST_FRAME: f32 = 0.4;

#[derive(Resource, Debug)]
pub struct Clock {
    speed: u32,
    before_pause: u32,
}

impl Default for Clock {
    fn default() -> Self {
        Self { speed: 1, before_pause: 1 }
    }
}

impl Clock {
    pub fn stopped() -> Self {
        Self { speed: 0, ..default() }
    }

    /// How many times faster than real the time passes; 0 while the game is paused.
    pub fn speed(&self) -> u32 {
        self.speed
    }

    pub fn set_speed(&mut self, speed: u32) {
        if speed == 0 && self.speed != 0 {
            self.before_pause = self.speed;
        }
        self.speed = speed;
    }

    /// Stops the time, or lets it pass as fast as before.
    pub fn toggle_pause(&mut self) {
        self.set_speed(if self.speed == 0 { self.before_pause } else { 0 });
    }
}

pub struct ClockPlugin;

impl Plugin for ClockPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Clock>().add_systems(PreUpdate, (pick_speed, drive).chain().after(InputSystems));
    }
}

fn pick_speed(
    keys: Res<ButtonInput<KeyCode>>,
    interface: Res<EguiWantsInput>,
    film: Res<Film>,
    windows: Res<Interface>,
    mut clock: ResMut<Clock>,
) {
    if windows.menu.is_some()
        || interface.wants_keyboard_input()
        || keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
    {
        return;
    }
    // By place, as the number row gives letters on a Czech keyboard.
    for (key, speed) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3].into_iter().zip(&TIME_SPEEDS[1..]) {
        // In a film they choose the shot.
        if keys.just_pressed(key) && !film.is_on() {
            clock.set_speed(*speed);
        }
    }
    if keys.just_pressed(KeyCode::Space) {
        clock.toggle_pause();
    }
}

fn drive(
    clock: Res<Clock>,
    time: Res<Time<Real>>,
    mut railway: ResMut<Railway>,
    mut was_driving: Local<bool>,
    mut next_frame: ResMut<NextFrame>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let is_driving = clock.speed > 0 && railway.fleet.trains().values().any(|train| train.trip().is_some());
    // While no train is under way there are no frames, and no time to make up for.
    let seconds = if *was_driving { time.delta_secs().min(LONGEST_FRAME) } else { 0.0 };
    *was_driving = is_driving;
    if !is_driving {
        return;
    }
    let moved = railway.fleet.advance(seconds * clock.speed as f32);
    if moved.is_empty() && seconds > 0.0 {
        next_frame.within(WAITING);
    } else {
        redraw.write(RequestRedraw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_ends_with_the_speed_before_it() {
        let mut clock = Clock::default();
        clock.set_speed(10);
        clock.toggle_pause();
        assert_eq!(clock.speed(), 0);
        clock.set_speed(0);
        clock.toggle_pause();
        assert_eq!(clock.speed(), 10);
    }
}
