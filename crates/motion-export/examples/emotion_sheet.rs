//! Silent emotion stills for K17 (docs/emotion-recognition-test.md): every
//! emotion on the built-in kinds of character, rendered through the same scene
//! evaluation and SVG rasterizer as export. Writes a labelled contact sheet for
//! review and unlabelled, shuffled stills for the human recognition test.
//!
//! usage: emotion_sheet NEW_OUTPUT_DIRECTORY
use motion_library::character_builder::{build_character, Recipe};
use std::{error::Error, fs, path::Path};

const EMOTIONS: [&str; 5] = ["neutral", "happy", "sad", "surprised", "angry"];
const CELL: (u32, u32) = (300, 420);
const BLIND: (u32, u32) = (200, 320);

/// Blind sheet number to (character row, emotion): a fixed shuffle, so the
/// answer key in the document stays valid when the pictures are remade.
const ORDER: [(usize, usize); 20] = [
    (0, 3),
    (2, 1),
    (1, 4),
    (3, 2),
    (0, 0),
    (2, 4),
    (3, 1),
    (1, 2),
    (0, 1),
    (3, 3),
    (2, 0),
    (1, 3),
    (0, 4),
    (3, 0),
    (2, 2),
    (1, 1),
    (0, 2),
    (3, 4),
    (2, 3),
    (1, 0),
];

fn character(
    yaml: &str,
    rig: Option<motion_rig::RigDefinition>,
) -> Result<motion_script::Character, Box<dyn Error>> {
    let mut character: motion_script::Character = serde_yaml::from_str(yaml)?;
    character.rig = rig;
    Ok(character)
}

fn pack_character(file: &str) -> Result<motion_script::Character, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/stick-studio")
        .join(file);
    let script = motion_script::parse(&motion_project::load(&path)?.source)?;
    Ok(script
        .characters
        .values()
        .next()
        .ok_or("no character")?
        .clone())
}

fn cell_svg(character: &motion_script::Character, emotion: &str) -> Result<String, Box<dyn Error>> {
    let mut script = motion_script::parse(
        "project: {fps: 24, width: 400, height: 560}\ncharacters: {}\nscenes: [{id: s, duration: 6, events: []}]\n",
    )?;
    script.characters.insert("A".into(), character.clone());
    script.scenes[0].events = serde_yaml::from_str(&format!(
        "[{{type: emotion, at: 0, actor: A, value: {emotion}}}]"
    ))?;
    let script = motion_script::parse(&motion_script::to_source(&script)?)?;
    let scene = motion_scene::evaluate(&script, 0, 2.0)?;
    Ok(motion_render::render_svg(&scene, CELL.0, CELL.1)?)
}

fn nested(svg: &str, x: u32, y: u32, view: [u32; 4]) -> String {
    let [vx, vy, vw, vh] = view;
    format!(
        "<svg x=\"{x}\" y=\"{y}\" width=\"{}\" height=\"{}\" viewBox=\"{vx} {vy} {vw} {vh}\">{}</svg>",
        CELL.0, CELL.1, svg.trim_start_matches(|c| c != '<')
    )
}

fn write_png(path: &Path, w: u32, h: u32, body: &str) -> Result<(), Box<dyn Error>> {
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><rect width=\"{w}\" height=\"{h}\" fill=\"#20262e\"/>{body}</svg>"
    );
    fs::write(path, motion_export::rasterize_svg_png(&svg)?)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let out = std::env::args()
        .nth(1)
        .ok_or("usage: emotion_sheet NEW_OUTPUT_DIRECTORY")?;
    let out = Path::new(&out);
    fs::create_dir(out)?;
    let built = build_character("A", &Recipe::default())?;
    let rows: [(&str, motion_script::Character); 4] = [
        (
            "Aino (tikku-ukkostudio)",
            pack_character("cast/aino.kilsat")?,
        ),
        (
            "Veikko (tikku-ukkostudio)",
            pack_character("characters/veikko.kilsat")?,
        ),
        (
            "Hahmonrakentaja",
            character(
                "{asset: characters/a-built-original, default_pose: idle}",
                Some(built),
            )?,
        ),
        (
            "Rigitön perushahmo",
            character("{asset: emma, default_pose: idle}", None)?,
        ),
    ];
    let full = [0, 0, CELL.0, CELL.1];
    for (name, view) in [("emotions.png", full), ("faces.png", [90, 60, 120, 168])] {
        let mut body = String::new();
        for (row, (label, subject)) in rows.iter().enumerate() {
            let y = row as u32 * (CELL.1 + 22);
            for (column, emotion) in EMOTIONS.iter().enumerate() {
                let x = column as u32 * CELL.0;
                body.push_str(&nested(&cell_svg(subject, emotion)?, x, y + 22, view));
                body.push_str(&format!("<text x=\"{}\" y=\"{}\" fill=\"#e8e8e8\" font-size=\"15\" font-family=\"sans-serif\" text-anchor=\"middle\">{label} · {emotion}</text>", x + CELL.0 / 2, y + 16));
            }
        }
        write_png(&out.join(name), CELL.0 * 5, (CELL.1 + 22) * 4, &body)?;
    }
    // The blind sheet: numbers only, no names, five pictures a row.
    let mut body = String::new();
    for (index, (row, emotion)) in ORDER.iter().enumerate() {
        let (x, y) = (
            (index as u32 % 5) * BLIND.0,
            (index as u32 / 5) * (BLIND.1 + 26),
        );
        // The rigless figure is small, so it is shown closer.
        let [vx, vy, vw, vh] = if *row == 3 {
            [90, 180, 120, 160]
        } else {
            [50, 90, 200, 320]
        };
        let svg = cell_svg(&rows[*row].1, EMOTIONS[*emotion])?;
        body.push_str(&format!("<svg x=\"{x}\" y=\"{}\" width=\"{}\" height=\"{}\" viewBox=\"{vx} {vy} {vw} {vh}\">{}</svg><text x=\"{}\" y=\"{}\" fill=\"#e8e8e8\" font-size=\"18\" font-family=\"sans-serif\" text-anchor=\"middle\">{}</text>", y + 26, BLIND.0, BLIND.1, svg.trim_start_matches(|c| c != '<'), x + BLIND.0 / 2, y + 20, index + 1));
    }
    write_png(
        &out.join("sokkotesti.png"),
        BLIND.0 * 5,
        (BLIND.1 + 26) * 4,
        &body,
    )?;
    Ok(())
}
