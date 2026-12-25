# Scene transitions: implemented contract

Status: **implemented** (cut and linear crossfade). Rewritten 2026-12-26 from the earlier design-only text after reading the source. The previous text claimed no transitions existed; that is no longer true. Not verified here: tests were not run (no build in this docs-only change), and no GUI or real-FFmpeg run was performed.

## What exists in source

- `motion_script::Transition` (`crates/motion-script/src/lib.rs`): `Cut` (default) and `Crossfade { duration }`, serialized as a tagged `type` (`cut` / `crossfade`) with `deny_unknown_fields`. It lives on the scene composition (`scene.composition.transition`) and describes the outgoing transition to the next scene.
- Validation in `motion-script` rejects invalid crossfades (overlap helpers `transition_samples`; tests in `transition_tests`, including atomic composition edits that leave the document unchanged on error). The exact rule list is in the source; this document does not restate it.
- `motion_scene::SequenceTimeline` (`crates/motion-scene/src/sequence.rs`): `compile(&Script)` builds `SceneSpan`s on the 24 kHz sample clock with `outgoing_overlap`; `total_samples()`; `sample(global_sample)` returns one or two `SceneContribution`s with linear weights and rejects samples at or after the end with `Error::InvalidTime`.
- `motion-export` (`crates/motion-export/src/sequence.rs`): `SequencePreview`, `render_sequence_frame`, `export_mp4_sequence`, `export_png_sequence`, `export_svg_sequence` and caption variants. The outgoing scene stays opaque and the incoming isolated scene is weighted by the contribution weight; audio entries are blended with the same weights.
- `motion-voice` has `src/sequence.rs` for sequence audio. The desktop app has an outgoing-transition editor (`apps/studio-desktop/src/composition_editor.rs`, `outgoing_transition_ui`; default new crossfade 0.5 s).

## Still open or not verified

- Perceptual and pixel parity between desktop preview and exported frames: not measured here.
- Real FFmpeg sequence export with crossfades: only `#[ignore]` tests exist per other docs; not run here.
- Transition types other than `Cut` and `Crossfade` (wipes, dips) do not exist.

## Original design intent (kept as acceptance guidance)

- The global clock is `floor(frame * 24000 / fps)`; seek and playback use the one sample clock, never accumulated scene times.
- Each contributing scene is evaluated on its own local time, rendered as a complete image, then blended; actors and cameras are never interpolated across scenes.
- Audio is offset on the global timeline and weighted with the same linear weights, not crossfaded separately in FFmpeg.
- Acceptance evidence to collect before calling the area fully accepted: legacy YAML defaults to cuts; exact contributions at overlap start/middle/end and random seeks; fps not dividing 24000; preview versus exported frame at equal samples; real FFmpeg duration and colour samples; cancellation leaves no partial output; undo/redo rebuilds one coherent timeline.
