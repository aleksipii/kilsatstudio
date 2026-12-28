//! The one list of keyboard shortcuts shown in the help. Entries that the
//! application reads through a shared key reader carry a probe, and a test
//! feeds each probe through that reader so the list cannot drift away from
//! the real behaviour.
use eframe::egui::{Key, Modifiers};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reader {
    /// Not read through a shared reader (window-level or widget-level keys).
    None,
    Document,
    Timeline,
    VisemeLane,
    IkLane,
    Settings,
    Stage,
}

pub(crate) struct Shortcut {
    pub group: &'static str,
    pub keys: &'static str,
    pub action: &'static str,
    /// Read by the consistency test only.
    #[cfg_attr(not(test), allow(dead_code))]
    pub reader: Reader,
    #[cfg_attr(not(test), allow(dead_code))]
    pub probe: Option<(Modifiers, Key)>,
}

const CMD: Modifiers = Modifiers::COMMAND;
const SHIFT: Modifiers = Modifiers::SHIFT;
const ALT: Modifiers = Modifiers::ALT;
const NONE: Modifiers = Modifiers::NONE;

const fn entry(
    group: &'static str,
    keys: &'static str,
    action: &'static str,
    reader: Reader,
    probe: Option<(Modifiers, Key)>,
) -> Shortcut {
    Shortcut {
        group,
        keys,
        action,
        reader,
        probe,
    }
}

pub(crate) const SHORTCUTS: &[Shortcut] = &[
    entry(
        "Projekti",
        "Cmd+O",
        "Avaa projekti",
        Reader::Document,
        Some((CMD, Key::O)),
    ),
    entry(
        "Projekti",
        "Cmd+S",
        "Tallenna",
        Reader::Document,
        Some((CMD, Key::S)),
    ),
    entry(
        "Projekti",
        "Cmd+Shift+S",
        "Tallenna nimellä",
        Reader::Document,
        Some((Modifiers::COMMAND.plus(SHIFT), Key::S)),
    ),
    entry(
        "Projekti",
        "Cmd+Z",
        "Kumoa (Windowsissa ja Linuxissa Ctrl+Z)",
        Reader::None,
        None,
    ),
    entry(
        "Projekti",
        "Cmd+Shift+Z",
        "Tee uudelleen",
        Reader::None,
        None,
    ),
    entry(
        "Vaiheet",
        "Cmd+1 … Cmd+4",
        "Käsikirjoitus, Hahmot ja paikat, Esikatselu, Vienti",
        Reader::Stage,
        Some((CMD, Key::Num1)),
    ),
    entry(
        "Yleiset",
        "Cmd+,",
        "Avaa Asetukset: teema, koko, kontrasti ja liike",
        Reader::Settings,
        Some((CMD, Key::Comma)),
    ),
    entry(
        "Yleiset",
        "Esc",
        "Sulkee ohjeen ja apuikkunat, peruu vedon ja avoimen vahvistuksen",
        Reader::None,
        None,
    ),
    entry(
        "Yleiset",
        "Välilyönti",
        "Toistaa liikkeen tai pysäyttää sen, kun tekstikenttä ei ole kohdistettuna",
        Reader::Timeline,
        Some((NONE, Key::Space)),
    ),
    entry(
        "Aikajana",
        "Vasen- tai oikeanuoli",
        "Siirtää toistopäätä ruudun (Shift: 10 ruutua)",
        Reader::Timeline,
        Some((NONE, Key::ArrowLeft)),
    ),
    entry(
        "Aikajana",
        "Home ja End",
        "Alkuun ja loppuun",
        Reader::Timeline,
        Some((NONE, Key::Home)),
    ),
    entry(
        "Aikajana",
        "Ylös- tai alasnuoli",
        "Valitsee edellisen tai seuraavan tapahtuman",
        Reader::Timeline,
        Some((NONE, Key::ArrowUp)),
    ),
    entry(
        "Aikajana",
        "Shift+ylös- tai alasnuoli",
        "Lisää tapahtuman valintaan",
        Reader::Timeline,
        Some((SHIFT, Key::ArrowUp)),
    ),
    entry(
        "Aikajana",
        "Alt+vasen- tai oikeanuoli",
        "Siirtää valittuja tapahtumia ruudun (Alt+Shift: 10 ruutua)",
        Reader::Timeline,
        Some((ALT, Key::ArrowLeft)),
    ),
    entry(
        "Aikajana",
        "Cmd+A",
        "Valitsee kohtauksen kaikki tapahtumat",
        Reader::Timeline,
        Some((CMD, Key::A)),
    ),
    entry(
        "Aikajana",
        "Delete tai askelpalautin",
        "Pyytää valittujen tapahtumien poistovahvistuksen",
        Reader::Timeline,
        Some((NONE, Key::Delete)),
    ),
    entry(
        "Aikajana",
        "Cmd+= ja Cmd+-",
        "Lähentää ja loitontaa",
        Reader::Timeline,
        Some((CMD, Key::Minus)),
    ),
    entry(
        "Aikajana",
        "Cmd+0",
        "Sovittaa koko kohtauksen näkyviin",
        Reader::Timeline,
        Some((CMD, Key::Num0)),
    ),
    entry(
        "Suun muodot",
        "Vasen- tai oikeanuoli",
        "Valitsee edellisen tai seuraavan muodon",
        Reader::VisemeLane,
        Some((NONE, Key::ArrowLeft)),
    ),
    entry(
        "Suun muodot",
        "Alt+vasen- tai oikeanuoli",
        "Siirtää muotoa ruudun (Alt+Shift: 10 ruutua)",
        Reader::VisemeLane,
        Some((ALT, Key::ArrowLeft)),
    ),
    entry(
        "Suun muodot",
        "V ja Shift+V",
        "Vaihtaa muodon",
        Reader::VisemeLane,
        Some((NONE, Key::V)),
    ),
    entry(
        "Suun muodot",
        "S",
        "Jakaa muodon toistopäästä",
        Reader::VisemeLane,
        Some((NONE, Key::S)),
    ),
    entry(
        "Suun muodot",
        "Enter",
        "Lisää muodon toistopäähän",
        Reader::VisemeLane,
        Some((NONE, Key::Enter)),
    ),
    entry(
        "IK-raidat",
        "Vasen- tai oikeanuoli",
        "Valitsee edellisen tai seuraavan avaimen",
        Reader::IkLane,
        Some((NONE, Key::ArrowLeft)),
    ),
    entry(
        "IK-raidat",
        "Alt+vasen- tai oikeanuoli",
        "Siirtää avainta ruudun (Alt+Shift: 10 ruutua)",
        Reader::IkLane,
        Some((ALT, Key::ArrowLeft)),
    ),
    entry(
        "IK-raidat",
        "Enter",
        "Lisää avaimen toistopäähän nykyisestä asennosta",
        Reader::IkLane,
        Some((NONE, Key::Enter)),
    ),
    entry(
        "Käsikirjoitus",
        "Cmd+Return",
        "Tee jakso repliikeistä (kysyy ensin)",
        Reader::None,
        None,
    ),
    entry(
        "Vaihtosarjat",
        "Cmd+Shift+R",
        "Kytkee laukaisimien tallennuksen",
        Reader::None,
        None,
    ),
];

/// Markdown for the help topic, one list per group.
pub(crate) fn guide_markdown() -> String {
    let mut out = String::new();
    let mut group = "";
    for shortcut in SHORTCUTS {
        if shortcut.group != group {
            group = shortcut.group;
            out.push_str(&format!("\n{group}:\n\n"));
        }
        out.push_str(&format!("- **{}**: {}\n", shortcut.keys, shortcut.action));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;

    fn read<T>(
        modifiers: Modifiers,
        key: Key,
        reader: impl FnOnce(&mut egui::InputState) -> Option<T>,
    ) -> Option<T> {
        let ctx = egui::Context::default();
        let mut result = None;
        let mut reader = Some(reader);
        let _ = ctx.run(
            egui::RawInput {
                modifiers,
                events: vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            },
            |ctx| {
                if let Some(reader) = reader.take() {
                    result = ctx.input_mut(reader);
                }
            },
        );
        result
    }

    #[test]
    fn every_listed_shortcut_is_read_by_the_reader_it_names() {
        let mut probed = 0;
        for shortcut in SHORTCUTS {
            let Some((modifiers, key)) = shortcut.probe else {
                assert_eq!(shortcut.reader, Reader::None, "{}", shortcut.keys);
                continue;
            };
            let hit = match shortcut.reader {
                Reader::Document => {
                    read(modifiers, key, crate::file_dialog::read_shortcut).is_some()
                }
                Reader::Timeline => read(modifiers, key, crate::read_timeline_key).is_some(),
                Reader::VisemeLane => {
                    read(modifiers, key, crate::viseme_lane::read_lane_key).is_some()
                }
                Reader::IkLane => read(modifiers, key, crate::ik_drag::read_lane_key).is_some(),
                Reader::Settings => read(modifiers, key, |input| {
                    crate::settings::read_shortcut(input).then_some(())
                })
                .is_some(),
                Reader::Stage => read(modifiers, key, crate::shell::read_stage_shortcut).is_some(),
                Reader::None => unreachable!("a probe needs a reader"),
            };
            assert!(
                hit,
                "{} ({}) is listed but not read",
                shortcut.keys, shortcut.action
            );
            probed += 1;
        }
        assert!(probed >= 20, "{probed}");
    }

    #[test]
    fn the_guide_text_lists_every_shortcut_once() {
        let text = guide_markdown();
        for shortcut in SHORTCUTS {
            let line = format!("- **{}**: {}", shortcut.keys, shortcut.action);
            assert_eq!(text.matches(&line).count(), 1, "{line}");
        }
    }
}
