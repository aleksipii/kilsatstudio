//! Save a dressed room and use it in another episode. A room file is an
//! ordinary `.kilsat` project with one scene `huone`, no characters and the
//! room's artwork (`motion_art::take_room`), so no new format is involved.
//! Bringing a room in is one undoable artwork transaction. The receiving
//! scene keeps its time of day, and choosing one later never moves furniture.
use crate::art_editor::Editor as ArtEditor;
use crate::file_dialog::{self, Picker, Purpose};
use eframe::egui;
use motion_art::{Document, RoomError, ROOM_SCENE};
use motion_project::ProjectDocument;
use motion_script::Scene;
use std::path::Path;

#[derive(Default)]
pub(crate) struct RoomPanel {
    /// `(ok, message)` of the last save or import.
    status: Option<(bool, String)>,
}

fn room_error(error: RoomError) -> String {
    match error {
        RoomError::Empty => "Kohtauksessa ei ole lavastusta eikä taustaa.".into(),
        RoomError::Grouped => {
            "Huoneen kuvitusta on ryhmitelty. Pura kohtauksen ryhmät ensin.".into()
        }
        RoomError::Images => {
            "Huoneessa on kuvatiedostoihin perustuvia tasoja. Huoneeseen voi toistaiseksi tallentaa vain piirretyt tasot ja esineet.".into()
        }
        RoomError::Art(error) => crate::fi_errors::localize(&error.to_string()),
    }
}

/// The room file of `scene_id`, and the number of layers left out of it.
fn encode_room(
    art: &Document,
    scene_id: &str,
    (width, height): (u32, u32),
) -> Result<(Vec<u8>, usize), String> {
    let (room, left_out) = motion_art::take_room(art, scene_id).map_err(room_error)?;
    let source = format!(
        "project: {{title: Huone, width: {width}, height: {height}, fps: 24}}
characters: {{}}

scenes:
  - id: {ROOM_SCENE}
    duration: 5
    events: []
"
    );
    let project = |e: motion_project::Error| crate::fi_errors::localize(&e.to_string());
    let mut document = ProjectDocument::new(source).map_err(project)?;
    document.art = room;
    let bytes = motion_project::encode(&document).map_err(project)?;
    Ok((bytes, left_out))
}

/// The artwork and canvas size of a room file; anything else is refused.
fn decode_room(bytes: &[u8]) -> Result<(Document, (u32, u32)), String> {
    const NOT_A_ROOM: &str = "Tiedosto ei ole huonetiedosto.";
    let document = motion_project::decode(bytes).map_err(|_| NOT_A_ROOM)?;
    let script = motion_script::parse(&document.source).map_err(|_| NOT_A_ROOM)?;
    let one_room = script.scenes.len() == 1 && script.scenes[0].id == ROOM_SCENE;
    if !one_room || !script.characters.is_empty() {
        return Err(NOT_A_ROOM.into());
    }
    Ok((document.art, (script.project.width, script.project.height)))
}

/// `art` with the room of a room file in `scene`, and what to tell the user.
/// Everything the project would reject on save is refused here.
fn imported(
    art: &Document,
    scene: &Scene,
    size: (u32, u32),
    bytes: &[u8],
) -> Result<(Document, String), String> {
    let (room, room_size) = decode_room(bytes)?;
    if room_size != size {
        return Err(format!(
            "Huone on tehty kokoon {} × {} ja tämä jakso on {} × {}. Kalusteiden paikat säilyvät vain samassa koossa.",
            room_size.0, room_size.1, size.0, size.1
        ));
    }
    let (next, replaced) = motion_art::put_room(art, &scene.id, &room).map_err(room_error)?;
    let art_error = |e: motion_art::Error| crate::fi_errors::localize(&e.to_string());
    for light in next.lights.iter().filter(|l| l.scene_id == scene.id) {
        light
            .validate_scene_duration(scene.duration)
            .map_err(art_error)?;
    }
    let set: Vec<_> = next
        .layers
        .iter()
        .filter(|l| l.scene_id == scene.id && l.attachment.is_none())
        .collect();
    for shape in set.iter().filter_map(|l| l.clip_shape.as_ref()) {
        shape
            .validate_scene_duration(scene.duration)
            .map_err(art_error)?;
    }
    for angle in scene.composition.camera.iter().map(|key| key.angle()) {
        if !set.is_empty()
            && angle != motion_art::FRONT_ANGLE
            && !set.iter().any(|l| l.angle.as_deref() == Some(angle))
        {
            return Err(format!(
                "Kohtauksen kamera käyttää kuvakulmaa {angle}, eikä huoneessa ole sille lavastusta."
            ));
        }
    }
    let message = if replaced == 0 {
        "Huone tuotu. Kumoa poistaa sen.".to_owned()
    } else {
        format!("Huone tuotu ja {replaced} aiempaa lavastustasoa korvattu. Kumoa palauttaa ne.")
    };
    Ok((next, message))
}

/// Write the room, never over anything but an earlier room file: the save
/// panel would otherwise let an episode be replaced by its own room.
fn write_room(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let io = |e: std::io::Error| file_dialog::io_error(&e);
    if path.exists() && decode_room(&std::fs::read(path).map_err(io)?).is_err() {
        return Err(
            "Valittu tiedosto ei ole huonetiedosto, joten sitä ei korvata. Anna toinen nimi."
                .into(),
        );
    }
    file_dialog::write_atomic(path, bytes).map_err(io)
}

fn read_room(path: &Path) -> Result<Vec<u8>, String> {
    let io = |e: std::io::Error| file_dialog::io_error(&e);
    let length = std::fs::metadata(path).map_err(io)?.len();
    if length > motion_project::MAX_DOCUMENT_BYTES as u64 {
        return Err("Tiedosto on liian suuri huonetiedostoksi.".into());
    }
    std::fs::read(path).map_err(io)
}

impl RoomPanel {
    fn save(&mut self, art: &Document, scene_id: &str, size: (u32, u32), path: &Path) {
        let result = encode_room(art, scene_id, size)
            .and_then(|(bytes, left_out)| write_room(path, &bytes).map(|()| left_out));
        self.status = Some(match result {
            Ok(0) => (true, "Huone tallennettu.".into()),
            Ok(n) => (
                true,
                format!(
                    "Huone tallennettu. {n} hahmoon kiinnitettyä tai ajastettua tasoa jäi pois."
                ),
            ),
            Err(error) => (false, error),
        });
    }

    fn import(
        &mut self,
        art: &mut Document,
        scene: &Scene,
        size: (u32, u32),
        path: &Path,
        editor: &mut ArtEditor,
    ) {
        let result = read_room(path).and_then(|bytes| imported(art, scene, size, &bytes));
        self.status = Some(match result {
            Ok((next, message)) => {
                editor.commit(art, next);
                match editor.error.clone() {
                    Some(error) => (false, error),
                    None => (true, message),
                }
            }
            Err(error) => (false, error),
        });
    }

    pub(crate) fn ui(
        &mut self,
        ui: &mut egui::Ui,
        art: &mut Document,
        scene: &Scene,
        size: (u32, u32),
        picker: Option<Picker>,
        editor: &mut ArtEditor,
    ) {
        egui::CollapsingHeader::new("Huone toiseen jaksoon")
            .default_open(false)
            .show(ui, |ui| {
                ui.small("Tallenna kohtauksen lavastus ja tausta huonetiedostoksi ja tuo se toisen jakson kohtaukseen. Vuorokaudenajan vaihto ei siirrä kalusteita.");
                let missing = "Tiedostovalitsin on vain macOS-sovelluksessa";
                ui.horizontal_wrapped(|ui| {
                    let save = ui
                        .add_enabled(picker.is_some(), egui::Button::new("Tallenna huone…"))
                        .on_hover_text("Tallenna tämän kohtauksen lavastus tiedostoon")
                        .on_disabled_hover_text(missing);
                    if save.clicked() {
                        if let Some(path) = picker.and_then(|p| p(Purpose::SaveRoom, "")) {
                            self.save(art, &scene.id, size, &path);
                        }
                    }
                    let import = ui
                        .add_enabled(picker.is_some(), egui::Button::new("Tuo huone…"))
                        .on_hover_text("Korvaa tämän kohtauksen lavastus tallennetulla huoneella")
                        .on_disabled_hover_text(missing);
                    if import.clicked() {
                        if let Some(path) = picker.and_then(|p| p(Purpose::OpenRoom, "")) {
                            self.import(art, scene, size, &path, editor);
                        }
                    }
                });
                if let Some((ok, status)) = &self.status {
                    let color = if *ok {
                        ui.visuals().weak_text_color()
                    } else {
                        ui.visuals().warn_fg_color
                    };
                    ui.colored_label(color, status);
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::set_dressing::{self, place, placed, props};
    use motion_art::background::{self, BackgroundSpec};
    use motion_art::{with_time_of_day, Plane, Point, TimeOfDay};

    const SIZE: (u32, u32) = (1280, 720);

    fn scene(id: &str, camera: &str) -> Scene {
        let source = format!(
            "project: {{title: T, width: 1280, height: 720, fps: 24}}
characters: {{}}

scenes:
  - id: {id}
    duration: 4
    composition:
      camera:
        - {{at: 0, x: 0, y: 0, zoom: 1{camera}}}
    events: []
"
        );
        motion_script::parse(&source).unwrap().scenes.remove(0)
    }

    fn furnish(art: &Document, scene_id: &str, prop: &str, x: f64, plane: Plane) -> Document {
        let prop = props().iter().find(|p| p.id == prop).unwrap();
        place(art, scene_id, prop, Point { x, y: 600.0 }, 200.0, plane)
            .unwrap()
            .0
    }

    /// A background with two props, evening lit, in scene `olohuone`.
    fn dressed() -> Document {
        let art = furnish(
            &Document::default(),
            "olohuone",
            "toimistotuoli",
            300.0,
            Plane::Background,
        );
        let art = furnish(&art, "olohuone", "tyopoyta", 900.0, Plane::Foreground);
        let art = background::build(
            &art,
            "olohuone",
            SIZE,
            &BackgroundSpec::default(),
            |_, _| Err("no items".into()),
        )
        .unwrap();
        with_time_of_day(&art, "olohuone", TimeOfDay::Evening).unwrap()
    }

    /// Everything about a set that decides where it is drawn, ids aside.
    fn placements(art: &Document, scene_id: &str) -> Vec<motion_art::Layer> {
        art.layers
            .iter()
            .filter(|l| l.scene_id == scene_id)
            .map(|l| motion_art::Layer {
                id: String::new(),
                scene_id: String::new(),
                ..l.clone()
            })
            .collect()
    }

    fn props_at(art: &Document, scene_id: &str) -> Vec<(String, motion_art::Rect, Plane)> {
        placed(art, scene_id)
            .into_iter()
            .map(|p| (p.name, p.bounds, p.plane))
            .collect()
    }

    /// Equal placements, allowing the last-digit rounding that saving any
    /// project file does to coordinates.
    fn same_placements(a: &Document, a_scene: &str, b: &Document, b_scene: &str) {
        fn close(a: &serde_json::Value, b: &serde_json::Value) -> bool {
            use serde_json::Value::{Array, Number, Object};
            match (a, b) {
                (Number(a), Number(b)) => (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-9,
                (Array(a), Array(b)) => {
                    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| close(a, b))
                }
                (Object(a), Object(b)) => {
                    a.len() == b.len()
                        && a.iter().all(|(k, a)| b.get(k).is_some_and(|b| close(a, b)))
                }
                (a, b) => a == b,
            }
        }
        let json = |d, s| serde_json::to_value(placements(d, s)).unwrap();
        let (a, b) = (json(a, a_scene), json(b, b_scene));
        assert!(close(&a, &b), "{a}\n{b}");
    }

    #[test]
    fn a_saved_room_lands_in_another_episode_with_the_same_placements() {
        let source = dressed();
        let dir = std::env::temp_dir().join(format!("koeta-room-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("huone.kilsat");
        let mut panel = RoomPanel::default();
        panel.save(&source, "olohuone", SIZE, &path);
        assert_eq!(panel.status, Some((true, "Huone tallennettu.".into())));

        // The other episode already has its own set in the scene (same unit
        // numbers), artwork in another scene, and is set to night.
        let other = furnish(
            &Document::default(),
            "alku",
            "toimistotuoli",
            100.0,
            Plane::Background,
        );
        let other = furnish(&other, "muu", "tyopoyta", 500.0, Plane::Background);
        let other = with_time_of_day(&other, "alku", TimeOfDay::Night).unwrap();
        let mut art = other.clone();
        let mut editor = ArtEditor::default();
        panel.import(&mut art, &scene("alku", ""), SIZE, &path, &mut editor);
        assert!(panel.status.as_ref().unwrap().0, "{:?}", panel.status);

        same_placements(&art, "alku", &source, "olohuone");
        assert!(background::has_background(&art, "alku"));
        assert_eq!(placements(&art, "muu"), placements(&other, "muu"));
        assert_eq!(
            motion_art::scene_time_of_day(&art, "alku"),
            TimeOfDay::Night
        );
        // One undo step holding the document as it was.
        assert_eq!(editor.take_transaction_before(), Some(other));
        assert!(editor.take_transaction_before().is_none());

        // Changing the light moves nothing.
        let before = art.layers.clone();
        for time in TimeOfDay::ALL {
            art = with_time_of_day(&art, "alku", time).unwrap();
            assert_eq!(art.layers, before, "{time:?}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn importing_twice_keeps_ids_unique_and_props_editable() {
        let (bytes, _) = encode_room(&dressed(), "olohuone", SIZE).unwrap();
        let (art, _) = imported(&Document::default(), &scene("a", ""), SIZE, &bytes).unwrap();
        let (art, _) = imported(&art, &scene("b", ""), SIZE, &bytes).unwrap();
        assert_eq!(placements(&art, "a"), placements(&art, "b"));
        let again = imported(&art, &scene("a", ""), SIZE, &bytes).unwrap().0;
        assert_eq!(placements(&again, "a"), placements(&art, "a"));
        assert_eq!(again.layers.len(), art.layers.len());
        let unit = placed(&again, "b")[0].unit.clone();
        let moved = set_dressing::moved(&again, "b", &unit, 10.0, 0.0).unwrap();
        assert_eq!(placements(&moved, "a"), placements(&again, "a"));
        assert!(again
            .layers
            .iter()
            .any(|l| background::parallax_factor(&l.id).is_some()));
    }

    #[test]
    fn attached_and_timed_artwork_stay_behind() {
        let mut art = dressed();
        let count = art.layers.len();
        let mut hat = art.layers[0].clone();
        hat.id = "hattu".into();
        hat.attachment = Some("aino".into());
        let mut flash = art.layers[0].clone();
        flash.id = "valahdys".into();
        flash.active = Some(motion_art::TimeRange {
            start: 0.0,
            end: 1.0,
        });
        art.layers.extend([hat, flash]);
        let (bytes, left_out) = encode_room(&art, "olohuone", SIZE).unwrap();
        assert_eq!(left_out, 2);
        let (room, _) = decode_room(&bytes).unwrap();
        assert_eq!(room.layers.len(), count);
        assert!(room.lights.is_empty(), "time of day is not part of a room");
        // In the receiving scene they are kept, on top of the room.
        let (next, _) = imported(&art, &scene("olohuone", ""), SIZE, &bytes).unwrap();
        assert_eq!(next.layers.len(), count + 2);
        assert_eq!(next.layers[count].id, "hattu");
    }

    #[test]
    fn what_cannot_be_reused_is_refused_without_changes() {
        let (bytes, _) = encode_room(&dressed(), "olohuone", SIZE).unwrap();
        let art = Document::default();
        let error = imported(&art, &scene("a", ""), (1080, 1920), &bytes).unwrap_err();
        assert!(error.contains("1280 × 720") && error.contains("1080 × 1920"));
        let error = imported(&art, &scene("a", ", angle: reverse"), SIZE, &bytes).unwrap_err();
        assert!(error.contains("kuvakulmaa reverse"), "{error}");
        assert!(imported(&art, &scene("a", ""), SIZE, b"{}").is_err());
        assert!(encode_room(&art, "olohuone", SIZE).is_err());
    }

    #[test]
    fn saving_never_replaces_an_episode() {
        let dir = std::env::temp_dir().join(format!("koeta-room-guard-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("jakso.kilsat");
        std::fs::write(&path, b"episode").unwrap();
        let mut panel = RoomPanel::default();
        panel.save(&dressed(), "olohuone", SIZE, &path);
        assert!(!panel.status.as_ref().unwrap().0);
        assert_eq!(std::fs::read(&path).unwrap(), b"episode");
        // An earlier room file may be replaced.
        std::fs::remove_file(&path).unwrap();
        for _ in 0..2 {
            panel.save(&dressed(), "olohuone", SIZE, &path);
            assert!(panel.status.as_ref().unwrap().0, "{:?}", panel.status);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_panel_draws_headlessly() {
        let mut panel = RoomPanel::default();
        let mut editor = ArtEditor::default();
        let mut art = Document::default();
        let scene = scene("a", "");
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                panel.ui(ui, &mut art, &scene, SIZE, None, &mut editor);
            });
        });
        assert!(art.layers.is_empty());
    }
}
