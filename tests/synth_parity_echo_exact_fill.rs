// tests/synth_parity_echo_exact_fill.rs
//
// Byte-for-byte WAV parity with C espeak-ng master (f0fb11a8) when speech ends
// exactly on an output buffer boundary: C's fill loop leaves the zero-length
// commands that close the clause for the next buffer, and the echo tail plays
// there.  Values are the FNV-1a 64 hash of the PCM samples C writes, plus the
// sample count.

mod repo_data;

#[path = "common/pcm_cases.rs"]
mod pcm_cases;

use pcm_cases::check;

#[test]
fn the_echo_tail_follows_speech_that_ends_on_a_buffer_boundary() {
    check(&[
        (
            &["-v", "en+announcer"],
            "And another one.",
            23985,
            0xbf7a61c2cc94a1f3,
        ),
        (
            &["-v", "en+announcer"],
            "Hello world, this is a test. And another one.",
            66353,
            0xc3c16cf183904680,
        ),
        (
            &["-v", "en+announcer"],
            "Hello. And another one.",
            39873,
            0x2a51f07b249fe011,
        ),
    ]);
}
