// Checked numeric conversions in synthesis (Klatt, wavegen, sample playback, tempo) must keep C's output.
// Expected values: `espeak-ng <options> -q -x|--ipa <text>` and `-w out.wav` (sample count
// and FNV-1a 64 hash of the PCM bytes), C f0fb11a8.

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

const CASES: [Case; 16] = [
    (
        &["-v", "en+klatt"],
        "Hello world, this is a test.",
        "h@l'oU w'3:ld\nDIs Iz a# t'Est",
        "həlˈəʊ wˈɜːld\nðɪs ɪz ɐ tˈɛst",
        41740,
        0xe3f80cc3186e086c,
    ),
    (
        &["-v", "en+klatt4"],
        "Numbers 21 and 101 are read aloud.",
        "n'Vmb3z tw'Enti w'0n_:_: and w'0nh'VndrI2d@n w'0n A@ r'Ed a#l'aUd",
        "nˈʌmbəz twˈɛnti wˈɒn and wˈɒnhˈʌndɹɪdən wˈɒn ɑː ɹˈɛd ɐlˈaʊd",
        70955,
        0xb3a1e98cd1fa59f2,
    ),
    (
        &["-v", "en+m3"],
        "The quick brown fox jumps.",
        "D@ kw'Ik br'aUn f'0ks dZ'Vmps",
        "ðə kwˈɪk bɹˈaʊn fˈɒks dʒˈʌmps",
        40812,
        0x5c89ddef64bcdb30,
    ),
    (
        &["-v", "en+croak"],
        "A low rough voice speaks.",
        "a# l'oU r'Vf v'OIs sp'i:ks",
        "ɐ lˈəʊ ɹˈʌf vˈɔɪs spˈiːks",
        33182,
        0xb72a230cf24356a2,
    ),
    (
        &["-v", "en+robosoft"],
        "Soft robot speech.",
        "s'0ft r'oUb0t sp'i:tS",
        "sˈɒft ɹˈəʊbɒt spˈiːtʃ",
        27122,
        0xc84f698d76ab22e5,
    ),
    (
        &["-v", "en+Storm"],
        "A storm is coming.",
        "a# st'o@m Iz k'VmI2N",
        "ɐ stˈɔːm ɪz kˈʌmɪŋ",
        27486,
        0x346be5c6138d233c,
    ),
    (
        &["-v", "en", "-s", "80"],
        "Slow speech for careful listeners.",
        "sl'oU sp'i:tS fO@ k'e@f@L l'Is@n3z",
        "slˈəʊ spˈiːtʃ fɔː kˈeəfəl lˈɪsənəz",
        97191,
        0x6b4b26d96eaa4dcb,
    ),
    (
        &["-v", "en", "-s", "350"],
        "Fast speech for quick listeners.",
        "f'aast sp'i:tS fO@ kw'Ik l'Is@n3z",
        "fˈast spˈiːtʃ fɔː kwˈɪk lˈɪsənəz",
        20792,
        0x2f6dd7e87171bef6,
    ),
    (
        &["-v", "en", "-p", "10"],
        "Very low pitch.",
        "v'Eri l'oU p'ItS",
        "vˈɛɹi lˈəʊ pˈɪtʃ",
        23574,
        0x5dc5f5f1d28559d3,
    ),
    (
        &["-v", "en", "-p", "99"],
        "Very high pitch.",
        "v'Eri h'aI p'ItS",
        "vˈɛɹi hˈaɪ pˈɪtʃ",
        24143,
        0x8437948dfb603b1e,
    ),
    (
        &["-v", "en", "-a", "200"],
        "Loud words.",
        "l'aUd w'3:dz",
        "lˈaʊd wˈɜːdz",
        22685,
        0x75ed646803abb0f4,
    ),
    (
        &["-v", "en", "-g", "15"],
        "Wide gaps between words.",
        "w'aId_ g'aps_ bI2tw,i:n_ w'3:dz_",
        "wˈaɪd ɡˈaps bɪtwˌiːn wˈɜːdz",
        54493,
        0x5b82d2d35c1a968f,
    ),
    (
        &["-v", "de+klatt3", "-s", "120"],
        "Guten Morgen, wie geht es dir?",
        "g'u:t@n m'Org@n\nvi: g'e:t _|Es d'i:r",
        "ɡˈuːtən mˈɔɾɡən\nviː ɡˈeːt ɛs dˈiːɾ",
        64008,
        0xb4563bbc1d43afa8,
    ),
    (
        &["-v", "fr+m2", "-p", "30"],
        "Bonjour, comment allez-vous aujourd'hui?",
        "bO~Z'ur\nkOm,A~ al'evuz2 oZurdy'i",
        "bɔ̃ʒˈuʁ\nkɔmˌɑ̃ alˈevuz oʒuʁdyˈi",
        43767,
        0x33f429e7556e2807,
    ),
    (
        &["-m", "-v", "en"],
        "<speak>Say <prosody rate=\"slow\" pitch=\"low\">this slowly</prosody> now.</speak>",
        "s'eI DIs sl'oUli n'aU",
        "sˈeɪ ðɪs slˈəʊli nˈaʊ",
        34979,
        0x6858e865e0290b0c,
    ),
    (
        &["-m", "-v", "en+klatt2"],
        "<speak>A <emphasis>strong</emphasis> word <break time=\"200ms\"/> after a pause.</speak>",
        "a#_! str'0N w'3:d\n'aaft3r- a# p'O:z",
        "ɐ stɹˈɒŋ wˈɜːd\nˈaftəɹ ɐ pˈɔːz",
        47862,
        0xa2299efb4d924464,
    ),
];

#[test]
fn synthesis_speaks_as_c_after_checked_casts() {
    let cases = CASES.map(|(options, input, x, ipa, samples, hash)| {
        (options.to_vec(), input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
