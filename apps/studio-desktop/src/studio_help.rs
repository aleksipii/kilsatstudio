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

/// The user guide with its limits and the shortcut list filled in.
pub fn guide() -> &'static str {
    static FILLED: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    FILLED.get_or_init(|| {
        limits()
            .iter()
            .fold(GUIDE.to_owned(), |text, (key, value)| {
                text.replace(key, value)
            })
            .replace("{{SHORTCUTS}}", &crate::shortcuts::guide_markdown())
    })
}

/// Topics whose title or body contains `query` (case-insensitive); all
/// topics for an empty query. Returns indexes into `topics`.
fn matching_topics(topics: &[(&str, &str)], query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    topics
        .iter()
        .enumerate()
        .filter(|(_, (title, body))| {
            query.is_empty()
                || title.to_lowercase().contains(&query)
                || body.to_lowercase().contains(&query)
        })
        .map(|(index, _)| index)
        .collect()
}

fn sections() -> Vec<(&'static str, &'static str)> {
    guide()
        .split("\n## ")
        .skip(1)
        .filter_map(|section| section.split_once('\n'))
        .collect()
}

pub fn show(ctx: &egui::Context, open: &mut bool, topic: &mut usize) {
    let query_id = egui::Id::new("finnish-help-search");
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
            let mut query: String = ui
                .data_mut(|data| data.get_temp(query_id))
                .unwrap_or_default();
            ui.weak("Ohje toimii ilman verkkoyhteyttä. Hae tai valitse aihe:");
            ui.add(
                egui::TextEdit::singleline(&mut query)
                    .hint_text("Hae ohjeesta, esim. välilyönti tai tallenna")
                    .desired_width(ui.available_width().min(440.0)),
            )
            .named("Hae ohjeesta");
            let hits = matching_topics(&topics, &query);
            ui.data_mut(|data| data.insert_temp(query_id, query.clone()));
            egui::ComboBox::from_id_salt("help-topic")
                .selected_text(topics[*topic].0)
                .width(ui.available_width().min(440.0))
                .show_ui(ui, |ui| {
                    for index in &hits {
                        ui.selectable_value(topic, *index, topics[*index].0);
                    }
                    if hits.is_empty() {
                        ui.weak("Ei osumia");
                    }
                })
                .named("Ohjeen aihe");
            if !query.trim().is_empty() {
                ui.weak(format!("{} aihetta vastaa hakua.", hits.len()));
            }
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt(("help-body", *topic))
                .max_height(580.0)
                .show(ui, |ui| {
                    ui.heading(topics[*topic].0);
                    crate::help_markdown::show(ui, topics[*topic].1);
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
        assert_eq!(topics.len(), 14);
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

    #[test]
    fn user_visible_text_only_uses_glyphs_the_bundled_fonts_have() {
        // Arrows, "⇧" and "●" render as empty boxes in the default fonts.
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |_| {});
        let mut files = vec![("KAYTTOOHJE.md".to_owned(), guide().to_owned())];
        for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if name == "studio_help.rs" {
                continue;
            }
            files.push((name, std::fs::read_to_string(&path).unwrap()));
        }
        let mut missing = Vec::new();
        for (name, text) in files {
            for line in text.lines() {
                let code = line.trim_start();
                // Comments are not drawn; glyph tests and IPA test data name
                // missing glyphs on purpose.
                if code.starts_with("//") || line.contains("has_glyph") || line.contains("ɑ") {
                    continue;
                }
                for c in line.chars().filter(|c| !c.is_ascii()) {
                    let drawn = [
                        egui::FontId::proportional(13.0),
                        egui::FontId::monospace(13.0),
                    ]
                    .iter()
                    .all(|font| ctx.fonts(|fonts| fonts.has_glyph(font, c)));
                    if !drawn {
                        missing.push(format!("{name}: {c} U+{:04X}", c as u32));
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(
            missing.is_empty(),
            "glyphs missing from the fonts: {missing:?}"
        );
    }

    #[test]
    fn the_guide_no_longer_contains_markdown_markers_after_drawing() {
        // Every topic is parsed with the same renderer the window uses.
        for (title, body) in sections() {
            for block in crate::help_markdown::blocks(body) {
                let (crate::help_markdown::Block::Paragraph(spans)
                | crate::help_markdown::Block::Item(spans)) = block;
                for span in spans {
                    assert!(!span.text.contains("**"), "{title}: {}", span.text);
                    assert!(!span.text.contains('`'), "{title}: {}", span.text);
                    assert!(!span.text.contains("{{"), "{title}: {}", span.text);
                }
            }
        }
    }

    #[test]
    fn the_shortcut_topic_and_search_find_the_documented_keys() {
        let topics = sections();
        let shortcuts = topics
            .iter()
            .find(|(title, _)| title.contains("Pikanäppäimet"))
            .expect("shortcut topic");
        assert!(shortcuts.1.contains("**Välilyönti**"));
        assert!(shortcuts.1.contains("**Cmd+Shift+S**"));
        assert!(!shortcuts.1.contains("{{"));
        let hits = matching_topics(&topics, "VÄLILYÖNTI");
        assert!(hits.contains(&13), "{hits:?}");
        assert_eq!(matching_topics(&topics, "").len(), topics.len());
        assert!(matching_topics(&topics, "xyzzy-ei-löydy").is_empty());
    }

    #[test]
    fn the_help_window_draws_bold_text_without_asterisks() {
        let ctx = egui::Context::default();
        let mut open = true;
        let mut topic = 2; // "3. Uusi jakso ja kohtaus" has bold text and lists.
        for _ in 0..2 {
            let _ = ctx.run(Default::default(), |ctx| show(ctx, &mut open, &mut topic));
        }
        let output = ctx.run(Default::default(), |ctx| show(ctx, &mut open, &mut topic));
        let drawn: String = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(drawn.contains("Säädä otetta muuttaa"), "{drawn}");
        assert!(!drawn.contains("**") && !drawn.contains('`'), "{drawn}");
    }
}
