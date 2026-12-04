//! Single words and phoneme input that end the text, on the clause reader path.

#[path = "common/reader_rows.rs"]
mod reader_rows;
#[path = "common/reader_rows_default.rs"]
mod reader_rows_default;
#[path = "common/reader_rows_text.rs"]
mod reader_rows_text;

use std::path::Path;

use espeak_ng::translate::readclause::ReaderCarry;
use espeak_ng::translate::ssml_driver::SsmlSettings;
use espeak_ng::translate::start::Reading;
use espeak_ng::{PhonemeTrace, Translator};
use reader_rows::Row;
use reader_rows_default::assert_reader_rows;
use reader_rows_text::assert_reader_rows_with;

/// One input with the C output it must match.
type Case = (&'static str, &'static str, &'static str, &'static str);

fn check(cases: &[Case]) {
    let rows: Vec<Row<'_>> = cases
        .iter()
        .map(|&(voice, input, ipa, x)| Row {
            voice,
            input,
            ipa: Some(ipa),
            x: Some(x),
            ..Row::default()
        })
        .collect();
    assert_reader_rows(&rows);
}

#[test]
fn a_malayalam_chillu_alone_keeps_its_devoiced_ending() {
    check(&[
        ("ml", "ൿ", "ˈik\n", "_'ik\n"),
        ("ml", "കൎ", "ˈik\n", "_'ik\n"),
    ]);
}

#[test]
fn a_spelled_text_mode_letter_adds_its_rules_reading() {
    check(&[
        ("xex", "dd", "dˌoːdinddˈoːdind\n", "d,o:dindd'o:dind\n"),
        ("xex", "kk", "kˌuːkankkˈuːkank\n", "k,u:kankk'u:kank\n"),
    ]);
}

/// C `LookupLetter`: an entry that is replacement text is not the letter's phonemes.
#[test]
fn a_spelled_hanzi_does_not_read_its_replacement_text_as_phonemes() {
    let translator = Translator::new("cmn", Some(Path::new("espeak-ng-data"))).expect("translator");
    let reading = Reading {
        ssml: true,
        start: None,
    };
    let spelled = |c: &str| {
        let input = format!(r#"<say-as interpret-as="characters">{c}</say-as>"#);
        let doc = translator
            .translate_message(&input, SsmlSettings::default(), reading, &|_| None, None)
            .expect("translate");
        doc.mnemonic_lines(translator.options.ipa_separator, translator.options.ipa_tie)
            .expect("-x")
            .join("\n")
    };
    assert_eq!(
        (spelled("中").trim(), spelled("好").trim()),
        ("ts.'ong55_!_|", "X'Au214_!_|")
    );
}

#[test]
fn translate_next_clause_reads_past_a_colon_in_phoneme_input() {
    let mut translator =
        Translator::new("de", Some(Path::new("espeak-ng-data"))).expect("translator");
    translator.set_phoneme_input(true);
    let format = PhonemeTrace {
        ipa: false,
        separator: None,
        tie: None,
    };
    let step = translator
        .translate_next_clause("[[ma::]] b", ReaderCarry::default(), format)
        .expect("clause");
    assert_eq!((step.phonemes.trim(), step.consumed), ("ma: b'e:", 11));
}

#[test]
fn phoneme_input_keeps_its_lengtheners() {
    let row = |input, ipa, x| Row {
        voice: "de",
        input,
        ipa: Some(ipa),
        x: Some(x),
        ..Row::default()
    };
    let rows = [
        row("[[ma::]]", "mˈaː\n", "m'a:\n"),
        row("[[m::a]]", "mːˈa\n", "m:'a\n"),
    ];
    assert_reader_rows_with(&rows, |translator| translator.set_phoneme_input(true));
}
