//! Offline Finnish help, shared with the checked-in user guide.
use crate::a11y::Named;
use eframe::egui;

const GUIDE: &str = include_str!("../KAYTTOOHJE.md");

/// Limits quoted in the guide, read from the code that enforces them so the
/// help can never promise other numbers than the application uses.
fn limits() -> [(&'static str, String); 4] {
    use motion_script::auto_direction;
    [
        (
            "{{STREAM_SECONDS}}",
            motion_export::MAX_STREAMING_SECONDS.to_string(),
        ),
        (
            "{{STREAM_DEADLINE_SECONDS}}",
            // The profile the desktop export uses (export_worker).
            motion_export::StreamingProfile::full_hd_24()
                .deadline
                .as_secs()
                .to_string(),
        ),
        ("{{AUTO_LINES}}", auto_direction::MAX_LINES.to_string()),
        (
            "{{AUTO_SECONDS}}",
            (auto_direction::MAX_DURATION_SAMPLES / auto_direction::SAMPLE_RATE).to_string(),
        ),
    ]
}

/// One-line streaming limits for the export panels, from the same constants.
pub fn streaming_summary() -> String {
    format!(
        "enintään {} min / 1920×1080 / 24 fps. Ei PNG-välitiedostoja. Viennin määräaika {} min",
        motion_export::MAX_STREAMING_SECONDS / 60,
        motion_export::StreamingProfile::full_hd_24()
            .deadline
            .as_secs()
            / 60
    )
}

/// The user guide with its limits filled in.
pub fn guide() -> &'static str {
    static FILLED: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    FILLED.get_or_init(|| {
        limits()
            .iter()
            .fold(GUIDE.to_owned(), |text, (key, value)| {
                text.replace(key, value)
            })
    })
}

fn sections() -> Vec<(&'static str, &'static str)> {
    guide()
        .split("\n## ")
        .skip(1)
        .filter_map(|section| section.split_once('\n'))
        .collect()
}

pub fn show(ctx: &egui::Context, open: &mut bool, topic: &mut usize) {
    crate::a11y::window(
        ctx,
        "Käyttöohjeet · Koeta Studio",
        open,
        false,
        |window| {
            window
                .id(egui::Id::new("finnish-help"))
                .default_size(egui::vec2(700.0, 520.0))
                .min_width(280.0)
        },
        |ui| {
            let topics = sections();
            *topic = (*topic).min(topics.len().saturating_sub(1));
            ui.weak("Ohje toimii ilman verkkoyhteyttä. Valitse aihe:");
            egui::ComboBox::from_id_salt("help-topic")
                .selected_text(topics[*topic].0)
                .width(ui.available_width().min(440.0))
                .show_ui(ui, |ui| {
                    for (index, (title, _)) in topics.iter().enumerate() {
                        ui.selectable_value(topic, index, *title);
                    }
                })
                .named("Ohjeen aihe");
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt(("help-body", *topic))
                .max_height(580.0)
                .show(ui, |ui| {
                    ui.heading(topics[*topic].0);
                    for paragraph in topics[*topic].1.trim().split("\n\n") {
                        ui.label(paragraph.replace('\n', " "));
                        ui.add_space(5.0);
                    }
                });
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guide_limits_come_from_the_enforcing_constants() {
        for (key, value) in limits() {
            assert!(GUIDE.contains(key), "guide no longer quotes {key}");
            assert!(!value.is_empty());
        }
        let text = guide();
        assert!(!text.contains("{{"), "unfilled placeholder");
        let streaming = format!("24 fps / {} sekuntia", motion_export::MAX_STREAMING_SECONDS);
        assert!(text.contains(&streaming), "{streaming}");
        let deadline = motion_export::StreamingProfile::full_hd_24()
            .deadline
            .as_secs();
        assert!(deadline <= motion_export::MAX_STREAMING_DEADLINE_SECONDS);
        assert!(text.contains(&format!("Viennin\n{deadline} sekunnin määräaika")));
        assert!(streaming_summary().contains(&format!(
            "enintään {} min",
            motion_export::MAX_STREAMING_SECONDS / 60
        )));
        assert!(streaming_summary().ends_with(&format!("määräaika {} min", deadline / 60)));
        assert!(text.contains(&format!(
            "{} vuorosanaa ja {} sekuntia",
            motion_script::auto_direction::MAX_LINES,
            motion_script::auto_direction::MAX_DURATION_SAMPLES
                / motion_script::auto_direction::SAMPLE_RATE
        )));
    }

    #[test]
    fn every_help_topic_draws_offline_from_the_same_user_guide() {
        let topics = sections();
        assert_eq!(topics.len(), 13);
        for (index, (title, body)) in topics.iter().enumerate() {
            assert!(!body.trim().is_empty());
            let ctx = egui::Context::default();
            let mut open = true;
            let mut selected = index;
            // A second frame resolves the new window's initial sizing pass.
            let _ = ctx.run(Default::default(), |ctx| {
                show(ctx, &mut open, &mut selected)
            });
            {
                let output = ctx.run(Default::default(), |ctx| {
                    show(ctx, &mut open, &mut selected)
                });
                assert!(
                    output.shapes.iter().any(|shape| match &shape.shape {
                        egui::epaint::Shape::Text(text) => text.galley.text().contains(title),
                        _ => false,
                    }),
                    "missing guide topic: {title}"
                );
            }
            assert!(open);
            assert_eq!(selected, index);
        }
    }
}
