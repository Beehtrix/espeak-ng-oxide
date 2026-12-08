// Symbols that stand together are one word whose characters C reads one by one, and a character
// whose list entry carries `$max3` is dropped after its third repeat in a row
// (`phonemes_repeat_count`), inside a run as between blanks.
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

const CASES: [Case; 6] = [
    (
        "en",
        "a //// b",
        "a# sl'aSsla#Ssl,aS b'i:",
        "ɐ slˈaʃslɐʃslˌaʃ bˈiː",
        33472,
        0x3393588675d5b57e,
    ),
    (
        "en",
        "a ##### b",
        "a# h'aSha#Sh,aS b'i:",
        "ɐ hˈaʃhɐʃhˌaʃ bˈiː",
        30772,
        0xa2144eb395547ab1,
    ),
    (
        "de",
        "a ##### b",
        "_!'A: n'Um3n,Um3n,Um3 b'e:",
        "ˈɑː nˈʊmɜnˌʊmɜnˌʊmɜ bˈeː",
        30117,
        0x87cdc2962801fc84,
    ),
    (
        "en",
        "a ////////////////////////////////////////  b",
        "a# sl'aSsla#Ssl,aS b'i:",
        "ɐ slˈaʃslɐʃslˌaʃ bˈiː",
        33472,
        0x3393588675d5b57e,
    ),
    (
        "en",
        "a //// b //// c",
        "a# sl'aSsla#Ssl,aS b'i: sl'aSsla#Ssl,aS s'i:",
        "ɐ slˈaʃslɐʃslˌaʃ bˈiː slˈaʃslɐʃslˌaʃ sˈiː",
        56073,
        0xd8ec_abee_eb10_224d,
    ),
    (
        "en",
        "a /#/#/#/# b",
        "a# sl'aSha#Ssl,aSha#Ssl,aSha#Ssl,aShaS b'i:",
        "ɐ slˈaʃhɐʃslˌaʃhɐʃslˌaʃhɐʃslˌaʃhaʃ bˈiː",
        58292,
        0x8c60_e8f0_5127_b5ba,
    ),
];

#[test]
fn a_symbol_repeated_in_one_word_is_read_three_times() {
    let cases = CASES.map(|(voice, input, x, ipa, samples, hash)| {
        (vec!["-v", voice], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
