// `TranslateClause` puts the `://` behind `http` in one word of symbols, so the list entry
// `(http ://)` that most languages carry matches and reads the scheme as a unit.  The port
// used to speak the colon and the two slashes as words of their own.
// Expected values come from `espeak-ng -v <lang> [-m] -q -x|--ipa <text>` and
// `espeak-ng -v <lang> [-m] -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM
// bytes), C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (language, SSML, input, `-x`, `--ipa`, samples, PCM hash)
type Case = (
    &'static str,
    bool,
    &'static str,
    &'static str,
    &'static str,
    usize,
    u64,
);

const CASES: [Case; 8] = [
    (
        "en",
        false,
        "see http://example.com/a now",
        "s'i:; ,eItSti:ti:p'i:_ Egz'aamp@L d'0t k'0m sl'aS a# n'aU",
        "sˈiː ˌeɪtʃtiːtiːpˈiː ɛɡzˈampəl dˈɒt kˈɒm slˈaʃ ɐ nˈaʊ",
        66310,
        0x2591_911f_629f_9f6f,
    ),
    (
        "en",
        false,
        "http://x",
        ",eItSti:ti:p'i:_ 'Eks",
        "ˌeɪtʃtiːtiːpˈiː ˈɛks",
        30103,
        0x7ead_daaf_4295_2f92,
    ),
    (
        "fr",
        false,
        "http://x",
        "aSt,et,ep'e_ _!'iks",
        "aʃtˌetˌepˈe ˈiks",
        26183,
        0xb969_790e_1221_9b04,
    ),
    (
        "af",
        false,
        "http://x",
        "h,A:te@te@p'e@_ _!'Eks",
        "hˌɑːtiətiəpˈiə ˈɛks",
        31556,
        0x2a61_70da_a5c1_3b95,
    ),
    (
        "cs",
        false,
        "http://x",
        "h'a:tet,epe: 'iks",
        "hˈaːtetˌepeː ˈiks",
        26113,
        0xc769_c729_a427_2215,
    ),
    (
        "bg",
        false,
        "http://x",
        ",ejtSti:ti:p'i:_ (en)'Eks(bg)",
        "ˌejtʃtiːtiːpˈiː (en)ˈɛks(bg)",
        30992,
        0xb465_0260_4734_7fc4,
    ),
    (
        "ka",
        false,
        "http://x",
        "'ejtStit,iphi_ (en)'Eks(ka)",
        "ˈejtʃtitˌiphi (en)ˈɛks(ka)",
        30745,
        0xd29e_6daa_ca8f_c63a,
    ),
    (
        "en",
        true,
        "<speak>see http://example.com now</speak>",
        "s'i:; ,eItSti:ti:p'i:_ Egz'aamp@L d'0t k'0m n'aU",
        "sˈiː ˌeɪtʃtiːtiːpˈiː ɛɡzˈampəl dˈɒt kˈɒm nˈaʊ",
        57658,
        0x8a25_f928_c7b9_99d3,
    ),
];

#[test]
fn the_url_scheme_matches_its_list_entry_like_c() {
    if !std::path::Path::new("espeak-ng-data/en_dict").exists() {
        eprintln!("[SKIP] no data");
        return;
    }
    let cases = CASES.map(|(lang, ssml, input, x, ipa, samples, hash)| {
        let options = ["-v", lang]
            .into_iter()
            .chain(ssml.then_some("-m"))
            .collect();
        (options, input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&["-D"], &[]), cases);
}
