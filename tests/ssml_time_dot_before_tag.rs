// In SSML the reader keeps a full stop that a tag follows (`<speak>10:30.</speak>`) in the clause
// text, so the minutes are `30.` and no blank follows them: the time rule for the colon does not
// match and C reads the colon as a word.  The port dropped the dot and read a plain time.
// Expected values come from `espeak-ng -v en -m -q -x|--ipa <text>` and
// `espeak-ng -v en -m -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
// C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (input, `-x`, `--ipa`, samples, PCM hash)
type Case = (&'static str, &'static str, &'static str, usize, u64);

const CASES: [Case; 3] = [
    (
        "<speak>10:30.</speak>",
        "t'En k'oUl@n T'3:ti",
        "tˈɛn kˈəʊlən θˈɜːti",
        30968,
        0x1b47_dff8_c22e_d914,
    ),
    (
        "<speak>x 10:30.</speak>",
        "'Eks t'En k'oUl@n T'3:ti",
        "ˈɛks tˈɛn kˈəʊlən θˈɜːti",
        35984,
        0x5e37_e5b3_e03a_40f4,
    ),
    (
        "<speak>3:2.</speak>",
        "Tr'i: k'oUl@n t'u:",
        "θɹˈiː kˈəʊlən tˈuː",
        27636,
        0x7d17_14ad_2415_29e1,
    ),
];

#[test]
fn a_dot_before_a_tag_keeps_the_time_a_ratio() {
    if !std::path::Path::new("espeak-ng-data/en_dict").exists() {
        eprintln!("[SKIP] no data");
        return;
    }
    let cases = CASES.map(|(input, x, ipa, samples, hash)| {
        (vec!["-v", "en", "-m"], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&["-D"], &[]), cases);
}
