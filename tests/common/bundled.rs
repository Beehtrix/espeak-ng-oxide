// The CLI's mnemonics read against the bundled data.

use std::process::Command;

/// The mnemonics of `text` with each line break written as `line_break`, or `None`
/// when `espeak-ng-data` is absent.
///
/// # Panics
/// Panics when the dictionary of `dict` is missing from the data, or the CLI cannot run
/// or fails.
pub fn mnemonics(dict: &str, voice: &str, text: &str, line_break: &str) -> Option<String> {
    let data = crate::repo_data::load(|dir| {
        std::fs::metadata(dir.join(format!("{dict}_dict"))).map(|_| dir.to_path_buf())
    })?;
    let out = Command::new(env!("CARGO_BIN_EXE_espeak_cli"))
        .args(["-q", "-x", "-v", voice, "--", text])
        .env("ESPEAK_DATA_PATH", &data)
        .output()
        .expect("espeak_cli runs");
    assert!(
        out.status.success(),
        "espeak_cli -v {voice} -- {text:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Some(
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .replace('\n', line_break),
    )
}
