// tests/synth_parity_phlist.rs
//
// Byte-for-byte WAV parity with C espeak-ng master (f0fb11a8) for the stress
// and word-start marks `MakePhonemeList` leaves on the phoneme list.  Each
// expected value is the FNV-1a 64 hash of the PCM samples the C binary
// writes, plus its sample count.

mod repo_data;

#[path = "common/pcm_cases.rs"]
mod pcm_cases;

use pcm_cases::check;

/// An unstressed vowel ending a word keeps its stress when the clause's last
/// word is stressed, whatever its own word's stress.
#[test]
fn alternate_unstressed_vowels_follow_the_last_words_stress() {
    check(&[
        (
            &["-v", "nl"],
            "De kat slaapt op de bank.",
            37448,
            0xe0fa75a167ec0da8,
        ),
        (
            &["-v", "sv"],
            "Katten sover på soffan i vardagsrummet.",
            38172,
            0xe5670fe4992cd891,
        ),
        (
            &["-v", "hr"],
            "Kuća je vrlo velika.",
            33044,
            0xd7bce60ed74468c7,
        ),
        (&["-v", "bs"], "Kuća je velika.", 26692, 0x851e345f0757d7ce),
    ]);
}

/// A pause that a word's own phonemes start with carries that word's start.
#[test]
fn a_word_initial_pause_starts_the_word() {
    check(&[
        (
            &["-v", "nl"],
            "Waar is het station alsjeblieft?",
            44164,
            0x077645c0e4144d61,
        ),
        (
            &["-v", "da"],
            "Katten sover på sofaen i stuen.",
            43698,
            0xfbf201c68c054d5f,
        ),
    ]);
}
