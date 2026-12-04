// A single letter of the language's `char_plus_apostrophe` set (Greek `σ`, Ido `l`) keeps its
// apostrophe, and `TranslateClause` skips the blank behind the apostrophe whatever follows it.
// A dot, bracket or quote then stands against the letter in one word, which is no longer
// spelled; a dash that stood between blanks is still a pause.
// Expected values come from `espeak-ng -v <voice> -q -x|--ipa <text>` and
// `espeak-ng -v <voice> -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
// C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (voice, SSML, input, `-x`, `--ipa`, samples, PCM hash)
type Case = (
    &'static str,
    bool,
    &'static str,
    &'static str,
    &'static str,
    usize,
    u64,
);

const CASES: [Case; 6] = [
    (
        "el",
        false,
        "σ' . αυτό",
        "stel'i;a_:_: aft'o",
        "stelˈia aftˈo",
        24164,
        0x8f55_5c9d_3051_7ad2,
    ),
    (
        "el",
        false,
        "σ' (αυτό)",
        "s_:_: aft'o",
        "s aftˈo",
        18960,
        0xdd7e_5d44_dc83_048e,
    ),
    (
        "el",
        false,
        "σ' \"αυτό\"",
        "s_:_: aft'o",
        "s aftˈo",
        18960,
        0xdd7e_5d44_dc83_048e,
    ),
    (
        "io",
        false,
        "l' . homo",
        "l_:_: h'omo",
        "l hˈomo",
        17180,
        0x65e3_5748_52ea_c7eb,
    ),
    (
        "el",
        false,
        "σ' - αυτό",
        "s'iQma_:_: aft'o",
        "sˈiɣma aftˈo",
        24778,
        0xc2ad_6822_fdc0_baa4,
    ),
    (
        "el",
        true,
        "<speak>σ' . αυτό</speak>",
        "stel'i;a_:_: aft'o",
        "stelˈia aftˈo",
        24318,
        0xc746_ba57_9d14_b672,
    ),
];

#[test]
fn a_letter_and_its_apostrophe_take_what_follows_the_blank() {
    if !std::path::Path::new("espeak-ng-data/el_dict").exists() {
        eprintln!("[SKIP] no data");
        return;
    }
    let cases = CASES.map(|(voice, markup, input, x, ipa, samples, hash)| {
        let options = ["-v", voice]
            .into_iter()
            .chain(markup.then_some("-m"))
            .collect();
        (options, input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
