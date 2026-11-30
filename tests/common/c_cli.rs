// The CLI as the C expectations were recorded: `-q <flag>` text and the PCM of `-w`.

use std::process::Command;

#[path = "wav.rs"]
mod wav;

/// The trimmed standard output of `<args> -- <input>`.
pub fn text(args: &[&str], input: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_espeak_cli")).args(args).args(["--", input]).output().expect("run");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// The sample bytes of the WAV file that `<args> -w <file> -- <input>` writes.
pub fn pcm(args: &[&str], input: &str) -> Vec<u8> {
    wav::wav_samples(args, &["--", input])
}
