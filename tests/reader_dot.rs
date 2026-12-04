//! Where C `ReadClause` ends a clause at a dot, on the clause reader path.

#[path = "common/reader_rows.rs"]
mod reader_rows;
#[path = "common/reader_rows_default.rs"]
mod reader_rows_default;

use reader_rows::Row;
use reader_rows_default::assert_reader_rows;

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
fn a_dot_before_a_lower_case_word_ends_the_clause_where_the_language_says_so() {
    check(&[
        (
            "ka",
            "მან თქვა . მერე წავიდა.",
            "mˈan tʰkʰvˈa\nmˈere tsˈavida\n",
            "m'an t#k#v'a\nm'ere ts'avida\n",
        ),
        (
            "ka",
            "მან თქვა. მერე წავიდა.",
            "mˈan tʰkʰvˈa\nmˈere tsˈavida\n",
            "m'an t#k#v'a\nm'ere ts'avida\n",
        ),
        (
            "mto",
            "mi sa . ta ko.",
            "ˈm̩i sˈa\ntˈa kˈo\n",
            "'mi s'a\nt'a k'o\n",
        ),
        (
            "mto",
            "mi sa. ta ko.",
            "ˈm̩i sˈa\ntˈa kˈo\n",
            "'mi s'a\nt'a k'o\n",
        ),
        (
            "xex",
            "mi sa . ta ko.",
            "mˈi sa\ntˈa ko\n",
            "m'i sa\nt'a ko\n",
        ),
        (
            "xex",
            "mi sa ta. ko ta",
            "mi sa tˈa\nkˈo ta\n",
            "mi sa t'a\nk'o ta\n",
        ),
    ]);
}

#[test]
fn a_clause_mark_run_after_a_dot_collapses_to_its_first_mark() {
    check(&[
        ("xex", "one.… two", "ˈoːnɛ\ntwˈoː\n", "_!'o:nE\ntw'o:\n"),
        ("xex", "one.– two", "ˈoːnɛ\ntwˈoː\n", "_!'o:nE\ntw'o:\n"),
        (
            "mto",
            "one.… two",
            "oˈn̩e\ntʰ ˌuβe dˈoβle ˈo\n",
            "o'ne\nt# ,uBe d'oBle 'o\n",
        ),
        (
            "ka",
            "one.– two",
            "(en)wˈɒn(ka)\n(en)tˈuː(ka)\n",
            "(en)w'0n(ka)\n(en)t'u:(ka)\n",
        ),
    ]);
}

#[test]
fn a_dot_ends_each_of_three_georgian_letter_clauses() {
    check(&[
        ("ka", "ჱ, ჭ. ს?", "hˈe\ncˈə\nsˈə\n", "h'e\nc'@\ns'@\n"),
        ("ka", "პ, ო. ს?", "pˈə\nˈo\nsˈə\n", "p'@\n'o\ns'@\n"),
    ]);
}
