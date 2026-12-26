# Character concepts (phase 1, sketches only)

Three original adults for the sitcom target. These are design drawings, not rigs: nothing here was loaded into the app.

| Sheet | Name | Height | Silhouette | Personality |
| --- | --- | --- | --- | --- |
| [margo.png](margo.png) | Margo Vanta | 612 px | tall, narrow column; lopsided wedge bob; flared trousers | Runs the corner bar like a tax audit: dry, exact, unimpressed. |
| [otto.png](otto.png) | Otto Brask | 497 px | short inverted triangle; flat-top block of hair; square glasses; big hands | Retired mall guard for whom every living room is still an incident. |
| [juno.png](juno.png) | Juno Pelle | 582 px | bell-shaped coat; tall fountain ponytail; big boots | Keen beginner at everything, expert at nothing. |

Each sheet has front, three-quarter, side and back; the five screenplay emotions plus blink; and all 13 visemes.

## Why these three

- They read apart as black shapes: a vertical line, a wide block on short legs, a bell with a plume. Eye lines sit at clearly different heights (about 540, 420 and 455 px above the floor).
- Each has its own eye system, so close-ups differ too: heavy-lidded almonds (Margo), ink pills inside square lenses with no eye whites (Otto), flat-bottomed domes (Juno).
- The comedy pairs are built in: Margo holds still, Otto over-reacts with the brows, Juno over-reacts with everything.
- Originality: no round protruding dot-pupil eyes, overbite or family-sitcom pot-belly and chin shapes were used. This was judged by eye by the author; no formal comparison was made.

Regenerate with `python3 build_sheets.py`, then `qlmanage -t -s 2400 -o . *.svg`. The SVGs are written by that script from hand-authored coordinates (canvas pixels, origin between the feet).

## What the art is restricted to

Read from the code, so that the drawings can become `RigDefinition`s:

- A part is one flat polygon (3-64 points, optional `smooth` rounding) or ellipse, with an `over`, `behind` or `silhouette` outline (`crates/motion-rig/src/definition.rs:247-260`, `:310-350`). The sheets use the same quadratic rounding.
- Views are `three_quarter`, `side`, `back` per part (`definition.rs:164`).
- A viseme swaps one part, the mouth (`definition.rs:170-177`), so every mouth is a single polygon with one fill: white = teeth, pink = tongue, dark = open.
- Emotions are `neutral`, `happy`, `sad`, `surprised`, `angry` (`definition.rs:161`); each mouth uses at most 16 variants.
- A variant overrides the view drawing (`definition.rs:1486-1490`). Face parts therefore have no drawings of their own for three-quarter and side; they use the engine's automatic squash toward the facing side (`definition.rs:1499-1525`), which the sheets imitate.
- Outlines are 6 px on the body and 3-5 px on small face details.

The script checks point counts, self-intersection (control polygons) and the variant limit. That is not the app's validator.

## Motion library plan

Rigs use the standard joint names (`root`, `torso`, `head`, `upper_arm_*`, `forearm_*`, `hand_*`, `thigh_*`, `shin_*`, `foot_*`), so existing motion applies. Author in stick-rig units (soles about 145 below the hip) and scale the `root` joint to the sheet height.

| Motion | How | Status | Flavour |
| --- | --- | --- | --- |
| idle | rig `idle` breath/sway (0..2) | exists | Margo 0.8/0.3, Otto 1.6/0.5, Juno 1.0/1.6 |
| blink | `eyes.blink`, deterministic | exists | Margo slow and rare (interval 6 s, 0.2 s), Juno frequent (3 s) |
| walk | move with `walk` gait | exists | side or three-quarter view |
| turn | `face:` events, 0.2 s squash or `snap` | exists | Margo snaps |
| sit | `pose: sit` | exists | leg geometry assumes thigh 70 / shin 62 |
| point | gesture `point` (right arm) | exists | with the `point` hand shape |
| shrug | gesture `shrug` | exists | front or three-quarter only |
| laugh | gesture `laugh` | exists | Juno big, Margo barely |
| double take | `face` away and back plus head joint keys, stored as a `rig_clips` clip per character | **to author**, no built-in gesture | glance, look away, hold about 0.4 s, snap back with `surprised` |
| reaction hold | hold the pose and emotion under the `ReactionHold` shot preset (`crates/motion-script/src/shots.rs:52`) | camera preset exists; no character motion | idle reduced, one blink |

Secondary motion: Margo's long hair side and Juno's ponytail can hang from their own joints under `head` with `dangles`.

## What the current rig cannot do

- Draw order and joint positions are the same in every view. In side view the far arm must be hidden (as on the sheets), so two-arm gestures (`shrug`, `clap`, `arms_crossed`) should be played facing front or three-quarter. Shoulder pivots also stay at their front-view width, so side-view arm swing needs checking.
- No true profile face: both eyes and brows stay visible, squashed. Hiding the far eye would need a variant-per-view feature.
- No separate teeth or tongue inside an open mouth, unless mouths become texture variants (16 textured parts per rig).
- No gradients, clipping masks or open strokes; eyelids are alternate eye shapes, not a lid sliding over the eye.
- Mouth shapes and emotions cannot combine: while speaking, the viseme replaces the emotion's mouth (brows and eyes keep the emotion).
- Turns are a squash and swap, not a rotation.
- The SVG puppet importer reads a front drawing only (no views, expressions, idle or dangles, `docs/svg-puppet-import.md`), and these sheet SVGs are not named for it. Building the characters means writing rig definitions (or extending the script to emit them).

## Not verified

No rig YAML was written or validated, nothing was opened in the app, no motion was played, and no cargo command was run. PNGs are Quick Look renders, not the app's renderer. Sit, IK contacts and dangles on these proportions are untested; Juno's short shins are the likeliest to need adjustment when sitting.
