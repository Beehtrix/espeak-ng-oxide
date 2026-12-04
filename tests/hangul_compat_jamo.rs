// `TranslateChar` maps a Hangul compatibility jamo (`ㅅ`, U+3145) to the jamo of the same sound
// in U+1100.., which the Korean rules read.  The port left it as it was, found no rule for
// it and spoke the language name of the script instead, once per jamo.
// Expected values come from `espeak-ng -v ko -q -x|--ipa <text>` and
// `espeak-ng -v ko -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
// C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (input, `-x`, `--ipa`, samples, PCM hash)
type Case = (&'static str, &'static str, &'static str, usize, u64);

const CASES: [Case; 5] = [
    ("ㅅ", "si;'ot-", "siˈot-", 15709, 0x1213_34c5_afea_365b),
    ("ㅅㅅ", "ss", "ss", 10756, 0xdbcc_37d9_74fb_3c54),
    ("가ㅅ", "g'as", "ɡˈɐs", 13857, 0x23a8_fb2d_f3ad_4f2f),
    ("ㄱ", "gij'@q", "ɡijˈʌq", 15740, 0x0532_7b9c_8f07_cdf8),
    ("가ㅏ", "g'aa", "ɡˈɐɐ", 13717, 0xfde8_3583_383a_428d),
];

#[test]
fn compatibility_jamo_are_read_as_jamo() {
    if !std::path::Path::new("espeak-ng-data/ko_dict").exists() {
        eprintln!("[SKIP] no data");
        return;
    }
    let cases = CASES.map(|(input, x, ipa, samples, hash)| {
        (vec!["-v", "ko"], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&["-D"], &[]), cases);
}
