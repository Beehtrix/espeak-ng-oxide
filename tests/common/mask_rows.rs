// Table rows that name the fields to compare with C in a bit mask.

use std::path::Path;

#[path = "c_fields.rs"]
mod c_fields;

use c_fields::{differing_fields, Expected};

pub const X: u8 = 1;
pub const IPA: u8 = 2;
pub const WAV: u8 = 4;
pub const EVENTS: u8 = 8;
pub const ALL: u8 = X | IPA | WAV | EVENTS;

/// (voice, input, `-x`, `--ipa`, PCM bytes, PCM hash, transcript hash, fields to check)
pub type Row = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    usize,
    u64,
    u64,
    u8,
);

fn differences(row: &Row, checked: u8) -> Vec<String> {
    let &(voice, input, x, ipa, bytes, hash, events, _) = row;
    let on = |field: u8| checked & field != 0;
    let want = Expected {
        x: on(X).then_some(x),
        ipa: on(IPA).then_some(ipa),
        wav: on(WAV).then_some((bytes, hash)),
        events: on(EVENTS).then_some(events),
    };
    let differing = differing_fields(&["-v", voice], voice, input, &want);
    differing
        .into_iter()
        .map(|field| format!("{voice} {field} {input:?}"))
        .collect()
}

/// Panics with every checked field that differs; `checked` picks the fields of a row.
pub fn assert_rows(rows: &[Row], checked: impl Fn(&Row) -> u8) {
    if !Path::new("espeak-ng-data/en_dict").exists() {
        eprintln!("[SKIP] no data");
        return;
    }
    let bad: Vec<String> = rows
        .iter()
        .flat_map(|row| differences(row, checked(row)))
        .collect();
    assert!(bad.is_empty(), "differs from C:\n{}", bad.join("\n"));
}
