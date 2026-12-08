#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

struct DataDir(PathBuf);

impl DataDir {
    fn with_phondata(tag: &str, make: fn(&Path) -> std::io::Result<()>) -> std::io::Result<Self> {
        let root = std::env::temp_dir().join(format!("espeak-{tag}-{}", std::process::id()));
        std::fs::create_dir(&root)?;
        let dir = DataDir(root);
        let data = dir.0.join("espeak-ng-data");
        std::fs::create_dir(&data)?;
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("espeak-ng-data");
        for entry in std::fs::read_dir(source)? {
            let entry = entry?;
            if entry.file_name() != "phondata" {
                std::os::unix::fs::symlink(entry.path(), data.join(entry.file_name()))?;
            }
        }
        make(&data.join("phondata"))?;
        Ok(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        if let Err(err) = std::fs::remove_dir_all(&self.0) {
            eprintln!("cannot remove {}: {err}", self.0.display());
        }
    }
}

fn assert_synthesis_names_phondata(dir: &DataDir) {
    let out = Command::new(env!("CARGO_BIN_EXE_espeak_cli"))
        .arg(format!("--path={}", dir.0.display()))
        .env("ESPEAK_DATA_PATH", &dir.0)
        .args(["--stdout", "hello"])
        .output()
        .expect("spawn");
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert!(
        !out.status.success(),
        "exit 0 with {} bytes",
        out.stdout.len()
    );
    let file = dir.0.join("espeak-ng-data").join("phondata");
    assert!(
        stderr.contains(&file.display().to_string()),
        "stderr: {stderr}"
    );
}

#[test]
fn a_failed_synthesis_leaves_the_wave_file_alone() {
    let dir =
        DataDir::with_phondata("kept-wave", |path| std::fs::write(path, [])).expect("data dir");
    let wave = dir.0.join("out.wav");
    std::fs::write(&wave, b"previous take").expect("seed");
    let out = Command::new(env!("CARGO_BIN_EXE_espeak_cli"))
        .arg(format!("--path={}", dir.0.display()))
        .arg("-w")
        .arg(&wave)
        .arg("hello")
        .output()
        .expect("spawn");
    assert!(!out.status.success());
    assert_eq!(std::fs::read(&wave).expect("read"), b"previous take");
}

#[test]
fn synthesis_with_empty_phondata_fails_and_names_the_file() {
    let dir = DataDir::with_phondata("empty-phondata", |path| std::fs::write(path, []))
        .expect("data dir");
    assert_synthesis_names_phondata(&dir);
}

#[test]
fn synthesis_with_unreadable_phondata_fails_and_names_the_file() {
    let dir = DataDir::with_phondata("unreadable-phondata", |path| std::fs::create_dir(path))
        .expect("data dir");
    assert_synthesis_names_phondata(&dir);
}
