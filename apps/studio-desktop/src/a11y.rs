//! Accessible names and minimum hit targets for the egui widgets.
//!
//! egui names buttons, checkboxes and labelled combo boxes from their text, but
//! a `DragValue`, an unlabelled `Slider`, a `TextEdit` or a `ComboBox` created
//! with `from_id_salt` reaches VoiceOver without a name. `named` gives such a
//! control the same Finnish name that the visible text next to it shows.
use eframe::egui;

/// Smallest clickable size in points (WCAG 2.5.8 target size, minimum).
pub(crate) const MIN_TARGET: f32 = 24.0;

/// A single-line text field at least [`MIN_TARGET`] tall.
pub(crate) fn line(text: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text).min_size(egui::vec2(0.0, MIN_TARGET))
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

/// Roles a pointer or keyboard user acts on.
#[cfg(test)]
pub(crate) fn interactive(role: egui::accesskit::Role) -> bool {
    use egui::accesskit::Role;
    matches!(
        role,
        Role::Button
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
