use std::fmt::Display;
use std::io::ErrorKind;
use std::path::Path;

/// Loads from the data directory `dir`, or returns `None` when it does not exist.
///
/// # Panics
/// Panics when `dir` exists but cannot be inspected or is not a directory, or when `build` fails.
pub fn load_from<T, E: Display>(
    dir: &Path,
    build: impl FnOnce(&Path) -> Result<T, E>,
) -> Option<T> {
    if !directory_exists(dir) {
        eprintln!("[SKIP] no data directory at {}", dir.display());
        return None;
    }
    match build(dir) {
        Ok(loaded) => Some(loaded),
        Err(error) => panic!("loading from {} failed: {error}", dir.display()),
    }
}

fn directory_exists(dir: &Path) -> bool {
    match dir.symlink_metadata() {
        Ok(_) => {
            assert!(dir.is_dir(), "{} is not a directory", dir.display());
            true
        }
        Err(error) if error.kind() == ErrorKind::NotFound => false,
        Err(error) => panic!("inspecting {} failed: {error}", dir.display()),
    }
}
