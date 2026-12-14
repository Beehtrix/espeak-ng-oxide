// `TranslateClause` keeps a symbol run in one word, `!`, `,` and `:` included, and
// `TranslateRules` matches the language's rules across the whole run: `!=` is `not equals`.
// A symbol no rule covers is read inline by `LookupLetter`.
// Expected values come from `espeak-ng -v <lang> -q -x|--ipa <text>` and
// `espeak-ng -v <lang> -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
// C f0fb11a8.

mod repo_data;
#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (language, input, `-x`, `--ipa`, samples, PCM hash)
type Case = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    usize,
    u64,
);

const CASES: [Case; 5] = [
    (
        "sv",
        "a ** b",
        "'A: b'e:",
        "ˈɑː bˈeː",
        8882,
        0x0c79_b297_5c1e_637b,
    ),
    (
        "en",
        "a != b",
        "a# n'0ti:kw@Lz b'i:",
        "ɐ nˈɒtiːkwəlz bˈiː",
        28277,
        0x8a64_3bd1_352b_238e,
    ),
    (
        "en",
        "a /:/:/: b",
        "a# sl'aSkoUl@nsl,aSkoUl@nsl,aS\nb'i:",
        "ɐ slˈaʃkəʊlənslˌaʃkəʊlənslˌaʃ\nbˈiː",
        51643,
        0x4799_7f25_85f3_d5e9,
    ),
    (
        "en",
        "a =,= b",
        "a# _:'i:kw@Lz_:_:,i:kw@Lz_: b'i:",
        "ɐ ˈiːkwəlzˌiːkwəlz bˈiː",
        38105,
        0x0c35_bab4_6b1e_1d09,
    ),
    (
        "en",
        "a !== b",
        "a# n'0ti:kw@Lz_:,i:kw@Lz_: b'i:",
        "ɐ nˈɒtiːkwəlzˌiːkwəlz bˈiː",
        38905,
        0xfb3e_9704_d4b2_7b06,
    ),
];

/// (`--punct` option, language, input, `-x`, `--ipa`, samples, PCM hash). `ReadClause` announces
/// a covered mark before `TranslateClause` builds words, so it never joins a run, and
/// `LookupCharName` says nothing for a mark neither the language nor English names.
type PunctCase = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    usize,
    u64,
);

const PUNCT_CASES: [PunctCase; 3] = [
    (
        "--punct",
        "en",
        "a /:/ b",
        "a# sl'aS k'oUl@n sl'aS b'i:",
        "ɐ slˈaʃ kˈəʊlən slˈaʃ bˈiː",
        36286,
        0xdf73_7c5e_3924_f290,
    ),
    (
        "--punct",
        "sv",
        "a 【 b",
        "'A: b'e:",
        "ˈɑː bˈeː",
        8882,
        0x0c79_b297_5c1e_637b,
    ),
    (
        "--punct",
        "yue",
        "#【",
        "(en)h'a1S(yue)_|",
        "(en)hˈa1ʃ(yue)",
        13767,
        0xd56c_4a56_ae05_4235,
    ),
];

#[test]
fn an_announced_mark_is_a_word_of_its_own() {
    let dicts = ["en_dict", "sv_dict", "yue_dict"];
    if dicts
        .iter()
        .any(|d| repo_data::load(|dir| std::fs::metadata(dir.join(d))).is_none())
    {
        return;
    }
    let cases = PUNCT_CASES.map(|(punct, lang, input, x, ipa, samples, hash)| {
        (vec![punct, "-v", lang], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&["-D"], &[]), cases);
}

#[test]
fn a_symbol_run_is_one_word_read_by_the_rules() {
    let dicts = ["en_dict", "sv_dict"];
    if dicts
        .iter()
        .any(|d| repo_data::load(|dir| std::fs::metadata(dir.join(d))).is_none())
    {
        return;
    }
    let cases = CASES.map(|(lang, input, x, ipa, samples, hash)| {
        (vec!["-v", lang], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&["-D"], &[]), cases);
}
