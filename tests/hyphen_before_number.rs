// A hyphen after a word and before a number is a word of its own in C `TranslateClause`, read
// by the language's rules (en `_) - (_` speaks a pause).  An embedded command counts as the
// blanks C writes over it, so `x \x01T-1` reads like `x  -1`, not like `x -1`.  A hyphen
// word with no phonemes carries the command in a very short pause (ru `_|`).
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

const CASES: [Case; 12] = [
    (
        &["-v", "ru"],
        "x \u{1}2T-1",
        "(en)'Eks(ru) _| V#d;'in_",
        "(en)ˈɛks(ru)  ʌdʲˈin",
        19451,
        0x2449b4a4a2b799a8,
    ),
    (
        &["-v", "en"],
        "cat-1",
        "k'at _ w'0n",
        "kˈat  wˈɒn",
        20755,
        0xb9bcca49808225e7,
    ),
    (
        &["-v", "en"],
        "COVID-19",
        "k'0vId _ n'aInti:n",
        "kˈɒvɪd  nˈaɪntiːn",
        27469,
        0xa842416dc8f280a6,
    ),
    (
        &["-v", "en"],
        "b- 1",
        "b'i: _ w'0n",
        "bˈiː  wˈɒn",
        18792,
        0x7b471feacebf0c13,
    ),
    (
        &["-v", "de"],
        "abc-1",
        "_!'apk _ _'aIns",
        "ˈapk  ˈaɪns",
        22317,
        0x5dbbdde9eae757ee,
    ),
    (
        &["-v", "es"],
        "abc- 1",
        "'abk _ 'uno",
        "ˈabk  ˈuno",
        18783,
        0x0fb02397ddb790f7,
    ),
    (
        &["-v", "en"],
        "x \u{1}2T-1",
        "'Eks _ w'0n",
        "ˈɛks  wˈɒn",
        20795,
        0x654c2d2c6f452018,
    ),
    (
        &["-v", "en"],
        "x\u{1}2S-1",
        "'Eks _ w'0n",
        "ˈɛks  wˈɒn",
        42225,
        0x18b96688077e2765,
    ),
    (
        &["-v", "en"],
        "x \u{1}2T -1",
        "'Eks _ w'0n",
        "ˈɛks  wˈɒn",
        20795,
        0x654c2d2c6f452018,
    ),
    (
        &["-v", "en"],
        "x \u{1}2Tb-1",
        "'Eks b'i: _ w'0n",
        "ˈɛks bˈiː  wˈɒn",
        24933,
        0xb9bf195a8ca954e4,
    ),
    (
        &["-v", "en"],
        "x -1",
        "'Eks m'aIn@s w'0n",
        "ˈɛks mˈaɪnəs wˈɒn",
        26671,
        0xfe313cb9edee9bc6,
    ),
    (
        &["-v", "en"],
        "x  -1",
        "'Eks _ w'0n",
        "ˈɛks  wˈɒn",
        20717,
        0x145f60a172680e77,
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
fn a_hyphen_between_a_word_and_a_number_reads_as_c() {
    assert_mode(&[]);
}

#[test]
fn a_hyphen_between_a_word_and_a_number_reads_as_c_in_ssml() {
    assert_mode(&["-m"]);
}
