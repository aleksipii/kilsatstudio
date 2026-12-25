//! GIF and WebM (VP9) delivery through a caller-selected local FFmpeg.
//!
//! The PNG frames are produced by the normal sequence export on the shared clock;
//! this module only encodes them. FFmpeg is never searched for on PATH, downloaded
//! or run through a shell.
//!
//! * GIF uses FFmpeg's native `gif` encoder with a two-pass palette
//!   (`palettegen`/`paletteuse`, fixed Bayer dither so output is repeatable). GIF has
//!   no audio and stores frame delays in whole hundredths of a second, so rates that
//!   do not divide 100 (24 fps = 4.17 cs) are rounded by the encoder; the manifest
//!   records the nominal rate.
//! * WebM uses `libvpx-vp9` and, with audio, `libopus`. The FFmpeg bundled with the
//!   app is built with libx264 only, so WebM needs a user-selected FFmpeg that has
//!   these encoders; a missing encoder is reported by the error message.
use super::*;
use crate::encode_progress::timeout_for_frames;
use std::{
    process::{Command, Stdio},
    time::Duration,
};

/// Animated output container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimatedFormat {
    Gif,
    WebM,
}

impl AnimatedFormat {
    pub fn extension(self) -> &'static str {
        match self {
            AnimatedFormat::Gif => "gif",
            AnimatedFormat::WebM => "webm",
        }
    }
    /// Name written to manifests.
    pub fn name(self) -> &'static str {
        match self {
            AnimatedFormat::Gif => "gif",
            AnimatedFormat::WebM => "webm_vp9",
        }
    }
}

/// Explicit encode settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnimatedOptions {
    pub format: AnimatedFormat,
    /// Scale to this width keeping the aspect ratio (even result); `None` keeps size.
    pub max_width: Option<u32>,
    /// WebM constant-quality value (`-crf`, 0 best .. 63 worst).
    pub crf: u8,
    /// Hard cap for the output file; FFmpeg stops at this size and the export fails.
    pub max_bytes: u64,
    /// Wall-clock limit for the FFmpeg process. `None` scales with the output length
    /// (see [`crate::encode_timeout`]).
    pub timeout: Option<Duration>,
}

impl AnimatedOptions {
    pub const MIN_BYTES: u64 = 64 * 1024;
    pub const MAX_BYTES: u64 = 4 * 1024 * 1024 * 1024;

    pub fn new(format: AnimatedFormat) -> Self {
        Self {
            format,
            max_width: None,
            crf: 32,
            max_bytes: 512 * 1024 * 1024,
            timeout: None,
        }
    }
    fn validate(&self, width: u32, height: u32) -> Result<(), Error> {
        if !(Self::MIN_BYTES..=Self::MAX_BYTES).contains(&self.max_bytes) {
            return Err(invalid(
                "animated output cap must be between 64 KiB and 4 GiB",
            ));
        }
        if let Some(timeout) = self.timeout {
            if timeout < Duration::from_secs(1) || timeout > Duration::from_secs(4 * 3600) {
                return Err(invalid(
                    "animated export timeout must be between 1 second and 4 hours",
                ));
            }
        }
        if width == 0 || height == 0 {
            return Err(invalid("animated export requires a non-empty frame"));
        }
        if self.crf > 63 {
            return Err(invalid("WebM quality (crf) must be 0..=63"));
        }
        if let Some(max) = self.max_width {
            if !(16..=16384).contains(&max) {
                return Err(invalid("animated export width must be 16..=16384"));
            }
        }
        Ok(())
    }
}

/// Input frames and output name, all relative to the export directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnimatedFrames<'a> {
    /// FFmpeg image-sequence pattern, e.g. `frame-%06d.png`.
    pub pattern: &'a str,
    pub start_number: u64,
    pub fps: u32,
    /// Number of frames in the sequence; scales the default timeout and the progress
    /// total. Zero means unknown and gives the minimum timeout.
    pub frame_count: u64,
    /// Optional WAV; used by WebM only (GIF has no audio and ignores it).
    pub audio: Option<&'a str>,
    /// Output file name; the extension must match the format.
    pub output: &'a str,
}

fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.contains(['/', '\\', '\0'])
        && name != "."
        && name != ".."
}

/// Video filter chain for the given options (pure, unit-tested).
pub(crate) fn filter_graph(options: &AnimatedOptions) -> String {
    let scale = options
        .max_width
        .map(|w| format!("scale='min({w},iw)':-2:flags=lanczos"));
    match options.format {
        AnimatedFormat::Gif => {
            let head = scale.map(|s| format!("{s},")).unwrap_or_default();
            format!(
                "{head}split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle"
            )
        }
        AnimatedFormat::WebM => scale
            .map(|s| format!("{s},format=yuv420p"))
            .unwrap_or_else(|| "scale=trunc(iw/2)*2:trunc(ih/2)*2,format=yuv420p".to_owned()),
    }
}

/// Encode an existing numbered PNG sequence in `directory`. Blocking; run it off the
/// UI thread. The output must not exist; it is removed again if encoding fails.
pub fn encode_animated_frames(
    directory: &Path,
    frames: &AnimatedFrames<'_>,
    width: u32,
    height: u32,
    options: &AnimatedOptions,
    ffmpeg: &Path,
    cancel: &CancellationToken,
) -> Result<PathBuf, Error> {
    encode_animated_frames_progress(
        directory,
        frames,
        width,
        height,
        options,
        ffmpeg,
        cancel,
        &mut |_| {},
    )
}

/// As [`encode_animated_frames`], reporting FFmpeg's encoded-frame count through `progress`.
#[allow(clippy::too_many_arguments)]
pub fn encode_animated_frames_progress(
    directory: &Path,
    frames: &AnimatedFrames<'_>,
    width: u32,
    height: u32,
    options: &AnimatedOptions,
    ffmpeg: &Path,
    cancel: &CancellationToken,
    progress: &mut dyn FnMut(Progress),
) -> Result<PathBuf, Error> {
    check(cancel)?;
    if !ffmpeg.is_absolute() || !ffmpeg.is_file() {
        return Err(Error::EncoderUnavailable {
            path: ffmpeg.to_path_buf(),
        });
    }
    options.validate(width, height)?;
    if frames.fps == 0 || frames.fps > 120 {
        return Err(invalid("animated export frame rate must be 1..=120 fps"));
    }
    let suffix = format!(".{}", options.format.extension());
    if !plain_name(frames.pattern)
        || !plain_name(frames.output)
        || !frames.output.ends_with(&suffix)
        || frames.audio.is_some_and(|a| !plain_name(a))
    {
        return Err(invalid(format!(
            "animated frames, audio and {suffix} output must be plain names inside the export directory"
        )));
    }
    let directory = fs::canonicalize(directory)?;
    let output = directory.join(frames.output);
    if output.exists() {
        return Err(invalid("animated output already exists"));
    }
    let mut command = Command::new(ffmpeg);
    command
        .args([
            "-nostdin",
            "-v",
            "error",
            "-nostats",
            "-progress",
            "pipe:1",
            "-n",
            "-protocol_whitelist",
            "file,pipe",
            "-framerate",
        ])
        .arg(frames.fps.to_string())
        .arg("-start_number")
        .arg(frames.start_number.to_string())
        .arg("-i")
        .arg(directory.join(frames.pattern));
    let with_audio = options.format == AnimatedFormat::WebM && frames.audio.is_some();
    if let (true, Some(audio)) = (with_audio, frames.audio) {
        command.arg("-i").arg(directory.join(audio));
    }
    command.args(["-map", "0:v:0"]);
    if with_audio {
        command.args(["-map", "1:a:0", "-c:a", "libopus", "-b:a", "96k"]);
    }
    match options.format {
        AnimatedFormat::Gif => {
            command
                .args(["-vf"])
                .arg(filter_graph(options))
                .args(["-loop", "0", "-f", "gif"]);
        }
        AnimatedFormat::WebM => {
            command
                .args(["-vf"])
                .arg(filter_graph(options))
                .args(["-c:v", "libvpx-vp9", "-b:v", "0", "-crf"])
                .arg(options.crf.to_string())
                .args(["-row-mt", "0", "-threads", "1", "-f", "webm"]);
        }
    }
    command
        .arg("-fs")
        .arg(options.max_bytes.to_string())
        .arg(&output)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let timeout = timeout_for_frames(options.timeout, frames.frame_count, frames.fps)?;
    let child = command.spawn()?;
    let result =
        media::wait_encoder_with_progress(child, cancel, timeout, frames.frame_count, progress)
            .and_then(|status| {
                check(cancel)?;
                if !status.success() {
                    return Err(invalid(format!(
                "FFmpeg {} encoding failed ({status}); check that this FFmpeg build includes {}",
                options.format.extension(),
                match options.format {
                    AnimatedFormat::Gif => "the gif encoder",
                    AnimatedFormat::WebM => "libvpx-vp9 and libopus",
                }
            )));
                }
                let length = fs::metadata(&output)?.len();
                if length == 0 || length >= options.max_bytes {
                    return Err(invalid(
                        "animated output is empty or reached the configured byte cap",
                    ));
                }
                Ok(())
            });
    match result {
        Ok(()) => Ok(output),
        Err(error) => {
            if output.exists() {
                let _ = fs::remove_file(&output);
            }
            Err(error)
        }
    }
}

/// Export the project sequence as PNG/WAV (same frames as the MP4 path) and encode
/// `sequence.gif` or `sequence.webm`. `sequence.json` records format and codecs.
/// Creates `destination`; removes only its own directory on failure.
#[allow(clippy::too_many_arguments)]
pub fn export_animated_sequence(
    script: &Script,
    rendered: &[RenderedScene],
    art: Option<&ArtContext>,
    destination: &Path,
    ffmpeg: &Path,
    options: &AnimatedOptions,
    cancel: &CancellationToken,
    mut progress: impl FnMut(Progress),
    captions: CaptionMode,
) -> Result<Report, Error> {
    check(cancel)?;
    if !ffmpeg.is_absolute() || !ffmpeg.is_file() {
        return Err(Error::EncoderUnavailable {
            path: ffmpeg.to_path_buf(),
        });
    }
    options.validate(script.project.width, script.project.height)?;
    let report = sequence::export_png_sequence_captions(
        script,
        rendered,
        art,
        destination,
        cancel,
        &mut progress,
        captions,
    )?;
    let name = format!("sequence.{}", options.format.extension());
    let result = (|| {
        encode_animated_frames_progress(
            destination,
            &AnimatedFrames {
                pattern: "frame-%06d.png",
                start_number: 0,
                fps: script.project.fps,
                frame_count: report.frame_count,
                audio: Some("audio.wav"),
                output: &name,
            },
            script.project.width,
            script.project.height,
            options,
            ffmpeg,
            cancel,
            &mut progress,
        )?;
        let path = destination.join("sequence.json");
        let mut manifest: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
        manifest["video_encoded"] = true.into();
        manifest["video_file"] = name.clone().into();
        manifest["video_codec"] = options.format.name().into();
        manifest["audio_codec"] = match options.format {
            AnimatedFormat::Gif => serde_json::Value::Null,
            AnimatedFormat::WebM => "opus".into(),
        };
        let bytes = bounded_json(&manifest, 8 * 1024 * 1024)?;
        fs::write(path, bytes)?;
        Ok(report)
    })();
    discard_partial(destination, result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_graphs_are_fixed_and_scale_only_down() {
        let mut gif = AnimatedOptions::new(AnimatedFormat::Gif);
        assert!(filter_graph(&gif).starts_with("split[a][b]"));
        gif.max_width = Some(480);
        let graph = filter_graph(&gif);
        assert!(graph.starts_with("scale='min(480,iw)':-2:flags=lanczos,split"));
        assert!(graph.contains("bayer_scale=5"));
        let webm = AnimatedOptions::new(AnimatedFormat::WebM);
        assert_eq!(
            filter_graph(&webm),
            "scale=trunc(iw/2)*2:trunc(ih/2)*2,format=yuv420p"
        );
    }

    #[test]
    fn invalid_options_and_paths_fail_before_output() {
        let fake = std::env::current_exe().unwrap();
        let cancel = CancellationToken::new();
        let dir = Path::new(".");
        let frames = |output| AnimatedFrames {
            pattern: "frame-%06d.png",
            start_number: 0,
            fps: 24,
            frame_count: 0,
            audio: None,
            output,
        };
        let gif = AnimatedOptions::new(AnimatedFormat::Gif);
        let run = |frames: &AnimatedFrames<'_>, options: &AnimatedOptions, ffmpeg: &Path| {
            encode_animated_frames(dir, frames, 8, 8, options, ffmpeg, &cancel)
                .unwrap_err()
                .to_string()
        };
        assert!(run(&frames("../a.gif"), &gif, &fake).contains("plain names"));
        assert!(run(&frames("a.webm"), &gif, &fake).contains(".gif output"));
        let mut bad = gif.clone();
        bad.max_bytes = 1;
        assert!(run(&frames("a.gif"), &bad, &fake).contains("cap"));
        bad = AnimatedOptions::new(AnimatedFormat::WebM);
        bad.crf = 64;
        assert!(run(&frames("a.webm"), &bad, &fake).contains("crf"));
        bad = gif.clone();
        bad.max_width = Some(4);
        assert!(run(&frames("a.gif"), &bad, &fake).contains("width"));
        let mut fast = frames("a.gif");
        fast.fps = 0;
        assert!(run(&fast, &gif, &fake).contains("frame rate"));
        assert!(run(&frames("a.gif"), &gif, Path::new("ffmpeg")).contains("FFmpeg"));
        cancel.cancel();
        assert!(matches!(
            encode_animated_frames(dir, &frames("a.gif"), 8, 8, &gif, &fake, &cancel),
            Err(Error::Cancelled)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn cancellation_kills_encoder_and_removes_partial_output() {
        use std::os::unix::fs::PermissionsExt;
        let directory = crate::tests::destination();
        fs::create_dir(&directory).unwrap();
        let encoder = crate::tests::destination();
        fs::write(
            &encoder,
            b"#!/bin/sh\nfor last; do :; done\nprintf x > \"$last\"\nwhile :; do :; done\n",
        )
        .unwrap();
        fs::set_permissions(&encoder, fs::Permissions::from_mode(0o700)).unwrap();
        let token = CancellationToken::new();
        let result = std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(100));
                token.cancel();
            });
            encode_animated_frames(
                &directory,
                &AnimatedFrames {
                    pattern: "frame-%06d.png",
                    start_number: 0,
                    fps: 24,
                    frame_count: 0,
                    audio: None,
                    output: "out.webm",
                },
                8,
                8,
                &AnimatedOptions::new(AnimatedFormat::WebM),
                &encoder,
                &token,
            )
        });
        assert!(matches!(result, Err(Error::Cancelled)));
        assert!(!directory.join("out.webm").exists());
        fs::remove_file(encoder).unwrap();
        fs::remove_dir_all(directory).unwrap();
    }

    /// Fake encoder: prints a `-progress` block (one count above the total), writes the
    /// output (last argument) and exits. No real FFmpeg is involved.
    #[cfg(unix)]
    #[test]
    fn animated_progress_is_forwarded_and_default_timeout_is_scaled() {
        use std::os::unix::fs::PermissionsExt;
        let directory = crate::tests::destination();
        fs::create_dir(&directory).unwrap();
        let encoder = crate::tests::destination();
        fs::write(
            &encoder,
            b"#!/bin/sh\nfor last; do :; done\nprintf 'frame=1\\nprogress=continue\\nframe=99\\nprogress=end\\n'\nsleep 0.3\nprintf x > \"$last\"\n",
        )
        .unwrap();
        fs::set_permissions(&encoder, fs::Permissions::from_mode(0o700)).unwrap();
        let options = AnimatedOptions::new(AnimatedFormat::WebM);
        assert_eq!(options.timeout, None);
        let mut seen = Vec::new();
        let result = encode_animated_frames_progress(
            &directory,
            &AnimatedFrames {
                pattern: "frame-%06d.png",
                start_number: 0,
                fps: 24,
                frame_count: 4,
                audio: None,
                output: "out.webm",
            },
            8,
            8,
            &options,
            &encoder,
            &CancellationToken::new(),
            &mut |p| seen.push(p),
        );
        assert_eq!(
            result.unwrap(),
            directory.canonicalize().unwrap().join("out.webm")
        );
        assert!(!seen.is_empty());
        assert!(seen
            .iter()
            .all(|p| p.total_frames == 4 && p.encoded_frames <= 4));
        assert_eq!(seen.last().unwrap().encoded_frames, 4);
        assert!(seen
            .windows(2)
            .all(|w| w[0].encoded_frames < w[1].encoded_frames));
        // 4 frames at 24 fps is well under a second, so the scaled timeout is the floor.
        assert_eq!(
            timeout_for_frames(options.timeout, 4, 24).unwrap(),
            crate::MIN_ENCODE_TIMEOUT
        );
        fs::remove_file(encoder).unwrap();
        fs::remove_dir_all(directory).unwrap();
    }

    /// An explicit timeout still wins over the scaled default and kills the encoder.
    #[cfg(unix)]
    #[test]
    fn animated_explicit_timeout_kills_encoder_and_removes_output() {
        use std::os::unix::fs::PermissionsExt;
        let directory = crate::tests::destination();
        fs::create_dir(&directory).unwrap();
        let encoder = crate::tests::destination();
        fs::write(
            &encoder,
            b"#!/bin/sh\nfor last; do :; done\nprintf x > \"$last\"\nwhile :; do :; done\n",
        )
        .unwrap();
        fs::set_permissions(&encoder, fs::Permissions::from_mode(0o700)).unwrap();
        let mut options = AnimatedOptions::new(AnimatedFormat::WebM);
        options.timeout = Some(Duration::from_secs(1));
        let result = encode_animated_frames_progress(
            &directory,
            &AnimatedFrames {
                pattern: "frame-%06d.png",
                start_number: 0,
                fps: 24,
                frame_count: 4,
                audio: None,
                output: "out.webm",
            },
            8,
            8,
            &options,
            &encoder,
            &CancellationToken::new(),
            &mut |_| {},
        );
        let message = result.unwrap_err().to_string();
        assert!(message.contains("timeout"), "{message}");
        assert!(!directory.join("out.webm").exists());
        options.timeout = Some(Duration::ZERO);
        assert!(options.validate(8, 8).is_err());
        fs::remove_file(encoder).unwrap();
        fs::remove_dir_all(directory).unwrap();
    }

    fn real_ffmpeg() -> Option<PathBuf> {
        std::env::var_os("REAL_FFMPEG").map(PathBuf::from)
    }

    fn probe(ffmpeg: &Path, file: &Path) -> serde_json::Value {
        let out = Command::new(ffmpeg.with_file_name("ffprobe"))
            .args([
                "-v",
                "error",
                "-count_frames",
                "-show_entries",
                "stream=codec_name,pix_fmt,width,height,nb_read_frames",
                "-of",
                "json",
            ])
            .arg(file)
            .output()
            .unwrap();
        assert!(out.status.success());
        serde_json::from_slice(&out.stdout).unwrap()
    }

    fn real_export(format: AnimatedFormat) {
        let ffmpeg = real_ffmpeg().expect("REAL_FFMPEG");
        let (script, rendered) = crate::otio::tests::two_scene_fixture(true);
        let dest = crate::tests::destination();
        let mut options = AnimatedOptions::new(format);
        options.max_width = Some(320);
        let report = export_animated_sequence(
            &script,
            &rendered,
            None,
            &dest,
            &ffmpeg,
            &options,
            &CancellationToken::new(),
            |_| {},
            CaptionMode::Follow,
        )
        .unwrap();
        let file = dest.join(format!("sequence.{}", format.extension()));
        let info = probe(&ffmpeg, &file);
        eprintln!("ffprobe {}: {info}", format.name());
        let video = &info["streams"][0];
        let expected = if format == AnimatedFormat::Gif {
            "gif"
        } else {
            "vp9"
        };
        assert_eq!(video["codec_name"], expected);
        assert_eq!(
            video["nb_read_frames"]
                .as_str()
                .unwrap()
                .parse::<u64>()
                .unwrap(),
            report.frame_count
        );
        assert!(video["width"].as_u64().unwrap() <= 320);
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(dest.join("sequence.json")).unwrap()).unwrap();
        assert_eq!(manifest["video_codec"], format.name());
        fs::remove_dir_all(dest).unwrap();
    }

    #[test]
    #[ignore = "requires REAL_FFMPEG (absolute path; ffprobe next to it)"]
    fn real_gif_has_one_frame_per_scene_frame() {
        real_export(AnimatedFormat::Gif);
    }

    #[test]
    #[ignore = "requires REAL_FFMPEG built with libvpx-vp9 and libopus"]
    fn real_webm_has_one_frame_per_scene_frame() {
        real_export(AnimatedFormat::WebM);
    }
}
