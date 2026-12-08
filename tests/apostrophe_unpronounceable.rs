// A word that ends in an apostrophe with a mark glued behind it still goes through the
// unpronounceable test: `Unpronouncable` takes only a single letter in front of the apostrophe
// (`l'`) for pronounceable, so `bk'(` is spelled letter by letter.
// Expected values come from `espeak-ng -v <voice> -q -x|--ipa <text>` and
// `espeak-ng -v <voice> -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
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
    ("eo", "bk'(", "b,ok'o", "bˌokˈo", 14103, 0x4bd3fcf0951d8240),
    (
        "eo",
        "Dr'<  ab",
        "d,oR'o_:_: 'ab",
        "dˌorˈo ˈab",
        20407,
        0x927c5b88763c4bf6,
    ),
    ("eo", "bk’<", "b,ok'o", "bˌokˈo", 14103, 0x4bd3fcf0951d8240),
];

#[test]
fn a_word_of_two_letters_and_an_apostrophe_is_spelled() {
    let cases = CASES.map(|(voice, input, x, ipa, samples, hash)| {
        (vec!["-v", voice], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
