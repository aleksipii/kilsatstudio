//! Long export (K26): memory stays bounded and picture and sound start and end
//! together in the finished MP4.
//!
//! The memory test runs with the workspace tests (macOS). The sync test needs a
//! local FFmpeg and ffprobe and doubles as the measurement command:
//!
//! ```sh
//! REAL_FFMPEG=/opt/homebrew/bin/ffmpeg KOETA_LONG=65,1920,1080 \
//!     cargo test --release -p motion-export --test long_export -- --ignored --nocapture
//! ```
use motion_art::{Color, Content, Document, Layer, Rect, TimeRange};
use motion_export::{ArtContext, ReleasingAllocator, StreamingProfile};
use motion_tts::CancellationToken;
use motion_voice::export::{render_scene, SAMPLE_RATE};
use std::{
    path::{Path, PathBuf},
    process::Command,
    time::Instant,
};

#[global_allocator]
static ALLOCATOR: ReleasingAllocator = ReleasingAllocator;

/// Highest physical footprint this process has had, in bytes. Unlike resident
/// size it still counts pages the system has compressed or swapped.
#[cfg(target_os = "macos")]
fn peak_footprint() -> u64 {
    // SAFETY: plain C struct of integers, valid when zeroed.
    let mut usage: libc::rusage_info_v4 = unsafe { std::mem::zeroed() };
    // SAFETY: the buffer is the struct that this flavor writes.
    let status = unsafe {
        libc::proc_pid_rusage(
            std::process::id() as libc::c_int,
            libc::RUSAGE_INFO_V4,
            std::ptr::addr_of_mut!(usage).cast(),
        )
    };
    assert_eq!(status, 0);
    usage.ri_lifetime_max_phys_footprint
}

/// Highest resident size of any finished child (the encoder), in bytes.
#[cfg(target_os = "macos")]
fn peak_child_resident() -> u64 {
    // SAFETY: plain C struct, filled by the call.
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    // SAFETY: valid pointer to the struct.
    let status = unsafe { libc::getrusage(libc::RUSAGE_CHILDREN, &mut usage) };
    assert_eq!(status, 0);
    usage.ru_maxrss as u64
}

/// The frame layer of a moving camera: the clipped scene group reaches further
/// past the canvas on every frame, so no two layers have the same size.
#[cfg(target_os = "macos")]
#[test]
fn memory_stays_bounded_when_the_layer_size_changes_every_frame() {
    const FRAMES: u32 = 32;
    for frame in 0..FRAMES {
        let reach = 200 + frame * 48;
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"960\" height=\"540\">\
             <defs><clipPath id=\"canvas\"><rect width=\"960\" height=\"540\"/></clipPath></defs>\
             <g clip-path=\"url(#canvas)\"><rect x=\"-{reach}\" y=\"-{reach}\" width=\"{}\" \
             height=\"{}\" fill=\"#345678\"/></g></svg>",
            960 + 2 * reach,
            540 + 2 * reach,
        );
        motion_export::rasterize_svg_png(&svg).unwrap();
    }
    let peak = peak_footprint();
    println!("peak footprint {} MiB", peak >> 20);
    assert!(peak < 200 << 20, "peak footprint {} MiB", peak >> 20);
}

/// Seconds at which the picture turns white and the tone starts.
fn markers(seconds: u32) -> [f64; 2] {
    [1.0, f64::from(seconds) - 2.0]
}

fn run(command: &mut Command) -> Vec<u8> {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{command:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

/// Indexes where `loud` turns on.
fn onsets<T>(
    values: impl Iterator<Item = T>,
    loud: impl Fn(T) -> bool,
    quiet: usize,
) -> Vec<usize> {
    let (mut found, mut since) = (Vec::new(), quiet);
    for (index, value) in values.enumerate() {
        if loud(value) {
            if since >= quiet {
                found.push(index);
            }
            since = 0;
        } else {
            since += 1;
        }
    }
    found
}

/// Check stream start times and lengths, then decode both streams and compare
/// where the markers really are.
fn check_sync(video: &Path, ffmpeg: &Path, seconds: u32, fps: u32) {
    let frame = 1.0 / f64::from(fps);
    let probe = run(Command::new(ffmpeg.with_file_name("ffprobe"))
        .args([
            "-v",
            "error",
            "-of",
            "json",
            "-show_streams",
            "-count_frames",
        ])
        .arg(video));
    let probe: serde_json::Value = serde_json::from_slice(&probe).unwrap();
    let stream = |kind: &str, key: &str| -> f64 {
        probe["streams"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["codec_type"] == kind)
            .unwrap()[key]
            .as_str()
            .unwrap()
            .parse()
            .unwrap()
    };
    let starts = [stream("video", "start_time"), stream("audio", "start_time")];
    let ends = [
        starts[0] + stream("video", "duration"),
        starts[1] + stream("audio", "duration"),
    ];
    println!("  ffprobe video/audio start {starts:?} s, end {ends:?} s");
    assert_eq!(
        stream("video", "nb_read_frames"),
        f64::from(seconds * fps),
        "decoded frames"
    );
    assert!((starts[0] - starts[1]).abs() < 0.001, "start {starts:?}");
    assert!((ends[0] - ends[1]).abs() < frame, "end {ends:?}");

    let decode = |args: &[&str]| {
        run(Command::new(ffmpeg)
            .args(["-v", "error", "-i"])
            .arg(video)
            .args(args)
            .arg("pipe:1"))
    };
    let luma = decode(&[
        "-map",
        "0:v:0",
        "-vf",
        "scale=1:1",
        "-pix_fmt",
        "gray",
        "-f",
        "rawvideo",
    ]);
    let pcm = decode(&["-map", "0:a:0", "-ac", "1", "-ar", "24000", "-f", "f32le"]);
    let picture = onsets(luma.into_iter(), |v| v > 180, 2);
    let sound = onsets(
        pcm.as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b)),
        |v| v.abs() > 0.1,
        2400,
    );
    assert_eq!(
        (picture.len(), sound.len()),
        (2, 2),
        "{picture:?} {sound:?}"
    );
    for (index, expected) in markers(seconds).into_iter().enumerate() {
        let picture = picture[index] as f64 * frame;
        let sound = sound[index] as f64 / f64::from(SAMPLE_RATE);
        println!(
            "  marker at {expected} s: picture {picture:.4} s, sound {sound:.4} s, \
             sound - picture {:+.1} ms",
            (sound - picture) * 1000.0
        );
        assert!((picture - expected).abs() < 0.001, "picture {picture}");
        // The tone ramps from zero, so allow 5 ms for the threshold.
        assert!((sound - expected).abs() < 0.005, "sound {sound}");
    }
}

#[test]
#[ignore = "needs REAL_FFMPEG; measurement: KOETA_LONG=seconds,width,height"]
fn long_mp4_exports_keep_start_and_end_sync() {
    let ffmpeg = PathBuf::from(std::env::var_os("REAL_FFMPEG").expect("set REAL_FFMPEG"));
    let spec = std::env::var("KOETA_LONG").unwrap_or_else(|_| "65,320,180".into());
    let [seconds, width, height]: [u32; 3] = spec
        .split(',')
        .map(|part| part.parse().unwrap())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    assert!(
        seconds > 60,
        "the check is for exports longer than a minute"
    );
    const FPS: u32 = 24;
    let script = motion_script::parse(&format!(
        "project: {{fps: {FPS}, width: {width}, height: {height}}}\ncharacters:\n  EMMA: \
         {{asset: characters/emma}}\nscenes:\n  - id: long\n    duration: {seconds}\n    events: []\n"
    ))
    .unwrap();
    let mut rendered = render_scene("long", f64::from(seconds), &[]).unwrap();
    let mut layers = Vec::new();
    for (index, at) in markers(seconds).into_iter().enumerate() {
        let start = (at * f64::from(SAMPLE_RATE)) as usize;
        for (n, sample) in rendered.audio.samples[start..][..SAMPLE_RATE as usize / 2]
            .iter_mut()
            .enumerate()
        {
            // 1 kHz cosine: audible from its first sample.
            *sample = 0.5 * (n as f32 * std::f32::consts::TAU * 1000.0 / SAMPLE_RATE as f32).cos();
        }
        layers.push(Layer {
            id: format!("flash{index}"),
            scene_id: "long".into(),
            name: "flash".into(),
            visible: true,
            opacity: 1.0,
            plane: motion_art::Plane::Foreground,
            active: Some(TimeRange {
                start: at,
                end: at + 0.5,
            }),
            attachment: None,
            bone: None,
            clip_shape: None,
            blend: motion_art::BlendMode::Normal,
            clip: None,
            content: Content::Rectangle {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    width: f64::from(width) as _,
                    height: f64::from(height) as _,
                },
                color: Color {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                },
            },
            angle: None,
        });
    }
    let art = ArtContext {
        document: Document {
            layers,
            ..Default::default()
        },
        ..Default::default()
    };
    let cancel = CancellationToken::new();
    let root = std::env::temp_dir().join(format!("koeta-long-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    for (name, file) in [("mp4", "scene.mp4"), ("streaming", "sequence.mp4")] {
        let output = root.join(name);
        let started = Instant::now();
        if name == "mp4" {
            motion_export::export_mp4_scene_with_art(
                &script,
                0,
                &rendered,
                &art,
                &output,
                &ffmpeg,
                &cancel,
                |_| {},
            )
            .unwrap();
        } else {
            motion_export::export_mp4_scene_streaming(
                &script,
                0,
                &rendered,
                Some(&art),
                &output,
                &ffmpeg,
                &StreamingProfile::full_hd_24(),
                &cancel,
                |_| {},
                Default::default(),
            )
            .unwrap();
        }
        println!(
            "{name}: {seconds} s {width}x{height}, wall {:.1} s",
            started.elapsed().as_secs_f64()
        );
        #[cfg(target_os = "macos")]
        {
            let (own, child) = (peak_footprint(), peak_child_resident());
            println!(
                "  peak so far: exporter footprint {} MiB, encoder resident {} MiB",
                own >> 20,
                child >> 20
            );
            assert!(own < 600 << 20, "exporter footprint {} MiB", own >> 20);
        }
        check_sync(&output.join(file), &ffmpeg, seconds, FPS);
        std::fs::remove_dir_all(output).unwrap();
    }
    std::fs::remove_dir(root).unwrap();
}
