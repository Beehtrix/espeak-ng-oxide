// `TranslateWord3` spells an unpronounceable word letter by letter for as long as it stays
// unpronounceable; `TranslateLetter` drops a letter whose name no longer fits in the
// `N_WORD_PHONEMES` buffer, so the end of a very long word goes silent instead of being read
// by the rules.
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

const CASES: [Case; 4] = [
    (
        "en",
        "cccccccccccccccccd",
        "s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:d'i:",
        "sˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːdˈiː",
        74847,
        0xa2f437187850d0b2,
    ),
    (
        "en",
        "cccccccccccccccccc",
        "s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:",
        "sˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiː",
        74681,
        0x0dc5dc65c7a80b05,
    ),
    (
        "en",
        "cccccccccccccccccccccccccccccccccccccccccccccccccd",
        "s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s'i:s,i:s,i:s,i:s'i:",
        "sˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˈiːsˌiːsˌiːsˌiːsˈiː",
        187470,
        0x5a8f82910c06a480,
    ),
    (
        "en",
        "wwwwwwwwwwwwwwwwwwwwwwing",
        "d,Vb@Lj,u:d,Vb@Lj,u:d'Vb@Lj,u:d,Vb@Lj,u:d,Vb@Lj,u:d'Vb@Lj,u:d,Vb@Lj,u:d,Vb@Lj,u:d'Vb@Lj,u:d,Vb@Lj,u:d,Vb@Lj,u:d'Vb@Lj,u:d,Vb@Lj,u:d,Vb@Lj,u:d'Vb@Lj,u:d,Vb@Lj,u:d,Vb@Lj,u:d,Vb@Lj,u:d'Vb@Lj,u:w'IN",
        "dˌʌbəljˌuːdˌʌbəljˌuːdˈʌbəljˌuːdˌʌbəljˌuːdˌʌbəljˌuːdˈʌbəljˌuːdˌʌbəljˌuːdˌʌbəljˌuːdˈʌbəljˌuːdˌʌbəljˌuːdˌʌbəljˌuːdˈʌbəljˌuːdˌʌbəljˌuːdˌʌbəljˌuːdˈʌbəljˌuːdˌʌbəljˌuːdˌʌbəljˌuːdˌʌbəljˌuːdˈʌbəljˌuːwˈɪŋ",
        172424,
        0x3579711b7097485f,
    ),
];

#[test]
fn a_long_unpronounceable_word_is_spelled_until_the_buffer_is_full() {
    let cases = CASES.map(|(voice, input, x, ipa, samples, hash)| {
        (vec!["-v", voice], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
