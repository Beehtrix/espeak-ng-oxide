// src/oracle/mod.rs
//
// Thin FFI wrapper around libespeak-ng (the C library).
//
// This module is **only compiled when the `c-oracle` feature is active**.
// Its purpose is:
//   1. Provide the C implementation's output for comparison tests.
//   2. Serve as the baseline for benchmarks (`benches/vs_c.rs`).
//
// Thread-safety note:
//   libespeak-ng uses extensive global state and is NOT thread-safe.
//   All calls go through a single `Mutex<OracleInner>`.  Tests and
//   benchmarks that use the oracle must therefore run sequentially
//   (use `cargo test -- --test-threads=1` or the mutex will simply
//   serialise them for you).

#![cfg(feature = "c-oracle")]

use std::ffi::{CStr, CString, NulError};
use std::fmt;
use std::os::raw::{c_char, c_int, c_void};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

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

fn espeak_cmd() -> std::process::Command {
    let mut cmd = std::process::Command::new(espeak_bin_path());
    if let Some(data) = maybe_data_path() {
        cmd.env("ESPEAK_DATA_PATH", data);
    }
    cmd
}

fn wav_to_pcm(wav: &[u8]) -> Option<Vec<i16>> {
    let riff = wav.get(..4)? == b"RIFF" && wav.get(8..12)? == b"WAVE";
    let body = wav.get(44..).filter(|_| riff)?;
    Some(
        body.as_chunks::<2>()
            .0
            .iter()
            .map(|&chunk| i16::from_le_bytes(chunk))
            .collect(),
    )
}

// ---------------------------------------------------------------------------
// Raw C declarations
// From: /usr/include/espeak-ng/speak_lib.h
//       /usr/include/espeak-ng/espeak_ng.h
// ---------------------------------------------------------------------------

/// `espeakCHARS_UTF8`
const ESPEAK_CHARS_UTF8: c_int = 1;
/// `espeakPHONEMES_IPA` – return IPA strings in the phoneme callback.
const ESPEAK_PHONEMES_IPA: c_int = 0x02;

extern "C" {
    // espeak (legacy API) -----------------------------------------------

    /// const char *espeak_TextToPhonemes(const void **textptr,
    ///                                   int textmode, int phonememode)
    fn espeak_TextToPhonemes(
        textptr: *mut *const c_void,
        textmode: c_int,
        phonememode: c_int,
    ) -> *const c_char;

    // espeak-ng (new API) ------------------------------------------------

    /// void espeak_ng_InitializePath(const char *path)
    fn espeak_ng_InitializePath(path: *const c_char);

    /// espeak_ng_STATUS espeak_ng_Initialize(espeak_ng_ERROR_CONTEXT *ctx)
    fn espeak_ng_Initialize(ctx: *mut *mut c_void) -> u32;

    /// espeak_ng_STATUS espeak_ng_InitializeOutput(
    ///   espeak_ng_OUTPUT_MODE output_mode, int buffer_length, const char *device)
    fn espeak_ng_InitializeOutput(
        output_mode: u32,
        buffer_length: c_int,
        device: *const c_char,
    ) -> u32;

    /// espeak_ng_STATUS espeak_ng_SetVoiceByName(const char *name)
    fn espeak_ng_SetVoiceByName(name: *const c_char) -> u32;

    /// int espeak_ng_GetSampleRate()
    fn espeak_ng_GetSampleRate() -> c_int;
}

/// Why a call into the C library failed.
#[derive(Debug)]
pub enum OracleError {
    /// A path, voice name or text held an interior nul byte.
    Nul(NulError),
    /// A C call returned a non-zero status.
    Status {
        /// The C function that failed.
        call: &'static str,
        /// The status it returned.
        status: u32,
    },
    /// The `espeak-ng` binary did not start.
    Spawn(std::io::Error),
    /// The `espeak-ng` binary exited with a failure status.
    Exit(std::process::ExitStatus),
    /// The binary's output did not start with a RIFF/WAVE header.
    Wav,
}

impl fmt::Display for OracleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nul(e) => write!(f, "interior nul byte: {e}"),
            Self::Status { call, status } => write!(f, "{call} failed with status {status}"),
            Self::Spawn(e) => write!(f, "failed to run espeak-ng: {e}"),
            Self::Exit(s) => write!(f, "espeak-ng exited with {s}"),
            Self::Wav => write!(f, "espeak-ng output has no RIFF/WAVE header"),
        }
    }
}

impl std::error::Error for OracleError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Nul(e) => Some(e),
            Self::Spawn(e) => Some(e),
            _ => None,
        }
    }
}

impl From<NulError> for OracleError {
    fn from(e: NulError) -> Self {
        Self::Nul(e)
    }
}

fn check(call: &'static str, status: u32) -> Result<(), OracleError> {
    match status {
        0 => Ok(()),
        status => Err(OracleError::Status { call, status }),
    }
}

// ---------------------------------------------------------------------------
// Initialization guard
// ---------------------------------------------------------------------------

/// Internal state – lives inside the global Mutex.
struct OracleInner {
    initialized: bool,
    current_voice: Option<String>,
    sample_rate: u32,
}

/// The global, lazily-initialized oracle.
static ORACLE: OnceLock<Mutex<OracleInner>> = OnceLock::new();

fn lock_oracle() -> MutexGuard<'static, OracleInner> {
    ORACLE
        .get_or_init(|| {
            Mutex::new(OracleInner {
                initialized: false,
                current_voice: None,
                sample_rate: 0,
            })
        })
        .lock()
        .unwrap_or_else(recover_poisoned)
}

fn recover_poisoned(
    poisoned: PoisonError<MutexGuard<'static, OracleInner>>,
) -> MutexGuard<'static, OracleInner> {
    let mut guard = poisoned.into_inner();
    guard.current_voice = None;
    guard
}

/// Initialize the C library (idempotent; safe to call many times).
///
/// Uses synchronous output mode so no sound card is needed.
fn ensure_initialized(inner: &mut OracleInner) -> Result<(), OracleError> {
    if inner.initialized {
        return Ok(());
    }
    // Use the bundled/configured data path when available; null defers to the
    // C library's compiled-in default.  Passing null when the linked library
    // was built from a different version than the system data leads to
    // "Invalid instruction" warnings and potential SIGSEGV.
    let path_cstr = maybe_data_path().map(CString::new).transpose()?;
    // SAFETY: the path is null or a live C string, and the caller holds the
    // `ORACLE` lock, so no other thread is inside the C library.
    let (init, output, rate) = unsafe {
        let path_ptr = path_cstr.as_ref().map_or(std::ptr::null(), |s| s.as_ptr());
        espeak_ng_InitializePath(path_ptr);
        let init = espeak_ng_Initialize(std::ptr::null_mut());
        // ENOUTPUT_MODE_SYNCHRONOUS = 0x0001
        let output = espeak_ng_InitializeOutput(0x0001, 0, std::ptr::null());
        (init, output, espeak_ng_GetSampleRate())
    };
    check("espeak_ng_Initialize", init)?;
    check("espeak_ng_InitializeOutput", output)?;
    inner.sample_rate = u32::try_from(rate).unwrap_or(0);
    inner.initialized = true;
    Ok(())
}

fn ensure_voice(inner: &mut OracleInner, lang: &str) -> Result<(), OracleError> {
    ensure_initialized(inner)?;
    if inner.current_voice.as_deref() == Some(lang) {
        return Ok(());
    }
    inner.current_voice = None;
    let cname = CString::new(lang)?;
    // SAFETY: `cname` is a live C string and `inner` comes from the `ORACLE` lock.
    let status = unsafe { espeak_ng_SetVoiceByName(cname.as_ptr()) };
    check("espeak_ng_SetVoiceByName", status)?;
    inner.current_voice = Some(lang.to_string());
    Ok(())
}

// ---------------------------------------------------------------------------
// Public interface
// ---------------------------------------------------------------------------

/// The sample rate used by the C library (22050 Hz for espeak-ng).
///
/// # Errors
/// Returns an error if the C library fails to initialize or the data path holds a nul.
pub fn sample_rate() -> Result<u32, OracleError> {
    let mut guard = lock_oracle();
    ensure_initialized(&mut guard)?;
    Ok(guard.sample_rate)
}

/// Translate `text` to IPA using the C library.
///
/// Equivalent to: `espeak-ng -v <lang> -q --ipa <text>`
///
/// Returns the full IPA string with stress marks and syllable separators,
/// exactly as the C library produces it.  Trailing whitespace/newlines
/// are stripped.
///
/// # Errors
/// Returns an error if the C library fails to initialize, the voice is not
/// found, or `lang` or `text` holds a nul.
pub fn text_to_ipa(lang: &str, text: &str) -> Result<String, OracleError> {
    let mut guard = lock_oracle();
    ensure_voice(&mut guard, lang)?;
    let mut ipa_parts: Vec<String> = Vec::new();
    let c_text = CString::new(text)?;
    let mut ptr: *const c_void = c_text.as_ptr() as *const c_void;

    // espeak_TextToPhonemes walks a pointer through the input text,
    // clause by clause, and sets the pointer to NULL at the end of the text.
    // SAFETY: `ptr` walks the live `c_text` under the `ORACLE` lock, and each
    // result is copied before the next call overwrites it.
    unsafe {
        loop {
            let result = espeak_TextToPhonemes(&mut ptr, ESPEAK_CHARS_UTF8, ESPEAK_PHONEMES_IPA);
            if result.is_null() {
                break;
            }
            let part = CStr::from_ptr(result).to_string_lossy().into_owned();
            if !part.trim().is_empty() {
                ipa_parts.push(part);
            }
            if ptr.is_null() {
                break;
            }
        }
    }

    Ok(ipa_parts.join(" ").trim().to_string())
}

/// Translate `text` using the CLI binary (`espeak-ng`).
///
/// This is a fallback for environments where the shared library is not
/// available, and also useful for verifying that the FFI gives the same
/// output as the binary.
///
/// Returns `Err` if `espeak-ng` is not on PATH.
pub fn text_to_ipa_cli(lang: &str, text: &str) -> Result<String, String> {
    let output = espeak_cmd()
        .args(["-v", lang, "-q", "--ipa", "--", text])
        .output()
        .map_err(|e| format!("failed to run espeak-ng: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "espeak-ng exited with {:?}\nstderr: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Synthesize `text` to raw 16-bit PCM samples with the `espeak-ng` binary.
///
/// Returns `(samples, sample_rate)`.
///
/// # Errors
/// Returns an error if the C library fails to initialize, the binary does not
/// start or exits with a failure, or its output has no RIFF/WAVE header.
pub fn text_to_pcm(lang: &str, text: &str) -> Result<(Vec<i16>, u32), OracleError> {
    let sr = sample_rate()?;
    let output = espeak_cmd()
        .args(["--stdout", "-v", lang, "--", text])
        .output()
        .map_err(OracleError::Spawn)?;
    if !output.status.success() {
        return Err(OracleError::Exit(output.status));
    }
    let pcm = wav_to_pcm(&output.stdout).ok_or(OracleError::Wav)?;
    Ok((pcm, sr))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // These tests require the `c-oracle` feature and libespeak-ng installed.
    // Run with:  cargo test --features c-oracle -- --test-threads=1

    #[test]
    fn oracle_sample_rate_is_22050() {
        assert_eq!(sample_rate().unwrap(), 22050);
    }

    #[test]
    fn oracle_cli_english_hello() {
        let ipa = text_to_ipa_cli("en", "hello").unwrap();
        // eSpeak NG produces "həlˈəʊ" for "hello" in English.
        // We check it's non-empty and contains 'h' as a sanity check.
        assert!(!ipa.is_empty(), "IPA should not be empty");
        assert!(
            ipa.contains('h'),
            "English 'hello' IPA should start with /h/, got: {ipa:?}"
        );
    }

    #[test]
    fn oracle_cli_french_bonjour() {
        let ipa = text_to_ipa_cli("fr", "bonjour").unwrap();
        assert!(!ipa.is_empty());
        // French /bɔ̃ʒuʁ/ should contain 'b'
        assert!(ipa.contains('b'), "got: {ipa:?}");
    }

    #[test]
    fn oracle_cli_matches_multiple_words() {
        let ipa = text_to_ipa_cli("en", "hello world").unwrap();
        assert!(!ipa.is_empty());
        // Both words should produce something
        assert!(ipa.len() > 4, "got: {ipa:?}");
    }

    #[test]
    fn oracle_lib_repeats_its_answer_across_calls_and_voices() {
        let english = text_to_ipa("en", "hello").unwrap();
        let french = text_to_ipa("fr", "bonjour").unwrap();
        for _ in 0..200 {
            assert_eq!(text_to_ipa("en", "hello").unwrap(), english);
            assert_eq!(text_to_ipa("fr", "bonjour").unwrap(), french);
        }
    }

    #[test]
    fn oracle_failed_voice_switch_is_not_cached() {
        text_to_ipa("en", "hello").unwrap();
        assert!(text_to_ipa("", "hello").is_err());
        assert!(text_to_ipa("", "hello").is_err());
    }

    #[test]
    fn oracle_cli_and_lib_agree_on_english() {
        // Compare CLI output with the library output for a simple word.
        // They should produce identical strings.
        let cli_ipa = text_to_ipa_cli("en", "hello").unwrap();
        let lib_ipa = text_to_ipa("en", "hello").unwrap();

        assert_eq!(
            cli_ipa, lib_ipa,
            "CLI and library disagree on /hello/:\n  CLI: {cli_ipa:?}\n  LIB: {lib_ipa:?}"
        );
    }
}
