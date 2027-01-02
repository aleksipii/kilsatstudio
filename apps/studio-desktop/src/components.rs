//! Reusable widgets egui has no styling for: primary, secondary and danger
//! buttons (with selected, disabled-with-reason and busy states), cards and the
//! stage step bar. Colours come from `theme`; the keyboard focus ring is drawn
//! by `theme` for every widget.
use crate::{
    a11y::{self, Named},
    theme::{self, Tokens},
};
use eframe::egui::{self, Color32};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    Primary,
    Secondary,
    Danger,
}

/// A button with a meaning. Add it with `ui.add(...)`.
#[must_use]
pub(crate) struct ActionButton<'a> {
    label: &'a str,
    variant: Variant,
    disabled_reason: Option<&'a str>,
    busy: bool,
    selected: Option<bool>,
}

impl<'a> ActionButton<'a> {
    fn new(label: &'a str, variant: Variant) -> Self {
        Self {
            label,
            variant,
            disabled_reason: None,
            busy: false,
            selected: None,
        }
    }

    /// The one main action of a screen.
    pub(crate) fn primary(label: &'a str) -> Self {
        Self::new(label, Variant::Primary)
    }

    /// Any other action.
    pub(crate) fn secondary(label: &'a str) -> Self {
        Self::new(label, Variant::Secondary)
    }

    /// An action that removes something.
    pub(crate) fn danger(label: &'a str) -> Self {
        Self::new(label, Variant::Danger)
    }

    /// `Some(reason)` disables the button and explains why on hover and to
    /// screen readers.
    pub(crate) fn disabled(mut self, reason: Option<&'a str>) -> Self {
        self.disabled_reason = reason.filter(|reason| !reason.is_empty());
        self
    }

    /// The action is running: a spinner is shown and it cannot be started again.
    pub(crate) fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// Makes this one choice of several; the chosen one gets an outline and a
    /// check mark, not only a colour.
    pub(crate) fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }
}

/// Fill, text and outline of a variant at rest, hovered and pressed.
fn colours(t: &Tokens, variant: Variant) -> Option<([Color32; 3], Color32, Color32)> {
    match variant {
        Variant::Primary => Some((
            [t.accent, t.accent_hover, t.accent_pressed],
            t.on_accent,
            t.focus,
        )),
        Variant::Danger => Some((
            [t.danger, t.danger_hover, t.danger_pressed],
            t.on_danger,
            t.danger_pressed,
        )),
        Variant::Secondary => None,
    }
}

impl egui::Widget for ActionButton<'_> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let t = theme::tokens_of(ui.visuals());
        let enabled = ui.is_enabled() && self.disabled_reason.is_none() && !self.busy;
        let selected = self.selected == Some(true);
        let saved_widgets = ui.visuals().widgets.clone();
        let saved_padding = ui.spacing().button_padding;
        // A disabled or busy button looks neutral: a faded accent fill would
        // neither read well nor look unavailable.
        if enabled {
            let style = if selected {
                Some(([t.selected_fill; 3], t.selected_text, t.selected_text))
            } else {
                colours(t, self.variant)
            };
            if let Some((fills, text, outline)) = style {
                let widgets = &mut ui.visuals_mut().widgets;
                for (state, fill) in [
                    (&mut widgets.inactive, fills[0]),
                    (&mut widgets.hovered, fills[1]),
                    (&mut widgets.active, fills[2]),
                ] {
                    state.weak_bg_fill = fill;
                    state.fg_stroke.color = text;
                    state.bg_stroke =
                        egui::Stroke::new(if selected { 2.0 } else { t.border_width }, outline);
                }
            }
        }
        let marked = selected || self.busy;
        if marked {
            // Room for the check mark or spinner left of the text.
            ui.spacing_mut().button_padding.x += theme::SPACE_3 + theme::SPACE_1;
        }
        let mut button = egui::Button::new(self.label)
            .corner_radius(theme::RADIUS)
            .min_size(egui::vec2(0.0, a11y::MIN_TARGET));
        if let Some(selected) = self.selected {
            button = button.selected(selected);
            if selected && enabled {
                button = button.fill(t.selected_fill);
            }
        }
        let mut response = ui.add_enabled(enabled, button);
        let padding = ui.spacing().button_padding.x;
        ui.visuals_mut().widgets = saved_widgets;
        ui.spacing_mut().button_padding = saved_padding;
        if marked && ui.is_rect_visible(response.rect) {
            let slot = egui::Rect::from_center_size(
                egui::pos2(
                    response.rect.left() + padding / 2.0 + 1.0,
                    response.rect.center().y,
                ),
                egui::Vec2::splat(12.0),
            );
            if !self.busy {
                paint_check(ui.painter(), slot, t.selected_text);
            } else if ui.style().animation_time > 0.0 {
                egui::Spinner::new().paint_at(ui, slot);
            } else {
                // Reduced motion: a still ring instead of a spinner.
                ui.painter().circle_stroke(
                    slot.center(),
                    5.0,
                    egui::Stroke::new(2.0_f32, ui.visuals().text_color()),
                );
            }
        }
        if self.busy {
            response = response.named(format!("{}, käynnissä", self.label));
        }
        if let Some(reason) = self.disabled_reason {
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_description(reason.to_owned())
            });
            response = response.on_disabled_hover_text(reason);
        }
        response
    }
}

/// A short visible line for a longer explanation, which stays available on
/// hover and is what screen readers read.
pub(crate) fn note(ui: &mut egui::Ui, short: impl Into<egui::WidgetText>, full: &str) {
    ui.add(egui::Label::new(short).wrap())
        .on_hover_text(full)
        .named(full);
}

fn paint_check(painter: &egui::Painter, rect: egui::Rect, colour: Color32) {
    let at = |x: f32, y: f32| rect.min + egui::vec2(rect.width() * x, rect.height() * y);
    painter.add(egui::Shape::line(
        vec![at(0.1, 0.55), at(0.4, 0.82), at(0.92, 0.22)],
        egui::Stroke::new(2.0_f32, colour),
    ));
}

/// A raised group of related content. A selected card has a thick outline and a
/// check mark in its corner.
pub(crate) fn card<R>(
    ui: &mut egui::Ui,
    selected: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let t = theme::tokens_of(ui.visuals());
    let stroke = if selected {
        egui::Stroke::new(2.0_f32, t.selected_text)
    } else {
        egui::Stroke::new(1.0_f32, t.separator)
    };
    let response = egui::Frame::new()
        .fill(t.faint)
        .stroke(stroke)
        .corner_radius(theme::RADIUS)
        // The thicker outline takes its room from the margin, so selecting a
        // card does not move its neighbours.
        .inner_margin(theme::SPACE_3 - stroke.width)
        .show(ui, add);
    if selected {
        let corner = response.response.rect.right_top() + egui::vec2(-12.0, 12.0);
        paint_check(
            ui.painter(),
            egui::Rect::from_center_size(corner, egui::Vec2::splat(12.0)),
            t.selected_text,
        );
    }
    response
}

/// Where a workflow stage stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StageState<'a> {
    Done,
    Current,
    Upcoming,
    /// Not reachable yet, with the reason. No stage of the shell is blocked:
    /// every tool stays reachable.
    #[cfg_attr(not(test), allow(dead_code))]
    Blocked(&'a str),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Stage<'a> {
    pub label: &'a str,
    /// Hover text of a reachable stage.
    pub hint: &'a str,
    pub state: StageState<'a>,
}

/// Numbered workflow steps, added to the current layout (the caller provides
/// the row). Returns one response per stage.
pub(crate) fn stage_bar(ui: &mut egui::Ui, stages: &[Stage<'_>]) -> Vec<egui::Response> {
    stages
        .iter()
        .enumerate()
        .map(|(index, stage)| stage_step(ui, index + 1, stage))
        .collect()
}

fn stage_step(ui: &mut egui::Ui, number: usize, stage: &Stage<'_>) -> egui::Response {
    let t = theme::tokens_of(ui.visuals());
    let current = stage.state == StageState::Current;
    let blocked = match stage.state {
        StageState::Blocked(reason) => Some(reason),
        _ => None,
    };
    let enabled = ui.is_enabled() && blocked.is_none();
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text_colour = if current { t.text } else { t.muted };
    let label = ui
        .painter()
        .layout_no_wrap(stage.label.to_owned(), font.clone(), text_colour);
    let circle = (font.size * 1.7).max(22.0);
    let size = egui::vec2(
        theme::SPACE_2 + circle + theme::SPACE_2 + label.size().x + theme::SPACE_3,
        (circle + theme::SPACE_2).max(a11y::MIN_TARGET),
    );
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(size, sense);
    let state = match stage.state {
        StageState::Done => "valmis",
        StageState::Current => "nykyinen",
        StageState::Upcoming => "tulossa",
        StageState::Blocked(_) => "ei vielä käytettävissä",
    };
    let name = format!("{number} {}, {state}", stage.label);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, enabled, current, &name)
    });
    let painter = ui.painter();
    if current || (enabled && response.hovered()) {
        painter.rect_filled(rect, rect.height() / 2.0, t.control);
    }
    if current {
        painter.rect_stroke(
            rect,
            rect.height() / 2.0,
            egui::Stroke::new(t.border_width, t.border),
            egui::StrokeKind::Inside,
        );
    }
    let centre = egui::pos2(rect.left() + theme::SPACE_2 + circle / 2.0, rect.center().y);
    let (fill, mark) = match stage.state {
        StageState::Current => (t.accent, t.on_accent),
        _ => (t.control, text_colour),
    };
    painter.circle(
        centre,
        circle / 2.0,
        fill,
        egui::Stroke::new(1.0_f32, if enabled { t.border } else { t.separator }),
    );
    if stage.state == StageState::Done {
        paint_check(
            painter,
            egui::Rect::from_center_size(centre, egui::Vec2::splat(circle * 0.55)),
            mark,
        );
    } else {
        painter.text(centre, egui::Align2::CENTER_CENTER, number, font, mark);
    }
    painter.galley(
        egui::pos2(
            centre.x + circle / 2.0 + theme::SPACE_2,
            rect.center().y - label.size().y / 2.0,
        ),
        label,
        text_colour,
    );
    response = a11y::tab(response, current);
    if let Some(reason) = blocked {
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_description(reason.to_owned()));
        response = response.on_hover_text(reason);
    } else {
        response = response.on_hover_text(stage.hint);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(add: impl Fn(&mut egui::Ui)) -> egui::FullOutput {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::settings::apply(&ctx, &crate::settings::Settings::default());
        let frame = || {
            ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, &add);
            })
        };
        let _ = frame();
        frame()
    }

    fn gallery(ui: &mut egui::Ui) {
        ui.add(ActionButton::primary("Tee jakso"));
        ui.add(ActionButton::secondary("Liitä teksti").selected(true));
        ui.add(ActionButton::secondary("Katu").selected(false));
        ui.add(ActionButton::danger("Poista"));
        ui.add(ActionButton::primary("Vie").disabled(Some("Tarkista ensin.")));
        ui.add(ActionButton::primary("Valmistele").busy(true));
        card(ui, true, |ui| ui.label("Margo"));
        stage_bar(
            ui,
            &[
                Stage {
                    label: "Käsikirjoitus",
                    hint: "vaihe",
                    state: StageState::Done,
                },
                Stage {
                    label: "Hahmot ja paikat",
                    hint: "vaihe",
                    state: StageState::Current,
                },
                Stage {
                    label: "Esikatselu",
                    hint: "vaihe",
                    state: StageState::Upcoming,
                },
                Stage {
                    label: "Vienti",
                    hint: "vaihe",
                    state: StageState::Blocked("Tee ensin jakso."),
                },
            ],
        );
    }

    #[test]
    fn components_are_named_large_enough_and_explain_themselves() {
        let output = run(gallery);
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
            "Tee jakso",
            "Poista",
            "Valmistele, käynnissä",
            "2 Hahmot ja paikat, nykyinen",
            "4 Vienti, ei vielä käytettävissä",
        ] {
            assert!(
                labels.iter().any(|label| label == wanted),
                "{wanted}: {labels:?}"
            );
        }
        for wanted in ["Tarkista ensin.", "Tee ensin jakso."] {
            assert!(
                update
                    .nodes
                    .iter()
                    .any(|(_, node)| node.description() == Some(wanted)),
                "{wanted}"
            );
        }
    }

    #[test]
    fn a_disabled_or_busy_button_cannot_be_used_and_the_style_is_restored() {
        run(|ui| {
            let before = (ui.visuals().widgets.clone(), ui.spacing().button_padding);
            assert!(!ui
                .add(ActionButton::primary("a").disabled(Some("syy")))
                .enabled());
            assert!(!ui.add(ActionButton::danger("b").busy(true)).enabled());
            assert!(ui
                .add(ActionButton::primary("c").disabled(Some("")))
                .enabled());
            assert!(ui
                .add(ActionButton::secondary("d").selected(true))
                .enabled());
            assert_eq!(
                (ui.visuals().widgets.clone(), ui.spacing().button_padding),
                before
            );
        });
    }
}
