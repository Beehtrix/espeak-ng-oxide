// tests/synth_parity_wordgap.rs
//
// Byte-for-byte WAV parity with C espeak-ng master (f0fb11a8) for `-g`, the
// pause `MakePhonemeList` inserts between words (`option_wordgap * 14`).
// Each expected value is the FNV-1a 64 hash of the PCM samples the C binary
// writes, plus its sample count.

mod repo_data;

#[path = "common/pcm_cases.rs"]
mod pcm_cases;

use pcm_cases::check;

/// (args, text, C sample count, C PCM hash)
const CASES: &[(&[&str], &str, usize, u64)] = &[
    (
        &["-v", "en", "-g", "10"],
        "The quick brown fox jumps.",
        54106,
        0x5d9bf18beadf4a54,
    ),
    (
        &["-v", "en", "-g", "1"],
        "Hello there my friend.",
        31801,
        0xd0046323c0d0a9df,
    ),
    (
        &["-v", "de", "-g", "5"],
        "Guten Morgen, wie geht es?",
        43952,
        0xca1447efa4f3db3f,
    ),
    (
        &["-v", "fr", "-g", "20"],
        "Je suis très content.",
        46402,
        0x8c3ab9debb64f4b2,
    ),
    (
        &["-v", "es", "-g", "8"],
        "El perro come carne.",
        39040,
        0xf522b4de4a68072e,
    ),
];

#[test]
fn word_gap_matches_c_byte_for_byte() {
    check(CASES);
}
