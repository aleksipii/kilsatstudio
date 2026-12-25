//! Finds a locally installed FFmpeg without starting a shell or any program.
//!
//! The stock release app ships no FFmpeg. A Finder-launched macOS app has a
//! minimal `PATH`, so the usual Homebrew locations are checked first. Only an
//! existing, executable regular file is ever returned.
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Common install folders, checked before `PATH`.
const COMMON_DIRS: [&str; 3] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"];

/// True for an existing regular file that has an execute bit (Unix) or simply
/// exists (other platforms). Symbolic links are followed.
pub(crate) fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// First `ffmpeg` found in `dirs`, then in the folders of `path_var`.
/// Relative folders are ignored so the result is always an absolute path.
pub(crate) fn find_ffmpeg(dirs: &[PathBuf], path_var: Option<&OsStr>) -> Option<PathBuf> {
    let from_path: Vec<PathBuf> = path_var
        .map(|value| std::env::split_paths(value).collect())
        .unwrap_or_default();
    dirs.iter()
        .chain(from_path.iter())
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join("ffmpeg"))
        .find(|candidate| is_executable_file(candidate))
}

/// Looks in the common folders and the process `PATH`.
pub(crate) fn detect() -> Option<PathBuf> {
    let dirs: Vec<PathBuf> = COMMON_DIRS.iter().map(PathBuf::from).collect();
    let path_var = std::env::var_os("PATH");
    find_ffmpeg(&dirs, path_var.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("koeta-ffmpeg-detect-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(unix)]
    fn fake(dir: &Path, executable: bool) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("ffmpeg");
        std::fs::write(&path, b"#!/bin/sh\n").unwrap();
        let mode = if executable { 0o755 } else { 0o644 };
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        path
    }

    #[cfg(unix)]
    #[test]
    fn finds_an_executable_in_a_listed_folder() {
        let dir = temp_dir("listed");
        let path = fake(&dir, true);
        assert_eq!(find_ffmpeg(std::slice::from_ref(&dir), None), Some(path));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn skips_files_that_are_not_executable() {
        let dir = temp_dir("plain");
        fake(&dir, false);
        assert_eq!(find_ffmpeg(std::slice::from_ref(&dir), None), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn falls_back_to_path_and_prefers_listed_folders() {
        let first = temp_dir("first");
        let second = temp_dir("second");
        let in_second = fake(&second, true);
        let path_var = std::env::join_paths([&second]).unwrap();
        assert_eq!(
            find_ffmpeg(std::slice::from_ref(&first), Some(path_var.as_os_str())),
            Some(in_second)
        );
        let in_first = fake(&first, true);
        assert_eq!(
            find_ffmpeg(std::slice::from_ref(&first), Some(path_var.as_os_str())),
            Some(in_first)
        );
        let _ = std::fs::remove_dir_all(first);
        let _ = std::fs::remove_dir_all(second);
    }

    #[test]
    fn ignores_missing_directories_and_relative_path_entries() {
        let missing = std::env::temp_dir().join("koeta-ffmpeg-detect-missing-dir");
        assert_eq!(find_ffmpeg(&[missing], None), None);
        let path_var = std::env::join_paths(["relative/bin"]).unwrap();
        assert_eq!(find_ffmpeg(&[], Some(path_var.as_os_str())), None);
    }

    #[test]
    fn a_directory_named_ffmpeg_is_not_a_program() {
        let dir = temp_dir("dir");
        std::fs::create_dir_all(dir.join("ffmpeg")).unwrap();
        assert!(!is_executable_file(&dir.join("ffmpeg")));
        assert_eq!(find_ffmpeg(std::slice::from_ref(&dir), None), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
