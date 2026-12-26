# Professional 2D TV-animation workflow and Koeta Studio coverage

Research for phase 1 (no production code). Written 2026-12-26.

## How to read this

- **HAS / PARTLY / LACKS** describes the code in this worktree, cited as `path:line`. "PARTLY" means usable but missing
  something a studio stage normally provides.
- Path prefixes: `desk/` = `apps/studio-desktop/src/`, `script/` = `crates/motion-script/src/`.
- "LACKS" rests on a text search of the Rust sources; it can miss something named unexpectedly.
- Nothing was built or run. Behaviour is inferred from code; quality (art, voices, lip sync, timing) was not judged.
- External links were opened while writing. Vendor pages are product descriptions, used for ideas only. No Storytold
  material was consulted.

## Summary

The pipeline mostly exists as parts: story format to compiled scenes, measured speech, mouth shapes, shot selection,
reaction cuts, painted sets, rigs, storyboard sheet, animatic and video export. What stands between that and "a >1 min
episode in <10 min" is mainly the front door (the multi-scene path expects pasted YAML and a typed folder path), comic
timing control, sound, and visibility and override of automatic choices, not the renderer.

## The reference pipeline

General 2D pipelines run pre-production (script, design, storyboard), production (layout, animation, colour,
compositing) and post-production (edit, sound, output)
([CG Spectrum](https://cgspectrum.com/blog/guide-to-animation-pipeline)). In traditional TV order, voices are recorded
before animation; design, layout, animatic and exposure-sheet timing follow
([Wikipedia: Traditional animation](https://en.wikipedia.org/wiki/Traditional_animation)). A current prime-time sitcom
loops: table read, audio "radio play", animatic, overseas animation, colour screening, rewrites with new shots and
re-recording, then lock, ADR, retakes and mix
([CineMontage on Bob's Burgers](https://cinemontage.org/how-the-burger-is-made-the-workflow-secrets-of-bobs-burgers/)).
The same account gives about twelve weeks for the first colour batch and an example of a shot lengthened from 150 to 180
frames for a pause. The lesson for this app: **rewriting and retiming late must be cheap**.

## Stage by stage

### 1. Script

Practice: written dialogue and action, read aloud and rewritten
([CG Spectrum](https://cgspectrum.com/blog/guide-to-animation-pipeline),
[CineMontage](https://cinemontage.org/how-the-burger-is-made-the-workflow-secrets-of-bobs-burgers/)).

- HAS: story format with cast, sets, positions and beats `say` / `do` / `pause`, per-beat emotion, gesture, shot, camera
  and reaction (`script/story.rs:154`, `:205`, `:264`). Limits: 12 scenes, 48 beats per scene, 200 beats, 900 s
  (`script/story.rs:28-37`).
- PARTLY: plain `NAME: line` writing exists (`desk/main.rs:6123`). The simple button appends one scene with a fixed
  number of seconds per line (`desk/quick_start.rs`); automatic direction of it is limited to 2 speakers, 16 lines and
  60 s (`script/auto_direction/mod.rs:18`).
- LACKS: a form-based script editor for the full story format. The multi-scene path is a collapsed section that asks the
  user to take a guide to an external assistant and paste the reply back (`desk/main.rs:3050`), which conflicts with
  "write lines, never see YAML".

### 2. Voice record

Practice: record before animating; replace lines late (ADR) (sources above).

- HAS: per-character speech for stories, Kokoro (English) and Piper (Finnish), with measured line lengths driving timing
  (`script/story.rs:1231`, `desk/main.rs:2985`); bundled engines (`desk/bundled_speech.rs:1`); imported WAV per line
  (`desk/main.rs:6155`).
- PARTLY: Finnish voices are pitch variants of one Piper speaker (`desk/story_import.rs:83-93`), so characters may not
  sound distinct. Speech needs a full project folder path typed by hand (`desk/main.rs:2993`). Draft timing without
  speech is a word/character estimate (`script/story.rs:1213`).
- LACKS: microphone recording (no capture code found), take management, per-line re-record/ADR in one click.

### 3. Storyboard

Practice: sequential drawings of shots; commercial tools time panels and camera moves
([Storyboard](https://en.wikipedia.org/wiki/Storyboard),
[Storyboard Pro](https://www.toonboom.com/products/storyboard-pro)).

- HAS: one panel per shot, exported as printable HTML, JSON and PNG (`crates/motion-export/src/storyboard.rs:1`,
  `desk/sequence_panel.rs:511`); shot status and notes (`crates/motion-project/src/production.rs:21`,
  `desk/shot_board.rs:1`).
- LACKS: a visual, editable board inside the app (reorder, split, change framing by clicking a panel).

### 4. Animatic

Practice: boards timed to scratch or final dialogue ([Storyboard](https://en.wikipedia.org/wiki/Storyboard)).

- HAS: MP4 animatic holding each panel over the real audio, up to 10 min (`crates/motion-export/src/streaming.rs:642`,
  `:714`, `desk/sequence_panel.rs:512`).
- PARTLY: it is an export; no in-app animatic mode for nudging pauses and hearing the result immediately.

### 5. Layout

Practice: camera angles, poses and backgrounds set per shot
([Traditional animation](https://en.wikipedia.org/wiki/Traditional_animation)).

- HAS: shot presets establishing / medium / close-up / over-the-shoulder / reaction hold (`script/shots.rs:44`); story
  compiler places actors and cuts between wide, two-shot, close-up and over-shoulder (`script/story.rs:2647`); camera
  angles (`script/lib.rs:237`), depth planes (`script/story.rs:133`), walking with others stepping aside
  (`script/story.rs:2561`); framing editor (`desk/camera_framing.rs:1`).
- PARTLY: framings are computed, not saved per background as named cameras that a user picks visually.

### 6. Design (characters and backgrounds)

Practice: model sheets with several views, hands and expressions keep characters "on model"
([Model sheet](https://en.wikipedia.org/wiki/Model_sheet)). Limited-animation design favours flat, simple shapes
([Limited animation](https://en.wikipedia.org/wiki/Limited_animation)).

- HAS: character builder (`crates/motion-library/src/character_builder.rs:1`, `desk/character_builder_panel.rs:138`),
  model sheet and style presets (`crates/motion-render/src/model_sheet.rs:1`), layered background builder
  (`crates/motion-art/src/background.rs:1`), set dressing (`desk/set_dressing.rs:1`), art editor
  (`desk/art_editor.rs:1`), SVG puppet import (`desk/svg_import_panel.rs:1`). Embedded story catalog: 6 characters and
  13 painted sets (`desk/story_import.rs:15`, `:85`).
- PARTLY: views are three-quarter, side and back beside front (`crates/motion-rig/src/definition.rs:164`); not every
  character need draw them. Outline and style rules are checks or presets, not an enforced house style.
- LACKS: the three new original characters and three backgrounds (being designed separately); a thumbnail library as
  the single place to choose them was not verified.

### 7. Rigging

Practice: cut-out rigs with bones, IK, drawing swaps and reusable controls
([Harmony](https://www.toonboom.com/products/harmony), [Moho features](https://moho.lostmarble.com/pages/features)).

- HAS: bounded 2D joint hierarchy (`crates/motion-rig/src/lib.rs:1`), two-bone IK (`crates/motion-rig/src/ik.rs:1`),
  hand shapes (`crates/motion-rig/src/hand_shapes.rs:1`), dangles/springs (`crates/motion-scene/src/dangle.rs:1`), swap
  sets (`script/swaps.rs`, `desk/swap_triggers.rs:1`), custom rig and bone editors (`desk/custom_rig_editor.rs:1`,
  `desk/bone_editor.rs:1`).
- PARTLY: rigid parts; no mesh deformation or Moho-style smart-bone controls seen.

### 8. Posing and animation

Practice: limited animation reuses cycles and holds still drawings, moving only what matters
([Limited animation](https://en.wikipedia.org/wiki/Limited_animation)). Most movement is drawn on twos, slow movement on
threes or fours ([Inbetweening](https://en.wikipedia.org/wiki/Inbetweening)).

- HAS: exposure on ones/twos/threes (`crates/motion-animation/src/exposure.rs:18`); 14 gestures including point, shrug,
  laugh (`crates/motion-animation/src/clips.rs:211`); gaits, sit/stand poses and facing as drag-and-drop blocks
  (`desk/motion_blocks.rs:23-41`); seeded deterministic blink (`crates/motion-rig/src/definition.rs:1658`); idle
  breathing and weight shift (`crates/motion-scene/src/idle.rs:1`); gaze (`crates/motion-scene/src/lib.rs:943`);
  anticipation, overshoot, follow-through (`crates/motion-animation/src/principles.rs:16`); foot lock, IK drag, curve
  editor, onion skin, clip library (`desk/ik_drag.rs:1`, `desk/curve_editor.rs:1`, `desk/onion_skin.rs:1`,
  `desk/clip_library.rs`).
- PARTLY: "snappy pose and hold" is a tuning preset, not a named TV style applied to a whole episode; emotions are five
  (`script/story.rs:74`).
- LACKS: a `double_take` action in the gesture list; a character "reaction hold" clip (reaction hold exists only as
  framing and story beat, `script/shots.rs:52`, `script/story.rs:264`).

### 9. Lip sync

Practice: a small mouth chart, detected from audio with manual correction. Rhubarb uses six basic shapes plus three
optional ones, with an English recogniser and a language-independent phonetic one
([Rhubarb](https://github.com/DanielSWolf/rhubarb-lip-sync)). Other tools automate from audio and allow manual switching
([Moho](https://moho.lostmarble.com/pages/features),
[Character Animator](https://www.adobe.com/products/character-animator.html)).

- HAS: nine-shape chart (`crates/motion-lipsync/src/mouth_chart.rs:1`), Rhubarb estimates
  (`crates/motion-lipsync/src/rhubarb.rs:1`), Finnish spelling-based estimate
  (`crates/motion-lipsync/src/finnish.rs:1`), viseme lane with draggable bars (`desk/viseme_lane.rs:1`), X-sheet
  (`desk/xsheet_panel.rs:1`), one mouth evaluation for all puppets (`crates/motion-lipsync/src/mouth_pose.rs:1`).
- PARTLY: timings are estimates, not forced alignment for Finnish; perceptual quality not measured here.

### 10. Effects

Practice: studio tools ship effects libraries ([Harmony](https://www.toonboom.com/products/harmony)); sitcom style needs
few.

- HAS: weather (`crates/motion-art/src/weather.rs:1`), lights and animated-image props
  (`crates/motion-art/src/lighting.rs:1`), time of day (`crates/motion-art/src/time_of_day.rs:1`).
- LACKS: comic effect stamps (impact lines, sweat drop, motion smear, screen shake as a reusable effect). Camera shake
  exists (`script/story.rs:72`).

### 11. Sound

Practice: dialogue, ambience, foley, effects and music
([CG Spectrum](https://cgspectrum.com/blog/guide-to-animation-pipeline)); broadcast delivery in Europe targets
-23 LUFS ([EBU R 128](https://tech.ebu.ch/publications/r128)).

- HAS: audio cues with trim, gain, pan, fades and track (`script/lib.rs:327`), dialogue/effects/music tracks and music
  ducking (`script/audio_mix.rs:12`, `:49`), editor (`desk/cue_rule_editor.rs:78`, `desk/audio_mix_editor.rs:15`).
- LACKS: a built-in original effects/ambience/music library (the editor expects project-relative 24 kHz mono WAV files,
  `desk/cue_rule_editor.rs:78`); automatic room tone; loudness measurement in LUFS (only peak measurement,
  `crates/motion-audio/src/mix.rs:1`). Output is from mono sources.

### 12. Compositing

Practice: layer characters, backgrounds and effects; grade
([CG Spectrum](https://cgspectrum.com/blog/guide-to-animation-pipeline)).

- HAS: layer planes, groups, blend modes, masks (`crates/motion-art/src/lib.rs:360`), multiplane parallax
  (`crates/motion-render/src/parallax.rs:1`), speaker-coloured captions (`crates/motion-render/src/captions.rs:1`), a
  per-scene transition field (`script/lib.rs:253`). One SVG path for preview and export
  (`crates/motion-export/src/export_preview_parity_tests.rs:1`).
- PARTLY: enough for flat-colour sitcom work; no node compositor, which is not needed for the goal.

### 13. Export

- HAS: MP4 (including streaming Full HD up to 300 s), PNG, SVG, GIF, WebM, storyboard, animatic
  (`desk/export_worker.rs:99-135`, `desk/sequence_worker.rs:262-339`,
  `crates/motion-export/src/streaming.rs:16`); sequence limit 600 s
  (`crates/motion-voice/src/sequence.rs:10`); FFmpeg detection (`desk/ffmpeg_detect.rs:46`).
- PARTLY: the sequence panel shows an FFmpeg full-path text field (`desk/sequence_panel.rs:531`). Story length (900 s)
  exceeds the sequence and streaming limits. ProRes (`crates/motion-export/src/prores.rs:1`) and OTIO
  (`crates/motion-export/src/lib.rs:68`) exist in the library; no desktop call to either was found.
- A repository measurement, not re-run here, reports about real-time Full HD export on an M1
  (`docs/fullhd-performance.md`, "Measured streaming export"). Speech synthesis time is not in it.

## Sitcom shot grammar and comic timing

Practice:

- Keep the camera on one side of the line between two characters so screen positions stay consistent
  ([180-degree rule](https://en.wikipedia.org/wiki/180-degree_rule)).
- A reaction shot cuts to a character's response, usually close, and cues the audience, especially in comedy
  ([Reaction shot](https://en.wikipedia.org/wiki/Reaction_shot),
  [StudioBinder](https://www.studiobinder.com/blog/what-is-a-reaction-shot/)).
- A sitcom director plans whether a joke lands in a single followed by a reaction or holds in a wider shot, tightens for
  a bigger laugh, and avoids flashy camera moves
  ([DGA Quarterly](https://www.dga.org/craft/dgaq/issues/1303-summer-2013/mark-cendrowski)).
- A beat or a longer "pregnant" pause lets a joke register or builds toward the punch line
  ([Comic timing](https://en.wikipedia.org/wiki/Comic_timing)).

Coverage:

- HAS: axis-cross, jump-cut and cut-on-action checks (`script/continuity.rs:57`); automatic shot choice (wide to open,
  medium on a new speaker, close-up on strong emotion) with listeners turning to the speaker
  (`script/story.rs:1900-1940`); explicit `pause`, `hold` and reaction; short-shot review (`script/story.rs:1619`);
  staging hints (`script/staging.rs:33`); bounded reaction cuts in two-speaker direction
  (`script/auto_direction/conversational.rs:56`).
- PARTLY: gaps are fixed constants (0.3 s between beats, 1.0 s reaction, `script/story.rs:81-90`); no comic-timing
  vocabulary (beat, long pause, interrupt/overlap, smash cut) or per-episode pace control. Continuity checks run on the
  shot-list path (`script/shots.rs:536`), while the story compiler has its own review.
- LACKS: automatic reaction cuts in stories unless the writer asks for one (a reaction cut is made only for a beat with `reaction`,
  `script/story.rs:1948`).

## Cross-cutting: seeing and overriding automation

- HAS: rules with triggers, conditions and clip/camera effects, expanded deterministically
  (`script/rules.rs:32`, `:95`, `crates/motion-scene/src/lib.rs:858`); a rule editor
  (`desk/cue_rule_editor.rs:1`); bounded undo history (`desk/project_history.rs:1`).
- PARTLY: the rule list is read-only text naming trigger and effect type (`desk/main.rs:9665`).
- LACKS: a timeline distinction between rule-generated and manual events, and a per-result "why / disable" control
  (no such code found in `desk/timeline_view.rs` or `desk/main.rs`).

## Gap list, ordered by value to the goal (>1 min episode in <10 min)

| # | Gap | Why it matters | Effort (guess) | Depends on |
| --- | --- | --- | --- | --- |
| 1 | Line-based episode editor: pick cast, voices, set; type lines; no YAML, no external assistant | The goal's main path | L | existing story compiler |
| 2 | Project folder, FFmpeg and speech handled automatically | Removes typed paths, a hard stop | S-M | existing detection |
| 3 | One "make episode" action with progress, cancel, per-line errors, then play the whole episode | Time budget and trust | M | 1, 2 |
| 4 | Comic timing controls per line (pause, long beat, interrupt, hold on listener) plus pace preset | Target genre depends on it | M | 1 |
| 5 | Automatic reaction shots, visible and removable | Better cutting without authoring | M | 4, 8 |
| 6 | Visual shot strip (storyboard in the app): click to change framing, length, order | Late fixes stay cheap | M-L | 1 |
| 7 | Thumbnail library of characters, voices (with audition) and backgrounds | Fast, visual choosing | M | new art |
| 8 | Rule/automation provenance on the timeline with override | Owner requirement; prevents surprises | M | rules.rs |
| 9 | Distinct Finnish voices; in-app recording of own lines | Character identity | M-L | license check / mic permission |
| 10 | Original effects, ambience and music set; loudness normalisation | Sounds finished | M | authored audio |
| 11 | Double take and reaction-hold acting; small comic effect set | Genre feel | S-M | rig clips |
| 12 | Consistent length limits (900 / 600 / 300 s) with early warning | Avoids failure at the end | S | none |

Effort: S = days, M = one to two weeks, L = several weeks. These are unmeasured estimates.

**Proposed acceptance check for the goal:** on a clean Mac, a first-time user produces a 60-90 s episode with 3
characters and 2 backgrounds and exports MP4 within 10 minutes, typing only names and lines. Speech synthesis, scene
preparation and export must be timed separately; none of this end-to-end time has been measured.

## Not verified

- The app was not built or run; panel visibility by interface level was not traced.
- No rendering, audio or lip-sync quality judgement; speech synthesis time unknown.
- Adobe Animate's lip-sync help page and two AWN articles refused automated fetching (HTTP 403) and two Toon Boom
  lip-sync documentation pages returned 404; none is cited.
