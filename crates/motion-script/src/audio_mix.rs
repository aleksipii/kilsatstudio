//! Scene mixer settings: track types, mute/solo, gain, pan and music ducking.
//! Defaults leave the mix exactly as it was before these fields existed.
use crate::{Error, Script};
use serde::{Deserialize, Serialize};

/// Largest ducking attack or release, in seconds.
pub const MAX_DUCK_RAMP_SECONDS: f64 = 10.0;

/// Track of a non-speech audio cue. Speech always plays on the dialogue track.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioTrack {
    #[default]
    Effects,
    Music,
}
impl AudioTrack {
    pub(crate) fn is_effects(&self) -> bool {
        *self == Self::Effects
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TrackSettings {
    /// Linear, `0..4`, multiplied with each clip's own gain.
    pub gain: f64,
    /// `-1` is left, `0` centre, `1` right; added to a cue's pan.
    pub pan: f64,
    pub mute: bool,
    /// While any track is soloed only soloed tracks play. Mute wins over solo.
    pub solo: bool,
}
impl Default for TrackSettings {
    fn default() -> Self {
        Self {
            gain: 1.0,
            pan: 0.0,
            mute: false,
            solo: false,
        }
    }
}

/// Lowers the music track while dialogue plays. Driven by dialogue placement,
/// not by the measured level of the speech.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ducking {
    /// Linear music gain under dialogue, `0..1`.
    pub gain: f64,
    /// Seconds of ramp down, ending where a line starts.
    pub attack: f64,
    /// Seconds of ramp up, starting where a line ends.
    pub release: f64,
}
impl Default for Ducking {
    fn default() -> Self {
        Self {
            gain: 0.25,
            attack: 0.1,
            release: 0.4,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AudioMix {
    pub dialogue: TrackSettings,
    pub effects: TrackSettings,
    pub music: TrackSettings,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ducking: Option<Ducking>,
}
impl AudioMix {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    /// Whether `track` plays under the mute and solo rules.
    pub fn audible(&self, track: &TrackSettings) -> bool {
        let any_solo = self.dialogue.solo || self.effects.solo || self.music.solo;
        !track.mute && (!any_solo || track.solo)
    }
    pub fn track(&self, track: AudioTrack) -> &TrackSettings {
        match track {
            AudioTrack::Effects => &self.effects,
            AudioTrack::Music => &self.music,
        }
    }
    pub(crate) fn validate(&self, scene: &str) -> Result<(), Error> {
        let fail = |m: String| Error::Validation(format!("{scene}: audio mix: {m}"));
        for (name, t) in [
            ("dialogue", &self.dialogue),
            ("effects", &self.effects),
            ("music", &self.music),
        ] {
            if !(0.0..=crate::MAX_AUDIO_CUE_GAIN).contains(&t.gain) {
                return Err(fail(format!("{name} gain must be finite within 0..4")));
            }
            if !(-1.0..=1.0).contains(&t.pan) {
                return Err(fail(format!("{name} pan must be finite within -1..1")));
            }
        }
        if let Some(d) = &self.ducking {
            let ramp = 0.0..=MAX_DUCK_RAMP_SECONDS;
            if !(0.0..=1.0).contains(&d.gain) {
                return Err(fail("ducking gain must be finite within 0..1".into()));
            }
            if !ramp.contains(&d.attack) || !ramp.contains(&d.release) {
                return Err(fail(
                    "ducking attack and release must be finite within 0..10 s".into(),
                ));
            }
        }
        Ok(())
    }
}

/// Atomically replace one scene's mixer settings. The default removes them.
pub fn apply_audio_mix(source: &str, scene_index: usize, mix: &AudioMix) -> Result<String, Error> {
    crate::edit_source(source, |candidate: &mut Script| {
        candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(crate::missing_event)?
            .composition
            .audio_mix = mix.clone();
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    const BASE: &str =
        "characters: {EMMA: {asset: a}}\nscenes: [{id: s, duration: 2, events: []}]\n";

    #[test]
    fn defaults_are_not_serialized_and_settings_round_trip() {
        let unchanged = apply_audio_mix(BASE, 0, &AudioMix::default()).unwrap();
        assert!(!unchanged.contains("audio_mix"));
        let mut mix = AudioMix::default();
        mix.music.pan = -0.5;
        mix.ducking = Some(Ducking::default());
        let updated = apply_audio_mix(BASE, 0, &mix).unwrap();
        assert_eq!(
            parse(&updated).unwrap().scenes[0].composition.audio_mix,
            mix
        );
    }

    #[test]
    fn invalid_settings_and_unknown_tracks_are_rejected() {
        let bad: [fn(&mut AudioMix); 4] = [
            |m| m.dialogue.gain = 4.1,
            |m| m.effects.pan = f64::NAN,
            |m| {
                m.ducking = Some(Ducking {
                    gain: 1.5,
                    ..Default::default()
                })
            },
            |m| {
                m.ducking = Some(Ducking {
                    release: -1.0,
                    ..Default::default()
                })
            },
        ];
        for edit in bad {
            let mut mix = AudioMix::default();
            edit(&mut mix);
            assert!(apply_audio_mix(BASE, 0, &mix).is_err());
        }
        let cue = |extra: &str| {
            parse(&format!(
                "characters: {{}}\nscenes: [{{id: s, duration: 2, events: [], composition: {{audio_cues: [{{id: c, asset: a.wav, at: 0, {extra}}}]}}}}]\n"
            ))
        };
        assert!(cue("track: music, pan: -1, fade_in: 0.5, fade_out: 0.5").is_ok());
        assert!(matches!(cue("track: speech"), Err(Error::Syntax(_))));
        assert!(cue("pan: 2").is_err());
        assert!(cue("fade_in: -0.1").is_err());
        assert!(cue("duration: 0.5, fade_out: 0.6").is_err());
    }
}
