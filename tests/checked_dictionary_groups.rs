// Checked reads in `dictionary::file` must keep C's output: the rule groups `InitGroups`
// indexes (one-letter, two-letter, `\x01`-prefixed and letter groups), the `.replace`
// table `SubstituteChar` applies, and the letter bits `SelectTranslator` sets per script.
// Expected values come from `espeak-ng -q -x|--ipa -v <voice> <text>` and
// `espeak-ng -v <voice> -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM
// bytes), C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (voice, input, `-x`, `--ipa`, samples, PCM hash)
type Case = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    usize,
    u64,
);

const CASES: [Case; 9] = [
    (
        "ru",
        "привет мир",
        "p@-r;iv;'et m;'ir",
        "prʲivʲˈet mʲˈir",
        21423,
        0x96c5352d3e245812,
    ),
    (
        "ja",
        "カタカナ",
        "k,atak'ana",
        "kˌätäkˈänä",
        21309,
        0x4eaf19183321c9d5,
    ),
    (
        "el",
        "κόκκινη",
        "k'ocin,i",
        "kˈocinˌi",
        17673,
        0x96152ab65e4cce7d,
    ),
    (
        "si",
        "ලංකාව",
        "l'aNka:w",
        "lˈɐŋkaːw",
        18083,
        0x29f0f46496f6b840,
    ),
    (
        "ka",
        "გამარჯობა",
        "g'amardZ,oba",
        "ɡˈamardʒˌoba",
        21821,
        0x858d53e4313f4506,
    ),
    ("hy", "բարեւ", "bar'ev", "baɹˈev", 16436, 0xb2c92e72f6f2912f),
    (
        "mk",
        "Dzidarski",
        "dz'id&Rsk,I",
        "dzˈidærskˌɪ",
        18835,
        0x62a25ee25bc9f9e3,
    ),
    (
        "hi",
        "नमस्ते",
        "n@m'Vste:",
        "nəmˈʌsteː",
        17168,
        0xde084d47f51d5f7b,
    ),
    (
        "en",
        "the thought",
        "D@ T'O:t",
        "ðə θˈɔːt",
        18132,
        0x1fff8f8587ebce26,
    ),
];

#[test]
fn dictionary_rule_groups_and_letter_bits_speak_as_c_after_checked_reads() {
    let cases = CASES.map(|(voice, input, x, ipa, samples, hash)| {
        (vec!["-v", voice], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
