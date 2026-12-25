//! "Tuo SVG nukeksi…": imports a layered SVG illustration as a puppet draft
//! (`motion-svg-import`), shows what was understood and adds the puppet as one
//! rig character of the document.
//!
//! Reading, parsing and rasterising the preview run on one bounded worker
//! thread (one task and one result in flight), never on the UI thread. The
//! native file panel exists only on macOS; tests inject a picker. Adding goes
//! through the character builder's `add_character_to_source`, so it is one
//! validated source edit with one undo step.
use crate::character_builder_panel::{add_character_to_source, rig_character};
use crate::status;
use eframe::egui;
use motion_svg_import::{
    import_svg_file, Diagnostic, ImportError, ImportOptions, PuppetDraft, Severity,
};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender};

/// Largest preview picture accepted from the rasteriser, in pixels.
const MAX_PREVIEW_PIXELS: usize = 4096 * 4096;

/// Asks for an SVG file; `None` when cancelled.
pub(crate) type Picker = fn() -> Option<PathBuf>;

/// The native file panel, if the platform has one.
pub(crate) fn native() -> Option<Picker> {
    #[cfg(target_os = "macos")]
    {
        Some(native_panel)
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

#[cfg(target_os = "macos")]
fn native_panel() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("SVG-kuvitus", &["svg"])
        .set_title("Tuo SVG nukeksi")
        .pick_file()
}

/// A finished import: the draft and its rest-pose picture.
#[derive(Debug)]
pub(crate) struct Imported {
    pub file_name: String,
    pub draft: PuppetDraft,
    /// `(width, height, RGBA)`; `None` with the reason in `preview_error`.
    pub preview: Option<(usize, usize, Vec<u8>)>,
    pub preview_error: Option<String>,
}

/// A rejected or unreadable import: Finnish message plus typed diagnostics.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Failure {
    pub file_name: String,
    pub message: String,
    pub diagnostics: Vec<Diagnostic>,
}

/// Runs the whole import for `path`. Pure, so it is testable without a UI.
pub(crate) fn run_import(path: &Path) -> Result<Imported, Failure> {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("kuvitus.svg")
        .to_owned();
    let options = ImportOptions {
        id: suggest_id(path, &[]),
        ..ImportOptions::default()
    };
    let draft = import_svg_file(path, &options).map_err(|error: ImportError| Failure {
        file_name: file_name.clone(),
        message: error.to_string(),
        diagnostics: error.diagnostics().to_vec(),
    })?;
    let (preview, preview_error) = match preview_picture(&draft) {
        Ok(picture) => (Some(picture), None),
        Err(error) => (None, Some(error)),
    };
    Ok(Imported {
        file_name,
        draft,
        preview,
        preview_error,
    })
}

fn preview_picture(draft: &PuppetDraft) -> Result<(usize, usize, Vec<u8>), String> {
    let svg = draft.preview_svg().map_err(|e| e.to_string())?;
    let png = motion_export::rasterize_svg_png(&svg).map_err(|e| e.to_string())?;
    decode_png(&png)
}

fn decode_png(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let info = reader.info();
    let (width, height) = (info.width as usize, info.height as usize);
    if width == 0 || height == 0 || width.saturating_mul(height) > MAX_PREVIEW_PIXELS {
        return Err("esikatselukuva on liian suuri".into());
    }
    let size = reader
        .output_buffer_size()
        .ok_or("esikatselukuva on liian suuri")?;
    let mut buffer = vec![0; size];
    let frame = reader.next_frame(&mut buffer).map_err(|e| e.to_string())?;
    buffer.truncate(frame.buffer_size());
    let rgba = match frame.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::Rgb => buffer
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        other => return Err(format!("esikatselukuvan väriformaatti {other:?} ei tuettu")),
    };
    if rgba.len() != width * height * 4 {
        return Err("esikatselukuvan koko ei täsmää".into());
    }
    Ok((width, height, rgba))
}

/// A character id from the file name: ASCII letters, digits, `_` and `-`,
/// at most 48 characters, not already in `taken`.
pub(crate) fn suggest_id(path: &Path, taken: &[&str]) -> String {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let mut base: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    base.truncate(40);
    let base = base.trim_matches('_');
    let base = if base.is_empty() { "svg_nukke" } else { base };
    if !taken.contains(&base) {
        return base.to_owned();
    }
    (2..)
        .map(|n| format!("{base}_{n}"))
        .find(|candidate| !taken.contains(&candidate.as_str()))
        .unwrap_or_default()
}

/// Source with the imported puppet added as one new character, visible only in
/// scene `scene_index`. Returns the new source and the character id actually
/// used (unique in the document). The rig is validated first; nothing is
/// returned on failure, so the caller changes nothing.
pub(crate) fn add_puppet(
    source: &str,
    draft: &PuppetDraft,
    file: &Path,
    scene_index: usize,
) -> Result<(String, String), String> {
    let script = motion_script::parse(source).map_err(|e| e.to_string())?;
    let taken: Vec<&str> = script.characters.keys().map(String::as_str).collect();
    let id = suggest_id(file, &taken);
    let mut rig = draft.rig.clone();
    rig.id = id.clone();
    rig.validate().map_err(|e| format!("Rigi ei kelpaa: {e}"))?;
    let character = rig_character(&id, rig)?;
    let added = add_character_to_source(source, &id, character, scene_index)?;
    // The result must read back as a valid screenplay with the new character.
    let parsed = motion_script::parse(&added).map_err(|e| e.to_string())?;
    if !parsed.characters.contains_key(&id) {
        return Err("Hahmoa ei saatu lisättyä käsikirjoitukseen.".into());
    }
    Ok((added, id))
}

/// The headline of a failed import: the file and the reason.
fn failure_header(failure: &Failure) -> String {
    let reason = failure.message.trim().trim_end_matches('.');
    if reason.is_empty() {
        format!("Virhe: tiedostoa {} ei tuotu.", failure.file_name)
    } else {
        format!("Virhe: tiedostoa {} ei tuotu: {reason}.", failure.file_name)
    }
}

type JobResult = Result<Imported, Failure>;

enum State {
    Idle,
    Running(String),
    Ready(Box<Imported>, Option<egui::TextureHandle>),
    Failed(Failure),
}

pub(crate) enum Action {
    /// Add the ready puppet (file path used for the id).
    Add,
}

pub(crate) struct Panel {
    pub open: bool,
    state: State,
    /// Last short notice (cancel, busy, added); red when `notice_error`.
    pub notice: Option<(bool, String)>,
    path: PathBuf,
    tasks: SyncSender<PathBuf>,
    results: Receiver<JobResult>,
}

impl Default for Panel {
    fn default() -> Self {
        let (tasks, queue) = mpsc::sync_channel::<PathBuf>(1);
        let (sender, results) = mpsc::sync_channel::<JobResult>(1);
        std::thread::spawn(move || {
            while let Ok(path) = queue.recv() {
                if sender.send(run_import(&path)).is_err() {
                    break;
                }
            }
        });
        Self {
            open: false,
            state: State::Idle,
            notice: None,
            path: PathBuf::new(),
            tasks,
            results,
        }
    }
}

impl Panel {
    /// Menu action: ask for a file and start the import. A cancelled dialog
    /// changes nothing but the notice.
    pub fn choose(&mut self, picker: Option<Picker>) {
        self.open = true;
        let Some(picker) = picker else {
            self.notice = Some((true, "Tiedostovalitsin on vain macOS-sovelluksessa.".into()));
            return;
        };
        match picker() {
            Some(path) => self.start(path),
            None => self.notice = Some((false, "Tuonti peruttu.".into())),
        }
    }

    /// Queues one import. Only one runs at a time.
    pub fn start(&mut self, path: PathBuf) {
        self.open = true;
        if matches!(self.state, State::Running(_)) {
            self.notice = Some((true, "Edellinen tuonti on vielä kesken.".into()));
            return;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match self.tasks.try_send(path.clone()) {
            Ok(()) => {
                self.path = path;
                self.state = State::Running(name);
                self.notice = None;
            }
            Err(_) => {
                self.notice = Some((true, "Tuontia ei voitu käynnistää.".into()));
            }
        }
    }

    pub fn busy(&self) -> bool {
        matches!(self.state, State::Running(_))
    }

    /// Collects a finished job; returns true when one arrived.
    pub fn poll(&mut self) -> bool {
        match self.results.try_recv() {
            Ok(Ok(imported)) => {
                self.state = State::Ready(Box::new(imported), None);
                true
            }
            Ok(Err(failure)) => {
                self.state = State::Failed(failure);
                true
            }
            Err(mpsc::TryRecvError::Empty) => false,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.state = State::Failed(Failure {
                    file_name: String::new(),
                    message: "Tuontityö keskeytyi.".into(),
                    diagnostics: Vec::new(),
                });
                true
            }
        }
    }

    #[cfg(test)]
    pub fn failure(&self) -> Option<&Failure> {
        match &self.state {
            State::Failed(f) => Some(f),
            _ => None,
        }
    }

    pub fn ready(&self) -> Option<(&PuppetDraft, &Path)> {
        match &self.state {
            State::Ready(imported, _) => Some((&imported.draft, self.path.as_path())),
            _ => None,
        }
    }

    /// Called after the puppet was added; the panel returns to idle.
    pub fn added(&mut self, id: &str) {
        self.state = State::Idle;
        self.notice = Some((
            false,
            format!("Nukke {id} lisättiin hahmoksi. Kumoa poistaa sen."),
        ));
    }

    pub fn add_failed(&mut self, error: String) {
        self.notice = Some((true, format!("Nukkea ei lisätty: {error}")));
    }

    pub fn ui(&mut self, ctx: &egui::Context, editable: bool) -> Option<Action> {
        if !self.open {
            return None;
        }
        if self.busy() {
            self.poll();
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        if let State::Ready(imported, texture @ None) = &mut self.state {
            if let Some((w, h, rgba)) = &imported.preview {
                let image = egui::ColorImage::from_rgba_unmultiplied([*w, *h], rgba);
                *texture = Some(ctx.load_texture(
                    "svg_import_preview",
                    image,
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
        let mut open = true;
        let mut action = None;
        let red = status::Severity::Error
            .color(&ctx.style().visuals)
            .unwrap_or(egui::Color32::RED);
        let amber = status::Severity::Warning
            .color(&ctx.style().visuals)
            .unwrap_or(egui::Color32::YELLOW);
        crate::a11y::window(
            ctx,
            "Tuo SVG nukeksi",
            &mut open,
            true,
            |w| w.default_width(460.0).default_height(420.0),
            |ui| {
                if let Some((error, text)) = &self.notice {
                    if *error {
                        ui.colored_label(red, format!("Virhe: {text}"));
                    } else {
                        ui.label(text);
                    }
                }
                match &self.state {
                    State::Idle => {
                        ui.weak("Valitse kerroksellinen SVG-kuvitus. Ryhmien nimet kertovat, mikä on pää, vartalo, kädet ja suu (ohje: docs/svg-puppet-import.md).");
                    }
                    State::Running(name) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(format!("Tuodaan tiedostoa {name}…"));
                        });
                    }
                    State::Failed(failure) => {
                        ui.colored_label(red, failure_header(failure));
                        for d in &failure.diagnostics {
                            let color = if d.severity == Severity::Error {
                                red
                            } else {
                                amber
                            };
                            ui.colored_label(color, d.to_string());
                        }
                        ui.weak("Mitään ei lisätty projektiin.");
                    }
                    State::Ready(imported, texture) => {
                        ui.label(format!(
                            "{}: {} osaa tunnistettu.",
                            imported.file_name,
                            imported.draft.rig.parts.len()
                        ));
                        for d in &imported.draft.diagnostics {
                            let color = if d.severity == Severity::Error {
                                red
                            } else {
                                amber
                            };
                            ui.colored_label(color, d.to_string());
                        }
                        if let Some(texture) = texture {
                            let size = texture.size_vec2();
                            let scale = (320.0 / size.x).min(320.0 / size.y).min(1.0);
                            ui.image((texture.id(), size * scale));
                        } else if let Some(error) = &imported.preview_error {
                            ui.colored_label(
                                amber,
                                format!("Esikatselua ei voitu piirtää: {error}"),
                            );
                        }
                    }
                }
                ui.separator();
                let can_add = editable && self.ready().is_some();
                if ui
                    .add_enabled(can_add, egui::Button::new("Lisää hahmoksi"))
                    .on_hover_text("Lisää nukke hahmona valittuun kohtaukseen. Kumoa poistaa sen.")
                    .clicked()
                {
                    action = Some(Action::Add);
                }
                if !editable {
                    ui.weak("Pysäytä toisto ja odota käynnissä olevia töitä ennen lisäämistä.");
                }
            },
        );
        self.open = open;
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = "../../crates/motion-svg-import/tests/fixtures/valid_puppet.svg";
    const BROKEN: &str = "../../crates/motion-svg-import/tests/fixtures/missing_head.svg";
    const SOURCE: &str = include_str!("../../../examples/hello-emma.yaml");

    fn fixture(rel: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel)
    }

    fn wait(panel: &mut Panel) {
        for _ in 0..2000 {
            if panel.poll() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("tuonti ei valmistunut");
    }

    #[test]
    fn a_good_svg_imports_off_thread_with_a_preview_and_adds_one_character() {
        let mut panel = Panel::default();
        panel.start(fixture(VALID));
        assert!(panel.busy());
        wait(&mut panel);
        let (draft, path) = panel.ready().expect("valmis");
        let before = motion_script::parse(SOURCE).unwrap().characters.len();
        let (added, id) = add_puppet(SOURCE, draft, path, 0).unwrap();
        let script = motion_script::parse(&added).unwrap();
        assert_eq!(script.characters.len(), before + 1);
        assert_eq!(id, "valid_puppet");
        assert!(script.characters[&id].rig.is_some());
        let State::Ready(imported, _) = &panel.state else {
            panic!()
        };
        let (w, h, rgba) = imported.preview.as_ref().expect("esikatselu");
        assert_eq!(rgba.len(), w * h * 4);
        // The same file again gets a different, unique id.
        let (twice, second) = add_puppet(&added, draft, path, 0).unwrap();
        assert_ne!(second, id);
        assert_eq!(
            motion_script::parse(&twice).unwrap().characters.len(),
            before + 2
        );
    }

    #[test]
    fn one_undo_removes_the_added_puppet() {
        let mut studio = crate::Studio::default();
        studio.source = SOURCE.into();
        studio.validate();
        let original = studio.source.clone();
        let draft = run_import(&fixture(VALID)).unwrap().draft;
        let (added, id) = add_puppet(&studio.source, &draft, &fixture(VALID), 0).unwrap();
        studio.apply_structure(Ok(added));
        assert!(studio.script.as_ref().unwrap().characters.contains_key(&id));
        studio.undo_edit(false);
        assert_eq!(studio.source, original);
        assert!(!studio.script.as_ref().unwrap().characters.contains_key(&id));
    }

    #[test]
    fn a_bad_svg_shows_finnish_errors_and_changes_nothing() {
        let mut panel = Panel::default();
        panel.start(fixture(BROKEN));
        wait(&mut panel);
        assert!(panel.ready().is_none());
        let failure = panel.failure().expect("virhe");
        assert!(failure
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error && !d.message.is_empty()));
        // Nothing to add: the source is untouched by construction.
        assert!(failure.message.contains("hylättiin"));
        // The headline names the reason, not only the file.
        let header = failure_header(failure);
        assert!(header.contains("ei tuotu: "), "{header}");
        assert!(header.contains("hylättiin"), "{header}");
    }

    #[test]
    fn a_file_over_the_limit_is_refused_with_the_size_message() {
        let dir = std::env::temp_dir().join(format!("svg-import-big-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("iso.svg");
        std::fs::write(&path, vec![b' '; motion_svg_import::DEFAULT_MAX_BYTES + 10]).unwrap();
        let failure = run_import(&path).unwrap_err();
        assert!(
            failure.message.contains("liian suuri"),
            "{}",
            failure.message
        );
        assert!(failure.diagnostics.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_missing_file_is_a_recoverable_failure() {
        let failure = run_import(Path::new("/ei/ole/olemassa.svg")).unwrap_err();
        assert!(failure.message.contains("ei voitu lukea"));
    }

    #[test]
    fn a_cancelled_dialog_changes_nothing() {
        let mut panel = Panel::default();
        panel.choose(Some(|| None));
        assert!(!panel.busy());
        assert!(panel.ready().is_none() && panel.failure().is_none());
        assert_eq!(panel.notice, Some((false, "Tuonti peruttu.".into())));
        panel.choose(None);
        assert!(panel.notice.as_ref().unwrap().0);
    }

    #[test]
    fn only_one_import_runs_at_a_time() {
        let mut panel = Panel::default();
        panel.start(fixture(VALID));
        panel.start(fixture(VALID));
        assert!(panel.notice.as_ref().is_some_and(|(error, _)| *error));
        wait(&mut panel);
        assert!(panel.ready().is_some());
    }

    #[test]
    fn ids_are_ascii_safe_bounded_and_unique() {
        assert_eq!(suggest_id(Path::new("/x/Äiti Nukke.svg"), &[]), "iti_Nukke");
        assert_eq!(suggest_id(Path::new("/x/ääää.svg"), &[]), "svg_nukke");
        assert_eq!(suggest_id(Path::new("/x/a.svg"), &["a", "a_2"]), "a_3");
        let long = format!("/x/{}.svg", "n".repeat(100));
        assert!(suggest_id(Path::new(&long), &[]).len() <= 48);
    }
}
