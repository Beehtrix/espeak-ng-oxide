// C `TranslateClause` blanks a run of hyphens two at a time. The last hyphen of an odd run of
// three or more, before a letter, then follows that blank and joins the words as a hyphen does,
// so the second word starts no new word and the pause before it runs on.
// Expected values come from `espeak-ng -q -x|--ipa <options> <text>` and
// `espeak-ng <options> -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM
// bytes), C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (input, `-x`, `--ipa`, samples, PCM hash)
type Case = (&'static str, &'static str, &'static str, usize, u64);

const CASES: [Case; 4] = [
    (
        "two---three",
        "t'u:_:_:Tr'i:",
        "tˈuːθɹˈiː",
        20488,
        0x8aa93be2bc9582e8,
    ),
    (
        "two-----three",
        "t'u:_:_:Tr'i:",
        "tˈuːθɹˈiː",
        20488,
        0x8aa93be2bc9582e8,
    ),
    (
        "two ---three",
        "t'u:_:_:Tr'i:",
        "tˈuːθɹˈiː",
        20488,
        0x8aa93be2bc9582e8,
    ),
    (
        "1---two",
        "w'0n_:_:t'u:",
        "wˈɒntˈuː",
        21226,
        0x9b815754f90ee43a,
    ),
];

#[test]
fn an_odd_hyphen_run_joins_the_words_as_c_does() {
    let cases = CASES.map(|(input, x, ipa, samples, hash)| {
        (vec!["-v", "en"], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
