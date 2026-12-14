// C `TranslateClause` starts a new word where the script changes, so the dotted letters after a
// letter of another script (`文e.g`, `жe.g`) are the word `e.g`, not a longer word with a dot.
// Expected values come from `espeak-ng -q -x|--ipa -v ro <text>` and
// `espeak-ng -v ro -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
// C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (input, `-x`, `--ipa`, samples, PCM hash)
type Case = (&'static str, &'static str, &'static str, usize, u64);

const CASES: [Case; 2] = [
    (
        "文e.g",
        "_:(en)tS'aIni:z(ro)ka*akt'er ,edZ'e",
        "(en)tʃˈaɪniːz(ro)kaɾaktˈer ˌedʒˈe",
        38090,
        0xb2db39cced48aef,
    ),
    (
        "жe.g",
        "_:(en)sI2r'IlIk_:Z'E:(ro) ,edZ'e",
        "(en)sɪɹˈɪlɪkʒˈɛː(ro) ˌedʒˈe",
        31590,
        0x7043bcbbc03d57ad,
    ),
];

#[test]
fn dotted_letters_after_another_script_are_a_word_of_their_own() {
    let cases = CASES.map(|(input, x, ipa, samples, hash)| {
        (vec!["-v", "ro"], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}

const CLOSED_CASES: [Case; 2] = [
    (
        "文e.g. next",
        "tS'aIni:zl,Et3 f,O@rEgz'aamp@L n'Ekst",
        "tʃˈaɪniːzlˌɛtə fˌɔːɹɛɡzˈampəl nˈɛkst",
        46905,
        0x93a9c79ce9ca56d6,
    ),
    (
        "жe.g. next",
        "Z'E: f,O@rEgz'aamp@L n'Ekst",
        "ʒˈɛː fˌɔːɹɛɡzˈampəl nˈɛkst",
        36715,
        0x4a13bbeaac9cd042,
    ),
];

#[test]
fn dotted_letters_after_another_script_take_their_closing_dot() {
    let cases = CLOSED_CASES.map(|(input, x, ipa, samples, hash)| {
        (vec!["-v", "en"], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
