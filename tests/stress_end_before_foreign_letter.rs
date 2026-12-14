// A letter spelled with names from other languages' phoneme tables is a word of the clause, so
// a `$strend` word in front of it is not clause-final and keeps its unstressed form (C
// `TranslateWord3`, `FLAG_LAST_WORD`).
// Expected values come from `espeak-ng [-m] -v <voice> -q -x|--ipa <text>` and
// `espeak-ng [-m] -v <voice> -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM
// bytes), C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (input, `-x`, `--ipa`, samples, PCM hash)
type Case = (&'static str, &'static str, &'static str, usize, u64);

const CASES: [Case; 3] = [
    (
        "a м",
        "& si*'ilikU_:(en)'Em(pt-pt)",
        "ɐ siɾˈilikʊ(en)ˈɛm(pt-pt)",
        27887,
        0xbe862bb3e636c51b,
    ),
    (
        "a ω",
        "& (el)om'eQa(pt-pt)",
        "ɐ (el)omˈeɣa(pt-pt)",
        16471,
        0xc4ab3cb63724d187,
    ),
    (
        "casa a м",
        "k'az& & si*'ilikU_:(en)'Em(pt-pt)",
        "kˈazɐ ɐ siɾˈilikʊ(en)ˈɛm(pt-pt)",
        34684,
        0x69700076a1a8dc6a,
    ),
];

fn assert_mode(options: &'static [&'static str]) {
    let cases = CASES.map(|(input, x, ipa, samples, hash)| {
        (options.to_vec(), input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}

#[test]
fn a_word_before_a_foreign_letter_is_not_clause_final() {
    assert_mode(&["-v", "pt"]);
}

#[test]
fn a_word_before_a_foreign_letter_is_not_clause_final_in_ssml() {
    assert_mode(&["-m", "-v", "pt"]);
}
