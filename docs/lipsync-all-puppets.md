# Lip sync for every puppet

One viseme evaluation drives every puppet type. Dialogue timing comes from the
scene's dialogue manifest on the 24 kHz sample clock (manual, imported-audio,
estimated or forced alignment, each with its recorded provenance). Preview and
export read the same viseme at the same sample (`mouths_at`) and pass it to
`motion_scene::apply_speech` and the renderer, so they draw the same mouth.
Nothing here synthesizes, plays or downloads audio or models. Hand edits made on
the timeline's [viseme lane](viseme-lane.md) are applied to that manifest with
provenance `manual`, so preview and export still read one mouth track.

## Shared mouth proportions

`motion_lipsync::MouthPose::of(viseme)` gives jaw opening (speech head dip),
mouth width and lip-to-lip height relative to the rest width. All 13 visemes
have distinct proportions: closed is narrower and flatter than rest, `u` more
puckered than `o`, `i` wider and flatter than `e`, and each consonant group has
its own size. The table is in `crates/motion-lipsync/src/mouth_pose.rs`.

## Per puppet

| Puppet | Mouth for a viseme |
| --- | --- |
| Built-in stick figure | Procedural mouth of `MouthPose::stick_size` (SVG, GPU commands and the desktop painter use the same function). |
| Character Builder | Drawn variants for all 12 speaking visemes; `rest` is the base drawing, so an emotion's smile stays between lines. |
| Cut-out cast, library packs, Albus | Drawn variants for all 13 visemes. |
| Custom rig with a partial `visemes` map | The drawn variant; else a drawn variant of the same classic chart shape (`mouth_pose::resolve_mapped`, e.g. `sh` uses `e`'s drawing); else the base mouth deformed to `MouthPose`. |
| Custom rig without a map but with a part named `mouth`/`suu` (whole id or a `_`/`-` word) | The part deformed to `MouthPose` in its joint frame; colour, outline and texture are kept. A line-thin mouth opens as an ellipse. |
| Custom rig with no mouth part but a part named `head`/`pää` | While a viseme is supplied, a derived mouth (`motion_scene::SPEECH_MOUTH_ID`) is inserted in draw order right after the head part, low on the face, squashed and shifted in turned views and hidden from behind. Silent rigs render exactly as before. |
| Custom rig with neither | Speech head dip only; there is no face to draw on. |

`PreparedRig::speech_mouth` reports which case applies. Derived shapes are pure
functions of the evaluated pose and the viseme: repeated or out-of-order calls
give the same parts, and silence restores the drawn mouth.

## Verification

`crates/motion-export/src/lipsync_puppet_tests.rs` speaks all 13 visemes, one
per frame, on the stick figure, a Character Builder character, the cut-out cast
(Ilona), a library pack character (Aava), Albus, the partial-map acting rig, a
named-mouth rig and a head-only rig. For each frame the exported SVG and the
desktop `ScenePreview` (reading the same manifest) must give identical pixels,
and the mouths must differ between visemes. `LIPSYNC_OUT=<dir>` writes one face
contact sheet per puppet as PNG for review.

This checks structure and determinism, not perceived timing quality: mouth
timing against real recorded speech has not been measured.
