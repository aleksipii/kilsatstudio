# Audio cues

Non-speech sound effects and stings are authored in YAML under a scene's
`composition.audio_cues`. YAML is the source of truth, and the desktop inspector's
"Audio cues" section edits the selected scene's cues (see Native editor below). Cues are mixed with dialogue by the same `motion_audio::mix_timeline`
call on the same 24 kHz scene sample clock, so preview, scene export and sequence
export read one buffer.

```yaml
scenes:
  - id: intro
    duration: 8
    composition:
      audio_cues:
        - { id: door, asset: audio/door.wav, at: 1.5, gain: 0.8 }
        - { id: sting, asset: audio/sting.wav, at: 6, trim_start: 0.25, duration: 1.5 }
```

| Field | Meaning |
| --- | --- |
| `id` | Unique in the scene, 1..64 of letters, digits, `_`, `-` |
| `asset` | Project-relative `.wav` path (no absolute path, `..` or backslash) |
| `at` | Scene seconds, `0 <= at < scene duration`; rounded to the nearest sample like dialogue |
| `gain` | Linear, finite, `0..4`, default 1 |
| `trim_start` | Source seconds skipped (rounded to samples), default 0 |
| `duration` | Playback seconds; must end within the scene. Omitted plays the rest of the source |

| `track` | `effects` (default) or `music` |
| `pan` | `-1` left .. `1` right, default 0 |
| `fade_in`, `fade_out` | Linear fade seconds, default 0, no longer than the cue |

## Mixer

Speech plays on the dialogue track; cues on the effects or music track.
`composition.audio_mix` is optional:

```yaml
composition:
  audio_mix:
    dialogue: { gain: 1.0, pan: 0.0, mute: false, solo: false }
    music: { gain: 0.8 }
    ducking: { gain: 0.25, attack: 0.1, release: 0.4 }
  audio_cues:
    - { id: theme, asset: audio/theme.wav, at: 0, track: music, fade_in: 1, fade_out: 2 }
```

- Track gain (`0..4`) multiplies the clip gain; track pan adds to the cue pan and is
  clamped to `-1..1`. While any track is soloed only soloed tracks play; mute wins.
  Muting speech does not stop mouth animation.
- Fades are measured on the played length (after trim and scene-end truncation).
- Ducking lowers only the music track: it ramps down over `attack` so that the level is
  reached where a line starts, and back over `release` after the line ends. It follows
  dialogue placement, not speech level, so pauses inside a line stay ducked. If the
  dialogue track is not audible nothing is ducked.
- Pan uses a balance law (centre is unity on both sides). A scene is stereo only when an
  audible source is panned; one stereo scene makes the whole sequence stereo, with mono
  scenes centred. The iPad folds a stereo mix down to mono (channel average) for both
  playback and export.
- The desktop waveform views show the sample peak in dBFS and warn above 0 dBFS, where
  PCM16 writing clips. This is not true-peak or loudness (LUFS) measurement.
- The desktop's device preview clips at full scale by the same rule as the WAV
  (`motion_audio::clip_sample`), so an over-range mix sounds the same in both.
- Ducking is per scene: during a crossfade, speech in one scene does not lower the
  other scene's music.
- Preview/export parity is tested sample for sample in
  `apps/studio-desktop/src/mixer_parity_tests.rs` (macOS, rodio mixer at 24 kHz,
  no sound card). Device resampling and listening are outside that test.
- With none of these settings the mix is bit-for-bit what it was before them.
- Mixer settings are not part of `AudioTimeline` v1, which describes dialogue only.

## Stems

`motion_voice::stems` renders the mix as separate `dialogue.wav`, `effects.wav` and
`music.wav`. The desktop's Vienti stage exports them for the selected scene or the whole
sequence into a new folder inside a chosen one.

- `render_scene_stems` takes the same inputs as `render_scene_mixed` and places sources
  with the same code. `mix_sequence_stems` joins scenes with the same placement and
  crossfades as `mix_sequence`.
- Every stem starts at sample 0 and has the mix's sample rate, channel count and length.
  One panned source makes all stems stereo.
- A stem is what its track contributes to the mix. Gain, pan, fades and trims apply.
  A muted or soloed-out track gives a silent stem. Ducking lowers the music stem as it
  does in the mix, and muted speech ducks nothing. To hand over a track that the mix
  silences or ducks, change the mixer settings and render again.
- `dialogue.wav` and `effects.wav` are always produced. `music.wav` is produced when the
  scene (or any scene of the sequence) has a music cue.
- Adding the stems gives the mix up to `f32` summation order. PCM16 files add their own
  rounding, and each file is clipped separately, so they no longer add up to the mix
  where any of them exceeds full scale.
- `Stems::write_wavs` creates a new directory and refuses an existing one.

Not done: no command-line or video-export-pipeline entry point calls this, the desktop
buttons have not been clicked by hand in a real window, and the files have not been opened
in an external audio editor.

## Diagnostics

- Syntax: unknown fields or missing `id`/`asset`/`at` (`MotionScript syntax`).
- Invalid reference/values: unsafe paths, non-finite or out-of-range times and gain,
  duplicate ids, more than 64 cues per scene (`MotionScript validation`). At
  preparation time a missing file, a path (or symlink) resolving outside the project
  root, a source that is not nonempty 24 kHz mono PCM16 WAV, a `trim_start` past the
  source, or a cue that rounds to the scene's end sample is rejected with the scene,
  cue id and asset in the message.
- Unsupported: asset extensions other than `.wav` and an unknown event type such as
  `type: sound` (`MotionScript unsupported`).

## Behaviour and limits

- Cues longer than the scene are truncated at the scene's last sample (dialogue
  overflow remains an error). The manifest `cues` list records the effective start,
  trim and duration frames.
- Overlaps sum in f32 with no limiter, like dialogue; only WAV writing clips.
  Dialogue is summed first, then cues in script order.
- Decoded source audio is capped at 300 s (24 kHz) per scene, checked from the WAV
  header before decoding, and each scene has at most 64 cues. Decoding runs in
  `prepare_scene*`, which callers already run off the UI thread.
- The result is a pure function of the script and assets. Seeking and pausing read
  absolute sample indices of the prepared buffer, so there is no cue state to drift.
- Sequence crossfades weight the whole scene buffer, cues included.

## Native editor

The inspector's "Audio cues" section holds a detached draft per scene (id, asset path,
start, gain, trim, optional duration; ids and paths are length-limited). Apply runs
`motion_script::apply_audio_cues` as one validated source transaction through the
shared history, so Undo restores the previous source and a bad value shows the real
validation error. A changed source or scene discards the draft. The editor only stores
project-relative paths: it opens and decodes no file, and there is no file picker;
missing or unsupported WAVs are reported when audio is prepared. Tests are headless
egui draws plus Studio-level Apply/Undo/stale-context checks; no GUI was exercised by hand.

## Not covered

No resampling or format conversion, stereo source files, MP3/AAC, volume automation or
fade curves other than linear, per-actor or per-line pan and fades, looping, a limiter,
a cue waveform display or file picker, and no perceptual loudness
management. Tests are headless sample-level checks (`crates/motion-voice/tests/cues.rs`);
no audio device or GUI was exercised.
