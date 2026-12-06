// tests/french_numbers.rs
//
// Number forms per language. Every expected string is the `--ipa` output of
// C espeak-ng f0fb11a8.
// Skips only when the repository's data directory is absent.

mod repo_data;

use espeak_ng::Translator;

fn tr(lang: &str) -> Option<Translator> {
    repo_data::load(|dir| Translator::new(lang, Some(dir)))
}

fn assert_reads(lang: &str, cases: &[(&str, &str)]) {
    let Some(t) = tr(lang) else {
        return;
    };
    for (input, want) in cases {
        assert_eq!(t.text_to_ipa(input).unwrap(), *want, "{lang} {input}");
    }
}

#[test]
fn ordinal_zero_reads_zeroth() {
    assert_reads(
        "en",
        &[
            ("0th", "zˈiəɹəʊθ"),
            ("1st", "fˈɜːst"),
            ("1000000th", "wˈɒn mˈɪliən θ"),
        ],
    );
}

#[test]
fn german_and_russian_omit_one_before_hundred_thousand() {
    assert_reads(
        "de",
        &[
            ("100", "ˈaɪnhˈʊndɜt"),
            ("1000", "ˈaɪn tˈaʊzənt"),
            ("200", "tsvˈaɪhˈʊndɜt"),
        ],
    );
    assert_reads("ru", &[("100", "stˈo")]);
    assert_reads("it", &[("100", "tʃˈɛnto")]);
    assert_reads("tr", &[("100", "jˈyz"), ("1000", "bˈin")]);
    assert_reads("hu", &[("100", "sˈaːz"), ("1000", " ˈɛzɛr")]);
    assert_reads("sk", &[("100", "stˈo")]);
    assert_reads("hr", &[("100", "stˈo")]);
    assert_reads("sr", &[("100", "stˈɔ")]);
    assert_reads("mk", &[("100", "stˈo"), ("1000", "ˈiljadˌi")]);
}

#[test]
fn round_thousands_use_thousand_not_hundreds() {
    assert_reads(
        "fr",
        &[
            ("2000", "dø mˈil"),
            ("3000", "tʁwa mˈil"),
            ("5000", "sɛ̃k mˈil"),
            ("9000", "nœf mˈil"),
            ("1900", "mil nœfsˈɑ̃"),
        ],
    );
    assert_reads(
        "en",
        &[
            ("2000", "tˈuː θˈaʊzənd"),
            ("5000", "fˈaɪv θˈaʊzənd"),
            ("1000", "wˈɒn θˈaʊzənd"),
            ("1900", "nˈaɪntiːnhˈʌndɹɪd"),
        ],
    );
    assert_reads("de", &[("2000", "tsvˈaɪ tˈaʊzənt")]);
}

#[test]
fn french_letter_suffix_ordinals() {
    let Some(t) = tr("fr") else {
        return;
    };
    let ipa = |s: &str| t.text_to_ipa(s).unwrap();
    // Only the dictionary's own forms (1er, 1ère) read as the ordinal word.
    assert_eq!(ipa("1er"), ipa("premier"));
    assert_eq!(ipa("1ère"), ipa("première"));
    assert_eq!(ipa("le 1er janvier"), ipa("le premier janvier"));
    assert_reads("fr", &[("2e", "dˈø ˈə"), ("3,5", "tʁwa viʁɡyl sˈɛ̃k")]);
}

#[test]
fn italian_irregular_ordinals() {
    // 1º…10º are irregular (primo…decimo).
    assert_reads(
        "it",
        &[
            ("1º", "prˈimo"),
            ("2º", "sekˈondo"),
            ("3º", "tˈɛrtso"),
            ("4º", "kwˈaːrto"),
            ("5º", "kwˈinto"),
            ("6º", "sˈɛsto"),
            ("7º", "sˈɛtːimo"),
            ("8º", "otːˈavo"),
            ("9º", "nˈono"),
            ("10º", "dˈɛtʃimo"),
            ("1ª", "prˈima"),
            ("3ª", "tˈɛrtsa"),
            ("11º", "ʊnditʃˈɛzimo"),
        ],
    );
}

#[test]
fn compositional_teens_compose_from_ten_prefix() {
    assert_reads(
        "tr",
        &[
            ("15", "ˌonbˈɛʃ"),
            ("11", "ˈonbir"),
            ("19", "ˌondˈokuz"),
            ("2015", "icˈi bˈin ˌonbˈɛʃ"),
        ],
    );
    assert_reads("hu", &[("11", "tˈizɛnɛɟ")]);
    assert_reads("en", &[("15", "fˈɪftiːn")]);
    assert_reads("de", &[("15", "fˈʏnftseːn")]);
}

#[test]
fn comma_decimal_reads_fraction_digit_by_digit() {
    assert_reads(
        "pl",
        &[
            ("3,14", "tʃˈɨ pʃɛtɕˈinɛk tʃtɛrnˈaɕtɕɛ"),
            ("3 14", "tʃˈɨ tʃtɛrnˈaɕtɕɛ"),
        ],
    );
    assert_reads(
        "ro",
        &[
            ("3,14", "trˈeɪ vˈirɡulə pˈaɪsprezˌetʃe"),
            ("3 14", "trˈeɪ pˈaɪsprezˌetʃe"),
        ],
    );
    assert_reads(
        "ca",
        &[("3,14", "tɾˈɛs kˌomə kətˌorzə"), ("3 14", "tɾˈɛs kətˈorzə")],
    );
    assert_reads(
        "cs",
        &[
            ("3,14", "tr̝̊ˌi tʃaːrka tʃtˈr̩naːtst"),
            ("3 14", "tr̝̊ˈi tʃtˈr̩naːtst"),
        ],
    );
}

#[test]
fn space_grouped_thousands_compose() {
    assert_reads(
        "fr",
        &[
            ("1 000", "mˈil"),
            ("12 000", "duz mˈil"),
            ("1 234 567", "œ̃ miljˈɔ̃ døsɑ̃ tʁɑ̃tkatʁ mˈil sɛ̃ksɑ̃ swasɑ̃tsˈɛt"),
            ("12 34", "dˈuz tʁɑ̃tkˈatʁ"),
            ("1000", "mˈil"),
            ("1234", "mil døsɑ̃ tʁɑ̃tkˈatʁ"),
            ("1 234,56", "mˈil døsɑ̃ tʁɑ̃tkatʁ viʁɡyl sɛ̃kɑ̃tsˈis"),
            (
                "1 234 567,89",
                "œ̃ miljˈɔ̃ døsɑ̃ tʁɑ̃tkatʁ mˈil sɛ̃ksɑ̃ swasɑ̃tsɛt viʁɡyl katʁəvɛ̃nˈœf",
            ),
            (
                "1234567,89",
                "œ̃ miljˈɔ̃ døsɑ̃ tʁɑ̃tkatʁ mˈil sɛ̃ksɑ̃ swasɑ̃tsɛt viʁɡyl katʁəvɛ̃nˈœf",
            ),
            ("12 34,5", "dˈuz tʁɑ̃tkatʁ viʁɡyl sˈɛ̃k"),
        ],
    );
    assert_reads("fi", &[("1 000", "tˈuhat")]);
    // English keeps a space as a separator.
    assert_reads("en", &[("1 000", "wˈɒn zˈiəɹəʊzˈiəɹəʊ zˈiəɹəʊ")]);
}

#[test]
fn french_vigesimal_70s_and_90s() {
    assert_reads(
        "fr",
        &[
            ("60", "swasˈɑ̃t"),
            ("70", "swasɑ̃tdˈis"),
            ("72", "swasɑ̃tdˈuz"),
            ("79", "swasɑ̃tdiznˈœf"),
            ("80", "katʁəvˈɛ̃"),
            ("90", "katʁəvɛ̃dˈis"),
            ("92", "katʁəvɛ̃dˈuz"),
            ("99", "katʁəvɛ̃diznˈœf"),
            ("1999", "mil nœfsɑ̃ katʁəvɛ̃diznˈœf"),
        ],
    );
}
