//! Rows compared with C on the clause reader path.

use std::path::Path;

use espeak_ng::translate::ssml_driver::SsmlSettings;
use espeak_ng::translate::start::{Reading, StartAt};
use espeak_ng::{EspeakNg, Translator};

#[path = "fnv.rs"]
mod fnv;
#[path = "transcript.rs"]
mod transcript;

use fnv::fnv1a;
use transcript::transcript;

const DATA_DIR: &str = "espeak-ng-data";

/// One input and the C result of each field; `None` leaves the field unchecked.
#[derive(Default)]
pub struct Row<'a> {
    pub voice: &'a str,
    pub input: &'a str,
    /// The whole `-x` standard output.
    pub x: Option<&'a str>,
    /// The whole `--ipa` standard output.
    pub ipa: Option<&'a str>,
    /// PCM byte count and FNV-1a 64 hash.
    pub wav: Option<(usize, u64)>,
    /// FNV-1a 64 hash of the event transcript.
    pub events: Option<u64>,
}

impl Row<'_> {
    fn checks_a_field(&self) -> bool {
        self.x.is_some() || self.ipa.is_some() || self.wav.is_some() || self.events.is_some()
    }
}

/// A differing field, what C gave and what the port gave.
type Difference = (&'static str, String, String);

/// Panics with every field that differs from C. `set` changes the translator behind `x` and
/// `ipa`; `tune` changes the engine behind `wav` and `events`.
///
/// # Panics
/// Also when `rows` is empty or a row has no field to check.
pub fn assert_reader_rows_tuned(
    rows: &[Row<'_>],
    set: impl Fn(&mut Translator),
    tune: impl Fn(&mut EspeakNg),
) {
    assert!(!rows.is_empty(), "no rows to check");
    assert!(
        rows.iter().all(Row::checks_a_field),
        "a row has no field to check"
    );
    let bad: Vec<String> = rows
        .iter()
        .flat_map(|row| {
            let differences = text_differences(row, &set)
                .into_iter()
                .chain(audio_differences(row, &tune));
            differences.map(|(field, want, got)| {
                format!("{} {field} {:?}: C {want}, got {got}", row.voice, row.input)
            })
        })
        .collect();
    assert!(bad.is_empty(), "differs from C:\n{}", bad.join("\n"));
}

fn differing(
    field: &'static str,
    want: Option<String>,
    got: impl FnOnce() -> String,
) -> Option<Difference> {
    let want = want?;
    let got = got();
    (got != want).then_some((field, want, got))
}

fn stdout(lines: Vec<String>) -> String {
    format!(
        "{:?}",
        lines
            .into_iter()
            .map(|line| line + "\n")
            .collect::<String>()
    )
}

fn text_differences(row: &Row<'_>, set: &impl Fn(&mut Translator)) -> Vec<Difference> {
    let mut translator = Translator::new(row.voice, Some(Path::new(DATA_DIR))).expect("translator");
    set(&mut translator);
    let reading = Reading {
        ssml: false,
        start: None,
    };
    let doc = translator
        .translate_message(row.input, SsmlSettings::default(), reading, &|_| None, None)
        .expect("translate");
    let (sep, tie) = (translator.options.ipa_separator, translator.options.ipa_tie);
    let x = differing("-x", row.x.map(|x| format!("{x:?}")), || {
        stdout(doc.mnemonic_lines(sep, tie).expect("-x"))
    });
    let ipa = differing("--ipa", row.ipa.map(|ipa| format!("{ipa:?}")), || {
        stdout(doc.ipa_lines(false).expect("ipa"))
    });
    x.into_iter().chain(ipa).collect()
}

fn show_wav((bytes, hash): (usize, u64)) -> String {
    format!("({bytes}, {hash:#018x})")
}

fn show_hash(hash: u64) -> String {
    format!("{hash:#018x}")
}

fn audio_differences(row: &Row<'_>, tune: &impl Fn(&mut EspeakNg)) -> Vec<Difference> {
    if row.wav.is_none() && row.events.is_none() {
        return Vec::new();
    }
    let mut engine = EspeakNg::builder()
        .voice(row.voice)
        .data_dir(Path::new(DATA_DIR))
        .build()
        .expect("engine");
    tune(&mut engine);
    let synthesis = engine
        .synth_clauses_from(row.input, &StartAt::Character(0), None)
        .expect("synth");
    let pcm: Vec<u8> = synthesis
        .chunks
        .iter()
        .flatten()
        .flat_map(|sample| sample.to_le_bytes())
        .collect();
    let wav = differing("wav", row.wav.map(show_wav), || {
        show_wav((pcm.len(), fnv1a(&pcm)))
    });
    let events = differing("events", row.events.map(show_hash), || {
        show_hash(transcript(&synthesis.events, pcm.len() / 2))
    });
    wav.into_iter().chain(events).collect()
}
