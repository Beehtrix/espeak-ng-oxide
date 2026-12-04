use super::reader_rows::{assert_reader_rows_tuned, Row};

/// [`assert_reader_rows_tuned`] with the voice's own options.
pub fn assert_reader_rows(rows: &[Row<'_>]) {
    assert_reader_rows_tuned(rows, |_| {}, |_| {});
}
