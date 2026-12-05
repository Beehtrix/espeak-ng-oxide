// tests/synth_parity_variants.rs
//
// Byte-for-byte WAV parity with C espeak-ng master (f0fb11a8) for `+variant`
// voices.  C splits the variant off a voice name before lowercasing it, so
// mixed-case variant files (`!v/AnxiousAndy`) load.  Each expected value is
// the FNV-1a 64 hash of the PCM samples the C binary writes, plus its count.

mod repo_data;

#[path = "common/pcm_cases.rs"]
mod pcm_cases;

use pcm_cases::check;

#[test]
fn mixed_case_variants_match_c_byte_for_byte() {
    check(&[
        (
            &["-v", "de+AnxiousAndy"],
            "Das Wetter ist heute schön.",
            42387,
            0xb659e400b265d106,
        ),
        (
            &["-v", "en+AnxiousAndy"],
            "The weather is lovely today.",
            42317,
            0x848f8a056b079ceb,
        ),
        (
            &["-v", "de+Storm"],
            "Das Wetter ist heute schön.",
            36999,
            0x9355658f78129a9a,
        ),
        (
            &["-v", "fr+Andy"],
            "Il fait beau aujourd'hui.",
            29685,
            0x2c57084bf3d2a0e5,
        ),
        (
            &["-v", "es+Henrique"],
            "Hace buen tiempo hoy.",
            31641,
            0x2d20c912fd4ff14b,
        ),
    ]);
}

/// Variants with `breath` add resonator-filtered `espeak_rand` noise; `-D`
/// seeds the generator as C's deterministic mode does.
#[test]
fn breath_variants_match_c_byte_for_byte() {
    check(&[
        (
            &["-D", "-v", "en+f2"],
            "The weather is lovely today.",
            36893,
            0x8ecccde34315f91f,
        ),
        (
            &["-D", "-v", "en+f3"],
            "The weather is lovely today.",
            35815,
            0x660581d065a0430f,
        ),
        (
            &["-D", "-v", "en+f5"],
            "The weather is lovely today.",
            36864,
            0xa381a2ba92b7ef51,
        ),
        (
            &["-D", "-v", "en+whisper"],
            "The weather is lovely today.",
            36152,
            0x522b83e6639c2f71,
        ),
    ]);
}
