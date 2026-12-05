// tests/synth_parity_deleted_next.rs
//
// Byte-for-byte WAV parity with C espeak-ng master (f0fb11a8) for the
// alternate-syllable stress reduction when a phoneme that a program deletes
// (German word-final `r` after `@`) still follows the vowel in C's list.  Values
// are the FNV-1a 64 hash of the PCM samples C writes, plus the sample count.

mod repo_data;

#[path = "common/pcm_cases.rs"]
mod pcm_cases;

use pcm_cases::check;

#[test]
fn a_deleted_phoneme_after_a_vowel_is_not_a_word_start() {
    check(&[
        (
            &["-v", "de"],
            "Das ist ein langsamer Satz.",
            34038,
            0x0be5140c91604136,
        ),
        (&["-v", "de"], "langsamer Satz", 23323, 0xfea1cdf924833731),
        (
            &["-v", "de"],
            "Das Wasser ist kalt.",
            28511,
            0x163ccc4d4873dada,
        ),
        (
            &["-v", "de"],
            "Der Lehrer liest ein Buch.",
            33249,
            0xe61feeab4a6025bb,
        ),
    ]);
}
