// C `TranslateClause` keeps a symbol, or a `.` after a blank, in the clause buffer as a word of
// its own, so a rule whose post-context reaches the next word (`(_B`) sees that symbol. A spaced
// `-` or a quoting apostrophe becomes a blank with `pre_pause_add`, and the next word then starts
// after an extra space.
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

const CASES: [Case; 6] = [
    (
        &["-v", "el"],
        "είχες . γιατί",
        ",iCes tel'i;a jat'i",
        "ˌiçes telˈia jatˈi",
        26440,
        0x1e5ea303bb565d45,
    ),
    (
        &["-v", "el"],
        "είχες / γιατί",
        ",iCes (en)sl'aS(el) jat'i",
        "ˌiçes (en)slˈaʃ(el) jatˈi",
        28191,
        0xdc35599e287e6dc2,
    ),
    (
        &["-v", "pt"],
        "vamos & ir",
        "v,&~mUs# _'e_ 'ir-",
        "vˌɐ̃mʊʃ ˈe ˈiɹ",
        22486,
        0x2b0c78187d05a456,
    ),
    (
        &["-v", "cs"],
        "ced ( ipsilon",
        "ts'et_:_: 'ipsilon",
        "tsˈet ˈipsilon",
        25602,
        0xfaabd10833bf0cf2,
    ),
    (
        &["-v", "cs"],
        "ced - ipsilon",
        "ts'et_:_: 'ipsilon",
        "tsˈet ˈipsilon",
        25602,
        0xfaabd10833bf0cf2,
    ),
    (
        &["-v", "cs"],
        "ced \"ipsilon\"",
        "ts'et_:_: 'ipsilon",
        "tsˈet ˈipsilon",
        25602,
        0xfaabd10833bf0cf2,
    ),
];

#[test]
fn a_symbol_between_words_is_the_next_word_for_a_rule_context() {
    let cases = CASES.map(|(options, input, x, ipa, samples, hash)| {
        (options.to_vec(), input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
