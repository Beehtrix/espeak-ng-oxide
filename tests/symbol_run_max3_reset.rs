// The `$max3` repeat count starts again at every word that is a run of symbols (the lookup of
// the whole run clears it) and at every clause (`phonemes_repeat_count`).
// Expected values come from `espeak-ng -v <voice> -q -x|--ipa <text>` and
// `espeak-ng -v <voice> -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
// C f0fb11a8.

#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (voice, input, `-x`, `--ipa`, PCM bytes, PCM hash)
type Case = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    usize,
    u64,
);

const CASES: [Case; 12] = [
    (
        "en",
        "## ## ##",
        "h'aShaS h'aShaS h'aShaS",
        "hˈaʃhaʃ hˈaʃhaʃ hˈaʃhaʃ",
        81708,
        0xe02113896422fe6c,
    ),
    (
        "en",
        "## ## ## ##",
        "h'aShaS h'aShaS h'aShaS h'aShaS",
        "hˈaʃhaʃ hˈaʃhaʃ hˈaʃhaʃ hˈaʃhaʃ",
        102960,
        0x57579751aec93d07,
    ),
    (
        "en",
        "a ##. ## b",
        "a# h'aShaS\nh'aShaS b'i:",
        "ɐ hˈaʃhaʃ\nhˈaʃhaʃ bˈiː",
        89296,
        0xf172a312688ad974,
    ),
    (
        "en",
        "a ##. ## ## b",
        "a# h'aShaS\nh'aShaS h'aShaS b'i:",
        "ɐ hˈaʃhaʃ\nhˈaʃhaʃ hˈaʃhaʃ bˈiː",
        111232,
        0x2ee7167413d6652e,
    ),
    (
        "fr",
        "a ++ x ++ ++ b",
        "a plyspl'ys _!'iks plyspl'ys plyspl'ys b'e",
        "a plysplˈys ˈiks plysplˈys plysplˈys bˈe",
        101666,
        0x7ae067aef04f3c96,
    ),
    (
        "en",
        "==== ====",
        "_:'i:kw@Lz_:_:,i:kw@Lz_:_:,i:kw@Lz_: _:'i:kw@Lz_:_:,i:kw@Lz_:_:,i:kw@Lz_:",
        "ˈiːkwəlzˌiːkwəlzˌiːkwəlz ˈiːkwəlzˌiːkwəlzˌiːkwəlz",
        155444,
        0x0aac_b4ba_485b_ad9d,
    ),
    (
        "en",
        "## # ## #",
        "h'aShaS h'aS h'aShaS h'aS",
        "hˈaʃhaʃ hˈaʃ hˈaʃhaʃ hˈaʃ",
        84162,
        0x2be212d02bbe3af3,
    ),
    (
        "en",
        "a ++ ++ b",
        "a# pl'Vspl'Vs pl'Vspl'Vs b'i:",
        "ɐ plˈʌsplˈʌs plˈʌsplˈʌs bˈiː",
        73732,
        0xd780638fb14db73f,
    ),
    (
        "en",
        "a // // b",
        "a# sl'aSslaS sl'aSslaS b'i:",
        "ɐ slˈaʃslaʃ slˈaʃslaʃ bˈiː",
        80086,
        0x8eac2625c8cab283,
    ),
    (
        "en",
        "a ~ ~ ~ ~. ~ ~ ~ ~ b",
        "a# t'Ild@ t'Ild@ t'Ild@\nt'Ild@ t'Ild@ t'Ild@ b'i:",
        "ɐ tˈɪldə tˈɪldə tˈɪldə\ntˈɪldə tˈɪldə tˈɪldə bˈiː",
        137614,
        0x5c78_f851_8482_8799,
    ),
    (
        "en",
        "a ~ ~ ~ ~ ? ~ ~ ~ ~ b",
        "a# t'Ild@ t'Ild@ t'Ild@\nt'Ild@ t'Ild@ t'Ild@ b'i:",
        "ɐ tˈɪldə tˈɪldə tˈɪldə\ntˈɪldə tˈɪldə tˈɪldə bˈiː",
        137606,
        0x0770_fcaa_4c13_fe7f,
    ),
    (
        "en",
        "a ~~~~ ~~~~ b",
        "a# t'Ild@t,Ild@t,Ild@ t'Ild@t,Ild@t,Ild@ b'i:",
        "ɐ tˈɪldətˌɪldətˌɪldə tˈɪldətˌɪldətˌɪldə bˈiː",
        113816,
        0x6d74_3539_7313_161a,
    ),
];

#[test]
fn symbol_runs_and_clauses_start_the_repeat_count_again() {
    let cases = CASES.map(|(voice, input, x, ipa, bytes, hash)| {
        (vec!["-v", voice], input, (x, ipa, bytes, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
