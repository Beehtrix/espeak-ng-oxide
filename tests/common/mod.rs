// tests/common/mod.rs
//
// Shared helpers for integration tests.

mod scratch;

use std::process::Command;

fn espeak_bin_path() -> String {
    std::env::var("ESPEAK_NG_BIN")
        .ok()
        .or_else(|| option_env!("ESPEAK_NG_BIN").map(str::to_owned))
        .unwrap_or_else(|| "espeak-ng".to_string())
}

fn maybe_data_path() -> Option<String> {
    std::env::var("ESPEAK_NG_DATA")
        .ok()
        .or_else(|| option_env!("ESPEAK_NG_DATA").map(str::to_owned))
}

fn espeak_cmd() -> Command {
    let mut cmd = Command::new(espeak_bin_path());
    if let Some(data) = maybe_data_path() {
        cmd.env("ESPEAK_DATA_PATH", data);
    }
    cmd
}

// ---------------------------------------------------------------------------
// Data directory helpers
// ---------------------------------------------------------------------------

/// The repository's espeak-ng data directory.
#[allow(dead_code)]
pub const ESPEAK_DATA_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/espeak-ng-data");

// ---------------------------------------------------------------------------
// Binary availability check
// ---------------------------------------------------------------------------

/// Returns `true` if the `espeak-ng` binary is reachable on PATH.
#[allow(dead_code)]
pub fn espeak_available() -> bool {
    espeak_cmd()
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Oracle helpers  (return Option – None means binary not found)
// ---------------------------------------------------------------------------

/// Standard output of the oracle, or `None` if there is no binary.
///
/// # Panics
/// Panics if the binary cannot be run or exits with an error.
fn run_oracle(cmd: &mut Command) -> Option<Vec<u8>> {
    let output = match cmd.output() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        other => other.expect("run espeak-ng"),
    };
    assert!(
        output.status.success(),
        "espeak-ng failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    Some(output.stdout)
}

fn oracle_text(lang: &str, mode: &str, text: &str) -> Option<String> {
    let stdout = run_oracle(espeak_cmd().args(["-v", lang, "-q", mode, "--", text]))?;
    let stdout = String::from_utf8(stdout).expect("espeak-ng output is UTF-8");
    Some(stdout.trim().to_string())
}

/// Run `espeak-ng` and return its IPA output, or `None` if the binary is
/// not available.
///
/// This is the most conservative oracle: no FFI, just the installed binary.
#[allow(dead_code)]
pub fn try_espeak_ipa(lang: &str, text: &str) -> Option<String> {
    oracle_text(lang, "--ipa", text)
}

/// Run `espeak-ng` and return its IPA output.
///
/// # Panics
/// Panics if `espeak-ng` is not on PATH or exits with an error.
/// Use `try_espeak_ipa` when the binary may be absent.
#[allow(dead_code)]
pub fn espeak_ipa(lang: &str, text: &str) -> String {
    try_espeak_ipa(lang, text).unwrap_or_else(|| {
        panic!(
            "espeak-ng binary not found or failed \
             (lang={lang:?}, text={text:?}). \
             Install espeak-ng or skip oracle tests with \
             `cargo test --lib` / `cargo test --test encoding_integration`."
        )
    })
}

/// Run `espeak-ng` and return its Kirshenbaum (ASCII) phoneme output,
/// or `None` if the binary is not available.
#[allow(dead_code)]
pub fn try_espeak_phonemes(lang: &str, text: &str) -> Option<String> {
    oracle_text(lang, "-x", text)
}

/// Run `espeak-ng` and return its Kirshenbaum (ASCII) phoneme output.
///
/// # Panics
/// Panics if `espeak-ng` is not on PATH or exits with an error.
#[allow(dead_code)]
pub fn espeak_phonemes(lang: &str, text: &str) -> String {
    try_espeak_phonemes(lang, text).unwrap_or_else(|| panic!("espeak-ng not found"))
}

/// Synthesize `text` to a WAV file and return the raw bytes,
/// or `None` if the binary is not available.
#[allow(dead_code)]
pub fn try_espeak_wav(lang: &str, text: &str) -> Option<Vec<u8>> {
    let dir = scratch::Scratch::new();
    let tmpfile = dir.join("oracle.wav");

    run_oracle(
        espeak_cmd()
            .args(["-v", lang, "-w"])
            .arg(&tmpfile)
            .args(["--", text]),
    )?;
    Some(std::fs::read(&tmpfile).expect("read the oracle's WAV"))
}

/// Synthesize `text` to a WAV file and return the raw bytes.
///
/// # Panics
/// Panics if `espeak-ng` is not on PATH or exits with an error.
#[allow(dead_code)]
pub fn espeak_wav(lang: &str, text: &str) -> Vec<u8> {
    try_espeak_wav(lang, text).unwrap_or_else(|| panic!("espeak-ng not found"))
}

// ---------------------------------------------------------------------------
// PCM / audio helpers
// ---------------------------------------------------------------------------

/// Parse a WAV file's PCM data (16-bit, little-endian, mono).
///
/// Returns the raw samples after the 44-byte WAV header.
#[allow(dead_code)]
pub fn wav_to_pcm(wav: &[u8]) -> Vec<i16> {
    if wav.len() < 44 {
        return Vec::new();
    }
    let data = &wav[44..];
    data.as_chunks::<2>()
        .0
        .iter()
        .map(|chunk| i16::from_le_bytes([chunk[0], chunk[1]]))
        .collect()
}

/// Root-mean-square of a sample buffer.
#[allow(dead_code)]
pub fn rms(samples: &[i16]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&s| (s as f64).powi(2)).sum();
    (sum_sq / samples.len() as f64).sqrt()
}
