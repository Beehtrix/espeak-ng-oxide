// `TranslateClause` starts a new word at a capital that follows a lower-case letter, except
// in Irish (`UpperCaseInWord`), where a capital after the eclipsis and lenition prefixes
// `bp bhf dt gc hA mb nd ng ts tA nA` stays in the word.  Every other capital splits, so
// `aBc` reads as `a` and `bc`.
// Expected values come from `espeak-ng -v ga -q -x|--ipa <text>` and
// `espeak-ng -v ga -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
// C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (input, `-x`, `--ipa`, samples, PCM hash)
type Case = (&'static str, &'static str, &'static str, usize, u64);

const CASES: [Case; 4] = [
    (
        "aBc",
        "@ b,i:s'i:",
        "ə bˌiːsˈiː",
        19184,
        0xcefe_8e7d_8454_e6f1,
    ),
    (
        "CamelCase",
        "k'0m@l; k'0S@",
        "kˈAməlʲ kˈAʃə",
        23853,
        0xaaa9_8b7c_5bfb_629d,
    ),
    ("bPlean", "bl;'an", "blʲˈan", 15054, 0x2197_e8fb_9e92_4c83),
    (
        "an tAthair",
        "@n t['ah@r",
        "ən t̪ˈahər",
        17293,
        0xdffc_a153_13b4_6c08,
    ),
];

#[test]
fn irish_capitals_split_words_like_c() {
    if !std::path::Path::new("espeak-ng-data/ga_dict").exists() {
        eprintln!("[SKIP] no data");
        return;
    }
    let cases = CASES.map(|(input, x, ipa, samples, hash)| {
        (vec!["-v", "ga"], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&["-D"], &[]), cases);
}
