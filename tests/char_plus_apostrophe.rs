// `TranslateClause` keeps a single letter of `char_plus_apostrophe` and its apostrophe as a
// word of their own: Greek `σ' αυτό` joins into the word `σ'αυτό` (the blank after the
// apostrophe is skipped), Ido `l' homo` likewise, while Esperanto's voice file sets
// `apostrophe 2`, which keeps the apostrophe at the end of the word and the blank in place.
// Expected values come from `espeak-ng -v <lang> [-m] -q -x|--ipa <text>` and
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

const CASES: [Case; 5] = [
    (
        "el",
        "σ' αυτό",
        "saft'o",
        "saftˈo",
        15887,
        0xa1e4_7369_32ee_7415,
    ),
    (
        "el",
        "πάω σ' εσένα.",
        "p'ao ses'ena",
        "pˈao sesˈena",
        22146,
        0xb0fc_a592_6b59_103f,
    ),
    (
        "io",
        "l' homo",
        "lh'omo",
        "lhˈomo",
        14492,
        0x92d9_b4cd_8a39_68ea,
    ),
    (
        "eo",
        "l' homo",
        "l'a h'omo",
        "lˈa hˈomo",
        16525,
        0xf9d5_f678_0dfa_f02f,
    ),
    (
        "eo",
        "mi vidas l' hundon.",
        "mi v'idas l'a h'undon",
        "mi vˈidas lˈa hˈundon",
        29680,
        0x0f6a_01c0_3c6a_bd6c,
    ),
];

#[test]
fn single_letter_and_apostrophe_cut_like_c() {
    if !std::path::Path::new("espeak-ng-data/el_dict").exists() {
        eprintln!("[SKIP] no data");
        return;
    }
    let cases = CASES.map(|(lang, input, x, ipa, samples, hash)| {
        (vec!["-v", lang], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&["-D"], &[]), cases);
}
