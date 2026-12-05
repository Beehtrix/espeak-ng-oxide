// tests/synth_parity_penultimate.rs
//
// A voice file `intonation` value with the penultimate-emphasis bit (the
// robosoft2 variant's `intonation -25`) puts the tonic on the penultimate
// stressed syllable.  Expected values come from C espeak-ng master (f0fb11a8)
// with `-w`: sample counts and FNV-1a hashes of the sample bytes.

mod repo_data;

#[path = "common/voice_cases.rs"]
mod voice_cases;

use voice_cases::check_voices;

/// (voice, text, C sample count, C FNV-1a of the sample bytes)
const CASES: &[(&str, &str, usize, u64)] = &[
    (
        "en+robosoft2",
        "Robots can talk.",
        25542,
        0x41445f50ab1c1ce3,
    ),
    (
        "en+robosoft2",
        "Robots can talk. Really?",
        37988,
        0x52047c03fa12436d,
    ),
    (
        "de+robosoft2",
        "Guten Morgen, wie geht es dir?",
        36528,
        0x087ed9fe4e2f5c57,
    ),
];

#[test]
fn penultimate_emphasis_matches_c_audio() {
    check_voices(CASES);
}
