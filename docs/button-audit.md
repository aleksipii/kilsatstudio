# Button audit (studio-desktop)

Scope: every button, toggle, checkbox, radio, selectable label, menu and collapsing header found in
`apps/studio-desktop/src` outside test modules (camera/recording controls excluded as instructed).
This audit is **headless/code-reviewed**: no real window was driven. "headless click test" means the
control was found through AccessKit in `every_visible_button_can_be_clicked_without_panic_or_silent_edit`
(main.rs) and clicked once with synthetic pointer events in a fresh studio for each UI level, inspector tab
and editor tab; the test asserts no panic and that any screenplay change is undoable or still marked unsaved.
Controls only visible after a selection, a running job or an earlier step are "code-reviewed only".
Line numbers refer to the commit that added this file. Handler = first statement of the click block.

Totals: 415 controls; 56 headless click test, 3 unit test, 343 code-reviewed only, 13 excluded.

| Label | File:line | Handler | Test | Result |
| --- | --- | --- | --- | --- |
| Paikallinen suun ajoitusarvio (Rhubarb) | alignment_panel.rs:56 | `shows/hides section` (collapsing) | headless click test | OK |
| PocketSphinx (englanti) | alignment_panel.rs:61 | `sets `self.recognizer` = `Recognizer::PocketSphinx`` (toggle) | code-reviewed only | OK |
| Phonetic (äännepohjainen) | alignment_panel.rs:62 | `sets `self.recognizer` = `Recognizer::Phonetic`` (toggle) | code-reviewed only | OK |
| Luota, rekisteröi ja arvioi paketti | alignment_panel.rs:74 | `self.pending_action = Some(Action::EnrollAndEstimate { expected_version: self.package_version.clone() }); run …` (button) | code-reviewed only | OK |
| Tee uusi arvio | alignment_panel.rs:80 | `self.pending_action = Some(Action::EstimateFresh); run = true;` (button) | code-reviewed only | OK |
| Arvioi valmis repliikki | alignment_panel.rs:83 | `self.pending_action = Some(Action::Estimate); run = true;` (button) | code-reviewed only | OK |
| Lataa tallennettu ajoitus | alignment_panel.rs:86 | `self.pending_action = Some(Action::Load { key: self.cache_key.trim().to_owned() }); run = true;` (button) | code-reviewed only | OK |
| Peru kohdistus | alignment_panel.rs:90 | `self.cancel();` (button) | code-reviewed only | OK |
| Kopioi tunnus | alignment_panel.rs:106 | `ui.ctx().copy_text(key.clone());` (button) | code-reviewed only | OK |
| Käytä tarkistettua ajoitusta | alignment_panel.rs:113 | `self.ready=self.candidate.take(); self.timing_draft=None;` (button) | code-reviewed only | OK |
| Muokkaa suun ajoitusta ääninäytteinä | alignment_panel.rs:135 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| `shape.to_string()` | alignment_panel.rs:158 | `sets `cue.shape` = `shape`` (toggle) | code-reviewed only | OK |
| Jaa | alignment_panel.rs:161 | `split = Some(index);` (button) | code-reviewed only | OK |
| Poista | alignment_panel.rs:162 | `remove = Some(index);` (button) | code-reviewed only | OK |
| Lisää lepojakso | alignment_panel.rs:186 | `draft.cues.push(motion_lipsync::rhubarb::MouthCue { start_sample: start, end_sample: draft.original.frame_coun…` (button) | code-reviewed only | OK |
| Palauta arvio | alignment_panel.rs:193 | `draft.cues.clone_from(&draft.original.cues);` (button) | code-reviewed only | OK |
| Tarkista käsin tehdyt muutokset | alignment_panel.rs:199 | `action = Some(Action::Manual { original: Box::new(draft.original.clone()), cues: draft.cues.clone(), }); submi…` (button) | code-reviewed only | OK |
| Käytä maskin liikettä | art_editor.rs:281 | `match parse_motion_keys(&draft, duration) { Ok(next) => { *motion = next; ui.data_mut(/data/ data.remove::<Str…` (button) | code-reviewed only | OK |
| `blend_label(mode)` | art_editor.rs:401 | `sets `layer.blend` = `mode`` (toggle) | code-reviewed only | OK |
| `label` | art_editor.rs:448 | `sets `kind` = `value`` (toggle) | code-reviewed only | OK |
| Näytä aluksi koko sisältö (pois päältä: piilota kaikki) | art_editor.rs:550 | `toggles `base_visible`` (checkbox) | code-reviewed only | OK |
| `*id` | art_editor.rs:568 | `sets `asset_id` = `id.to_string()`` (toggle) | code-reviewed only | OK |
| `mask_channel_label(value)` | art_editor.rs:578 | `sets `channel` = `value`` (toggle) | code-reviewed only | OK |
| Käytä kuvamaskin avainruutuja | art_editor.rs:606 | `match parse_image_mask_keys(&draft, duration) { Ok(next) => { *keys = next; ui.data_mut(/data/ data.remove::<S…` (button) | code-reviewed only | OK |
| Käytä monikulmion kärkipisteitä | art_editor.rs:645 | `match parse_mask_points(&draft) { Ok(next) => { *points = next; } Err(error) => { ui.colored_label(egui::Color…` (button) | code-reviewed only | OK |
| Käytä maskin avainruutuja | art_editor.rs:688 | `match parse_mask_keys(&draft, duration) { Ok(next) => { *keys = next; ui.data_mut(/data/ data.remove::<String>…` (button) | code-reviewed only | OK |
| Kuvitus ja tasot | art_editor.rs:773 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| `name` | art_editor.rs:774 | `sets `self.tool` = `tool`` (toggle) | code-reviewed only | OK |
| Ohjaa maskin sädettä laitteen painetiedolla | art_editor.rs:779 | `toggles `self.mask_pressure`` (checkbox) | code-reviewed only | OK |
| `self.selected.as_deref()==Some(&layer.id)` | art_editor.rs:786 | `self.selected=Some(layer.id.clone());` (selectable) | code-reviewed only | OK |
|  | art_editor.rs:786 | `toggles `layer.visible`` (checkbox) | code-reviewed only | OK |
| Tausta | art_editor.rs:790 | `sets `layer.plane` = `Plane::Background`` (toggle) | code-reviewed only | OK |
| Etuala | art_editor.rs:790 | `sets `layer.plane` = `Plane::Foreground`` (toggle) | code-reviewed only | OK |
| Kaikki kulmat | art_editor.rs:794 | `sets `layer.angle` = `None`` (toggle) | code-reviewed only | OK |
| `crate::composition_editor::angle_label(name)` | art_editor.rs:796 | `sets `layer.angle` = `Some(name.to_string())`` (toggle) | code-reviewed only | OK |
| Näkyvissä aikavälillä | art_editor.rs:800 | `toggles `timed`` (checkbox) | code-reviewed only | OK |
| Kiinteä sijainti | art_editor.rs:805 | `sets `layer.attachment` = `None`` (toggle) | code-reviewed only | OK |
| `actor` | art_editor.rs:805 | `sets `layer.attachment` = `Some(actor.clone())`` (toggle) | code-reviewed only | OK |
| Vie taakse | art_editor.rs:808 | `next.layers.swap(index,index-1);` (button) | code-reviewed only | OK |
| Tuo eteen | art_editor.rs:809 | `next.layers.swap(index,index+1);` (button) | code-reviewed only | OK |
| Poista taso | art_editor.rs:810 | `let id=next.layers[index].id.clone(); if let Err(error)=next.apply(motion_art::Command::Remove{id}) {self.erro…` (button) | code-reviewed only | OK |
| `label` | art_editor.rs:820 | `let id=self.id(&next);self.selected=Some(id.clone());next.layers.push(Layer{id,name:asset.id.clone(),scene_id:…` (button) | code-reviewed only | OK |
| Ryhmät ja hierarkia | art_editor.rs:836 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Luo etualan ryhmä | art_editor.rs:837 | `let id = (1..).map(/n/ format!("group-{n}")).find(/id/ !document.layers.iter().any(/l/ &l.id == id) && !docume…` (button) | code-reviewed only | OK |
| `self.selected.as_deref() == Some(&group.id)` | art_editor.rs:852 | `self.selected = Some(group.id.clone()); self.group_draft = Some(group.clone());` (selectable) | code-reviewed only | OK |
| `self.selected.as_deref() == Some(&layer.id)` | art_editor.rs:859 | `self.selected = Some(layer.id.clone()); self.group_draft = None;` (selectable) | code-reviewed only | OK |
| `self.selected.as_deref() == Some(&group.id)` | art_editor.rs:867 | `self.selected = Some(group.id.clone()); self.group_draft = Some(group.clone());` (selectable) | code-reviewed only | OK |
| Näytä ryhmä sisältöineen | art_editor.rs:872 | `toggles `draft.visible`` (checkbox) | code-reviewed only | OK |
| Tausta | art_editor.rs:875 | `sets `draft.plane` = `Plane::Background`` (toggle) | code-reviewed only | OK |
| Etuala | art_editor.rs:876 | `sets `draft.plane` = `Plane::Foreground`` (toggle) | code-reviewed only | OK |
| `blend_label(mode)` | art_editor.rs:879 | `sets `draft.blend` = `mode`` (toggle) | code-reviewed only | OK |
| Käytä ryhmän asetuksia | art_editor.rs:881 | `command = Some(Command::ReplaceGroup(draft.clone()));` (button) | code-reviewed only | OK |
| Pura ryhmä, säilytä sisältö | art_editor.rs:883 | `command = Some(Command::Ungroup { id: draft.id.clone() });` (button) | code-reviewed only | OK |
| Käytä hierarkiasiirtoa | art_editor.rs:890 | `command = Some(Command::Move { unit, parent: (!self.move_parent.is_empty()).then(// self.move_parent.clone()),…` (button) | code-reviewed only | OK |
| Tehosteet | audio_mix_editor.rs:15 | `sets `cue.track` = `AudioTrack::Effects`` (toggle) | code-reviewed only | OK |
| Musiikki | audio_mix_editor.rs:16 | `sets `cue.track` = `AudioTrack::Music`` (toggle) | code-reviewed only | OK |
| Mikseri | audio_mix_editor.rs:31 | `shows/hides section` (collapsing) | code-reviewed only | OK |
|  | audio_mix_editor.rs:48 | `toggles `track.mute`` (checkbox) | code-reviewed only | OK |
|  | audio_mix_editor.rs:50 | `toggles `track.solo`` (checkbox) | code-reviewed only | OK |
| `&mut rgb` | background_panel.rs:49 | `edits colour in draft` (color) | code-reviewed only | OK |
| Taustarakentaja | background_panel.rs:65 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| `label` | background_panel.rs:78 | `result = Some(built(art, scene_id, size, &self.spec));` (button) | code-reviewed only | OK |
| Poista tausta | background_panel.rs:81 | `result = Some(background::remove(art, scene_id).map_err(/e/ e.to_string()));` (button) | code-reviewed only | OK |
| `place.label()` | background_panel.rs:108 | `sets `spec.place` = `place`` (toggle) | code-reviewed only | OK |
| `time.label()` | background_panel.rs:115 | `sets `spec.time` = `time`` (toggle) | code-reviewed only | OK |
| Taivas | background_panel.rs:120 | `toggles `spec.planes.sky`` (checkbox) | code-reviewed only | OK |
| Kauko | background_panel.rs:121 | `toggles `spec.planes.far`` (checkbox) | code-reviewed only | OK |
| Keski | background_panel.rs:122 | `toggles `spec.planes.mid`` (checkbox) | code-reviewed only | OK |
| Etu | background_panel.rs:123 | `toggles `spec.planes.front`` (checkbox) | code-reviewed only | OK |
| `name` | background_panel.rs:127 | `sets `spec.palette` = `palette`` (toggle) | code-reviewed only | OK |
| Värit | background_panel.rs:130 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| `prop.name` | background_panel.rs:146 | `sets `self.prop` = `index`` (toggle) | code-reviewed only | OK |
| Lisää esine | background_panel.rs:151 | `if let Some(prop) = props.get(self.prop) { spec.items.push(Item { prop: prop.id.to_owned(), x: 0.2, height: 0.…` (button) | code-reviewed only | OK |
| Edessä | background_panel.rs:182 | `toggles `item.front`` (checkbox) | code-reviewed only | OK |
| Poista | background_panel.rs:183 | `removed = Some(index);` (button) | code-reviewed only | OK |
| Käyräeditori | bone_editor.rs:125 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Avainruutu {} · {:.3} s | bone_editor.rs:134 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| `easing_label(easing)` | bone_editor.rs:160 | `sets `key.easing` = `easing`` (toggle) | code-reviewed only | OK |
| Poista avainruutu | bone_editor.rs:170 | `remove = Some(index);` (button) | code-reviewed only | OK |
| Lisää avainruutu | bone_editor.rs:185 | `self.add_key();` (button) | code-reviewed only | OK |
| Käytä {noun} avainruudut | bone_editor.rs:199 | `self.reset();` (button) | code-reviewed only | OK |
| Palauta avainruutuluonnos | bone_editor.rs:200 | `self.reset();` (button) | code-reviewed only | OK |
| `label(option)` | character_builder_panel.rs:176 | `sets `value` = `option`` (toggle) | code-reviewed only | OK |
| `value` | character_builder_panel.rs:184 | `edits colour in draft` (color) | code-reviewed only | OK |
| Silmät kiinni (räpäytys) | character_builder_panel.rs:254 | `toggles `self.look.blink`` (checkbox) | code-reviewed only | OK |
| Lisää projektiin | character_builder_panel.rs:278 | `add = Some((self.id.trim().to_string(), self.look.recipe));` (button) | code-reviewed only | OK |
| Käytä liikevoimakkuudet | clip_editor.rs:90 | `self.reset();` (button) | code-reviewed only | OK |
| Palauta luonnos | clip_editor.rs:92 | `self.reset();` (button) | code-reviewed only | OK |
| Palauta täysi voimakkuus | clip_editor.rs:95 | `self.weights = ClipWeights::default();` (button) | code-reviewed only | OK |
| Voimakkuuden avainruutu {} | clip_editor.rs:180 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| `easing_label(easing)` | clip_editor.rs:228 | `sets `key.easing` = `easing`` (toggle) | code-reviewed only | OK |
| Poista voimakkuuden avainruutu | clip_editor.rs:235 | `remove = Some(index);` (button) | code-reviewed only | OK |
| Lisää voimakkuuden avainruutu | clip_editor.rs:248 | `self.keys.push(ClipWeightKeyframe { time, weights: self .keys .last() .map_or_else(ClipWeights::default, /key/…` (button) | code-reviewed only | OK |
| Käytä animoidut voimakkuudet | clip_editor.rs:272 | `self.reset();` (button) | code-reviewed only | OK |
| Palauta voimakkuusradan luonnos | clip_editor.rs:274 | `self.reset();` (button) | code-reviewed only | OK |
| Tyhjennä voimakkuusradan luonnos | clip_editor.rs:277 | `self.keys.clear();` (button) | code-reviewed only | OK |
| Korvaa tämä kirjaston liikekatkelma | clip_library.rs:129 | `toggles `self.replace_capture`` (checkbox) | code-reviewed only | OK |
| Tallenna luuradat | clip_library.rs:142 | `action = Some(Action::Capture { name: self.name.clone(), replace: exists && self.replace_capture, }); self.rep…` (button) | code-reviewed only | OK |
| `name` | clip_library.rs:164 | `sets `self.selected` = `name.clone()`` (toggle) | code-reviewed only | OK |
| Korvaa hahmon {actor} kaikki luuradat | clip_library.rs:238 | `toggles `self.replace_target`` (checkbox) | code-reviewed only | OK |
| Käytä valittu liikekatkelma | clip_library.rs:245 | `action = Some(if self.retime { Action::ApplyRetimed { name: self.selected.clone(), at: self.at, duration: self…` (button) | code-reviewed only | OK |
| Vahvista valitun liikekatkelman poistaminen projektista | clip_library.rs:268 | `toggles `self.confirm_delete`` (checkbox) | code-reviewed only | OK |
| Poista kirjaston liikekatkelma | clip_library.rs:276 | `action = Some(Action::Remove { name: self.selected.clone(), }); self.confirm_delete = false;` (button) | code-reviewed only | OK |
| Siirrä liikekatkelmia projektien välillä | clip_library.rs:291 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Kopioi valittu liikekatkelma | clip_library.rs:294 | `match export_library(script, Some(&self.selected)) { Ok(text) => { ui.ctx().copy_text(text); self.exchange_sta…` (button) | code-reviewed only | OK |
| Kopioi kaikki liikekatkelmat | clip_library.rs:300 | `match export_library(script, None) { Ok(text) => { ui.ctx().copy_text(text); self.exchange_status = "Liikekirj…` (button) | code-reviewed only | OK |
| Korvaa samannimiset liikekatkelmat (vaikuttaa suoriin viittauksiin) | clip_library.rs:311 | `toggles `self.replace_import`` (checkbox) | code-reviewed only | OK |
| Tuo liikekatkelmat tähän projektiin | clip_library.rs:313 | `action = Some(Action::Import { text: self.exchange.clone(), replace: self.replace_import }); self.replace_impo…` (button) | code-reviewed only | OK |
| Poista avainruutu | composition_editor.rs:30 | `remove_background = Some(index);` (button) | code-reviewed only | OK |
| Lisää taustavärin avainruutu | composition_editor.rs:65 | `let color = value .background_keys .last() .map(/key/ key.color.clone()) .unwrap_or_else(// value.background_c…` (button) | code-reviewed only | OK |
| Poista avainruutu | composition_editor.rs:97 | `remove = Some(index);` (button) | code-reviewed only | OK |
| Lisää kameran avainruutu | composition_editor.rs:128 | `let at = value .camera .last() .map(/k/ (k.at + 1.0).min(duration)) .unwrap_or(0.0); value.camera.push(CameraK…` (button) | excluded (recording/camera) | not audited |
| `actor` | composition_editor.rs:150 | `toggles `layer.visible`` (checkbox) | code-reviewed only | OK |
| `!crossfade` | composition_editor.rs:167 | `*transition = Transition::Cut;` (selectable) | code-reviewed only | OK |
| Ristihäivytys | composition_editor.rs:173 | `*transition = Transition::Crossfade { duration: 0.5 };` (button) | code-reviewed only | OK |
| Kameraliikkeiden esiasetukset | composition_editor.rs:200 | `shows/hides section` (collapsing) | excluded (recording/camera) | not audited |
| `label` | composition_editor.rs:222 | `value.camera = keys;` (button) | code-reviewed only | OK |
| Äänitehoste {} · {} · {:.3} s | cue_rule_editor.rs:82 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Rajaa | cue_rule_editor.rs:114 | `toggles `limited`` (checkbox) | code-reviewed only | OK |
| Poista äänitehoste | cue_rule_editor.rs:125 | `remove = Some(index);` (button) | code-reviewed only | OK |
| Lisää äänitehoste | cue_rule_editor.rs:136 | `self.add_cue();` (button) | code-reviewed only | OK |
| Käytä äänitehosteita | cue_rule_editor.rs:148 | `self.reset();` (button) | code-reviewed only | OK |
| Palauta äänitehosteluonnos | cue_rule_editor.rs:149 | `self.reset();` (button) | code-reviewed only | OK |
| Sääntö {} | cue_rule_editor.rs:276 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| `trigger_label(t)` | cue_rule_editor.rs:296 | `sets `row.rule.on` = `t`` (toggle) | code-reviewed only | OK |
| Poista sääntö | cue_rule_editor.rs:350 | `remove = Some(index);` (button) | code-reviewed only | OK |
| Lisää sääntö | cue_rule_editor.rs:362 | `self.add_rule();` (button) | code-reviewed only | OK |
| Käytä sääntöjä | cue_rule_editor.rs:374 | `self.reset();` (button) | code-reviewed only | OK |
| Palauta sääntöluonnos | cue_rule_editor.rs:375 | `self.reset();` (button) | code-reviewed only | OK |
| Aseta | cue_rule_editor.rs:386 | `toggles `on`` (checkbox) | code-reviewed only | OK |
| `!is_clip` | cue_rule_editor.rs:413 | `choose = Some(false);` (selectable) | code-reviewed only | OK |
| `clip_blend_label(b)` | cue_rule_editor.rs:475 | `sets `blend_mode` = `b`` (toggle) | code-reviewed only | OK |
| `camera_label(p)` | cue_rule_editor.rs:496 | `sets `preset` = `p`` (toggle) | code-reviewed only | OK |
| `channel.label()` | curve_editor.rs:294 | `sets `self.active` = `channel`` (toggle) | code-reviewed only | OK |
| Poista valitut ({}) | curve_editor.rs:487 | `for index in self.selected.iter().rev() { keys.remove(*index); } self.selected.clear(); self.segment = None; c…` (button) | code-reviewed only | OK |
| `key.easing == easing` | curve_editor.rs:524 | `key.easing = easing; changed = true;` (selectable) | code-reviewed only | OK |
| Osan tekstuuri ja muodonmuutospainot | custom_rig_editor.rs:210 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| `&p.id` | custom_rig_editor.rs:232 | `sets `self.part` = `i`` (toggle) | code-reviewed only | OK |
| Tekstuurin kuvaresurssi | custom_rig_editor.rs:238 | (response returned to caller) (button) | code-reviewed only | OK |
| ei valittu | custom_rig_editor.rs:250 | `sets `choice` = `None`` (toggle) | code-reviewed only | OK |
| `image` | custom_rig_editor.rs:252 | `sets `choice` = `Some(image.clone())`` (toggle) | code-reviewed only | OK |
| Koko kuva | custom_rig_editor.rs:266 | `uv = edit::FULL_UV;` (button) | code-reviewed only | OK |
| Normalisoi kaikki | custom_rig_editor.rs:283 | `self.mutate(/r/ edit::normalize_all(r, part_index));` (button) | code-reviewed only | OK |
| Poista muodonmuutospainot | custom_rig_editor.rs:286 | `self.mutate(/r/ edit::clear_skin(r, part_index));` (button) | code-reviewed only | OK |
| Lisää muodonmuutospainot | custom_rig_editor.rs:289 | `self.mutate(/r/ edit::ensure_skin(r, part_index));` (button) | code-reviewed only | OK |
| `*j` | custom_rig_editor.rs:314 | `sets `w.joint` = `(*j).to_string()`` (toggle) | code-reviewed only | OK |
| Lisää toinen nivelvaikutus | custom_rig_editor.rs:325 | `let other = joints .iter() .find(/j/ **j != edited[0].joint) .unwrap_or(&joints[0]); edited.push(VertexWeight …` (button) | code-reviewed only | OK |
| Poista toinen nivelvaikutus | custom_rig_editor.rs:335 | `edited.truncate(1); edited[0].weight = 1.0;` (button) | code-reviewed only | OK |
| Normalisoi kärki | custom_rig_editor.rs:339 | `self.mutate(/r/ edit::normalize_vertex(r, part_index, vertex));` (button) | code-reviewed only | OK |
| Käytä hahmorakenne | custom_rig_editor.rs:374 | `action = 1;` (button) | code-reviewed only | OK |
| Palauta luonnos | custom_rig_editor.rs:377 | `self.yaml.clone_from(&self.original);` (button) | code-reviewed only | OK |
| Käytä alkuperäistä ihmishahmoa | custom_rig_editor.rs:380 | `action = 2;` (button) | code-reviewed only | OK |
| `name` | event_editor.rs:40 | `sets `actor` = `name.clone()`` (toggle) | code-reviewed only | OK |
| `facing_label(name)` | event_editor.rs:91 | `sets `value` = `name.into()`` (toggle) | code-reviewed only | OK |
| `pose_label(name)` | event_editor.rs:106 | `sets `value` = `name.into()`` (toggle) | code-reviewed only | OK |
| Vasen | event_editor.rs:117 | `sets `hand` = `motion_rig::HandSide::Left`` (toggle) | code-reviewed only | OK |
| Oikea | event_editor.rs:118 | `sets `hand` = `motion_rig::HandSide::Right`` (toggle) | code-reviewed only | OK |
| (laskee käsistä) | event_editor.rs:126 | `sets `item` = `None`` (toggle) | code-reviewed only | OK |
| `id` | event_editor.rs:128 | `sets `item` = `Some(id.clone())`` (toggle) | code-reviewed only | OK |
| `gesture_label(name)` | event_editor.rs:139 | `sets `value` = `name.into()`` (toggle) | code-reviewed only | OK |
| Käytä omaa äänitettä | event_editor.rs:174 | `toggles `imported`` (checkbox) | code-reviewed only | OK |
| Käytä | event_editor.rs:185 | `ui.horizontal(/ui/ { ui.label(label); ui.add(egui::DragValue::new(value).speed(0.1)).named(label); });` (button) | code-reviewed only | OK |
| `expression_label(expression)` | event_editor.rs:214 | `sets `value` = `expression.into()`` (toggle) | code-reviewed only | OK |
| Tarkista Metal-laite | gpu_check_panel.rs:40 | `if let Ok(helper) = helper { self.status = match self.worker.start(helper, self.output.trim().into()) { Ok(())…` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| Peruuta Metal-tarkistus | gpu_check_panel.rs:52 | `self.worker.cancel();` (button) | code-reviewed only | OK |
| Käyräeditori | keyframe_editor.rs:60 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Avainruutu {} · {:.3} s | keyframe_editor.rs:69 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| `easing_label(easing)` | keyframe_editor.rs:95 | `sets `key.easing` = `easing`` (toggle) | code-reviewed only | OK |
| Poista avainruutu | keyframe_editor.rs:105 | `remove = Some(index);` (button) | code-reviewed only | OK |
| Lisää avainruutu | keyframe_editor.rs:120 | `self.add_key();` (button) | code-reviewed only | OK |
| Käytä muunnosavainruutuja | keyframe_editor.rs:134 | `self.reset();` (button) | code-reviewed only | OK |
| Palauta avainruutuluonnos | keyframe_editor.rs:135 | `self.reset();` (button) | code-reviewed only | OK |
| Muokkaa | live_clip_editor.rs:61 | `self.draft = Some(instance.clone()); self.editing = true; self.confirm_delete = false;` (button) | headless click test | OK |
| Ylös | live_clip_editor.rs:67 | `action = Some(Action::Reorder { id: instance.id.clone(), new_index: index - 1, });` (button) | code-reviewed only | OK |
| Alas | live_clip_editor.rs:78 | `action = Some(Action::Reorder { id: instance.id.clone(), new_index: index + 1, });` (button) | code-reviewed only | OK |
| Uusi suora katkelmaviittaus | live_clip_editor.rs:107 | `if let Some((name, clip)) = script.animation_clips.iter().next() { self.draft = Some(ClipInstance { id: String…` (button) | code-reviewed only | OK |
| `name` | live_clip_editor.rs:150 | `sets `draft.clip` = `name.clone()`` (toggle) | code-reviewed only | OK |
| `name` | live_clip_editor.rs:229 | `toggles `selected`` (checkbox) | code-reviewed only | OK |
| Poista avainruutu | live_clip_editor.rs:283 | `remove = Some(index);` (button) | code-reviewed only | OK |
| Lisää painon avainruutu | live_clip_editor.rs:300 | `if let Some(time) = next_time { draft.weight_keys.push(InstanceWeightKey { time, weight: 1.0, easing: ActorEas…` (button) | code-reviewed only | OK |
| Käytä suora katkelmaviittaus | live_clip_editor.rs:351 | `action = Some(Action::Upsert { instance: draft.clone(), }); self.confirm_delete = false;` (button) | code-reviewed only | OK |
| Vahvista tämän suoran viittauksen poistaminen | live_clip_editor.rs:360 | `toggles `self.confirm_delete`` (checkbox) | code-reviewed only | OK |
| Poista suora katkelmaviittaus | live_clip_editor.rs:367 | `action = Some(Action::Remove { id: draft.id.clone(), }); self.confirm_delete = false;` (button) | code-reviewed only | OK |
| Macin järjestelmä-äänet · vain yksityinen esikatselu | local_speech_ui.rs:47 | `shows/hides section` (collapsing) | headless click test | OK |
| Hae asennetut suomenkieliset äänet | local_speech_ui.rs:49 | `let(tx,rx)=mpsc::sync_channel(1);let cancel=CancellationToken::new();let worker_cancel=cancel.clone();std::thr…` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| Käytä ääntä {} esikatselussa | local_speech_ui.rs:50 | `selected=Some(voice.preset.clone());` (button) | code-reviewed only | OK |
| Luo Piper-profiili asennetuista tiedostoista | local_speech_ui.rs:175 | `shows/hides section` (collapsing) | headless click test | OK |
| Tallenna uusi Piper-profiili | local_speech_ui.rs:179 | `let(tx,rx)=mpsc::sync_channel(1);let fields=self.fields.clone();std::thread::spawn(move//{let _=tx.send(save_p…` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| Lisää, kopioi tai poista | main.rs:641 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Lisää kohtaus | main.rs:647 | `let result = motion_script::add_scene(&self.source, motion_script::Scene { composition: Default::default(), id…` (button) | code-reviewed only | OK |
| Kopioi valittu kohtaus | main.rs:651 | `self.apply_structure(motion_script::duplicate_scene(&self.source, self.scene_index, &id));` (button) | code-reviewed only | OK |
| Siirrä kohtausta aiemmaksi | main.rs:658 | `self.apply_timeline_edit(motion_scene::editable_timeline::TimelineEdit::MoveScene { scene_id: selected.clone()…` (button) | code-reviewed only | OK |
| Siirrä kohtausta myöhemmäksi | main.rs:663 | `self.apply_timeline_edit(motion_scene::editable_timeline::TimelineEdit::MoveScene { scene_id: selected.clone()…` (button) | code-reviewed only | OK |
| Poista valittu kohtaus… | main.rs:670 | `if let Some(scene) = self.script.as_ref().and_then(/s/ s.scenes.get(self.scene_index)) { self.lifecycle_delete…` (button) | code-reviewed only | OK |
| Lisää hahmo | main.rs:675 | `self.apply_structure(motion_script::add_character(&self.source, &id, motion_script::Character { asset: self.li…` (button) | code-reviewed only | OK |
| Kopioi valittu hahmo | main.rs:678 | `if let Some(character) = self.selected_actor.as_ref().and_then(/actor/ self.script.as_ref()?.characters.get(ac…` (button) | code-reviewed only | OK |
| Poista valittu hahmo… | main.rs:683 | `if let Some(actor) = &self.selected_actor { self.lifecycle_delete = Some((false, actor.clone(), self.source.cl…` (button) | code-reviewed only | OK |
| Vahvista poisto | main.rs:691 | `self.lifecycle_delete = None; if source != self.source { self.status = "Käsikirjoitus vaihtui; valitse poistet…` (button) | code-reviewed only | OK |
| Peru poisto | main.rs:700 | `self.lifecycle_delete = None;` (button) | code-reviewed only | OK |
| Projektin ja kohtauksen asetukset | main.rs:822 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Palauta asetusten luonnos | main.rs:825 | `self.settings_draft = self .script .as_ref() .and_then(/script/ scene_settings::Draft::new(script, self.scene_…` (button) | code-reviewed only | OK |
| Hahmon puheääni | main.rs:954 | `shows/hides section` (collapsing) | headless click test | OK |
| Palauta puheäänen luonnos | main.rs:957 | `self.voice_draft = self .script .as_ref() .and_then(/script/ voice_editor::Draft::new(script, &actor)); self.v…` (button) | headless click test | OK |
| Toista ääni | main.rs:1874 | `self.sequence_panel.stop_transport(); if let Some(clock) = &mut self.scene_transport { clock.pause(); } self.p…` (button) | code-reviewed only | OK |
| Tauota ääni | main.rs:1893 | `if let Some(player) = &self.playback { if let Err(e) = player.pause() { self.playback_error = Some(e); } }` (button) | code-reviewed only | OK |
| Jatka ääntä | main.rs:1900 | `self.sequence_panel.stop_transport(); if let Some(player) = &self.playback { if let Err(e) = player.resume() {…` (button) | code-reviewed only | OK |
| Pysäytä ääni | main.rs:1908 | `self.stop_playback(); self.playhead = 0.0;` (button) | code-reviewed only | OK |
| Luo animaatio käsikirjoituksesta (Claude / ChatGPT) | main.rs:2407 | `shows/hides section` (collapsing) | headless click test | OK |
| Kopioi ohje tekoälylle | main.rs:2411 | `match story_import::guide(&self.story_project()) { Ok(guide) => { ui.ctx().copy_text(guide); self.status = "Oh…` (button) | code-reviewed only | OK |
| Kopioi virheet tekoälylle | main.rs:2464 | `ui.ctx().copy_text(motion_script::story::issues_report(&self.story_issues)); self.status = "Virheet kopioitu. …` (button) | code-reviewed only | OK |
| + Uusi kohtaus | main.rs:2498 | `self.create_empty_scene();` (button) | headless click test | OK |
| + Uusi jakso | main.rs:2499 | `self.confirm_new_episode = true;` (button) | headless click test | OK |
| Tikku-ukkostudio | main.rs:2500 | `self.load_stick_studio();` (button) | headless click test | OK |
| Hahmonrakentaja | main.rs:2503 | `self.character_builder.open = true;` (button) | headless click test | OK |
| Luo jakso | main.rs:2512 | `self.create_new_episode();` (button) | code-reviewed only | OK |
| Jatka nykyistä | main.rs:2513 | `self.confirm_new_episode = false;` (button) | code-reviewed only | OK |
| `&item.name` | main.rs:2788 | `sets `self.hand_props.item_index` = `i`` (toggle) | code-reviewed only | OK |
| `hand_props::Hand::Left.label()` | main.rs:2793 | `sets `self.hand_props.hand` = `hand_props::Hand::Left`` (toggle) | code-reviewed only | OK |
| `hand_props::Hand::Right.label()` | main.rs:2798 | `sets `self.hand_props.hand` = `hand_props::Hand::Right`` (toggle) | code-reviewed only | OK |
| Säädä otetta | main.rs:2807 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Palauta oletusote | main.rs:2837 | `self.hand_props.placement = Default::default();` (button) | code-reviewed only | OK |
| Vaihda esine / ote | main.rs:2845 | `self.apply_hand_prop(remove);` (button) | code-reviewed only | OK |
| Poista käsiesine | main.rs:2853 | `self.apply_hand_prop(remove);` (button) | code-reviewed only | OK |
| Näyttö: kuva tai video puhelimessa | main.rs:2880 | `shows/hides section` (collapsing) | headless click test | OK |
| `shot.label()` | main.rs:3046 | `selected = Some(shot);` (button) | code-reviewed only | OK |
| Lisää pään avainruutu | main.rs:3108 | `let actor = draft.actor.clone(); let expected = source.clone(); let time = self.playhead; if enabled && expect…` (button) | headless click test | OK |
| Yritä esikatselua uudelleen | main.rs:3328 | `canvas.failed = None; canvas.last_requested = None; ui.ctx().request_repaint();` (button) | code-reviewed only | OK |
| Hahmot | main.rs:3414 | `sets `self.character_mode` = `true`` (toggle) | headless click test | OK |
| Kuvitus | main.rs:3415 | `sets `self.character_mode` = `false`` (toggle) | headless click test | OK |
| Sallin Python-riippuvuuksien, Kokoro-mallin, äänten ja englannin kieliresurssien lataamisen tätä asennusta varten. | main.rs:4339 | `toggles `self.setup_downloads`` (checkbox) | code-reviewed only | OK |
| Asenna paikallinen Kokoro | main.rs:4343 | `let python = (!self.setup_python.trim().is_empty()).then(// self.setup_python.trim().into()); self.submit_koko…` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| Yhdistä olemassa oleva asennus | main.rs:4347 | `self.submit_kokoro(kokoro_setup::Task::ConnectExisting { root: root.clone() });` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| af_heart | main.rs:4355 | `sets `self.setup_voice` = `"af_heart".into()`` (toggle) | headless click test | OK |
| am_michael | main.rs:4356 | `sets `self.setup_voice` = `"am_michael".into()`` (toggle) | headless click test | OK |
| Testaa englanninkielinen puhe | main.rs:4360 | `if let Some(profile) = self.setup_profile.clone() { self.test_audio = None; let output_root = profile.cache.pa…` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| Toista testipuhe | main.rs:4367 | `self.stop_playback(); if let Some(audio) = self.test_audio.clone() { match playback::Playback::new().and_then(…` (button) | code-reviewed only | OK |
| Peru Kokoro-toiminto | main.rs:4379 | `self.kokoro_setup.cancel(); self.setup_status = "Perutaan…".into();` (button) | code-reviewed only | OK |
| Pysäytä testipuhe | main.rs:4384 | `self.stop_playback();` (button) | code-reviewed only | OK |
| `caption_mode_label(choice)` | main.rs:4411 | `sets `mode` = `choice`` (toggle) | code-reviewed only | OK |
| Tarkista paikallinen Kokoro-asennus | main.rs:4444 | `self.check_runtime();` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| {} / {}: {} | main.rs:4468 | `sets `self.selected` = `index`` (toggle) | code-reviewed only | OK |
| Valmistele valitun repliikin ääni | main.rs:4475 | `self.generate();` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| Toista toistopäästä | main.rs:4504 | `self.sequence_panel.stop_transport(); self.scene_audio_active = false; self.playback_error = None; if let Some…` (button) | code-reviewed only | OK |
| Tauko | main.rs:4527 | `if let Some(p) = &self.playback { if let Err(e) = p.pause() { self.playback_error = Some(e); } }` (button) | accessibility_tests::focused_timeline_is_usable_with_the_keyboard (Space) | OK |
| Jatka | main.rs:4534 | `self.sequence_panel.stop_transport(); if let Some(p) = &self.playback { if let Err(e) = p.resume() { self.play…` (button) | headless click test | OK |
| Pysäytä | main.rs:4542 | `if let Some(p) = &self.playback { if let Err(e) = p.stop() { self.playback_error = Some(e); } } self.playhead …` (button) | code-reviewed only | OK |
| `open_label` | main.rs:4624 | `self.open_dialog();` (button) | code-reviewed only | OK |
| Tarkista | main.rs:4642 | `self.validate();` (button) | headless click test | OK |
| Kumoa | main.rs:4652 | `self.undo_edit(false);` (button) | code-reviewed only | OK |
| Tee uudelleen | main.rs:4662 | `self.undo_edit(true);` (button) | code-reviewed only | OK |
| Ohjeet | main.rs:4679 | `self.help_open = true;` (button) | headless click test | OK |
| Resurssit · kuvat ja äänet | main.rs:4815 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Kuva | main.rs:4824 | `sets `self.asset_kind` = `0`` (toggle) | code-reviewed only | OK |
| Ääni | main.rs:4824 | `sets `self.asset_kind` = `1`` (toggle) | code-reviewed only | OK |
| Muu | main.rs:4824 | `sets `self.asset_kind` = `2`` (toggle) | code-reviewed only | OK |
| Tuo paikallinen tiedosto | main.rs:4825 | `let kind = match self.asset_kind { 0 => motion_project::AssetKind::Image, 1 => motion_project::AssetKind::Audi…` (button) | code-reviewed only | OK |
| Vaihda resurssiviite | main.rs:4829 | `self.start_asset(asset_worker::Operation::Relink { id: self.asset_id.clone(), path: self.asset_path.clone() })…` (button) | code-reviewed only | OK |
| Poista viite (säilytä tiedosto) | main.rs:4830 | `self.start_asset(asset_worker::Operation::Remove { id: self.asset_id.clone() });` (button) | code-reviewed only | OK |
| Luo animaatio vuorosanoista | main.rs:4875 | `shows/hides section` (collapsing) | headless click test | OK |
| Luo kohtaus vuorosanoista | main.rs:4893 | `self.create_dialogue_scene();` (button) | code-reviewed only | OK |
| Automaattiohjaa luonnos (arvioitu puhe) | main.rs:4901 | `self.auto_direct_dialogue();` (button) | code-reviewed only | OK |
| Omat WAV-äänet repliikeille (valinnainen) | main.rs:4904 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Ohjaa oikean puheen mukaan | main.rs:4911 | `self.start_measured_direction();` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| Valmistele kohtauksen ääni | main.rs:4917 | `self.prepare_scene_audio();` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| Tallenna projekti | main.rs:4928 | `self.save_now();` (button) | code-reviewed only | OK |
| Avaa videon vienti | main.rs:4932 | `self.inspector_tab = InspectorTab::Export; self.export_format = export_worker::Format::Mp4;` (button) | code-reviewed only | OK |
| Projekti | main.rs:4942 | `sets `self.editor_tab` = `false`` (toggle) | headless click test | OK |
| MotionScript | main.rs:4943 | `sets `self.editor_tab` = `true`` (toggle) | headless click test | OK |
| Muotoile | main.rs:4957 | `self.format_source();` (button) | headless click test | OK |
| Siirry virheeseen: rivi {line}, sarake {column} | main.rs:4963 | `let index = script_editor::char_index(&self.source, line, column); script_editor::place_cursor(ui.ctx(), edito…` (button) | code-reviewed only | OK |
| `self.scene_index == index` | main.rs:4998 | `self.scene_index = index; self.reset_scene(); self.preview = None;` (selectable) | code-reviewed only | OK |
| `self.selected_actor.as_deref() == Some(id.as_str())` | main.rs:5010 | `self.selected_actor = Some(id); self.selected_event = None;` (selectable) | code-reviewed only | OK |
| Projektin lisätyökalut | main.rs:5019 | `shows/hides section` (collapsing) | headless click test | OK |
| Lataa kuvat uudelleen levyltä | main.rs:5054 | `self.art_resources.reload(); if self.sequence_panel.busy() { self.busy = false; } self.sequence_revision = sel…` (button) | code-reviewed only | OK |
| Hahmon sijainnin ja koon avainruudut | main.rs:5140 | `shows/hides section` (collapsing) | headless click test | OK |
| Äänivihjeet | main.rs:5218 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Animaatiosäännöt | main.rs:5237 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Hahmorakenteen nivelten avainruudut | main.rs:5333 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| `joint` | main.rs:5338 | `sets `self.selected_joint` = `joint.clone()`` (toggle) | code-reviewed only | OK |
| Animaatiotasojen vahvuudet | main.rs:5496 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Animoidut tasovahvuudet | main.rs:5500 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Liikekatkelmien kirjasto | main.rs:5578 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Liikekatkelmien viitteet | main.rs:5678 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Hahmon rakenne | main.rs:5724 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Luiden avainruudut | main.rs:5777 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| `bone` | main.rs:5782 | `sets `self.selected_bone` = `bone.into()`` (toggle) | code-reviewed only | OK |
| Muokkaa | main.rs:5864 | `sets `self.inspector_tab` = `InspectorTab::Edit`` (toggle) | headless click test | OK |
| Puhe | main.rs:5865 | `sets `self.inspector_tab` = `InspectorTab::Speech`` (toggle) | headless click test | OK |
| Vie video | main.rs:5866 | `sets `self.inspector_tab` = `InspectorTab::Export`` (toggle) | headless click test | OK |
| Lisäasetukset | main.rs:5868 | `sets `self.inspector_tab` = `InspectorTab::Advanced`` (toggle) | headless click test | OK |
| Fysiikkaprofiilit (A06) | main.rs:5920 | `shows/hides section` (collapsing) | headless click test | OK |
| Rig-nivelet, säännöt ja klipit | main.rs:5929 | `shows/hides section` (collapsing) | headless click test | OK |
| Model sheet ja hahmotyyli | main.rs:5941 | `shows/hides section` (collapsing) | headless click test | OK |
| Tyhjennä tapahtumaloki | main.rs:5962 | `self.drag_recorder.clear(); self.status = "Tapahtumaloki tyhjennetty; tallenna .kilsat säilyttääksesi muutokse…` (button) | code-reviewed only | OK |
| Puheohjauksen ääniraportti | main.rs:6004 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| Kopioi ääniraportti | main.rs:6006 | `ui.ctx().copy_text(self.direction_report.clone());` (button) | code-reviewed only | OK |
| Valmistele kohtauksen ääni | main.rs:6017 | `self.prepare_scene_audio();` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| Kokoron asennus · englanninkielinen puhe | main.rs:6034 | `shows/hides section` (collapsing) | headless click test | OK |
| Valitun repliikin ääni ja aaltomuoto | main.rs:6036 | `shows/hides section` (collapsing) | headless click test | OK |
| Metal-laitteen tarkistus | main.rs:6061 | `shows/hides section` (collapsing) | headless click test | OK |
| Suorituskyvyn havainnot | main.rs:6063 | `shows/hides section` (collapsing) | headless click test | OK |
| Puheen ajonaikaiset lisäasetukset | main.rs:6065 | `shows/hides section` (collapsing) | headless click test | OK |
| Paikallisen asennuksen raportti | main.rs:6072 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| SVG | main.rs:6093 | `sets `self.export_format` = `export_worker::Format::Svg`` (toggle) | headless click test | OK |
| PNG | main.rs:6094 | `sets `self.export_format` = `export_worker::Format::Png`` (toggle) | headless click test | OK |
| MP4 | main.rs:6095 | `sets `self.export_format` = `export_worker::Format::Mp4`` (toggle) | headless click test | OK |
| MP4 Full HD · suoratoisto | main.rs:6096 | `sets `self.export_format` = `export_worker::Format::StreamingMp4`` (toggle) | headless click test | OK |
| Vie kohtaus | main.rs:6111 | `self.start_export();` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| + Tapahtuma | main.rs:6149 | `self.begin_event_draft(Some(kind));` (menu) | headless click test | OK |
| `label` | main.rs:6157 | `create = Some(kind); ui.close_menu();` (button) | code-reviewed only | OK |
| Kopioi | main.rs:6165 | `self.begin_event_draft(Some(kind));` (button) | code-reviewed only | OK |
| Poista tapahtuma | main.rs:6168 | `self.begin_event_draft(Some(kind));` (button) | code-reviewed only | OK |
| Vahvista poisto | main.rs:6199 | `self.confirm_event_delete();` (button) | code-reviewed only | OK |
| Peru poisto | main.rs:6202 | `self.pending_event_delete = None;` (button) | code-reviewed only | OK |
| Peru luonnos | main.rs:6250 | `apply = draft.ui(ui, &actors);` (button) | code-reviewed only | OK |
| Toista liike | main.rs:6561 | `self.play_scene_motion();` (button) | accessibility_tests::focused_timeline_is_usable_with_the_keyboard (Space) | OK |
| Toista ääni | main.rs:6567 | `self.play_scene_audio();` (button) | code-reviewed only | OK |
| Tauko | main.rs:6573 | `self.pause_scene();` (button) | accessibility_tests::focused_timeline_is_usable_with_the_keyboard (Space) | OK |
| Jatka | main.rs:6576 | `self.resume_scene();` (button) | headless click test | OK |
| Alkuun | main.rs:6579 | `self.stop_playback(); self.seek_scene(0.0);` (button) | headless click test | OK |
| Kohtauksen ääni ja yhdistetty aaltomuoto | main.rs:6931 | `shows/hides section` (collapsing) | headless click test | OK |
| `label` | main.rs:7085 | (response returned to caller) (button) | code-reviewed only | OK |
| No AI | main.rs:7222 | `toggles `strict`` (checkbox) | headless click test | OK |
| Sääntöluettelo | main.rs:7259 | `shows/hides section` (collapsing) | headless click test | OK |
| `style.name()` | model_sheet_panel.rs:146 | `sets `self.style` = `style`` (toggle) | code-reviewed only | OK |
| Tarkista siluetti ja mittasuhteet | model_sheet_panel.rs:160 | `self.start(actor, rig, false);` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| Tallenna model sheet (SVG + PNG) | model_sheet_panel.rs:169 | `self.start(actor, rig, true);` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| Onion skin | onion_skin.rs:125 | `toggles `self.enabled`` (checkbox) | headless click test | OK |
| ruuduittain | onion_skin.rs:135 | `sets `self.keys` = `false`` (toggle) | code-reviewed only | OK |
| avainruuduittain | onion_skin.rs:136 | `sets `self.keys` = `true`` (toggle) | code-reviewed only | OK |
| vain valittu hahmo | onion_skin.rs:146 | `toggles `self.only_selected`` (checkbox) | code-reviewed only | OK |
| Animaatioperiaatteiden vihjeet | principle_hints.rs:36 | `shows/hides section` (collapsing) | headless click test | OK |
| Palauta | recovery.rs:167 | `choice = Some(true);` (button) | code-reviewed only | OK |
| Poista kopio | recovery.rs:170 | `choice = Some(false);` (button) | code-reviewed only | OK |
| Korvaa olemassa oleva | rig_clip_editor.rs:92 | `toggles `self.replace`` (checkbox) | code-reviewed only | OK |
| Tallenna nivelradat | rig_clip_editor.rs:93 | `action = Some(Action::Capture { name: self.name.clone(), replace: self.replace, });` (button) | code-reviewed only | OK |
| `name` | rig_clip_editor.rs:112 | `sets `self.selected` = `name.clone()`` (toggle) | code-reviewed only | OK |
| Sovita kohtauksen aikavälille | rig_clip_editor.rs:139 | `toggles `self.retime`` (checkbox) | code-reviewed only | OK |
| Käytä valitulle hahmolle | rig_clip_editor.rs:151 | `action = Some(Action::Apply { name: self.selected.clone(), placement: RigClipPlacement::default(), });` (button) | code-reviewed only | OK |
| Poista liikekatkelma | rig_clip_editor.rs:157 | `action = Some(Action::Remove { name: self.selected.clone(), });` (button) | code-reviewed only | OK |
| Tausta, kamera, tasot, häivytykset ja siirtymät | scene_settings.rs:70 | `shows/hides section` (collapsing) | excluded (recording/camera) | not audited |
| Käytä asetuksia | scene_settings.rs:82 | (response returned to caller) (button) | code-reviewed only | OK |
| Poista | screen_cues.rs:331 | `remove = Some(index);` (button) | code-reviewed only | OK |
| {actor}.{slot} | screen_cues.rs:351 | `sets `panel.slot_index` = `i`` (toggle) | code-reviewed only | OK |
| + Uusi näyttömuutos toistopäähän | screen_cues.rs:354 | `let (actor, slot) = &slots[panel.slot_index]; panel.draft = Some(Draft::new(actor, slot, view.playhead)); pane…` (button) | code-reviewed only | OK |
| Sammutettu | screen_cues.rs:393 | `sets `draft.kind` = `Kind::Off`` (toggle) | code-reviewed only | OK |
| Kuva | screen_cues.rs:394 | `sets `draft.kind` = `Kind::Image`` (toggle) | code-reviewed only | OK |
| Video | screen_cues.rs:395 | `sets `draft.kind` = `Kind::Video`` (toggle) | code-reviewed only | OK |
| Kuvasarja | screen_cues.rs:397 | `sets `draft.kind` = `Kind::Sequence`` (toggle) | code-reviewed only | OK |
| `id` | screen_cues.rs:411 | `sets `draft.image` = `id.clone()`` (toggle) | code-reviewed only | OK |
| `fit_label(fit)` | screen_cues.rs:439 | `sets `draft.fit` = `fit`` (toggle) | code-reviewed only | OK |
| Hehkun säde (näytön pituuksina) | screen_cues.rs:455 | `toggles `custom`` (checkbox) | code-reviewed only | OK |
| loppu (s) | screen_cues.rs:473 | `toggles `has_end`` (checkbox) | code-reviewed only | OK |
| Toista silmukkana | screen_cues.rs:487 | `toggles `draft.looping`` (checkbox) | code-reviewed only | OK |
| Sulje | screen_cues.rs:505 | `close = true;` (button) | code-reviewed only | OK |
| Peru tuonti | screen_cues.rs:523 | `action = Some(Action::CancelImport);` (button) | code-reviewed only | OK |
| Tuo video | screen_cues.rs:526 | `action = Some(Action::ImportVideo(panel.import_path.trim().to_owned()));` (button) | code-reviewed only | OK |
| Yritä videon purkua uudelleen | screen_cues.rs:535 | `action = Some(Action::RetryDecode);` (button) | code-reviewed only | OK |
| Koko projekti / kohtauskooste | sequence_panel.rs:393 | `shows/hides section` (collapsing) | headless click test | OK |
| Valmistele koko projekti | sequence_panel.rs:402 | `self.prepare_requested = true;` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| Peruuta kohtauskoosteen työ | sequence_panel.rs:408 | `if let Some(cancel) = &self.cancel { cancel.cancel(); }` (button) | code-reviewed only | OK |
| Alkuun | sequence_panel.rs:455 | `self.seek(0);` (button) | headless click test | OK |
| PNG + WAV | sequence_panel.rs:475 | `sets `self.export_choice` = `ExportChoice::Png`` (toggle) | code-reviewed only | OK |
| SVG + WAV | sequence_panel.rs:480 | `sets `self.export_choice` = `ExportChoice::Svg`` (toggle) | code-reviewed only | OK |
| MP4 + WAV | sequence_panel.rs:485 | `sets `self.export_choice` = `ExportChoice::Mp4`` (toggle) | code-reviewed only | OK |
| MP4 Full HD · suoratoisto | sequence_panel.rs:491 | `sets `self.export_choice` = `ExportChoice::StreamingMp4`` (toggle) | headless click test | OK |
| Kuvakäsikirjoitus (HTML) | sequence_panel.rs:493 | `sets `self.export_choice` = `ExportChoice::Storyboard`` (toggle) | code-reviewed only | OK |
| Animatiikki (MP4) | sequence_panel.rs:494 | `sets `self.export_choice` = `ExportChoice::Animatic`` (toggle) | code-reviewed only | OK |
| Vie koko projekti | sequence_panel.rs:513 | `match export_request( self.export_choice, &self.destination, &self.ffmpeg, &prepared.script.project.title, &se…` (button) | code-reviewed only (starts external tool/job; skipped by click test) | OK |
| Lavastus ja vuorokaudenaika | set_dressing.rs:573 | `shows/hides section` (collapsing) | code-reviewed only | OK |
| `option.label()` | set_dressing.rs:582 | `sets `chosen` = `option`` (toggle) | code-reviewed only | OK |
| Lavastustila: näyttämön napsautus ja veto siirtävät esineitä | set_dressing.rs:592 | `toggles `self.active`` (checkbox) | code-reviewed only | OK |
| `prop.name` | set_dressing.rs:608 | `sets `self.prop` = `index`` (toggle) | code-reviewed only | OK |
| `plane_label(plane)` | set_dressing.rs:616 | `sets `self.plane` = `plane`` (toggle) | code-reviewed only | OK |
| Lisää keskelle lattiaa | set_dressing.rs:620 | `if let Some(prop) = props.get(self.prop) { let foot = Point { x: f64::from(width) / 2.0, y: f64::from(height) …` (button) | code-reviewed only | OK |
| Pienennä | set_dressing.rs:667 | `let next = resized(art, scene_id, &unit, 1.0 / 1.1); self.commit(editor, art, next);` (button) | code-reviewed only | OK |
| Suurenna | set_dressing.rs:671 | `let next = resized(art, scene_id, &unit, 1.1); self.commit(editor, art, next);` (button) | code-reviewed only | OK |
| Peilaa | set_dressing.rs:675 | `let next = flipped(art, scene_id, &unit); self.commit(editor, art, next);` (button) | code-reviewed only | OK |
| Siirrä: {} | set_dressing.rs:687 | `let next = with_plane(art, scene_id, &unit, other); self.commit(editor, art, next);` (button) | code-reviewed only | OK |
| Poista | set_dressing.rs:691 | `let next = removed(art, scene_id, &unit); self.commit(editor, art, next); self.selected = None;` (button) | code-reviewed only | OK |
| Otokset ja tilat | shot_board.rs:46 | `shows/hides section` (collapsing) | headless click test | OK |
| Kaikki otokset | shot_board.rs:70 | `sets `self.filter` = `None`` (toggle) | code-reviewed only | OK |
| `status.label()` | shot_board.rs:72 | `sets `self.filter` = `Some(status)`` (toggle) | code-reviewed only | OK |
| `option.label()` | shot_board.rs:105 | `sets `chosen` = `option`` (toggle) | code-reviewed only | OK |
| Poista vanhat merkinnät | shot_board.rs:160 | `for id in &orphans { production.shots.remove(id); self.drafts.remove(id); } message = Some(format!("{} vanhaa …` (button) | code-reviewed only | OK |
| `*title` | studio_help.rs:79 | `sets `topic` = `index`` (toggle) | code-reviewed only | OK |
| `choice.label()` | ui_levels.rs:93 | `sets `level` = `choice`` (toggle) | code-reviewed only | OK |
| Mittaa sovelluksen päivityskierroksen kestoa | ui_metrics.rs:48 | `toggles `self.enabled`` (checkbox) | code-reviewed only | OK |
| Mittaa syötteestä seuraavan päivityskierroksen alkuun | ui_metrics.rs:63 | `toggles `self.latency.enabled`` (checkbox) | code-reviewed only | OK |
| Kopioi ajoitusraportti | ui_metrics.rs:82 | `ui.ctx().copy_text(self.report().to_string());` (button) | code-reviewed only | OK |
| Tyhjennä mittaukset | ui_metrics.rs:85 | `self.samples.clear(); self.latency.clear();` (button) | code-reviewed only | OK |
| Peruuta | unsaved_guard.rs:125 | `choice = Some(false);` (button) | code-reviewed only | OK |
| Hylkää muutokset ja jatka | unsaved_guard.rs:128 | `choice = Some(true);` (button) | code-reviewed only | OK |
| Kokoro · englanti | voice_editor.rs:39 | `sets `voice.provider` = `"kokoro".into()`` (toggle) | code-reviewed only | OK |
| Piper · suomi | voice_editor.rs:40 | `sets `voice.provider` = `"piper".into()`` (toggle) | code-reviewed only | OK |
| macOS · yksityinen esikatselu | voice_editor.rs:41 | `sets `voice.provider` = `"system".into()`` (toggle) | code-reviewed only | OK |
| `option.label` | voice_editor.rs:74 | `sets `voice.preset` = `option.preset.into()`` (toggle) | code-reviewed only | OK |
| `preset` | voice_editor.rs:86 | `voice.preset = preset.into();` (button) | code-reviewed only | OK |
| `label` | voice_editor.rs:102 | `sets `voice.language` = `language.into()`` (toggle) | code-reviewed only | OK |
| Käytä ääniasetuksia | voice_editor.rs:128 | `VoiceConfig { provider: "kokoro".into(), preset: "af_heart".into(), language: "en-us".into(), speed: 1.0, }` (button) | headless click test | OK |
| Pysäytä kamera | webcam_pose.rs:526 | `session.control.stop.store(true, Ordering::Release);` (button) | excluded (recording/camera) | not audited |
| Peru kamera ja luonnos | webcam_pose.rs:529 | `session.control.cancel.store(true, Ordering::Release);` (button) | excluded (recording/camera) | not audited |
| Webkamera · seuranta ja nauhoitus | webcam_pose.rs:542 | `shows/hides section` (collapsing) | excluded (recording/camera) | not audited |
| Kaappaa yksi pään kallistus | webcam_pose.rs:545 | `self.start(Mode::Shot);` (button) | excluded (recording/camera) | not audited |
| Käynnistä jatkuva seuranta | webcam_pose.rs:546 | `self.start(Mode::Stream);` (button) | excluded (recording/camera) | not audited |
| Pysäytä nauhoitus ja tarkista | webcam_pose.rs:549 | `if let Some(session)=&self.session { session.control.record.store(false,Ordering::Release); }` (button) | excluded (recording/camera) | not audited |
| Nauhoita kallistus (enintään 30 s) | webcam_pose.rs:552 | `self.begin_recording();` (button) | excluded (recording/camera) | not audited |
| Käännä kallistuksen suunta | webcam_pose.rs:561 | `toggles `self.invert`` (checkbox) | excluded (recording/camera) | not audited |
| Kopioi kallistus luonnokseen | webcam_pose.rs:564 | `self.requested=Some(if self.invert {-angle} else {angle});` (button) | excluded (recording/camera) | not audited |
| Lisää nauhoitus animaatioon | webcam_pose.rs:568 | `self.requested_recording=Some(samples.iter().map(/s/HeadSample {seconds:s.seconds,tilt_degrees:if self.invert …` (button) | excluded (recording/camera) | not audited |
| X-sheet ja suukartta (A–H, X) | xsheet_panel.rs:200 | `shows/hides section` (collapsing) | headless click test | OK |
| Seuraa toistopäätä | xsheet_panel.rs:246 | `toggles `self.xsheet.follow`` (checkbox) | code-reviewed only | OK |
| CSV | xsheet_panel.rs:247 | `sets `self.xsheet.format` = `Format::Csv`` (radio) | code-reviewed only | OK |
| Teksti | xsheet_panel.rs:248 | `sets `self.xsheet.format` = `Format::Text`` (radio) | code-reviewed only | OK |
| Vie | xsheet_panel.rs:260 | `let contents = match self.xsheet.format { Format::Csv => sheet.to_csv(), Format::Text => sheet.to_text(), }; l…` (button) | code-reviewed only | OK |
