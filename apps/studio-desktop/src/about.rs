//! "Tietoja" window and the offline error report.
//!
//! The report is a plain text file written under the user's own application
//! support folder. Nothing is sent anywhere; the user decides whether to attach
//! the file to a bug report.
use eframe::egui;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Application version from Cargo (the workspace version).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Short git commit the binary was built from (see `build.rs`).
pub const COMMIT: &str = env!("KOETA_GIT_COMMIT");
/// Date of that commit (YYYY-MM-DD), not the wall-clock build time.
pub const COMMIT_DATE: &str = env!("KOETA_GIT_DATE");

/// UTC time as ISO 8601 (`2026-12-15T10:20:30Z`) from Unix seconds.
pub fn iso_utc(unix_seconds: u64) -> String {
    let days = (unix_seconds / 86_400) as i64;
    let rest = unix_seconds % 86_400;
    // Civil-from-days (proleptic Gregorian calendar).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

/// Versions of the bundled speech tools, or empty without a bundle.
pub fn tool_versions() -> Vec<(&'static str, String)> {
    let exe = std::env::current_exe().ok();
    let root = crate::bundled_speech::locate(
        exe.as_deref(),
        std::env::var_os(crate::bundled_speech::ENV_OVERRIDE).map(PathBuf::from),
    );
    root.map(|root| crate::bundled_speech::declared_versions(&root))
        .unwrap_or_default()
}

fn tool_lines(tools: &[(&str, String)]) -> String {
    if tools.is_empty() {
        return "Mukana tulevat työkalut: ei puhepakettia tässä ajossa\n".to_owned();
    }
    tools
        .iter()
        .map(|(name, version)| format!("{name}: {version}\n"))
        .collect()
}

/// Text of the error report. `status` is the last status-bar message, `detail`
/// a short description of the current project (never its contents).
pub fn report_text(status: &str, detail: &str, unix_seconds: u64) -> String {
    report_text_with(status, detail, unix_seconds, &tool_versions())
}

fn report_text_with(
    status: &str,
    detail: &str,
    unix_seconds: u64,
    tools: &[(&str, String)],
) -> String {
    let tools = tool_lines(tools);
    format!(
        "Koeta Studio: virheraportti\n\
         Versio: {VERSION}\n\
         Lähdekoodin commit: {COMMIT} ({COMMIT_DATE})\n\
         Järjestelmä: {os} / {arch}\n\
         Aika (UTC): {time}\n\
         {tools}\
         Lisenssit: THIRD-PARTY-LICENSES.txt ja NOTICE sovelluksen mukana\n\
         Viimeisin tilaviesti: {status}\n\
         Projekti: {detail}\n\
         \n\
         Tämä tiedosto on luotu paikallisesti eikä sitä ole lähetetty minnekään.\n\
         Liitä se itse virheilmoitukseen, jos haluat.\n",
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        time = iso_utc(unix_seconds),
    )
}

/// A licence file shipped beside the application: the bundle's
/// `Contents/Resources`, or the repository root in a developer build.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn licence_file(name: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok();
    let bundled = exe
        .as_deref()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .map(|contents| contents.join("Resources").join(name));
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(name);
    bundled
        .into_iter()
        .chain([source])
        .find(|path| path.is_file())
}

/// Folder for reports: `<base>/Koeta Studio/virheraportit`.
pub fn report_dir(base: &Path) -> PathBuf {
    base.join("Koeta Studio").join("virheraportit")
}

/// `~/Library/Application Support` (macOS) or `$HOME` fallback.
pub fn default_base() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    Some(if cfg!(target_os = "macos") {
        home.join("Library").join("Application Support")
    } else {
        home.join(".local").join("share")
    })
}

/// Write the report without overwriting an existing file; returns its path.
pub fn save_report(base: &Path, status: &str, detail: &str) -> std::io::Result<PathBuf> {
    let dir = report_dir(base);
    fs::create_dir_all(&dir)?;
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let text = report_text(status, detail, seconds);
    for n in 0..1000u32 {
        let name = if n == 0 {
            format!("virheraportti-{seconds}.txt")
        } else {
            format!("virheraportti-{seconds}-{n}.txt")
        };
        let path = dir.join(name);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                std::io::Write::write_all(&mut file, text.as_bytes())?;
                return Ok(path);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(std::io::Error::other("virheraporttien nimet loppuivat"))
}

/// Draw the window. `saved` holds the result line of the last save attempt.
pub fn show(
    ctx: &egui::Context,
    open: &mut bool,
    status: &str,
    detail: &str,
    saved: &mut Option<String>,
) {
    crate::a11y::window(
        ctx,
        "Tietoja · Koeta Studio",
        open,
        false,
        |window| window.id(egui::Id::new("about-window")).min_width(300.0),
        |ui| {
            ui.label(format!("Versio {VERSION}"));
            ui.label(format!("Lähdekoodin commit: {COMMIT} ({COMMIT_DATE})"));
            ui.label(format!(
                "{} / {}",
                std::env::consts::OS,
                std::env::consts::ARCH
            ));
            ui.add_space(4.0);
            ui.label("Koeta Studio toimii ilman verkkoyhteyttä. Mitään tietoja ei lähetetä.");
            ui.label(
                "Lisenssit: THIRD-PARTY-LICENSES.txt (Rust-kirjastot) ja NOTICE \
                 (fontit, mallit ja äänet) tulevat sovelluksen mukana.",
            );
            let tools = ui.ctx().data_mut(|data| {
                data.get_temp_mut_or_insert_with(egui::Id::new("about-tools"), tool_versions)
                    .clone()
            });
            egui::CollapsingHeader::new("Työkalujen versiot")
                .id_salt("about-tool-versions")
                .show(ui, |ui| {
                    ui.label(tool_lines(&tools).trim_end());
                });
            #[cfg(target_os = "macos")]
            ui.horizontal(|ui| {
                for (label, file) in [
                    ("Avaa lisenssit", "THIRD-PARTY-LICENSES.txt"),
                    ("Avaa NOTICE", "NOTICE"),
                ] {
                    let path = licence_file(file);
                    let button = ui.add_enabled(path.is_some(), egui::Button::new(label));
                    if button.clicked() {
                        if let Some(path) = path {
                            // Hands the file to the default text viewer; no network.
                            let _ = std::process::Command::new("open").arg(path).spawn();
                        }
                    }
                }
            });
            ui.add_space(6.0);
            if ui
                .button("Tallenna virheraportti tiedostoon")
                .on_hover_text(
                    "Tallentaa version ja viimeisimmän tilaviestin tekstitiedostoon. Ei lähetystä.",
                )
                .clicked()
            {
                *saved = Some(match default_base() {
                    Some(base) => match save_report(&base, status, detail) {
                        Ok(path) => format!("Raportti tallennettu: {}", path.display()),
                        Err(error) => format!("Raportin tallennus epäonnistui: {error}"),
                    },
                    None => "Raportin tallennus epäonnistui: kotikansiota ei löytynyt".to_owned(),
                });
            }
            if let Some(line) = saved.as_deref() {
                ui.label(line);
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("koeta-about-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn report_has_version_and_status_and_says_nothing_was_sent() {
        let text = report_text("Virhe: jokin meni pieleen", "kohtaus 1", 42);
        assert!(text.contains(&format!("Versio: {VERSION}")));
        assert!(text.contains("Virhe: jokin meni pieleen"));
        assert!(text.contains("ole lähetetty minnekään"));
        assert!(!text.contains("http"));
    }

    #[test]
    fn report_has_commit_iso_time_licences_and_tool_versions() {
        let tools = [("Kokoro-malli", "abc123".to_owned())];
        let text = report_text_with("tila", "projekti", 1_765_794_030, &tools);
        assert!(
            text.contains(&format!("Lähdekoodin commit: {COMMIT}")),
            "{text}"
        );
        assert!(!COMMIT.is_empty());
        assert!(text.contains("Aika (UTC): 2025-12-15T10:20:30Z"), "{text}");
        assert!(text.contains("Kokoro-malli: abc123"));
        assert!(text.contains("THIRD-PARTY-LICENSES.txt"));
        assert!(!text.contains("Unix-sekunteja"));
    }

    #[test]
    fn iso_time_handles_epoch_leap_days_and_year_ends() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso_utc(1_709_251_199), "2024-02-29T23:59:59Z");
        assert_eq!(iso_utc(4_102_444_799), "2099-12-31T23:59:59Z");
    }

    #[test]
    fn declared_tool_versions_come_from_the_bundle_descriptor_only() {
        let root = temp("tools");
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join(crate::bundled_speech::DESCRIPTOR),
            r#"{"kokoro":{"revision":"rev1"},"piper":{"model_version":"p2"},
               "rhubarb":{"version":"1.13"},"ffmpeg":{"version":"7.1"}}"#,
        )
        .unwrap();
        let tools = crate::bundled_speech::declared_versions(&root);
        assert_eq!(
            tools,
            vec![
                ("Kokoro-malli", "rev1".to_owned()),
                ("Piper-malli", "p2".to_owned()),
                ("Rhubarb", "1.13".to_owned()),
                ("FFmpeg", "7.1".to_owned())
            ]
        );
        assert!(crate::bundled_speech::declared_versions(&root.join("ei-ole")).is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn saving_never_overwrites_and_stays_under_the_report_folder() {
        let base = temp("save");
        let a = save_report(&base, "a", "x").unwrap();
        let b = save_report(&base, "b", "x").unwrap();
        assert_ne!(a, b);
        assert!(a.starts_with(report_dir(&base)));
        assert!(fs::read_to_string(&a)
            .unwrap()
            .contains("Viimeisin tilaviesti: a"));
        assert!(fs::read_to_string(&b)
            .unwrap()
            .contains("Viimeisin tilaviesti: b"));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn window_buttons_are_named_for_accessibility() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut open = true;
        let mut saved = None;
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            show(ctx, &mut open, "tila", "projekti", &mut saved);
        });
        let update = output.platform_output.accesskit_update.expect("accesskit");
        assert!(update.nodes.iter().any(|(_, node)| node
            .label()
            .is_some_and(|l| l.contains("Tallenna virheraportti"))));
    }
}
