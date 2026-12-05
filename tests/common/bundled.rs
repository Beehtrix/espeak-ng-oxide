// The CLI's mnemonics read against the bundled data.

use std::path::Path;
use std::process::Command;

/// `-q -x -v <voice> -- <text>` with each line break written as `line_break`, or `None`
/// without the dictionary of `dict`.
pub fn mnemonics(dict: &str, voice: &str, text: &str, line_break: &str) -> Option<String> {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/espeak-ng-data");
    if !Path::new(data).join(format!("{dict}_dict")).exists() {
        return None;
    }
    let out = Command::new(env!("CARGO_BIN_EXE_espeak_cli"))
        .args(["-q", "-x", "-v", voice, "--", text])
        .env("ESPEAK_DATA_PATH", data)
        .output()
        .expect("espeak_cli runs");
    Some(
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .replace('\n', line_break),
    )
}
