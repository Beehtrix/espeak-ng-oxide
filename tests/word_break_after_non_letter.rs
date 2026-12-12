// C `TranslateClause` starts a new word at a letter after a non-letter (`!IsAlpha(prev_out)`), so
// an ideograph after a Tamil virama is a word of its own where the voice has no
// `langopts.ideographs`. An abandoned word spelled letter by letter (`TranslateRules`,
// `FLAG_SPELLWORD`) says nothing for an apostrophe or the `?` that C turns into one.
// Expected values come from `espeak-ng -q -x|--ipa -v <lang> <text>` and
// `espeak-ng -v <lang> -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
// C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (voice, input, `-x`, `--ipa`, samples, PCM hash)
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
        "ta",
        "ழ்文",
        "'iz. tS'i:nVkURij,i:d.U_",
        "ˈiɻ tʃˈiːnʌkʉrijˌiːɖʉ",
        30547,
        0x541945c1b184adb3,
    ),
    (
        "et",
        "xx'до",
        "'ik:s 'ik:s _:(en)sI2r'IlIk_:d'E: _:sI2r'IlIk_:'o:(et)",
        "ˈikːs ˈikːs (en)sɪɹˈɪlɪkdˈɛː sɪɹˈɪlɪkˈoː(et)",
        54942,
        0x41810ced9a2bea5c,
    ),
    (
        "et",
        "好?до",
        "_:(en)tS'aIni:z(et)m'&rk _:(en)sI2r'IlIk_:d'E: _:sI2r'IlIk_:'o:(et)",
        "(en)tʃˈaɪniːz(et)mˈærk (en)sɪɹˈɪlɪkdˈɛː sɪɹˈɪlɪkˈoː(et)",
        54325,
        0xa416eeda3c8a2e8a,
    ),
];

#[test]
fn a_word_breaks_after_a_non_letter_and_spells_without_the_apostrophe() {
    let cases = CASES.map(|(voice, input, x, ipa, samples, hash)| {
        (vec!["-v", voice], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
