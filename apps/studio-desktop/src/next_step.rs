//! The one highlighted button of every stage: the next thing to do on the way
//! Write → Characters → Preview → Export. It is always at the right end of the
//! status bar, and it is the only primary button of the shell.
use super::*;

const WAIT: &str = "Odota, että käynnissä oleva työ valmistuu.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NextStep {
    CheckScript,
    MakeEpisode,
    ChooseCast,
    WatchPreview,
    OpenExport,
    PrepareSpeech,
    ExportScene,
    /// A scene without lines or sound cues: nothing to prepare.
    ExportSilentScene,
}

impl NextStep {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::CheckScript => "Tarkista käsikirjoitus",
            Self::MakeEpisode => "Tee jakso",
            Self::ChooseCast => "Seuraava: hahmot ja paikat",
            Self::WatchPreview => "Seuraava: esikatselu",
            Self::OpenExport => "Seuraava: vie video",
            Self::PrepareSpeech => "Seuraava: valmistele ääni",
            Self::ExportScene => "Vie kohtaus",
            Self::ExportSilentScene => "Vie video",
        }
    }

    fn help(self) -> &'static str {
        match self {
            Self::CheckScript => "Tarkistaa tekstin ja näyttää kohtaukset tai virhekohdan",
            Self::MakeEpisode => {
                "Tekee repliikeistä toistettavan jakson arvioiduilla kestoilla · Cmd+Return"
            }
            Self::ChooseCast => "Vaihe 2: hahmot, puheäänet ja taustat · Cmd+2",
            Self::WatchPreview => "Vaihe 3: katso ja kuuntele · Cmd+3",
            Self::OpenExport => "Vaihe 4: video- ja kuvatiedostot · Cmd+4",
            Self::PrepareSpeech => {
                "Tekee kohtauksen repliikkien puheen tällä koneella vientiä varten"
            }
            Self::ExportScene => {
                "Kuva ja valmisteltu ääni: repliikit, äänitehosteet ja suun ajoitus"
            }
            Self::ExportSilentScene => "Kohtauksessa ei ole ääntä, joten video viedään kokonaan",
        }
    }
}

impl Studio {
    fn scene_has_sound(&self) -> bool {
        self.script
            .as_ref()
            .and_then(|script| script.scenes.get(self.scene_index))
            .is_some_and(|scene| {
                !scene.composition.audio_cues.is_empty()
                    || scene
                        .events
                        .iter()
                        .any(|event| matches!(event, motion_script::Event::Speak { .. }))
            })
    }

    pub(crate) fn next_step(&mut self) -> NextStep {
        if self.script.is_none() {
            return NextStep::CheckScript;
        }
        match self.stage {
            shell::Stage::Script if self.line_editor.has_unbuilt_lines() => NextStep::MakeEpisode,
            shell::Stage::Script => NextStep::ChooseCast,
            shell::Stage::Cast => NextStep::WatchPreview,
            shell::Stage::Preview => NextStep::OpenExport,
            shell::Stage::Export if !self.scene_has_sound() => NextStep::ExportSilentScene,
            shell::Stage::Export if !self.prepared_for_export() => NextStep::PrepareSpeech,
            shell::Stage::Export => NextStep::ExportScene,
        }
    }

    /// Why the step cannot be taken now; shown on hover and to screen readers.
    fn next_step_blocked(&mut self, step: NextStep) -> Option<String> {
        match step {
            NextStep::CheckScript => (self.busy || self.diagnostics_busy).then(|| WAIT.into()),
            NextStep::MakeEpisode => self.episode_blocked().map(Into::into),
            NextStep::ChooseCast | NextStep::WatchPreview | NextStep::OpenExport => None,
            NextStep::PrepareSpeech => {
                (!self.editing_idle() || self.setup_busy).then(|| WAIT.into())
            }
            NextStep::ExportScene | NextStep::ExportSilentScene => {
                if self.busy || self.diagnostics_busy {
                    return Some(WAIT.into());
                }
                let path_ok = !self.export_path.trim().is_empty() || self.projects_dir.is_some();
                let reason = self.export_blocked_reason(true, path_ok, self.export_tool_ready());
                (!reason.is_empty()).then_some(reason)
            }
        }
    }

    pub(crate) fn next_step_ui(&mut self, ui: &mut egui::Ui) {
        let step = self.next_step();
        let reason = self.next_step_blocked(step);
        let running =
            self.export_busy && matches!(step, NextStep::ExportScene | NextStep::ExportSilentScene);
        let response = ui.add(
            components::ActionButton::primary(step.label())
                .disabled(reason.as_deref())
                .busy(running),
        );
        if response.on_hover_text(step.help()).clicked() {
            self.take_next_step(step);
        }
        if step == NextStep::PrepareSpeech {
            self.speech_shortcuts_ui(ui);
        }
    }

    fn take_next_step(&mut self, step: NextStep) {
        match step {
            NextStep::CheckScript => self.validate(),
            NextStep::MakeEpisode => {
                self.dock_view = dock::View::Stage;
                self.line_editor.ask_to_make();
            }
            NextStep::ChooseCast => self.set_stage(shell::Stage::Cast),
            NextStep::WatchPreview => self.set_stage(shell::Stage::Preview),
            NextStep::OpenExport => self.set_stage(shell::Stage::Export),
            NextStep::PrepareSpeech => self.prepare_scene_audio(),
            NextStep::ExportScene => self.start_export(false),
            NextStep::ExportSilentScene => self.start_export(true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::welcome::tests::Harness;

    /// Buttons carrying one of the next-step labels.
    fn primaries(harness: &mut Harness) -> Vec<&'static str> {
        [
            NextStep::CheckScript,
            NextStep::MakeEpisode,
            NextStep::ChooseCast,
            NextStep::WatchPreview,
            NextStep::OpenExport,
            NextStep::PrepareSpeech,
            NextStep::ExportScene,
            NextStep::ExportSilentScene,
        ]
        .into_iter()
        .map(NextStep::label)
        .filter(|label| {
            let count = harness.count(label);
            assert!(count <= 1, "{label}");
            count == 1
        })
        .collect()
    }

    #[test]
    fn every_stage_has_one_next_step_and_they_lead_to_the_export() {
        let mut harness = Harness::new();
        harness.studio.open_example();
        harness.studio.set_stage(shell::Stage::Script);
        assert_eq!(primaries(&mut harness), ["Seuraava: hahmot ja paikat"]);
        harness.click("Seuraava: hahmot ja paikat");
        assert_eq!(primaries(&mut harness), ["Seuraava: esikatselu"]);
        harness.click("Seuraava: esikatselu");
        assert_eq!(primaries(&mut harness), ["Seuraava: vie video"]);
        harness.click("Seuraava: vie video");
        assert!(harness.studio.stage == shell::Stage::Export);
        assert_eq!(primaries(&mut harness), ["Seuraava: valmistele ääni"]);
    }

    #[test]
    fn an_unchecked_screenplay_offers_checking_it() {
        let mut harness = Harness::new();
        harness.studio.script = None;
        assert_eq!(primaries(&mut harness), ["Tarkista käsikirjoitus"]);
        harness.click("Tarkista käsikirjoitus");
        assert!(harness.studio.script.is_some(), "{}", harness.studio.status);
    }
}
