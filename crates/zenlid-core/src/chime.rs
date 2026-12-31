//! Zenlid's own sounds, computed instead of shipped as audio files.

use std::f32::consts::TAU;

const RATE: u32 = 22_050;
const PEAK: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Something waits for the person.
    Attention,
    /// Something is finished and can wait.
    Done,
    Timer,
    /// It is time for a prayer.
    Prayer,
}

/// A struck note: its frequency, its start in seconds, and how slowly it fades.
type Note = (f32, f32, f32);

impl Tone {
    /// The notes, and the length of the whole sound in seconds.
    fn score(self) -> (&'static [Note], f32) {
        match self {
            // E5 and B5, asked twice.
            Self::Attention => (
                &[
                    (659.25, 0.0, 0.12),
                    (987.77, 0.1, 0.2),
                    (659.25, 0.34, 0.12),
                    (987.77, 0.44, 0.42),
                ],
                1.5,
            ),
            // C6 falls to G5 and rests on C5.
            Self::Done => (
                &[
                    (1046.5, 0.0, 0.22),
                    (783.99, 0.13, 0.3),
                    (523.25, 0.26, 0.5),
                ],
                1.5,
            ),
            // G5, C6 and E6, played twice.
            Self::Timer => (
                &[
                    (783.99, 0.0, 0.35),
                    (1046.5, 0.14, 0.35),
                    (1318.51, 0.28, 0.35),
                    (783.99, 1.1, 0.35),
                    (1046.5, 1.24, 0.35),
                    (1318.51, 1.38, 0.35),
                ],
                2.8,
            ),
            // D5, A5 and F#5, slow and left to ring.
            Self::Prayer => (
                &[
                    (587.33, 0.0, 0.9),
                    (880.0, 0.55, 1.0),
                    (739.99, 1.15, 1.1),
                    (587.33, 1.9, 1.5),
                ],
                4.2,
            ),
        }
    }
}

/// One struck bell. The higher partials fade first, which keeps the tail soft.
fn bell(frequency: f32, t: f32, fade: f32) -> f32 {
    let partial =
        |n: f32, level: f32, fade: f32| level * (TAU * frequency * n * t).sin() * (-t / fade).exp();
    let attack = (t / 0.004).min(1.0);
    attack
        * (partial(1.0, 1.0, fade)
            + partial(2.0, 0.35, fade * 0.5)
            + partial(3.0, 0.12, fade * 0.25))
}

/// A mono 16-bit WAV file. The volume goes up to 1.
#[must_use]
pub fn wav(tone: Tone, volume: f32) -> Vec<u8> {
    let (notes, seconds) = tone.score();
    let count = (seconds * RATE as f32) as u32;
    let samples: Vec<f32> = (0..count)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let sum: f32 = notes
                .iter()
                .filter(|(_, start, _)| t > *start)
                .map(|&(frequency, start, fade)| bell(frequency, t - start, fade))
                .sum();
            // End in silence instead of a click.
            sum * ((seconds - t) / 0.1).min(1.0)
        })
        .collect();
    let loudest = samples.iter().fold(0.0, |max: f32, s| max.max(s.abs()));
    let scale = volume * PEAK * f32::from(i16::MAX) / loudest;

    let bytes = count * 2;
    let mut wav = Vec::with_capacity(44 + bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    // PCM, one channel.
    wav.extend_from_slice(&[1, 0, 1, 0]);
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 2).to_le_bytes());
    // Two bytes per frame, 16 bits per sample.
    wav.extend_from_slice(&[2, 0, 16, 0]);
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&bytes.to_le_bytes());
    for sample in samples {
        wav.extend_from_slice(&((sample * scale) as i16).to_le_bytes());
    }
    wav
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_complete_files_without_clipping_or_clicks() {
        for tone in [Tone::Attention, Tone::Done, Tone::Timer, Tone::Prayer] {
            let wav = wav(tone, 1.0);
            let size = |at: usize| u32::from_le_bytes(wav[at..at + 4].try_into().unwrap()) as usize;
            assert_eq!((&wav[..4], &wav[8..16]), (&b"RIFF"[..], &b"WAVEfmt "[..]));
            assert_eq!((size(4), size(40)), (wav.len() - 8, wav.len() - 44));
            let samples: Vec<i16> = wav[44..]
                .as_chunks()
                .0
                .iter()
                .map(|b| i16::from_le_bytes(*b))
                .collect();
            let loudest = samples.iter().map(|s| s.unsigned_abs()).max().unwrap();
            assert!((16_000..=16_384).contains(&loudest), "{loudest}");
            assert_eq!(samples[0], 0);
            assert!(samples.last().unwrap().unsigned_abs() < 40);
        }
    }
}
