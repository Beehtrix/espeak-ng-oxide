// In a run of symbols, C `LookupLetter` reads each symbol through `Lookup`, which translates a
// replacement text with `TranslateWord` and no `word_out`: only its first word is spoken, with its
// own stress. When that word is not in the list, `Lookup` returns flags 0 and a language that
// cannot name the symbol switches the run to English.
// Expected values come from `espeak-ng -q -x|--ipa <options> <text>` and
// `espeak-ng <options> -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM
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

const CASES: [Case; 7] = [
    (
        &["-v", "en"],
        "≡≡",
        "aId'EntIk@LaId'EntIk@L",
        "aɪdˈɛntɪkəlaɪdˈɛntɪkəl",
        33806,
        0xb1923fee61c2b9dd,
    ),
    (
        &["-v", "en"],
        "≠≠",
        "n,0tn'0t",
        "nˌɒtnˈɒt",
        17160,
        0x869f40331b4038bf,
    ),
    (
        &["-v", "en"],
        "++",
        "pl'Vspl'Vs",
        "plˈʌsplˈʌs",
        20047,
        0xc66347305c9ed2cd,
    ),
    (
        &["-v", "fr"],
        "≤≤",
        "E~ferj'WrE~ferj'Wr",
        "ɛ̃feʁjˈœʁɛ̃feʁjˈœʁ",
        32985,
        0x3f804f58fe75e7bf,
    ),
    (
        &["-v", "ru"],
        "≡≡",
        "t'oZd;istvVt'oZd;istvV",
        "tˈoʒdʲistvʌtˈoʒdʲistvʌ",
        30134,
        0xcc41fb94bd1c73e9,
    ),
    (
        &["-v", "es"],
        "≠≠",
        "(en)n,0tn'0t(es)",
        "(en)nˌɒtnˈɒt(es)",
        16786,
        0x712c3dc2dab1d2d1,
    ),
    (
        &["-v", "it"],
        "≠≠",
        "(en)n,0tn'0t(it)",
        "(en)nˌɒtnˈɒt(it)",
        17938,
        0x71edb42afdca1269,
    ),
];

#[test]
fn a_symbol_in_a_run_reads_the_first_word_of_its_replacement() {
    let cases = CASES.map(|(options, input, x, ipa, samples, hash)| {
        (options.to_vec(), input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
