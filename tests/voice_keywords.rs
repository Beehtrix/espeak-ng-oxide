// Voice-file keywords that change the audio.  Ratios are from upstream
// espeak-ng master (f0fb11a8): `espeak-ng -v <voice> -w out.wav "hello world"`
// gives 45394 bytes for `en`, 47250 with `stressAdd 0 0 -10 -10 0 0 10 40`
// and 59040 with `speed 80`.

#[path = "common/scratch.rs"]
mod scratch;

use std::path::Path;
use std::process::Command;

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/espeak-ng-data");
const VOICE: &str = "test.voice";

fn wav(dir: &Path, args: &[&str]) -> Vec<u8> {
    let out = dir.join("out.wav");
    let st = Command::new(env!("CARGO_BIN_EXE_espeak_cli"))
        .env("ESPEAK_DATA_PATH", DATA)
        .current_dir(dir)
        .args(args)
        .arg("-w")
        .arg(&out)
        .arg("hello world")
        .status()
        .expect("run cli");
    assert!(st.success());
    std::fs::read(&out).expect("wav written")
}

/// The audio of the voice file `body`. The CLI keeps 39 characters of the `-v` value (C's
/// `voicename[40]`) and a temporary path can be longer, so `wav` runs from `dir` and the
/// file is named relative to it.
fn voice_wav(dir: &Path, body: &str) -> Vec<u8> {
    std::fs::write(dir.join(VOICE), format!("language en\n{body}\n")).expect("write voice");
    wav(dir, &["--load", "-v", VOICE])
}

fn ratio_to_default(body: &str) -> f64 {
    let dir = scratch::Scratch::new();
    let base = wav(&dir, &["-v", "en"]).len() as f64;
    voice_wav(&dir, body).len() as f64 / base
}

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 0.02, "ratio {got} vs C {want}");
}

#[test]
fn stress_add_in_a_voice_file_lengthens_stressed_syllables() {
    near(
        ratio_to_default("stressAdd 0 0 -10 -10 0 0 10 40"),
        47250.0 / 45394.0,
    );
}

#[test]
fn speed_keyword_scales_the_rate() {
    let dir = scratch::Scratch::new();
    let spoken = voice_wav(&dir, "speed 80").len();
    // C: `speed 80` and `-s 140` both give 59040 bytes (175 * 80 / 100 = 140).
    assert_eq!(spoken, wav(&dir, &["-v", "en", "-s", "140"]).len());
}

#[test]
fn stress_add_in_a_variant_changes_length_like_a_voice_file() {
    let dir = scratch::Scratch::new();
    let base = wav(&dir, &["-v", "en"]).len() as f64;
    let f2 = wav(&dir, &["-v", "en+f2"]).len() as f64;
    near(f2 / base, 46.1 / 44.3);
}

#[test]
fn klatt_variant_changes_the_waveform() {
    let dir = scratch::Scratch::new();
    let plain = wav(&dir, &["-v", "en"]);
    let klatt = wav(&dir, &["-v", "en+klatt"]);
    assert_ne!(plain, klatt);
    near(klatt.len() as f64 / plain.len() as f64, 1.0);
}
