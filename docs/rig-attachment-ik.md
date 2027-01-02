# Rig attachment, joint limits, IK and hand props

Owner: `motion-rig` (A05, ORK-G1-05, KS-003a). Everything below is pure,
deterministic Rust in `crates/motion-rig`; it renders nothing and reads no clock.

## Attachment contract (`attachment.rs`)

Stick characters use one hierarchy:

| Joint | Parent | Role |
| --- | --- | --- |
| `root` | — | Pelvis; the hierarchy root (`PELVIS`) |
| `torso` | `root` | Chest; the shoulders are the arm chains' rest offsets on it (`TORSO`) |
| `upper_arm_*` → `forearm_*` → `hand_*` | `torso` | Arms (`arm_l`, `arm_r`) |
| `thigh_*` → `shin_*` → `foot_*` | `root` | Legs (`leg_l`, `leg_r`) |

`STICK_LIMBS` names the four two-bone chains. `PreparedRig::stick_limbs()`
resolves them and returns `AttachmentError` if a joint is missing, the pelvis is not
the root or a parent link is different.

A limb stays attached while its three moving joints (upper, lower, end) only rotate.
A translation or scale offset on one of them moves it off the end of its parent bone;
`PreparedRig::check_limb_offsets` rejects such offsets and
`PreparedRig::attachment_gap` measures the gap (0 when attached). The torso and head
are not limb joints, so the breathing and nodding `y` keys in the stick-studio clips
are allowed.

The built-in seven-joint humanoid (`motion-animation`) parents hands to the chest and
feet to the hip, and draws each limb as one line from that anchor, so it stays
attached at any length.

Tests: `crates/motion-rig/tests/g2_rig.rs` checks every shipped stick character and
every joint track in `examples/stick-studio/**/*.kilsat` (rig clips and per-scene
tracks, at every key time and the midpoints between them).
`crates/motion-animation/tests/limb_attachment.rs` checks the built-in humanoid's
hierarchy and that no emotion, walk or gesture combination stretches a limb past 2×
its rest length (the largest seen is about 1.76×: pointing while surprised and
walking).

## Joint limits (`definition.rs`)

`RigDefinition::joint_limits` maps a joint ID to `{min_rotation, max_rotation}`
(radians, local rotation = rest + offset). Validation requires finite, ordered
bounds within ±2π that contain the rest rotation. `PreparedRig` clamps the rotation
in every evaluation (`evaluate_parts`, `evaluate_acting`, `world_transforms`).
Non-finite input stays non-finite so pose validation still rejects it.

## Two-bone IK (`ik.rs`)

`solve_two_bone(root, upper, lower, target, bend)` uses the law of cosines.

- `BendDirection` picks the side of the root → target line for the elbow or knee
  (sign of `(target − root) × (middle − root)`; `Positive` bends clockwise in
  y-down screen space).
- A target past `upper + lower` gives a straight limb pointing at it. A target nearer
  than `|upper − lower|` gives a fully folded limb. A target on the root hangs the
  limb straight down. `reached` reports whether the end lands on the target.
- Non-finite or out-of-range points and lengths return `IkError`; every accepted
  input gives finite values, and the same input gives the same output.

`PreparedRig::solve_limb_ik(limb, target, bend, offsets)` measures the current bone
lengths from the posed rig, solves, and returns replacement rotation offsets for the
upper and lower joints (translation and scale of any input offset are kept). Joint
limits apply; `LimbIk::limited` says whether they changed the solution and
`LimbIk::end` is where the end joint actually lands. Rotations are wrapped to the
turn nearest the limit centre (or the rest rotation) so they never pile up whole
turns. The parent and upper joints must have uniform, unsheared scale.

The solver takes the IK target as a value. Its keyed timeline form is
`composition.ik_tracks`, below.

## IK tracks (`composition.ik_tracks`)

A scene can key where a rigged actor's hand or foot goes:

```yaml
composition:
  ik_tracks:
    SANNA:
      hand_r:
        flip_bend: true          # optional: elbow to the other side
        keys:
          - {at: 0.5, x: 42, y: -150}
          - {at: 1.25, x: 10, y: -210, easing: ease_in_out}
          - {at: 2.0, x: 10, y: -210, weight: 0}   # back to the animated arm
```

- Effectors are `hand_l`, `hand_r`, `foot_l` and `foot_r`, the ends of the
  `STICK_LIMBS` chains. A track is accepted only when the actor's rig has that chain
  with the right parent links. The built-in figure without a rig and rigs without
  the chain are `Error::Unsupported`, with the missing joints or the wrong parent
  named; an unknown actor or effector is a validation error.
- `x` and `y` are actor-local rig units: the space the rig's joints and parts are
  defined in, before the actor's position, rotation, scale and facing mirror. The
  target therefore moves and turns with the actor.
- Keys need strictly increasing times inside the scene, finite coordinates within
  ±100000, a `weight` in 0..1 (default 1) and a valid `easing` (default `linear`,
  shaping the interval to the next key). At most 1024 keys per track. Before the
  first key and after the last the nearest key holds. `timing.interpolation:
  stepped` holds every key, and `timing.on` exposure applies, as for other tracks.
- `motion-scene` solves each track after the procedural layers, gesture contacts
  and foot lock, and before screen taps, in the fixed order `hand_l`, `hand_r`,
  `foot_l`, `foot_r`. The solved rotations blend over the animated limb by the
  sampled weight. The elbow or knee keeps one side for the whole track: the rest
  pose's bend when the rest limb is visibly bent, otherwise knees toward local +x
  and elbows toward local −x; `flip_bend` swaps it. Out-of-reach targets give a
  straight limb pointing at the target, never NaN.
- Evaluation is a pure function of the script and the time, and preview and export
  run the same evaluator: `motion-export`'s `ik_parity_tests` compare the exported
  SVG with a direct evaluation and the desktop preview's pixels frame by frame.
- `motion_scene::limb_ends` (and `ValidatedScript::limb_ends`) report where each
  hand and foot ends up after every layer, in actor-local coordinates.
- Documents without `ik_tracks` parse and save unchanged; the key is omitted when
  empty. Edits go through `set_ik_key`, `move_ik_key`, `remove_ik_key`,
  `set_ik_key_shape`, `set_ik_flip_bend` and `remove_ik_track`, each one validated
  source transaction.

In the desktop app, **IK-veto: kädet ja jalat** on the stage puts handles on the
selected actor's hands and feet. Dragging one shows the pose live (in the egui
stage; the native compositor stage shows only the target marker during the drag)
and keys the target at the playhead, snapped to the frame, on release. The IK lanes
under the timeline ruler show every track's keys. Keys can be dragged in time,
selected and changed with the keyboard (arrows, Alt+arrows, Enter, Delete), and
given an easing, a weight and a bend side. Each change is one undo step. Characters
that cannot be posed get a Finnish explanation instead of handles.

## Grip contract and hand-prop catalog (`props.rs`)

The catalog (`examples/stick-studio/hand-props.json`, schema version 1) moved from
`apps/studio-desktop/src/hand_props.rs` into `motion_rig::props`:
`HandPropCatalog::decode` parses and validates it (≤128 KiB, 1–32 items, parts on a
local `grip` joint, bounded untextured vector shapes). The desktop module is now a
thin wrapper that maps `PropError` to Finnish editor messages.

- `item.grip` is the item-local point held in the hand.
- `GripPlacement {x, y, rotation_degrees, scale}` is the hand-local placement of that
  point (±100, ±180°, 0.25–3).
- `attach_hand_prop` copies the item's parts onto `hand_l`/`hand_r` with IDs
  `heldprop_{l,r}_<item>_<part>`, so `item.grip` lands at `(x, y)` in the hand
  joint's frame. It replaces an earlier catalog prop on that hand, refuses a hand that
  holds the character's own prop, and leaves the rig unchanged on error.
- `GripPlacement::grip_world(hand_world)` is the grip point in rig space.

Because the prop is ordinary rig parts on the hand joint, the normal evaluator moves
it with the hand. The actor's transform and the camera transform apply to the hand
and the prop the same way. `phone_stays_in_hand_through_ik_walk_and_camera_change`
checks this with `examples/g2-rig/two-sticks-phone.json`: every phone vertex stays
within 0.5 px of the hand-grip transform across six IK targets (at least one out of reach) plus the rest pose,
nine walk positions and a wide and a 2.5× close camera. The camera there is a plain
affine stand-in (centre, zoom, viewport). Real renderer output and reference images
are A08's (KS-003c).

## Prop states, hand-offs and set-downs (`prop_states.rs`, PRO P06)

- A catalog item may list `states`, for example `kahvikuppi`:
  `[{id: full}, {id: empty, hide: [coffee]}]`. The first state is the default and
  must hide nothing; other states hide item parts (`parts` or `grip_parts`) by id,
  never the screen glass. At most 8 states; ids `[a-z0-9_]{1,64}`. An item without
  `states` has the single state `default`. `HandPropItem::hidden_parts` returns an
  `UnknownPropState` error that lists the declared states.
- `PropTrack` says who carries one prop over scene time: the starting hand, then
  up to 64 non-overlapping transfers to the other hand or to a scene anchor. During
  a transfer (0–10 s; defaults 0.4 s for `hand_off`, 0.5 s for `set_down`) the
  prop's frame blends from the old carrier's current frame to the new one's with a
  smoothstep (`blend_frames`: straight-line origin, shorter-way rotation, linear
  scale). It starts exactly on the old carrier and ends exactly on the new one, so
  the prop never jumps. Hands do not reach for each other automatically; animate
  them with joint tracks or IK when they should meet.
- Tests sample the blend at 2400 Hz while both hands move and check the step size.
- K39: `PropCarrier::OtherHand` is another actor's hand. Such cues are blended in
  scene space after every pose is final, and the parts move into the pose of the
  actor `PropTrack::drawn_with` names (outline widths rescaled). From the first
  pass on, carrier frames keep the handedness the prop had then.

MotionScript reaches this through `composition.anchors` and `composition.props`
(see [motionscript.md](motionscript.md)); `motion-scene` hides the parts of the
current state and moves the prop's parts from the `holds:` hand to the carrier
after the pose and root transform are known (anchors are scene-space).

## Prop cards (`prop_card.rs`)

`prop_card_svg(item, figure, hand)` writes a deterministic SVG: one 360 × 440 px
cell per state under a 48 px title. Each cell shows the figure holding the item at
the figure's own scale, with a height ruler in rig units, and a close-up of the item
labelled with its zoom factor.

```sh
cargo run -p motion-rig --example prop_card -- kahvikuppi target/prop-cards/kahvikuppi.svg
```

The example uses the original Veikko stick figure. Tests check the card size,
that `empty` drops the coffee in both views, byte-identical output on repeat, and
that every catalog item renders. PNG output is not included.

## Not included

- IK posing covers two-bone hands and feet only: no spine, neck or multi-bone
  chains, no IK on the built-in figure without a rig, and no automatic foot
  contact from IK keys (foot lock stays the walk feature).
- No mesh deformation, SkelForm/PSD import or `rusty_skelform`.
- No rendering or graphical check; the style stays the existing stick figures.
