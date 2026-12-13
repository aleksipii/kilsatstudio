# Swap sets and trigger keys

A character can define **swap sets** (named groups of mutually exclusive
variants) and **triggers** (keys bound to one variant or to a gesture).
With *Tallenna laukaisimet* on, pressing trigger keys while the stage plays
records ordinary MotionScript events. While recording, the take shows on the
timeline as red, outlined "●" bars (a pending preview: not selectable, not
yet in the screenplay); when playback stops they become ordinary events that
can be edited, moved or deleted like any other event.
Example: [`examples/swap-triggers/swap-demo.yaml`](../examples/swap-triggers/swap-demo.yaml).

## Schema (`characters.<id>.swaps`, version 1)

```yaml
swaps:
  version: 1
  sets:
    ilme: {kind: expression, variants: {ilo: happy, kiukku: angry}}
    hattu: {kind: parts, variants: {ei: {hat: ~}, lippis: {hat: cap}}}
    oikea_kasi: {kind: hand_shape, hand: right, variants: {osoitus: point}}
    esine: {kind: prop, hand: right, variants: {tyhja: ~, kuppi: kahvikuppi}}
    asento: {kind: pose, variants: {seiso: stand, kyykky: crouch}}
  triggers:
    - {key: "2", set: ilme, variant: ilo}
    - {key: w, gesture: wave, duration: 1.2}
```

| Set kind | Variant value | Recorded event |
| --- | --- | --- |
| `expression` | emotion | `emotion` |
| `prop` | hand prop catalog item, `~` = empty hand | `hold` |
| `pose` | body pose | `pose` (rig with legs) |
| `hand_shape` | `fist`, `open`, `point`, `grip`, `thumbs_up` drawn by the rig's `hands` | `swap` |
| `parts` | rig part → part variant, `~` = base drawing | `swap` |
| gesture trigger | any gesture (`wave`, `laugh`, ...) | `gesture` |

The new event is `{type: swap, at, actor, set, variant}`. It shows the
variant from `at` until the next `swap` of the same set (ties: the later
authored event). Swaps replace the expression and derived hand-shape
variant of their parts; a blink still closes the eyes. Existing screenplays
without `swaps` and `swap` events parse, render and save as before.

Validation (`SwapError`, Finnish text in the editor): version 1 only; names
1–32 characters; at most 32 sets × 32 variants and 64 triggers per character;
keys are one of `a`–`z`, `0`–`9` (never arrows, space, delete or Cmd
shortcuts) and unique per character; references to sets, variants, rig parts,
part variants, hand shapes, catalog items, poses and gestures must exist.
**Two sets that control the same channel are a conflict** (two expression
sets, two prop sets for one hand, two pose sets, or two `parts`/`hand_shape`
sets that touch the same rig part). Gait entries of the named motion library
(`walk`, `run`) are rejected as trigger gestures because a move needs a
destination; `sit` belongs to a pose set.

## Recording and replay

- A press is stored on the 24 kHz sample clock as the start of the frame on
  screen when the key went down: `floor(f · 24000 / fps) / 24000`, which is
  exactly the time preview and export evaluate frame `f` at, for any fps.
- Gestures are shortened to end with the scene. Two presses for the same set
  on one frame keep the later one.
- The take is written when playback stops (or recording is switched off) as
  one source edit and one undo step. If the screenplay changed during the take,
  the take is discarded with a message rather than merged.
- Export and replay read the same events; nothing from the keyboard reaches
  evaluation. Tests compare a recorded take with the same events written by
  hand frame by frame, and the exported SVG with the desktop preview pixels.
- **Re-recording replaces.** A new take replaces earlier *recorded* events of
  the same character and channel inside its time span, in the same single
  source edit (one undo restores them). The channel is the event type a trigger
  records (`emotion`, `pose`, `hold` per hand, `swap` per set, or `gesture`);
  the span is the first to last new event of that channel in this take, ends
  included, so channels the take does not touch are left alone. Events carry no
  "recorded" flag, so an existing event counts as recorded only if a trigger of
  its character would record exactly that event (same value, frame-start time,
  and for gestures the same length). Hand-authored events with other values or
  times off the frame grid are kept; a hand-authored event identical to a
  trigger recording is indistinguishable and is replaced. The stage preview
  while recording already applies the replacement, and the status line reports
  how many events were replaced.
- **A key bound on several characters** records only for the character
  selected in the editor if it binds that key. With no selection (or a
  selection that does not bind the key) every binding records, so group
  triggers stay possible. The panel shows a Finnish warning for each such key
  (`SwapError::SharedKey`, from `shared_keys`); it does not block validation
  because the screenplay stays valid.

## Editor

Inspector → *Vaihtosarjat ja laukaisimet*: choose the character, add sets
by kind, add variants, pick parts, part drawings, hands, items and poses from
lists, bind keys and targets, then *Käytä* (validated, undoable). *Tallenna
laukaisimet* (⇧⌘R) arms recording; the stage shows a key legend, the take
count while recording and the last trigger fired. While recording, the stage
preview and the timeline already show the take.

## Limits

Only headless egui tests exercised the panel, the shortcut and the recording
path; no real window was clicked, so the pending timeline bars were not seen
on a real screen. Replaced events are still drawn on the timeline until the
take lands. Set and variant renames
are done by removing and re-adding.
