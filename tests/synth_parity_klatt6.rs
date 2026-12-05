// tests/synth_parity_klatt6.rs
//
// Byte-for-byte WAV parity with C espeak-ng master (f0fb11a8) for the `klatt 6`
// voice, which synthesizes with the NV Speech Player generator.  Each expected
// value is the FNV-1a 64 hash of the PCM samples the C binary writes, plus its
// sample count.

mod repo_data;

#[path = "common/pcm_cases.rs"]
mod pcm_cases;

use pcm_cases::check;

#[test]
fn klatt6_voices_use_the_speech_player() {
    check(&[
        (
            &["-v", "en+klatt6"],
            "Hello world.",
            22518,
            0x7a87871b52e0cb20,
        ),
        (
            &["-v", "en+klatt6"],
            "Hello, world. How are you?",
            45428,
            0xed5edfbd6d2c8b0e,
        ),
        (
            &["-v", "de+klatt6"],
            "Guten Tag, wie geht es dir?",
            42387,
            0xd6475a74484bcb18,
        ),
        (
            &["-v", "es+klatt6"],
            "Buenos días",
            22948,
            0xa595b17431c8fb76,
        ),
        (
            &["-v", "ru+klatt6"],
            "Добрый вечер",
            21199,
            0x298569ee14cdf81a,
        ),
        (
            &["-v", "en+klatt6", "-s", "120", "-p", "60"],
            "The quick brown fox.",
            47211,
            0x35583ec1ab010632,
        ),
        (
            &["-v", "en+klatt6"],
            "zebra vision",
            22434,
            0x3aa924f0481413e5,
        ),
    ]);
}
