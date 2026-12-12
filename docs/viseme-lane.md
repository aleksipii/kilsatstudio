# Viseme lane

The timeline shows each prepared dialogue line's mouth shapes (the 13 visemes)
as bars on a lane under the time ruler, like the mouth track of a lip-sync
editor. Bars can be retimed, resized, given another shape, inserted, deleted
and split. Nothing here synthesizes, plays or downloads speech or models: the
lane appears after the scene audio has been prepared (imported WAVs or an
already configured local provider) and edits only mouth timing.

## Using it

| Action | Mouse | Keyboard (lane focused) |
| --- | --- | --- |
| Select a shape | Click it (also seeks to its start) | ←/→ previous/next shape, ↑/↓ other line |
| Move (keep length) | Drag the bar | Alt+←/→ one frame, Alt+Shift+←/→ ten frames |
| Resize | Drag either edge | Shift+←/→ end edge, Cmd+Shift+←/→ start edge, one frame |
| Change shape | Shape menu under the lane | V / Shift+V next/previous shape |
| Split | "Jaa" | S: at the playhead, or the frame nearest the middle |
| Insert | Double-click a rest gap; "Lisää toistopäähän" | Enter: at the playhead, in a rest gap |
| Delete (becomes rest) | "Poista" | Delete / Backspace |
| Cancel a drag | | Esc |
| Use the prepared timing again | "Palauta valmisteltu ajoitus" | |

Drags and key steps snap to video-frame starts (`floor(frame * 24000 / fps)`);
hold Shift while dragging for single-sample precision. A bar stops at its
neighbours and the line's audible end instead of overlapping them. Every
committed change is one project edit and one undo step; undo and redo of a
lane edit keep the prepared audio. Edits are disabled during playback and
while a background job is running.

## Data and clock

`motion_lipsync::viseme_edit` stores, per edited line, half-open bars
`[start, end)` in whole samples of the 24 kHz dialogue clock relative to the
line's first audible sample (after offset and trim), plus the line identity:
scene id, index among the scene's spoken lines, actor, SHA-256 of the text and
the audible length in samples, and `derived_from`, the provenance of the timing
the first edit started from. Gaps are rest. The project stores them as
`viseme_edits` (version 1); the field is absent while empty, so older projects
load unchanged and keep their bytes.

`motion_voice::viseme_edits::apply` replaces each matching clip's mouth track in
the prepared scene manifest, shifting bars by the clip's scene start sample, and
sets that clip's provenance to `manual`. The edited manifest is the one the
preview canvas, single-scene export (frames and `scene.json`), the X-sheet and
the sequence preview/export read, so preview and export evaluate the same mouth
at the same sample. Moving a line in time carries its edit along.

An edit whose line changed (other actor, text or audible length, or the scene's
lines no longer match the manifest) is **stale**: it is kept in the project, not
applied, and the lane labels the line "muokkaus vanhentunut" with the reason on
hover. Editing that line again or "Palauta valmisteltu ajoitus" replaces or
removes it.

## Provenance and limits

- Edited timing is `manual`. It is never labelled forced alignment, and it has
  not been measured against the audio: structural validity is not perceptual
  lip-sync quality.
- The lane needs prepared scene audio; without it, it explains that instead of
  showing estimates it has not computed.
- No audio is auditioned from the lane (no playback of a selection or scrub).
- Verified by unit tests and a headless desktop test on the model-free sound
  check. The lane has not been exercised by clicking in a real window.
