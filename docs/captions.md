# Captions and text rendering

Workstream 1 of the [professional animation plan](professional-animation-plan.md).
Captions are derived from `speak` events and drawn on the CPU raster path through
the shared SVG renderer, so scene preview, sequence preview, SVG export, PNG
export and video export (which consumes the PNG frames) produce the same pixels.

## Screenplay

Captions are opt-in: a project without `captions` draws none (existing projects
are unchanged). `captions: {}` turns them on with the defaults below, and
`enabled: false` keeps the style but draws nothing.

```yaml
project:
  title: Doorway
  fps: 24
  width: 1920
  height: 1080
  captions:
    enabled: true          # false disables captions
    font_size: 64          # project pixels
    fill: "#ffffff"        # default fill
    speaker_fill:          # explicit per-speaker colours (character ids)
      BOY: "#ffd400"
    outline: "#000000"
    outline_width: 6       # visible outline thickness in pixels; 0 = none
    bottom_margin: 0.08    # fraction of height below the last line
    max_width: 0.8         # fraction of width; words wrap greedily
    line_height: 1.15      # multiple of font_size
    uppercase: true
```

Validation (`motion-script`): all numbers finite and in range, colours `#rrggbb`,
`speaker_fill` keys must be existing characters, unknown fields are rejected.
The speaker and words come from the event; line breaks, display names and sound
captions can be edited as described below.

## Timing

A cue starts at the speak event's `at`. When the prepared scene manifest holds the
matching dialogue clip (same actor, same 24 kHz placement sample) the cue ends
with that clip's audio, on the same sample clock as dialogue and mouths. With no
prepared audio the end is *estimated* (0.4 s plus 0.06 s per character, at least
one second) and the cue is marked `estimated`; this is a display estimate and not
alignment. Intervals are half-open. Overlapping cues stack upward, latest lowest.

## Rendering

`motion-render::captions` lays text out with the metrics of the bundled font
(advance widths, no kerning, so wrapping is slightly conservative and identical
on every machine) and appends `<text>` elements to the scene SVG inside the same
letterboxed transform and opacity as the scene (so scene fades and crossfades
apply). Outlines use `paint-order="stroke"` so the fill stays on top.

`motion-export` rasterizes with resvg `0.45.1` built with its `text` feature and
an explicit `fontdb` containing only the bundled font; system fonts are never
scanned and every generic family maps to the bundled font.

Errors, never silent omission (reported before export/preview starts, and again at
render time): characters missing from the font (listed with code points), a word
wider than the line, over-long text, or a caption block taller than the frame.
Only the glyph coverage of the bundled font is supported (Latin as shipped in
Anton; not CJK, Arabic, emoji and so on).

## Font and licence

Anton Regular, SIL Open Font License 1.1, bundled unmodified at
`crates/motion-render/assets/fonts/Anton-Regular.ttf` (about 170 KB, SHA-256
`a4ba3a92...ab947cab`). Source: the `ofl/anton` directory of the google/fonts
repository (project: googlefonts/AntonFont). The licence text, copyright line and
source URL are recorded in the repository `NOTICE`, which the macOS packager
copies to `Contents/Resources/NOTICE` and the package audit verifies. This is a
record of the font only; it is not a full third-party licence audit (see
[final-license-audit](workstreams/final-license-audit.md)).

## Actor labels and the GPU path

Actor name labels are still not drawn: their `<text>` is now `display="none"`
(resvg would otherwise draw it now that text is enabled). Other SVG consumers
that honour `display` also hide them. The experimental GPU path accepts captions through
`append_captions` (`crates/motion-render/src/gpu_captions.rs`) but still draws no actor
labels; the CPU path remains the production renderer, and CPU/GPU caption parity was not
measured here.

## SRT and WebVTT sidecar files

`motion-export` `scene_subtitles` and `sequence_subtitles` return SRT or WebVTT
text from the same cue plan as burned-in captions; `write_subtitles` writes it to
a new file and never overwrites. There is no desktop or CLI control yet.

- Times are snapped to the export frame grid (first frame that draws the cue to
  first frame that does not) and rounded down to milliseconds. Sequence times
  include crossfade overlap, so cues from both scenes may overlap.
- Speakers are named by `project.speaker_names`, else by character id:
  `NAME: text` in SRT, `<v NAME>` voice tags in WebVTT. Sound captions have no
  speaker.
- Text is the screenplay text, not upper-cased or wrapped like the drawn
  captions, so the bundled font's glyph limit does not apply. Only authored line
  breaks are kept.
- Sidecar files do not depend on `project.captions` or the caption choice.
- WebVTT escapes `&`, `<` and `>`. SRT has no escaping, so an invisible word
  joiner (U+2060) is inserted where a player would read a tag or override code.
- `estimated_count` reports cues without matching prepared audio.

Opening the files in a media player has not been verified. With FFmpeg on the
`PATH`, the `ffmpeg_reads_the_edited_files` test reads both formats with it.

## Editing line breaks, speaker names and sound captions

*Vienti* stage, **Muokkaa tekstityksiä** (the selected scene). **Tallenna
tekstitysmuutokset** writes every field as one screenplay edit, so one undo
restores the previous text. The words of a line cannot be changed there.

```yaml
project:
  speaker_names: {EMMA: Emma}            # used in SRT and WebVTT only
scenes:
  - id: intro
    composition:
      audio_cues:
        - {id: door, asset: audio/door.wav, at: 4, duration: 1}
      subtitles:
        lines: ["Hei,\nmitä kuuluu?"]     # break these words like this
        sounds: {door: "[Ovi paukahtaa]"}
```

- Burned-in captions and sidecar files read one cue plan, so both show the same
  breaks and sound captions. Burned-in captions still wrap a line that is too
  wide, and do not show speaker names. Sound captions use the default fill.
- A `lines` entry applies to every line of its scene with exactly the same words
  (ignoring spacing), whoever says it. It follows a moved or retimed line. After
  the words change it no longer applies and is dropped at the next save.
- A newline inside the spoken `text` itself is still drawn as a space.
- A sound caption starts at its cue's `at` and ends after the cue's `duration`.
  Without a `duration` the end is estimated from the caption length, capped at
  the scene end, and counted in `estimated_count`. Removing a cue removes its
  caption. A muted or zero-gain cue keeps its caption.
- A project with any of these edits is saved as `.kilsat` format version 7;
  older builds reject it by version. Projects without them are unchanged.

## Desktop caption choice (user-level override)

The desktop inspector has a labelled **Captions** control: *Follow screenplay*
(default), *Show*, *Hide*. It is an override layered on top of
`project.captions`, never a rewrite of the screenplay.

- `motion_script::CaptionMode` (`Follow` / `Show` / `Hide`) is resolved in one place,
  `motion-export` `captions::style_for`, which builds the caption plan for every
  consumer: `ScenePreview::new_with_captions`, `SequencePreview::render_frame_captions`,
  `export_scene_with_art_captions` / `export_png_scene_with_art_captions` /
  `export_mp4_scene_with_art_captions`, and `export_{png,svg,mp4}_sequence_captions`.
  The older entry points delegate with `Follow`, so existing callers are unchanged.
- `Follow`: exactly the screenplay (no style or `enabled: false` draws nothing).
  `Hide`: nothing is drawn. `Show`: draws with the screenplay's style, even when it
  says `enabled: false`.
- `Show` needs a `project.captions` style; there is no hidden default. Without one,
  or when text cannot be laid out (missing glyph, word wider than the line), the
  preview or export fails with the real error (`captions: ... project.captions ...`
  or the glyph list). The scene preview mirrors caption errors to the status line,
  the sequence preview shows them in its status, and export reports them as the
  export error. Nothing is silently dropped. `Hide` never fails on undrawable text.
- The scene preview, sequence preview and the export workers all receive the same
  mode from the same app field; changing it starts a new preview snapshot.
- Not screenplay text and not in undo history: changing the choice adds no undo
  entry and leaves the source untouched.
- Persistence: `.kilsat` project documents carry an optional `caption_mode` field
  (`"show"` / `"hide"`), written only when it is not `Follow`, so existing projects
  keep their bytes and load unchanged. A document that stores the field is not
  readable by a build without this field (strict `deny_unknown_fields`). Plain
  `.yaml` screenplays have nowhere to store it, so the choice is session-only
  there. The saved value is read on open and written on save to `.kilsat`.
- Actor labels stay undrawn. (At the time of this change the GPU path drew no text; it now has `append_captions`, see above.)

Tests: `motion-script` (resolution table), `motion-project` (optional, byte-compatible
field, round-trip, bad value rejected), `motion-export` `caption_tests.rs` (Show,
Hide, Follow over absent/disabled/enabled styles change pixels as expected; scene
preview, sequence preview, scene PNG/SVG and sequence PNG/SVG exports agree per
mode; Show without a style and missing glyphs are errors), `studio-desktop`
(export worker and sequence worker tasks receive and apply the mode; headless egui
draw of the control; override leaves source and history alone). Not exercised: the
control by hand in a running window, and save/reopen of the field through the
desktop's file dialogs (the field is tested at the `motion-project` layer).

## What the tests establish and what they do not

Headless tests (`crates/motion-export/src/caption_tests.rs`, `motion-render`
caption unit tests, `motion-script` style tests) show: text changes pixels,
per-speaker and default fill colours, outline colour, enable/disable, opt-in,
deterministic wrapping and ink within the line width and safe margins, estimated
versus audio-derived timing, identical bytes across SVG-to-PNG, scene preview and
sequence preview, a font database holding one font, and missing-glyph errors.
They do not establish typographic quality, readability, kerning-accurate widths,
or behaviour on a physical Mac; no desktop UI was exercised.

### Optional caption backing

`project.captions.background: '#15121f'` adds an opaque full-width strip behind
active captions on the shared SVG path. It is fixed in screen space, so camera
moves cannot put the text back on a blanket or prop. The strip includes padding
for glyph outlines and extends to the bottom edge. It is absent during silence;
omitting `background` preserves transparent captions. Colours must be `#rrggbb`.
