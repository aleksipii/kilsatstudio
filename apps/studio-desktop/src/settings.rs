//! Application settings (theme, sizes, contrast, motion, level, window).
//!
//! Settings belong to the user's machine, not to the project: they live in
//! `~/Library/Application Support/Koeta Studio/settings.json`, a small
//! versioned JSON file. A missing file means defaults; a damaged or
//! newer-version file is set aside, the defaults are used and the user gets a
//! Finnish notice. Nothing here can panic on bad input.
use crate::a11y::{self, Named};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// File format version. Files of another version are not guessed at.
pub(crate) const VERSION: u32 = 1;
/// Text size range in percent of the designed size. The designed sizes are
/// already the smallest allowed (11 pt for the smallest style).
pub(crate) const TEXT_PERCENT: std::ops::RangeInclusive<f32> = 100.0..=150.0;
/// Interface zoom range in percent. Below 100 % the 24 pt targets would shrink.
pub(crate) const ZOOM_PERCENT: std::ops::RangeInclusive<f32> = 100.0..=200.0;
/// Smallest text anywhere in the interface, in points.
pub(crate) const MIN_FONT: f32 = 11.0;
const SAVE_DELAY: Duration = Duration::from_millis(800);
const MIN_WINDOW: [f32; 2] = [1000.0, 700.0];
const MAX_WINDOW: f32 = 20_000.0;
const MAX_POSITION: f32 = 40_000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ThemeChoice {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct WindowGeometry {
    /// Inner size in points.
    pub size: [f32; 2],
    /// Outer top-left corner in points, when the platform reported it.
    pub position: Option<[f32; 2]>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    pub version: u32,
    pub theme: ThemeChoice,
    /// Percent of the designed text size.
    pub text_percent: f32,
    /// Interface zoom in percent.
    pub zoom_percent: f32,
    pub high_contrast: bool,
    pub reduce_motion: bool,
    /// Also apply macOS "Increase contrast" and "Reduce motion" (read when
    /// the settings are applied, not continuously).
    pub follow_system_accessibility: bool,
    /// Interface level 1, 2 or 3.
    pub ui_level: u8,
    pub window: Option<WindowGeometry>,
    /// The user chose "Älä näytä enää" in the welcome window.
    pub welcome_dismissed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            theme: ThemeChoice::Dark,
            text_percent: 100.0,
            zoom_percent: 100.0,
            high_contrast: false,
            reduce_motion: false,
            follow_system_accessibility: true,
            ui_level: 1,
            window: None,
            welcome_dismissed: false,
        }
    }
}

fn clamp_percent(value: f32, range: &std::ops::RangeInclusive<f32>, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(*range.start(), *range.end())
    } else {
        fallback
    }
}

impl Settings {
    /// Brings every value into its valid range. Returns true when something
    /// had to be corrected.
    pub(crate) fn sanitize(&mut self) -> bool {
        let before = self.clone();
        self.version = VERSION;
        self.text_percent = clamp_percent(self.text_percent, &TEXT_PERCENT, 100.0);
        self.zoom_percent = clamp_percent(self.zoom_percent, &ZOOM_PERCENT, 100.0);
        self.ui_level = self.ui_level.clamp(1, 3);
        self.window = self.window.and_then(|window| {
            let size_ok = window
                .size
                .iter()
                .zip(MIN_WINDOW)
                .all(|(value, min)| value.is_finite() && *value >= min && *value <= MAX_WINDOW);
            if !size_ok {
                return None;
            }
            let position = window.position.filter(|position| {
                position
                    .iter()
                    .all(|value| value.is_finite() && value.abs() <= MAX_POSITION)
            });
            Some(WindowGeometry {
                size: window.size,
                position,
            })
        });
        *self != before
    }

    pub(crate) fn text_scale(&self) -> f32 {
        self.text_percent / 100.0
    }

    pub(crate) fn zoom_factor(&self) -> f32 {
        self.zoom_percent / 100.0
    }
}

/// `~/Library/Application Support/Koeta Studio/settings.json`, when a home
/// folder is known.
pub(crate) fn default_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| {
        PathBuf::from(home).join("Library/Application Support/Koeta Studio/settings.json")
    })
}

/// Result of reading the settings file.
pub(crate) struct Loaded {
    pub settings: Settings,
    /// Finnish note for the user when the file could not be used as it was.
    pub notice: Option<String>,
}

pub(crate) fn load(path: &Path) -> Loaded {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Loaded {
                settings: Settings::default(),
                notice: None,
            }
        }
        Err(error) => {
            return Loaded {
                settings: Settings::default(),
                notice: Some(format!(
                    "Asetustiedostoa ei voitu lukea ({error}). Käytetään oletusasetuksia."
                )),
            }
        }
    };
    let parsed = serde_json::from_slice::<Settings>(&bytes)
        .map_err(|error| error.to_string())
        .and_then(|settings| {
            if settings.version == VERSION {
                Ok(settings)
            } else {
                Err(format!("tuntematon versio {}", settings.version))
            }
        });
    match parsed {
        Ok(mut settings) => {
            let corrected = settings.sanitize();
            Loaded {
                settings,
                notice: corrected.then(|| {
                    "Asetustiedostossa oli virheellisiä arvoja; ne korjattiin sallituiksi.".into()
                }),
            }
        }
        Err(reason) => {
            // Keep the damaged file for the user instead of overwriting it.
            let aside = path.with_extension("json.virheellinen");
            let kept = std::fs::rename(path, &aside).is_ok();
            Loaded {
                settings: Settings::default(),
                notice: Some(format!(
                    "Asetustiedosto oli virheellinen ({}). Käytetään oletusasetuksia.{}",
                    crate::fi_errors::localize(&reason),
                    if kept {
                        " Vanha tiedosto säilytettiin nimellä settings.json.virheellinen."
                    } else {
                        ""
                    }
                )),
            }
        }
    }
}

pub(crate) fn save(path: &Path, settings: &Settings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(settings).map_err(std::io::Error::other)?;
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, path)
}

/// The window the next start opens, from the remembered geometry.
pub(crate) fn viewport_builder(settings: &Settings) -> egui::ViewportBuilder {
    let size = settings
        .window
        .map_or([1440.0, 900.0], |window| window.size);
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(size)
        .with_min_inner_size(MIN_WINDOW);
    if let Some(position) = settings.window.and_then(|window| window.position) {
        viewport = viewport.with_position(position);
    }
    viewport
}

/// Settings of the running application plus where and when they are stored.
#[derive(Default)]
pub(crate) struct Store {
    pub settings: Settings,
    /// `None` disables writing (tests, machines without a home folder).
    path: Option<PathBuf>,
    dirty_since: Option<Instant>,
    pub window_open: bool,
    /// Last write error, shown in the settings window.
    pub error: Option<String>,
}

impl Store {
    pub(crate) fn enable(&mut self, path: PathBuf, settings: Settings) {
        self.path = Some(path);
        self.settings = settings;
    }

    pub(crate) fn mark_dirty(&mut self) {
        self.dirty_since.get_or_insert_with(Instant::now);
    }

    /// Writes pending changes once the user has paused (never while a mouse
    /// button is held, so resizing the window or dragging a slider does not
    /// write on every frame). `force` writes at once, for quitting.
    pub(crate) fn flush(&mut self, pointer_down: bool, force: bool) {
        let Some(since) = self.dirty_since else {
            return;
        };
        if !force && (pointer_down || since.elapsed() < SAVE_DELAY) {
            return;
        }
        self.dirty_since = None;
        if let Some(path) = &self.path {
            self.error = save(path, &self.settings)
                .err()
                .map(|error| format!("Asetusten tallennus epäonnistui: {error}"));
        }
    }

    pub(crate) fn is_dirty(&self) -> bool {
        self.dirty_since.is_some()
    }

    /// Remembers the window geometry the platform reports. Ignored while the
    /// window is minimised, maximised or full screen.
    pub(crate) fn observe_window(&mut self, info: &egui::ViewportInfo) {
        if info.fullscreen == Some(true)
            || info.maximized == Some(true)
            || info.minimized == Some(true)
        {
            return;
        }
        let (Some(inner), outer) = (info.inner_rect, info.outer_rect) else {
            return;
        };
        let seen = WindowGeometry {
            size: [inner.width().round(), inner.height().round()],
            position: outer.map(|rect| [rect.min.x.round(), rect.min.y.round()]),
        };
        let mut candidate = self.settings.clone();
        candidate.window = Some(seen);
        candidate.sanitize();
        if candidate.window.is_some() && candidate.window != self.settings.window {
            self.settings.window = candidate.window;
            self.mark_dirty();
        }
    }
}

// ---------------------------------------------------------------- theme

#[derive(Clone, Copy)]
struct Palette {
    dark: bool,
    panel: egui::Color32,
    window: egui::Color32,
    field: egui::Color32,
    faint: egui::Color32,
    text: egui::Color32,
    button_text: egui::Color32,
    button: egui::Color32,
    hover: egui::Color32,
    pressed: egui::Color32,
    border: egui::Color32,
    border_hover: egui::Color32,
    focus: egui::Color32,
    selected_fill: egui::Color32,
    selected_text: egui::Color32,
    fade: egui::Color32,
    link: egui::Color32,
    warn: egui::Color32,
    error: egui::Color32,
    border_width: f32,
}

const fn rgb(r: u8, g: u8, b: u8) -> egui::Color32 {
    egui::Color32::from_rgb(r, g, b)
}

fn palette(dark: bool, high_contrast: bool) -> Palette {
    match (dark, high_contrast) {
        (true, false) => Palette {
            dark: true,
            panel: rgb(27, 31, 39),
            window: rgb(30, 35, 43),
            field: rgb(18, 22, 29),
            faint: rgb(33, 39, 48),
            text: egui::Color32::from_gray(248),
            button_text: egui::Color32::from_gray(255),
            // Dark enough that greyed-out button text keeps 4.5:1 (see the
            // disabled-controls test).
            button: rgb(42, 48, 58),
            hover: rgb(49, 62, 70),
            pressed: rgb(40, 95, 80),
            border: rgb(128, 138, 152),
            border_hover: rgb(170, 180, 194),
            focus: rgb(111, 219, 178),
            selected_fill: rgb(39, 89, 76),
            selected_text: rgb(150, 240, 208),
            fade: egui::Color32::from_gray(40),
            link: rgb(130, 190, 255),
            warn: rgb(245, 190, 100),
            error: rgb(255, 130, 130),
            border_width: 1.0,
        },
        (true, true) => Palette {
            dark: true,
            panel: egui::Color32::BLACK,
            window: rgb(8, 8, 8),
            field: egui::Color32::BLACK,
            faint: rgb(22, 22, 22),
            text: egui::Color32::WHITE,
            button_text: egui::Color32::WHITE,
            button: rgb(30, 30, 30),
            hover: rgb(55, 55, 55),
            pressed: rgb(0, 70, 150),
            border: egui::Color32::WHITE,
            border_hover: rgb(255, 235, 59),
            focus: rgb(255, 235, 59),
            selected_fill: rgb(0, 60, 130),
            selected_text: rgb(255, 235, 59),
            fade: egui::Color32::BLACK,
            link: rgb(140, 200, 255),
            warn: rgb(255, 210, 90),
            error: rgb(255, 140, 140),
            border_width: 1.5,
        },
        (false, false) => Palette {
            dark: false,
            panel: rgb(245, 246, 248),
            window: egui::Color32::WHITE,
            field: egui::Color32::WHITE,
            faint: rgb(236, 239, 243),
            text: rgb(20, 24, 31),
            button_text: rgb(20, 24, 31),
            button: rgb(226, 231, 238),
            hover: rgb(210, 221, 232),
            pressed: rgb(176, 222, 206),
            border: rgb(104, 112, 124),
            border_hover: rgb(60, 68, 80),
            focus: rgb(0, 105, 76),
            selected_fill: rgb(190, 230, 214),
            selected_text: rgb(0, 80, 58),
            fade: egui::Color32::from_gray(50),
            link: rgb(0, 80, 170),
            warn: rgb(130, 80, 0),
            error: rgb(170, 20, 20),
            border_width: 1.0,
        },
        (false, true) => Palette {
            dark: false,
            panel: egui::Color32::WHITE,
            window: egui::Color32::WHITE,
            field: egui::Color32::WHITE,
            faint: rgb(238, 238, 238),
            text: egui::Color32::BLACK,
            button_text: egui::Color32::BLACK,
            button: rgb(232, 232, 232),
            hover: rgb(205, 215, 230),
            pressed: rgb(170, 210, 255),
            border: egui::Color32::BLACK,
            border_hover: rgb(0, 40, 140),
            focus: rgb(0, 40, 140),
            selected_fill: rgb(200, 225, 255),
            selected_text: egui::Color32::BLACK,
            fade: egui::Color32::from_gray(60),
            link: rgb(0, 40, 160),
            warn: rgb(110, 60, 0),
            error: rgb(150, 0, 0),
            border_width: 1.5,
        },
    }
}

/// Visuals of one theme variant. Public to the tests that measure contrast.
pub(crate) fn visuals_for(dark: bool, high_contrast: bool, reduce_motion: bool) -> egui::Visuals {
    let p = palette(dark, high_contrast);
    let mut v = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = p.panel;
    v.window_fill = p.window;
    v.extreme_bg_color = p.field;
    v.faint_bg_color = p.faint;
    v.hyperlink_color = p.link;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.error;
    v.selection.bg_fill = p.selected_fill;
    v.selection.stroke = egui::Stroke::new(1.5_f32, p.selected_text);
    v.window_stroke = egui::Stroke::new(1.0_f32, p.border);
    let width = p.border_width;
    let widgets = &mut v.widgets;
    widgets.noninteractive.weak_bg_fill = p.fade;
    widgets.noninteractive.bg_fill = p.panel;
    widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    widgets.noninteractive.bg_stroke = egui::Stroke::new(
        1.0_f32,
        if p.dark {
            egui::Color32::from_gray(if high_contrast { 150 } else { 70 })
        } else {
            egui::Color32::from_gray(if high_contrast { 90 } else { 190 })
        },
    );
    widgets.inactive.weak_bg_fill = p.button;
    widgets.inactive.bg_fill = p.button;
    widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, p.button_text);
    widgets.inactive.bg_stroke = egui::Stroke::new(width, p.border);
    widgets.hovered.weak_bg_fill = p.hover;
    widgets.hovered.bg_fill = p.hover;
    widgets.hovered.fg_stroke = egui::Stroke::new(1.5_f32, p.button_text);
    widgets.hovered.bg_stroke = egui::Stroke::new(width, p.border_hover);
    // Active is also what a keyboard-focused control looks like.
    widgets.active.weak_bg_fill = p.pressed;
    widgets.active.bg_fill = p.pressed;
    widgets.active.fg_stroke = egui::Stroke::new(2.0_f32, p.button_text);
    widgets.active.bg_stroke = egui::Stroke::new(width.max(1.5), p.focus);
    widgets.open.weak_bg_fill = p.hover;
    widgets.open.bg_fill = p.hover;
    widgets.open.fg_stroke = egui::Stroke::new(1.0_f32, p.button_text);
    widgets.open.bg_stroke = egui::Stroke::new(width, p.border_hover);
    if reduce_motion {
        v.text_cursor.blink = false;
    }
    v
}

/// The operating system's accessibility display preferences.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SystemAccessibility {
    pub increase_contrast: bool,
    pub reduce_motion: bool,
}

/// `defaults read` prints `1` for an enabled switch; a missing key (error
/// text, empty output) means the switch was never turned on.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn parse_defaults_flag(output: &str) -> bool {
    matches!(output.trim(), "1" | "true" | "yes")
}

/// Reads macOS "Increase contrast" and "Reduce motion" (System Settings >
/// Accessibility > Display). Other platforms and the tests report no
/// preference, so results never depend on the machine running the tests.
pub(crate) fn system_accessibility() -> SystemAccessibility {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        let read = |key: &str| {
            std::process::Command::new("/usr/bin/defaults")
                .args(["read", "com.apple.universalaccess", key])
                .output()
                .map(|out| parse_defaults_flag(&String::from_utf8_lossy(&out.stdout)))
                .unwrap_or(false)
        };
        SystemAccessibility {
            increase_contrast: read("increaseContrast"),
            reduce_motion: read("reduceMotion"),
        }
    }
    #[cfg(not(all(target_os = "macos", not(test))))]
    SystemAccessibility::default()
}

/// The contrast and motion switches in force: the user's own choices, plus
/// the system's when the user lets the application follow it.
pub(crate) fn effective(settings: &Settings, system: SystemAccessibility) -> (bool, bool) {
    let follow = settings.follow_system_accessibility;
    (
        settings.high_contrast || (follow && system.increase_contrast),
        settings.reduce_motion || (follow && system.reduce_motion),
    )
}

fn style_for(dark: bool, settings: &Settings) -> egui::Style {
    style_with(dark, settings, system_accessibility())
}

fn style_with(dark: bool, settings: &Settings, system: SystemAccessibility) -> egui::Style {
    let (high_contrast, reduce_motion) = effective(settings, system);
    let mut style = egui::Style {
        visuals: visuals_for(dark, high_contrast, reduce_motion),
        ..Default::default()
    };
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(9.0, 5.0);
    // Every button, field, checkbox row and combo box is at least 24 points tall.
    style.spacing.interact_size.y = a11y::MIN_TARGET;
    let scale = if settings.text_percent.is_finite() {
        settings.text_scale().max(1.0)
    } else {
        1.0
    };
    for (text_style, size) in [
        (egui::TextStyle::Small, MIN_FONT),
        (egui::TextStyle::Body, 13.0),
        (egui::TextStyle::Button, 13.0),
        (egui::TextStyle::Heading, 17.0),
        (egui::TextStyle::Monospace, 12.0),
    ] {
        style
            .text_styles
            .insert(text_style, egui::FontId::proportional(size * scale));
    }
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        egui::FontId::monospace(12.0 * scale),
    );
    if reduce_motion {
        style.animation_time = 0.0;
        style.scroll_animation = egui::style::ScrollAnimation::none();
    }
    style
}

/// Installs the theme, text sizes, zoom and motion preference on `ctx`.
pub(crate) fn apply(ctx: &egui::Context, settings: &Settings) {
    // Both themes are designed, so "follow the system" can switch at run time.
    ctx.set_style_of(egui::Theme::Dark, style_for(true, settings));
    ctx.set_style_of(egui::Theme::Light, style_for(false, settings));
    ctx.set_theme(match settings.theme {
        ThemeChoice::Dark => egui::ThemePreference::Dark,
        ThemeChoice::Light => egui::ThemePreference::Light,
        ThemeChoice::System => egui::ThemePreference::System,
    });
    let zoom = if settings.zoom_percent.is_finite() {
        settings.zoom_factor().clamp(1.0, 2.0)
    } else {
        1.0
    };
    if (ctx.zoom_factor() - zoom).abs() > f32::EPSILON {
        ctx.set_zoom_factor(zoom);
    }
}

/// Error text colour that reads on the current theme.
pub(crate) fn error_color(visuals: &egui::Visuals) -> egui::Color32 {
    visuals.error_fg_color
}

/// Warning text colour that reads on the current theme.
pub(crate) fn warning_color(visuals: &egui::Visuals) -> egui::Color32 {
    visuals.warn_fg_color
}

/// Accent (selection) text colour that reads on the current theme.
pub(crate) fn accent_color(visuals: &egui::Visuals) -> egui::Color32 {
    visuals.selection.stroke.color
}

// ----------------------------------------------------------- contrast

#[cfg(test)]
fn channel(value: u8) -> f64 {
    let c = f64::from(value) / 255.0;
    if c <= 0.03928 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG relative luminance of an opaque colour.
#[cfg(test)]
pub(crate) fn luminance(color: egui::Color32) -> f64 {
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

/// WCAG contrast ratio, 1.0 to 21.0.
#[cfg(test)]
pub(crate) fn contrast(a: egui::Color32, b: egui::Color32) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

// ------------------------------------------------------------------ UI

impl crate::Studio {
    /// Settings window, Cmd+, shortcut, window-geometry memory and the
    /// delayed write. Called once per frame.
    pub(crate) fn app_settings_ui(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(read_shortcut) {
            self.settings.window_open = true;
        }
        let info = ctx.input(|input| input.viewport().clone());
        self.settings.observe_window(&info);
        if self.settings.window_open {
            let mut open = true;
            let mut changed = false;
            let store = &mut self.settings;
            // Never larger than the window, so large zoom and text sizes scroll
            // inside it instead of covering the whole app.
            let screen = ctx.screen_rect().size();
            a11y::window(
                ctx,
                "Asetukset",
                &mut open,
                true,
                |window| {
                    window
                        .id(egui::Id::new("app_settings"))
                        .default_width(420.0)
                        .min_width(280.0_f32.min(screen.x * 0.9))
                        .max_width((screen.x * 0.9).max(200.0))
                        .max_height((screen.y * 0.85).max(160.0))
                },
                |ui| {
                    changed |= settings_body(ui, &mut store.settings);
                    if let Some(error) = &store.error {
                        ui.colored_label(error_color(ui.visuals()), error);
                    }
                },
            );
            self.settings.window_open = open;
            if changed {
                apply(ctx, &self.settings.settings);
                self.settings.mark_dirty();
            }
        }
        let pointer_down = ctx.input(|input| input.pointer.any_down());
        self.settings.flush(pointer_down, false);
        if self.settings.is_dirty() {
            ctx.request_repaint_after(SAVE_DELAY);
        }
    }

    /// Remembers a level change made in the toolbar.
    pub(crate) fn remember_level(&mut self) {
        let number = self.ui_level.number();
        if self.settings.settings.ui_level != number {
            self.settings.settings.ui_level = number;
            self.settings.mark_dirty();
        }
    }
}

/// Cmd+, (the macOS convention for preferences).
pub(crate) fn read_shortcut(input: &mut egui::InputState) -> bool {
    input.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)
}

fn percent_slider(
    ui: &mut egui::Ui,
    id: &str,
    label: &str,
    stored: &mut f32,
    range: std::ops::RangeInclusive<f32>,
) -> bool {
    let key = egui::Id::new(("settings-slider", id));
    // While dragging, the value is held here so the layout does not resize
    // under the pointer; it is applied when the drag ends.
    let mut value: f32 = ui.data(|data| data.get_temp(key)).unwrap_or(*stored);
    let mut committed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        let response = ui
            .add(
                egui::Slider::new(&mut value, range)
                    .show_value(false)
                    .step_by(5.0),
            )
            .named(label);
        // The slider's own value box has no accessible name; the value is shown
        // as text next to it instead.
        ui.label(format!("{value:.0} %"));
        let dragging = response.dragged();
        if dragging {
            ui.data_mut(|data| data.insert_temp(key, value));
        } else {
            ui.data_mut(|data| data.remove::<f32>(key));
            if (value - *stored).abs() > f32::EPSILON {
                *stored = value;
                committed = true;
            }
        }
    });
    committed
}

fn settings_body(ui: &mut egui::Ui, settings: &mut Settings) -> bool {
    let mut changed = false;
    ui.weak("Asetukset tallennetaan tähän tietokoneeseen, eivät projektiin.");
    ui.add_space(4.0);
    ui.strong("Teema");
    ui.horizontal_wrapped(|ui| {
        for (choice, label) in [
            (ThemeChoice::Dark, "Tumma"),
            (ThemeChoice::Light, "Vaalea"),
            (ThemeChoice::System, "Seuraa järjestelmää"),
        ] {
            changed |= ui
                .radio_value(&mut settings.theme, choice, label)
                .named(format!("Teema: {label}"))
                .changed();
        }
    });
    ui.add_space(6.0);
    ui.strong("Koko");
    changed |= percent_slider(
        ui,
        "text",
        "Tekstikoko",
        &mut settings.text_percent,
        TEXT_PERCENT,
    );
    changed |= percent_slider(
        ui,
        "zoom",
        "Käyttöliittymän zoomaus",
        &mut settings.zoom_percent,
        ZOOM_PERCENT,
    );
    ui.weak("Suurempi zoomaus jättää vähemmän tilaa näyttämölle ja aikajanalle.");
    ui.add_space(6.0);
    ui.strong("Näkyvyys");
    changed |= ui
        .checkbox(&mut settings.high_contrast, "Korkea kontrasti")
        .on_hover_text("Mustavalkoinen, paksut reunat ja kirkas kohdistus")
        .changed();
    changed |= ui
        .checkbox(&mut settings.reduce_motion, "Vähennä liikettä")
        .on_hover_text("Ei animoituja siirtymiä, vierityksen liukumista eikä vilkkuvaa kursoria")
        .changed();
    changed |= ui
        .checkbox(
            &mut settings.follow_system_accessibility,
            "Seuraa järjestelmän Lisää kontrastia- ja Vähennä liikettä -asetuksia",
        )
        .on_hover_text(
            "macOS:n Esteettömyys > Näyttö -asetukset otetaan käyttöön; ne luetaan, kun asetukset \
             otetaan käyttöön (käynnistyksessä ja asetuksia muutettaessa)",
        )
        .changed();
    ui.add_space(8.0);
    if ui
        .button("Palauta oletukset")
        .on_hover_text(
            "Teema, koko, kontrasti ja liike oletusarvoihin. Taso ja ikkunan koko säilyvät.",
        )
        .clicked()
    {
        let keep = (
            settings.ui_level,
            settings.window,
            settings.welcome_dismissed,
        );
        *settings = Settings {
            ui_level: keep.0,
            window: keep.1,
            welcome_dismissed: keep.2,
            ..Settings::default()
        };
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("koeta-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("Koeta Studio").join("settings.json")
    }

    #[test]
    fn settings_round_trip_through_the_file() {
        let path = temp_path("roundtrip");
        let settings = Settings {
            theme: ThemeChoice::Light,
            text_percent: 125.0,
            zoom_percent: 150.0,
            high_contrast: true,
            reduce_motion: true,
            ui_level: 3,
            window: Some(WindowGeometry {
                size: [1280.0, 800.0],
                position: Some([40.0, 60.0]),
            }),
            ..Settings::default()
        };
        save(&path, &settings).unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.settings, settings);
        assert!(loaded.notice.is_none());
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn a_settings_file_with_an_unknown_choice_gives_a_finnish_notice() {
        let path = temp_path("unknown-variant");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{\"version\":1,\"theme\":\"sepia\"}").unwrap();
        let loaded = load(&path);
        let notice = loaded.notice.expect("notice");
        assert!(notice.contains("tuntematon arvo sepia"), "{notice}");
        assert!(!notice.contains("unknown variant"), "{notice}");
        assert!(crate::fi_errors::is_presentable(&notice), "{notice}");
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn system_accessibility_switches_apply_only_when_followed() {
        let system = SystemAccessibility {
            increase_contrast: true,
            reduce_motion: true,
        };
        let follow = Settings::default();
        assert!(follow.follow_system_accessibility);
        assert_eq!(effective(&follow, system), (true, true));
        assert_eq!(
            effective(&follow, SystemAccessibility::default()),
            (false, false)
        );
        let own = Settings {
            follow_system_accessibility: false,
            ..Settings::default()
        };
        assert_eq!(effective(&own, system), (false, false));
        let both = Settings {
            high_contrast: true,
            follow_system_accessibility: false,
            ..Settings::default()
        };
        assert_eq!(effective(&both, system), (true, false));
        // The system's switches reach the style: no animation, black panel.
        let style = style_with(true, &follow, system);
        assert_eq!(style.animation_time, 0.0);
        assert_eq!(style.visuals.panel_fill, egui::Color32::BLACK);
        assert_ne!(
            style_with(true, &own, system).visuals.panel_fill,
            egui::Color32::BLACK
        );
        // An older settings file without the field keeps following the system.
        let old: Settings = serde_json::from_str("{\"version\":1}").unwrap();
        assert!(old.follow_system_accessibility);
    }

    #[test]
    fn defaults_output_parses_to_a_switch() {
        assert!(parse_defaults_flag("1\n"));
        assert!(!parse_defaults_flag("0\n"));
        assert!(!parse_defaults_flag(""));
        assert!(!parse_defaults_flag(
            "The domain/default pair of (com.apple.universalaccess, reduceMotion) does not exist"
        ));
    }

    #[test]
    fn missing_file_means_defaults_without_a_notice() {
        let loaded = load(&temp_path("missing"));
        assert_eq!(loaded.settings, Settings::default());
        assert!(loaded.notice.is_none());
    }

    #[test]
    fn damaged_or_foreign_version_file_gives_defaults_and_a_finnish_notice() {
        for (name, content) in [
            ("junk", "{ not json"),
            ("version", r#"{"version": 99, "theme": "light"}"#),
        ] {
            let path = temp_path(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, content).unwrap();
            let loaded = load(&path);
            assert_eq!(loaded.settings, Settings::default(), "{name}");
            let notice = loaded.notice.expect(name);
            assert!(
                notice.contains("virheellinen") && notice.contains("oletus"),
                "{notice}"
            );
            // The damaged file is kept aside, not overwritten.
            assert!(!path.exists());
            assert!(path.with_extension("json.virheellinen").exists());
            let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
        }
    }

    #[test]
    fn out_of_range_values_are_corrected_and_reported() {
        let path = temp_path("range");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{"version":1,"text_percent":900.0,"zoom_percent":-5.0,"ui_level":9,
               "window":{"size":[10.0,10.0],"position":null}}"#,
        )
        .unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.settings.text_percent, 150.0);
        assert_eq!(loaded.settings.zoom_percent, 100.0);
        assert_eq!(loaded.settings.ui_level, 3);
        assert!(loaded.settings.window.is_none());
        assert!(loaded.notice.is_some());
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());

        let mut nan = Settings {
            text_percent: f32::NAN,
            zoom_percent: f32::INFINITY,
            ..Settings::default()
        };
        assert!(nan.sanitize());
        assert_eq!(nan.text_percent, 100.0);
        assert_eq!(nan.zoom_percent, 100.0);
    }

    #[test]
    fn the_default_path_stays_under_application_support() {
        let path = default_path().expect("HOME is set in tests");
        assert!(path.ends_with("Library/Application Support/Koeta Studio/settings.json"));
    }

    #[test]
    fn store_writes_only_after_the_delay_and_never_without_a_path() {
        let path = temp_path("store");
        let mut store = Store::default();
        store.settings.high_contrast = true;
        store.mark_dirty();
        store.flush(false, true);
        assert!(!store.is_dirty());
        assert!(!path.exists(), "no path, no write");

        store.enable(path.clone(), Settings::default());
        store.settings.zoom_percent = 150.0;
        store.mark_dirty();
        store.flush(false, false);
        assert!(!path.exists(), "waits for the delay");
        store.flush(true, false);
        assert!(!path.exists(), "waits while a button is held");
        store.flush(false, true);
        assert_eq!(load(&path).settings.zoom_percent, 150.0);
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn window_geometry_is_remembered_and_restored() {
        let mut store = Store::default();
        let info = egui::ViewportInfo {
            inner_rect: Some(egui::Rect::from_min_size(
                egui::pos2(50.0, 80.0),
                egui::vec2(1300.0, 820.0),
            )),
            outer_rect: Some(egui::Rect::from_min_size(
                egui::pos2(50.0, 52.0),
                egui::vec2(1300.0, 848.0),
            )),
            ..Default::default()
        };
        store.observe_window(&info);
        assert!(store.is_dirty());
        let window = store.settings.window.expect("remembered");
        assert_eq!(window.size, [1300.0, 820.0]);
        assert_eq!(window.position, Some([50.0, 52.0]));
        let viewport = viewport_builder(&store.settings);
        assert_eq!(viewport.inner_size, Some(egui::vec2(1300.0, 820.0)));
        assert_eq!(viewport.position, Some(egui::pos2(50.0, 52.0)));
        // Too-small or maximised windows are not remembered.
        let mut other = Store::default();
        other.observe_window(&egui::ViewportInfo {
            inner_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(300.0, 200.0),
            )),
            ..Default::default()
        });
        assert!(other.settings.window.is_none());
        other.observe_window(&egui::ViewportInfo {
            maximized: Some(true),
            inner_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(2000.0, 1200.0),
            )),
            ..Default::default()
        });
        assert!(other.settings.window.is_none());
        // No remembered geometry: the designed default size.
        let fresh = viewport_builder(&Settings::default());
        assert_eq!(fresh.inner_size, Some(egui::vec2(1440.0, 900.0)));
        assert_eq!(fresh.position, None);
    }

    const VARIANTS: [(bool, bool); 4] =
        [(true, false), (false, false), (true, true), (false, true)];

    fn name((dark, hc): (bool, bool)) -> String {
        format!(
            "{}{}",
            if dark { "dark" } else { "light" },
            if hc { "+high-contrast" } else { "" }
        )
    }

    #[test]
    fn contrast_function_matches_known_wcag_values() {
        assert!((contrast(egui::Color32::BLACK, egui::Color32::WHITE) - 21.0).abs() < 1e-9);
        assert!((contrast(egui::Color32::WHITE, egui::Color32::WHITE) - 1.0).abs() < 1e-9);
        // #767676 on white is the classic 4.54:1.
        let ratio = contrast(egui::Color32::from_gray(0x76), egui::Color32::WHITE);
        assert!((ratio - 4.54).abs() < 0.01, "{ratio}");
    }

    #[test]
    fn text_has_at_least_4_5_to_1_in_every_theme() {
        for variant in VARIANTS {
            let v = visuals_for(variant.0, variant.1, false);
            let backgrounds = [
                v.panel_fill,
                v.window_fill,
                v.extreme_bg_color,
                v.faint_bg_color,
            ];
            let check = |what: &str, fg: egui::Color32, bg: egui::Color32| {
                let ratio = contrast(fg, bg);
                assert!(
                    ratio >= 4.5,
                    "{}: {what} {ratio:.2}:1 (fg {fg:?} bg {bg:?})",
                    name(variant)
                );
            };
            for bg in backgrounds {
                check("body text", v.widgets.noninteractive.fg_stroke.color, bg);
                check("weak (help) text", v.weak_text_color(), bg);
                check("link", v.hyperlink_color, bg);
                check("warning", v.warn_fg_color, bg);
                check("error", v.error_fg_color, bg);
                check("accent text", v.selection.stroke.color, v.selection.bg_fill);
            }
            for state in [
                &v.widgets.inactive,
                &v.widgets.hovered,
                &v.widgets.active,
                &v.widgets.open,
            ] {
                check("button text", state.fg_stroke.color, state.weak_bg_fill);
            }
            check(
                "selected text",
                v.selection.stroke.color,
                v.selection.bg_fill,
            );
        }
    }

    #[test]
    fn field_and_button_borders_and_focus_have_at_least_3_to_1() {
        // Negative control: the previous dark theme (default egui borders on the
        // same panel colour) is exactly what this test must reject.
        let old = egui::Visuals::dark();
        let old_ratio = contrast(old.widgets.inactive.bg_stroke.color, rgb(27, 31, 39));
        assert!(old_ratio < 3.0, "{old_ratio:.2}");
        for variant in VARIANTS {
            let v = visuals_for(variant.0, variant.1, false);
            let surfaces = [v.panel_fill, v.window_fill, v.extreme_bg_color];
            for (what, stroke) in [
                ("inactive border", v.widgets.inactive.bg_stroke),
                ("hovered border", v.widgets.hovered.bg_stroke),
                (
                    "keyboard focus / pressed border",
                    v.widgets.active.bg_stroke,
                ),
                ("open border", v.widgets.open.bg_stroke),
                ("selection outline", v.selection.stroke),
            ] {
                for surface in surfaces {
                    let ratio = contrast(stroke.color, surface);
                    assert!(
                        ratio >= 3.0,
                        "{}: {what} {ratio:.2}:1 against {surface:?}",
                        name(variant)
                    );
                }
            }
            // A selected row is told apart from an unselected one by more than
            // its fill: the outline contrasts with the fill too.
            assert!(contrast(v.selection.stroke.color, v.selection.bg_fill) >= 3.0);
            // Focus must differ from the resting border.
            assert_ne!(
                v.widgets.active.bg_stroke.color,
                v.widgets.inactive.bg_stroke.color
            );
        }
    }

    #[test]
    fn disabled_controls_are_readable_but_clearly_different() {
        for variant in VARIANTS {
            let v = visuals_for(variant.0, variant.1, false);
            let fade = v.fade_out_to_color();
            let text = v.widgets.inactive.fg_stroke.color;
            let fill = v.widgets.inactive.weak_bg_fill;
            let (dim_text, dim_fill) = (
                egui::ecolor::tint_color_towards(text, fade),
                egui::ecolor::tint_color_towards(fill, fade),
            );
            let dim = contrast(dim_text, dim_fill);
            assert!(dim >= 4.5, "{}: disabled text {dim:.2}:1", name(variant));
            let on_panel = contrast(dim_text, v.panel_fill);
            assert!(
                on_panel >= 4.5,
                "{}: disabled on panel {on_panel:.2}:1",
                name(variant)
            );
            assert_ne!(dim_text, text, "{}", name(variant));
            let enabled = contrast(text, fill);
            assert!(
                enabled >= dim + 1.5 || (enabled - dim).abs() > 1.0,
                "{}: disabled ({dim:.2}) too close to enabled ({enabled:.2})",
                name(variant)
            );
        }
    }

    #[test]
    fn smallest_font_is_at_least_11_points_at_every_text_size() {
        for percent in [100.0, 125.0, 150.0] {
            let settings = Settings {
                text_percent: percent,
                ..Settings::default()
            };
            let style = style_for(true, &settings);
            for (text_style, font) in &style.text_styles {
                assert!(
                    font.size >= MIN_FONT,
                    "{text_style:?} {} at {percent}%",
                    font.size
                );
            }
            assert!(
                style.text_styles[&egui::TextStyle::Small].size
                    >= MIN_FONT * percent / 100.0 - 0.01
            );
        }
    }

    #[test]
    fn no_source_file_draws_text_smaller_than_11_points() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut offenders = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for marker in ["FontId::proportional(", "FontId::monospace(", ".size("] {
                for (at, _) in text.match_indices(marker) {
                    let rest = &text[at + marker.len()..];
                    let number: String = rest
                        .chars()
                        .take_while(|c| c.is_ascii_digit() || *c == '.')
                        .collect();
                    if let Ok(size) = number.parse::<f32>() {
                        if size < MIN_FONT {
                            offenders.push(format!("{} {marker}{number}", path.display()));
                        }
                    }
                }
            }
        }
        assert!(offenders.is_empty(), "{offenders:#?}");
    }

    #[test]
    fn apply_sets_theme_zoom_and_motion() {
        let ctx = egui::Context::default();
        let light = Settings {
            theme: ThemeChoice::Light,
            zoom_percent: 150.0,
            reduce_motion: true,
            high_contrast: true,
            ..Settings::default()
        };
        apply(&ctx, &light);
        let _ = ctx.run(Default::default(), |_| {});
        assert_eq!(ctx.theme(), egui::Theme::Light);
        assert_eq!(ctx.zoom_factor(), 1.5);
        let style = ctx.style();
        assert!(!style.visuals.dark_mode);
        assert_eq!(style.visuals.panel_fill, egui::Color32::WHITE);
        assert_eq!(style.animation_time, 0.0);
        assert!(!style.visuals.text_cursor.blink);
        apply(&ctx, &Settings::default());
        let _ = ctx.run(Default::default(), |_| {});
        assert_eq!(ctx.theme(), egui::Theme::Dark);
        assert_eq!(ctx.zoom_factor(), 1.0);
        assert!(ctx.style().animation_time > 0.0);
    }

    #[test]
    fn settings_window_has_named_accessible_controls() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        apply(&ctx, &Settings::default());
        let mut settings = Settings::default();
        let mut run = || {
            ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    settings_body(ui, &mut settings);
                });
            })
        };
        let _ = run();
        let output = run();
        let (unnamed, small) = a11y::audit(&output);
        assert!(unnamed.is_empty(), "{unnamed:?}");
        assert!(small.is_empty(), "{small:?}");
        let update = output.platform_output.accesskit_update.unwrap();
        let labels: Vec<_> = update
            .nodes
            .iter()
            .filter_map(|(_, node)| node.label().map(str::to_owned))
            .collect();
        for wanted in [
            "Teema: Tumma",
            "Teema: Vaalea",
            "Teema: Seuraa järjestelmää",
            "Tekstikoko",
            "Käyttöliittymän zoomaus",
            "Korkea kontrasti",
            "Vähennä liikettä",
            "Palauta oletukset",
        ] {
            assert!(
                labels.iter().any(|label| label == wanted),
                "{wanted}: {labels:?}"
            );
        }
    }

    #[test]
    fn cmd_comma_opens_settings_and_is_listed_in_the_shortcut_help() {
        let ctx = egui::Context::default();
        let modifiers = egui::Modifiers::COMMAND;
        let mut hit = false;
        let _ = ctx.run(
            egui::RawInput {
                modifiers,
                events: vec![egui::Event::Key {
                    key: egui::Key::Comma,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            },
            |ctx| hit = ctx.input_mut(read_shortcut),
        );
        assert!(hit);
        assert!(crate::shortcuts::SHORTCUTS
            .iter()
            .any(|shortcut| shortcut.keys == "Cmd+," && shortcut.action.contains("Asetukset")));
    }

    #[test]
    fn studio_opens_settings_with_cmd_comma_and_remembers_the_level() {
        let ctx = egui::Context::default();
        let mut studio = crate::Studio::default();
        let modifiers = egui::Modifiers::COMMAND;
        let mut texts = String::new();
        for frame in 0..3 {
            let events = if frame == 0 {
                vec![egui::Event::Key {
                    key: egui::Key::Comma,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }]
            } else {
                vec![]
            };
            let output = ctx.run(
                egui::RawInput {
                    modifiers: if frame == 0 {
                        modifiers
                    } else {
                        Default::default()
                    },
                    events,
                    ..Default::default()
                },
                |ctx| studio.app_settings_ui(ctx),
            );
            texts = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("|");
        }
        assert!(studio.settings.window_open);
        assert!(
            texts.contains("Asetukset") && texts.contains("Korkea kontrasti"),
            "{texts}"
        );

        assert_eq!(studio.ui_level, crate::ui_levels::UiLevel::Script);
        studio.ui_level = crate::ui_levels::UiLevel::Deep;
        studio.remember_level();
        assert_eq!(studio.settings.settings.ui_level, 3);
        assert!(studio.settings.is_dirty());
        assert_eq!(
            crate::ui_levels::UiLevel::from_number(studio.settings.settings.ui_level),
            Some(crate::ui_levels::UiLevel::Deep)
        );
        assert_eq!(crate::ui_levels::UiLevel::from_number(0), None);
    }
}
