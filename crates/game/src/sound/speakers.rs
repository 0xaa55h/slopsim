//! Mixes the sounds of all trains and sends them to the speakers. The computer is only asked for
//! them when there is something to hear.

use super::recording::Recording;
use bevy::log::{debug, warn};
use bevy::prelude::Resource;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, I24, SampleFormat, SizedSample, Stream, StreamConfig, U24};
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

/// Seconds within which loudness follows what is wanted. At once, it would click.
const FOLLOWS_WITHIN: f32 = 0.02;
/// Notes above this many hertz are dulled by a long way.
const HIGH_NOTES: f32 = 5000.0;
/// Too quiet to be heard.
const SILENT: f32 = 1e-4;

/// How loud something is in both ears, and how much of its high notes is left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gain {
    pub left: f32,
    pub right: f32,
    pub highs: f32,
}

/// One train being heard.
#[derive(Default)]
struct Voice {
    /// Which sample of the recording comes next.
    place: f64,
    pitch: f32,
    wanted: Gain,
    now: Gain,
    /// The sound without its high notes.
    low: f32,
    is_ending: bool,
}

/// All that is heard now, by the numbers of the trains. Those that end are kept until they are silent.
#[derive(Default)]
struct Mix {
    voices: BTreeMap<i32, Voice>,
    ending: Vec<Voice>,
}

impl Voice {
    fn next(&mut self, rate: f32) -> [f32; 2] {
        let recording = Recording::eso();
        let follow = (1.0 / (rate * FOLLOWS_WITHIN)).min(1.0);
        let wanted = if self.is_ending { Gain { highs: self.wanted.highs, ..Gain::default() } } else { self.wanted };
        self.now.left += (wanted.left - self.now.left) * follow;
        self.now.right += (wanted.right - self.now.right) * follow;
        self.now.highs += (wanted.highs - self.now.highs) * follow;
        let sound = recording.at(self.place);
        self.place = recording.after(self.place, f64::from(self.pitch * recording.rate / rate));
        self.low += (sound - self.low) * (1.0 - (-TAU * HIGH_NOTES / rate).exp());
        let sound = self.low + (sound - self.low) * self.now.highs;
        [sound * self.now.left, sound * self.now.right]
    }

    fn is_silent(&self) -> bool {
        self.now.left.max(self.now.right) < SILENT
    }
}

impl Mix {
    /// Fills the next moments of all channels. The first two are the left and the right one.
    fn fill<T: SizedSample + FromSample<f32>>(&mut self, out: &mut [T], channels: usize, rate: f32) {
        for frame in out.chunks_mut(channels) {
            let mut sum = [0.0; 2];
            for voice in self.voices.values_mut().chain(&mut self.ending) {
                let [left, right] = voice.next(rate);
                sum = [sum[0] + left, sum[1] + right];
            }
            if channels == 1 {
                sum[0] = (sum[0] + sum[1]) / 2.0;
            }
            for (i, sample) in frame.iter_mut().enumerate() {
                *sample = T::from_sample(sum.get(i).map_or(0.0, |sound| sound.clamp(-1.0, 1.0)));
            }
        }
        self.ending.retain(|voice| !voice.is_silent());
    }
}

#[derive(Resource)]
pub struct Speakers {
    mix: Arc<Mutex<Mix>>,
    /// Tells the thread that has the speakers whether they are needed. None if nothing may be heard.
    orders: Option<Sender<bool>>,
    is_running: bool,
}

impl Default for Speakers {
    fn default() -> Self {
        let mix = Arc::<Mutex<Mix>>::default();
        let (orders, receiver) = channel();
        let shared = mix.clone();
        // Speakers may take long to open.
        thread::spawn(move || attend(&receiver, &shared));
        Self { mix, orders: Some(orders), is_running: false }
    }
}

impl Speakers {
    /// For games that nobody listens to.
    pub fn silent() -> Self {
        Self { mix: Arc::default(), orders: None, is_running: false }
    }

    fn mix(&self) -> MutexGuard<'_, Mix> {
        self.mix.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Plays the recording from its beginning.
    pub(super) fn begin(&self, train: i32) {
        self.end(train);
        self.mix().voices.insert(train, Voice { pitch: 1.0, ..Voice::default() });
    }

    pub(super) fn change(&self, train: i32, pitch: f32, gain: Gain) {
        if let Some(voice) = self.mix().voices.get_mut(&train) {
            (voice.pitch, voice.wanted) = (pitch, gain);
        }
    }

    pub(super) fn end(&self, train: i32) {
        let mut mix = self.mix();
        if let Some(voice) = mix.voices.remove(&train) {
            mix.ending.push(Voice { is_ending: true, ..voice });
        }
    }

    /// Whether something that has ended is still fading.
    pub(super) fn are_fading(&self) -> bool {
        self.orders.is_some() && !self.mix().ending.is_empty()
    }

    /// While they do not run, everything stands still and is silent.
    pub(super) fn set_running(&mut self, is_running: bool) {
        if self.is_running != is_running {
            self.is_running = is_running;
            if let Some(orders) = &self.orders {
                // There is nobody to tell if there are no speakers.
                let _ = orders.send(is_running);
            }
        }
    }
}

fn attend(orders: &Receiver<bool>, mix: &Arc<Mutex<Mix>>) {
    let mut stream = None;
    while let Ok(is_needed) = orders.recv() {
        // Only what was asked for last counts.
        let is_needed = orders.try_iter().last().unwrap_or(is_needed);
        if is_needed && stream.is_none() {
            stream = match open(mix) {
                Ok(stream) => Some(stream),
                Err(problem) => {
                    warn!("There will be no sound: {problem}");
                    return;
                }
            };
        }
        let Some(open) = &stream else { continue };
        if is_needed {
            if let Err(problem) = open.play() {
                warn!("The speakers do not listen: {problem}");
            }
        } else if open.pause().is_err() {
            // Those that cannot wait are opened again when they are needed.
            stream = None;
        }
    }
}

fn open(mix: &Arc<Mutex<Mix>>) -> Result<Stream, String> {
    let device = cpal::default_host().default_output_device().ok_or("there are no speakers")?;
    let config = device.default_output_config().map_err(|problem| problem.to_string())?;
    let format = config.sample_format();
    match format {
        SampleFormat::F32 => open_as::<f32>(&device, config.into(), mix),
        SampleFormat::I16 => open_as::<i16>(&device, config.into(), mix),
        SampleFormat::U16 => open_as::<u16>(&device, config.into(), mix),
        SampleFormat::I24 => open_as::<I24>(&device, config.into(), mix),
        SampleFormat::U24 => open_as::<U24>(&device, config.into(), mix),
        SampleFormat::I32 => open_as::<i32>(&device, config.into(), mix),
        _ => Err(format!("the speakers want {format}")),
    }
}

fn open_as<T: SizedSample + FromSample<f32> + Send + 'static>(
    device: &cpal::Device,
    config: StreamConfig,
    mix: &Arc<Mutex<Mix>>,
) -> Result<Stream, String> {
    let (channels, rate) = (usize::from(config.channels), config.sample_rate as f32);
    let mix = mix.clone();
    let fill = move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
        mix.lock().unwrap_or_else(PoisonError::into_inner).fill(out, channels, rate);
    };
    let on_problem = |problem: cpal::Error| match problem.kind() {
        ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied => debug!("Sound: {problem}"),
        _ => warn!("Sound: {problem}"),
    };
    device.build_output_stream(config, fill, on_problem, None).map_err(|problem| problem.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 44100.0;

    fn listen(speakers: &Speakers, seconds: f32) -> Vec<f32> {
        let mut out = vec![0.0; (seconds * RATE) as usize * 2];
        speakers.mix().fill(&mut out, 2, RATE);
        out
    }

    fn loudest(sound: impl Iterator<Item = f32>) -> f32 {
        sound.map(f32::abs).fold(0.0, f32::max)
    }

    #[test]
    fn trains_are_heard_until_they_end() {
        let speakers = Speakers::silent();
        assert_eq!(loudest(listen(&speakers, 0.1).into_iter()), 0.0);
        speakers.begin(4);
        speakers.change(4, 1.0, Gain { left: 0.2, right: 1.0, highs: 1.0 });
        let sound = listen(&speakers, 2.0);
        let side = |first: usize| loudest(sound.iter().skip(first).step_by(2).copied());
        assert!(side(1) > 0.01, "{}", side(1));
        assert!((side(1) / side(0) - 5.0).abs() < 0.1, "{} and {}", side(0), side(1));
        speakers.end(4);
        // It fades instead of stopping short.
        assert_eq!(speakers.mix().ending.len(), 1);
        listen(&speakers, 0.5);
        assert!(speakers.mix().ending.is_empty());
        assert_eq!(loudest(listen(&speakers, 0.1).into_iter()), 0.0);
    }

    #[test]
    fn loudness_does_not_jump() {
        let speakers = Speakers::silent();
        speakers.begin(1);
        speakers.change(1, 1.0, Gain { left: 1.0, right: 1.0, highs: 1.0 });
        let mut out = [0.0; 2];
        speakers.mix().fill(&mut out, 2, RATE);
        assert!(speakers.mix().voices[&1].now.left < 0.01);
    }

    /// Many headphones want samples of 24 bits.
    #[test]
    fn samples_of_24_bits_are_as_loud() {
        let play = || {
            let speakers = Speakers::silent();
            speakers.begin(1);
            speakers.change(1, 1.0, Gain { left: 1.0, right: 1.0, highs: 1.0 });
            speakers
        };
        let expected = listen(&play(), 1.0);
        let mut out = vec![I24::new(0).expect("it fits"); expected.len()];
        play().mix().fill(&mut out, 2, RATE);
        assert!(loudest(expected.iter().copied()) > 0.01);
        let is_same = |(sample, expected): (&I24, &f32)| (sample.inner() as f32 / 8_388_608.0 - expected).abs() < 1e-5;
        assert!(out.iter().zip(&expected).all(is_same));
    }

    /// Nothing is heard, as the train is silent.
    #[test]
    #[ignore = "needs speakers"]
    fn the_speakers_of_this_computer_play() {
        let mut speakers = Speakers::default();
        speakers.begin(1);
        speakers.set_running(true);
        thread::sleep(std::time::Duration::from_secs(1));
        let played = speakers.mix().voices[&1].place;
        assert!(played > 10_000.0, "{played}");
        speakers.set_running(false);
        thread::sleep(std::time::Duration::from_millis(300));
        let paused = speakers.mix().voices[&1].place;
        thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(speakers.mix().voices[&1].place, paused);
        speakers.set_running(true);
        thread::sleep(std::time::Duration::from_millis(500));
        assert!(speakers.mix().voices[&1].place > paused, "they go on");
    }
}
