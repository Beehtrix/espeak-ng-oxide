// The sample bytes of the WAV file the CLI writes.

use std::process::Command;

/// Runs `<before> -w <file> <after>` and returns the file's sample bytes.
pub fn wav_samples(before: &[&str], after: &[&str]) -> Vec<u8> {
    // The thread id keeps parallel tests apart, however many times this module is loaded.
    let name = format!("espeak-rs-parity-{}-{:?}.wav", std::process::id(), std::thread::current().id());
    let path = std::env::temp_dir().join(name);
    let status = Command::new(env!("CARGO_BIN_EXE_espeak_cli"))
        .args(before)
        .arg("-w")
        .arg(&path)
        .args(after)
        .status()
        .expect("run");
    assert!(status.success());
    let bytes = std::fs::read(&path).expect("read wav");
    let _ = std::fs::remove_file(&path);
    bytes[44..].to_vec()
}
