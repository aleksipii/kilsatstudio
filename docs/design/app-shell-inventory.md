# App shell (roadmap PR 3): where each inventory item lives

Checklist for [ui-audit.md, section 1](ui-audit.md#1-feature-and-control-inventory). "Reachable" below comes from the
code; the headless tests hover and click the controls of each screen, and the screenshots show the stages. Nobody has
worked through this list by hand in a running window.

Stages: **1** Käsikirjoitus, **2** Hahmot ja paikat, **3** Esikatselu, **4** Vienti. **Expert** means the
"Asiantuntijatyökalut" switch in the stage row. **Project settings** is the "Projektin asetukset" window.

## Window, toolbar, navigation

| ✓ | Item | Now |
|---|---|---|
| x | Logo, Avaa, Tallenna, Tallenna nimellä, Tarkista, Kumoa, Tee uudelleen, Ääniesimerkki, Lisää, Ohjeet, Tietoja, Asetukset | toolbar, unchanged (second toolbar row, under the stages) |
| x | Level 1/2/3 picker, "Taso ja tekoäly" menu | replaced by the four stages and Expert |
| x | Ei tekoälyä | Project settings |
| x | Offline chip | toolbar right |
| x | Draggable splitters | between the regions the stage shows |
| x | Compact layout tabs | per stage; only the regions that stage has |
| x | Esc closes menus, focus scrolls into view | unchanged |
| x | Cmd+Q / Cmd+W, window geometry, command-line file, example at start | unchanged |

## Left panel

The scene and character list is at the left of every stage; in stage 3 it is the collapsible **Kirjasto**.

| ✓ | Item | Now |
|---|---|---|
| x | + Uusi kohtaus, + Uusi jakso, Tikku-ukkostudio, Hahmonrakentaja, Tuo SVG nukeksi | left panel, every stage |
| x | Project title, KOHTAUKSET, HAHMOT, sound-check warning | left panel, every stage |
| x | Luo animaatio käsikirjoituksesta (AI prompt, build, errors) | stage 1 |
| x | Luo animaatio vuorosanoista and everything inside it | stage 1, open by default; "Avaa videon vienti" goes to stage 4 |
| x | Projektin ja kohtauksen asetukset, background/camera/transitions | Project settings |
| x | Lisää, kopioi tai poista; Resurssit | Project settings |
| x | MotionScript tab: path field, Muotoile, jump to error, line count, editor | stage 1, Expert, "MotionScript". When the script does not compile, stage 1 also offers a button that opens it |

## Stage (centre)

| ✓ | Item | Now |
|---|---|---|
| x | Scene heading | stages 2-4 |
| x | Hahmot / Kuvitus mode tabs | stage 2, right panel: "Hahmo ja ääni" / "Tausta ja lavastus". Stages 3 and 4 always show the character canvas |
| x | Haamuruudut, IK controls, drawing help | button in the stage heading row |
| x | Preview, composited preview, retry, error and empty states | stages 2-4 |
| x | Pick and drag characters, drag hands and feet | stages 2 and 3 (stage 4 only shows the picture) |
| x | Art canvas and set placement | stage 2, "Tausta ja lavastus", with its own "Toistokohta" slider |

## Muokkaa

Stage 3, right panel (collapsible **Ominaisuudet**), tab Muokkaa. The event editor and principle hints are now first.

| ✓ | Item | Now |
|---|---|---|
| x | Tabs, caption selector | stage 3 tabs; caption selector in stages 3 and 4 |
| x | Selected character, hand prop, phone screen, camera framing, head pose, webcam, keyframes and curves | Muokkaa (no level needed) |
| x | Swap sets and triggers, event menu and form, principle hints, viseme check, X-sheet | Muokkaa |
| x | Spring profiles and dangle joints | Muokkaa |
| x | Spring coefficients m, k, c | Muokkaa, Expert |
| x | Sound effects, music and mixer ("Äänivihjeet") | Muokkaa, no longer inside the rig group |
| x | Rule list; custom rig, weights, bones, animation rules, joints, clips, clip library, live clips; model sheet | Muokkaa, Expert |
| x | Event log count and clear | bottom of Muokkaa |
| x | Kuvitus: reload images, Taustarakentaja, Maailmapaikka, Lavastus, layers, groups and masks | stage 2, "Tausta ja lavastus" |

## Puhe

| ✓ | Item | Now |
|---|---|---|
| x | Instruction, audio report, prepare scene audio, line audio and waveform | stage 3, tab Puhe |
| x | Character voice | stage 2 "Hahmo ja ääni" and stage 3 Puhe |
| x | macOS system voices | stage 3, Puhe |
| x | Piper settings path, Piper profile creation | stage 3, Puhe, Expert |
| x | Kokoro setup / bundled speech info | stage 3, Puhe. Without bundled engines it needs Expert (a button there turns it on) |

## Vie video and Lisäasetukset

| ✓ | Item | Now |
|---|---|---|
| x | Formats, FFmpeg, output folder, export buttons, progress | stage 4; buttons stay pinned |
| x | Shot board, project / sequence export | stage 4 |
| x | Rhubarb estimate, manual mouth timing, Metal check, performance, speech runtime, local report | stage 3, tab Lisäasetukset, Expert |

## Timeline, windows, shortcuts, states

| ✓ | Item | Now |
|---|---|---|
| x | Transport, readout, zoom, selection, palette, ruler, tracks, mouth and IK lanes, scene audio, empty states | stage 3 timeline, unchanged |
| x | Welcome, tour, help, about, settings, builder, SVG import, unsaved, recovery, pickers, inline confirmations | unchanged; tour and guide text follow the stages |
| x | All shortcuts in the audit table | unchanged. Space plays in stages 2 and 3 only |
| x | New: Cmd+1 … Cmd+4 | switch stage; listed in the help |
| x | Status bar, localisation, busy and cancel controls | unchanged |

Not done from proposal section 5: Cmd+K command search, Cmd+Return "Tee jakso" (PR 5) and Cmd+E export.

The delete button of the event editor now reads "Poista" (accessible name "Poista tapahtuma"), so it fits the Muokkaa
panel at the default width.

## Paths (roadmap PR 2)

With the expert tools off the app picks the folders: Tallenna on a new project creates
`Documents/Koeta Studio/<title>/`, exports go to new folders under the project's `Viennit`, and files to import are
chosen in a file panel. The path fields listed above (project folder and file, FFmpeg, output folder, WAV, video and
resource paths, X-sheet, world library) are shown with the expert tools on. Nothing is overwritten.

Screenshots: before [theme-after-dark.png](screens/theme-after-dark.png); after `screens/shell-after-*.png`.
