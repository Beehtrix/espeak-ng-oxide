// `CheckDottedAbbrev` carries on with a one-letter word that follows the last dot of a run of
// initials: `a.b.c. x` is the four letters `abcx` read as one spelled word, so the last
// letter gets no stress of its own.  The port dropped the dot and spelled `abc` and `x`
// apart.
// Expected values come from `espeak-ng -v en -q -x|--ipa <text>` and
// `espeak-ng -v en -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
// C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (input, `-x`, `--ipa`, samples, PCM hash)
type Case = (&'static str, &'static str, &'static str, usize, u64);

const CASES: [Case; 5] = [
    (
        "a.b.c. x",
        ",eIb,i:s,i:;'Eks",
        "ˌeɪbˌiːsˌiːˈɛks",
        22752,
        0x985a_3282_d840_4f10,
    ),
    (
        "a.b.c. y",
        ",eIb,i:s,i:w'aI",
        "ˌeɪbˌiːsˌiːwˈaɪ",
        23391,
        0xfc0a_ac27_f829_ba1e,
    ),
    (
        "u.s.a. x",
        "j,u:,Es,eI'Eks",
        "jˌuːˌɛsˌeɪˈɛks",
        22051,
        0x2b0f_e0d7_8b0f_14c3,
    ),
    (
        "i.e. x",
        ",aI,i:;'Eks",
        "ˌaɪˌiːˈɛks",
        17976,
        0xfab6_dfa6_dabf_9764,
    ),
    (
        "a.b.c. x y",
        ",eIb,i:s,i:;'Eks w'aI",
        "ˌeɪbˌiːsˌiːˈɛks wˈaɪ",
        28780,
        0x34cd_f608_ec22_992d,
    ),
];

#[test]
fn a_letter_after_the_last_dot_joins_the_initials() {
    if !std::path::Path::new("espeak-ng-data/en_dict").exists() {
        eprintln!("[SKIP] no data");
        return;
    }
    let cases = CASES.map(|(input, x, ipa, samples, hash)| {
        (vec!["-v", "en"], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&["-D"], &[]), cases);
}
