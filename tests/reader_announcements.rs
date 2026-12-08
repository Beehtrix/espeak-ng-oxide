// `--punct` and `--capitals` announcements on the clause reader path, compared with C
// `AnnouncePunctuation` and `ReadClause`.

#[path = "common/reader_rows.rs"]
mod reader_rows;

use reader_rows::{assert_reader_rows_tuned, Row};

fn ipa(voice: &'static str, input: &'static str, ipa: &'static str) -> Row<'static> {
    Row {
        voice,
        input,
        ipa: Some(ipa),
        ..Row::default()
    }
}

fn all_punctuation(rows: &[Row<'_>]) {
    assert_reader_rows_tuned(rows, |t| t.options.punct = Some(Vec::new()), |_| {});
}

fn listed(row: Row<'_>, list: &[char]) {
    assert_reader_rows_tuned(&[row], |t| t.options.punct = Some(list.to_vec()), |_| {});
}

#[test]
fn a_capital_is_announced_once() {
    let row = ipa(
        "en",
        "Apple",
        "k\u{2cc}ap\u{259}t\u{259}l \u{2c8}ap\u{259}l\n",
    );
    assert_reader_rows_tuned(&[row], |t| t.options.capitals = 2, |_| {});
}

#[test]
fn a_name_from_english_is_read_when_the_language_has_none() {
    all_punctuation(&[
        ipa(
            "fa",
            " ~\u{1}B, \u{1}B! \u{2026}\n\n",
            "(en)t\u{2c8}\u{26a}ld\u{259}(fa)\n",
        ),
        ipa("is", "~", "(en)t\u{2c8}\u{26a}ld\u{259}(is)\n"),
        ipa(
            "ro",
            "\u{b7}",
            "(en)m\u{2c8}\u{26a}d\u{259}ld\u{2cc}\u{252}t(ro)\n",
        ),
    ]);
}

#[test]
fn a_mark_with_no_name_in_any_language_is_silent() {
    all_punctuation(&[Row {
        voice: "da",
        input: "\u{ff09} ja",
        x: Some("j'?&\n"),
        ipa: Some("j\u{2c8}a\n"),
        ..Row::default()
    }]);
}

// C marks phoneme input as listed in the dictionary, so an announced name, which the reader
// writes as phoneme input, keeps its unstressed vowels.
#[test]
fn an_announced_name_keeps_its_unstressed_vowels() {
    let x = |input, x| Row {
        voice: "pt",
        input,
        x: Some(x),
        ..Row::default()
    };
    listed(x(")", "f,ES&pa*'eINtezy\n"), &[')']);
    assert_reader_rows_tuned(
        &[x("[[pa*]] [[ta'o]]", "pa* ta'o\n")],
        |t| t.set_phoneme_input(true),
        |_| {},
    );
}

// C `EncodePhonemes`: no mnemonic starts with `(`, so one ends the word's phonemes.
#[test]
fn a_parenthesis_ends_its_phoneme_word() {
    assert_reader_rows_tuned(
        &[Row {
            voice: "en",
            input: "[[h@(l'oU w'3:ld]]",
            x: Some("h@ w'3:ld\n"),
            ..Row::default()
        }],
        |t| t.set_phoneme_input(true),
        |_| {},
    );
}

#[test]
fn an_announced_mark_is_not_read_again() {
    all_punctuation(&[
        Row {
            voice: "pl",
            input: "\"",
            x: Some("tsudz'yswuf\n"),
            ..Row::default()
        },
        ipa(
            "lt",
            "\"",
            "t\u{2b2}\u{2c8}ie\u{282}o\u{282}oskab\u{2c8}\u{28a}tees\n",
        ),
    ]);
}

#[test]
fn a_listed_hyphen_is_announced_once() {
    let row = ipa(
        "hr",
        ">[-\t]\u{2013}\u{60c}+",
        "ts\u{2c8}r\u{329}t\u{2c8}its\u{e6} pl\u{2c8}us\n",
    );
    listed(row, &['-']);
}
