// A word that C `TranslateWord2` spells letter by letter becomes one word group per letter, so
// the group count can match C's `words[]` count by chance: `(дом)` cuts three words, `(`,
// `дом` and `)`, and spells three letters.  Only a group with no source text is C's
// `sourceix` 0 word, so the `)` word never takes the space before the third letter.
// Expected values come from `espeak-ng -m <options> -q -x|--ipa <text>` and
// `espeak-ng -m <options> -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM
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

const CASES: [Case; 4] = [
    (
        &["-v", "sq"],
        "\u{1}3F (дом)",
        "_!_!_:(en)sI2r'IlIk_:d'E:(sq)_! _:(en)sI2r'IlIk_:'o:(sq)_! _:(en)sI2r'IlIk_:'Em(sq)_!",
        "(en)sɪɹˈɪlɪkdˈɛː(sq) (en)sɪɹˈɪlɪkˈoː(sq) (en)sɪɹˈɪlɪkˈɛm(sq)",
        59973,
        0x880071086435da4d,
    ),
    (
        &["-v", "sq"],
        "\u{1}3F \"дом\"",
        "_!_!_:(en)sI2r'IlIk_:d'E:(sq)_! _:(en)sI2r'IlIk_:'o:(sq)_! _:(en)sI2r'IlIk_:'Em(sq)_!",
        "(en)sɪɹˈɪlɪkdˈɛː(sq) (en)sɪɹˈɪlɪkˈoː(sq) (en)sɪɹˈɪlɪkˈɛm(sq)",
        59973,
        0x880071086435da4d,
    ),
    (
        &["-v", "sq"],
        "\u{1}3F [дом]!",
        "_!_!_:(en)sI2r'IlIk_:d'E:(sq)_! _:(en)sI2r'IlIk_:'o:(sq)_! _:(en)sI2r'IlIk_:'Em(sq)_!",
        "(en)sɪɹˈɪlɪkdˈɛː(sq) (en)sɪɹˈɪlɪkˈoː(sq) (en)sɪɹˈɪlɪkˈɛm(sq)",
        60638,
        0xeb8c6d89ba21554f,
    ),
    (
        &["-v", "sq"],
        "\u{1}3F (дома)",
        "_!_!_:(en)sI2r'IlIk_:d'E:(sq)_! _:(en)sI2r'IlIk_:'o:(sq)_! _:(en)sI2r'IlIk_:'Em(sq)_! _:(en)sI2r'IlIk_:'a:(sq)_!",
        "(en)sɪɹˈɪlɪkdˈɛː(sq) (en)sɪɹˈɪlɪkˈoː(sq) (en)sɪɹˈɪlɪkˈɛm(sq) (en)sɪɹˈɪlɪkˈaː(sq)",
        77440,
        0xbfc49b04fbfe8e68,
    ),
];

#[test]
fn a_spelled_word_in_brackets_keeps_its_letter_breaks_in_ssml() {
    let cases = CASES.map(|(options, input, x, ipa, samples, hash)| {
        let options = ["-m"].iter().chain(options).copied().collect();
        (options, input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
