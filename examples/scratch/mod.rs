use std::io;
use std::path::{Path, PathBuf};

/// A temporary directory that this process created, removed on drop.
pub struct ScratchDir(PathBuf);

impl ScratchDir {
    /// Creates `<temp>/<name>-<pid>`, failing if it already exists.
    pub fn create(name: &str) -> io::Result<Self> {
        let path = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        std::fs::create_dir(&path)?;
        Ok(Self(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            eprintln!("could not remove {}: {error}", self.0.display());
        }
    }
}
