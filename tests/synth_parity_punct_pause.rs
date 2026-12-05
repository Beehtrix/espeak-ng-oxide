// tests/synth_parity_punct_pause.rs
//
// Pause and intonation of the clause terminators beyond `, ; : ? !` (ellipsis,
// dashes, inverted marks, Arabic and ideographic marks) against C espeak-ng
// master (f0fb11a8): sample counts and FNV-1a hashes of the sample bytes were
// measured from the C binary with `-w`.

mod repo_data;

#[path = "common/voice_cases.rs"]
mod voice_cases;

use voice_cases::check_voices;

/// (text, C sample count, C FNV-1a of the sample bytes)
const CASES: &[(&str, usize, u64)] = &[
    ("hello … world", 29907, 0x757ec7514c05e13c),
    ("hello — world", 29907, 0x757ec7514c05e13c),
    ("hello ¿ world", 29907, 0x757ec7514c05e13c),
    ("hello ؟ world", 31612, 0x91a6552ecea2335f),
    ("hello ، world", 28231, 0x25a7528930304fbc),
    ("hello 、 world", 28231, 0x25a7528930304fbc),
    ("hello ... ", 14190, 0xdf0d9f9a4dbdc4fc),
    ("The end...", 14408, 0xb7ffe07e8fcd81fd),
];

#[test]
fn clause_terminator_pauses_match_c() {
    let cases: Vec<_> = CASES
        .iter()
        .map(|&(text, samples, hash)| ("en", text, samples, hash))
        .collect();
    check_voices(&cases);
}
