//! What a Finnish voice reads for each sentence of a listening set, and whether
//! the text mouth estimate can shape it (`id | focus | text` lines in,
//! tab-separated `id focus written spoken mouth` out).
use motion_lipsync::{finnish, finnish_text::spoken_form};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("usage: finnish_spoken FILE")?;
    for line in std::fs::read_to_string(path)?.lines() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let mut fields = line.splitn(3, '|').map(str::trim);
        let (Some(id), Some(focus), Some(text)) = (fields.next(), fields.next(), fields.next())
        else {
            return Err(format!("expected `id | focus | text`: {line}").into());
        };
        let spoken = spoken_form(text);
        // Any span will do: only the text decides whether there are shapes.
        let mouth = match finnish::estimate(&spoken, 240_000, 0, 240_000) {
            Ok(_) => "ok".to_string(),
            Err(error) => format!("lepää: {error}"),
        };
        println!("{id}\t{focus}\t{text}\t{spoken}\t{mouth}");
    }
    Ok(())
}
