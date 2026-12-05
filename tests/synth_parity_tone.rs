// tests/synth_parity_tone.rs
//
// Tone languages against C espeak-ng master (f0fb11a8): `CalcPitches_Tone`
// gives each syllable the pitch of its tone phoneme.  Expected sample counts
// and FNV-1a hashes of the sample bytes were measured from the C binary with
// `-w`.

mod repo_data;

#[path = "common/voice_cases.rs"]
mod voice_cases;

use voice_cases::check_voices;

/// (voice, text, C sample count, C FNV-1a of the sample bytes)
const CASES: &[(&str, &str, usize, u64)] = &[
    ("vi", "Xin chào", 17923, 0x77817eec0a0cdb9b),
    ("vi", "Tôi là người Việt Nam.", 29956, 0xd38332e2b094c82e),
    ("vi", "Hà Nội", 17912, 0xb95c375164fb3fb5),
    ("cmn", "你好世界", 27860, 0x96d1a4ad4a785f7c),
    ("cmn", "我爱你。", 20348, 0x95abd40f6b3bc3ed),
    ("cmn", "你吃饭了吗?", 30280, 0x6e72f3fc59a9eecd),
    ("cmn", "我是学生", 28205, 0xea839908c5b68f27),
    ("cmn", "你叫什么名字?", 38025, 0xdd6e6a028863c2a2),
    ("cmn", "他们是朋友", 34096, 0xea7c42427694e863),
    ("yue", "你好嗎", 20834, 0x2ff835e2a86e53db),
    ("hak", "你们好", 61597, 0x722c02340de3f1a4),
];

#[test]
fn tone_language_audio_is_byte_identical_to_c() {
    check_voices(CASES);
}
