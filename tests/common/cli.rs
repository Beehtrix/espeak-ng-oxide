use std::process::Command;

pub const BIN: &str = env!("CARGO_BIN_EXE_espeak_cli");

/// A command for `espeak_cli` that reads the repository's data, whatever the caller's
/// environment and working directory.
pub fn espeak_cli() -> Command {
    let mut cmd = Command::new(BIN);
    cmd.env("ESPEAK_DATA_PATH", env!("CARGO_MANIFEST_DIR"));
    cmd
}
