//! A small Markdown subset for the offline help: `**bold**`, `*italic*`,
//! `` `code` ``, `- ` list items and blank-line separated paragraphs.
//! Parsing is separate from drawing so it can be tested without a window.
use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Style {
    Plain,
    Bold,
    Italic,
    Code,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Span {
    pub text: String,
    pub style: Style,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Block {
    Paragraph(Vec<Span>),
    Item(Vec<Span>),
}

/// Splits `text` into spans. Markers without a closing partner stay literal.
pub(crate) fn inline(text: &str) -> Vec<Span> {
    let chars: Vec<char> = text.chars().collect();
    let mut spans: Vec<Span> = Vec::new();
    let mut plain = String::new();
    let flush = |plain: &mut String, spans: &mut Vec<Span>| {
        if !plain.is_empty() {
            spans.push(Span {
                text: std::mem::take(plain),
                style: Style::Plain,
            });
        }
    };
    let find = |from: usize, marker: &[char]| -> Option<usize> {
        (from..chars.len().saturating_sub(marker.len() - 1))
            .find(|&at| chars[at..at + marker.len()] == *marker)
    };
    let mut i = 0;
    while i < chars.len() {
        let (marker, style): (&[char], Style) = if chars[i..].starts_with(&['*', '*']) {
            (&['*', '*'], Style::Bold)
        } else if chars[i] == '*' {
            (&['*'], Style::Italic)
        } else if chars[i] == '`' {
            (&['`'], Style::Code)
        } else {
            plain.push(chars[i]);
            i += 1;
            continue;
        };
        let start = i + marker.len();
        let close = find(start, marker).filter(|&end| {
            end > start && !chars[start].is_whitespace() && !chars[end - 1].is_whitespace()
        });
        match close {
            Some(end) => {
                flush(&mut plain, &mut spans);
                spans.push(Span {
                    text: chars[start..end].iter().collect(),
                    style,
                });
                i = end + marker.len();
            }
            None => {
                plain.extend(marker);
                i = start;
            }
        }
    }
    flush(&mut plain, &mut spans);
    spans
}

/// Blocks of a help section body. Soft line breaks inside a paragraph or
/// list item become spaces; every `- ` line starts its own list item.
pub(crate) fn blocks(body: &str) -> Vec<Block> {
    let mut out = Vec::new();
    // (is_item, accumulated text)
    let mut current: Option<(bool, String)> = None;
    let finish = |current: &mut Option<(bool, String)>, out: &mut Vec<Block>| {
        if let Some((item, text)) = current.take() {
            let spans = inline(text.trim());
            out.push(if item {
                Block::Item(spans)
            } else {
                Block::Paragraph(spans)
            });
        }
    };
    for line in body.trim().lines() {
        if line.trim().is_empty() {
            finish(&mut current, &mut out);
        } else if let Some(item) = line.strip_prefix("- ") {
            finish(&mut current, &mut out);
            current = Some((true, item.to_owned()));
        } else if let Some((_, text)) = &mut current {
            join_soft_break(text, line.trim());
        } else {
            current = Some((false, line.trim().to_owned()));
        }
    }
    finish(&mut current, &mut out);
    out
}

/// Appends the next source line. A line that ends in a compound-word hyphen
/// ("Lisäasetukset-" / "välilehdellä") is glued without a space; a suspended
/// hyphen before "ja", "tai" or "sekä" ("ylä- ja alaosa") keeps its space.
fn join_soft_break(text: &mut String, next: &str) {
    let glue = text
        .strip_suffix('-')
        .and_then(|head| head.chars().next_back())
        .is_some_and(char::is_alphabetic)
        && next.chars().next().is_some_and(char::is_lowercase)
        && !["ja", "tai", "sekä", "eli"]
            .contains(&next.split_whitespace().next().unwrap_or_default());
    if !glue {
        text.push(' ');
    }
    text.push_str(next);
}

fn job(spans: &[Span], ui: &egui::Ui) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    let body = egui::TextStyle::Body.resolve(ui.style());
    let normal = ui.visuals().text_color();
    for span in spans {
        let format = match span.style {
            Style::Plain => egui::TextFormat::simple(body.clone(), normal),
            Style::Bold => egui::TextFormat::simple(body.clone(), ui.visuals().strong_text_color()),
            Style::Italic => egui::TextFormat {
                italics: true,
                ..egui::TextFormat::simple(body.clone(), normal)
            },
            Style::Code => egui::TextFormat {
                background: ui.visuals().code_bg_color,
                ..egui::TextFormat::simple(egui::TextStyle::Monospace.resolve(ui.style()), normal)
            },
        };
        job.append(&span.text, 0.0, format);
    }
    job
}

pub(crate) fn show(ui: &mut egui::Ui, body: &str) {
    for block in blocks(body) {
        match block {
            Block::Paragraph(spans) => {
                ui.label(job(&spans, ui));
            }
            Block::Item(spans) => {
                ui.horizontal_top(|ui| {
                    ui.add_space(8.0);
                    ui.label("•");
                    ui.vertical(|ui| ui.label(job(&spans, ui)));
                });
            }
        }
        ui.add_space(5.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(spans: &[Span]) -> String {
        spans.iter().map(|span| span.text.as_str()).collect()
    }

    #[test]
    fn inline_markers_become_styles_and_disappear_from_the_text() {
        let spans = inline("Paina **Tuo video** ja `1.2, 3.5` sekä *Kuva*.");
        assert_eq!(
            spans
                .iter()
                .filter(|span| span.style != Style::Plain)
                .map(|span| (span.text.as_str(), span.style))
                .collect::<Vec<_>>(),
            vec![
                ("Tuo video", Style::Bold),
                ("1.2, 3.5", Style::Code),
                ("Kuva", Style::Italic)
            ]
        );
        let text = plain(&spans);
        assert!(!text.contains('*') && !text.contains('`'), "{text}");
    }

    #[test]
    fn unmatched_markers_and_lone_asterisks_stay_literal() {
        assert_eq!(plain(&inline("2 * 3 ja **auki")), "2 * 3 ja **auki");
        assert_eq!(plain(&inline("a ` b")), "a ` b");
        assert_eq!(inline("ei merkkejä").len(), 1);
    }

    #[test]
    fn list_lines_are_separate_items_and_paragraph_lines_join() {
        let body = "Alku\nvielä alkua.\n\n- **Yksi**: eka\n  jatkuu.\n- Kaksi\n\nLoppu.";
        let blocks = blocks(body);
        assert_eq!(blocks.len(), 4, "{blocks:?}");
        assert!(matches!(&blocks[0], Block::Paragraph(s) if plain(s) == "Alku vielä alkua."));
        assert!(matches!(&blocks[1], Block::Item(s) if plain(s) == "Yksi: eka jatkuu."));
        assert!(matches!(&blocks[2], Block::Item(s) if plain(s) == "Kaksi"));
        assert!(matches!(&blocks[3], Block::Paragraph(_)));
    }

    #[test]
    fn a_compound_word_hyphen_at_a_line_end_does_not_leave_a_space() {
        let blocks = blocks("Avaa Lisäasetukset-\nvälilehti. Cmd+-\nsekä ylä-\nja alaosa.");
        let Block::Paragraph(spans) = &blocks[0] else {
            panic!("{blocks:?}");
        };
        assert_eq!(
            plain(spans),
            "Avaa Lisäasetukset-välilehti. Cmd+- sekä ylä- ja alaosa."
        );
    }

    #[test]
    fn the_user_guide_has_no_hyphen_followed_by_a_space_inside_a_word() {
        // "Lisäasetukset- välilehdellä" reads as two words; suspended hyphens
        // are only allowed before ja, tai, sekä or eli.
        let guide = crate::studio_help::guide();
        for section in guide.split("\n## ").skip(1) {
            let text: String = blocks(section)
                .iter()
                .map(|block| match block {
                    Block::Paragraph(spans) | Block::Item(spans) => plain(spans),
                })
                .collect::<Vec<_>>()
                .join("\n");
            for (at, _) in text.match_indices("- ") {
                let before = text[..at].chars().next_back();
                if !before.is_some_and(char::is_alphabetic) {
                    continue;
                }
                let next = text[at + 2..].split_whitespace().next().unwrap_or("");
                assert!(
                    ["ja", "tai", "sekä", "eli"].contains(&next),
                    "broken compound near: {}",
                    &text[at.saturating_sub(20)..(at + 24).min(text.len())]
                );
            }
        }
    }

    #[test]
    fn a_list_directly_after_a_paragraph_does_not_merge_into_it() {
        let blocks = blocks("Johdanto:\n- a\n- b");
        assert_eq!(blocks.len(), 3);
    }
}
