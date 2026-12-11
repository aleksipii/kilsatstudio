//! Contact sheets of built characters: a line-up of recipes and every library
//! gesture, rendered through the same scene evaluation and SVG rasterizer as
//! export. Writes `lineup.png` and `gestures.png` into a new directory.
//!
//! usage: character_sheet NEW_OUTPUT_DIRECTORY
use motion_library::character_builder::{build_character, Recipe};
use std::{error::Error, fs, path::Path};

const CELL: (u32, u32) = (300, 420);

/// One cell: a recipe, extra events for actor `A` and the time to show.
struct Cell {
    label: String,
    rig: motion_rig::RigDefinition,
    events: String,
    time: f64,
}

fn cell_svg(cell: &Cell) -> Result<String, Box<dyn Error>> {
    let source = format!(
        "project: {{fps: 24, width: {}, height: {}}}\ncharacters: {{}}\nscenes: [{{id: s, duration: 6, events: []}}]\n",
        CELL.0 * 4 / 3,
        CELL.1 * 4 / 3,
    );
    let mut script = motion_script::parse(&source)?;
    let mut character: motion_script::Character =
        serde_yaml::from_str("{asset: characters/a-built-original, default_pose: idle}")?;
    character.rig = Some(cell.rig.clone());
    script.characters.insert("A".into(), character);
    script.scenes[0].events = serde_yaml::from_str(&format!("[{}]", cell.events))?;
    // Re-parse so the full validation runs on the finished screenplay.
    let script = motion_script::parse(&motion_script::to_source(&script)?)?;
    let scene = motion_scene::evaluate(&script, 0, cell.time)?;
    Ok(motion_render::render_svg(&scene, CELL.0, CELL.1)?)
}

/// Lay `cells` out in a grid. `zoom` shows only that `[x, y, w, h]` part of
/// each cell picture, scaled up to the cell.
fn sheet(
    cells: &[Cell],
    columns: u32,
    zoom: Option<[u32; 4]>,
    path: &Path,
) -> Result<(), Box<dyn Error>> {
    let rows = (cells.len() as u32).div_ceil(columns);
    let label_h = 22;
    let (w, h) = (CELL.0 * columns, (CELL.1 + label_h) * rows);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><rect width=\"{w}\" height=\"{h}\" fill=\"#20262e\"/>"
    );
    for (index, cell) in cells.iter().enumerate() {
        let (col, row) = (index as u32 % columns, index as u32 / columns);
        let (x, y) = (col * CELL.0, row * (CELL.1 + label_h));
        let inner = cell_svg(cell)?;
        let inner = inner.trim_start_matches(|c| c != '<');
        let [zx, zy, zw, zh] = zoom.unwrap_or([0, 0, CELL.0, CELL.1]);
        svg.push_str(&format!(
            "<svg x=\"{x}\" y=\"{}\" width=\"{}\" height=\"{}\" viewBox=\"{zx} {zy} {zw} {zh}\">",
            y + label_h,
            CELL.0,
            CELL.1
        ));
        svg.push_str(inner);
        svg.push_str("</svg>");
        svg.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" fill=\"#e8e8e8\" font-size=\"15\" font-family=\"sans-serif\" text-anchor=\"middle\">{}</text>",
            x + CELL.0 / 2,
            y + 16,
            cell.label
        ));
    }
    svg.push_str("</svg>");
    fs::write(path, motion_export::rasterize_svg_png(&svg)?)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let out = std::env::args()
        .nth(1)
        .ok_or("usage: character_sheet NEW_OUTPUT_DIRECTORY")?;
    let out = Path::new(&out);
    fs::create_dir(out)?;
    let lineup = lineup_cells();
    sheet(&lineup, 6, None, &out.join("lineup.png"))?;
    // Faces and accessories up close.
    sheet(&lineup, 6, Some([75, 40, 150, 210]), &out.join("faces.png"))?;
    sheet(
        &gesture_cells(&built(&Recipe::default())),
        6,
        None,
        &out.join("gestures.png"),
    )?;
    let wide = Recipe {
        body: motion_library::character_builder::Body::Sturdy,
        ..Recipe::default()
    };
    sheet(
        &gesture_cells(&built(&wide)),
        6,
        None,
        &out.join("gestures_sturdy.png"),
    )?;
    let child = Recipe {
        height: motion_library::character_builder::Height::Short,
        head_size: motion_library::character_builder::HeadSize::Large,
        ..Recipe::default()
    };
    sheet(
        &gesture_cells(&built(&child)),
        6,
        None,
        &out.join("gestures_short_big_head.png"),
    )?;
    let tall = Recipe {
        height: motion_library::character_builder::Height::Tall,
        body: motion_library::character_builder::Body::Slim,
        ..Recipe::default()
    };
    sheet(
        &gesture_cells(&built(&tall)),
        6,
        None,
        &out.join("gestures_tall.png"),
    )?;
    // A stick-studio cast member: the gesture layer is shared with built rigs.
    let pack =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/stick-studio/cast/aino.kilsat");
    let stick = motion_script::parse(&motion_project::load(&pack)?.source)?;
    let rig = stick
        .characters
        .values()
        .find_map(|c| c.rig.clone())
        .ok_or("stick cast member has no rig")?;
    sheet(
        &gesture_cells(&rig),
        6,
        None,
        &out.join("gestures_stick.png"),
    )?;
    Ok(())
}

fn built(recipe: &Recipe) -> motion_rig::RigDefinition {
    build_character("A", recipe).expect("recipe builds")
}

fn still(label: &str, recipe: Recipe) -> Cell {
    Cell {
        label: label.into(),
        rig: built(&recipe),
        events: String::new(),
        time: 1.0,
    }
}

const GESTURES: [&str; 14] = [
    "wave",
    "point",
    "nod",
    "shrug",
    "shake_head",
    "facepalm",
    "arms_crossed",
    "thumbs_up",
    "bow",
    "jump",
    "clap",
    "think",
    "stumble",
    "laugh",
];

fn lineup_cells() -> Vec<Cell> {
    use motion_library::character_builder::*;
    let base = Recipe::default();
    vec![
        // The same six recipes as before version 2.
        still("default", base),
        still(
            "slim",
            Recipe {
                body: Body::Slim,
                hair: Hair::Long,
                top: Top::Dress,
                top_color: [190, 70, 90],
                ..base
            },
        ),
        still(
            "sturdy",
            Recipe {
                body: Body::Sturdy,
                head: Head::Square,
                hair: Hair::Bald,
                top: Top::Jacket,
                ..base
            },
        ),
        still(
            "bob",
            Recipe {
                hair: Hair::Bob,
                head: Head::Oval,
                legs: Legs::Skirt,
                hair_color: [30, 26, 24],
                ..base
            },
        ),
        still(
            "spiky",
            Recipe {
                hair: Hair::Spiky,
                top: Top::Tee,
                legs: Legs::Shorts,
                hair_color: [220, 170, 60],
                ..base
            },
        ),
        still(
            "bun",
            Recipe {
                body: Body::Slim,
                hair: Hair::Bun,
                skin_color: [120, 80, 56],
                ..base
            },
        ),
        // Version 2: height, head size, eyes and accessories.
        still(
            "tall, cap, beard",
            Recipe {
                height: Height::Tall,
                body: Body::Sturdy,
                hat: Hat::Cap,
                facial_hair: FacialHair::Beard,
                accessory_color: [60, 120, 70],
                ..base
            },
        ),
        still(
            "short, big head",
            Recipe {
                height: Height::Short,
                head_size: HeadSize::Large,
                eyes: Eyes::Wide,
                hair: Hair::Bun,
                top: Top::Dress,
                top_color: [230, 170, 60],
                ..base
            },
        ),
        still(
            "glasses, tie",
            Recipe {
                glasses: Glasses::Round,
                neckwear: Neckwear::Tie,
                top: Top::Jacket,
                hair: Hair::Bald,
                facial_hair: FacialHair::Mustache,
                ..base
            },
        ),
        still(
            "lashes, scarf",
            Recipe {
                eyes: Eyes::Lashes,
                neckwear: Neckwear::Scarf,
                hair: Hair::Long,
                head: Head::Oval,
                accessory_color: [200, 60, 120],
                ..base
            },
        ),
        still(
            "beanie, dots",
            Recipe {
                hat: Hat::Beanie,
                eyes: Eyes::Dots,
                hair: Hair::Spiky,
                top: Top::Tee,
                head_size: HeadSize::Small,
                ..base
            },
        ),
        still(
            "sleepy, square",
            Recipe {
                eyes: Eyes::Sleepy,
                glasses: Glasses::Square,
                head: Head::Square,
                height: Height::Tall,
                body: Body::Slim,
                ..base
            },
        ),
    ]
}

fn gesture_cells(rig: &motion_rig::RigDefinition) -> Vec<Cell> {
    let mut cells = vec![Cell {
        label: "stand".into(),
        rig: rig.clone(),
        events: String::new(),
        time: 1.0,
    }];
    for name in GESTURES {
        // Mid-gesture, after the attack has settled.
        cells.push(Cell {
            label: name.into(),
            rig: rig.clone(),
            events: format!("{{type: gesture, actor: A, at: 0, value: {name}, duration: 2}}"),
            time: if name == "jump" { 0.8 } else { 1.0 },
        });
    }
    cells.push(Cell {
        label: "walk".into(),
        rig: rig.clone(),
        events: "{type: move, actor: A, at: 0, x: 40, y: 0, duration: 4}".into(),
        time: 1.15,
    });
    cells.push(Cell {
        label: "sit".into(),
        rig: rig.clone(),
        events: "{type: pose, actor: A, at: 0, value: sit}".into(),
        time: 1.0,
    });
    cells
}
