// `TranslateClause` turns an apostrophe that is not part of a word into a blank, so a
// dictionary entry that names `'` (Catalan lists it) is never read: `s' ha` is the letter name
// `es` and `ha`, with no "accent" between them.
// Expected values come from `espeak-ng -v ca -q -x|--ipa <text>` and
// `espeak-ng -v ca -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
// C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (input, `-x`, `--ipa`, samples, PCM hash)
type Case = (&'static str, &'static str, &'static str, usize, u64);

const CASES: [Case; 2] = [
    ("s' ha", "'es@ 'a", "ˈesə ˈa", 15106, 0x42b6_6a0d_83a1_6751),
    ("'hola", "'Ol@", "ˈɔlə", 11687, 0xe3c7_38fa_2f27_2ca9),
];

#[test]
fn a_stray_apostrophe_is_not_read_as_its_dictionary_name() {
    if !std::path::Path::new("espeak-ng-data/ca_dict").exists() {
        eprintln!("[SKIP] no data");
        return;
    }
    let cases = CASES.map(|(input, x, ipa, samples, hash)| {
        (vec!["-v", "ca"], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&["-D"], &[]), cases);
}
