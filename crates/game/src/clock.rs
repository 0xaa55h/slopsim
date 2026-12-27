//! Lets time pass for the trains, as fast as the player wants.

use crate::film::Film;
use crate::railway::Railway;
use crate::redraw::{LONGEST_WAIT, NextFrame};
use crate::ui::Interface;
use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::window::RequestRedraw;
use bevy_egui::input::EguiWantsInput;

/// How many times faster than real the time may pass. The first one is a pause.
pub const TIME_SPEEDS: [u32; 4] = [0, 1, 3, 10];

/// Seconds between looks at trains that all wait for something. Nothing is seen meanwhile.
const WAITING: f32 = 0.25;
/// The longest a frame may take without the trains falling behind.
pub const LONGEST_FRAME: f32 = 0.4;
/// The same while no train is under way. If it was longer, the computer has slept.
const LONGEST_REST: f32 = LONGEST_WAIT + 1.0;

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
    let is_shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    // By place, as the number row gives letters on a Czech keyboard.
    for (key, speed) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3].into_iter().zip(&TIME_SPEEDS[1..]) {
        // In a film they choose the shot without Shift.
        if keys.just_pressed(key) && (is_shift || !film.is_on()) {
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
    mut last: Local<LastFrame>,
    mut next_frame: ResMut<NextFrame>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let is_driving = |railway: &Railway| railway.fleet.trains().values().any(|train| train.trip().is_some());
    let was_driving = last.was_driving;
    // Without trains under way there are few frames, but the time goes on between them.
    let longest = if was_driving { LONGEST_FRAME } else { LONGEST_REST };
    let seconds = time.delta_secs().min(longest) * last.speed as f32;
    let before = railway.fleet.time().minute();
    let has_moved = seconds > 0.0 && !railway.bypass_change_detection().fleet.advance(seconds).is_empty();
    *last = LastFrame { speed: clock.speed, was_driving: is_driving(&railway) };
    // That it got later is no change of the railway.
    if was_driving || last.was_driving {
        railway.set_changed();
    }
    if railway.fleet.time().minute() != before {
        redraw.write(RequestRedraw);
    }
    if clock.speed == 0 {
        return;
    }
    if !last.was_driving {
        let fleet = &railway.fleet;
        let until_departure = fleet.until_departure().map_or(f32::INFINITY, |seconds| seconds as f32);
        // A little later, so that the minute is sure to be over.
        next_frame.within(fleet.time().until_next_minute().min(until_departure) / clock.speed as f32 + 0.01);
    } else if was_driving && !has_moved && seconds > 0.0 {
        next_frame.within(WAITING);
    } else {
        redraw.write(RequestRedraw);
    }
}

/// How the time went until this frame.
#[derive(Default)]
struct LastFrame {
    speed: u32,
    was_driving: bool,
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
