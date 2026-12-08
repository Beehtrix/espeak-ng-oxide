// Two limits on C's repeat count for one-character words (`LookupDict2`, `LookupDictList`):
// cmn and yue store `FLAG_TEXTMODE` inverted (`langopts.textmode`), so their `*_emoji` entries
// are replacement texts, which are translated again and never limited; and `phonemes_repeat` is
// a `char[20]`, so a reading of 20 bytes or more never equals the stored copy and is never
// limited (uk `\` is `ob'ERnEna||kos'a||R'Iska`).
// Expected values come from `espeak-ng -v <voice> -q -x|--ipa <text>`, `-w out.wav` (sample count
// and FNV-1a 64 hash of the PCM bytes) and the C library's word and end events, C f0fb11a8.

mod repo_data;

#[path = "common/reading_cases.rs"]
mod reading_cases;

use reading_cases::{assert_events, assert_text, assert_wav, EventCase, TextCase, WavCase};

const TEXT_CASES: &[TextCase] = &[
    (
        "uk",
        "\\ \\ \\ \\ \\",
        "ob'ERnEna kos'a R'Iska ob'ERnEna kos'a R'Iska ob'ERnEna kos'a R'Iska ob'ERnEna kos'a R'Iska ob'ERnEna kos'a R'Iska",
        "obˈɛrnɛna kosˈa rˈɪska obˈɛrnɛna kosˈa rˈɪska obˈɛrnɛna kosˈa rˈɪska obˈɛrnɛna kosˈa rˈɪska obˈɛrnɛna kosˈa rˈɪska",
    ),
    ("uk", "€ € € € €", "j'EBRo j'EBRo j'EBRo j'EBRo j'EBRo", "jˈɛβro jˈɛβro jˈɛβro jˈɛβro jˈɛβro"),
    (
        "uk",
        "™ ™ ™ ™ ™",
        "t[oRh'oBEl^na m'aRka t[oRh'oBEl^na m'aRka t[oRh'oBEl^na m'aRka t[oRh'oBEl^na m'aRka t[oRh'oBEl^na m'aRka",
        "t̪orhˈoβɛʎna mˈarka t̪orhˈoβɛʎna mˈarka t̪orhˈoβɛʎna mˈarka t̪orhˈoβɛʎna mˈarka t̪orhˈoβɛʎna mˈarka",
    ),
    (
        "uk",
        "≠ ≠ ≠ ≠ ≠",
        "nER'i:Bn^i:st nER'i:Bn^i:st nER'i:Bn^i:st nER'i:Bn^i:st nER'i:Bn^i:st",
        "nɛrˈiːβɲiːst nɛrˈiːβɲiːst nɛrˈiːβɲiːst nɛrˈiːβɲiːst nɛrˈiːβɲiːst",
    ),
    (
        "cmn",
        "~ ~ ~ ~ ~",
        "(en)t'I55ld@55_| t'I55ld@55_| t'I55ld@55_| t'I55ld@55_| t'I55ld@55(cmn)_|",
        "(en)tˈɪ5ldə5 tˈɪ5ldə5 tˈɪ5ldə5 tˈɪ5ldə5 tˈɪ5ldə5(cmn)",
    ),
    (
        "yue",
        "\\ \\ \\ \\ \\",
        "(en)b'a1ksla1S_| b'a1ksla1S_| b'a1ksla1S_| b'a1ksla1S_| b'a1ksla1S(yue)_|",
        "(en)bˈa1ksla1ʃ bˈa1ksla1ʃ bˈa1ksla1ʃ bˈa1ksla1ʃ bˈa1ksla1ʃ(yue)",
    ),
    (
        "yue",
        "~ ~ ~ ~ ~",
        "(en)t'I1ld@1_| t'I1ld@1_| t'I1ld@1_| t'I1ld@1_| t'I1ld@1(yue)_|",
        "(en)tˈɪ1ldə1 tˈɪ1ldə1 tˈɪ1ldə1 tˈɪ1ldə1 tˈɪ1ldə1(yue)",
    ),
    (
        "yue",
        "© © © © © ©",
        "b'aa2n_| k'yu4n_| b'aa2n_| k'yu4n_| b'aa2n_| k'yu4n_| b'aa2n_| k'yu4n_| b'aa2n_| k'yu4n_| b'aa2n_| k'yu4n_|",
        "bˈaa2n kˈyu4n bˈaa2n kˈyu4n bˈaa2n kˈyu4n bˈaa2n kˈyu4n bˈaa2n kˈyu4n bˈaa2n kˈyu4n",
    ),
    (
        "yue",
        "€ € € € €",
        "N'au1_| l'o4_| N'au1_| l'o4_| N'au1_| l'o4_| N'au1_| l'o4_| N'au1_| l'o4_|",
        "ŋˈau1 lˈo4 ŋˈau1 lˈo4 ŋˈau1 lˈo4 ŋˈau1 lˈo4 ŋˈau1 lˈo4",
    ),
    (
        "yue",
        "™ ™ ™ ™ ™",
        "s'oeng1_| b'iu1_| s'oeng1_| b'iu1_| s'oeng1_| b'iu1_| s'oeng1_| b'iu1_| s'oeng1_| b'iu1_|",
        "sˈoenɡ1 bˈiu1 sˈoenɡ1 bˈiu1 sˈoenɡ1 bˈiu1 sˈoenɡ1 bˈiu1 sˈoenɡ1 bˈiu1",
    ),
];

const WAV_CASES: &[WavCase] = &[
    ("uk", "\\ \\ \\ \\ \\", 341338, 0x08e4cf0f05dff592),
    ("uk", "€ € € € €", 118148, 0x80fb9a2738c703e9),
    ("uk", "™ ™ ™ ™ ™", 308580, 0xac3193b81eddef9d),
    ("uk", "≠ ≠ ≠ ≠ ≠", 206818, 0x6f9f8420c656dd9b),
    ("yue", "\\ \\ \\ \\ \\", 131344, 0xcbcae4f4d091e3a7),
    ("yue", "~ ~ ~ ~ ~", 90820, 0x0ad86a4ecc8f6711),
    ("yue", "€ € € € €", 95666, 0x61a3f2aaa0fb9a85),
    ("yue", "™ ™ ™ ™ ™", 109110, 0xa69cbe3153229b83),
    ("yue", "≠ ≠ ≠ ≠ ≠", 238744, 0xd37bcda32b13700a),
];

const EVENT_CASES: &[EventCase] = &[
    (
        "uk",
        "€ € € € €",
        "1:1:1:num=1 1:3:1:num=2 1:5:1:num=3 1:7:1:num=4 1:9:1:num=5 5:9:0:num=1 samples=59074",
    ),
    (
        "yue",
        "€ € € € €",
        "1:1:1:num=1 1:2:1:num=2 1:3:1:num=3 1:4:1:num=4 1:5:1:num=5 1:6:1:num=6 1:7:1:num=7 1:8:1:num=8 1:9:1:num=9 1:10:1:num=10 5:9:0:num=1 samples=47833",
    ),
];

#[test]
fn phonemes_match_c() {
    assert_text(TEXT_CASES);
}

#[test]
fn audio_matches_c() {
    assert_wav(WAV_CASES);
}

#[test]
fn events_match_c() {
    assert_events(EVENT_CASES);
}
