// tests/synth_parity_insert_before.rs
//
// Byte-for-byte WAV parity with C espeak-ng master (f0fb11a8) for a phoneme a
// program inserts before another one.  Each expected value is the FNV-1a 64
// hash of the PCM samples the C binary writes, plus its sample count.

mod repo_data;

#[path = "common/pcm_cases.rs"]
mod pcm_cases;

use pcm_cases::check;

/// The inserted vowel replaces its neighbour in C's list, unstressed when
/// that was a consonant; the neighbour follows with no stress or flags.
#[test]
fn an_inserted_vowel_is_unstressed_before_a_consonant() {
    check(&[
        (&["-v", "ru"], "гражданство", 21188, 0xee2e7c6301f260b0),
        (&["-v", "ru"], "гражданине", 19305, 0xb84a439770622a14),
        (&["-v", "ru"], "гражданстве", 22327, 0xf8c384f0c58ca3e2),
        (&["-v", "ru"], "Добрый вечер", 21211, 0xf7787e2b36712070),
    ]);
}
