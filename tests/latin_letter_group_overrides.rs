// C `SetupTranslator` replaces some default Latin letter groups per language with
// `ResetLetterBits` and `SetLetterBits`: cs and sk put the vowels into group 5 (voiced), so a
// final `d` or `ž` stays voiced before a word that starts with a vowel.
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

const CASES: [Case; 3] = [
    (
        &["-v", "cs"],
        "což ahoj",
        "ts'oZ 'ahoj",
        "tsˈoʒ ˈahoj",
        18789,
        0x1a614e620d6011a3,
    ),
    (
        &["-v", "cs"],
        "led a voda",
        "l'ed_! a v'oda",
        "lˈed a vˈoda",
        20155,
        0xdb6ffdd766c52168,
    ),
    (
        &["-v", "sk"],
        "dub a les",
        "d'ub a l'es",
        "dˈub a lˈes",
        16845,
        0x100894b3ceea0a9a,
    ),
];

#[test]
fn a_language_override_of_a_latin_letter_group_reaches_rule_contexts() {
    let cases = CASES.map(|(options, input, x, ipa, samples, hash)| {
        (options.to_vec(), input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
