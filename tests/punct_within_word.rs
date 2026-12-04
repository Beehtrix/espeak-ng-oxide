// `punct_within_word` lists the characters `TranslateClause` leaves inside a word: Catalan
// keeps the middle dot (`col·legi` is one word, not `col` and `legi`), Lojban the comma
// (`lo,e` and `coi,alis` are one word each).
// Expected values come from `espeak-ng -v <lang> -q -x|--ipa <text>` and
// `espeak-ng -v <lang> -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
// C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (language, input, `-x`, `--ipa`, samples, PCM hash)
type Case = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    usize,
    u64,
);

const CASES: [Case; 3] = [
    (
        "ca",
        "col·legi",
        "kull'EZi",
        "kullˈɛʒi",
        17952,
        0x6b78_45e1_9e82_99ae,
    ),
    ("jbo", "lo,e", "l'oe", "lˈoe", 19101, 0x28b1_7b69_5318_e2ab),
    (
        "jbo",
        "coi,alis",
        "SoI'alis_!",
        "ʃoɪˈalis",
        26174,
        0x0555_db4f_c047_9756,
    ),
];

#[test]
fn punctuation_within_a_word_stays_in_the_word() {
    if !std::path::Path::new("espeak-ng-data/ca_dict").exists() {
        eprintln!("[SKIP] no data");
        return;
    }
    let cases = CASES.map(|(lang, input, x, ipa, samples, hash)| {
        (vec!["-v", lang], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&["-D"], &[]), cases);
}
