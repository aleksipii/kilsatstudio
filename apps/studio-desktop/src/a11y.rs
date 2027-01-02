//! Accessible names and minimum hit targets for the egui widgets.
//!
//! egui names buttons, checkboxes and labelled combo boxes from their text, but
//! a `DragValue`, an unlabelled `Slider`, a `TextEdit` or a `ComboBox` created
//! with `from_id_salt` reaches VoiceOver without a name. `named` gives such a
//! control the same Finnish name that the visible text next to it shows.
use eframe::egui;

/// Smallest clickable size in points (WCAG 2.5.8 target size, minimum).
pub(crate) const MIN_TARGET: f32 = 28.0;

/// A single-line text field at least [`MIN_TARGET`] tall.
pub(crate) fn line(text: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text)
        .min_size(egui::vec2(0.0, MIN_TARGET))
        .vertical_align(egui::Align::Center)
}

pub(crate) trait Named {
    /// Set the AccessKit label read by screen readers.
    fn named(self, name: impl Into<String>) -> Self;
}

impl Named for egui::Response {
    fn named(self, name: impl Into<String>) -> Self {
        let name = name.into();
        self.ctx
            .accesskit_node_builder(self.id, |node| node.set_label(name));
        self
    }
}

impl<R> Named for egui::InnerResponse<R> {
    fn named(mut self, name: impl Into<String>) -> Self {
        self.response = self.response.named(name);
        self
    }
}

/// Marks a selectable label as a tab of a tab strip. egui exposes it to
/// screen readers as a button or check box; VoiceOver should say "tab, selected".
pub(crate) fn tab(response: egui::Response, selected: bool) -> egui::Response {
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_role(egui::accesskit::Role::Tab);
        node.set_selected(selected);
        node.clear_toggled();
    });
    response
}

/// Marks a selectable label as one choice of an exclusive group (radio button).
pub(crate) fn radio(response: egui::Response, selected: bool) -> egui::Response {
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_role(egui::accesskit::Role::RadioButton);
        node.set_toggled(if selected {
            egui::accesskit::Toggled::True
        } else {
            egui::accesskit::Toggled::False
        });
    });
    response
}

/// A floating window whose title bar has a close button with an accessible
/// name ("Sulje <title>"); egui's own close button reaches VoiceOver unnamed.
/// With `scroll` the body scrolls, so the window also works on short screens
/// (pass `false` when the body has its own scroll area). Escape closes
/// the window when no text field has focus.
pub(crate) fn window<R>(
    ctx: &egui::Context,
    title: &str,
    open: &mut bool,
    scroll: bool,
    configure: impl FnOnce(egui::Window<'static>) -> egui::Window<'static>,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    if !*open {
        return None;
    }
    let mut close = false;
    // Opens in the middle, not over the toolbar's corner; it can be moved.
    let window = configure(
        egui::Window::new(title.to_owned())
            .title_bar(false)
            .collapsible(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.screen_rect().center()),
    );
    let shown = window.show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(title).strong().size(15.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                close = close_button(ui, title).clicked();
            });
        });
        ui.separator();
        if scroll {
            egui::ScrollArea::vertical()
                .id_salt((title, "body"))
                .auto_shrink([false, true])
                .show(ui, body)
                .inner
        } else {
            body(ui)
        }
    });
    let typing = ctx.memory(|m| m.focused().is_some()) && ctx.wants_keyboard_input();
    if !typing && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if close {
        *open = false;
    }
    shown.and_then(|inner| inner.inner)
}

/// A painted × (the bundled fonts have no multiplication sign glyph).
fn close_button(ui: &mut egui::Ui, title: &str) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(MIN_TARGET, MIN_TARGET), egui::Sense::click());
    let visuals = ui.style().interact(&response);
    if response.hovered() {
        ui.painter().rect_filled(rect, 4.0, visuals.bg_fill);
    }
    let r = rect.shrink(7.0);
    let stroke = egui::Stroke::new(1.6_f32, visuals.fg_stroke.color);
    ui.painter()
        .line_segment([r.left_top(), r.right_bottom()], stroke);
    ui.painter()
        .line_segment([r.right_top(), r.left_bottom()], stroke);
    response
        .on_hover_text("Sulje (Esc)")
        .named(format!("Sulje {title}"))
}

/// Roles a pointer or keyboard user acts on.
#[cfg(test)]
pub(crate) fn interactive(role: egui::accesskit::Role) -> bool {
    use egui::accesskit::Role;
    matches!(
        role,
        Role::Button
            | Role::Tab
            | Role::CheckBox
            | Role::ComboBox
            | Role::Slider
            | Role::SpinButton
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::RadioButton
    )
}

/// Interactive AccessKit nodes of one frame that have no accessible name,
/// and those smaller than [`MIN_TARGET`]. Each entry describes the node.
#[cfg(test)]
pub(crate) fn audit(output: &egui::FullOutput) -> (Vec<String>, Vec<String>) {
    let mut unnamed = Vec::new();
    let mut small = Vec::new();
    let Some(update) = &output.platform_output.accesskit_update else {
        return (unnamed, small);
    };
    for (_, node) in &update.nodes {
        if !interactive(node.role()) {
            continue;
        }
        let describe = || {
            format!(
                "{:?} label={:?} value={:?} bounds={:?}",
                node.role(),
                node.label(),
                node.value(),
                node.bounds()
            )
        };
        let has_name = node.label().is_some_and(|label| !label.trim().is_empty())
            || !node.labelled_by().is_empty();
        if !has_name {
            unnamed.push(describe());
        }
        if let Some(bounds) = node.bounds() {
            // Half a point of slack for rounding of the layout.
            let limit = f64::from(MIN_TARGET) - 0.5;
            if bounds.width() < limit || bounds.height() < limit {
                small.push(describe());
            }
        }
    }
    (unnamed, small)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_and_radios_reach_accesskit_with_their_own_roles() {
        use egui::accesskit::{Role, Toggled};
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut value = 1;
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.spacing_mut().interact_size = egui::vec2(MIN_TARGET, MIN_TARGET);
                let a = ui.selectable_value(&mut value, 1, "Muokkaa");
                tab(a, true);
                let b = ui.selectable_value(&mut value, 2, "Puhe");
                tab(b, false);
                let c = ui.selectable_value(&mut value, 3, "Taso 1");
                radio(c, true);
            });
        });
        let update = output.platform_output.accesskit_update.unwrap();
        let find = |label: &str| {
            update
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .map(|(_, node)| node.clone())
                .unwrap_or_else(|| panic!("no node {label}"))
        };
        let (a, b, c) = (find("Muokkaa"), find("Puhe"), find("Taso 1"));
        assert_eq!(a.role(), Role::Tab);
        assert_eq!(a.is_selected(), Some(true));
        assert_eq!(a.toggled(), None);
        assert_eq!(b.role(), Role::Tab);
        assert_eq!(b.is_selected(), Some(false));
        assert_eq!(c.role(), Role::RadioButton);
        assert_eq!(c.toggled(), Some(Toggled::True));
    }

    #[test]
    fn named_controls_reach_accesskit_and_unnamed_ones_are_reported() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut value = 1.0;
        let mut other = 2.0;
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.spacing_mut().interact_size = egui::vec2(MIN_TARGET, MIN_TARGET);
                ui.add(egui::DragValue::new(&mut value).min_decimals(3))
                    .named("Kesto (s)");
                ui.add(egui::DragValue::new(&mut other).min_decimals(3));
                ui.add(egui::Button::new("×").small());
            });
        });
        let (unnamed, small) = audit(&output);
        assert_eq!(unnamed.len(), 1, "{unnamed:?}");
        assert_eq!(small.len(), 1, "{small:?}");
        assert!(small[0].contains("×"), "{small:?}");
        let update = output.platform_output.accesskit_update.unwrap();
        assert!(update
            .nodes
            .iter()
            .any(|(_, node)| node.label() == Some("Kesto (s)")));
    }
}
