# Rules, blocks and dialogue-to-episode: design

Phase 1 design only. No code was changed, built or run. All claims about the app come from reading source at `745b2aa`;
behaviour was not exercised. Paths are relative to the repository root. No external sources are used.

## 0. Decisions in short

1. **One source of truth: the MotionScript `Script`** held as project source text. Blocks, timeline, inspector and the
   dialogue view are projections of it. Nothing else stores animation.
2. **Live rule output is derived, never written back.** It is recomputed by the existing expansion
   (`Script::expand_rules`), so it cannot drift from what preview and export show.
3. **One expansion function.** Built-in automatic direction is added to that expansion, not to a second engine.
4. **Manual beats rules**, always, by dropping the rule output and saying why. It must not be an error.
5. **Opt in.** A project without the new settings evaluates exactly as today.

## 1. What exists

### 1.1 Rules

| Fact | Evidence |
| --- | --- |
| Named rules `on` / `when` / `then`; triggers emotion, speak, gesture, move, time, key | `crates/motion-script/src/rules.rs:38-49`, `:146-157` |
| Effects are only `clip` and `camera` (push, pull, pan) | `rules.rs:102-133` |
| Pure expansion, ordered by rule name then time; rules never fire on rule output | `rules.rs:262-283`, `:285` |
| Bounds: 64 rules, 128 outputs per scene, 1024 per project | `rules.rs:23-30` |
| A trace (`RuleFiring`) is produced | `rules.rs:233-259` |
| Preview and export evaluate the expanded script | `crates/motion-scene/src/lib.rs:854-868`, `:902-924`; `crates/motion-export/src/frames.rs:54`, `streaming.rs:332` |
| Validation expands rules | `crates/motion-script/src/lib.rs:1786-1789` |
| Desktop editor: inspector section with apply/reset | `apps/studio-desktop/src/cue_rule_editor.rs:221-270`, `main.rs:6465-6540` |

Gaps found:

- **Clip effects do not work on custom rigs.** A clip instance on a custom-rig actor is rejected
  (`lib.rs:1979-1981`). The story pack characters are custom rigs, so for them a user rule can only move the camera.
  This is the largest gap.
- **Manual work does not win.** A rule camera span that contains an authored camera key is a `Conflict`
  (`rules.rs:474-481`), so the whole script fails validation. Two overlapping camera rules fail too (`:462-470`).
- **Provenance is discarded.** `expand_rules` drops the firings (`rules.rs:268-270`); no desktop code reads them.
- **Output IDs are positional** (`r_<rule>_<n>`, `rules.rs:431`): inserting an earlier trigger renumbers later
  outputs, so they cannot carry overrides.
- **`key` rules never fire outside tests**: `expand_rules_with_events` has no non-test caller in `apps/` or
  `crates/` apart from the `rule_expansion_cost` example.

### 1.2 Automatic behaviour already present

| Behaviour | Where | Kind |
| --- | --- | --- |
| Blink, seeded by actor and time window | `crates/motion-rig/src/definition.rs:1658-1669`, used at `motion-scene/src/lib.rs:1546` | live, per rig |
| Breath and weight shift, paused around actions | `crates/motion-scene/src/idle.rs:45-95`, `crates/motion-animation/src/idle.rs` | live, per rig |
| Gaze tracks (point or actor) | `motion-script/src/lib.rs:305-318`, `motion-scene/src/lib.rs:940-1011` | authored data |
| Speaker and listener gaze, reaction cuts, shot choice, slow push | `crates/motion-script/src/story.rs:1758`, `:1905-1913`, `:1926-1935`, `:1948-1975`, `:2744` | baked at story compile |
| Two-actor auto direction, reaction shots | `crates/motion-script/src/auto_direction/` (`conversational.rs`) | baked |
| Edit review (flash cut, long shot, speaker off screen, fast speech, silence) | `story.rs:397-433`, `:1619-1695` | shown after story import |
| Axis cross, jump cut, cut on action | `crates/motion-script/src/continuity.rs:57-91`, `:460` | only for `ShotList` |
| Simultaneous actions, grounded arcs, short anticipation | `crates/motion-script/src/staging.rs:75`; `apps/studio-desktop/src/principle_hints.rs:45` | any `Script` |
| Acting profiles (energy, expressiveness, tempo) | `crates/motion-script/src/acting.rs:1-35` | live and compile |

`blink` is defined in the stick-studio starter pack, and the character builder writes it
(`crates/motion-library/src/character_builder.rs:1401`). The original seven-bone figure was not checked for blinking.

### 1.3 Blocks, timeline, dialogue

- A palette drop creates ordinary events appended to the scene, or copies clip keys, then records undo
  (`apps/studio-desktop/src/motion_blocks.rs:135-294`, `main.rs:1234-1300`). This already is the right direction.
- Blocks exist only for gait, gesture, facing, pose, locked walk and saved clips (`motion_blocks.rs:7-42`). There are
  none for speak, emotion, hold, swap, gaze, camera, pause or reaction.
- There is no reverse mapping: nothing turns an existing event back into a block.
- Every edit reserialises YAML; comments inside sections are lost (`motion-script/src/format.rs:9-11`,
  `lib.rs:1744-1757`).
- Story import compiles YAML into a `Script` and replaces the project source; the story text is not kept
  (`story.rs:1231`, `main.rs:2922-2960`). Recompiling would overwrite manual edits.
- Plain `NAME: line` input exists twice, both limited: `quick_start.rs:19-80` (fixed seconds per line, one scene) and
  `auto_direction/parser.rs:13-95` (16 lines, 2 speakers, 60 s; `auto_direction/mod.rs:16-20`). Neither can make the
  owner's episode of more than one minute with three characters. The story path can: 6 cast, 12 scenes, 900 s
  (`story.rs:28-37`).

## 2. Rule-based animation

### 2.1 Layers and priority

Highest wins. A lower layer's output that collides with a higher one is **suppressed with a reason**, never an error.

| Rank | Layer | Stored as |
| --- | --- | --- |
| 1 | Manual events, camera keys, gaze tracks, joint/bone tracks | `events`, `composition` (today) |
| 2 | Per-output user override | `composition.rule_overrides` (new) |
| 3 | User rules, by `priority` (new, default 0, higher first), then name | `rules:` (today) |
| 4 | Built-in direction pack | `direction:` (new) selects it |
| 5 | Rig layers: blink, idle | rig definition (today) |

Collision means, per channel and actor, overlapping half-open intervals on integer frames:

| Channel | Collides with |
| --- | --- |
| camera | any manual camera key inside the span; a higher-ranked camera output |
| gesture / body | a manual gesture, pose change or move of that actor; manual joint keys on the same joints |
| gaze | a manual gaze key for that actor (the whole actor track for that scene if it has one) |
| face emotion | a manual emotion event of that actor at the same frame |
| clip | keeps today's blend semantics; only a duplicate ID is resolved |

Existing valid projects cannot contain today's camera conflicts (they would not validate), so turning those errors
into suppressions does not change any saved project's output.

### 2.2 Rule format

Extend `Rule`; do not add a language. All new fields are optional and omitted when default.

```yaml
rules:
  kysymys_katse:
    on: speak
    value: question            # new for speak: question | exclaim | trailing
    when: {emotion: neutral}
    then: {type: look, who: listeners, target: speaker, offset: 0.2}
    priority: 10               # new
    enabled: true              # new

direction:                     # new, top level; absent means today's behaviour
  version: 1                   # pins built-in behaviour
  preset: sitcom
  camera: true                 # per-family switches
  reactions: true
  gaze: true
  gestures: true
  timing: true
```

`priority` reverses the earlier decision A03-D1 (the rule name is the priority,
`docs/agents/A03-saannot-tapahtumat.md`); equal priorities still order by name, so existing results do not change.
The orchestrator must accept this before R1.

New triggers: `line_end`, `scene_start`, `pause` (authored gap of at least N seconds). All are computed from authored
events, so the no-chaining guarantee of `rules.rs` stays. New effects, each producing an existing primitive:

| Effect | Produces | Works on custom rigs |
| --- | --- | --- |
| `gesture {value, duration}` | `Event::Gesture` | yes, subject to the joint check at `lib.rs:2546` |
| `emotion {value, intensity}` | `Event::Emotion` | yes |
| `look {who, target}` | gaze keys | rigs with `eyes` |
| `shot {framing: wide, two_shot, close_up, over_shoulder, speaker}` | camera cut keys | n/a |

`shot` must reuse the framing and set-bounds code now private to `story.rs` (`:1405`, `:2647-2760`): move it to a
shared module and have the story compiler call it. `precheck` (`rules.rs:186`) must list the new names so that old and
new builds report unsupported values explicitly.

### 2.3 Built-in direction pack, version 1

Each row is a function `authored scene -> outputs with reasons`. Numbers reuse today's constants.

| Family | Rule | Note |
| --- | --- | --- |
| Blink | Keep rig blink. Optional per-actor off switch and manual "blink now" swap. Do not add a second blink clock | rank 5 |
| Idle | Keep idle layer and its fades | rank 5 |
| Gaze | Scene start: nearest neighbour. On speak: listeners look at speaker after 0.2 s, speaker at partner | move of `story.rs:1758-1913` |
| Gesture | Table, first match, at most one per line: `?` shrug; `!` point; line starting "ei"/"no" shake_head; "joo"/"kyllä"/"yes" nod; laughter words laugh. None on lines under 1 s or within 4 s of the same actor's last generated gesture | word lists in one data file, Finnish and English |
| Emotion | Only from an explicit tag on the line. Punctuation never sets emotion | keeps the rule in `parser.rs:12-14` |
| Camera | First line wide; same speaker keeps the shot; speaker change: medium; tagged angry, surprised or sad: close-up; never cut within `MIN_SHOT_SECONDS`; wide when anyone walks | `story.rs:1926-1935`, `:430` |
| Reaction | After a `!` line, or a line followed by an authored pause of 0.8 s or more: cut to one listener, hold, no dialogue overlap. At most one in four lines | insert only inside existing gaps |
| Timing | See 2.4 | |

These are staging heuristics. They do not understand the text and do not judge comedy; the UI should call results
"ehdotus" and never claim otherwise.

### 2.4 Comedic timing

Timing changes event times, which audio, mouths and export all depend on. It therefore happens **once, as authored
data**, when lines are laid out (compile or an explicit "ajoita uudelleen" edit), never as a live rule. Defaults come
from `story.rs:80-85` (lead 0.5 s, gap 0.3 s, tail 0.8 s); a `(tauko 1,5)` marker or a pause block sets the value
explicitly. Suggested preset "punchline": 0.6 s hold before the last line of a scene and 1.2 s reaction hold after it.
The values are untested taste defaults.

### 2.5 Continuity checks

Report only, never alter. Run on the expanded `Script`, reusing the thresholds of `continuity.rs:44-51` by adding a
`Script`-based entry point beside `check_continuity` (which needs a `ShotList`). Merge with `ReviewNote`
(`story.rs:397`) and `check_staging` into one list: severity, scene, time, message, "siirry kohtaan", "hyväksy"
(stored in overrides).

### 2.6 Determinism

- Inputs: script, `direction.version`, event log. No clock, no randomness, no network, no filesystem.
- Ordering: `BTreeMap`; sort key (priority, name, trigger frame, authored index). Times compared on integer frames.
- Variation (for example which listener reacts) uses the FNV seed pattern of `idle.rs:34-41`, fed with scene and
  actor IDs, never list position.
- A behaviour change to the pack means `version: 2`; version 1 stays and keeps golden tests.
- Preview equals export because both use `ValidatedScript`. Verify and test the paths that read an unexpanded script
  (OTIO, storyboard, shot list, captions, audio preparation); **not verified here**.
- Cross-architecture bit equality of floating point output is not verified.
- `motion_scene::evaluate` re-expands on every call for scripts with rules (`lib.rs:911-920`) and the desktop calls it
  at the playhead (`main.rs:4104`, `:4249`). Cache a `ValidatedScript` per source revision before adding rules.

### 2.7 See, explain, edit, override, undo

`expand_rules` returns outputs with provenance (extend `RuleFiring`):

```rust
pub struct Provenance {
    pub origin: Origin,            // UserRule(name) | Direction{version, family}
    pub anchor: Anchor,            // scene id, actor, trigger kind, trigger frame, ordinal
    pub reason: ReasonCode,        // localised to Finnish by the desktop
    pub status: Status,            // Applied | Suppressed{by} | Overridden | Orphaned
}
```

| Need | UI |
| --- | --- |
| See | Timeline draws generated items hatched with an "A" badge; manual items solid; suppressed items as a faint outline (toggle). Colour is not the only signal |
| Explain | Selecting one shows: "Sääntö *kysymys_katse*: MIKA kysyy (2,4 s), joten kuuntelijat katsovat häntä." |
| Edit | "Muokkaa" converts that output into ordinary authored data and suppresses its source, in one edit |
| Override | "Poista tämä" adds `{anchor, rule, action: off}`; rule-wide off uses `enabled: false` or a family switch |
| Undo | Every action is one source transaction through the existing history (`main.rs:702-722`, `project_history.rs`) |

Overrides are anchored to the **trigger**, not to `r_<rule>_<n>`. Edits made through the app (retime, delete) rewrite
affected anchors in the same transaction. After raw text editing an unmatched override is listed as orphaned, not
dropped silently. Stable per-event IDs would be more robust, but touch every `Event` constructor and the format;
rejected for now.

## 3. Block authoring

### 3.1 One model, three views

```
dialogue view --\
block view    ----> edit transaction (motion-script) --> Script --> expand --> evaluate --> preview/export
timeline      --/                                          |
text editor   ----- parse ---------------------------------/
```

Blocks have no file, position or ID of their own. A block is a label over one authored event (or a known group of
them) in time order per actor. So text to blocks is a pure function, blocks to text is the existing transaction, and
no synchronisation is needed.

| Block | Script data | Reverse mapping |
| --- | --- | --- |
| Puhe | `speak` | exact |
| Kävely / gait | `move` plus a `face` at the same frame | group; `foot_lock` gives locked walk |
| Ele, Asento, Suunta, Tunne, Esine, Vaihto | `gesture`, `pose`, `face`, `emotion`, `hold`, `swap` | exact |
| Tauko | gap between speak events | derived; resizing ripples later events in the scene |
| Kamera | camera keys | cut presets only; other keys show as "mukautettu kamera" |
| Katse | gaze keys | actor or point |
| Tallennettu liike | copied joint/bone keys | **one way**: after dropping it shows as "avainruudut"; do not guess the clip name |

Anything a block cannot express (arc, bezier, principles) stays in the event and shows a "lisäasetukset" mark; block
edits must change only the fields they own. Unknown data is never discarded. Invalid text keeps the last valid views,
read-only, with the parse error. The `seq`/`par` schedule language in `compiler.rs` lowers one way into `Script`; how
the desktop treats such a source after a block edit was not verified and needs a test before blocks are offered for it.

Smaller fix while extending: `motion_blocks::speed` (`motion_blocks.rs:88-98`) and `story::GAIT_SPEEDS`
(`story.rs:93`) are two tables for the same thing; keep one.

### 3.2 Provenance, versioning, compatibility

| Content | Meaning | Stored |
| --- | --- | --- |
| Authored (typed, dropped, or written by the dialogue generator) | the user's content, editable | `events`, `composition` |
| Live rule output | suggestion | not stored |
| User decision about an output | override or accepted note | `composition.rule_overrides` |

The generator's own output (lines, positions, walks) is ordinary authored content with no per-event provenance.
Everything that should stay "automatic" is left to the live layer.

Compatibility:

- `Script` has no version field and its types use `deny_unknown_fields`, so an older build rejects the new keys with an
  error rather than ignoring them. That is the desired failure.
- Save the new keys only when used (`skip_serializing_if`). Old projects round-trip unchanged.
- In `.kilsat`, raise the saved format version only when a new key is present, following the version 3 precedent
  (`crates/motion-project/src/lib.rs:18-25`, `:157-167`), so older builds say "unsupported version".
- **Owner approval needed:** this is an additive screenplay and project format change. The redesign brief for UI work
  says formats must not change, so it belongs to a separate rules workstream.
- Existing `rules:` keep their meaning; missing `priority` is 0, missing `enabled` is true.

## 4. From "NAME: line" to an episode, with no YAML shown

Input the user sees:

```
== Olohuone ==
MIKA: Kuka söi viimeisen palan?
SANNA (vihainen): En minä!
(tauko 1,5)
PEKKA: ...Se oli hyvä pala.
```

Flow:

1. Write or paste. A scene heading is optional and may also be chosen from a background picker.
2. Each new name gets a row: pick character and voice from thumbnails. Remembered per project.
3. "Luo jakso": lines become a `Story` value in memory (not text), passed to the existing story validator and
   compiler. Split `compile_story` into parsing plus `compile(&Story, ...)`. No YAML is generated for display.
4. Positions default by cast order (left, right, centre). `direction: {version: 1, preset: sitcom}` is written, and
   the compiler then **omits** its own gaze, reaction cuts and automatic shots, leaving them to the live layer
   (today's behaviour remains for YAML story import).
5. Speech is prepared on the existing worker and measured lengths are passed as `MeasuredLine`
   (`apps/studio-desktop/src/direction_worker.rs:436-492`). Without a voice model the timings are estimates and must be
   labelled so; model downloads keep asking for consent.
6. Result opens in the dialogue view. Errors are Finnish and point at the input line.

After generation the dialogue view is **derived from `speak` events**. Editing a line edits the event; a changed
length ripples later events of that scene (one pure transaction, one undo step). No second copy of the dialogue is
stored. "Luo kohtaus uudelleen" is explicit, warns that manual changes in the scene are lost, and is undoable.

Parsing: one tokenizer shared with `auto_direction::parser` (which keeps its own limits). Vocabulary for tags is a
closed table mapped to `EMOTIONS` (`story.rs:74`); an unknown tag is an error with suggestions, never ignored. More
than 64 KiB, 200 lines or the 256 KiB script limit (`auto_direction/mod.rs:14`) is reported before generating; the
real size of a generated episode was not measured. The ten-minute goal depends on speech synthesis speed and was not
measured.

## 5. Implementation plan

Effort: S under about 300 changed lines, M about 300-900, L more. One writer per path at a time.

| ID | Work | Owns | Effort | Needs |
| --- | --- | --- | --- | --- |
| R1 | Expansion returns provenance; suppression instead of camera conflicts; `priority`, `enabled` | `motion-script/src/rules.rs`, `rules_tests.rs` (A03) | M | none |
| R2 | Effects `gesture`, `emotion`, `look`, `shot`; new triggers; shared framing module | `rules.rs`, `motion-script/src/framing.rs` (new), `story.rs` framing only (A03) | L | R1 |
| R3 | Overrides and anchors; format versioning; anchor rewrite in edits | `motion-script/src/lib.rs`, `motion-project/src/lib.rs` (A03, orchestrator approves shared types) | M | R1, owner approval |
| R4 | `direction` pack v1 and word tables | `motion-script/src/direction/` (submodule of the expansion, new) | L | R2 |
| C1 | `Script` entry point for continuity; one merged note list | `continuity.rs`, `staging.rs` | S | R1 |
| D1 | `compile(&Story)`, dialogue tokenizer, live-direction mode | `story.rs`, `motion-script/src/dialogue.rs` (new) (A02) | M | R4 |
| D2 | Ripple edit transactions | `motion-scene/src/event_edit.rs` (A04) | M | none |
| P1 | Cached `ValidatedScript`; parity check of export paths | `motion-scene/src/lib.rs`, `motion-export` (A04, A10) | S | none |
| U1 | Provenance on timeline, explain/override panel, rules panel | `timeline_view.rs`, `cue_rule_editor.rs`, new `rules_panel.rs` (A09) | L | R1, R3 |
| U2 | Blocks from events, new block types | `motion_blocks.rs`, new `block_view.rs` (A09) | L | D2 |
| U3 | Dialogue view and cast picker | new `dialogue_panel.rs`, `direction_worker.rs` (A09) | M | D1, D2 |

`story.rs` is touched by R2 and D1: run them in sequence. `main.rs` is 15 794 lines; U1-U3 add only wiring there, one
at a time, through the UI owner. Order: R1, then P1 and D2 in parallel, R2, R3, R4, C1, D1, U1, U2, U3.

### Acceptance criteria

| ID | Done when |
| --- | --- |
| R1 | A manual camera key inside a rule span keeps the script valid, the rule output is reported `Suppressed` with its cause; expanding twice gives equal script and provenance; projects without new keys give byte-identical `to_source` and equal evaluated frames before and after |
| R2 | Each effect works on a stick-studio custom-rig actor; story compile output of the example story is unchanged after the framing move |
| R3 | Override survives retime and save/load; raw edit that removes the trigger lists it as orphaned; a file without overrides saves at the old version |
| R4 | Golden output for a three-actor scene; frame N by direct seek equals sequential playback and the exported frame; family switches remove only their own outputs; no output overlaps a manual item |
| C1 | Axis cross and jump cut are reported for a plain `Script` scene; checks never modify it |
| D1 | The sample in section 4 compiles for three characters; over 60 s and over 16 lines work; every input line appears once, in order; errors name the input line |
| D2 | Lengthening a line shifts later events, gaze and camera keys together; result validates; one undo restores bytes |
| P1 | Playhead moves do not re-expand an unchanged source; named export paths have a parity test or a documented reason |
| U1 | Every generated item can be selected, shows a Finnish reason, and can be edited, turned off and undone by keyboard; manual and generated differ without colour |
| U2 | Every event type has a block; dropping then reading back gives the same block; editing a block preserves fields it does not show |
| U3 | A new user goes from three lines to a playing scene without seeing YAML, JSON or a path (needs an owner or tester run) |

All code work also runs the four cargo checks in `AGENTS.md`. Visual results need to be looked at in the running app;
tests alone do not show that the direction looks good.

## 6. Open questions for the owner

1. Approve the additive format change (`direction`, `rule_overrides`, `priority`, `enabled`)?
2. Should an imported dialogue default to live direction on (recommended)?
3. Are `key` rules (performed input) wanted in preview and export, or should they be hidden until wired?
