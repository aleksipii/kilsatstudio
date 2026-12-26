# Koeta Studio desktop: UI/UX audit (phase 1)

Scope: `apps/studio-desktop` (egui/eframe 0.31.1). No production code was changed, nothing was built or run.
Evidence is one screenshot, [screens/current-main.png](screens/current-main.png), and source reading.

Conventions: paths are relative to `apps/studio-desktop/src/` unless they start with another folder.
**[S]** = seen in the screenshot, **[C]** = inferred from code, not seen running.

Core workflow used for ranking: create or open a project, write the script, pick characters, voices and backgrounds,
preview, adjust timing, poses and mouths, export. A first-time user must manage it without documentation.

## 1. Feature and control inventory

This is the preservation checklist. Tick an item only when it exists and is reachable in the redesigned UI.

Columns: **Freq** = H (every session), M (most projects), L (occasional), R (rare or technical).
**Lv** = lowest of the three `ui_levels` that shows it (1 Käsikirjoitus, 2 Visuaalinen, 3 Syvä). Higher levels include lower ones.
Line numbers are where the control or its panel is defined.

Level gating is defined in `ui_levels.rs:80-93` and applied only in the Muokkaa inspector (`main.rs:7208-7300`) and for
the Lisäasetukset tab. Toolbar, project panel, stage controls, timeline, palette, Puhe and Vie video show at every level.

### 1.1 Window, toolbar, navigation

| ✓ | Feature / control | Where and how reached | Freq | Lv | Code |
|---|---|---|---|---|---|
| [ ] | Logo, app name | toolbar | - | 1 | `main.rs:5510` |
| [ ] | Avaa… / Avaa (Cmd+O) | toolbar | H | 1 | `main.rs:5522` |
| [ ] | Tallenna (Cmd+S) | toolbar | H | 1 | `main.rs:5526` |
| [ ] | Tallenna nimellä… (Cmd+Shift+S) | toolbar; in "Lisää" when narrow | M | 1 | `main.rs:5535` |
| [ ] | Tarkista (compile the script) | toolbar | H | 1 | `main.rs:5542` |
| [ ] | Kumoa (Cmd+Z) | toolbar | H | 1 | `main.rs:5555` |
| [ ] | Tee uudelleen (Cmd+Shift+Z) | toolbar | M | 1 | `main.rs:5565` |
| [ ] | Ääniesimerkki (synthetic sound check) | toolbar; in "Lisää" when narrow | R | 1 | `main.rs:5574` |
| [ ] | Lisää menu (narrow windows) with Ohjeet, Tervetuloikkuna, Tietoja | toolbar | M | 1 | `main.rs:5584-5617` |
| [ ] | Ohjeet | toolbar | M | 1 | `main.rs:5618` |
| [ ] | Tietoja | toolbar | R | 1 | `main.rs:5619` |
| [ ] | Asetukset (Cmd+,) | toolbar | L | 1 | `main.rs:5620` |
| [ ] | Taso 1 / 2 / 3 picker; "Taso ja tekoäly" menu when very narrow | toolbar | L | 1 | `ui_levels.rs:97`, `main.rs:9611` |
| [ ] | Ei tekoälyä (project-level strict mode) | toolbar checkbox | R | 1 | `main.rs:9629` |
| [ ] | "Offline · prosessori" chip | toolbar right | - | 1 | `main.rs:9858` |
| [ ] | Draggable splitters between the four regions | window | L | 1 | `main.rs:5728` (`docked_workspace_ui`) |
| [ ] | Compact layout tabs "Näytä:" Näyttämö / Projekti / Aikajana / Työkalut | shown when the window is small | M | 1 | `dock.rs:54-61`, `main.rs:5927` |
| [ ] | Menus close on Esc; focus scrolls into view | global | - | 1 | `main.rs:9839`, `main.rs:5905` |
| [ ] | Cmd+Q / Cmd+W with unsaved-changes question; macOS Quit item redirected | global | M | 1 | `main.rs:5814-5860`, `quit_menu.rs` |
| [ ] | Window size and position remembered | global | - | 1 | `main.rs:110-135` |
| [ ] | Open a file given as command-line argument; otherwise start with example | launch | - | 1 | `main.rs:148-154` |

### 1.2 Left panel: Projekti tab

| ✓ | Feature / control | Where and how reached | Freq | Lv | Code |
|---|---|---|---|---|---|
| [ ] | Tabs Projekti / MotionScript | top of left panel | H | 1 | `main.rs:6195-6198` |
| [ ] | + Uusi kohtaus (10 s) | left panel | H | 1 | `main.rs:3223` |
| [ ] | + Uusi jakso: name, template (Tyhjä, Yhden hahmon esittely, Kahden hahmon keskustelu), Luo jakso, Jatka nykyistä | left panel, inline confirmation | M | 1 | `main.rs:3224-3250`, `templates.rs:20-36` |
| [ ] | Tikku-ukkostudio (load six stick characters, backgrounds, props) | left panel | L | 1 | `main.rs:3225` |
| [ ] | Hahmonrakentaja (opens window) | left panel; also timeline and project empty states | M | 1 | `main.rs:3228` |
| [ ] | Tuo SVG nukeksi… | left panel | L | 1 | `main.rs:3231` |
| [ ] | Project title | left panel | - | 1 | `main.rs:6192` region |
| [ ] | KOHTAUKSET list: select scene, duration shown | left panel | H | 1 | `main.rs:6261` |
| [ ] | HAHMOT list: select character, asset path as tooltip | left panel | H | 1 | `main.rs:6280` |
| [ ] | Luo animaatio käsikirjoituksesta (Claude / ChatGPT): Kopioi ohje tekoälylle, paste, build with real speech, draft without speech, Kopioi virheet, Peruuta, issue list | collapsed section | M | 1 | `main.rs:3049-3115`, `story_import.rs` |
| [ ] | Luo animaatio vuorosanoista: dialogue box `HAHMO: vuorosana` | collapsed section | H | 1 | `main.rs:6123` |
| [ ] | ... Sekuntia per vuorosana | same | M | 1 | `main.rs:6138` |
| [ ] | ... Luo kohtaus vuorosanoista | same | H | 1 | `main.rs:6142` |
| [ ] | ... Automaattiohjaa luonnos (arvioitu puhe) | same | M | 1 | `main.rs:6150` |
| [ ] | ... Omat WAV-äänet repliikeille (per-line path fields) | nested collapsed | L | 1 | `main.rs:6153` |
| [ ] | ... Ohjaa oikean puheen mukaan | same | M | 1 | `main.rs:6160` |
| [ ] | ... Valmistele kohtauksen ääni (second copy) | same | H | 1 | `main.rs:6166` |
| [ ] | ... Projektikansio, Projektitiedosto path fields, Tallenna projekti | same | M | 1 | `main.rs:6175-6180` |
| [ ] | ... Avaa videon vienti | same | M | 1 | `main.rs:6181` |
| [ ] | Projektin lisätyökalut | collapsed section | L | 1 | `main.rs:6291` |
| [ ] | ... Projektin ja kohtauksen asetukset: size, fps, title, duration; Käytä / Palauta luonnos | nested | M | 1 | `main.rs:954-990`, `scene_settings.rs:32-82` |
| [ ] | ... ... Tausta, kamera, tasot, häivytykset ja siirtymät: background colour keys, camera keys and angle, actor layers, cut or crossfade, camera move presets | nested again | M | 1 | `scene_settings.rs:70`, `composition_editor.rs:30-220` |
| [ ] | ... Lisää, kopioi tai poista: stable ID and asset ref fields, add/copy/delete/reorder scene, add/copy/delete character, inline delete confirmation | nested | M | 1 | `main.rs:783-848` |
| [ ] | ... Resurssit: list, ID, path, Kuva/Ääni/Muu, Tuo paikallinen tiedosto, Vaihda resurssiviite, Poista viite | nested | L | 1 | `main.rs:6046-6066` |
| [ ] | Synthetic sound-check warning | bottom of panel | R | 1 | `main.rs:6300` region |

### 1.3 Left panel: MotionScript tab

| ✓ | Feature / control | Where and how reached | Freq | Lv | Code |
|---|---|---|---|---|---|
| [ ] | File path field (YAML or .kilsat) | tab | M | 1 | `main.rs:6192-6215` |
| [ ] | Muotoile (format YAML) | tab | L | 1 | `main.rs:6214` |
| [ ] | Siirry virheeseen: rivi, sarake | shown on syntax error | M | 1 | `main.rs:6220` |
| [ ] | Line count | tab | - | 1 | `main.rs:6225` region |
| [ ] | Code editor with syntax colouring and own text undo | tab | H | 1 | `main.rs:6230`, `script_editor.rs` |

### 1.4 Stage (centre)

| ✓ | Feature / control | Where and how reached | Freq | Lv | Code |
|---|---|---|---|---|---|
| [ ] | Heading with scene name, size, fps | stage header | - | 1 | `main.rs:4182-4195` |
| [ ] | Mode tabs Hahmot / Kuvitus (changes both canvas and Muokkaa inspector) | stage header | H | 1 | `main.rs:4199-4206` |
| [ ] | Haamuruudut (onion skin): on/off, by frame or by key, selected character only | collapsed "Haamuruudut ja IK-ohjaimet" | L | 1 | `onion_skin.rs:125-146` |
| [ ] | IK-veto toggle, limb buttons, Lisää IK-avain, move target, Käännä taivutus, Poista IK-raita | same section | M | 1 | `ik_drag.rs:598-693` |
| [ ] | Kuvituksen ohje text (art mode) | same header, renamed | R | 1 | `main.rs:4215-4245` |
| [ ] | Scene preview with mouth shapes from audio clock | stage | H | 1 | `main.rs:4252-4300`, `main.rs:9895` (`draw_scene`) |
| [ ] | Composited preview (artwork, screen video, etc.), "Yritä esikatselua uudelleen" | stage, automatic | H | 1 | `main.rs:3891-4180` |
| [ ] | Click to pick a character; drag character to add a keyframe; Esc cancels | stage canvas, Hahmot | H | 1 | `main.rs:3338-3431`, `direct_manipulation.rs` |
| [ ] | Drag hand or foot (IK) on canvas | stage canvas when IK on | M | 1 | `ik_drag.rs:403-480` |
| [ ] | Art canvas: draw, move, mask paint; set-dressing click/drag placement | stage canvas, Kuvitus | M | 1 | `main.rs:4300-4335` |
| [ ] | Error state: evaluation error text; empty state "Paina Tarkista…" | stage | - | 1 | `main.rs:4337-4343` |

### 1.5 Right panel: Muokkaa

| ✓ | Feature / control | Where and how reached | Freq | Lv | Code |
|---|---|---|---|---|---|
| [ ] | Tabs Muokkaa / Puhe / Vie video / Lisäasetukset; heading "Työkalut"; Tekstitys (caption) selector | inspector header | H | 1 (Lisäasetukset 3) | `main.rs:7164-7207`, `main.rs:5273` |
| [ ] | Selected character name | Muokkaa | - | 1 | `main.rs:7213` |
| [ ] | Käsiesine: item, hand, Säädä otetta (x, y, rotation, scale), Palauta oletusote, add, remove | Hahmot mode | M | 2 | `main.rs:3483-3598` |
| [ ] | Näyttö: kuva tai video puhelimessa: cue list, slot, + Uusi näyttömuutos, Sammutettu/Kuva/Video/Kuvasarja, image, fit, glow, end, loop, Tuo video, Peru tuonti, retry | Hahmot, collapsed | R | 2 | `main.rs:3616`, `screen_cues.rs:316-535` |
| [ ] | Camera framing shot buttons (wide, two-shot, close-up and others) | Hahmot | H | 2 | `main.rs:3779-3798`, `camera_framing.rs` |
| [ ] | Head pose: X, Y, tilt, Lisää pään avainruutu | Hahmot | M | 2 | `main.rs:3799-3890` |
| [ ] | Webkamera: single capture, continuous tracking, record up to 30 s, invert, copy to draft, stop | inside head controls | R | 2 | `webcam_pose.rs:526-568` |
| [ ] | Position/scale keyframes with curve editor (add, delete, easing, apply, revert, multi-select delete) | collapsed | M | 2 | `main.rs:6392-6440`, `keyframe_editor.rs:57-135`, `curve_editor.rs:274-524` |
| [ ] | Vaihtosarjat ja laukaisimet: sets, variants, parts, trigger keys, Tallenna laukaisimet (Cmd+Shift+R), Käytä, Hylkää | collapsed | L | 2 | `swap_triggers.rs:463-995`, `swap_triggers.rs:1133` |
| [ ] | + Tapahtuma menu (Liike, Ilme, Ele, Suunta, Repliikki), Kopioi, Poista tapahtuma, confirm | Hahmot | H | 1 | `main.rs:7670-7745` |
| [ ] | Event form: actor, gait, speed/ease, direction, pose, hand, item, gesture, expression, line text, own recording, Käytä, Peru luonnos, error | below the buttons | H | 1 | `main.rs:7750-7815`, `event_editor.rs:55-260` |
| [ ] | Animaatioperiaatteiden vihjeet | collapsed | L | 1 | `principle_hints.rs:36` |
| [ ] | Viseemitarkistus (mouth at playhead) | Hahmot | M | 2 | `main.rs:9646` |
| [ ] | X-sheet ja suukartta: follow playhead, CSV/Teksti, Vie | collapsed | L | 2 | `xsheet_panel.rs:198-261` |
| [ ] | Fysiikkaprofiilit ja jouset: profiles; dangle joint and profile, add, apply, revert | collapsed | R | 2 | `ui_levels.rs:325`, `dangle_editor.rs:61-280` |
| [ ] | Spring coefficients m, k, c | same | R | 3 | `ui_levels.rs:309` |
| [ ] | Sääntöluettelo (read-only) | collapsed | L | 3 | `main.rs:9665` |
| [ ] | Rig group: custom rig, texture and skin weights | "Rig-nivelet, säännöt ja klipit" | R | 3 | `custom_rig_editor.rs:210-380` |
| [ ] | ... bone keyframes | same | L | 3 | `main.rs:7042-7105`, `bone_editor.rs:119-204` |
| [ ] | ... **sound effects and music cues, mixer (mute, solo, pan, fades, ducking)** | same | M | 3 | `cue_rule_editor.rs:82-150`, `audio_mix_editor.rs:15-57` |
| [ ] | ... animation rules: add, delete, trigger, effect, apply, revert | same | M | 3 | `cue_rule_editor.rs:276-496` |
| [ ] | ... joint keyframes | same | R | 3 | `main.rs:6587-6680` |
| [ ] | ... rig clips: save, apply, retime, delete | same | L | 3 | `rig_clip_editor.rs:92-157` |
| [ ] | ... clip strengths, static and animated | same | L | 3 | `clip_editor.rs:52-277` |
| [ ] | ... clip library: save, apply, delete, copy between projects | same | L | 3 | `clip_library.rs:129-313` |
| [ ] | ... live clip references: order, blend mode, masks, weight keys | same | R | 3 | `live_clip_editor.rs:61-367` |
| [ ] | Model sheet ja hahmotyyli: style, check silhouette, save SVG + PNG | collapsed | R | 3 | `model_sheet_panel.rs:142-169` |
| [ ] | Tapahtumaloki count and Tyhjennä | bottom of Muokkaa | R | 1 | `main.rs:7278-7295` |

Kuvitus mode replaces the content above with:

| ✓ | Feature / control | Where and how reached | Freq | Lv | Code |
|---|---|---|---|---|---|
| [ ] | Lataa kuvat uudelleen levyltä | Kuvitus + Muokkaa | R | 1 | `main.rs:6326` |
| [ ] | Taustarakentaja: place, time of day, planes (Taivas, Kauko, Keski, Etu), palette, colours, props (add, front, remove), apply and remove background | collapsed | H | 1 | `background_panel.rs:66-209` |
| [ ] | Maailmapaikka: load places, pick, apply lights | collapsed | R | 1 | `world_panel.rs:192-220` |
| [ ] | Lavastus ja vuorokaudenaika: time, staging mode, prop, plane, place, scale, mirror, move plane, delete | collapsed | M | 1 | `set_dressing.rs:591-710` |
| [ ] | Kuvitus ja tasot: Valitse, Kynä, Suorakulmio, Ellipsi, Maskisivellin, Maskipyyhin, pressure | collapsed | M | 1 | `art_editor.rs:1001-1010` |
| [ ] | ... layer list, visibility, plane, angle, time range, follow actor/bone, reorder, delete, add image layer | same | M | 1 | `art_editor.rs:94`, `art_editor.rs:1014-1055` |
| [ ] | ... groups and hierarchy, blend modes, clipping and image masks, mask keyframes | same | R | 1 | `art_editor.rs:509-916`, `art_editor.rs:1071-1125` |

### 1.6 Right panel: Puhe

| ✓ | Feature / control | Where and how reached | Freq | Lv | Code |
|---|---|---|---|---|---|
| [ ] | Three-step instruction | top | - | 1 | `main.rs:7301-7303` |
| [ ] | Piper settings file path (JSON) | top | L | 1 | `main.rs:7305` region |
| [ ] | Luo Piper-profiili asennetuista tiedostoista | collapsed | R | 1 | `local_speech_ui.rs:178-182` |
| [ ] | Macin järjestelmä-äänet (private preview only) | collapsed | R | 1 | `local_speech_ui.rs:47-50` |
| [ ] | Puheohjauksen ääniraportti, Kopioi | after direction | R | 1 | `main.rs:7328` region |
| [ ] | Hahmon puheääni: on/off, engine (Kokoro, Piper, system), voice, language, speed, Käytä, Palauta | open section, for selected or first character | H | 1 | `main.rs:1080-1125`, `voice_editor.rs:19-136` |
| [ ] | Valmistele kohtauksen ääni; "Ääni valmis · n repliikkiä" | tab | H | 1 | `main.rs:7341` region |
| [ ] | Kokoron asennus / bundled speech info: folders, consent checkbox, install, connect, test voice, play/stop test, cancel, spinner | collapsed | R | 1 | `main.rs:5186-5262` |
| [ ] | Valitun repliikin ääni ja aaltomuoto: line picker, start time, prepare line, play, pause, resume, stop, scrub | collapsed | M | 1 | `main.rs:5333-5460` |

### 1.7 Right panel: Vie video

| ✓ | Feature / control | Where and how reached | Freq | Lv | Code |
|---|---|---|---|---|---|
| [ ] | Formats MP4, MP4 Full HD streaming, PNG, SVG | tab | H | 1 | `main.rs:7571-7578` |
| [ ] | FFmpeg path, Valitse FFmpeg…, install instruction | tab | L | 1 | `main.rs:5141-5154`, `main.rs:7580-7590` |
| [ ] | New output folder path, Valitse kansio… | tab | H | 1 | `main.rs:7600-7610` |
| [ ] | Vie kohtaus; Vie pelkkä liike (äänetön); blocked reason | pinned at bottom | H | 1 | `main.rs:7441-7497` |
| [ ] | Progress bar, encoding percent, frame count, omitted-sound warning | tab | - | 1 | `main.rs:7615-7655` |
| [ ] | Otokset ja tilat (shot board): filter, status per shot, remove stale | collapsed | L | 1 | `shot_board.rs:46-160` |
| [ ] | Koko projekti / kohtauskooste: prepare all, cancel, play/pause, Alkuun, formats (incl. GIF, WebM, storyboard HTML, animatic MP4), output folder, FFmpeg path, Vie koko projekti | collapsed below scene export | H | 1 | `sequence_panel.rs:407-590` |

### 1.8 Right panel: Lisäasetukset (level 3)

| ✓ | Feature / control | Where and how reached | Freq | Lv | Code |
|---|---|---|---|---|---|
| [ ] | Rhubarb mouth timing estimate: recognizer, trust/register package, estimate, re-estimate, load cached, cancel, copy ID, use reviewed timing | collapsed | L | 3 | `alignment_panel.rs:56-113` |
| [ ] | Manual mouth-timing editor in samples: split, delete, add rest, restore, validate | nested | L | 3 | `alignment_panel.rs:135-199` |
| [ ] | Metal device check | collapsed | R | 3 | `gpu_check_panel.rs:40-52` |
| [ ] | Performance measurements, copy report, clear | collapsed | R | 3 | `ui_metrics.rs:48-85` |
| [ ] | Speech runtime settings: Kokoro setup (second copy), Python, script, model, weights, voices, cache, revision, check, project folder, scene and line timing JSON | collapsed | R | 3 | `main.rs:5302-5330` |
| [ ] | Local install report | after check | R | 3 | `main.rs:7397` region |

### 1.9 Timeline (bottom)

| ✓ | Feature / control | Where and how reached | Freq | Lv | Code |
|---|---|---|---|---|---|
| [ ] | Toista liike (Space), Toista ääni, Tauko, Jatka, Alkuun | transport row | H | 1 | `main.rs:8345-8375` |
| [ ] | Frame and seconds readout; kind legend P S E I L | transport row | - | 1 | `main.rs:8380-8405` |
| [ ] | Playback error line | under transport | - | 1 | `main.rs:8410` region |
| [ ] | Zoom: Loitonna, Lähennä, Sovita, scroll slider; pinch, Cmd+scroll | second row | M | 1 | `main.rs:8194-8260` |
| [ ] | Multi-selection count, Poista valitut, confirm, Poista valinta | second row | M | 1 | `main.rs:8260-8292` |
| [ ] | PALIKAT palette: Liikkuminen, Eleet, Asennot, Suunta, Omat liikkeet; drag, click or keyboard; resizable | side panel inside timeline | H | 1 | `main.rs:8558-8628`, `motion_blocks.rs:25-95` |
| [ ] | Ruler: click or drag to seek | timeline | H | 1 | `main.rs:8680-8760` |
| [ ] | Character tracks and event bars: select, Cmd-click, drag to move, drag right edge to resize, Esc cancels | timeline | H | 1 | `main.rs:8808-9070`, `timeline_edit.rs` |
| [ ] | Pending (recording) bars for trigger takes | timeline | R | 2 | `main.rs:8501-8550` |
| [ ] | Mouth-shape lane: pick, shape selector, split, add at playhead, delete, restore prepared timing, double-click, keys | above tracks, after audio is prepared | M | 1 | `viseme_lane.rs:505-820` |
| [ ] | IK key lanes: select, move, easing, strength, flip, delete | under tracks | L | 1 | `ik_drag.rs:900-1323` |
| [ ] | Kohtauksen ääni ja yhdistetty aaltomuoto: waveform, Toista/Tauota/Jatka/Pysäytä ääni, position slider, timing status per line | collapsed at bottom | M | 1 | `main.rs:8631`, `main.rs:2383-2472` |
| [ ] | Empty states: no characters (Avaa Hahmonrakentaja), no events (Lisää Vilkutus-palikka), not checked | timeline | - | 1 | `main.rs:8295-8330` |

### 1.10 Windows, dialogs, confirmations

| ✓ | Feature | How reached | Freq | Code |
|---|---|---|---|---|
| [ ] | Welcome: Aloita esimerkistä, Tee uusi animaatio (guided), Avaa projekti, Älä näytä enää | first launch; Lisää/Ohjeet | L | `welcome.rs:74-145` |
| [ ] | Guided tour bar: steps, Ohita, Keskeytä, Sulje, Aloita alusta, progress, highlighted targets | welcome or help | L | `tour.rs:56-83`, `tour.rs:302-380` |
| [ ] | Help window: search, topic selector, offline Finnish guide (14 sections), welcome and guided buttons | Ohjeet | M | `studio_help.rs:100-170`, `../KAYTTOOHJE.md` |
| [ ] | About: version, commit, tool versions, Tallenna virheraportti | Tietoja | R | `about.rs:165-225` |
| [ ] | Settings: theme (Tumma, Vaalea, System), text size, UI zoom, high contrast, reduce motion, follow system accessibility, restore defaults | Asetukset, Cmd+, | L | `settings.rs:629-800` |
| [ ] | Hahmonrakentaja: body, height, head size, eyes, hair, top, legs, colours, glasses, hat, neckwear, beard, expression, blink, ID, add to project, load from character, change look | window | M | `character_builder_panel.rs:370-520` |
| [ ] | SVG import: file choice, progress, diagnostics, preview, Lisää hahmoksi | left panel button | L | `svg_import_panel.rs:240-430` |
| [ ] | Unsaved changes modal: Tallenna ja jatka, Hylkää, Peruuta; save error inline | open, new, close, examples | M | `unsaved_guard.rs:140-185` |
| [ ] | Recovery modal: Palauta, Poista kopio; periodic recovery copy | launch after unsaved exit | R | `recovery.rs:231-276` |
| [ ] | Native open, save, folder, FFmpeg and SVG pickers | various | M | `file_dialog.rs:25-100`, `svg_import_panel.rs` |
| [ ] | Inline confirmations cancelled by Esc: new episode, lifecycle delete, event delete, group delete | various | M | `confirmations.rs` |

### 1.11 Keyboard shortcuts

Single source for the help text: `shortcuts.rs:43-227`.

| ✓ | Keys | Action |
|---|---|---|
| [ ] | Cmd+O, Cmd+S, Cmd+Shift+S | open, save, save as |
| [ ] | Cmd+Z, Cmd+Shift+Z | undo, redo (not while another text field has focus, `main.rs:9156`) |
| [ ] | Cmd+, | settings |
| [ ] | Esc | close help and windows, cancel drag and confirmation |
| [ ] | Space | play/pause motion when no text field has focus |
| [ ] | Timeline: ←/→ (Shift ×10), Home/End, ↑/↓, Shift+↑/↓, Alt+←/→ (Shift ×10), Cmd+A, Delete/Backspace, Cmd+=/−, Cmd+0 |
| [ ] | Mouth lane: ←/→, Alt+←/→, V, Shift+V, S, Enter |
| [ ] | IK lanes: ←/→, Alt+←/→, Enter |
| [ ] | Cmd+Shift+R | arm trigger recording |
| [ ] | Cmd+Q, Cmd+W | quit, close top window (`main.rs:5814`; not in the shortcut list) |
| [ ] | Arrows in palette, Enter/Space | move between blocks, add block (`main.rs:5862`; not in the shortcut list) |
| [ ] | Cmd +/−/0 outside the timeline | egui interface zoom (`main.rs:9104` comment; not in the shortcut list) |

### 1.12 Empty, error and busy states

| ✓ | State | Code |
|---|---|---|
| [ ] | Status bar: severity dot, message (truncated, full text on hover), spinner, frame counter, Peru vienti / Peru valmistelu | `main.rs:5661-5727`, `status.rs` |
| [ ] | Finnish localisation of error messages | `fi_errors.rs`, `status.rs:45-55` |
| [ ] | Script not checked: separate texts in stage, timeline, rule list, IK panel | `main.rs:4341`, `main.rs:8412` region, `main.rs:9668` |
| [ ] | No scenes / no characters | `main.rs:6252-6278` |
| [ ] | Scene audio not prepared: mouth lane, viseme check, export note | `viseme_lane.rs:505` region, `main.rs:9649`, `main.rs:7477` |
| [ ] | FFmpeg missing | `main.rs:7585-7592` |
| [ ] | Busy: most editing controls disabled; export, preparation, story, Kokoro, asset, SVG, video import, diagnostics, sequence jobs | `add_enabled_ui` throughout |
| [ ] | Cancel buttons for export, preparation, story, Kokoro, alignment, sequence, video import | `main.rs:5704`, `main.rs:2856`, `main.rs:5250`, `alignment_panel.rs:90`, `sequence_panel.rs:422`, `screen_cues.rs:523` |

## 2. Usability problems, ranked by harm to the core workflow

Severity: **Blocker** stops a first-time user; **Major** costs significant time or causes wrong results; **Minor** friction.

### Blockers

1. **There is no visible path through the workflow.** The screen is organised by subsystem (Projekti, Työkalut, Puhe, Lisäasetukset) and by expertise level, not by the order of work. Script, cast, voice, background, preview and export live in the left panel, a centre mode switch, two right tabs and nested collapsibles. Nothing shows what is done or what is next outside the optional tour. [S] layout; [C] `main.rs:5728`, `main.rs:6192`.
2. **The simplest "write lines" entry is buried.** "Luo animaatio vuorosanoista" is a collapsed section at the bottom of the left panel, below creation buttons, scene list, character list and the AI-prompt section (`main.rs:6283-6290`). In the screenshot it is not visible at all; even the HAHMOT heading is cut off. [S][C]
3. **Writing the script means editing YAML in a narrow sidebar.** The only full editor is the MotionScript tab in the left panel (default width 250 pt, capped at 30 % of the window, `dock.rs:42`, `dock.rs:128-134`). It contradicts the goal of never seeing YAML. [C] `main.rs:6200-6248`.
4. **Any keystroke in the script blanks the app until "Tarkista".** A text change calls `invalidate_scene()`, which sets `script = None` and resets the playhead to 0 (`main.rs:6236-6241`, `main.rs:1992-2021`). Stage, timeline, scene list and character list then show "Paina Tarkista" or nothing. There is no live check and no last-good preview. [C]
5. **File system paths, JSON and Python are part of the normal flow.** Path fields for project folder, project file, output folder, FFmpeg, Piper JSON, per-line WAV, asset import; stable IDs and asset references to add a character (`main.rs:783-830`, `main.rs:6175`, `main.rs:7600`). The first control under "Puhe ja äänet" is "Piper-asetustiedosto (JSON, koko polku)". [S][C] Export does not start unless the folder is an absolute path (`main.rs:7826`).
6. **Cast, voice and background have no shared home and no library.** Characters: left-panel buttons, a builder window, an SVG import, or ID/asset-ref fields. Voices: Puhe tab, for whichever character is selected elsewhere. Backgrounds: switch the stage to "Kuvitus", then open Muokkaa, then expand "Taustarakentaja" (or "Lavastus", or "Maailmapaikka"), plus a second background setting under Projektin lisätyökalut. No thumbnails of existing characters or backgrounds. [C] `main.rs:6313-6390`, `scene_settings.rs:70`.

### Major

7. **The stage does not show the camera frame.** `draw_scene` allocates the full width, clamps the height, fills the whole rectangle with the scene background and then fits the 16:9 content inside it (`main.rs:9895-9925`). The user cannot see where the export frame ends. In the screenshot the stage is about 3.3:1 and the characters are tiny. [S][C]
8. **Contradictory audio feedback.** The status bar says "Valmis: 0,500 s. Äänitiedosto valmisteltu." while "Toista ääni" is disabled and the mouth lane says audio is not prepared. Line audio and scene audio are different things with similar words; the disabled button has no explanation (`main.rs:8355-8361`). [S][C]
9. **Too many playback controls.** "Toista liike", "Toista ääni", "Tauko", "Jatka", "Alkuun" in the transport; four more audio buttons plus a second position slider in the collapsed audio section; line playback in Puhe; a separate project player in Vie video. No single play button that plays picture and sound. [S][C] `main.rs:2395-2450`, `main.rs:5375-5432`, `sequence_panel.rs:438`.
10. **Essential tools are hidden behind levels.** At default level 1 there are no camera shot buttons, keyframes, props or mouth check. Sound effects, music and the mixer need level 3, inside "Rig-nivelet, säännöt ja klipit" (`main.rs:7250-7262`, `cue_rule_editor.rs:146`). Level names do not predict contents. [C]
11. **The inspector is one long unstructured scroll.** At level 2+ the event editor, the most used tool, comes after hand props, phone screen video, camera, head, keyframes and swap triggers (`main.rs:7221-7233`). At level 3 rules, physics, rigs and model sheet are added. Selecting an event does not bring its form into view. [C]
12. **Silent fallback to the first character.** With nothing selected, voice and keyframe editors act on the first character (`main.rs:1085-1091`, `main.rs:6399-6405`); palette clicks do the same (`main.rs:8610-8622`). Edits can land on the wrong character. [C]
13. **No unsaved indicator and no recent projects.** Window title never changes (no `ViewportCommand::Title` anywhere), Tallenna looks the same when dirty, no "recent" list and no explicit "Uusi projekti" in the toolbar. [C]
14. **Export is confusing.** The default export is one scene; the whole episode (the actual goal) is a collapsed section below it. Two format lists, two folder fields, two FFmpeg fields, two similarly named buttons ("Vie kohtaus" requires prepared audio; "Vie pelkkä liike" silently drops speech). [C] `main.rs:7441-7660`, `sequence_panel.rs:483-537`.
15. **Draft/apply model is inconsistent.** Some edits apply at once (canvas drag, timeline drag, blocks); others are drafts needing "Käytä…" and offering "Palauta luonnos". Applying one draft discards others ("Käytä tyhjentää keskeneräiset…"). [C] `main.rs:1108`.
16. **Timeline is hard to read.** Bars for instant events (Ilme, Suunta) are unlabeled slivers; a track scrolls without its name (top bar "P Synthetic tone B" has no visible character); the palette takes horizontal space and is cut off after one chip; a one-line legend uses letter codes. [S]
17. **Feedback goes to one truncated status line.** Errors and successes replace each other at the bottom; there is no history. Severity is partly guessed from Finnish keywords (`status.rs:61-90`). Field errors appear at the end of long panels. [S][C]
18. **No drag and drop of files.** Nothing reads `dropped_files`, although the backend delivers them (see 3). Scripts, SVGs, images and WAVs cannot be dropped on the window. [C]

### Minor

19. Internal and English strings reach the UI: "Synthetic sound check — not Kokoro speech", "sound_check" in the header area, voice IDs `af_heart`, "MotionScript", "Metal". [S][C]
20. Terminology drifts: kohtaus / jakso / projekti; Tauko vs Tauota ääni; "Tarkista" for both compile and checks; "Muokkaa" as a tab and as a per-row button; rules appear as "Sääntöluettelo", "Säännöt" and cue rules. [C]
21. Duplicate controls: "+ Uusi kohtaus" (two), "Valmistele kohtauksen ääni" (two), Kokoro setup (two), Tallenna (two). [C]
22. Mode switch "Hahmot / Kuvitus" looks like a view toggle but swaps the whole inspector. In the screenshot "Kuvitus" is active while the user sees characters, and the right panel is unrelated to it. [S]
23. Instruction paragraphs replace affordances (Puhe steps, palette text, stage help), costing space on a laptop. [S]
24. Disabled controls rarely explain themselves: 3 `on_disabled_hover_text` calls in `main.rs` against many `add_enabled` sites. "Tee uudelleen", "Loitonna", "Sovita" in the screenshot. [S][C]

### Keyboard and accessibility

25. **Timeline events, mouth cues and stage characters are not separate accessibility nodes.** Each lane or canvas is one named widget whose name is a long instruction string (`main.rs:9074`); VoiceOver cannot list events or characters. `accesskit_node_builder` is used only for names and roles (`a11y.rs`). [C]
26. **Tab chain is very long.** The palette is one stop and order is managed (`dock.rs:5-9`), but every toolbar button and inspector control is a stop, with no section-jump or command search. [C]
27. **Missing shortcuts for core actions:** no new project, new scene, check, prepare audio, export, switch area; Cmd+Q/W and palette keys are not in the help list. [C] `shortcuts.rs:43`.
28. **Focus looks like "pressed".** egui styles focused widgets with the active visuals (`egui/src/style.rs:1078`), so there is no separate focus ring unless the app draws one. [C]
29. Good baseline to keep: themes and contrast tests (`settings.rs:1085-1100`, `main.rs:14407`), 28 pt minimum targets (`a11y.rs:10`), named controls audit (`a11y.rs:150`), reduce motion, text scaling, compact layout, non-colour cues on the timeline, unsaved guard and periodic recovery.

## 3. egui 0.31.1: capabilities and limits for a redesign

Verified by reading crate sources in `~/.cargo/registry/src/index.crates.io-*/`. Versions come from `Cargo.lock`
(egui, eframe, epaint, egui_glow 0.31.1; accesskit 0.17.1; accesskit_winit 0.23.1). `apps/Cargo.toml:14` enables
`accesskit`, `default_fonts`, `glow`, `x11`, `wayland`; not `persistence`.

| Area | Can do | Limit / cost | Source |
|---|---|---|---|
| Layout and docking | Side/top/central panels, resizable, nested; manual rects as `dock.rs` already does; `Window`, `Area`, `Modal`, `Popup`; `Scene` pan/zoom container | No built-in docking or tabbed panel tree; drag-to-rearrange must be written or come from an extra crate (none in the lock file; `egui_dock`/`egui_tiles` versions and licenses not checked). No built-in table (`egui_extras` not a dependency) | `egui/src/containers/`, `containers/scene.rs` |
| Drag and drop | Typed payloads on `Response` (`dnd_set_drag_payload`, `dnd_hover_payload`, `dnd_release_payload`); `Ui::dnd_drag_source` moves a painted copy; `dnd_drop_zone` | Payload API draws no preview (the app paints its own ghost, `main.rs:9476`). OS file drops give a path only, no drop position in `DroppedFile` | `response.rs:423-456`, `ui.rs:2772-2830`, `data/input.rs:358`, `egui-winit/src/lib.rs:426-450` |
| Custom drawing | Rect, circle, ellipse, path, Bézier, text, textured mesh, paint callback; clipping, layers, shadows | Immediate mode: large canvases must cull and cache themselves. `RectShape` has one fill colour (gradients need a `Mesh`) | `epaint/src/shapes/shape.rs`, `shapes/rect_shape.rs` |
| Animation | `animate_bool*`, `animate_value_with_time` with easing; `request_repaint_after` | No layout transitions or timeline system; animate values by hand. Respect the existing reduce-motion setting | `context.rs:2824-2900`, `context.rs:1591` |
| Text and fonts | Custom fonts (`set_fonts`, `add_font`), wrapping, truncation, per-range layouter for syntax colour; IME output | Glyph-by-glyph layout with pair kerning only: no complex shaping or bidi (fine for Finnish and English). Bundled fonts lack some symbols (`a11y.rs` paints its own ×), so ship an icon font or paint icons, with license recorded | `epaint/src/text/text_layout.rs:166`, `text/font.rs:504`, `context.rs:1776-1810` |
| Focus and keyboard | Tab/arrow focus traversal, `request_focus`, `set_focus_lock_filter` (tab, arrows, Esc) | Tab order is widget creation order; no focus groups or roving tabindex (the palette implements it by hand, `main.rs:5862`). Focus visual equals active visual. `Modal` blocks input below, but first focus is the app's job | `memory/mod.rs:140-600`, `data/input.rs:1200`, `style.rs:1078`, `containers/modal.rs` |
| AccessKit | Standard widgets emit nodes; `accesskit_node_builder` sets role, label, state; `accesskit` has live regions and the macOS adapter announces them | Painted content has no nodes unless the app allocates a widget per item. Live-region announcements not tried in this app | `context.rs:3262`, `accesskit_macos/src/event.rs:34,192-232` |
| Theming | Separate dark and light `Style`/`Visuals`, system preference, spacing, text styles, zoom factor | Styling is by widget state, not by component variant: primary, secondary and danger buttons need own wrapper widgets. No CSS-like cascade | `context.rs:1850-1960`, `context.rs:2017`, `style.rs:1070` |
| Images and thumbnails | `load_texture`, `Button::image_and_text`, `selected` | Thumbnails must be rendered off the UI thread and uploaded as textures; the app owns caching and eviction | `context.rs:2069`, `widgets/button.rs:56,192` |
| macOS integration | Viewport commands, title, window state | No native menu bar API in eframe; the app already patches the Quit item through AppKit (`quit_menu.rs`). A real menu bar needs more AppKit code or a new crate | `context.rs:3587`, `quit_menu.rs` |

Conclusion: egui is adequate for a workflow-oriented redesign. The main costs are own component variants, focus
visuals, thumbnails, accessibility nodes for the timeline and canvas, and docking if free rearranging is wanted.
No blocker found that justifies leaving egui.

## 4. Screenshots needed from the owner

Capture the window with Cmd+Shift+4, then Space, then click. These labels come from the code; not verified on screen.

1. Tervetulo: **Lisää → Tervetuloikkuna** (if "Lisää" is not shown: **Ohjeet → Tervetuloikkuna**).
2. Script editor with an error: left tab **MotionScript**, add a stray `[` to any line, then **Tarkista**.
3. Same editor right after typing and before pressing Tarkista (shows the blanked stage and timeline).
4. Dialogue entry: left tab **Projekti**, scroll down, click **Luo animaatio vuorosanoista**.
5. Level 2 inspector: **2 · Visuaalinen**, stage **Hahmot**, right **Muokkaa**, click a character (top, and scrolled to the bottom).
6. Level 3 inspector: **3 · Syvä → Muokkaa → Rig-nivelet, säännöt ja klipit**.
7. Backgrounds: stage **Kuvitus**, right **Muokkaa**, expand **Taustarakentaja**.
8. Export: right **Vie video** (top), then expand **Koko projekti / kohtauskooste**.
9. Character builder: left **Projekti → Hahmonrakentaja**.
10. Unsaved dialog: change anything, then press Cmd+W (choose **Peruuta**).
11. Small window: resize to roughly 1000 × 650 so the "Näytä:" tabs appear.

Optional: **Asetukset** with **Vaalea** theme and **Korkea kontrasti**; a running export (progress and cancel).

## Not verified

- Nothing was built, run or clicked. All [C] items are from reading code and may look different on screen.
- VoiceOver, keyboard traversal, contrast on real hardware and Retina scaling were not exercised.
- Frequency ratings are judgement, not usage data.
- Line numbers marked "region" and some ranges are approximate to within the surrounding block.
- Panel internals were inventoried from their control calls; text-only hints and every hover text are not listed.
