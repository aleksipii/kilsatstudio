# Controlled English (V3, first slice)

Status: **implemented as a library module and offered in the desktop script stage
(`apps/studio-desktop/src/controlled_actions.rs`, "Luo kohtaus toiminnoista"); not exercised
in a window.** Part of phase V3 of the
[development plan](autonomous-studio-development-plan.md). No language model is used; the
result depends only on the input text.

Code: `crates/motion-script/src/controlled_language.rs` (`interpret_en`), tests in
`controlled_language_tests.rs`, example `examples/controlled-language/server-room.txt`.

The module turns one scene of simple English sentences into story YAML (`kilsat_story: 1`).
That YAML goes through the existing `story::compile_story`, so validation, timing and the
rest of the pipeline are unchanged and there is no second parser or compiler.

## Input

```text
Title: Server Room Noise
Set: toimisto            # a set from the catalog
Language: en             # en or en-gb
Time: night              # optional
Cast: Veikko, Sisu       # catalog character ids
Start: Veikko left, Sisu far_right
---
Veikko stops and is startled.
```

One clause per sentence; `X stops and is startled` is two clauses with the same subject.

## Vocabulary

| Sentence | Becomes |
| --- | --- |
| `X walks/moves/goes to <position or character>` | `move_to` |
| `X runs to ...` | `move_to` with gait `run` |
| `X approaches Y` | `move_to` Y |
| `X looks at Y`, `X turns to look at Y` | `look` |
| `X stops` | short hold |
| `X is/looks/feels <emotion>` | `emotion`; known: happy, sad, angry, surprised, neutral, calm |
| `X says: "..."`, `X whispers: "..."` | `say` |
| `Pause`, `Pause 1.5 seconds` | `pause` (0–30 s) |

Manner words: `carefully` (gait sneak), `quietly` (tiptoe), `slowly` (pace 0.6) and `quickly`
(pace 1.4) apply to moves; on other sentences, and for `suddenly`, they are reported as not
applied.

A dialogue sentence holds nothing but `X says: "..."`, and a pause nothing but `Pause` or
`Pause N seconds`; extra words are reported instead of being dropped.

## In the desktop app

The pickers supply the header (title, set, time, cast and start positions; language `en`), so
only sentences are typed. "Esikatsele toiminnot" lists what was understood and, in Finnish,
every sentence that was not; applying stays unavailable until none are left. A fully
understood input is compiled off the event loop and summarised (length, shots, lines).
"Käytä kohtausta" then **replaces the open project** with that story, as the pasted-story
flow does, and one undo restores the previous project. It does not add a scene to the
existing project, and the preview is a text summary, not a rendered picture.

## What it does not hide

- A sentence it cannot interpret is returned as `Unresolved` with a reason (not a character,
  unknown word, unknown position, plural subject). Nothing is guessed.
- `Interpretation::coverage()` is interpreted clauses divided by all clauses. It measures
  vocabulary coverage, not whether the animation is good.
- Approximations are in `Resolved::note`: the story format has no fear emotion, so `scared`
  and `startled` become `surprised`; `whispers` is spoken normally because speech style is
  not acoustic conditioning (`AGENTS.md`).

## Limits of this slice

English only, one scene, no plural subjects, no camera, lighting or sound sentences, no
reference words (`he`, `the other`). Header errors are reported together; a body with no
interpretable clause is an error. Finnish needs morphology and is a separate step.
The example scene uses the existing `toimisto` set because the planned server-room set and
cat characters do not exist yet (V1 and V4).

## Checks actually run

macOS (Apple Silicon): `cargo fmt --all --check`, `cargo check --workspace`,
`cargo clippy --workspace --all-targets` (no warnings), `cargo test --workspace`
(1805 passed, 0 failed, 16 ignored). Ten new tests cover compile-through, determinism,
reported approximations, unknown words, plural subjects, header errors, quoting and decimals.
No desktop window, speech or export was exercised.
