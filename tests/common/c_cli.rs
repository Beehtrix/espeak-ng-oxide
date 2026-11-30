// The CLI as the C expectations were recorded: `-q <flag>` text and the PCM of `-w`.

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

pub fn cli(args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_espeak_cli"));
    cmd.args(args);
    cmd
}

/// The trimmed standard output of `<args> -- <input>`.
pub fn text(args: &[&str], input: &str) -> String {
    let out = cli(args).args(["--", input]).output().expect("run");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// The sample bytes of the WAV file that `<args> -w <file> -- <input>` writes.
pub fn pcm(args: &[&str], input: &str) -> Vec<u8> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("espeak-c-parity-{}-{n}.wav", std::process::id()));
    let status = cli(args).arg("-w").arg(&path).args(["--", input]).status().expect("run");
    assert!(status.success());
    let bytes = std::fs::read(&path).expect("wav");
    let _ = std::fs::remove_file(&path);
    bytes[44..].to_vec()
}
