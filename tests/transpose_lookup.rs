// C `TransposeAlphabet` packs a Cyrillic word into 6-bit codes and merges frequent letter
// pairs before `LookupDict2` hashes it, so a Russian dictionary entry is found only when the
// packed key matches the one the compiler stored.
// Expected values come from `espeak-ng -q -x|--ipa -v ru <text>` and
// `espeak-ng -v ru -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
// C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (input, `-x`, `--ipa`, samples, PCM hash)
type Case = (&'static str, &'static str, &'static str, usize, u64);

const CASES: [Case; 4] = [
    ("что", "St'o", "ʃtˈo", 11883, 0x1335d41b2fd3cb43),
    (
        "сегодня",
        "s;iv'odn;V",
        "sʲivˈodnʲʌ",
        17272,
        0x24ad6f930280ab31,
    ),
    (
        "привет мир",
        "p@-r;iv;'et m;'ir",
        "prʲivʲˈet mʲˈir",
        21423,
        0x96c5352d3e245812,
    ),
    (
        "здравствуйте",
        "zd@-r'Astvujt;i",
        "zdrˈɑstvujtʲi",
        21686,
        0xdc0771139c8a4537,
    ),
];

#[test]
fn russian_dictionary_words_are_found_through_the_transposed_key_as_c_finds_them() {
    let cases = CASES.map(|(input, x, ipa, samples, hash)| {
        (vec!["-v", "ru"], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
