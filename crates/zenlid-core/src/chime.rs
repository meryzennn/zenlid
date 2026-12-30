//! The timer's own sound, computed instead of shipped as an audio file.

use std::f32::consts::TAU;

const RATE: u32 = 22_050;
/// G5, C6 and E6.
const NOTES: [f32; 3] = [783.99, 1046.5, 1318.51];
const NOTE_GAP: f32 = 0.14;
const REPEAT_AFTER: f32 = 1.1;
const SECONDS: f32 = 2.8;
const PEAK: f32 = 0.5;

/// One struck bell. The higher partials fade first, which keeps the tail soft.
fn bell(frequency: f32, t: f32) -> f32 {
    let partial =
        |n: f32, level: f32, fade: f32| level * (TAU * frequency * n * t).sin() * (-t / fade).exp();
    let attack = (t / 0.004).min(1.0);
    attack * (partial(1.0, 1.0, 0.35) + partial(2.0, 0.35, 0.18) + partial(3.0, 0.12, 0.09))
}

/// Three rising notes, played twice, as a mono 16-bit WAV file. The volume goes up to 1.
#[must_use]
pub fn timer(volume: f32) -> Vec<u8> {
    let count = (SECONDS * RATE as f32) as u32;
    let samples: Vec<f32> = (0..count)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let mut sum = 0.0;
            for round in [0.0, REPEAT_AFTER] {
                for (n, frequency) in NOTES.into_iter().enumerate() {
                    let since = t - round - n as f32 * NOTE_GAP;
                    if since > 0.0 {
                        sum += bell(frequency, since);
                    }
                }
            }
            // End in silence instead of a click.
            sum * ((SECONDS - t) / 0.1).min(1.0)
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
    fn timer_sound_is_a_complete_file_without_clipping_or_clicks() {
        let wav = timer(1.0);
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
