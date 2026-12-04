// A `$pause` word (`and`, `or`, `but`) is not the second word of a clause, so it takes its
// pause, when the words in front of it are dotted initials: C reads `a.b. x` as the words
// `a . b . x`, so the word before `and` is not the first one.  The pause was lost once
// the initials became one token.
// Expected values come from `espeak-ng -v en -q -x|--ipa <text>` and
// `espeak-ng -v en -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
// C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (SSML, input, `-x`, `--ipa`, samples, PCM hash)
type Case = (bool, &'static str, &'static str, &'static str, usize, u64);

const CASES: [Case; 4] = [
    (
        false,
        "a.b.c. x. and y",
        ",eIb,i:s,i:;'Eks_:_: and w'aI",
        "ˌeɪbˌiːsˌiːˈɛks and wˈaɪ",
        36155,
        0xa383_7bed_bcbd_fd2e,
    ),
    (
        false,
        "a.b. but y",
        ",eIb'i:_:_: b,Vt w'aI",
        "ˌeɪbˈiː bˌʌt wˈaɪ",
        28532,
        0x0b5e_4bb8_24c7_a1be,
    ),
    (
        false,
        "a.b. x or y",
        ",eIb,i:;'Eks_:_: O@ w'aI",
        "ˌeɪbˌiːˈɛks ɔː wˈaɪ",
        31050,
        0x3ddc_c946_5654_25d1,
    ),
    (
        true,
        "<speak>a.b.c. x and <emphasis>y</emphasis></speak>",
        ",eIb,i:s,i:;,Eks_:_: and_! w'aI",
        "ˌeɪbˌiːsˌiːˌɛks and wˈaɪ",
        37637,
        0x0755_e795_0570_117d,
    ),
];

#[test]
fn a_pause_word_after_dotted_initials_keeps_its_pause() {
    if !std::path::Path::new("espeak-ng-data/en_dict").exists() {
        eprintln!("[SKIP] no data");
        return;
    }
    let cases = CASES.map(|(markup, input, x, ipa, samples, hash)| {
        let options = ["-v", "en"]
            .into_iter()
            .chain(markup.then_some("-m"))
            .collect();
        (options, input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
