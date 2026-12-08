// tests/streaming_texts_events.rs
//
// `synth_streaming_texts_with_events` reports each `<mark>` under its own name, one
// `MsgTerminated` on the final chunk, and a `SampleRate` event only once per voice change.

use espeak_ng::engine::{EventKind, SynthEvent};
use espeak_ng::EspeakNg;
use std::path::Path;

fn engine() -> EspeakNg {
    EspeakNg::builder()
        .voice("en")
        .data_dir(Path::new("espeak-ng-data"))
        .build()
        .expect("engine")
}

fn collect(engine: &EspeakNg, texts: &[&str]) -> (Vec<bool>, Vec<SynthEvent>) {
    let mut finals = Vec::new();
    let mut events = Vec::new();
    engine
        .synth_streaming_texts_with_events(texts, |_, fin, ev| {
            finals.push(fin);
            events.extend_from_slice(ev);
            false
        })
        .expect("synth");
    (finals, events)
}

fn kinds(events: &[SynthEvent], pick: fn(&EventKind) -> Option<&str>) -> Vec<&str> {
    events.iter().filter_map(|e| pick(&e.kind)).collect()
}

fn mark(kind: &EventKind) -> Option<&str> {
    match kind {
        EventKind::Mark(name) => Some(name),
        _ => None,
    }
}

#[test]
fn markup_texts_keep_each_documents_mark_names() {
    let mut e = engine();
    e.set_markup(true);
    let (_, events) = collect(
        &e,
        &[
            "<speak>one <mark name=\"first\"/> two</speak>",
            "<speak>three <mark name=\"second\"/> four</speak>",
        ],
    );
    assert_eq!(kinds(&events, mark), ["first", "second"]);
}

#[test]
fn one_by_one_texts_end_with_a_single_terminated_event_on_the_final_chunk() {
    let e = engine().with_post_tempo(1.5);
    let (finals, events) = collect(&e, &["One.", "Two."]);
    let terminated = events
        .iter()
        .filter(|ev| matches!(ev.kind, EventKind::MsgTerminated))
        .count();
    assert_eq!(terminated, 1);
    let last = events.last().expect("events");
    assert!(matches!(last.kind, EventKind::MsgTerminated));
    assert_eq!((last.sample, last.audio_position_ms), (0, 0));
    assert_eq!(finals.iter().filter(|&&f| f).count(), 1);
}

#[test]
fn sample_rate_event_comes_once_per_voice_change() {
    let e = engine();
    let rate_events = |events: &[SynthEvent]| {
        events
            .iter()
            .filter(|ev| matches!(ev.kind, EventKind::SampleRate(_)))
            .count()
    };
    let (_, first) = collect(&e, &["One."]);
    let (_, second) = collect(&e, &["Two."]);
    assert_eq!((rate_events(&first), rate_events(&second)), (1, 0));
}
