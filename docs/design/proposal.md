# Koeta Studio: design proposal and roadmap (phase 1)

Status: **approved by the owner on 2026-12-26**: layout A, the additive versioned format change, and the moves in section 3.
The art was not commented on and stays as drawn until the owner says otherwise.

Inputs: [UI audit](ui-audit.md) (inventory checklist and 29 problems), [production workflow research](../research/pro-studio-workflow.md),
[rules and blocks design](../research/rules-and-blocks.md), [characters](concepts/characters/README.md),
[backgrounds](concepts/backgrounds/README.md), [mockups](mockups.html).

The three characters (Margo Vanta, Juno Pelle, Otto Brask) and three sets (living room, depot bar, street) are original.
The genre is the reference, not any existing show.

## 1. What "good" means here

A first-time user produces a 60-90 s episode with three characters and two backgrounds and exports MP4 within 10 minutes,
typing only names and lines. No YAML, JSON or file path is shown. Speech, scene preparation and export are timed
separately; none has been measured yet.

Rules give consistent staging, cutting and timing. They do not give the drawing, acting or writing quality of a
studio-produced network sitcom.

## 2. Layout directions

| | A: Stages (recommended) | B: Script in the middle | C: Workbench |
| --- | --- | --- | --- |
| Idea | Script, Cast and places, Preview, Export | Dialogue left, picture right | Library, stage, inspector, timeline; workspaces |
| New user | best | good | hardest |
| Expert | good with stage shortcuts | limited | best |
| 1280 x 800 laptop | fits | tight | tightest |
| egui cost | own panels per stage | own card list | own docking or a new dependency |

Recommendation: A, with C's library and properties as collapsible panels inside Preview.

## 3. The three levels

Level 1/2/3 is replaced by the stages plus one "Asiantuntijatyökalut" switch that reveals rig, weights, Metal check,
performance and runtime settings. Level names currently do not predict contents (audit problem 10). Nothing is removed:
every line of the audit inventory gets a home before the old layout is deleted. Proposed moves that need your yes:

- "Ei tekoälyä" moves from the toolbar to project settings.
- Piper path, Python and runtime fields move under expert tools; bundled engines are used automatically.
- MotionScript text stays, as an expert view.

## 4. Visual system

- Surfaces #17181d, #1f2128, #2a2d36; text #f2efe8; muted #a9a7b3; accent #f0b441 with dark text.
- Rule-made items: dashed #7fc8b8 outline plus "S". Manual items: filled. Never colour alone.
- Spacing 4/8/12/16/24; radius 8; one primary button per screen; 28 pt minimum target (existing).
- Keep the bundled egui fonts at first. Icons are painted or come from a set whose license is recorded before use.
- States for every component: default, hover, focus (own visible ring), pressed, selected, disabled with a reason, busy.
- Dark, light and high-contrast themes stay; contrast tests extend to the new tokens.

## 5. Onboarding, empty states, shortcuts

- Start screen: new episode, example, open (with recent projects).
- Each empty stage says the one next action and offers it as a button.
- Cmd+1..4 switch stage, Cmd+K command search, Cmd+Return "Tee jakso", Cmd+E export, Space play.
- The existing tour and help are rewritten for the new shell in the same PR that replaces it.

## 6. egui

Stay on egui 0.31. No blocker found (audit section 3). Own work needed: component variants, focus ring, thumbnails,
accessibility nodes for timeline items and stage characters. Free docking is not proposed.

## 7. Roadmap

Effort: S under about 300 changed lines, M 300-900, L more. One writer per path; `main.rs` has one owner at a time.
Every PR keeps the app working and runs the four cargo checks.

| # | PR | Effort | Needs | Done when |
| --- | --- | --- | --- | --- |
| 1 | Theme and components (new modules) | M | - | contrast tests pass; before/after screenshots |
| 2 | No paths: automatic project folder, FFmpeg, bundled speech | M | - | a packaged build prepares speech and exports without a typed path |
| 3 | App shell with four stages, existing panels moved in | L | 1 | every inventory item reachable; screenshots |
| 4 | Rule provenance; manual wins (R1, P1) | M | - | manual camera key inside a rule span keeps the script valid; same input, same output |
| 5 | Line editor and "Tee jakso" (D1, D2, U3) | L | 3, 4 | three lines become a playing scene; errors name the line |
| 6 | Margo, Juno, Otto as rigs, with motions incl. double take | L | - | rendered frames of every view, expression and mouth inspected |
| 7 | Three sets as app backgrounds, two framings each | M | - | all three in one project under the layer limit; frames inspected |
| 8 | Staging rules: blink, gaze, idle, gestures, speaker camera, reactions, timing (R2-R4, C1) | L | 4, 6 | frame-by-seek equals playback and export |
| 9 | Timeline provenance, explain/override panel, rules panel (U1) | L | 4, 3 | every generated item shows a reason, can be edited, disabled, undone by keyboard |
| 10 | Blocks in both directions, drag and drop (U2) | L | 5 | drop then read back gives the same block |
| 11 | Character, voice and background library with thumbnails | M | 3, 6, 7 | thumbnails rendered off the UI thread |
| 12 | Demo scene 30-60 s built with app features and exported | M | 5-8 | MP4 watched; export time recorded |
| 13 | Original effects and music, accessibility pass, help | M | 3 | VoiceOver and keyboard tried on a Mac |

PRs 2, 4, 6 and 7 can run in parallel (no shared files). 6 and 7 are the art work; 1, 3, 5, 9 and 10 touch the desktop.

## 8. Known limits found

- SVG cannot be imported as a background, and the three sketches need about 1119 layers against a limit of 1024.
- Character sheets have no rig definitions yet; the SVG puppet importer reads only a front drawing. Side view hides the far arm.
- Rules cannot currently move the pack characters, only the camera; a manual camera key inside a rule span makes the
  script invalid (rules design, sections 1-2).
- Automatic direction is capped at two speakers, 16 lines and 60 s; longer episodes must use the story compiler.
- The bundle appears to have one Finnish voice; other Finnish voices are pitch variants.
- Length limits disagree: story 900 s, sequence export 600 s, streaming MP4 300 s.

## 9. Decisions for the owner

1. Layout A, B or C?
2. Additive, versioned format change for rules and overrides (`direction`, `rule_overrides`, `priority`, `enabled`)?
   The UI brief says no format change; the rules brief needs one. Old projects open unchanged.
3. The moves listed in section 3?
4. Characters and sets: keep, or what should change?

## 10. Not verified

Only the main window was seen; other screens were audited from code. Nothing was built or run by the audit, research or
rules work. The art was rendered with macOS tools, not the app's renderer. Line references come from the agents' reading
and were not all rechecked.
