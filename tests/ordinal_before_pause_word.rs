// C `TranslateClause` splits an ordinal such as `2nd` into the words `2` and `nd`, so
// `TranslateWord2` sees a word before it and applies the `$pause` attribute of `and` or `or`
// (`FLAG_PREPAUSE`, which it skips when `wtab[-1]` is the first word).
// Expected values come from `espeak-ng -q -x|--ipa <options> <text>` and
// `espeak-ng <options> -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM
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

const CASES: [Case; 5] = [
    (
        &["-v", "en"],
        "See 1st, 2nd and 3rd.",
        "s'i: f'3:st\ns'Ek@nd_:_: and T'3:d",
        "sˈiː fˈɜːst\nsˈɛkənd and θˈɜːd",
        48009,
        0x995469d66bab260c,
    ),
    (
        &["-v", "en"],
        "2nd and y",
        "s'Ek@nd_:_: and w'aI",
        "sˈɛkənd and wˈaɪ",
        30788,
        0x7c1a9f78f3446cc6,
    ),
    (
        &["-v", "en"],
        "1000th or y",
        "w'0n T'aUz@nd T_:_: O@ w'aI",
        "wˈɒn θˈaʊzənd θ ɔː wˈaɪ",
        36964,
        0x04da814deef17685,
    ),
    (
        &["-v", "en"],
        "2nd. and y",
        "s'Ek@nd_:_: and w'aI",
        "sˈɛkənd and wˈaɪ",
        30788,
        0x7c1a9f78f3446cc6,
    ),
    (
        &["-v", "fr"],
        "2e et y",
        "d'Y _!'@ e _|igr'Ek",
        "dˈø ˈə e iɡʁˈɛk",
        22570,
        0x0b1e3b4ff4e5a060,
    ),
];

#[test]
fn an_ordinal_suffix_counts_as_a_word_before_a_pause_word() {
    let cases = CASES.map(|(options, input, x, ipa, samples, hash)| {
        (options.to_vec(), input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
