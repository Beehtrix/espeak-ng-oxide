// The reader path writes a punctuation name as phoneme text right after the character before
// it.  C `TranslateClause` keeps a bracket, quote or other mark in the word that phoneme text
// continues, and `EncodePhonemes` drops that word unless the mark is a phoneme mnemonic: uk
// `a)…` says no "three dots", `a*…` keeps `*`.
// Expected values come from `espeak-ng -m <options> -q -x|--ipa <text>` and
// `espeak-ng -m <options> -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM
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

const CASES: [Case; 6] = [
    (
        &["-v", "uk"],
        "ี)…",
        "_:(en)t'aI(uk)l'et@_|'i:_|tR'I_|pj'at_:",
        "(en)tˈaɪ(uk)lˈetəˈiːtrˈɪpjˈat",
        46688,
        0x3647a9a9bf33ab8c,
    ),
    (
        &["-v", "uk"],
        "a )…",
        "(en)'eI(uk)",
        "(en)ˈeɪ(uk)",
        14520,
        0xc55346e570e8592b,
    ),
    (
        &["-v", "uk"],
        "a*…",
        "(en)'eI(uk) *tR'e kR'apkI",
        "(en)ˈeɪ(uk) ɾtrˈe krˈapkɪ",
        37583,
        0x0eb91ed1f14a0d5f,
    ),
    (
        &["-v", "uk"],
        "a»…",
        "(en)'eI(uk)",
        "(en)ˈeɪ(uk)",
        14520,
        0xc55346e570e8592b,
    ),
    (
        &["-v", "uk"],
        "x (y)… z",
        "(en)'Eks(uk)_:_: (en)w'aI(uk)\n(en)z'Ed(uk)",
        "(en)ˈɛks(uk) (en)wˈaɪ(uk)\n(en)zˈɛd(uk)",
        47974,
        0x2672dda5eb22f378,
    ),
    (
        &["-v", "uk"],
        "(a)…",
        "_:_:(en)'eI(uk)",
        "(en)ˈeɪ(uk)",
        18002,
        0xb32d1cd2ad08fb7b,
    ),
];

#[test]
fn an_ellipsis_glued_to_a_bracket_reads_as_c_in_ssml() {
    let cases = CASES.map(|(options, input, x, ipa, samples, hash)| {
        let options = ["-m"].iter().chain(options).copied().collect();
        (options, input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
