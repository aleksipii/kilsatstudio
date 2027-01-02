//! 4K streaming export (K34): memory, wall time and cancellation latency at
//! 3840x2160 with the explicit profile.
//!
//! The checks run with a local FFmpeg and ffprobe and double as the
//! measurement commands (`KOETA_UHD=seconds`, default and minimum 5):
//!
//! ```sh
//! REAL_FFMPEG=/opt/homebrew/bin/ffmpeg KOETA_UHD=65 \
//!     cargo test --release -p motion-export --test uhd_export -- \
//!     --ignored --nocapture --test-threads=1
//! ```
//!
//! One test thread: the memory peaks are those of the whole test process.
//! `KOETA_KEEP=NEW_PATH` (same volume as the temporary directory) keeps the
//! export for inspection.
use motion_export::{ArtContext, CaptionMode, Error, ReleasingAllocator, StreamingProfile};
use motion_script::{CameraKey, Script};
use motion_tts::CancellationToken;
use motion_voice::export::{render_scene, RenderedScene};
use std::{
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

#[global_allocator]
static ALLOCATOR: ReleasingAllocator = ReleasingAllocator;

const FPS: u64 = 24;

/// The first scene of the committed stick studio project (rigged characters,
/// vector art, joint tracks) on a 3840x2160 canvas. The camera keeps zoom 2..2.8,
/// so the characters are large, and zooms and pans for the whole scene so that
/// every frame differs and the clipped layer changes size. The background art was
/// drawn for 1920x1080 and covers only part of the picture: this is a
/// measurement load, not a composed shot.
fn fixture(seconds: u64) -> (Script, ArtContext, RenderedScene) {
    assert!(seconds >= 5, "the scene's joint tracks need 5 s");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/stick-studio/stick-studio.kilsat");
    let project = motion_project::load(&path).unwrap();
    let mut script = motion_script::parse(&project.source).unwrap();
    script.project.width = 3840;
    script.project.height = 2160;
    script.scenes.truncate(1);
    let scene = &mut script.scenes[0];
    scene.duration = seconds as f64;
    scene.events.clear();
    let key = |at: f64, x: f64, y: f64, zoom: f64| CameraKey {
        at,
        x,
        y,
        zoom,
        angle: None,
    };
    let seconds = seconds as f64;
    scene.composition.camera = vec![
        key(0.0, 0.0, 0.0, 2.0),
        key(seconds / 2.0, -160.0, -40.0, 2.8),
        key(seconds, 120.0, 0.0, 2.0),
    ];
    let mut document = project.art;
    document.layers.retain(|layer| layer.scene_id == scene.id);
    let art = ArtContext {
        document,
        ..Default::default()
    };
    let rendered = render_scene(&scene.id, seconds, &[]).unwrap();
    (script, art, rendered)
}

fn ffmpeg() -> PathBuf {
    PathBuf::from(std::env::var_os("REAL_FFMPEG").expect("set REAL_FFMPEG"))
}

fn seconds() -> u64 {
    std::env::var("KOETA_UHD").map_or(5, |value| value.parse().unwrap())
}

fn root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("koeta-uhd-{name}-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    root
}

fn export(
    (script, art, rendered): &(Script, ArtContext, RenderedScene),
    destination: &Path,
    cancel: &CancellationToken,
    progress: impl FnMut(motion_export::Progress),
) -> Result<motion_export::StreamingReport, Error> {
    motion_export::export_mp4_scene_streaming(
        script,
        0,
        rendered,
        Some(art),
        destination,
        &ffmpeg(),
        &StreamingProfile::uhd_24(),
        cancel,
        progress,
        CaptionMode::Follow,
    )
}

/// Highest physical footprint of this process and highest resident size of a
/// finished child (the encoder), in bytes.
#[cfg(target_os = "macos")]
fn peaks() -> (u64, u64) {
    // SAFETY: plain C structs of integers, valid when zeroed and filled by the
    // calls with the matching flavor.
    unsafe {
        let mut own: libc::rusage_info_v4 = std::mem::zeroed();
        assert_eq!(
            libc::proc_pid_rusage(
                std::process::id() as libc::c_int,
                libc::RUSAGE_INFO_V4,
                std::ptr::addr_of_mut!(own).cast(),
            ),
            0
        );
        let mut child: libc::rusage = std::mem::zeroed();
        assert_eq!(libc::getrusage(libc::RUSAGE_CHILDREN, &mut child), 0);
        (own.ri_lifetime_max_phys_footprint, child.ru_maxrss as u64)
    }
}

#[test]
#[ignore = "needs REAL_FFMPEG; measurement: KOETA_UHD=seconds"]
fn four_k_export_keeps_its_size_and_bounded_memory() {
    let seconds = seconds();
    let fixture = fixture(seconds);
    let root = root("full");
    let output = root.join("out");
    let report = export(&fixture, &output, &CancellationToken::new(), |_| {}).unwrap();
    assert_eq!((report.width, report.height), (3840, 2160));
    // RUSAGE_CHILDREN includes ffprobe once it exits. Sample before decoding.
    #[cfg(target_os = "macos")]
    let (own, child) = peaks();
    let probe = Command::new(ffmpeg().with_file_name("ffprobe"))
        .args(["-v", "error", "-count_frames", "-select_streams", "v:0"])
        .args(["-show_entries", "stream=width,height,nb_read_frames"])
        .args(["-of", "csv=p=0"])
        .arg(output.join("sequence.mp4"))
        .output()
        .unwrap();
    assert!(probe.status.success());
    assert_eq!(
        String::from_utf8_lossy(&probe.stdout).trim(),
        format!("3840,2160,{}", seconds * FPS)
    );
    println!(
        "{seconds} s 3840x2160: wall {:.1} s, {:.2} frames/s, video {} bytes",
        report.elapsed_seconds,
        report.frame_count as f64 / report.elapsed_seconds,
        report.video_bytes
    );
    #[cfg(target_os = "macos")]
    {
        println!(
            "  peak exporter footprint {} MiB, child RSS high-water mark {} MiB",
            own >> 20,
            child >> 20
        );
        assert!(own < 768 << 20, "exporter footprint {} MiB", own >> 20);
    }
    if let Some(keep) = std::env::var_os("KOETA_KEEP") {
        std::fs::rename(&output, keep).unwrap();
    }
    std::fs::remove_dir_all(root).unwrap();
}

/// Cancel from another thread while frames are rendering and while the encoder
/// finishes the file, and time the return. Nothing may be left behind.
#[test]
#[ignore = "needs REAL_FFMPEG; measurement: KOETA_UHD=seconds"]
fn four_k_cancellation_returns_quickly_and_leaves_nothing() {
    let seconds = seconds();
    let fixture = fixture(seconds);
    let total = seconds * FPS;
    let root = root("cancel");
    // (frame after which to cancel, extra delay in milliseconds)
    let trials = [
        (1, 0),
        (total / 4, 40),
        (total / 2, 110),
        (total * 3 / 4, 170),
        (total, 20),
    ];
    for (index, (after, delay)) in trials.into_iter().enumerate() {
        let cancel = CancellationToken::new();
        let (send, receive) = std::sync::mpsc::channel::<()>();
        let remote = cancel.clone();
        let canceller = std::thread::spawn(move || {
            // An error means the export ended before reaching that frame.
            receive.recv().ok()?;
            std::thread::sleep(Duration::from_millis(delay));
            let at = Instant::now();
            remote.cancel();
            Some(at)
        });
        let output = root.join(format!("out{index}"));
        // The callback owns the sender, so an early failure unblocks the thread.
        let result = export(&fixture, &output, &cancel, move |progress| {
            if progress.completed_frames == after {
                send.send(()).unwrap();
            }
        });
        let returned = Instant::now();
        let requested = canceller.join().unwrap();
        let requested =
            requested.unwrap_or_else(|| panic!("never reached frame {after}: {result:?}"));
        // The encoder may finish before a late request arrives.
        if after == total && result.is_ok() {
            println!("cancel after the last frame: export had already finished");
            std::fs::remove_dir_all(&output).unwrap();
            continue;
        }
        assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
        let latency = returned.saturating_duration_since(requested);
        println!(
            "cancel after frame {after}/{total} + {delay} ms: returned in {:.0} ms",
            latency.as_secs_f64() * 1000.0
        );
        assert!(latency < Duration::from_secs(5), "{latency:?}");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0, "leftovers");
    }
    std::fs::remove_dir(root).unwrap();
}
