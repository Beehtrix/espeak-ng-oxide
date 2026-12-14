// Checked reads in the data loaders must keep C's output: `LookupDict2` multi-word and
// umlaut entries, `VoiceFormant` and `ReadTonePoints` variant lines from `voices.c`,
// `SetUpPhonemeTable` table inheritance and the spectral frames `LookupSpect` reads.
// Expected values come from `espeak-ng -q -x|--ipa <options> <text>` and
// `espeak-ng <options> -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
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

const CASES: [Case; 4] = [
    (
        "en+anika",
        "bon voyage, my friend",
        "b,0n vOI'A:Z\nmaI fr'End",
        "bˌɒn vɔɪˈɑːʒ\nmaɪ fɹˈɛnd",
        31205,
        0x90db151a81f3c200,
    ),
    (
        "en+klatt3",
        "hello world",
        "h@l'oU w'3:ld",
        "həlˈəʊ wˈɜːld",
        22674,
        0xcad31d51832b2078,
    ),
    (
        "de",
        "Grüße aus München",
        "gr'y:s@_! _|,aUs m'ynC@n",
        "ɡɾˈyːsə ˌaʊs mˈʏnçən",
        27391,
        0xb81a31e72bacd3ad,
    ),
    (
        "en+antonio",
        "of course",
        "0v k'o@s",
        "ɒv kˈɔːs",
        16770,
        0x7d32306470668124,
    ),
];

#[test]
fn variant_voices_and_dictionary_entries_speak_as_c_after_checked_data_reads() {
    let cases = CASES.map(|(voice, input, x, ipa, samples, hash)| {
        (vec!["-v", voice], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
