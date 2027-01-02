//! Detached composition controls; Apply is validated as one screenplay edit.
use crate::a11y::Named;
use eframe::egui;
use motion_script::{
    camera_preset_keys, BackgroundKey, CameraKey, CameraPreset, Composition, Layer, Transition,
};

pub fn ui(
    ui: &mut egui::Ui,
    value: &mut Composition,
    actors: &[String],
    duration: f64,
    is_last_scene: bool,
) {
    outgoing_transition_ui(ui, &mut value.transition, is_last_scene);
    ui.separator();
    ui.label("Taustaväri (#RRGGBB)");
    ui.add(crate::a11y::line(&mut value.background_color).char_limit(7))
        .named("Taustaväri (#RRGGBB)");
    ui.separator();
    ui.label("Ajoitetut taustavärit");
    ui.small("Perusväri näkyy ennen ensimmäistä avainruutua. Väri vaihtuu avainruudun hetkellä ja säilyy seuraavaan.");
    let mut remove_background = None;
    for (index, key) in value.background_keys.iter_mut().enumerate() {
        ui.push_id(("background", index), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Avainruutu {} · sekuntia", index + 1));
                ui.add(egui::DragValue::new(&mut key.at).speed(0.1))
                    .named(format!("Avainruutu {}: aika (s)", index + 1));
                if ui.button("Poista avainruutu").clicked() {
                    remove_background = Some(index);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Väri");
                ui.add(
                    crate::a11y::line(&mut key.color)
                        .char_limit(7)
                        .desired_width(85.0),
                )
                .named("Väri");
                if let Ok(color) = egui::Color32::from_hex(&key.color) {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 2.0, color);
                }
            });
        });
    }
    if let Some(index) = remove_background {
        value.background_keys.remove(index);
    }
    // Do not create duplicate times when the last key is already at scene end.
    let next_at = value.background_keys.last().map_or(Some(0.0), |key| {
        if key.at.is_finite() && key.at < duration {
            let candidate = (key.at + 1.0).min(duration);
            (candidate > key.at).then_some(candidate)
        } else {
            None
        }
    });
    let clicked = ui
        .add_enabled(
            value.background_keys.len() < 4096 && next_at.is_some(),
            egui::Button::new("Lisää taustavärin avainruutu"),
        )
        .clicked();
    if let (true, Some(at)) = (clicked, next_at) {
        let color = value
            .background_keys
            .last()
            .map(|key| key.color.clone())
            .unwrap_or_else(|| value.background_color.clone());
        value.background_keys.push(BackgroundKey { at, color });
    }
    ui.small("Käytä #RRGGBB-värejä ja erillisiä, kasvavia aikoja välillä 0–kohtauksen kesto. Käytä asetuksia tallentaa taustamuutokset yhdessä; Kumoa palauttaa edellisen käsikirjoituksen.");
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.label("Häivytys sisään / ulos (sekuntia)");
        ui.add(egui::DragValue::new(&mut value.fade_in).speed(0.1))
            .named("Häivytys sisään (s)");
        ui.add(egui::DragValue::new(&mut value.fade_out).speed(0.1))
            .named("Häivytys ulos (s)");
    });
    if value.camera_lock {
        ui.small(crate::camera_framing::LOCKED);
    }
    ui.add_enabled_ui(!value.camera_lock, |ui| {
        camera_presets_ui(ui, value, duration);
        ui.small(
            "Kamerasiirrot ovat pikseleitä keskipisteestä. Avainruutujen ajat ovat sekunteja.",
        );
        let mut remove = None;
        for (index, key) in value.camera.iter_mut().enumerate() {
            ui.push_id(index, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Aika");
                    ui.add(egui::DragValue::new(&mut key.at).speed(0.1))
                        .named("Aika");
                    if ui.button("Poista avainruutu").clicked() {
                        remove = Some(index);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("X");
                    ui.add(egui::DragValue::new(&mut key.x)).named("X");
                    ui.label("Y");
                    ui.add(egui::DragValue::new(&mut key.y)).named("Y");
                    ui.label("Lähennys");
                    ui.add(egui::DragValue::new(&mut key.zoom).speed(0.05))
                        .named("Lähennys");
                });
                let current = key.angle().to_string();
                egui::ComboBox::from_label("Kuvakulma")
                    .selected_text(angle_label(&current))
                    .show_ui(ui, |ui| {
                        for name in motion_scene::CAMERA_ANGLES {
                            if ui
                                .selectable_label(current == name, angle_label(name))
                                .clicked()
                            {
                                key.angle = (name != "front").then(|| name.to_string());
                            }
                        }
                    });
            });
        }
        if let Some(index) = remove {
            value.camera.remove(index);
        }
        if value.camera.len() < 1024 && ui.button("Lisää kameran avainruutu").clicked() {
            let at = value
                .camera
                .last()
                .map(|k| (k.at + 1.0).min(duration))
                .unwrap_or(0.0);
            value.camera.push(CameraKey {
                at,
                x: 0.0,
                y: 0.0,
                zoom: 1.0,
                angle: None,
            });
        }
    });
    ui.small("Avainruutujen aikojen pitää olla erillisiä ja kasvavia. Muuta järjestystä muokkaamalla aikoja ennen käyttämistä.");
    for actor in actors {
        let mut layer = value.layers.get(actor).cloned().unwrap_or(Layer {
            z: 0,
            visible: true,
        });
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            changed |= ui.checkbox(&mut layer.visible, actor).changed();
            ui.label("Taso");
            changed |= ui
                .add(egui::DragValue::new(&mut layer.z))
                .named(format!("{actor}: taso"))
                .changed();
        });
        if changed {
            value.layers.insert(actor.clone(), layer);
        }
    }
}

fn outgoing_transition_ui(ui: &mut egui::Ui, transition: &mut Transition, is_last_scene: bool) {
    ui.label("Siirtymä seuraavaan kohtaukseen");
    let crossfade = matches!(transition, Transition::Crossfade { .. });
    ui.horizontal_wrapped(|ui| {
        if ui.selectable_label(!crossfade, "Leikkaus").clicked() {
            *transition = Transition::Cut;
        }
        if ui
            .add_enabled(
                !is_last_scene,
                egui::Button::new("Ristihäivytys").selected(crossfade),
            )
            .clicked()
            && !crossfade
        {
            *transition = Transition::Crossfade { duration: 0.5 };
        }
    });
    if let Transition::Crossfade { duration } = transition {
        ui.horizontal_wrapped(|ui| {
            ui.label("Limitys (sekuntia)");
            ui.add(egui::DragValue::new(duration).speed(0.05))
                .named("Limitys (sekuntia)");
        });
    }
    if is_last_scene {
        ui.small("Viimeisessä kohtauksessa käytetään Leikkaus-siirtymää. Viimeisen kohtauksen ristihäivytystä ei voi ottaa käyttöön.");
    } else {
        ui.small("Ristihäivytys limittää kohtauksen lopun seuraavan alkuun. Keston pitää olla positiivinen ja kumpaakin kohtausta lyhyempi. Saapuva ja lähtevä limitys eivät saa osua päällekkäin.");
    }
    ui.small("Siirtymät näkyvät koko projektin esikatselussa ja PNG-/MP4-koosteviennissä. Valitun kohtauksen esikatselu ja vienti käsittävät vain kyseisen kohtauksen.");
}

/// Edits only the detached composition. The existing Apply settings action owns
/// validation and the single source/history transaction.
fn camera_presets_ui(ui: &mut egui::Ui, value: &mut Composition, duration: f64) {
    let replacing = !value.camera.is_empty();
    ui.collapsing("Kameraliikkeiden esiasetukset", |ui| {
        ui.small("Koko kohtauksen tasainen liike: lähennys 1–1,25 tai kameran keskipisteen siirto 100 pikseliä. Avainruutuja voi muokata alla.");
        if replacing {
            ui.small("Painikkeet korvaavat luonnoksen KAIKKI kameran avainruudut. Muut kohtausasetukset säilyvät. Käytä asetuksia tallentaa muutoksen; Kumoa palauttaa edellisen käsikirjoituksen.");
        } else {
            ui.small("Valitse esiasetus ja tallenna se muiden kohtausasetusten kanssa painamalla Käytä asetuksia.");
        }
        ui.horizontal_wrapped(|ui| {
            for (label, preset) in [
                ("Lähennä", CameraPreset::PushIn),
                ("Loitonna", CameraPreset::PullOut),
                ("Siirrä vasemmalle", CameraPreset::PanLeft),
                ("Siirrä oikealle", CameraPreset::PanRight),
            ] {
                let label = if replacing {
                    format!("Korvaa avainruudut: {label}")
                } else {
                    label.into()
                };
                let clicked = ui
                    .add_enabled(
                        duration.is_finite() && duration > 0.0,
                        egui::Button::new(label),
                    )
                    .clicked();
                if let (true, Ok(keys)) = (clicked, camera_preset_keys(preset, duration)) {
                    value.camera = keys;
                }
            }
        });
    });
}

/// Finnish label for a screenplay camera angle.
pub(crate) fn angle_label(name: &str) -> &str {
    match name {
        "front" => "Edestä (piirretty puoli)",
        "reverse" => "Vastakuva (toinen puoli)",
        "high" => "Yläkulma",
        "low" => "Alakulma",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drawing_controls_does_not_create_layer_overrides() {
        let mut value = Composition::default();
        let before = serde_json::to_value(&value).unwrap();
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |panel| {
                ui(panel, &mut value, &["EMMA".into()], 5.0, true);
            });
        });
        assert_eq!(serde_json::to_value(&value).unwrap(), before);
    }
}
