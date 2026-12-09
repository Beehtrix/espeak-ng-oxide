// The CLI's text output as the C expectations were recorded.

use std::process::Command;

/// The trimmed standard output of `<args> -- <input>`.
pub fn text(args: &[&str], input: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_espeak_cli"))
        .env("ESPEAK_DATA_PATH", env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .args(["--", input])
        .output()
        .expect("run");
    assert!(
        out.status.success(),
        "espeak_cli failed ({}) for {args:?} {input:?}: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}
