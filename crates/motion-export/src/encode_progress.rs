//! Pure helpers for the FFmpeg encode stage: a timeout that scales with the output
//! duration and a parser for FFmpeg's machine-readable `-progress` stream. Neither
//! touches frame timing; they only observe and bound the encoder process.
use crate::Error;
use std::time::Duration;

/// Shortest encode timeout; also the previous fixed limit, so short exports are unchanged.
pub const MIN_ENCODE_TIMEOUT: Duration = Duration::from_secs(300);
/// Longest encode timeout, matching the ceiling accepted by the ProRes options.
pub const MAX_ENCODE_TIMEOUT: Duration = Duration::from_secs(4 * 3600);
/// Allowed encode time per second of output, on top of the floor.
const ENCODE_SECONDS_PER_OUTPUT_SECOND: f64 = 30.0;

/// Encode timeout for `output_seconds` of video: the floor plus a per-second allowance,
/// clamped to the ceiling. Non-finite or negative durations are typed errors.
pub fn encode_timeout(output_seconds: f64) -> Result<Duration, Error> {
    if !output_seconds.is_finite() || output_seconds < 0.0 {
        return Err(Error::InvalidDuration {
            seconds: output_seconds,
        });
    }
    let seconds =
        MIN_ENCODE_TIMEOUT.as_secs_f64() + output_seconds * ENCODE_SECONDS_PER_OUTPUT_SECOND;
    // Clamp before converting: `from_secs_f64` panics on values beyond `u64` seconds.
    Ok(Duration::from_secs_f64(
        seconds.min(MAX_ENCODE_TIMEOUT.as_secs_f64()),
    ))
}

/// Timeout for an encode of `frames` frames at `fps`: the caller's explicit limit when
/// given, otherwise the scaled [`encode_timeout`]. A zero `fps` is treated as 1.
pub fn timeout_for_frames(
    explicit: Option<Duration>,
    frames: u64,
    fps: u32,
) -> Result<Duration, Error> {
    match explicit {
        Some(limit) => Ok(limit),
        None => encode_timeout(frames as f64 / f64::from(fps.max(1))),
    }
}

/// One meaningful line of FFmpeg `-progress` output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressLine {
    /// `frame=N`: frames written so far.
    Frame(u64),
    /// `progress=end`: FFmpeg finished writing.
    End,
}

/// Parse one `key=value` line of `-progress` output; unrelated keys, `progress=continue`
/// and malformed values yield `None`.
pub fn parse_progress_line(line: &str) -> Option<ProgressLine> {
    let (key, value) = line.trim().split_once('=')?;
    match (key.trim(), value.trim()) {
        ("frame", value) => value.parse().ok().map(ProgressLine::Frame),
        ("progress", "end") => Some(ProgressLine::End),
        _ => None,
    }
}

/// Fraction in `0.0..=1.0` of `encoded` frames out of `total`; an empty export is complete.
pub fn fraction(encoded: u64, total: u64) -> f64 {
    if total == 0 {
        1.0
    } else {
        (encoded.min(total) as f64) / total as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeout_has_floor_scales_and_is_capped() {
        assert_eq!(encode_timeout(0.0).unwrap(), MIN_ENCODE_TIMEOUT);
        assert_eq!(encode_timeout(10.0).unwrap(), Duration::from_secs(600));
        assert!(encode_timeout(120.0).unwrap() > encode_timeout(60.0).unwrap());
        assert_eq!(encode_timeout(1.0e9).unwrap(), MAX_ENCODE_TIMEOUT);
    }

    #[test]
    fn timeout_rejects_non_finite_and_negative_durations() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.5] {
            assert!(matches!(
                encode_timeout(bad),
                Err(Error::InvalidDuration { .. })
            ));
        }
    }

    #[test]
    fn frame_timeout_is_scaled_unless_explicit() {
        // 240 frames at 24 fps is 10 s of output: 300 s floor + 10 * 30 s.
        assert_eq!(
            timeout_for_frames(None, 240, 24).unwrap(),
            Duration::from_secs(600)
        );
        assert_eq!(timeout_for_frames(None, 0, 24).unwrap(), MIN_ENCODE_TIMEOUT);
        assert_eq!(
            timeout_for_frames(None, 24, 0).unwrap(),
            Duration::from_secs(1020) // 24 s of output at 1 fps
        );
        assert_eq!(
            timeout_for_frames(Some(Duration::from_secs(7)), 240, 24).unwrap(),
            Duration::from_secs(7)
        );
        assert!(timeout_for_frames(None, u64::MAX, 1).unwrap() <= MAX_ENCODE_TIMEOUT);
    }

    #[test]
    fn parses_fixture_progress_block() {
        let fixture = "frame=12\nfps=24.00\nstream_0_0_q=-1.0\nbitrate=N/A\ntotal_size=4096\n\
                       out_time_us=500000\nspeed=1.2x\nprogress=continue\n\
                       frame=24\nprogress=end\n";
        let parsed: Vec<_> = fixture.lines().filter_map(parse_progress_line).collect();
        assert_eq!(
            parsed,
            [
                ProgressLine::Frame(12),
                ProgressLine::Frame(24),
                ProgressLine::End
            ]
        );
    }

    #[test]
    fn ignores_malformed_lines() {
        for line in [
            "",
            "frame=",
            "frame=abc",
            "frame=-3",
            "garbage",
            "progress=continue",
        ] {
            assert_eq!(parse_progress_line(line), None, "{line}");
        }
        assert_eq!(
            parse_progress_line(" frame=7\r"),
            Some(ProgressLine::Frame(7))
        );
    }

    #[test]
    fn fraction_is_clamped() {
        assert_eq!(fraction(0, 0), 1.0);
        assert_eq!(fraction(12, 24), 0.5);
        assert_eq!(fraction(30, 24), 1.0);
    }
}
