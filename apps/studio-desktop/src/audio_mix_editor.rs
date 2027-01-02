//! Controls for a cue's track, pan and fades and for the scene's mixer settings.
//! Edits stay in the cue draft until it is applied.
use crate::a11y::Named;
use eframe::egui;
use motion_script::{AudioCue, AudioMix, AudioTrack, Ducking, TrackSettings};

fn drag(ui: &mut egui::Ui, name: &str, value: &mut f64) {
    ui.add(egui::DragValue::new(value).speed(0.01)).named(name);
}

/// Extra rows of a cue's two-column grid.
pub fn cue_rows(ui: &mut egui::Ui, cue: &mut AudioCue) {
    ui.label("Raita");
    ui.horizontal(|ui| {
        ui.selectable_value(&mut cue.track, AudioTrack::Effects, "Tehosteet");
        ui.selectable_value(&mut cue.track, AudioTrack::Music, "Musiikki");
    });
    ui.end_row();
    for (label, value) in [
        ("Panorointi (−1 vasen, 1 oikea)", &mut cue.pan),
        ("Häivytys sisään (s)", &mut cue.fade_in),
        ("Häivytys ulos (s)", &mut cue.fade_out),
    ] {
        ui.label(label);
        drag(ui, label, value);
        ui.end_row();
    }
}

pub fn mix_ui(ui: &mut egui::Ui, mix: &mut AudioMix) {
    egui::CollapsingHeader::new("Mikseri").show(ui, |ui| {
        egui::Grid::new("audio_mix_tracks")
            .num_columns(5)
            .show(ui, |ui| {
                for heading in ["Raita", "Voimakkuus", "Panorointi", "Mykistä", "Solo"] {
                    ui.label(heading);
                }
                ui.end_row();
                let tracks: [(&str, &mut TrackSettings); 3] = [
                    ("Dialogi", &mut mix.dialogue),
                    ("Tehosteet", &mut mix.effects),
                    ("Musiikki", &mut mix.music),
                ];
                for (name, track) in tracks {
                    ui.label(name);
                    drag(ui, &format!("{name}: voimakkuus"), &mut track.gain);
                    drag(ui, &format!("{name}: panorointi"), &mut track.pan);
                    ui.checkbox(&mut track.mute, "")
                        .named(format!("{name}: mykistä"));
                    ui.checkbox(&mut track.solo, "")
                        .named(format!("{name}: soolo"));
                    ui.end_row();
                }
            });
        let mut ducked = mix.ducking.is_some();
        if ui
            .checkbox(&mut ducked, "Vaimenna musiikki dialogin ajaksi")
            .changed()
        {
            mix.ducking = ducked.then(Ducking::default);
        }
        if let Some(duck) = &mut mix.ducking {
            egui::Grid::new("audio_mix_ducking")
                .num_columns(2)
                .show(ui, |ui| {
                    for (label, value) in [
                        ("Musiikin taso dialogin alla (0–1)", &mut duck.gain),
                        ("Lasku (s)", &mut duck.attack),
                        ("Palautus (s)", &mut duck.release),
                    ] {
                        ui.label(label);
                        drag(ui, label, value);
                        ui.end_row();
                    }
                });
        }
    });
}

/// Sample-peak readout shown under a waveform.
pub fn peak_label(ui: &mut egui::Ui, peaks: &[motion_audio::WaveformPeak]) {
    let peak = motion_audio::mix::sample_peak(peaks);
    let text = match motion_audio::mix::dbfs(peak) {
        Some(level) => format!(
            "Huipputaso {:.1} dBFS",
            crate::fmt_ui::Num(f64::from(level))
        ),
        None => "Huipputaso: hiljaisuus".into(),
    };
    if peak > 1.0 {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            format!("{text}: yli 0 dBFS, leikkautuu kuuntelussa ja viennissä"),
        );
    } else {
        ui.small(text);
    }
}
