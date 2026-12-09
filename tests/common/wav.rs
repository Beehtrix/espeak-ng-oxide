use std::process::Command;

#[path = "scratch.rs"]
pub mod scratch;

/// Runs `<before> -w <file> <after>` and returns the file's sample bytes.
pub fn wav_samples(before: &[&str], after: &[&str]) -> Vec<u8> {
    let dir = scratch::Scratch::new();
    let path = dir.join("out.wav");
    let status = Command::new(env!("CARGO_BIN_EXE_espeak_cli"))
        .env("ESPEAK_DATA_PATH", env!("CARGO_MANIFEST_DIR"))
        .args(before)
        .arg("-w")
        .arg(&path)
        .args(after)
        .status()
        .expect("run");
    assert!(status.success());
    let bytes = std::fs::read(&path).expect("read wav");
    bytes[44..].to_vec()
}
