# SVG frame export

> **Historical** (written before video encoding existed). Current status: [master-progress.md](master-progress.md) and [animated-export.md](animated-export.md).

The headless frame exporter writes individual SVG vector images of the original
procedural characters. It uses the existing MotionScript scene evaluator for
movement, expression and wave gestures. It does not encode a movie, embed audio,
run Kokoro, import texture rigs or generate alignment timestamps.

## Run without speech assets

From the workspace root, with Rust installed:

```sh
cargo run -p motion-render --example render_frames -- \
  examples/hello-emma.yaml 0 /absolute/new-emma-frames
```

The scene index is zero-based. The output directory must not exist; its parent
must already exist. This command can render movement without Python or Kokoro
assets even when the screenplay contains dialogue. Dialogue is not synthesized
by the frame exporter, and its exported characters have neutral mouths.

Output contains:

| File | Contents |
| --- | --- |
| `frame_000000.svg`, `frame_000001.svg`, … | One self-contained vector image per frame |
| `manifest.json` | Schema version, scene identity, dimensions, fps, duration, frame count, original MotionScript text and each frame's time/file |

Open an SVG in a compatible viewer to inspect it. Retain `manifest.json` with the
sequence: it records the intended frame ordering and clock. The manifest includes
the complete source screenplay, including any dialogue and asset path strings.

## Timing and limits

Frame `i` is evaluated at `i / fps` seconds while that time is strictly less
than the scene duration. The exact scene-end instant is excluded; the exporter
checks the final candidate time to avoid an extra frame from floating-point
rounding of a decimal duration. The pose exporter uses the same shared frame
count rule.
For example, a one-second scene at 24 fps produces 24 images at times 0 through
23/24 seconds. For a duration that is not an exact frame multiple, the final
frame is still evaluated before scene end. The renderer does not consult a wall
clock or an audio device.

The command refuses existing output directories and validates the scene and first
render before creating output. Input is limited to 1 MiB of UTF-8 source and
10,000 events across all scenes. A sequence is limited to 10,000 frames, 100,000
actor-frame evaluations and 256 MiB including the JSON index. An additional work
budget of this command requires `frames × total_events × (character_count + 1) ≤ 1,000,000`;
events in other scenes count because evaluation validates the whole script.
If writing fails,
it attempts to remove only the output directory created by that invocation and
reports a cleanup failure if it cannot remove partial output. It does not provide
a resumable export or an interactive cancellation control.

The SVG renderer accepts output dimensions from 1 through 8192 pixels per axis
and up to 256 actors, with bounded labels and finite pose values. The command uses
the project's width and height. SVG is a separate rendering backend using the
same evaluated poses; graphical parity with the desktop is not certified.
System sans-serif fonts can render labels differently across machines.

## Movement-only exporter boundary

The existing `render_dialogue` command in the [README](../README.md) writes a
scene WAV and sample-timed dialogue/viseme JSON. This SVG command does not yet
consume that JSON or copy the WAV. Although the SVG renderer can draw supplied
viseme states, this command supplies no timed mouth track. A waveform, Kokoro
phoneme string or frame index is not a validated alignment model.

Use the scene-bundle exporter below to join timed visemes to visual frames.
Video encoding and audio muxing now live in `crates/motion-export` (FFmpeg-based; see [animated-export.md](animated-export.md)), not in this SVG command. Encoded-video duration,
frame/audio synchronization, seek behavior and perceptual lip-sync quality need
their own acceptance checks. Real Kokoro synthesis and physical audio playback
on Apple Silicon remain separately unverified until machine, WAV and listening
evidence is recorded in the [practical test guide](practical-testing.md).

## Export a scene with audio and timed mouths

The `motion-export` path adds an existing scene WAV and its dialogue/viseme
manifest to the visual sequence. It does not synthesize speech or invent timings.
After preparing matching audio and metadata, run:

```sh
cargo run -p motion-export --example render_scene -- \
  examples/hello-emma.yaml 0 /absolute/dialogue-output/scene-0.wav \
  /absolute/dialogue-output/scene-0.json /absolute/new-scene-export
```

The destination must be new. Output contains `frame_000000.svg` and subsequent
frames, `scene.wav`, `scene.json`, and a new `manifest.json` indexing the sequence.
This index records the serialized source project, fps, dimensions, audio file
names and each visual frame's sample position. These files remain a frame/audio
interchange bundle, **not an encoded video file**.

For visual frame `i`, this path uses sample frame
`floor(i × 24000 / fps)` and evaluates both the actor pose and mouth state at that
sample's time. Ordered half-open viseme intervals select mouth shapes; silence,
gaps and clip ends return the mouth to rest. The sample-clock quantization can
place a visual frame slightly before its nominal `i / fps` time; when fps divides
24 000 (12, 24, 25, 30, 60, …) the time is exactly `i / fps`. The sample comes
from `motion_audio::clock::frame_to_sample` (ORK-G1-04), and the desktop preview
(`ScenePreview::render`) evaluates the same sample with the same evaluator and
renderer. The frame count is `motion_scene::frame_count(duration, fps)`; the audio
track is `round(duration × 24000)` samples and differs from the video length by
less than one frame. Tests and the G2 reproduction command:
[evidence/g2-export](evidence/g2-export/README.md).

Input checks include the scene ID, schema version, duration, 24 kHz mono audio,
known actors, clip bounds, finite gains, non-overlapping dialogue for each actor,
ordered visemes and alignment provenance. The interchange format has no audio
content hash: these checks cannot establish that an externally supplied WAV is
the original recording for its timings, or that alignment is perceptually good.
Keep each WAV with its original manifest and record listening evidence separately.

The library requires a validated project no larger than 1 MiB when serialized,
at most 10,000 frames, 10,000 events across all scenes, 256 characters, 100,000
actor-frame evaluations and 100,000,000 event/frame/actor work units.
It also limits input to 10,000 dialogue clips and 100,000 viseme intervals,
caps frame × (dialogue clips + viseme intervals) work at 100,000,000, and
limits each output JSON manifest to 8 MiB. Frames × (keys + rig points × 4) is
capped at 100,000,000 and frames × live-clip layer work at 1,000,000. The
complete output is capped at 4 GiB on disk. At most four frame workers run and
finished frames are written in order, so memory does not grow with the length. Scene audio must match the rounded scene
sample count and the existing one-hour scene limit. Renderer dimension limits
still apply. The CLI additionally bounds source input to 1 MiB, scene-manifest
JSON to 8 MiB and WAV input to 128 MiB before decoding.

The blocking `motion_export::export_scene` API accepts a cancellation token and
reports completed/total frames. Callers must run it off the UI thread. Cancellation
is checked around validation and between frames and output phases; it does not
interrupt a single filesystem write. Errors or cancellation attempt to remove
only the new directory created by that invocation. A missing or relative FFmpeg
path is `Error::EncoderUnavailable` before any output exists. If removing the
partial directory fails, the result is `Error::PartialOutput { path, cause,
cleanup }`: the original error is kept and the leftover directory is named.
A completed directory is published with `manifest.json`; no resume function or
encoded media is provided.

## Export from the desktop

1. Open and validate the screenplay, then select its scene. For a model-free
   trial, use **Load sound-check demo**; its tones and mouth cues are illustrative.
2. Choose **Prepare full scene audio** and wait for preparation to finish.
3. In the Inspector, expand **Scene export · SVG + WAV** and enter an absolute
   **New output directory** whose parent already exists. The destination itself
   must not exist.
4. Choose **Export scene bundle**. The background job reports a percentage and
   completed/total frames. Use **Cancel export** in the toolbar to stop it.

The export button requires prepared full-scene audio and a destination path. It
does not export a selected line as a complete scene or silently generate missing
audio. Cancellation removes partial output where possible while keeping the
prepared scene audio available for another attempt. These steps describe the
implemented controls; real Mac GUI, playback and perceptual sync acceptance still
need their separately recorded checks.

## Episode lengths the line editor allows

The budgets above are sized for a dialogue scene of up to 180 s. Measured with
`measure_episode_export` (`apps/studio-desktop/src/export_worker.rs`, ignored by
default; `KOETA_EPISODE=lines,scenes,format`), release build, Apple A18 Pro 8 GB,
macOS 27.2.1, 1920x1080 at 24 fps, silent sound, one run each on a machine that
was also running other builds:

| Export | Video | Frames | Wall time | Peak resident memory | Written |
| --- | --- | --- | --- | --- | --- |
| 2-line scene, PNG | 6.9 s | 166 | 7.5 s | 1.43 GB | 42 MiB |
| 10-line scene, PNG | 30.6 s | 734 | 13.0 s | 1.48 GB | 186 MiB |
| 10-line scene, MP4 | 30.6 s | 734 | 21.8 s | 1.52 GB | 188 MiB |
| 48-line scene, SVG | 143.0 s | 3432 | 1.3 s | 48 MB | 250 MiB |
| 48-line scene, PNG | 143.0 s | 3432 | 165 s | 1.38 GB | 871 MiB |
| 48-line scene, MP4 | 143.0 s | 3432 | 141 s | 1.53 GB | 879 MiB |
| 12 scenes, whole project PNG | 296 s | 7104 | 480 s | 1.40 GB | 1.9 GiB |

Peak memory does not grow with the length (it is the same for a 7 s and a 143 s
scene); time and disk do. A ten-minute project and six characters on stage were
not measured.

## Long exports: memory and sync (K26)

The 1.3-1.5 GB peak above was not the export's working set. resvg draws the
clipped scene group into a layer sized to everything the scene draws, which
grows past the canvas and changes on every frame of a camera move. The macOS
allocator kept the freed layers. `motion_export::ReleasingAllocator`, registered
by the desktop application, maps blocks of 1 MiB and more directly and returns
them when freed. This applies to the preview too.

Apple A18 Pro 8 GB, macOS 27.2.1, release build, 1920x1080 at 24 fps, silent
sound, one run each with other builds loading the machine, so wall times are
not comparable between rows. "Before" is the same test binary without the
allocator. Peak footprint is the exporter process (`/usr/bin/time -l`); the
separate FFmpeg process is not included.

| Export | Before | After | Wall before / after | Files compared |
| --- | --- | --- | --- | --- |
| 10-line scene, 30.6 s, PNG | 1.50 GB | 0.26 GB | 15.9 / 15.2 s | 737 identical |
| 24-line scene, 72 s, MP4 | 1.51 GB | 0.26 GB | 90.9 / 67.7 s | 1732 identical, including `scene.mp4` |
| 24-line scene, 72 s, streaming MP4 | not measured | 0.08 GB | - / 90.9 s | not compared |

FFmpeg's peak resident size was about 670 MB (MP4) and 406 MB (streaming). The
143 s and 296 s exports in the table above were not repeated.

Sync and memory are checked by
`crates/motion-export/tests/long_export.rs`; `Export QA` runs it on macOS. It
exports 65 s through both MP4 paths with a white flash and a tone at 1 s and
63 s, compares the stream start times and lengths with ffprobe, and decodes
both streams to locate the markers. Measured here at 1920x1080 on both paths:
video and audio 0.000-65.000 s, both markers 0.0 ms apart. The same file fails
if a moving-camera layer sequence peaks at 200 MiB or more (104 MiB with the
allocator, 1648 MiB without).

```sh
REAL_FFMPEG=/opt/homebrew/bin/ffmpeg KOETA_LONG=65,1920,1080 \
    cargo test --release -p motion-export --test long_export -- --ignored --nocapture
```

Real dialogue episodes: `measure_episode_export` with
`KOETA_EPISODE=24,1,mp4` (or `streaming`) under `/usr/bin/time -l`;
`KOETA_KEEP=NEW_PATH` keeps the output for ffprobe.

## K34 · Explicit UHD streaming

`StreamingProfile::uhd_24()` accepts projects authored up to 3840 × 2160 or
2160 × 3840 at up to 24 fps; `production_export --uhd` selects it. The desktop
application and the Full HD profile are unchanged, and nothing is scaled. The
profile defaults to a 2 GiB output cap (at most 4 GiB), allows an estimated
384 MiB working set and refuses to start on Unix when the destination volume has
less than the output cap free. That check does not reserve the space.

`tests/uhd_export.rs` is both the check and the measurement command. It needs a
local FFmpeg and ffprobe in the same directory; `Export QA` runs it on macOS.

```sh
REAL_FFMPEG=/opt/homebrew/bin/ffmpeg cargo test --locked --release \
    -p motion-export --test uhd_export -- --ignored --nocapture --test-threads=1
```

`KOETA_UHD=65` gives the longer run. The load is the first scene of the stick
studio project (two rigged characters and vector background art, joint tracks in
the first 5 s) on a 3840 × 2160 canvas with a camera that zooms and pans
throughout. It has silent audio, no dialogue, captions or bitmap images.

Measured 2027-01-02 at `7da0c8b` plus this change: Mac17,5 (Apple A18 Pro,
6 cores, 8 GiB), macOS 27.2.1, rustc 1.100.1, FFmpeg 9.0.2, release build.
The machine was not isolated (1-minute load average 2.6–4.2 at the start of each
run). FFprobe confirmed 3840 × 2160 and every frame.

| Run | Frames | Export time | Frames/s | Exporter peak footprint | Encoder peak RSS | MP4 |
| --- | --- | --- | --- | --- | --- | --- |
| 5 s, three runs | 120 | 21.6–22.1 s | 5.4–5.6 | 358–359 MiB | 1229–1318 MiB | 1.17 MB |
| 65 s, one run | 1560 | 414.3 s | 3.8 | 363 MiB | 1281 MiB | 9.62 MB |

Exporter memory did not grow with length. FFmpeg is the larger process: plan for
about 1.7 GiB for both together (the two peaks are not sampled at the same
instant). The encoder figure is the largest resident size of any finished child
of the test process.

Cancellation, five points in each of the three 5 s runs (after the first, a
quarter, half, three quarters and the last frame): 3–159 ms from the request to
the return, with no staging or output directory left. Cancellation is checked
between frames, so a slower frame raises the bound; an unoptimized build can
take many seconds.

At 3.8 frames per second a five-minute episode (7200 frames) would take about 32
minutes, within the one-hour deadline; a heavier scene or slower machine may not
fit. That is an
extrapolation, not a run. Not measured: more than 65 s, portrait 2160 × 3840,
dialogue or captions, bitmap art, `production_export --uhd` end to end, and
playback of the file in a player.
