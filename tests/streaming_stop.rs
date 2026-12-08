// A stream whose callback returns `true` renders no further clause, so the engine carries the
// state `settle_after_stop` leaves for the clause it stopped on.

use std::path::Path;

use espeak_ng::phoneme::PhonemeData;
use espeak_ng::synthesize::cgen::SynthGlobals;
use espeak_ng::synthesize::{Synthesizer, VoiceParams};
use espeak_ng::translate::{select_phoneme_table, Translator};
use espeak_ng::EspeakNg;

const MULTI: &str = "One. Two, three? Four five six! Seven.";

fn engine() -> EspeakNg {
    EspeakNg::with_data_dir("en", Path::new("espeak-ng-data")).expect("en engine")
}

fn reset(e: &EspeakNg) {
    e.globals().restore(&SynthGlobals::default());
}

/// What the engine says next, after `stop` left it a state.
fn next_utterance(e: &EspeakNg, stop: impl FnOnce(&EspeakNg)) -> Vec<i16> {
    reset(e);
    stop(e);
    e.synth("hello there").expect("synth").0
}

/// The carried state after settling on the whole of clause `clause`.
fn settled(e: &EspeakNg, clause: usize) -> Vec<i16> {
    next_utterance(e, |e| {
        e.settle_after_stop(MULTI, clause, None).expect("settle")
    })
}

/// A callback that stops on its `count`th chunk, which it must be the last to see.
fn stop_on(count: usize) -> impl FnMut() -> bool {
    let mut calls = 0;
    move || {
        calls += 1;
        assert!(calls <= count, "called again after stopping");
        calls == count
    }
}

#[test]
fn stopping_a_stream_with_events_renders_no_later_clause() {
    let e = engine();
    for clause in 0..2 {
        let stopped = next_utterance(&e, |e| {
            let mut stop = stop_on(clause + 1);
            e.synth_streaming_with_events(MULTI, |_, _, _| stop())
                .expect("stream");
        });
        assert!(
            stopped == settled(&e, clause),
            "state after stopping on clause {clause}"
        );
    }
}

#[test]
fn stopping_a_stream_of_texts_renders_no_later_clause() {
    let e = engine();
    for clause in 0..2 {
        let stopped = next_utterance(&e, |e| {
            let mut stop = stop_on(clause + 1);
            e.synth_streaming_texts(&[MULTI], |_, _| stop())
                .expect("stream");
        });
        assert!(
            stopped == settled(&e, clause),
            "state after stopping on clause {clause}"
        );
    }
}

#[test]
fn stopping_a_plain_stream_renders_no_later_clause() {
    let e = engine();
    for clause in 0..2 {
        let stopped = next_utterance(&e, |e| {
            let mut stop = stop_on(clause + 1);
            e.synth_streaming(MULTI, |_, _| stop()).expect("stream");
        });
        assert!(
            stopped == settled(&e, clause),
            "state after stopping on clause {clause}"
        );
    }
}

#[test]
fn a_stopped_code_stream_marks_only_the_words_it_rendered() {
    let dir = Path::new("espeak-ng-data");
    let translator = Translator::new("en", Some(dir)).expect("translator");
    let mut phdata = PhonemeData::load(dir).expect("phoneme data");
    select_phoneme_table(&mut phdata, dir, "en").expect("table");
    let codes = translator.translate_to_codes(MULTI).expect("codes");
    let params = VoiceParams {
        lang: "en".into(),
        data_dir: Some(dir.to_path_buf()),
        ..VoiceParams::default()
    };
    let mut first = 0;
    let (tail, words, _) = Synthesizer::new(params)
        .synthesize_codes_streaming_with_marks(&codes, &phdata, &mut |chunk, _| {
            first = chunk.len();
            true
        })
        .expect("stream");
    assert!(tail.is_empty());
    assert!(
        words.iter().all(|&mark| mark < first),
        "{words:?} past the {first} samples rendered"
    );
}
