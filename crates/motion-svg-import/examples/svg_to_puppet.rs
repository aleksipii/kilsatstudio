//! `cargo run -p motion-svg-import --example svg_to_puppet -- kuva.svg ulos/`
//! writes `<id>.yaml` (rig definition) and `<id>-preview.svg`, and prints the
//! diagnostics. Reads only the given file.
use motion_svg_import::{import_svg_file, ImportOptions};
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(input), Some(out_dir)) = (args.next(), args.next()) else {
        eprintln!("käyttö: svg_to_puppet <kuva.svg> <kansio>");
        std::process::exit(2);
    };
    let input = PathBuf::from(input);
    let id = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("svg_puppet")
        .replace(|c: char| !c.is_ascii_alphanumeric() && c != '-', "_");
    let options = ImportOptions {
        id: id.clone(),
        ..ImportOptions::default()
    };
    match import_svg_file(&input, &options) {
        Ok(draft) => {
            for d in &draft.diagnostics {
                eprintln!("{d}");
            }
            let dir = PathBuf::from(out_dir);
            std::fs::create_dir_all(&dir).expect("kansion luonti");
            std::fs::write(dir.join(format!("{id}.yaml")), draft.to_yaml()).expect("yaml");
            let preview = draft.preview_svg().expect("esikatselu");
            std::fs::write(dir.join(format!("{id}-preview.svg")), preview).expect("svg");
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
