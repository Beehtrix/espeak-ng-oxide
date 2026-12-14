// A word whose list entry carries `$combine` is joined to the next word and translated as one
// word, within the language's syllable limit (C `CombineFlag`, `LOPT_COMBINE_WORDS`).  The
// joined word speaks no capital for the word it covers.
// Expected values come from `espeak-ng [-m] <options> -q -x|--ipa <text>` and
// `espeak-ng [-m] <options> -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM
// bytes), C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (options, input, `-x`, `--ipa`, samples, PCM hash)
type Case = (
    &'static [&'static str],
    &'static str,
    &'static str,
    &'static str,
    usize,
    u64,
);

const CASES: [Case; 8] = [
    (
        &["-v", "cs"],
        "na libora",
        "n'alib,oRa",
        "nˈalibˌora",
        17780,
        0x0f27e10013e3e28c,
    ),
    (
        &["-v", "sk"],
        "na Libora",
        "n'alib,oRa",
        "nˈalibˌora",
        17781,
        0xa03ee27594436c7f,
    ),
    (
        &["-v", "hu"],
        "nem tudom",
        "n'Emtudom",
        "nˈɛmtudom",
        19770,
        0xb667d2861ce3a78f,
    ),
    (
        &["-v", "cs"],
        "na-libora",
        "n'alib,oRa",
        "nˈalibˌora",
        17780,
        0x0f27e10013e3e28c,
    ),
    (
        &["-v", "cs"],
        "na nejrůznějších",
        "_!na n'ejRu:zn^,ejSi:x",
        "na nˈejruːzɲˌejʃiːx",
        31572,
        0x2c1a9e1c6bb56d45,
    ),
    (
        &["-v", "pl"],
        "nie bać",
        "n^;'Eba#ts;",
        "ɲʲˈɛbatɕ",
        15523,
        0x1420e013e3164f95,
    ),
    (
        &["-k1", "-v", "cs"],
        "bez Libora",
        "b'ezlib,oRa",
        "bˈezlibˌora",
        19572,
        0x179f94f231edfc0d,
    ),
    (
        &["-k1", "-v", "fr"],
        "Parce Que",
        "_#X1parsk'@",
        "ʰχpaʁskˈə",
        16980,
        0x1247de4350058116,
    ),
];

fn assert_mode(mode: &'static [&'static str]) {
    let cases = CASES.map(|(options, input, x, ipa, samples, hash)| {
        let options = mode.iter().chain(options).copied().collect();
        (options, input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}

#[test]
fn a_combine_word_joins_the_next_word() {
    assert_mode(&[]);
}

#[test]
fn a_combine_word_joins_the_next_word_in_ssml() {
    assert_mode(&["-m"]);
}
