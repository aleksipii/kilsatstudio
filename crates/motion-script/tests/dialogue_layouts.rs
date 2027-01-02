//! Other screenplay layouts in pasted dialogue. The inputs are deliberately
//! not those of `examples/k40`.
use motion_script::dialogue::{parse_rows, Problem, Row};

fn ids(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| v.to_string()).collect()
}

fn parse(text: &str) -> Result<Vec<Row>, Vec<(usize, Problem)>> {
    let cast = ids(&["AINO", "OTSO", "LUMI"]);
    let sets = ids(&["kahvila", "toimisto", "pysakki", "katto", "metroasema"]);
    parse_rows(text, &cast, &sets).map_err(|errors| {
        errors
            .into_iter()
            .map(|e| (e.row.expect("row"), e.problem))
            .collect()
    })
}

fn line(speaker: &str, text: &str) -> Row {
    Row::Line {
        speaker: speaker.into(),
        text: text.into(),
        emotion: None,
    }
}

fn feeling(speaker: &str, text: &str, emotion: &str) -> Row {
    Row::Line {
        speaker: speaker.into(),
        text: text.into(),
        emotion: Some(emotion.into()),
    }
}

fn scene(set: &str) -> Row {
    Row::Scene { set: set.into() }
}

fn pause(seconds: f64) -> Row {
    Row::Pause { seconds }
}

fn unknown(name: &str) -> Problem {
    Problem::UnknownCharacter(name.into())
}

#[test]
fn names_on_their_own_lines() {
    let text = "\u{feff}SISÄ. KAHVILA – ILTA\r\n\r\nAINO\r\n(vihaisena)\r\nKuka vei tuolini,\r\nja miksi?\r\n\r\nOtso (happily)\r\nMinä!\r\nLUMI (JATK.)\r\n(tauko 2 s)\r\nEn sanonut mitään.\r\n\r\nAINO:\r\nSelvä.\r\n\r\nOTSO [sad]:\r\n- Anteeksi.\r\n";
    assert_eq!(
        parse(text).unwrap(),
        [
            scene("kahvila"),
            feeling("AINO", "Kuka vei tuolini, ja miksi?", "angry"),
            feeling("OTSO", "Minä!", "happy"),
            pause(2.0),
            line("LUMI", "En sanonut mitään."),
            line("AINO", "Selvä."),
            feeling("OTSO", "Anteeksi.", "sad"),
        ]
    );
}

#[test]
fn scene_headings_and_pauses() {
    let text = "Kohtaus 3: Pysäkki\nINT. Office - NIGHT\nSCENE 4 — ROOFTOP\nPaikka: metroasema\nULKO. KATTO.\n(pause 3)\n(lyhyt tauko, noin yksi sekunti)\nKolmen sekunnin hiljaisuus.\nA pause of 2,5 seconds.\nAINO - Valmis.\nOtso – Niin minäkin.\n";
    assert_eq!(
        parse(text).unwrap(),
        [
            scene("pysakki"),
            scene("toimisto"),
            scene("katto"),
            scene("metroasema"),
            scene("katto"),
            pause(3.0),
            pause(1.0),
            pause(3.0),
            pause(2.5),
            line("AINO", "Valmis."),
            line("OTSO", "Niin minäkin."),
        ]
    );
}

#[test]
fn dashes_and_quotes_that_name_the_speaker() {
    let text = "– Missä avaimet ovat? Aino kysyy.\n- Taskussasi, Otso vastaa iloisesti.\n— En usko, sanoi Aino surullisena.\n- LUMI: Minä näin ne.\n”Katolla,” Lumi kuiskasi.\n\"Who put them there?\" asked Otso.\nLumi says, \"Not me.\"\n";
    assert_eq!(
        parse(text).unwrap(),
        [
            line("AINO", "Missä avaimet ovat?"),
            feeling("OTSO", "Taskussasi.", "happy"),
            feeling("AINO", "En usko.", "sad"),
            line("LUMI", "Minä näin ne."),
            line("LUMI", "Katolla."),
            line("OTSO", "Who put them there?"),
            line("LUMI", "Not me."),
        ]
    );
}

#[test]
fn accepted_layouts_are_read_as_before() {
    let text = "== kahvila ==\nAINO: - Viiva jää, Otso sanoo.\nOtso (iloinen): \"Lainaus\" jää.\nLUMI[angry]: (huutaa) Kello on 12:30 - myöhässä.\n(tauko 0,5)\n";
    assert_eq!(
        parse(text).unwrap(),
        [
            scene("kahvila"),
            line("AINO", "- Viiva jää, Otso sanoo."),
            feeling("OTSO", "\"Lainaus\" jää.", "happy"),
            feeling("LUMI", "(huutaa) Kello on 12:30 - myöhässä.", "angry"),
            pause(0.5),
        ]
    );
}

#[test]
fn an_unclear_line_is_flagged_and_never_given_to_someone() {
    let cases: [(&str, usize, Problem); 20] = [
        // A name that is not in the cast does not become words of the one above.
        ("AINO\nHei.\nPEKKA\nMoi.", 2, unknown("PEKKA")),
        ("PEKKA\nMoi.", 0, unknown("PEKKA")),
        ("AINO\nHei\nPekka", 2, Problem::UnclearSpeaker),
        // Narration after a finished sentence.
        ("AINO\nHei.\nOtso lähtee.", 2, Problem::UnclearSpeaker),
        ("AINO\nHei\nOtso lähtee.", 2, Problem::UnclearSpeaker),
        ("AINO\nHei.\n(nousee)", 2, Problem::UnclearSpeaker),
        // A blank line ends the words.
        ("AINO\nHei.\n\nMoi.", 3, Problem::Unreadable),
        ("AINO\n\nHei.", 0, Problem::EmptyText),
        ("AINO\nOTSO\nMoi.", 0, Problem::EmptyText),
        ("AINO:", 0, Problem::EmptyText),
        // No speaker, or only a pronoun.
        ("– Kuka siellä?", 0, Problem::NoSpeaker),
        ("\"Minä vain,\" hän sanoi.", 0, Problem::NoSpeaker),
        ("\"Minä vain.\"", 0, Problem::NoSpeaker),
        ("- Tule tänne, Aino.", 0, Problem::NoSpeaker),
        ("- Tule, Pekka sanoo.", 0, unknown("Pekka")),
        // It may be Aino calling out.
        ("AINO\nOtso - tule!", 1, Problem::UnclearSpeaker),
        (
            "AINO\nMitä?\n\nOtso kävelee ovelle.",
            3,
            Problem::Unreadable,
        ),
        (
            "- Selvä, Aino sanoo hitaasti.",
            0,
            Problem::UnknownEmotion("hitaasti".into()),
        ),
        ("(pitkä tauko)", 0, Problem::BadPause),
        ("EXT. SAUNA - DAY", 0, Problem::UnknownSet("SAUNA".into())),
    ];
    for (text, row, problem) in cases {
        let errors = parse(text).unwrap_err();
        assert!(
            errors.contains(&(row, problem.clone())),
            "{text:?}: {errors:?} lacks {row} {problem:?}"
        );
    }
}

#[test]
fn a_report_under_a_cue_stays_with_the_cued_speaker() {
    assert_eq!(
        parse("AINO\nOtso sanoi, \"ei\".").unwrap(),
        [line("AINO", "Otso sanoi, \"ei\".")]
    );
    assert_eq!(
        parse("AINO\nMuistan sen: kello oli 12.").unwrap(),
        [line("AINO", "Muistan sen: kello oli 12.")]
    );
    // A short capitalised header could be a name, so it is asked about.
    assert_eq!(
        parse("AINO\nMuista: tänään.").unwrap_err(),
        [(0, Problem::EmptyText), (1, unknown("Muista"))]
    );
}
