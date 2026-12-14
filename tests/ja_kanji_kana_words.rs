// C `TranslateClause` splits ideographs into words only where `langopts.ideographs` is set
// (Chinese, Cantonese, Hakka). In Japanese a kanji stays in the word `TranslateRules` reads. A
// word with a kanji after two letters is abandoned (`FLAG_SPELLWORD`) and redone letter by
// letter on the text the voice's `replace` lines already changed, so a voiced kana is the kana
// plus its combining mark, and the mark is spoken as a letter.
// Expected values come from `espeak-ng -q -x|--ipa -v ja <text>` and
// `espeak-ng -v ja -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
// C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (input, `-x`, `--ipa`, samples, PCM hash)
type Case = (&'static str, &'static str, &'static str, usize, u64);

const CASES: [Case; 7] = [
    (
        "漢字とひらがな。",
        "_:(en)tS'aIni:z(ja)l'et@ _:(en)tS'aIni:z(ja)l'et@ t'o C'i r`'a k'a _:(en)dZ'ap@ni:z(ja)l'et@ n'a",
        "(en)tʃˈaɪniːz(ja)lˈe̞tə (en)tʃˈaɪniːz(ja)lˈe̞tə tˈo̞ çˈi ɽˈä kˈä (en)dʒˈapəniːz(ja)lˈe̞tə nˈä",
        82212,
        0xf3394de7d67e5367,
    ),
    (
        "が漢",
        "k'a _:(en)dZ'ap@ni:z(ja)l'et@ _:(en)tS'aIni:z(ja)l'et@",
        "kˈä (en)dʒˈapəniːz(ja)lˈe̞tə (en)tʃˈaɪniːz(ja)lˈe̞tə",
        49171,
        0x5a9d883368855374,
    ),
    (
        "とひ漢",
        "t'o C'i _:(en)tS'aIni:z(ja)l'et@",
        "tˈo̞ çˈi (en)tʃˈaɪniːz(ja)lˈe̞tə",
        34764,
        0x56a0018313f6ff4c,
    ),
    ("漢と", "t'o", "tˈo̞", 12798, 0x21d89bb9ef49469d),
    (
        "ばぱ漢",
        "h'a _:(en)dZ'ap@ni:z(ja)l'et@ h'a _:(en)dZ'ap@ni:z(ja)l'et@ _:(en)tS'aIni:z(ja)l'et@",
        "hˈä (en)dʒˈapəniːz(ja)lˈe̞tə hˈä (en)dʒˈapəniːz(ja)lˈe̞tə (en)tʃˈaɪniːz(ja)lˈe̞tə",
        71226,
        0x8e9ef4fce9f20d29,
    ),
    (
        "ガギ漢",
        "k'a _:(en)dZ'ap@ni:z(ja)l'et@ k'i _:(en)dZ'ap@ni:z(ja)l'et@ _:(en)tS'aIni:z(ja)l'et@",
        "kˈä (en)dʒˈapəniːz(ja)lˈe̞tə kˈi (en)dʒˈapəniːz(ja)lˈe̞tə (en)tʃˈaɪniːz(ja)lˈe̞tə",
        71514,
        0xa7297736c796a0d3,
    ),
    (
        "ひ漢ら",
        "C'i _:(en)tS'aIni:z(ja)l'et@ r`'a",
        "çˈi (en)tʃˈaɪniːz(ja)lˈe̞tə ɽˈä",
        34506,
        0x871f2f3a75dda72b,
    ),
];

#[test]
fn a_japanese_clause_with_kanji_is_cut_into_words_as_c_does() {
    let cases = CASES.map(|(input, x, ipa, samples, hash)| {
        (vec!["-v", "ja"], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
