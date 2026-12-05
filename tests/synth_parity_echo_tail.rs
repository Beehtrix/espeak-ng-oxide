// tests/synth_parity_echo_tail.rs
//
// Byte-for-byte WAV parity with C espeak-ng master (f0fb11a8) for the echo of
// a voice, which C plays out whenever its command queue runs empty, that is
// after every clause.  Each expected value is the FNV-1a 64 hash of the PCM
// samples the C binary writes, plus its sample count.

mod repo_data;

#[path = "common/pcm_cases.rs"]
mod pcm_cases;

use pcm_cases::check;

#[test]
fn the_echo_plays_out_after_every_clause() {
    check(&[
        (
            &["-v", "en+announcer"],
            "Hello, world. How are you?",
            46704,
            0xc911154b34a1b612,
        ),
        (
            &["-v", "en+announcer"],
            "One. Two. Three.",
            41129,
            0xfbfe9d00236a33b6,
        ),
        (
            &["-v", "en+announcer"],
            "Stop! Go? Yes, no.",
            53055,
            0xace0586b073abdb1,
        ),
        (
            &["-v", "en"],
            "Hello, world. How are you?",
            45623,
            0x9ec735cbfc682c77,
        ),
    ]);
}
