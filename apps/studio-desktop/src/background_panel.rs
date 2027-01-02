//! Background builder panel. The drawing and validation rules live in
//! `motion_art::background`; props come from set dressing. Building or removing
//! a background is one undoable artwork transaction. The choices are UI state:
//! the project stores only the resulting artwork and lights.
use crate::a11y::Named;
use crate::art_editor::Editor as ArtEditor;
use crate::set_dressing;
use eframe::egui;
use motion_art::background::{
    self, BackgroundSpec, Item, ItemPlacement, Palette, Place, MAX_BACKGROUND_ITEMS,
};
use motion_art::{Color, Document, Layer, TimeOfDay};

#[derive(Default)]
pub(crate) struct BackgroundPanel {
    spec: BackgroundSpec,
    prop: usize,
    /// `(ok, message)` of the last build or removal.
    status: Option<(bool, String)>,
}

fn draw_item(item: &Item, at: ItemPlacement) -> Result<Vec<Layer>, String> {
    let prop = set_dressing::props()
        .iter()
        .find(|p| p.id == item.prop)
        .ok_or("tuntematon esine")?;
    let (document, _) = set_dressing::place(
        &Document::default(),
        "item",
        prop,
        at.foot,
        at.height,
        at.plane,
    )?;
    Ok(document.layers)
}

fn built(
    art: &Document,
    scene_id: &str,
    size: (u32, u32),
    spec: &BackgroundSpec,
) -> Result<Document, String> {
    background::build(art, scene_id, size, spec, draw_item).map_err(|e| e.to_string())
}

fn color_row(ui: &mut egui::Ui, label: &str, color: &mut Color) {
    ui.horizontal_wrapped(|ui| {
        let mut rgb = [color.r, color.g, color.b];
        if ui.color_edit_button_srgb(&mut rgb).named(label).changed() {
            [color.r, color.g, color.b] = rgb;
        }
        ui.label(label);
    });
}

impl BackgroundPanel {
    pub(crate) fn ui(
        &mut self,
        ui: &mut egui::Ui,
        art: &mut Document,
        scene_id: &str,
        size: (u32, u32),
        editor: &mut ArtEditor,
    ) {
        egui::CollapsingHeader::new("Taustarakentaja")
            .default_open(false)
            .show(ui, |ui| {
                self.choices_ui(ui);
                ui.separator();
                let exists = background::has_background(art, scene_id);
                let mut result = None;
                ui.horizontal_wrapped(|ui| {
                    let label = if exists {
                        "Rakenna uudelleen"
                    } else {
                        "Rakenna tausta"
                    };
                    if ui.button(label).clicked() {
                        result = Some(built(art, scene_id, size, &self.spec));
                    }
                    let remove = egui::Button::new("Poista tausta");
                    if ui.add_enabled(exists, remove).clicked() {
                        result =
                            Some(background::remove(art, scene_id).map_err(|e| e.to_string()));
                    }
                });
                match result {
                    Some(Ok(next)) => {
                        editor.commit(art, next);
                        self.status = Some(match editor.error.clone() {
                            Some(error) => (false, error),
                            None if background::has_background(art, scene_id) => (
                                true,
                                "Tausta rakennettu kohtaukseen. Kumoa palauttaa edellisen.".into(),
                            ),
                            None => (true, "Tausta poistettu. Kumoa palauttaa sen.".into()),
                        });
                    }
                    Some(Err(error)) => self.status = Some((false, error)),
                    None => {}
                }
                ui.small("Kauko- ja keskikerros liikkuvat kameraa hitaammin ja etukerros nopeammin. Parallaksi näkyy esikatselussa ja viennissä.");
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

    fn choices_ui(&mut self, ui: &mut egui::Ui) {
        let spec = &mut self.spec;
        egui::Grid::new("background-choices")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Paikka");
                egui::ComboBox::from_id_salt("background-place")
                    .selected_text(spec.place.label())
                    .show_ui(ui, |ui| {
                        for place in Place::ALL {
                            ui.selectable_value(&mut spec.place, place, place.label());
                        }
                    })
                    .named("Paikka");
                ui.end_row();
                ui.label("Vuorokaudenaika");
                egui::ComboBox::from_id_salt("background-time")
                    .selected_text(spec.time.label())
                    .show_ui(ui, |ui| {
                        for time in TimeOfDay::ALL {
                            ui.selectable_value(&mut spec.time, time, time.label());
                        }
                    })
                    .named("Vuorokaudenaika");
                ui.end_row();
            });
        ui.label("Kerrokset");
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut spec.planes.sky, "Taivas");
            ui.checkbox(&mut spec.planes.far, "Kauko");
            ui.checkbox(&mut spec.planes.mid, "Keski");
            ui.checkbox(&mut spec.planes.front, "Etu");
        });
        ui.label("Väripaletti");
        ui.horizontal_wrapped(|ui| {
            for (name, palette) in Palette::PRESETS {
                ui.selectable_value(&mut spec.palette, palette, name);
            }
        });
        ui.collapsing("Värit", |ui| {
            let p = &mut spec.palette;
            color_row(ui, "Taivas tai seinä", &mut p.sky);
            color_row(ui, "Valo", &mut p.light);
            color_row(ui, "Kauko", &mut p.far);
            color_row(ui, "Keski", &mut p.mid);
            color_row(ui, "Maa", &mut p.ground);
            color_row(ui, "Etu", &mut p.front);
            color_row(ui, "Korostus", &mut p.accent);
        });
        let props = set_dressing::props();
        ui.label("Esineet");
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("background-prop")
                .selected_text(props.get(self.prop).map_or("", |p| p.name))
                .show_ui(ui, |ui| {
                    for (index, prop) in props.iter().enumerate() {
                        ui.selectable_value(&mut self.prop, index, prop.name);
                    }
                })
                .named("Lisättävä esine");
            let room = spec.items.len() < MAX_BACKGROUND_ITEMS;
            let add = egui::Button::new("Lisää esine");
            if ui.add_enabled(room, add).clicked() {
                if let Some(prop) = props.get(self.prop) {
                    spec.items.push(Item {
                        prop: prop.id.to_owned(),
                        x: 0.2,
                        height: 0.35,
                        front: false,
                    });
                }
            }
        });
        let mut removed = None;
        for (index, item) in spec.items.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                let name = props.iter().find(|p| p.id == item.prop).map(|p| p.name);
                ui.label(name.unwrap_or(&item.prop));
                ui.add(
                    egui::DragValue::new(&mut item.x)
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .prefix("x "),
                )
                .named(format!("{}: vaakasijainti", name.unwrap_or(&item.prop)));
                ui.add(
                    egui::DragValue::new(&mut item.height)
                        .range(0.02..=1.5)
                        .speed(0.01)
                        .prefix("koko "),
                )
                .named(format!("{}: koko", name.unwrap_or(&item.prop)));
                ui.checkbox(&mut item.front, "Edessä");
                if ui.button("Poista").clicked() {
                    removed = Some(index);
                }
            });
        }
        if let Some(index) = removed {
            spec.items.remove(index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_prop(prop: &str) -> BackgroundSpec {
        BackgroundSpec {
            items: vec![Item {
                prop: prop.to_owned(),
                x: 0.5,
                height: 0.4,
                front: false,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn every_stage_prop_can_stand_in_a_background() {
        for prop in set_dressing::props() {
            built(&Document::default(), "s", (1280, 720), &with_prop(prop.id))
                .unwrap_or_else(|e| panic!("{}: {e}", prop.id));
        }
    }

    #[test]
    fn building_or_removing_a_background_marks_the_project_changed() {
        let mut studio = crate::Studio::default();
        studio.validate();
        assert!(studio.script.is_some(), "{}", studio.status);
        studio.project_document =
            Some(motion_project::ProjectDocument::new(studio.source.clone()).unwrap());
        studio.mark_saved();
        assert!(!studio.has_unsaved_changes());
        let scene = studio.script.as_ref().unwrap().scenes[0].id.clone();
        // The panel's own code path: build, commit through the editor, record.
        let spec = BackgroundSpec::default();
        let document = studio.project_document.as_mut().unwrap();
        let next = built(&document.art, &scene, (1280, 720), &spec).unwrap();
        studio.art_editor.commit(&mut document.art, next);
        studio.record_art_transaction();
        assert!(background::has_background(
            &studio.project_document.as_ref().unwrap().art,
            &scene
        ));
        assert!(studio.has_unsaved_changes());
        assert!(studio.history.can_undo());
        // Saving clears it; removing the background is a change again.
        studio.mark_saved();
        assert!(!studio.has_unsaved_changes());
        let document = studio.project_document.as_mut().unwrap();
        let next = background::remove(&document.art, &scene).unwrap();
        studio.art_editor.commit(&mut document.art, next);
        studio.record_art_transaction();
        assert!(studio.has_unsaved_changes());
    }

    #[test]
    fn an_unknown_prop_is_reported() {
        let spec = with_prop("olematon");
        let error = built(&Document::default(), "s", (1280, 720), &spec).unwrap_err();
        assert!(error.contains("olematon") && error.contains("tuntematon esine"));
    }
}
