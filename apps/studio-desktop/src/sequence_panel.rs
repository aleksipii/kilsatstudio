//! Native sequence controls. Expensive work belongs to the bounded worker.
use crate::a11y::Named;
use crate::{
    playback,
    sequence_worker::{self, ExportFormat, Task, Update},
};
use eframe::egui;
use motion_tts::CancellationToken;
use std::{sync::Arc, time::Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExportChoice {
    Png,
    Svg,
    Mp4,
    StreamingMp4,
    Storyboard,
    Animatic,
    Gif,
    WebM,
}

fn export_request(
    choice: ExportChoice,
    destination: &str,
    ffmpeg: &str,
    title: &str,
    production: &motion_project::ProductionDocument,
) -> Result<(std::path::PathBuf, ExportFormat), String> {
    let destination = std::path::PathBuf::from(destination.trim());
    if !destination.is_absolute() {
        return Err("Anna uuden tuloskansion koko polku.".into());
    }
    let format = match choice {
        ExportChoice::Png => ExportFormat::Png,
        ExportChoice::Svg => ExportFormat::Svg,
        ExportChoice::Storyboard => ExportFormat::Storyboard {
            title: title.to_string(),
            production: production.clone(),
        },
        ExportChoice::Mp4
        | ExportChoice::StreamingMp4
        | ExportChoice::Animatic
        | ExportChoice::Gif
        | ExportChoice::WebM => {
            let ffmpeg = std::path::PathBuf::from(ffmpeg.trim());
            if !ffmpeg.is_absolute() {
                return Err(
                    "Anna paikallisen FFmpeg-ohjelman koko polku MP4-vientiä varten.".into(),
                );
            }
            match choice {
                ExportChoice::StreamingMp4 => ExportFormat::StreamingMp4 { ffmpeg },
                ExportChoice::Animatic => ExportFormat::Animatic { ffmpeg },
                ExportChoice::Gif => ExportFormat::Animated {
                    ffmpeg,
                    format: motion_export::AnimatedFormat::Gif,
                },
                ExportChoice::WebM => ExportFormat::Animated {
                    ffmpeg,
                    format: motion_export::AnimatedFormat::WebM,
                },
                _ => ExportFormat::Mp4 { ffmpeg },
            }
        }
    };
    Ok((destination, format))
}

pub struct Panel {
    worker: sequence_worker::Worker,
    generation: u64,
    source: String,
    prepared: Option<Arc<sequence_worker::Prepared>>,
    cancel: Option<CancellationToken>,
    frame_cancel: Option<CancellationToken>,
    frame_pending: bool,
    worker_pending: bool,
    desired: u64,
    shown: Option<u64>,
    failed_frame: Option<u64>,
    play_started: bool,
    prepare_requested: bool,
    texture: Option<egui::TextureHandle>,
    player: Option<playback::Playback>,
    playing: bool,
    silent: bool,
    tick: Instant,
    fraction: f64,
    busy: bool,
    status: String,
    destination: String,
    ffmpeg: String,
    /// Basic use: no path fields; exports go to new folders under `auto_parent`.
    automatic: bool,
    auto_parent: Option<std::path::PathBuf>,
    export_choice: ExportChoice,
    captions: motion_script::CaptionMode,
    /// Shot statuses for the storyboard sheet; owned by the studio.
    production: motion_project::ProductionDocument,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            worker: sequence_worker::Worker::new(),
            generation: 0,
            source: String::new(),
            prepared: None,
            cancel: None,
            frame_cancel: None,
            frame_pending: false,
            worker_pending: false,
            desired: 0,
            shown: None,
            failed_frame: None,
            play_started: false,
            prepare_requested: false,
            texture: None,
            player: None,
            playing: false,
            silent: false,
            tick: Instant::now(),
            fraction: 0.0,
            busy: false,
            status: "Valmistele projektin ääni ennen toistoa tai vientiä.".into(),
            destination: String::new(),
            ffmpeg: String::new(),
            automatic: false,
            auto_parent: None,
            export_choice: ExportChoice::Png,
            captions: motion_script::CaptionMode::default(),
            production: Default::default(),
        }
    }
}
impl Panel {
    /// Use the FFmpeg shipped with the app unless the user already chose one.
    pub fn use_default_ffmpeg(&mut self, ffmpeg: &std::path::Path) {
        if self.ffmpeg.trim().is_empty() {
            self.ffmpeg = ffmpeg.to_string_lossy().into_owned();
        }
    }

    pub fn set_automatic_paths(&mut self, automatic: bool, parent: Option<std::path::PathBuf>) {
        self.automatic = automatic;
        self.auto_parent = parent;
    }

    /// The typed folder, or in basic use a new one.
    fn export_folder(&self) -> Result<String, String> {
        if !self.automatic {
            return Ok(self.destination.clone());
        }
        let parent = self
            .auto_parent
            .as_ref()
            .ok_or("Vientikansiota ei ole käytettävissä.")?;
        std::fs::create_dir_all(parent).map_err(|e| {
            format!(
                "Viennit-kansiota ei voitu luoda: {}",
                crate::file_dialog::io_error(&e)
            )
        })?;
        Ok(crate::projects::unused_path(parent, "Koko jakso")?
            .to_string_lossy()
            .into_owned())
    }

    /// The prepared project, while it still matches the document.
    pub fn prepared(&self) -> Option<Arc<sequence_worker::Prepared>> {
        self.prepared.clone()
    }

    pub fn stop_transport(&mut self) {
        self.playing = false;
        if let Some(player) = self.player.take() {
            let _ = player.stop();
        }
    }
    pub fn take_prepare_requested(&mut self) -> bool {
        std::mem::take(&mut self.prepare_requested)
    }
    /// Called only after the explicit Prepare action, so cloning the project is lazy.
    pub fn start_prepare(&mut self, mut request: sequence_worker::PrepareRequest) -> bool {
        request.generation = self.generation;
        self.cancel = Some(request.cancel.clone());
        match self.worker.submit(Task::Prepare(Box::new(request))) {
            Ok(()) => {
                self.worker_pending = true;
                self.stop_transport();
                self.busy = true;
                self.prepared = None;
                self.texture = None;
                self.shown = None;
                self.failed_frame = None;
                true
            }
            Err(error) => {
                self.status = format!("Kohtauskoosteen valmistelu: {error}");
                self.cancel = None;
                false
            }
        }
    }
    /// Apply the user-level caption choice to the sequence preview and to later
    /// exports. A changed choice discards the shown frame and any outstanding
    /// frame so a stale-mode raster is never displayed.
    /// The shot statuses the storyboard sheet shows.
    pub fn set_production(&mut self, production: &motion_project::ProductionDocument) {
        if self.production != *production {
            self.production = production.clone();
        }
    }
    pub fn set_caption_mode(&mut self, mode: motion_script::CaptionMode) {
        if self.captions == mode {
            return;
        }
        self.captions = mode;
        if self.prepared.is_some() && !self.busy {
            self.seek(self.desired);
        } else {
            self.texture = None;
            self.shown = None;
            self.failed_frame = None;
        }
    }
    pub fn take_play_started(&mut self) -> bool {
        std::mem::take(&mut self.play_started)
    }
    fn raster_sample(&self) -> Option<u64> {
        raster_sample(
            self.desired,
            self.prepared.as_ref()?.timeline.total_samples(),
        )
    }
    fn needs_frame(&self, sample: u64) -> bool {
        !self.busy
            && !self.frame_pending
            && !self.worker_pending
            && self.shown != Some(sample)
            && self.failed_frame != Some(sample)
    }
    fn needs_repaint(&self) -> bool {
        self.busy || self.worker_pending || self.frame_pending || self.playing
    }
    pub fn busy(&self) -> bool {
        self.busy
    }
    pub fn invalidate(&mut self, source: String) {
        if self.source == source {
            return;
        }
        self.source = source;
        self.generation = self.generation.wrapping_add(1);
        if let Some(cancel) = self.cancel.take() {
            cancel.cancel();
        }
        if let Some(cancel) = self.frame_cancel.take() {
            cancel.cancel();
        }
        if let Some(player) = self.player.take() {
            let _ = player.stop();
        }
        self.prepared = None;
        self.texture = None;
        self.shown = None;
        self.failed_frame = None;
        self.playing = false;
        self.busy = false;
        self.frame_pending = false;
        self.desired = 0;
        self.status =
            "Projekti muuttui. Valmistele ääni uudelleen ennen toistoa tai vientiä.".into();
    }
    fn seek(&mut self, frame: u64) {
        self.generation = self.generation.wrapping_add(1);
        if let Some(cancel) = self.frame_cancel.take() {
            cancel.cancel();
        }
        self.frame_pending = false;
        self.desired = frame;
        self.texture = None;
        self.shown = None;
        self.failed_frame = None;
        self.tick = Instant::now();
        self.fraction = 0.0;
        if let Some(player) = self.player.take() {
            let _ = player.stop();
        }
        if self.playing && !self.silent {
            if let Some(prepared) = &self.prepared {
                match playback::Playback::new().and_then(|player| {
                    player.play(Arc::clone(&prepared.audio), frame)?;
                    Ok(player)
                }) {
                    Ok(player) => self.player = Some(player),
                    Err(error) => {
                        self.silent = true;
                        self.status = format!("Kuvatoisto jatkuu ilman ääntä: {error}");
                    }
                }
            }
        }
    }
    pub fn tick(&mut self, ctx: &egui::Context) {
        while let Some(update) = self.worker.poll() {
            if matches!(
                &update,
                Update::Prepared { .. } | Update::Frame { .. } | Update::Exported { .. }
            ) {
                self.worker_pending = false;
            }
            match update {
                Update::PrepareProgress {
                    generation,
                    completed,
                    total,
                } if generation == self.generation => {
                    self.status = format!("Valmistellaan kohtausta {completed}/{total}")
                }
                Update::Prepared { generation, result } if generation == self.generation => {
                    self.busy = false;
                    self.cancel = None;
                    match result {
                        Ok(prepared) => {
                            self.prepared = Some(prepared);
                            self.status =
                                "Kohtauskooste valmisteltu. Kuva ja ääni käyttävät yhteistä 24 kHz:n näytekelloa.".into();
                            self.desired = 0;
                        }
                        Err(error) => self.status = format!("Kohtauskoosteen valmistelu: {error}"),
                    }
                }
                Update::Frame {
                    generation,
                    sample_frame,
                    result,
                } if generation == self.generation => {
                    self.frame_pending = false;
                    self.frame_cancel = None;
                    if Some(sample_frame) == self.raster_sample() || self.playing {
                        match result {
                            Ok(frame) => {
                                self.texture = Some(ctx.load_texture(
                                    "project-sequence-frame",
                                    egui::ColorImage::from_rgba_unmultiplied(
                                        [frame.width as usize, frame.height as usize],
                                        &frame.rgba,
                                    ),
                                    egui::TextureOptions::LINEAR,
                                ));
                                self.shown = Some(sample_frame);
                            }
                            Err(error) => {
                                self.failed_frame = Some(sample_frame);
                                self.status = format!("Kohtauskoosteen esikatselu: {error}");
                            }
                        }
                    }
                }
                Update::ExportProgress {
                    generation,
                    progress,
                } if generation == self.generation => {
                    self.status = format!(
                        "Viedään kuvaruutuja {}/{}",
                        progress.completed_frames, progress.total_frames
                    )
                }
                Update::Exported { generation, result } if generation == self.generation => {
                    self.busy = false;
                    self.cancel = None;
                    self.status = match result {
                        Ok(report) => format!(
                            "Viety {} kuvaruutua kansioon {}",
                            report.frame_count,
                            if self.automatic {
                                crate::projects::file_name(&report.output_directory)
                            } else {
                                report.output_directory.display().to_string()
                            }
                        ),
                        Err(error) => format!("Kohtauskoosteen vienti: {error}"),
                    };
                }
                _ => {}
            }
        }
        if self.playing {
            let end = self
                .prepared
                .as_ref()
                .map(|p| p.timeline.total_samples())
                .unwrap_or(0);
            if !self.silent {
                if let Some(player) = &self.player {
                    let state = player.snapshot();
                    if let Some(error) = state.error {
                        self.silent = true;
                        self.status = format!("Kuvatoisto jatkuu ilman ääntä: {error}");
                        self.tick = Instant::now();
                    } else if state.loaded {
                        self.desired = state.position_frame.min(end);
                        self.playing = !state.finished;
                    }
                }
            }
            if self.silent {
                let now = Instant::now();
                let frames = now.duration_since(self.tick).as_secs_f64() * 24000.0 + self.fraction;
                self.tick = now;
                self.fraction = frames.fract();
                self.desired = self.desired.saturating_add(frames as u64).min(end);
                self.playing = self.desired < end;
            }
        }
        if let Some(sample_frame) = self
            .raster_sample()
            .filter(|sample| self.needs_frame(*sample))
        {
            if let Some(prepared) = &self.prepared {
                let cancel = CancellationToken::new();
                if self
                    .worker
                    .submit(Task::Frame {
                        generation: self.generation,
                        sample_frame,
                        prepared: Arc::clone(prepared),
                        captions: self.captions,
                        cancel: cancel.clone(),
                    })
                    .is_ok()
                {
                    self.worker_pending = true;
                    self.frame_pending = true;
                    self.frame_cancel = Some(cancel);
                }
            }
        }
        if self.needs_repaint() {
            ctx.request_repaint_after(std::time::Duration::from_millis(25));
        }
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, locked: bool, can_prepare: bool) -> bool {
        let mut started = false;
        ui.collapsing("Koko projekti / kohtauskooste", |ui| {
            ui.label("Valmistelu käyttää valittua paikallista puheääntä tai tuotuja WAV-äänitteitä. Mallia ei ladata automaattisesti.");
            if ui
                .add_enabled(
                    !locked
                        && !self.busy
                        && !self.worker_pending
                        && !self.frame_pending
                        && can_prepare,
                    egui::Button::new("Valmistele koko projekti"),
                )
                .clicked()
            {
                self.prepare_requested = true;
            }
            if self.busy && ui.button("Peruuta kohtauskoosteen työ").clicked() {
                if let Some(cancel) = &self.cancel {
                    cancel.cancel();
                }
            }
            ui.label(&self.status);
            if let Some(prepared) = self.prepared.clone() {
                ui.label("Huulisynkan ajoitus · laatua ei ole mitattu");
                for (id, status) in &prepared.alignment_statuses {
                    ui.label(format!("Repliikki {id}: {}", crate::alignment_status_text(*status)));
                }
                let end = prepared.timeline.total_samples();
                crate::waveform(ui, &prepared.peaks, self.desired as f64 / end.max(1) as f64);
                ui.add_enabled_ui(!locked && !self.busy, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .button(if self.playing { "Tauko" } else { "Toista" })
                            .clicked()
                        {
                            if self.playing {
                                if let Some(player) = &self.player {
                                    let _ = player.pause();
                                }
                                self.playing = false;
                            } else {
                                if self.desired >= end {
                                    self.seek(0);
                                }
                                self.tick = Instant::now();
                                self.playing = true;
                                self.play_started = true;
                                match playback::Playback::new().and_then(|player| {
                                    player.play(Arc::clone(&prepared.audio), self.desired)?;
                                    Ok(player)
                                }) {
                                    Ok(player) => {
                                        self.player = Some(player);
                                        self.silent = false;
                                    }
                                    Err(error) => {
                                        self.player = None;
                                        self.silent = true;
                                        self.status = format!("Kuvatoisto jatkuu ilman ääntä: {error}");
                                    }
                                }
                            }
                        }
                        if ui.button("Alkuun").clicked() {
                            self.seek(0);
                        }
                    });
                    let mut sample = self.desired;
                    if sample_slider(ui, &mut sample, end).changed() {
                        self.seek(sample);
                    }
                    ui.label(format!(
                        "{:.3} / {:.3} s",
                        crate::fmt_ui::Num(self.desired as f64 / 24000.0),
                        crate::fmt_ui::Num(end as f64 / 24000.0)
                    ));
                    if self.automatic {
                        ui.weak("Vienti tallentuu uuteen kansioon projektin Viennit-kansiossa.");
                    } else {
                        ui.label("Uuden tuloskansion koko polku");
                        ui.add(crate::a11y::line(&mut self.destination)).named("Uuden tuloskansion koko polku");
                    }
                    format_choice_ui(ui, &mut self.export_choice);
                    match self.export_choice {
                        ExportChoice::Storyboard => {
                            ui.weak("Yksi paneeli otosta kohden: kuva, kuvakoko, repliikit, toiminta, tila ja muistiinpano. Avaa storyboard.html selaimessa; tulostus vaakasuuntaan A4:lle.");
                        }
                        ExportChoice::Animatic => {
                            ui.weak("Jokainen otos näytetään paneelikuvana koko kestonsa ajan oikean äänen kanssa. Puolikas koko (1920×1080 › 960×540), enintään 10 min.");
                        }
                        ExportChoice::Gif => {
                            ui.weak("Animoitu GIF ilman ääntä. Ruutuviiveet pyöristyvät sadasosasekunteihin, joten 24 fps ei toistu täsmälleen. Tiedostot ovat isoja pitkillä jaksoilla.");
                        }
                        ExportChoice::WebM => {
                            ui.weak("WebM vaatii FFmpegin, jossa on libvpx-vp9 ja libopus. Sovelluksen mukana tuleva FFmpeg sisältää ne.");
                        }
                        _ => {}
                    }
                    if self.export_choice==ExportChoice::StreamingMp4 {ui.weak(format!("{}; tämä ei mittaa puheen valmistelua.", crate::studio_help::streaming_summary()));}
                    if matches!(self.export_choice,ExportChoice::Mp4|ExportChoice::StreamingMp4|ExportChoice::Animatic|ExportChoice::Gif|ExportChoice::WebM) {
                        if !self.automatic {
                            ui.label("Paikallisen FFmpeg-ohjelman koko polku");
                            ui.add(crate::a11y::line(&mut self.ffmpeg)).named("Paikallisen FFmpeg-ohjelman koko polku");
                        } else if self.ffmpeg.trim().is_empty() {
                            ui.weak("Videokooderia (FFmpeg) ei löytynyt. Valitse se yllä Vie video -kohdassa tai valitse PNG tai SVG.");
                        }
                    }
                    let size_problem = matches!(
                        self.export_choice,
                        ExportChoice::Mp4 | ExportChoice::StreamingMp4 | ExportChoice::Animatic
                    )
                    .then(|| {
                        let project = &prepared.script.project;
                        crate::scene_settings::mp4_size_error(project.width, project.height)
                    })
                    .flatten();
                    if let Some(problem) = &size_problem {
                        ui.colored_label(ui.visuals().warn_fg_color, problem);
                    }
                    if ui
                        .add_enabled(
                            !self.frame_pending && !self.worker_pending && size_problem.is_none(),
                            egui::Button::new("Vie koko projekti"),
                        )
                        .clicked()
                    {
                        match self.export_folder().and_then(|folder| {
                            export_request(
                                self.export_choice,
                                &folder,
                                &self.ffmpeg,
                                &prepared.script.project.title,
                                &self.production,
                            )
                        }) {
                            Err(error) => self.status = error,
                            Ok((destination, format)) => {
                                if let Some(player) = &self.player {
                                    let _ = player.stop();
                                }
                                self.playing = false;
                                let cancel = CancellationToken::new();
                                match self.worker.submit(Task::Export {
                                    generation: self.generation,
                                    prepared: Arc::clone(&prepared),
                                    destination,
                                    format,
                                    captions: self.captions,
                                    cancel: cancel.clone(),
                                }) {
                                    Ok(()) => {
                                        self.worker_pending = true;
                                        self.cancel = Some(cancel);
                                        self.busy = true;
                                        started = true;
                                    }
                                    Err(error) => self.status = format!("Kohtauskoosteen vienti: {error}"),
                                }
                            }
                        }
                    }
                });
            }
            if let Some(texture) = &self.texture {
                let size = texture.size_vec2();
                let scale = (ui.available_width() / size.x).min(1.0);
                ui.image((texture.id(), size * scale));
            } else if self.prepared.is_some() {
                ui.label("Piirretään nykyistä kohtaa…");
            }
        });
        started
    }
}

/// Playback position. The caption is above the slider so that the row fits the
/// default panel width.
fn sample_slider(ui: &mut egui::Ui, sample: &mut u64, end: u64) -> egui::Response {
    ui.label("Kohtauskoosteen näyte / 24 kHz");
    ui.add(egui::Slider::new(sample, 0..=end))
        .named("Kohtauskoosteen näyte / 24 kHz")
}

/// The whole-project export formats; rows wrap inside a narrow panel.
fn format_choice_ui(ui: &mut egui::Ui, choice: &mut ExportChoice) {
    ui.label("Tiedostomuoto");
    ui.horizontal_wrapped(|ui| {
        for (value, label) in [
            (ExportChoice::Png, "PNG + WAV"),
            (ExportChoice::Svg, "SVG + WAV"),
            (ExportChoice::Mp4, "MP4 + WAV"),
            (ExportChoice::StreamingMp4, "MP4 Full HD · suoratoisto"),
            (ExportChoice::Gif, "GIF (ei ääntä)"),
            (ExportChoice::WebM, "WebM (VP9 + Opus)"),
            (ExportChoice::Storyboard, "Kuvakäsikirjoitus (HTML)"),
            (ExportChoice::Animatic, "Animatiikki (MP4)"),
        ] {
            ui.selectable_value(choice, value, label);
        }
    });
}

fn raster_sample(desired: u64, total: u64) -> Option<u64> {
    total.checked_sub(1).map(|last| desired.min(last))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn req(
        choice: ExportChoice,
        destination: &str,
        ffmpeg: &str,
    ) -> Result<(std::path::PathBuf, ExportFormat), String> {
        export_request(
            choice,
            destination,
            ffmpeg,
            "Kahvitauko",
            &Default::default(),
        )
    }
    #[test]
    fn storyboards_need_no_ffmpeg_and_animatics_do() {
        let output = std::env::temp_dir().join("storyboard-format-choice-test");
        let output = output.to_str().unwrap();
        assert!(matches!(
            req(ExportChoice::Storyboard, output, ""),
            Ok((_, ExportFormat::Storyboard { title, .. })) if title == "Kahvitauko"
        ));
        assert!(req(ExportChoice::Animatic, output, "").is_err());
        assert!(req(ExportChoice::Storyboard, "relative", "").is_err());
        let executable = std::env::temp_dir().join("never-execute-ffmpeg");
        assert!(matches!(
            req(ExportChoice::Animatic, output, executable.to_str().unwrap()),
            Ok((_, ExportFormat::Animatic { ffmpeg })) if ffmpeg == executable
        ));
    }
    #[test]
    fn gif_and_webm_need_an_absolute_ffmpeg_path_and_map_to_their_format() {
        let output = std::env::temp_dir().join("animated-format-choice-test");
        let output = output.to_str().unwrap();
        assert!(req(ExportChoice::Gif, output, "").is_err());
        assert!(req(ExportChoice::WebM, output, "relative/ffmpeg").is_err());
        let executable = std::env::temp_dir().join("never-execute-ffmpeg");
        let path = executable.to_str().unwrap();
        assert!(matches!(
            req(ExportChoice::Gif, output, path),
            Ok((
                _,
                ExportFormat::Animated {
                    format: motion_export::AnimatedFormat::Gif,
                    ..
                }
            ))
        ));
        assert!(matches!(
            req(ExportChoice::WebM, output, path),
            Ok((
                _,
                ExportFormat::Animated {
                    format: motion_export::AnimatedFormat::WebM,
                    ..
                }
            ))
        ));
    }
    #[test]
    fn vector_and_raster_exports_do_not_require_ffmpeg() {
        let output = std::env::temp_dir().join("sequence-format-choice-test");
        let output = output.to_str().unwrap();
        assert!(matches!(
            req(ExportChoice::Svg, output, ""),
            Ok((_, ExportFormat::Svg))
        ));
        assert!(matches!(
            req(ExportChoice::Png, output, "relative-unused"),
            Ok((_, ExportFormat::Png))
        ));
        assert!(req(ExportChoice::Mp4, output, "").is_err());
        assert!(req(ExportChoice::Mp4, output, "relative-ffmpeg").is_err());
        for choice in [ExportChoice::Png, ExportChoice::Svg, ExportChoice::Mp4] {
            assert!(req(choice, "relative-output", "").is_err());
            assert!(req(choice, "", "").is_err());
        }
        let executable = std::env::temp_dir().join("never-execute-ffmpeg");
        assert!(matches!(
            req(ExportChoice::Mp4, output, executable.to_str().unwrap()),
            Ok((_, ExportFormat::Mp4 { ffmpeg })) if ffmpeg == executable
        ));
    }

    #[test]
    fn source_changes_cancel_and_reject_old_generation() {
        let mut panel = Panel::default();
        let cancel = CancellationToken::new();
        panel.cancel = Some(cancel.clone());
        panel.busy = true;
        panel.invalidate("new source and art".into());
        assert!(cancel.is_cancelled());
        assert!(!panel.busy());
        assert_eq!(panel.generation, 1);
        panel.invalidate("new source and art".into());
        assert_eq!(panel.generation, 1);
        panel.invalidate("new runtime".into());
        assert_eq!(panel.generation, 2);
    }
    #[test]
    fn eof_uses_last_half_open_frame_without_changing_transport() {
        assert_eq!(raster_sample(24000, 24000), Some(23999));
        assert_eq!(raster_sample(0, 0), None);
        assert_eq!(raster_sample(120, 24000), Some(120));
        let panel = Panel {
            desired: 24000,
            shown: Some(23999),
            ..Panel::default()
        };
        assert!(!panel.needs_frame(raster_sample(panel.desired, 24000).unwrap()));
        assert_eq!(panel.desired, 24000);
    }
    #[test]
    fn failed_frame_is_not_retried_until_seek_or_invalidation() {
        let mut panel = Panel {
            failed_frame: Some(123),
            ..Panel::default()
        };
        assert!(!panel.needs_frame(123));
        assert!(panel.needs_frame(124));
        panel.seek(123);
        assert!(panel.needs_frame(123));
        panel.failed_frame = Some(123);
        panel.invalidate("new art".into());
        assert!(panel.needs_frame(123));
    }
    #[test]
    fn paused_seek_keeps_polling_canceled_outstanding_frame() {
        let mut panel = Panel::default();
        let cancel = CancellationToken::new();
        panel.worker_pending = true;
        panel.frame_pending = true;
        panel.frame_cancel = Some(cancel.clone());
        panel.seek(99);
        assert!(cancel.is_cancelled());
        assert!(panel.needs_repaint());
        assert!(!panel.needs_frame(99));
        panel.worker_pending = false; // terminal result has been polled, even if its generation is stale
        assert!(panel.needs_frame(99));
        assert!(!panel.needs_repaint());
    }
    #[test]
    fn format_and_position_rows_fit_the_default_panel_width() {
        for scale in [1.0_f32, 1.5] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            ctx.style_mut(|style| {
                for font in style.text_styles.values_mut() {
                    font.size *= scale;
                }
            });
            let width = 260.0;
            let mut limit = 0.0;
            let mut choice = ExportChoice::Png;
            let mut sample = 0;
            let output = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_max_width(width);
                    limit = ui.max_rect().right();
                    format_choice_ui(ui, &mut choice);
                    sample_slider(ui, &mut sample, 24_000 * 3600);
                });
            });
            let update = output.platform_output.accesskit_update.unwrap();
            let mut seen = 0;
            for (_, node) in &update.nodes {
                if let (true, Some(b)) = (crate::a11y::interactive(node.role()), node.bounds()) {
                    seen += 1;
                    assert!(
                        b.x1 as f32 <= limit + 0.5,
                        "scale {scale}: {:?} ends at {} past {limit}",
                        node.label(),
                        b.x1
                    );
                }
            }
            assert!(seen >= 10, "{seen}");
        }
    }

    #[test]
    fn headless_layout_never_prepares() {
        let mut panel = Panel::default();
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                assert!(!panel.ui(ui, false, false));
            });
        });
        assert!(!panel.busy());
        assert!(panel.prepared.is_none());
        assert!(!panel.worker_pending);
        assert!(panel.cancel.is_none());
        assert!(!panel.take_prepare_requested());
    }
}
