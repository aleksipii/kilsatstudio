//! Records the source commit for the "Tietoja" window and the error report.
//! Falls back to "tuntematon" outside a git checkout (e.g. a source archive).
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

fn main() {
    let commit = git(&["rev-parse", "--short=12", "HEAD"]).unwrap_or_else(|| "tuntematon".into());
    // The commit's own date keeps the value reproducible for one commit.
    let date = git(&["log", "-1", "--format=%cs"]).unwrap_or_else(|| "tuntematon".into());
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"]).is_some();
    println!(
        "cargo:rustc-env=KOETA_GIT_COMMIT={commit}{}",
        if dirty { "+muutoksia" } else { "" }
    );
    println!("cargo:rustc-env=KOETA_GIT_DATE={date}");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../.git/HEAD");
}
