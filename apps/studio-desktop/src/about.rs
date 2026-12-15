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

/// Text of the error report. `status` is the last status-bar message, `detail`
/// a short description of the current project (never its contents).
pub fn report_text(status: &str, detail: &str, unix_seconds: u64) -> String {
    format!(
        "Koeta Studio: virheraportti\n\
         Versio: {VERSION}\n\
         Järjestelmä: {os} / {arch}\n\
         Aika (Unix-sekunteja): {unix_seconds}\n\
         Viimeisin tilaviesti: {status}\n\
         Projekti: {detail}\n\
         \n\
         Tämä tiedosto on luotu paikallisesti eikä sitä ole lähetetty minnekään.\n\
         Liitä se itse virheilmoitukseen, jos haluat.\n",
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
    )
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
            ui.label(format!(
                "{} / {}",
                std::env::consts::OS,
                std::env::consts::ARCH
            ));
            ui.add_space(4.0);
            ui.label("Koeta Studio toimii ilman verkkoyhteyttä. Mitään tietoja ei lähetetä.");
            ui.label(
                "Lisenssit: katso sovelluksen mukana tuleva THIRD-PARTY-LICENSES.txt ja \
                 licenses-kansio.",
            );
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
