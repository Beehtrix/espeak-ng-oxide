// Table rows of plain or SSML input compared with C; events only where the row asks.

use std::path::Path;

#[path = "c_fields.rs"]
mod c_fields;

use c_fields::{differing_fields, Expected};

/// (voice, input, SSML, `-x`, `--ipa`, PCM bytes, PCM hash, transcript hash, check events)
pub type Row = (
    &'static str,
    &'static str,
    bool,
    &'static str,
    &'static str,
    usize,
    u64,
    u64,
    bool,
);

fn differences(row: &Row, known: impl Fn(&str, &str, &str) -> bool) -> Vec<String> {
    let &(voice, input, ssml, x, ipa, bytes, hash, events, check_events) = row;
    let args: &[&str] = if ssml {
        &["-v", voice, "-m"]
    } else {
        &["-v", voice]
    };
    let want = Expected {
        x: Some(x),
        ipa: Some(ipa),
        wav: Some((bytes, hash)),
        events: check_events.then_some(events),
    };
    differing_fields(args, voice, input, &want)
        .into_iter()
        .filter(|&field| !known(voice, input, field))
        .map(|field| format!("{voice} {field} {input:?}"))
        .collect()
}

/// Panics with every differing field that `known(voice, input, field)` does not excuse.
pub fn assert_rows(rows: &[Row], known: impl Fn(&str, &str, &str) -> bool) {
    if !Path::new("espeak-ng-data/en_dict").exists() {
        eprintln!("[SKIP] no data");
        return;
    }
    let bad: Vec<String> = rows
        .iter()
        .flat_map(|row| differences(row, &known))
        .collect();
    assert!(bad.is_empty(), "differs from C:\n{}", bad.join("\n"));
}
