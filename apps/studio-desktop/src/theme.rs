//! Design tokens of the interface: colours, spacing and radii for the dark,
//! light and high-contrast themes, plus the application's own keyboard focus
//! ring. `settings` turns the tokens into egui visuals; `components` draws the
//! widget variants egui has no styling for.
use eframe::egui::{self, Color32};
use std::sync::Arc;

/// Spacing steps in points.
pub(crate) const SPACE_1: f32 = 4.0;
pub(crate) const SPACE_2: f32 = 8.0;
pub(crate) const SPACE_3: f32 = 12.0;
/// Corner radius of buttons, cards, windows and menus.
pub(crate) const RADIUS: u8 = 8;
/// Corner radius of egui's own widgets. Smaller than [`RADIUS`], because the
/// same value also rounds the check box square, which would look like a radio
/// button at 8 points.
pub(crate) const WIDGET_RADIUS: u8 = 4;
/// Width of the keyboard focus ring.
pub(crate) const FOCUS_WIDTH: f32 = 2.0;

/// Accent for painting on the timeline and stage overlays, which stay dark in
/// every theme.
pub(crate) const ACCENT_ON_DARK: Color32 = rgb(240, 180, 65);
/// Background of the timeline ruler and lanes, dark in every theme.
pub(crate) const TIMELINE_BG: Color32 = rgb(23, 24, 29);

/// Every colour of one theme variant.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tokens {
    pub dark: bool,
    /// Side panels.
    pub panel: Color32,
    /// Floating windows and menus.
    pub window: Color32,
    /// Text fields.
    pub field: Color32,
    /// Area behind the stage.
    pub canvas: Color32,
    /// Top toolbar.
    pub toolbar: Color32,
    /// Alternating rows and cards.
    pub faint: Color32,
    /// Secondary buttons and other controls at rest, hovered and pressed.
    pub control: Color32,
    pub control_hover: Color32,
    pub control_pressed: Color32,
    pub border: Color32,
    pub border_hover: Color32,
    /// Decorative line between areas; not needed to identify anything.
    pub separator: Color32,
    pub text: Color32,
    pub button_text: Color32,
    pub muted: Color32,
    /// Primary action fill and the text on it.
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    pub on_accent: Color32,
    pub selected_fill: Color32,
    pub selected_text: Color32,
    pub focus: Color32,
    /// Destructive action fill and the text on it.
    pub danger: Color32,
    pub danger_hover: Color32,
    pub danger_pressed: Color32,
    pub on_danger: Color32,
    /// Items made by staging rules; always paired with a dashed outline and "S".
    pub rule: Color32,
    pub link: Color32,
    pub warn: Color32,
    pub error: Color32,
    /// Colour disabled widgets fade towards.
    pub fade: Color32,
    pub border_width: f32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

const DARK: Tokens = Tokens {
    dark: true,
    panel: rgb(31, 33, 40),
    window: rgb(31, 33, 40),
    field: rgb(23, 24, 29),
    canvas: rgb(23, 24, 29),
    toolbar: rgb(31, 33, 40),
    faint: rgb(33, 36, 43),
    control: rgb(42, 45, 54),
    control_hover: rgb(53, 57, 71),
    control_pressed: rgb(74, 68, 50),
    border: rgb(125, 130, 147),
    border_hover: rgb(169, 167, 179),
    separator: rgb(52, 55, 67),
    text: rgb(242, 239, 232),
    button_text: Color32::WHITE,
    muted: rgb(169, 167, 179),
    accent: rgb(240, 180, 65),
    accent_hover: rgb(247, 198, 104),
    accent_pressed: rgb(220, 159, 44),
    on_accent: rgb(28, 26, 34),
    selected_fill: rgb(69, 58, 32),
    selected_text: rgb(255, 210, 122),
    focus: rgb(240, 180, 65),
    danger: rgb(255, 154, 146),
    danger_hover: rgb(255, 180, 173),
    danger_pressed: rgb(238, 125, 116),
    on_danger: rgb(28, 26, 34),
    rule: rgb(127, 200, 184),
    link: rgb(130, 190, 255),
    warn: rgb(255, 166, 87),
    error: rgb(255, 130, 130),
    fade: rgb(40, 40, 40),
    border_width: 1.0,
};

const LIGHT: Tokens = Tokens {
    dark: false,
    panel: rgb(243, 241, 236),
    window: Color32::WHITE,
    field: Color32::WHITE,
    canvas: Color32::WHITE,
    toolbar: Color32::WHITE,
    faint: rgb(235, 232, 225),
    control: rgb(239, 236, 230),
    control_hover: rgb(223, 219, 209),
    control_pressed: rgb(243, 217, 156),
    border: rgb(111, 107, 120),
    border_hover: rgb(61, 58, 70),
    separator: rgb(201, 197, 188),
    text: rgb(28, 26, 34),
    button_text: rgb(28, 26, 34),
    muted: rgb(85, 82, 95),
    accent: rgb(240, 180, 65),
    accent_hover: rgb(245, 195, 99),
    accent_pressed: rgb(217, 154, 36),
    on_accent: rgb(28, 26, 34),
    selected_fill: rgb(251, 226, 171),
    selected_text: rgb(92, 60, 0),
    focus: rgb(122, 80, 0),
    danger: rgb(168, 28, 28),
    danger_hover: rgb(143, 21, 21),
    danger_pressed: rgb(118, 15, 15),
    on_danger: Color32::WHITE,
    rule: rgb(20, 104, 90),
    link: rgb(0, 80, 170),
    warn: rgb(122, 74, 0),
    error: rgb(170, 20, 20),
    fade: rgb(50, 50, 50),
    border_width: 1.0,
};

const DARK_HIGH_CONTRAST: Tokens = Tokens {
    dark: true,
    panel: Color32::BLACK,
    window: rgb(8, 8, 8),
    field: Color32::BLACK,
    canvas: Color32::BLACK,
    toolbar: rgb(8, 8, 8),
    faint: rgb(22, 22, 22),
    control: rgb(30, 30, 30),
    control_hover: rgb(55, 55, 55),
    control_pressed: rgb(0, 70, 150),
    border: Color32::WHITE,
    border_hover: rgb(255, 235, 59),
    separator: rgb(150, 150, 150),
    text: Color32::WHITE,
    button_text: Color32::WHITE,
    muted: rgb(210, 210, 210),
    accent: rgb(255, 235, 59),
    accent_hover: rgb(255, 243, 140),
    accent_pressed: rgb(230, 208, 20),
    on_accent: Color32::BLACK,
    selected_fill: rgb(0, 60, 130),
    selected_text: rgb(255, 235, 59),
    focus: rgb(255, 235, 59),
    danger: rgb(255, 160, 160),
    danger_hover: rgb(255, 190, 190),
    danger_pressed: rgb(255, 125, 125),
    on_danger: Color32::BLACK,
    rule: rgb(140, 240, 220),
    link: rgb(140, 200, 255),
    warn: rgb(255, 210, 90),
    error: rgb(255, 140, 140),
    fade: Color32::BLACK,
    border_width: 1.5,
};

const LIGHT_HIGH_CONTRAST: Tokens = Tokens {
    dark: false,
    panel: Color32::WHITE,
    window: Color32::WHITE,
    field: Color32::WHITE,
    canvas: Color32::WHITE,
    toolbar: Color32::WHITE,
    faint: rgb(238, 238, 238),
    control: rgb(232, 232, 232),
    control_hover: rgb(205, 215, 230),
    control_pressed: rgb(170, 210, 255),
    border: Color32::BLACK,
    border_hover: rgb(0, 40, 140),
    separator: rgb(90, 90, 90),
    text: Color32::BLACK,
    button_text: Color32::BLACK,
    muted: rgb(40, 40, 40),
    accent: rgb(0, 40, 140),
    accent_hover: rgb(0, 55, 180),
    accent_pressed: rgb(0, 25, 95),
    on_accent: Color32::WHITE,
    selected_fill: rgb(200, 225, 255),
    selected_text: Color32::BLACK,
    focus: rgb(0, 40, 140),
    danger: rgb(150, 0, 0),
    danger_hover: rgb(120, 0, 0),
    danger_pressed: rgb(95, 0, 0),
    on_danger: Color32::WHITE,
    rule: rgb(0, 80, 68),
    link: rgb(0, 40, 160),
    warn: rgb(110, 60, 0),
    error: rgb(150, 0, 0),
    fade: rgb(60, 60, 60),
    border_width: 1.5,
};

pub(crate) const fn tokens(dark: bool, high_contrast: bool) -> &'static Tokens {
    match (dark, high_contrast) {
        (true, false) => &DARK,
        (true, true) => &DARK_HIGH_CONTRAST,
        (false, false) => &LIGHT,
        (false, true) => &LIGHT_HIGH_CONTRAST,
    }
}

/// The tokens behind the visuals in force. The panel colour is different in
/// all four variants, so it identifies the variant.
pub(crate) fn tokens_of(visuals: &egui::Visuals) -> &'static Tokens {
    let high_contrast = visuals.panel_fill == tokens(visuals.dark_mode, true).panel;
    tokens(visuals.dark_mode, high_contrast)
}

/// Draws the application's focus ring around the focused widget. egui styles a
/// focused widget like a pressed one; the ring tells the two apart.
fn paint_focus_ring(ctx: &egui::Context) {
    let Some(id) = ctx.memory(|memory| memory.focused()) else {
        return;
    };
    let Some(response) = ctx.read_response(id) else {
        return;
    };
    // The visible part only, so a half scrolled-out widget gets no stray ring.
    let rect = response.interact_rect;
    if !rect.is_positive() {
        return;
    }
    let focus = tokens_of(&ctx.style().visuals).focus;
    ctx.layer_painter(response.layer_id).rect_stroke(
        rect.expand(1.0),
        egui::CornerRadius::same(RADIUS),
        egui::Stroke::new(FOCUS_WIDTH, focus),
        egui::StrokeKind::Outside,
    );
}

/// Registers the focus ring once per context.
pub(crate) fn install_focus_ring(ctx: &egui::Context) {
    let id = egui::Id::new("koeta_focus_ring");
    if ctx.data_mut(|data| std::mem::replace(data.get_temp_mut_or(id, false), true)) {
        return;
    }
    ctx.on_end_pass("koeta_focus_ring", Arc::new(paint_focus_ring));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::contrast;

    const VARIANTS: [(bool, bool); 4] =
        [(true, false), (false, false), (true, true), (false, true)];

    fn surfaces(t: &Tokens) -> [Color32; 6] {
        [t.panel, t.window, t.field, t.canvas, t.toolbar, t.faint]
    }

    #[track_caller]
    fn at_least(minimum: f64, what: &str, variant: (bool, bool), fg: Color32, bg: Color32) {
        let ratio = contrast(fg, bg);
        assert!(
            ratio >= minimum,
            "dark/hc {variant:?}: {what} {ratio:.2}:1 (fg {fg:?} bg {bg:?})"
        );
    }

    #[test]
    fn token_text_colours_reach_4_5_to_1() {
        for variant in VARIANTS {
            let t = tokens(variant.0, variant.1);
            for surface in surfaces(t) {
                for (what, colour) in [
                    ("text", t.text),
                    ("muted", t.muted),
                    ("rule", t.rule),
                    ("link", t.link),
                    ("warn", t.warn),
                    ("error", t.error),
                ] {
                    at_least(4.5, what, variant, colour, surface);
                }
            }
            for fill in [t.control, t.control_hover, t.control_pressed] {
                at_least(4.5, "button text", variant, t.button_text, fill);
            }
            for fill in [t.accent, t.accent_hover, t.accent_pressed] {
                at_least(4.5, "primary button", variant, t.on_accent, fill);
            }
            for fill in [t.danger, t.danger_hover, t.danger_pressed] {
                at_least(4.5, "danger button", variant, t.on_danger, fill);
            }
            at_least(4.5, "selected", variant, t.selected_text, t.selected_fill);
        }
    }

    #[test]
    fn token_outlines_reach_3_to_1() {
        for variant in VARIANTS {
            let t = tokens(variant.0, variant.1);
            for surface in surfaces(t) {
                at_least(3.0, "focus ring", variant, t.focus, surface);
                at_least(3.0, "border", variant, t.border, surface);
                at_least(3.0, "selection outline", variant, t.selected_text, surface);
            }
        }
        for variant in VARIANTS {
            let t = tokens(variant.0, variant.1);
            at_least(3.0, "timeline accent", variant, ACCENT_ON_DARK, TIMELINE_BG);
            // The light amber fill is pale against white; the primary button
            // therefore has an outline, which is checked here.
            at_least(3.0, "primary outline", variant, t.focus, t.panel);
        }
    }

    #[test]
    fn visuals_map_back_to_their_tokens() {
        for (dark, high_contrast) in VARIANTS {
            let visuals = crate::settings::visuals_for(dark, high_contrast, false);
            assert!(std::ptr::eq(
                tokens_of(&visuals),
                tokens(dark, high_contrast)
            ));
        }
    }

    #[test]
    fn focus_ring_is_painted_around_the_focused_widget_only() {
        let ctx = egui::Context::default();
        crate::settings::apply(&ctx, &crate::settings::Settings::default());
        let ring = tokens(true, false).focus;
        let rings = |focus: bool| {
            let output = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let button = ui.button("Kohde");
                    if focus {
                        button.request_focus();
                    } else {
                        button.surrender_focus();
                    }
                });
            });
            output
                .shapes
                .iter()
                .filter(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Rect(r)
                        if r.stroke.color == ring && r.stroke_kind == egui::StrokeKind::Outside)
                })
                .count()
        };
        rings(true);
        // Applying again must not register a second ring.
        crate::settings::apply(&ctx, &crate::settings::Settings::default());
        assert_eq!(rings(true), 1);
        rings(false);
        assert_eq!(rings(false), 0);
    }
}
