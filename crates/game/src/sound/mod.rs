//! What trains sound like, from how their speed changes. The recording begins with setting off and
//! ends with a part that repeats.

mod recording;
mod speakers;

pub use speakers::Speakers;

use crate::camera_rig::{CameraRig, CameraRigSystems};
use crate::clock::Clock;
use crate::film::{Film, FilmSystems};
use crate::railway::Railway;
use crate::settings::Settings;
use crate::tracks::to_world;
use crate::ui::Interface;
use bevy::prelude::*;
use bevy::window::RequestRedraw;
use recording::Recording;
use sim::math::lerp;
use sim::trains::{Fleet, Train, Vehicle};
use speakers::Gain;
use std::collections::BTreeMap;
use std::f32::consts::FRAC_1_SQRT_2;

/// Loudness when keeping speed and when braking, next to 1 when speeding up.
const STEADY: f32 = 0.65;
const BRAKING: f32 = 0.35;
/// Metres per second below which a braking train falls silent.
const SLOW: f32 = 4.0;
/// Pitch of the repeating part when crawling and at top speed.
const LOW_PITCH: f32 = 0.85;
const HIGH_PITCH: f32 = 1.12;
/// Change per second.
const LOUDNESS_EASING: f32 = 0.8;
const PITCH_EASING: f32 = 0.04;
/// Metres above the rails that the sound comes from.
const HEIGHT: f32 = 2.0;
/// Full loudness up to this many metres away, so that it is heard well from the usual height, and
/// how far away nothing is heard any more.
const LOUD_WITHIN: f32 = 35.0;
const HEARD_WITHIN: f32 = 1200.0;
/// Decibels that high notes lose on a long way.
const DULLED_BY: f32 = 24.0;
/// How high over the map the ears are, as a share of the view.
const EARS_HEIGHT: f32 = 0.5;
/// The longest a frame may take without the sound jumping.
const LONGEST_FRAME: f32 = 0.4;

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Speakers>().add_systems(Update, play.after(CameraRigSystems).after(FilmSystems));
    }
}

/// How loud and how high the engines of a train are.
#[derive(Debug, Default, PartialEq)]
struct Engine {
    is_heard: bool,
    /// Seconds of the recording that are over.
    played: f32,
    last_speed: f32,
    loudness: f32,
    pitch: f32,
}

impl Engine {
    /// Returns whether the train sets off. `time_speed` is how many times faster the time passes.
    fn pass(&mut self, speed: f32, top_speed: f32, set_off_for: f32, time_speed: f32, seconds: f32) -> bool {
        let change = speed - self.last_speed;
        let sets_off = self.last_speed == 0.0 && speed > 0.0;
        self.last_speed = speed;
        if sets_off {
            *self = Self { is_heard: true, played: 0.0, loudness: 1.0, pitch: 1.0, last_speed: speed };
        }
        if !self.is_heard {
            return false;
        }
        let target = if change > 0.0 {
            1.0
        } else if change < 0.0 || speed == 0.0 {
            BRAKING * f32::min(1.0, speed / SLOW)
        } else {
            STEADY
        };
        self.loudness = toward(self.loudness, target, LOUDNESS_EASING * time_speed * seconds);
        if speed == 0.0 && self.loudness == 0.0 {
            self.is_heard = false;
            return false;
        }
        // The hum of the converter while setting off has a pitch of its own, whatever the speed.
        self.played += seconds * self.pitch;
        let is_setting_off = self.played < set_off_for;
        let pitch = if is_setting_off { 1.0 } else { lerp(LOW_PITCH, HIGH_PITCH, speed / top_speed) };
        self.pitch = toward(self.pitch, pitch, PITCH_EASING * seconds);
        sets_off
    }
}

fn toward(from: f32, to: f32, by: f32) -> f32 {
    from + (to - from).clamp(-by, by)
}

/// Whether there is a recording of its engine.
fn has_recording(vehicle: Vehicle) -> bool {
    vehicle.is_powered() && ["362", "163"].iter().any(|class| vehicle.class.starts_with(class))
}

/// Where the player hears from.
#[derive(Clone, Copy, Debug)]
struct Ears {
    place: Vec3,
    right: Vec3,
}

impl Ears {
    fn new(rig: &CameraRig, film: &Film) -> Self {
        match film.seat() {
            Some(seat) => Self { place: seat.place, right: seat.right },
            // Above the middle of the view, so trains get quieter when zoomed out.
            None => Self { place: to_world(rig.focus(), rig.size() * EARS_HEIGHT), right: rig.right() },
        }
    }

    /// How something sounds in both ears.
    fn hear(&self, from: Vec3, loudness: f32) -> Gain {
        let way = from - self.place;
        let away = way.length();
        let near = f32::min(1.0, LOUD_WITHIN / away.max(0.01));
        let gain = loudness * near * f32::max(0.0, 1.0 - away / HEARD_WITHIN);
        let ahead = Vec3::Y.cross(self.right);
        let toward = |side: f32| {
            let speaker = (self.right * side + ahead) * FRAC_1_SQRT_2;
            1.0 + way.normalize_or_zero().dot(speaker)
        };
        let (left, right) = (toward(-1.0), toward(1.0));
        let share = |part: f32| gain * (part / (left + right)).sqrt();
        Gain { left: share(left), right: share(right), highs: 10f32.powf(-(1.0 - near) * DULLED_BY / 20.0) }
    }
}

fn play(
    railway: Res<Railway>,
    clock: Res<Clock>,
    time: Res<Time<Real>>,
    rig: Single<&CameraRig>,
    (film, interface, settings): (Res<Film>, Res<Interface>, Res<Settings>),
    mut speakers: ResMut<Speakers>,
    mut engines: Local<BTreeMap<i32, Engine>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let speakers = speakers.bypass_change_detection();
    let fleet = &railway.fleet;
    engines.retain(|id, _| {
        let is_there = fleet.trains().contains_key(id);
        if !is_there {
            speakers.end(*id);
        }
        is_there
    });
    if clock.speed() == 0 || interface.menu.is_some() {
        speakers.set_running(false);
        return;
    }
    let time_speed = clock.speed() as f32;
    let seconds = time.delta_secs().min(LONGEST_FRAME);
    let ears = Ears::new(&rig, &film);
    for train in fleet.trains().values().filter(|train| train.vehicles().any(has_recording)) {
        let engine = engines.entry(train.id()).or_default();
        let was_heard = engine.is_heard;
        let top_speed = train.top_speed() as f32 / 3.6;
        let set_off_for = Recording::eso().set_off_length();
        if engine.pass(train.speed(), top_speed, set_off_for, time_speed, seconds) {
            speakers.begin(train.id());
        }
        if engine.is_heard {
            // Quieter when the time runs faster, as many trains set off one after another.
            let gain = ears.hear(place_of(fleet, train), settings.loudness() * engine.loudness / time_speed.sqrt());
            speakers.change(train.id(), engine.pitch, gain);
            redraw.write(RequestRedraw);
        } else if was_heard {
            speakers.end(train.id());
        }
    }
    let are_fading = speakers.are_fading();
    if are_fading {
        redraw.write(RequestRedraw);
    }
    speakers.set_running(are_fading || engines.values().any(|engine| engine.is_heard));
}

/// The vehicle that leads.
fn place_of(fleet: &Fleet, train: &Train) -> Vec3 {
    let stances = fleet.stances_of(train);
    let leader = if train.is_reversed() { stances.len() - 1 } else { 0 };
    to_world(stances[leader].middle(), HEIGHT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::trains::every_vehicle;

    const SET_OFF: f32 = 22.0;
    const TOP: f32 = 140.0 / 3.6;

    fn pass(engine: &mut Engine, speed: f32, seconds: f32) -> bool {
        engine.pass(speed, TOP, SET_OFF, 1.0, seconds)
    }

    #[test]
    fn a_trip_is_heard_from_its_beginning_to_its_end() {
        let mut engine = Engine::default();
        assert!(!pass(&mut engine, 0.0, 0.1) && !engine.is_heard);
        assert!(pass(&mut engine, 0.1, 0.1) && engine.is_heard);
        let mut speed = 0.1;
        while speed < 20.0 {
            speed += 0.05;
            assert!(!pass(&mut engine, speed, 0.1), "it sets off only once");
        }
        assert_eq!(engine.loudness, 1.0);
        for _ in 0..100 {
            pass(&mut engine, speed, 0.1);
        }
        assert_eq!(engine.loudness, STEADY);
        assert!((engine.pitch - lerp(LOW_PITCH, HIGH_PITCH, speed / TOP)).abs() < 1e-3);
        while speed > 0.0 {
            speed = f32::max(0.0, speed - 0.1);
            pass(&mut engine, speed, 0.1);
        }
        for _ in 0..10 {
            pass(&mut engine, 0.0, 0.1);
        }
        assert!(!engine.is_heard);
    }

    #[test]
    fn trains_are_quieter_far_away_and_louder_on_their_side() {
        let ears = Ears { place: Vec3::ZERO, right: Vec3::X };
        let power = |gain: Gain| (gain.left.powi(2) + gain.right.powi(2)).sqrt();
        let near = ears.hear(Vec3::new(0.0, 0.0, -10.0), 1.0);
        assert!((near.left - near.right).abs() < 1e-6 && power(near) > 0.98, "{near:?}");
        assert_eq!(near.highs, 1.0);
        let far = ears.hear(Vec3::new(0.0, 0.0, -350.0), 1.0);
        assert!(power(far) < 0.1 && far.highs < 0.1, "{far:?}");
        assert_eq!(power(ears.hear(Vec3::new(0.0, 0.0, -1300.0), 1.0)), 0.0);
        let right = ears.hear(Vec3::new(20.0, 0.0, 0.0), 1.0);
        assert!(right.right > 2.0 * right.left, "{right:?}");
    }

    #[test]
    fn only_some_locomotives_were_recorded() {
        let heard: Vec<_> = every_vehicle().filter(|v| has_recording(v)).map(|v| v.icon).collect();
        assert_eq!(heard.len(), 5, "{heard:?}");
    }
}
