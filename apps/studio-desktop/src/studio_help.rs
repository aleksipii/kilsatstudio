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
        "enintään {} min / 1920×1080 tai 1080×1920 / 24 fps. Ei PNG-välitiedostoja. Viennin määräaika {} min",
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

/// Height of the topic list; the popup scrolls when the screen is shorter.
/// Tall enough for every topic at the minimum target height.
const TOPIC_LIST_HEIGHT: f32 = 560.0;

/// The topic to show for the current search: the selected one while it still
/// matches, otherwise the first match. `None` when nothing matches.
fn topic_for_hits(hits: &[usize], current: usize) -> Option<usize> {
    if hits.contains(&current) {
        Some(current)
    } else {
        hits.first().copied()
    }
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
            crate::welcome::help_buttons(ui);
            ui.weak("Ohje toimii ilman verkkoyhteyttä. Hae tai valitse aihe:");
            ui.add(
                egui::TextEdit::singleline(&mut query)
                    .hint_text("Hae ohjeesta, esim. välilyönti tai tallenna")
                    .desired_width(ui.available_width().min(440.0)),
            )
            .named("Hae ohjeesta");
            let hits = matching_topics(&topics, &query);
            ui.data_mut(|data| data.insert_temp(query_id, query.clone()));
            // A filter that drops the selected topic moves to the first match.
            let shown = topic_for_hits(&hits, *topic);
            if let Some(shown) = shown {
                *topic = shown;
            }
            egui::ComboBox::from_id_salt("help-topic")
                .selected_text(if shown.is_some() {
                    topics[*topic].0
                } else {
                    "Ei osumia"
                })
                .width(ui.available_width().min(440.0))
                .height(TOPIC_LIST_HEIGHT)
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
                    if shown.is_some() {
                        ui.heading(topics[*topic].0);
                        crate::help_markdown::show(ui, topics[*topic].1);
                    } else {
                        ui.heading("Ei osumia");
                        ui.label(
                            "Mikään aihe ei vastaa hakua. Tyhjennä haku nähdäksesi kaikki aiheet.",
                        );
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
    fn a_filter_that_drops_the_selected_topic_selects_the_first_match() {
        assert_eq!(topic_for_hits(&[2, 5], 5), Some(5));
        assert_eq!(topic_for_hits(&[2, 5], 0), Some(2));
        assert_eq!(topic_for_hits(&[], 3), None);
        let topics = sections();
        let query = "pikanäppäimet";
        let hits = matching_topics(&topics, query);
        assert!(!hits.is_empty() && hits.len() < topics.len());
        let wanted = hits[0];
        let start = (0..topics.len())
            .find(|index| !hits.contains(index))
            .unwrap();
        let ctx = egui::Context::default();
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::new("finnish-help-search"), query.to_owned())
        });
        let mut open = true;
        let mut selected = start;
        let mut last = None;
        for _ in 0..2 {
            last = Some(ctx.run(Default::default(), |ctx| {
                show(ctx, &mut open, &mut selected)
            }));
        }
        assert_eq!(selected, wanted, "filter kept the hidden topic");
        let drawn = last.unwrap().shapes.iter().any(|shape| match &shape.shape {
            egui::epaint::Shape::Text(text) => text.galley.text().contains(topics[wanted].0),
            _ => false,
        });
        assert!(drawn, "first match not drawn");
    }

    #[test]
    fn a_search_without_matches_says_so_instead_of_showing_another_topic() {
        let topics = sections();
        let ctx = egui::Context::default();
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::new("finnish-help-search"),
                "zzqqxx-ei-löydy".to_owned(),
            )
        });
        let mut open = true;
        let mut selected = 3;
        let mut text = String::new();
        for _ in 0..2 {
            let output = ctx.run(Default::default(), |ctx| {
                show(ctx, &mut open, &mut selected)
            });
            text = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n");
        }
        assert!(text.contains("Ei osumia"), "{text}");
        assert!(!text.contains(topics[3].0), "stale topic drawn");
    }

    #[test]
    fn the_topic_list_is_tall_enough_for_every_topic() {
        let rows = sections().len() as f32;
        assert!(TOPIC_LIST_HEIGHT >= rows * crate::a11y::MIN_TARGET);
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
                // Comments are not drawn, and glyph tests name missing glyphs on
                // purpose. IPA phonemes are only exempt as alignment *data*
                // (`phoneme: "ɑ"`): the interface never draws them, so an IPA
                // letter inside any other string is flagged like any glyph.
                if code.starts_with("//")
                    || line.contains("has_glyph")
                    || code.starts_with("phoneme: \"")
                {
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
