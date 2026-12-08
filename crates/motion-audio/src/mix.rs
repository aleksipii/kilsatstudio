//! Fades, panning, ducking and peak measurement on whole sample frames.
//! A clip with no pan, fade or ducking contributes exactly what
//! [`crate::mix_timeline`] would, so neutral settings never change a mix.
use crate::{AudioBuffer, AudioError, WaveformPeak};

/// A mono source placed on the output clock. `duration_frames` is the played
/// length; fades are measured against it.
#[derive(Clone, Copy, Debug)]
pub struct ShapedClip<'a> {
    pub samples: &'a [f32],
    pub start_frame: u64,
    pub trim_start_frame: u64,
    pub duration_frames: u64,
    pub gain: f32,
    /// `-1..1`; must be `0` for mono output.
    pub pan: f32,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    /// Whether the ducking envelope applies to this clip.
    pub ducked: bool,
}

/// Gain envelope that falls to `gain` while any of the `keys` intervals plays.
#[derive(Clone, Copy, Debug)]
pub struct Duck<'a> {
    pub gain: f32,
    pub attack_frames: u64,
    pub release_frames: u64,
    /// Half-open output frame intervals, typically one per dialogue line.
    pub keys: &'a [(u64, u64)],
}

/// Balance law: the centre keeps unity gain on both sides, so unpanned sources
/// sound the same in a stereo mix as in a mono one.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    ((1.0 - pan).min(1.0), (1.0 + pan).min(1.0))
}

/// Linear fade weight at `index` of a clip `length` frames long. A fade-in
/// starts at zero; a fade-out would reach zero on the frame after the clip.
pub fn fade_weight(index: u64, length: u64, fade_in: u64, fade_out: u64) -> f32 {
    let mut weight = 1.0;
    if index < fade_in {
        weight *= index as f32 / fade_in as f32;
    }
    let remaining = length.saturating_sub(index);
    if remaining < fade_out {
        weight *= remaining as f32 / fade_out as f32;
    }
    weight
}

fn envelope(duck: &Duck<'_>, total: usize) -> Result<Vec<f32>, AudioError> {
    if !(0.0..=1.0).contains(&duck.gain) {
        return Err(AudioError("ducking gain must be within 0..1".into()));
    }
    let mut values = allocate(total)?;
    values.fill(1.0);
    let depth = 1.0 - duck.gain;
    for &(start, end) in duck.keys {
        if end <= start {
            continue;
        }
        let first = start.saturating_sub(duck.attack_frames);
        let last = end.saturating_add(duck.release_frames).min(total as u64);
        for frame in first..last {
            let gain = if frame < start {
                1.0 - depth * (1.0 - (start - frame) as f32 / duck.attack_frames as f32)
            } else if frame < end {
                duck.gain
            } else {
                duck.gain + depth * ((frame - end) as f32 / duck.release_frames as f32)
            };
            let value = &mut values[frame as usize];
            *value = value.min(gain);
        }
    }
    Ok(values)
}

fn allocate(count: usize) -> Result<Vec<f32>, AudioError> {
    let mut samples = Vec::new();
    samples
        .try_reserve_exact(count)
        .map_err(|_| AudioError("mix allocation failed".into()))?;
    samples.resize(count, 0.0_f32);
    Ok(samples)
}

/// Sums the clips in order into mono or interleaved stereo. Headroom is kept in
/// `f32`; only WAV writing clips.
pub fn mix_shaped(
    clips: &[ShapedClip<'_>],
    duck: Option<&Duck<'_>>,
    sample_rate: u32,
    channels: u16,
    total_frames: usize,
) -> Result<AudioBuffer, AudioError> {
    if sample_rate == 0 || !(1..=2).contains(&channels) {
        return Err(AudioError("invalid output format".into()));
    }
    let out = usize::from(channels);
    let mut samples = allocate(
        total_frames
            .checked_mul(out)
            .ok_or_else(|| AudioError("mix length overflow".into()))?,
    )?;
    let ducking = duck.map(|d| envelope(d, total_frames)).transpose()?;
    for clip in clips {
        if !clip.gain.is_finite()
            || !(-1.0..=1.0).contains(&clip.pan)
            || (channels == 1 && clip.pan != 0.0)
        {
            return Err(AudioError("invalid clip gain or pan".into()));
        }
        if clip
            .trim_start_frame
            .checked_add(clip.duration_frames)
            .is_none_or(|end| end > clip.samples.len() as u64)
        {
            return Err(AudioError("clip exceeds source duration".into()));
        }
        if clip.start_frame >= total_frames as u64 {
            continue;
        }
        let start = clip.start_frame as usize;
        let trim = clip.trim_start_frame as usize;
        let length = (clip.duration_frames as usize).min(total_frames - start);
        let (left, right) = pan_gains(clip.pan);
        for index in 0..length {
            let mut value = clip.samples[trim + index]
                * clip.gain
                * fade_weight(
                    index as u64,
                    clip.duration_frames,
                    clip.fade_in_frames,
                    clip.fade_out_frames,
                );
            if let (true, Some(envelope)) = (clip.ducked, &ducking) {
                value *= envelope[start + index];
            }
            let target = (start + index) * out;
            for (channel, side) in [left, right].into_iter().take(out).enumerate() {
                samples[target + channel] += value * side;
                if !samples[target + channel].is_finite() {
                    return Err(AudioError("mix overflow".into()));
                }
            }
        }
    }
    Ok(AudioBuffer {
        sample_rate,
        channels,
        samples,
    })
}

/// Largest absolute sample behind a waveform, across all channels. Waveform
/// bins keep every extreme, so this is the exact sample peak (not true peak).
pub fn sample_peak(peaks: &[WaveformPeak]) -> f32 {
    peaks
        .iter()
        .fold(0.0, |peak, p| peak.max(-p.min).max(p.max))
}

/// Decibels relative to full scale; `None` for silence.
pub fn dbfs(peak: f32) -> Option<f32> {
    (peak > 0.0).then(|| 20.0 * peak.log10())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mix_timeline, waveform_peaks, MixClip};

    fn clip(samples: &[f32]) -> ShapedClip<'_> {
        ShapedClip {
            samples,
            start_frame: 0,
            trim_start_frame: 0,
            duration_frames: samples.len() as u64,
            gain: 1.0,
            pan: 0.0,
            fade_in_frames: 0,
            fade_out_frames: 0,
            ducked: false,
        }
    }

    #[test]
    fn neutral_settings_match_the_plain_mixer_bit_for_bit() {
        let source: Vec<f32> = (0..97).map(|i| (i as f32 * 0.37).sin() * 0.8).collect();
        let audio = AudioBuffer {
            sample_rate: 24_000,
            channels: 1,
            samples: source.clone(),
        };
        let placements = [(0, 0, 97, 1.0), (13, 5, 60, 0.3), (90, 0, 97, 1.7)];
        let plain: Vec<_> = placements
            .iter()
            .map(|&(start, trim, length, gain)| MixClip {
                audio: audio.clone(),
                start_frame: start,
                trim_start_frame: trim,
                duration_frames: Some(length.min(97 - trim)),
                gain,
            })
            .collect();
        let shaped: Vec<_> = placements
            .iter()
            .map(|&(start, trim, length, gain)| ShapedClip {
                start_frame: start,
                trim_start_frame: trim,
                duration_frames: length.min(97 - trim),
                gain,
                ..clip(&source)
            })
            .collect();
        assert_eq!(
            mix_shaped(&shaped, None, 24_000, 1, 128).unwrap().samples,
            mix_timeline(&plain, 24_000, 1, 128).unwrap().samples
        );
    }

    #[test]
    fn fades_are_sample_exact_against_the_played_length() {
        let source = [1.0; 8];
        let faded = ShapedClip {
            start_frame: 1,
            duration_frames: 6,
            fade_in_frames: 2,
            fade_out_frames: 4,
            ..clip(&source)
        };
        let mixed = mix_shaped(&[faded], None, 24_000, 1, 8).unwrap();
        assert_eq!(mixed.samples, [0.0, 0.0, 0.5, 1.0, 0.75, 0.5, 0.25, 0.0]);
    }

    #[test]
    fn pan_uses_a_unity_centre_balance_law() {
        assert_eq!(pan_gains(0.0), (1.0, 1.0));
        assert_eq!(pan_gains(-1.0), (1.0, 0.0));
        assert_eq!(pan_gains(0.5), (0.5, 1.0));
        let source = [0.5, -0.5];
        let panned = ShapedClip {
            pan: 1.0,
            ..clip(&source)
        };
        let mixed = mix_shaped(&[panned, clip(&source)], None, 24_000, 2, 2).unwrap();
        assert_eq!(mixed.samples, [0.5, 1.0, -0.5, -1.0]);
        assert!(mix_shaped(&[panned], None, 24_000, 1, 2).is_err());
    }

    #[test]
    fn ducking_ramps_around_keys_and_spares_other_clips() {
        let music = [1.0; 12];
        let ducked = ShapedClip {
            ducked: true,
            ..clip(&music)
        };
        let duck = Duck {
            gain: 0.5,
            attack_frames: 2,
            release_frames: 4,
            keys: &[(4, 6)],
        };
        let mixed = mix_shaped(&[ducked], Some(&duck), 24_000, 1, 12).unwrap();
        assert_eq!(
            mixed.samples,
            [1.0, 1.0, 1.0, 0.75, 0.5, 0.5, 0.5, 0.625, 0.75, 0.875, 1.0, 1.0]
        );
        let spared = mix_shaped(&[clip(&music)], Some(&duck), 24_000, 1, 12).unwrap();
        assert_eq!(spared.samples, music);
        // Instant ramps and overlapping keys take the lowest gain once.
        let instant = Duck {
            attack_frames: 0,
            release_frames: 0,
            keys: &[(1, 3), (2, 4)],
            ..duck
        };
        let mixed = mix_shaped(&[ducked], Some(&instant), 24_000, 1, 5).unwrap();
        assert_eq!(mixed.samples, [1.0, 0.5, 0.5, 0.5, 1.0]);
    }

    #[test]
    fn peak_includes_both_signs_and_overs() {
        let audio = AudioBuffer {
            sample_rate: 24_000,
            channels: 2,
            samples: vec![0.1, -1.5, 0.2, 0.3],
        };
        let peak = sample_peak(&waveform_peaks(&audio, 1).unwrap());
        assert_eq!(peak, 1.5);
        assert!((dbfs(peak).unwrap() - 3.5218).abs() < 1e-3);
        assert_eq!(dbfs(0.0), None);
    }
}
