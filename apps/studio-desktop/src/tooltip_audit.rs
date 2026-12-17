//! Every enabled button of the main window explains itself: hovering it shows
//! a tooltip. The test hovers each button AccessKit reports and fails with the
//! list of buttons that stay silent.
use crate::{dock, ui_levels, InspectorTab, Studio};
use eframe::egui;

/// Tall enough that no scroll area hides a control from the pointer.
const WINDOW: egui::Vec2 = egui::vec2(1800.0, 1500.0);

fn input(events: Vec<egui::Event>, time: f64) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, WINDOW)),
        time: Some(time),
        events,
        ..Default::default()
    }
}

fn tooltip_open(ctx: &egui::Context) -> bool {
    ctx.memory(|memory| {
        memory
            .areas()
            .visible_layer_ids()
            .iter()
            .any(|layer| layer.order == egui::Order::Tooltip)
    })
}

/// Buttons (label, centre) of one frame that a user can press.
fn buttons(output: &egui::FullOutput) -> Vec<(String, egui::Pos2)> {
    let Some(update) = &output.platform_output.accesskit_update else {
        return Vec::new();
    };
    update
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == egui::accesskit::Role::Button && !node.is_disabled())
        .filter_map(|(_, node)| {
            let b = node.bounds()?;
            let label = node.label()?.to_owned();
            let at = egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32);
            (at.x > 0.0 && at.y > 0.0 && at.x < WINDOW.x && at.y < WINDOW.y).then_some((label, at))
        })
        .collect()
}

/// Collapsing section headers. They open and close a section named by their
/// own title, and AccessKit reports them as buttons; every action button
/// inside a section is audited.
const SECTION_HEADERS: &[&str] = &[
    "Animaatioperiaatteiden vihjeet",
    "Haamuruudut ja IK-ohjaimet",
    "Hahmon puheääni",
    "Hahmon sijainnin ja koon avainruudut",
    "Koko projekti / kohtauskooste",
    "Luo Piper-profiili asennetuista tiedostoista",
    "Luo animaatio käsikirjoituksesta (Claude / ChatGPT)",
    "Luo animaatio vuorosanoista",
    "Macin järjestelmä-äänet · vain yksityinen esikatselu",
    "Metal-laitteen tarkistus",
    "Näyttö: kuva tai video puhelimessa",
    "Otokset ja tilat",
    "Paikallinen suun ajoitusarvio (Rhubarb)",
    "Projektin lisätyökalut",
    "Puheen ajonaikaiset lisäasetukset",
    "Suorituskyvyn havainnot",
    "Vaihtosarjat ja laukaisimet",
    "X-sheet ja suukartta (A–H, X)",
    "Fysiikkaprofiilit ja jouset",
    "Kokoron asennus · englanninkielinen puhe",
    "Model sheet ja hahmotyyli",
    "Rig-nivelet, säännöt ja klipit",
    "Sääntöluettelo",
    "Valitun repliikin ääni ja aaltomuoto",
];

/// Labels of buttons in this context that show no tooltip when hovered.
fn silent_buttons(mut studio: Studio) -> Vec<String> {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::settings::apply(&ctx, &crate::settings::Settings::default());
    ctx.style_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let mut time = 0.0;
    let mut run = |studio: &mut Studio, events: Vec<egui::Event>| {
        time += 0.05;
        ctx.run(input(events, time), |ctx| studio.workspace_ui(ctx))
    };
    run(&mut studio, vec![]);
    let mut output = run(&mut studio, vec![]);
    for _ in 0..3 {
        output = run(&mut studio, vec![]);
    }
    let mut silent = Vec::new();
    for (label, at) in buttons(&output) {
        if SECTION_HEADERS.contains(&label.as_str()) {
            continue;
        }
        // Away first, so the previous button's tooltip closes.
        run(&mut studio, vec![egui::Event::PointerGone]);
        run(&mut studio, vec![egui::Event::PointerGone]);
        for _ in 0..4 {
            run(&mut studio, vec![egui::Event::PointerMoved(at)]);
        }
        if !tooltip_open(&ctx) && !silent.contains(&label) {
            silent.push(label);
        }
    }
    silent
}

#[test]
fn every_enabled_button_has_a_tooltip() {
    let mut silent = std::collections::BTreeSet::new();
    let mut seen = std::collections::BTreeSet::new();
    for level in [
        ui_levels::UiLevel::Script,
        ui_levels::UiLevel::Visual,
        ui_levels::UiLevel::Deep,
    ] {
        for tab in [
            InspectorTab::Edit,
            InspectorTab::Speech,
            InspectorTab::Export,
            InspectorTab::Advanced,
        ] {
            let mut studio = Studio::default();
            studio.validate();
            studio.mark_saved();
            studio.ui_level = level;
            studio.inspector_tab = tab;
            studio.dock_view = dock::View::Stage;
            studio.selected_actor = studio
                .script
                .as_ref()
                .and_then(|script| script.characters.keys().next().cloned());
            for label in silent_buttons(studio) {
                silent.insert(label);
            }
            seen.insert((level as u8, tab as u8));
        }
    }
    // The welcome window, the guided tour and the script tab.
    for editor_tab in [false, true] {
        let mut studio = Studio::default();
        studio.validate();
        studio.mark_saved();
        studio.editor_tab = editor_tab;
        studio.welcome.show_window();
        studio.tour.start();
        for label in silent_buttons(studio) {
            silent.insert(label);
        }
    }
    assert!(
        silent.is_empty(),
        "{} buttons without a tooltip:\n{}",
        silent.len(),
        silent.into_iter().collect::<Vec<_>>().join("\n")
    );
}
