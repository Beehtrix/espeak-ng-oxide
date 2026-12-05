// tests/synth_parity_next3.rs
//
// Phoneme programs that test `next3PhW` and `prev2PhW` (Danish vowel lengths,
// Hindi and Bengali conditions) against C espeak-ng master (f0fb11a8): sample
// counts and FNV-1a hashes of the sample bytes were measured from the C binary
// with `-w`.

mod repo_data;

#[path = "common/voice_cases.rs"]
mod voice_cases;

use voice_cases::check_voices;

/// (voice, text, C sample count, C FNV-1a of the sample bytes)
const CASES: &[(&str, &str, usize, u64)] = &[
    ("da", "aften", 13664, 0xd44f18e4d2b8eecc),
    ("da", "byttet", 13557, 0xc859d3cfbc2cdea5),
    ("da", "himlen", 15770, 0x4c9701a13ef39bda),
    ("da", "sigte", 14995, 0x94646acfc364c10b),
    ("da", "Jeg hedder Peter", 26312, 0xf051c36bc608b3e0),
    ("hi", "नमस्ते दुनिया", 24627, 0x69de629c6e9f9e21),
    ("bn", "আমি বাংলায় কথা বলি", 37228, 0x5de11f51a46d4fe5),
];

#[test]
fn next3_and_prev2_conditions_match_c_audio() {
    check_voices(CASES);
}
