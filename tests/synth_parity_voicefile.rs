// tests/synth_parity_voicefile.rs
//
// Byte-for-byte WAV parity with C espeak-ng master (f0fb11a8) for languages
// whose voice file sets synthesis keywords (`stressAmp`, `stressLength`,
// `stressAdd`, `intonation`, `pitch`, `formant`, `speed`), which C's
// `LoadVoice` applies over `SelectTranslator`.  Each expected value is the
// FNV-1a 64 hash of the PCM samples the C binary writes, plus its count.

mod repo_data;

#[path = "common/pcm_cases.rs"]
mod pcm_cases;

use pcm_cases::check;

/// (args, text, C sample count, C PCM hash)
const CASES: &[(&[&str], &str, usize, u64)] = &[
    (
        &["-v", "fi"],
        "Kissa nukkuu sohvalla olohuoneessa.",
        55262,
        0x5a7b8e2347a1ec46,
    ),
    (
        &["-v", "fi"],
        "Missä rautatieasema on?",
        37662,
        0x11999cd65ea881ad,
    ),
    (
        &["-v", "hr"],
        "Volim piti kavu s mlijekom.",
        41740,
        0x5e308dcbb6006ae8,
    ),
    (
        &["-v", "hr"],
        "Gdje je željeznički kolodvor?",
        43175,
        0xb52b9ccf5f8e849b,
    ),
    (
        &["-v", "ta"],
        "பூனை சோபாவில் தூங்குகிறது.",
        46561,
        0x4ed64a39bcb927e6,
    ),
    (
        &["-v", "sr"],
        "Мачка спава на каучу.",
        36261,
        0xeb31179181afc55c,
    ),
    (
        &["-v", "bs"],
        "Mačka spava na kauču u sobi.",
        44145,
        0x888c36728005bd98,
    ),
    (
        &["-v", "sv"],
        "Jag dricker gärna kaffe med mjölk.",
        34062,
        0xb4fae2cb67a6b8e8,
    ),
    (
        &["-v", "uk"],
        "Кіт спить на дивані.",
        45012,
        0x66e76256863db32c,
    ),
];

#[test]
fn voice_file_keywords_match_c_byte_for_byte() {
    check(CASES);
}
