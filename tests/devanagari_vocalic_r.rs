// Devanagari vocalic R (`ॠ`) through C `SetIndicLetters`, `MakePhonemeList` and `isWordStart`:
// the letter groups make `ॠ` a vowel letter, a syllabic marker after a vowel leaves that vowel
// unstressed, and a word that opens with a language switch keeps its first vowel from the
// word-start rule. A switched word's clause tonic follows the first language's stress flags.
// C `TranslateWord2` gives the consonants after that vowel the stress the marker took from it,
// so the word stays stressed.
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

const CASES: [Case; 8] = [
    (
        &["-v", "hi"],
        "कॠ",
        "k'@rr",
        "kˈərɾ",
        12407,
        0x6611bcc64bf5c8f8,
    ),
    (
        &["-v", "hi"],
        "कॠक",
        "k'@rrk",
        "kˈərrk",
        14289,
        0xb175983833b68446,
    ),
    (
        &["-v", "hi"],
        "ॠक",
        "'Vrrk",
        "ˈʌrrk",
        12426,
        0xdf4f67cc666a062b,
    ),
    (
        &["-v", "hi"],
        "ॠॠ",
        "'Vrr@2rr",
        "ˈʌrɾərɾ",
        12910,
        0x3b99ce06ce5cc524,
    ),
    (
        &["-v", "mr"],
        "कॠ",
        "k'@rr",
        "kˈərɾ",
        12407,
        0x6611bcc64bf5c8f8,
    ),
    (
        &["-v", "es"],
        "ॠ",
        "_:'i:ndi(hi)@rr(es)",
        "ˈiːndi(hi)ərɾ(es)",
        19311,
        0x17724abf6c1acce2,
    ),
    (
        &["-v", "en"],
        "ॠक",
        "(hi)'@rrk(en)",
        "(hi)ˈərrk(en)",
        12949,
        0x712bd1120d271c59,
    ),
    (
        &["-v", "de"],
        "ॠॠ",
        "(hi)'@rr@2rr(de)",
        "(hi)ˈərɾərɾ(de)",
        12985,
        0x5e395cec197d3594,
    ),
];

#[test]
fn devanagari_vocalic_r_reads_as_c_reads_it() {
    let cases = CASES.map(|(options, input, x, ipa, samples, hash)| {
        (options.to_vec(), input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}

const CARRIED: [Case; 1] = [(
    &["-v", "en"],
    "ॠॠ",
    "(hi)@rr'@2rr(en)",
    "(hi)ərɾˈərɾ(en)",
    13884,
    0x32534f7ac569cfba,
)];

#[test]
fn consonants_keep_the_stress_a_syllabic_marker_takes_from_a_vowel() {
    let cases = CARRIED.map(|(options, input, x, ipa, samples, hash)| {
        (options.to_vec(), input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
