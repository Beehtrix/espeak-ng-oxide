// tests/synth_parity_ssml_break.rs
//
// Byte-for-byte WAV parity with C espeak-ng master (f0fb11a8) for SSML
// `<break>`.  Each expected value is the FNV-1a 64 hash of the PCM samples
// the C binary writes, plus its sample count.

mod repo_data;

#[path = "common/pcm_cases.rs"]
mod pcm_cases;

use pcm_cases::check;

/// Below `medium`, a break is only a `B` command: `DoEmbedded`'s 10 ms pause.
#[test]
fn weak_breaks_are_a_command_pause() {
    check(&[
        (
            &["-m", "-v", "en"],
            "Hello <break strength=\"weak\"/> world",
            22829,
            0xedf5fedb8591157b,
        ),
        (
            &["-m", "-v", "de"],
            "Guten <break strength=\"none\"/> Tag",
            22224,
            0x064fd1db7464f621,
        ),
    ]);
}
