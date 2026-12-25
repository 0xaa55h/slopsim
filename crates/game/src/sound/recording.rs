//! Recordings, as they are in WAV files with one channel of 16 bits.

use std::sync::LazyLock;

pub struct Recording {
    pub samples: Vec<f32>,
    /// Samples per second.
    pub rate: f32,
    /// The part that repeats begins here and goes on until the end given by the file.
    pub repeats_from: usize,
    pub repeats_until: usize,
}

impl Recording {
    /// The locomotive of class 362, setting off and driving.
    pub fn eso() -> &'static Self {
        static ESO: LazyLock<Recording> = LazyLock::new(|| {
            Recording::read(include_bytes!("../../../../assets/sounds/eso_362.wav"))
                .expect("the file is part of the game")
        });
        &ESO
    }

    /// Seconds before the part that repeats.
    pub fn set_off_length(&self) -> f32 {
        self.repeats_from as f32 / self.rate
    }

    /// None if it is not such a file, or no part of it is marked.
    fn read(file: &[u8]) -> Option<Self> {
        let number = |bytes: &[u8], at: usize| Some(u32::from_le_bytes(*bytes.get(at..)?.first_chunk()?));
        let (mut rate, mut samples, mut repeats) = (None, None, None);
        let mut rest = file.get(12..)?;
        while let Some((name, _)) = rest.split_first_chunk::<4>() {
            let size = number(rest, 4)? as usize;
            let chunk = rest.get(8..8 + size)?;
            match name {
                b"fmt " => {
                    // One channel, and 16 bits for each sample.
                    if chunk.get(2..4)? != [1, 0] || chunk.get(14..16)? != [16, 0] {
                        return None;
                    }
                    rate = Some(number(chunk, 4)? as f32);
                }
                b"data" => {
                    let sample = |bytes: &[u8; 2]| f32::from(i16::from_le_bytes(*bytes)) / 32768.0;
                    samples = Some(chunk.as_chunks().0.iter().map(sample).collect::<Vec<_>>());
                }
                // The file names the last sample that is still played.
                b"smpl" => repeats = Some((number(chunk, 44)? as usize, number(chunk, 48)? as usize + 1)),
                _ => {}
            }
            // Chunks begin at even places.
            rest = rest.get(8 + size + size % 2..).unwrap_or_default();
        }
        let (samples, (repeats_from, repeats_until)) = (samples?, repeats?);
        let is_right = repeats_from < repeats_until && repeats_until <= samples.len();
        is_right.then_some(Self { samples, rate: rate?, repeats_from, repeats_until })
    }

    /// The sound between two samples.
    pub fn at(&self, place: f64) -> f32 {
        let i = place as usize;
        let next = if i + 1 >= self.repeats_until { self.repeats_from } else { i + 1 };
        let part = (place - i as f64) as f32;
        self.samples[i] * (1.0 - part) + self.samples[next] * part
    }

    /// Goes on from a place, back to the part that repeats when it is over.
    pub fn after(&self, place: f64, samples: f64) -> f64 {
        let next = place + samples;
        if next < self.repeats_until as f64 { next } else { next - (self.repeats_until - self.repeats_from) as f64 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_begins_with_setting_off_and_repeats_the_rest() {
        let eso = Recording::eso();
        assert_eq!((eso.rate, eso.samples.len()), (48000.0, 1_584_000));
        assert_eq!((eso.repeats_from, eso.repeats_until), (1_068_000, 1_584_000));
        assert!(eso.samples.iter().any(|sample| sample.abs() > 0.1));
        let mut place = 0.0;
        for _ in 0..4_000_000 {
            place = eso.after(place, 1.12);
            assert!((place as usize) < eso.repeats_until);
        }
        assert!(place >= eso.repeats_from as f64);
    }

    #[test]
    fn other_files_are_refused() {
        for file in [&b""[..], b"RIFF", &[0; 100], b"RIFF    WAVEfmt \xff\xff\xff\xff"] {
            assert!(Recording::read(file).is_none());
        }
    }
}
