//! SRT/WebVTT format, escaping and timing against the burned-in caption exports.
use super::*;
use motion_voice::export::DialogueManifest;

fn script(fps: u32, scenes: &str) -> Script {
    motion_script::parse(&format!(
        "project: {{fps: {fps}, width: 320, height: 180, captions: {{font_size: 16, outline_width: 0, uppercase: false}}}}\ncharacters:\n  EMMA: {{asset: characters/emma}}\n  ALEX: {{asset: characters/alex}}\nscenes:\n{scenes}"
    ))
    .unwrap()
}

fn rendered(scene_id: &str, clips: &[(&str, u64, u64)]) -> RenderedScene {
    let (_, mut rendered) = crate::tests::fixture();
    rendered.manifest.scene_id = scene_id.into();
    rendered.manifest.dialogue = clips
        .iter()
        .map(|&(actor, start_frame, duration_frames)| DialogueManifest {
            actor: actor.into(),
            start_frame,
            duration_frames,
            trim_start_frame: 0,
            gain: 1.0,
            alignment_source: None,
            visemes: vec![],
        })
        .collect();
    rendered
}

const TWO_LINES: &str = "  - id: intro\n    duration: 2.0\n    events:\n      - {type: speak, actor: EMMA, at: 0, text: Hello there, audio: a.wav}\n      - {type: speak, actor: ALEX, at: 1, text: Hi, audio: b.wav}\n";

#[test]
fn srt_and_webvtt_have_exact_contents_with_speakers() {
    let script = script(4, TWO_LINES);
    let prepared = rendered("intro", &[("EMMA", 0, 12_000), ("ALEX", 24_000, 18_000)]);
    let manifest = Some(&prepared.manifest);
    let srt = scene_subtitles(&script, 0, manifest, SubtitleFormat::Srt).unwrap();
    assert_eq!(
        srt.text,
        "1\n00:00:00,000 --> 00:00:00,500\nEMMA: Hello there\n\n2\n00:00:01,000 --> 00:00:01,750\nALEX: Hi\n"
    );
    assert_eq!((srt.cue_count, srt.estimated_count), (2, 0));
    let vtt = scene_subtitles(&script, 0, manifest, SubtitleFormat::WebVtt).unwrap();
    assert_eq!(
        vtt.text,
        "WEBVTT\n\n00:00:00.000 --> 00:00:00.500\n<v EMMA>Hello there</v>\n\n00:00:01.000 --> 00:00:01.750\n<v ALEX>Hi</v>\n"
    );
}

#[test]
fn without_audio_ends_are_estimated_counted_and_clamped_to_the_scene() {
    let script = script(4, TWO_LINES);
    let srt = scene_subtitles(&script, 0, None, SubtitleFormat::Srt).unwrap();
    assert_eq!((srt.cue_count, srt.estimated_count), (2, 2));
    // "Hello there" estimates 1.06 s, first undrawn frame 1.25 s; "Hi" would
    // end at 2.0 s, the scene end.
    assert!(srt.text.contains("00:00:00,000 --> 00:00:01,250"));
    assert!(srt.text.contains("00:00:01,000 --> 00:00:02,000"));
}

#[test]
fn text_is_escaped_and_cannot_break_the_file() {
    let script = script(
        4,
        "  - id: intro\n    duration: 2.0\n    events:\n      - {type: speak, actor: EMMA, at: 0, text: \"<i>a & b</i>\\n\\n1 --> 2 {\\\\an8} c\\\\Nd\", audio: a.wav}\n",
    );
    let prepared = rendered("intro", &[("EMMA", 0, 24_000)]);
    let manifest = Some(&prepared.manifest);
    let srt = scene_subtitles(&script, 0, manifest, SubtitleFormat::Srt).unwrap();
    assert_eq!(
        srt.text,
        "1\n00:00:00,000 --> 00:00:01,000\nEMMA: <\u{2060}i>a & b<\u{2060}/i> 1 --> 2 {\u{2060}\\an8} c\\\u{2060}Nd\n"
    );
    let vtt = scene_subtitles(&script, 0, manifest, SubtitleFormat::WebVtt).unwrap();
    assert_eq!(
        vtt.text,
        "WEBVTT\n\n00:00:00.000 --> 00:00:01.000\n<v EMMA>&lt;i&gt;a &amp; b&lt;/i&gt; 1 --&gt; 2 {\\an8} c\\Nd</v>\n"
    );
}

#[test]
fn a_silent_project_and_long_times_format_validly() {
    let silent = script(4, "  - {id: intro, duration: 1.0, events: []}\n");
    let vtt = scene_subtitles(&silent, 0, None, SubtitleFormat::WebVtt).unwrap();
    assert_eq!((vtt.text.as_str(), vtt.cue_count), ("WEBVTT\n", 0));
    let srt = scene_subtitles(&silent, 0, None, SubtitleFormat::Srt).unwrap();
    assert_eq!(srt.text, "");

    let long = script(
        24,
        "  - id: intro\n    duration: 3600\n    events: []\n  - id: later\n    duration: 100\n    events:\n      - {type: speak, actor: EMMA, at: 62.5, text: Late, audio: a.wav}\n",
    );
    let prepared = [
        rendered("intro", &[]),
        rendered("later", &[("EMMA", 1_500_000, 24_000)]),
    ];
    let srt = sequence_subtitles(&long, &prepared, SubtitleFormat::Srt).unwrap();
    assert!(
        srt.text.contains("01:01:02,500 --> 01:01:03,500"),
        "{}",
        srt.text
    );
}

#[test]
fn mismatched_input_is_rejected_and_files_are_not_overwritten() {
    let script = script(4, TWO_LINES);
    let other = rendered("other", &[]);
    assert!(scene_subtitles(&script, 0, Some(&other.manifest), SubtitleFormat::Srt).is_err());
    assert!(scene_subtitles(&script, 1, None, SubtitleFormat::Srt).is_err());
    assert!(sequence_subtitles(&script, &[], SubtitleFormat::Srt).is_err());
    assert!(sequence_subtitles(&script, &[other], SubtitleFormat::Srt).is_err());

    let subtitles = scene_subtitles(&script, 0, None, SubtitleFormat::Srt).unwrap();
    let path = std::env::temp_dir().join(format!("kilsat-subtitles-{}.srt", std::process::id()));
    let _ = fs::remove_file(&path);
    write_subtitles(&subtitles, &path).unwrap();
    assert!(write_subtitles(&subtitles, &path).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), subtitles.text);
    fs::remove_file(path).unwrap();
}

fn millis(timestamp: &str) -> u64 {
    let parts: Vec<u64> = timestamp
        .split([':', ','])
        .map(|part| part.parse().unwrap())
        .collect();
    ((parts[0] * 60 + parts[1]) * 60 + parts[2]) * 1000 + parts[3]
}

/// `(start ms, end ms, text)` per cue of an SRT file written by this module.
fn parse_srt(text: &str) -> Vec<(u64, u64, String)> {
    text.split("\n\n")
        .map(|block| {
            let mut lines = block.lines().skip(1);
            let (start, end) = lines.next().unwrap().split_once(" --> ").unwrap();
            let (_, line) = lines.next().unwrap().split_once(": ").unwrap();
            (millis(start), millis(end), line.to_owned())
        })
        .collect()
}

/// Every frame of a burned-in sequence export draws exactly the cues a player
/// would show at that frame's time, across a crossfade and off-grid times.
#[test]
fn sidecar_shows_each_cue_on_the_same_frames_as_burned_in_captions() {
    for fps in [4_u32, 24, 30] {
        let script = script(
            fps,
            "  - id: intro\n    duration: 1.5\n    composition: {transition: {type: crossfade, duration: 0.5}}\n    events:\n      - {type: speak, actor: EMMA, at: 0.1, text: one, audio: a.wav}\n      - {type: speak, actor: ALEX, at: 0.7, text: two, audio: b.wav}\n  - id: second\n    duration: 1.0\n    events:\n      - {type: speak, actor: ALEX, at: 0.03, text: three, audio: c.wav}\n",
        );
        let mut prepared = [
            rendered("intro", &[("EMMA", 2_400, 7_001), ("ALEX", 16_800, 19_199)]),
            rendered("second", &[("ALEX", 720, 10_000)]),
        ];
        for (scene, samples) in prepared.iter_mut().zip([36_000, 24_000]) {
            scene.manifest.total_frames = samples as u64;
            scene.audio.samples = vec![0.0; samples];
        }
        let srt = sequence_subtitles(&script, &prepared, SubtitleFormat::Srt).unwrap();
        assert_eq!(srt.cue_count, 3);
        let cues = parse_srt(&srt.text);

        let directory = std::env::temp_dir().join(format!(
            "kilsat-subtitle-frames-{fps}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&directory);
        let report = export_svg_sequence(
            &script,
            &prepared,
            None,
            &directory,
            &CancellationToken::new(),
            |_| {},
        )
        .unwrap();
        for frame in 0..report.frame_count {
            let svg = fs::read_to_string(directory.join(format!("frame-{frame:06}.svg"))).unwrap();
            // A frame is presented at `frame / fps` seconds.
            let shown_at = frame as f64 * 1000.0 / f64::from(fps);
            for (start, end, line) in &cues {
                let visible = *start as f64 <= shown_at && shown_at < *end as f64;
                let drawn = svg.contains(&format!(">{line}</text>"));
                assert_eq!(visible, drawn, "fps {fps} frame {frame} cue {line}");
            }
        }
        fs::remove_dir_all(directory).unwrap();
    }
}
