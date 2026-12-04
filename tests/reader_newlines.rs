#[path = "common/reader_rows.rs"]
mod reader_rows;
#[path = "common/reader_rows_default.rs"]
mod reader_rows_default;
#[path = "common/reader_rows_text.rs"]
mod reader_rows_text;

use espeak_ng::Parameter;
use reader_rows::{assert_reader_rows_tuned, Row};
use reader_rows_default::assert_reader_rows;
use reader_rows_text::assert_reader_rows_with;

const PARAGRAPHS: &str = "Hello\n\nworld";

#[test]
fn reader_path_prints_a_line_per_paragraph() {
    assert_reader_rows(&[Row {
        voice: "en",
        input: PARAGRAPHS,
        x: Some("h@l'oU\nw'3:ld\n"),
        ..Row::default()
    }]);
}

#[test]
fn reader_path_speaks_paragraphs_as_c_does() {
    assert_reader_rows(&[Row {
        voice: "en",
        input: PARAGRAPHS,
        ipa: Some("həlˈəʊ\nwˈɜːld\n"),
        wav: Some((72994, 0xa60d_daec_94d0_d837)),
        events: Some(0x6fe9_9baa_7b5d_b848),
        ..Row::default()
    }]);
}

#[test]
fn translator_options_reach_the_text_fields() {
    let row = Row {
        voice: "en",
        input: PARAGRAPHS,
        x: Some("h_@_l_'oU\nw_'3:_l_d\n"),
        ..Row::default()
    };
    assert_reader_rows_with(&[row], |translator| {
        translator.options.ipa_separator = Some('_')
    });
}

#[test]
fn engine_options_reach_the_audio() {
    let row = Row {
        voice: "en",
        input: PARAGRAPHS,
        wav: Some((30378, 0x550c_b894_cd03_3031)),
        ..Row::default()
    };
    assert_reader_rows_tuned(
        &[row],
        |_| {},
        |engine| engine.set_parameter(Parameter::Rate, 300),
    );
}

#[test]
#[should_panic(expected = "no rows to check")]
fn an_empty_table_is_rejected() {
    assert_reader_rows(&[]);
}

#[test]
#[should_panic(expected = "a row has no field to check")]
fn a_row_without_fields_is_rejected() {
    assert_reader_rows(&[Row {
        voice: "en",
        input: PARAGRAPHS,
        ..Row::default()
    }]);
}

#[test]
#[should_panic(expected = r#"en -x "Hello\n\nworld": C "h@l'oU w'3:ld\n", got "h@l'oU\nw'3:ld\n""#)]
fn a_wrong_expectation_shows_both_values() {
    assert_reader_rows(&[Row {
        voice: "en",
        input: PARAGRAPHS,
        x: Some("h@l'oU w'3:ld\n"),
        ..Row::default()
    }]);
}
