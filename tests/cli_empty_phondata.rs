#![cfg(unix)]

use std::path::Path;

#[path = "common/cli.rs"]
mod cli;
#[path = "common/scratch.rs"]
mod scratch;

use scratch::Scratch;

fn data_dir(make: fn(&Path) -> std::io::Result<()>) -> std::io::Result<Scratch> {
    let dir = Scratch::new();
    let data = dir.join("espeak-ng-data");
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

fn assert_synthesis_names_phondata(dir: &Path) {
    let out = cli::espeak_cli()
        .arg(format!("--path={}", dir.display()))
        .env("ESPEAK_DATA_PATH", dir)
        .args(["--stdout", "hello"])
        .output()
        .expect("spawn");
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert!(
        !out.status.success(),
        "exit 0 with {} bytes",
        out.stdout.len()
    );
    let file = dir.join("espeak-ng-data").join("phondata");
    assert!(
        stderr.contains(&file.display().to_string()),
        "stderr: {stderr}"
    );
}

#[test]
fn a_failed_synthesis_leaves_the_wave_file_alone() {
    let dir = data_dir(|path| std::fs::write(path, [])).expect("data dir");
    let wave = dir.join("out.wav");
    std::fs::write(&wave, b"previous take").expect("seed");
    let out = cli::espeak_cli()
        .arg(format!("--path={}", dir.display()))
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
    let dir = data_dir(|path| std::fs::write(path, [])).expect("data dir");
    assert_synthesis_names_phondata(&dir);
}

#[test]
fn synthesis_with_unreadable_phondata_fails_and_names_the_file() {
    let dir = data_dir(|path| std::fs::create_dir(path)).expect("data dir");
    assert_synthesis_names_phondata(&dir);
}
