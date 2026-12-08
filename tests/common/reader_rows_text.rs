use espeak_ng::Translator;

use super::reader_rows::{assert_reader_rows_tuned, Row};

/// [`assert_reader_rows_tuned`] for rows with only `x` and `ipa`, whose options `set` makes.
///
/// # Panics
/// When a row has `wav` or `events`, which `set` cannot reach.
pub fn assert_reader_rows_with(rows: &[Row<'_>], set: impl Fn(&mut Translator)) {
    let text_only = rows
        .iter()
        .all(|row| row.wav.is_none() && row.events.is_none());
    assert!(
        text_only,
        "wav and events rows need assert_reader_rows_tuned"
    );
    assert_reader_rows_tuned(rows, set, |_| {});
}
