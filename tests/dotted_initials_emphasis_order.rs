// An `<emphasis>` that sits between runs of dotted initials keeps its effect on the words
// after the joined runs: the emphasis level is the one the commands before each word leave.
// Expected values come from `espeak-ng -m -v <voice> -q -x|--ipa <text>` and
// `espeak-ng -m -v <voice> -w out.wav <text>` (PCM byte count and FNV-1a 64 hash), C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (voice, input, `-x`, `--ipa`, PCM bytes, PCM hash)
type Case = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    usize,
    u64,
);

const CASES: [Case; 2] = [
    (
        "en",
        "<speak>one two <emphasis>u.s.a.'s</emphasis> e.g. x.y.</speak>",
        "w'0n t'u:_! j,u:,Es'eI_! z f,O@rEgz'aamp@L ,Eksw'aI",
        "wˈɒn tˈuː jˌuːˌɛsˈeɪ z fˌɔːɹɛɡzˈampəl ˌɛkswˈaɪ",
        121440,
        0x62c911d1e5d5c963,
    ),
    (
        "en",
        "<speak>a.b. c <emphasis>d.e. f</emphasis> g.h. i</speak>",
        ",eIb,i:s'i:_! d,i:;,i:;'Ef dZ,i:;,eItS'aI",
        "ˌeɪbˌiːsˈiː dˌiːˌiːˈɛf dʒˌiːˌeɪtʃˈaɪ",
        78946,
        0x243839eab2b5f542,
    ),
];

#[test]
fn emphasis_before_dotted_initials_reaches_the_words_after_them() {
    let cases = CASES.map(|(voice, input, x, ipa, bytes, hash)| {
        (vec!["-m", "-v", voice], input, (x, ipa, bytes, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
