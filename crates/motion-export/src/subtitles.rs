//! SRT and WebVTT sidecar files from the caption cue plan.
//!
//! Cues come from [`captions::cues_for_scene`], the plan burned-in captions use.
//! Times are snapped to the export frame grid: a cue starts on the first frame
//! that would draw it and ends on the first frame that would not, so a player
//! shows each cue over the same frames as the burned-in text. Milliseconds are
//! rounded down so they never fall after the frame they name.
//!
//! The text is the screenplay's, not the drawn form: it is not upper-cased or
//! line-wrapped and is not limited to the bundled caption font, but authored line
//! breaks are kept. Speakers are named by `project.speaker_names`, else by
//! character id; sound captions have no speaker. Writing a sidecar is an explicit request, so it does not
//! depend on `project.captions` or [`CaptionMode`].
use super::*;
use motion_scene::SequenceTimeline;

/// Invisible, zero-width; breaks up a sequence a player would read as markup.
const WORD_JOINER: char = '\u{2060}';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubtitleFormat {
    Srt,
    WebVtt,
}

/// A complete sidecar file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subtitles {
    /// UTF-8 file contents with `\n` line endings.
    pub text: String,
    pub cue_count: usize,
    /// Cues whose end is estimated from text length because no prepared dialogue
    /// audio matched. Callers should tell the user when this is not zero.
    pub estimated_count: usize,
}

/// A cue on the output's sample clock, half-open `[start, end)`.
struct Placed {
    speaker: String,
    text: String,
    start: u64,
    end: u64,
    estimated: bool,
}

/// First sample whose time is at or after `seconds`, using the same floating
/// point comparison the renderer applies to cue bounds.
fn first_sample(seconds: f64) -> u64 {
    let rate = f64::from(SAMPLE_RATE);
    let sample = (seconds * rate).round() as u64;
    if (sample as f64 / rate) < seconds {
        sample + 1
    } else {
        sample
    }
}

fn place(
    script: &Script,
    scene_index: usize,
    manifest: Option<&SceneManifest>,
    scene_start: u64,
    scene_samples: u64,
    out: &mut Vec<Placed>,
) {
    for cue in captions::cues_for_scene(script, scene_index, manifest) {
        let speaker = script
            .project
            .speaker_names
            .get(&cue.speaker)
            .cloned()
            .unwrap_or(cue.speaker);
        let start = first_sample(cue.start).min(scene_samples);
        let end = first_sample(cue.end).min(scene_samples);
        out.push(Placed {
            speaker,
            text: cue.text,
            start: scene_start + start,
            end: scene_start + end,
            estimated: cue.estimated,
        });
    }
}

/// Subtitles for one scene, timed from the start of that scene. Pass the prepared
/// manifest used for export; without one every end time is estimated.
pub fn scene_subtitles(
    script: &Script,
    scene_index: usize,
    manifest: Option<&SceneManifest>,
    format: SubtitleFormat,
) -> Result<Subtitles, Error> {
    script.validate().map_err(|e| invalid(e.to_string()))?;
    let scene = script
        .scenes
        .get(scene_index)
        .ok_or_else(|| invalid("unknown scene"))?;
    if manifest.is_some_and(|m| m.scene_id != scene.id || m.sample_rate != SAMPLE_RATE) {
        return Err(invalid("scene manifest does not match the scene"));
    }
    let mut placed = Vec::new();
    place(
        script,
        scene_index,
        manifest,
        0,
        first_sample(scene.duration),
        &mut placed,
    );
    Ok(format_cues(placed, script.project.fps, format))
}

/// Subtitles for the whole project on the sequence clock, including crossfade
/// overlap. `rendered` holds one prepared scene per screenplay scene, as for the
/// sequence exports.
pub fn sequence_subtitles(
    script: &Script,
    rendered: &[RenderedScene],
    format: SubtitleFormat,
) -> Result<Subtitles, Error> {
    if rendered.len() != script.scenes.len() {
        return Err(invalid("one rendered scene required per scene"));
    }
    let timeline = SequenceTimeline::compile(script).map_err(|e| invalid(e.to_string()))?;
    let mut placed = Vec::new();
    for span in timeline.spans() {
        let manifest = &rendered[span.scene_index].manifest;
        if manifest.scene_id != span.scene_id || manifest.sample_rate != SAMPLE_RATE {
            return Err(invalid("scene manifest does not match the scene"));
        }
        place(
            script,
            span.scene_index,
            Some(manifest),
            span.start_sample,
            span.duration_samples,
            &mut placed,
        );
    }
    Ok(format_cues(placed, script.project.fps, format))
}

/// Write to a new `.srt` or `.vtt` file; an existing file is never overwritten.
pub fn write_subtitles(subtitles: &Subtitles, path: &Path) -> Result<(), Error> {
    write_new(path, subtitles.text.as_bytes())
}

fn format_cues(mut cues: Vec<Placed>, fps: u32, format: SubtitleFormat) -> Subtitles {
    let (rate, fps) = (u64::from(SAMPLE_RATE), u64::from(fps));
    // First frame whose sample `frame * rate / fps` reaches `sample`, in ms.
    let millis = |sample: u64| (sample * fps).div_ceil(rate) * 1000 / fps;
    cues.sort_by_key(|cue| cue.start);
    let mut text = match format {
        SubtitleFormat::Srt => String::new(),
        SubtitleFormat::WebVtt => "WEBVTT\n".to_owned(),
    };
    let (mut cue_count, mut estimated_count) = (0, 0);
    for cue in cues {
        let (start, end) = (millis(cue.start), millis(cue.end));
        // A cue that no frame would draw is not on screen in the video either.
        if start >= end {
            continue;
        }
        cue_count += 1;
        estimated_count += usize::from(cue.estimated);
        let speaker = one_line(&cue.speaker);
        // Authored breaks stay; blank lines, which would end a cue, are dropped.
        let lines: Vec<String> = cue
            .text
            .lines()
            .map(one_line)
            .filter(|line| !line.is_empty())
            .collect();
        let escape: fn(&str) -> String = match format {
            SubtitleFormat::Srt => escape_srt,
            SubtitleFormat::WebVtt => escape_vtt,
        };
        let line = lines
            .iter()
            .map(|line| escape(line))
            .collect::<Vec<_>>()
            .join("\n");
        match format {
            SubtitleFormat::Srt => {
                if cue_count > 1 {
                    text.push('\n');
                }
                let name = if speaker.is_empty() {
                    String::new()
                } else {
                    format!("{}: ", escape_srt(&speaker))
                };
                text.push_str(&format!(
                    "{cue_count}\n{} --> {}\n{name}{line}\n",
                    timestamp(start, ','),
                    timestamp(end, ','),
                ));
            }
            SubtitleFormat::WebVtt => {
                let body = if speaker.is_empty() {
                    line
                } else {
                    format!("<v {}>{line}</v>", escape_vtt(&speaker))
                };
                text.push_str(&format!(
                    "\n{} --> {}\n{body}\n",
                    timestamp(start, '.'),
                    timestamp(end, '.'),
                ));
            }
        }
    }
    Subtitles {
        text,
        cue_count,
        estimated_count,
    }
}

fn timestamp(millis: u64, separator: char) -> String {
    format!(
        "{:02}:{:02}:{:02}{separator}{:03}",
        millis / 3_600_000,
        millis / 60_000 % 60,
        millis / 1000 % 60,
        millis % 1000
    )
}

/// Collapse all whitespace (a blank line would end a cue) and drop controls.
fn one_line(text: &str) -> String {
    text.split_whitespace()
        .map(|word| word.chars().filter(|c| !c.is_control()).collect::<String>())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// SRT defines no escaping, and players read `<...>` as tags and `{\...}` or
/// `\N` as override codes. A word joiner keeps them literal.
fn escape_srt(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        let markup = matches!(
            (c, chars.peek()),
            ('<', Some(_)) | ('{', Some('\\')) | ('\\', Some('N' | 'n' | 'h'))
        );
        if markup {
            out.push(WORD_JOINER);
        }
    }
    out
}

/// WebVTT cue text and voice annotations use character references. Escaping
/// `>` also keeps `-->` out of the payload.
fn escape_vtt(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
