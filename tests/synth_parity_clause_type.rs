// tests/synth_parity_clause_type.rs
//
// Pause and intonation of every clause terminator C classifies through
// `clause_type_from_codepoint` (full-width, Devanagari, Ethiopic, Armenian
// marks and others) against C espeak-ng master (f0fb11a8): sample counts and
// FNV-1a hashes of the sample bytes were measured from the C binary with `-w`.

mod repo_data;

#[path = "common/voice_cases.rs"]
mod voice_cases;

use voice_cases::check_voices;

/// (voice, text, C sample count, C FNV-1a of the sample bytes)
const CASES: &[(&str, &str, usize, u64)] = &[
    ("en", "hello， world", 28231, 0x25a7528930304fbc),
    ("en", "hello！", 16785, 0x81d8743c124f4dee),
    ("en", "hello？", 15895, 0xcce255fa98ce6640),
    ("en", "hello； world", 29907, 0x757ec7514c05e13c),
    ("en", "hello： world", 29860, 0x8007677493708107),
    ("en", "hello‼", 16785, 0x81d8743c124f4dee),
    ("en", "hello ‼ world", 32502, 0xc01e2e460c055a6a),
    ("hi", "नमस्ते ॥", 22151, 0x461c30987bf50143),
    ("hi", "नमस्ते ॥ दुनिया", 36912, 0xa501272a5c4cb6c6),
    ("am", "ሰላም ፣ ዓለም", 29916, 0x947bbea84490fbfb),
    ("am", "ሰላም ፧", 16816, 0x23f993e8a88e71f6),
    ("hy", "բարև ՝ աշխարհ", 32416, 0x915ffa3c57d850e6),
    ("cmn", "你好，世界", 32822, 0xba57b0c5c18466d0),
    ("cmn", "你好！", 18571, 0x1d2d593162ee07ba),
    ("cmn", "你好：世界", 34498, 0x1f07ab14c2b40510),
];

#[test]
fn clause_type_pauses_match_c() {
    check_voices(CASES);
}
