// tests/synth_parity_syllabic.rs
//
// Byte-for-byte WAV parity with C espeak-ng master (f0fb11a8) for the
// syllabic marker `-` after a consonant.  Each expected value is the FNV-1a 64
// hash of the PCM samples the C binary writes, plus its sample count.

mod repo_data;

#[path = "common/pcm_cases.rs"]
mod pcm_cases;

use pcm_cases::check;

/// A syllabic marker makes the preceding consonant a syllable with the
/// stress still pending, and adds no phoneme of its own.
#[test]
fn syllabic_consonants_are_syllables() {
    check(&[
        (&["-v", "ar"], "1234", 61791, 0x20e891fccabb83c4),
        (&["-v", "ar"], "ثلاثة وأربعون", 35914, 0xb92f990bbb5ed001),
        (&["-v", "cs"], "Vlk prst krk", 30487, 0xb16df16159b93ef5),
        (&["-v", "sk"], "Vlk prst krk", 25592, 0xbbc4c50a675b2357),
        (&["-v", "hr"], "Trg prvi", 21241, 0x75ad3ed99383e474),
        (&["-v", "sr"], "Vrt prst", 18254, 0x5891a767473538d1),
        (&["-v", "en"], "bottle button", 22797, 0x79e6392c0118e617),
    ]);
}
