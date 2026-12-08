// Very long `<break>` times overflow C's integer arithmetic; the expected values are the
// sample count and FNV-1a 64 hash of the WAV C espeak-ng (f0fb11a8) writes on x86.

mod repo_data;

#[path = "common/pcm_cases.rs"]
mod pcm_cases;

use pcm_cases::check;

/// `DoPause` converts the length to samples in `unsigned int`.
#[test]
fn a_pause_past_the_signed_range_wraps_as_c_does() {
    check(&[(
        &["-m", "-v", "es"],
        "\u{1}20S a<break time=\"99999999999s\"/>b",
        64_033_362,
        0x87e4_d0e0_4716_659a,
    )]);
}

/// `time * 256` wraps to a small negative value, which C adds to the clause type.
#[test]
fn a_break_time_that_wraps_negative_still_speaks() {
    check(&[(
        &["-m", "-v", "es"],
        "a<break time=\"16777116ms\"/>b",
        694_285,
        0xb241_90f5_308a_6667,
    )]);
}
