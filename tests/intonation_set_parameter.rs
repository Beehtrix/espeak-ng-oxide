//! `espeak_SetParameter(espeakINTONATION)` and the `intonation` keyword of voice files must
//! change synthesis like C: both write one `option_tone_flags`.
//!
//! Expected sample counts are from espeak-ng 1.52.0 through its C API, with
//! `espeak_ng_SetRandSeed(1)`, no `espeakENDPAUSE` and a fresh process per row.

use espeak_ng::{EspeakNg, Parameter};

const HELLO: &str = "Hello world. How are you today?";
const CAPS: &str = "This is VERY IMPORTANT news for everyone here.";

enum Op {
    Voice(&'static str),
    Intonation(i32),
    /// `espeak_ng_SetVoiceByFile` with an English voice file that has `intonation 2`.
    File,
}

/// An English voice file with `intonation 2`, removed when dropped.
struct VoiceFile(std::path::PathBuf);

impl VoiceFile {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("espeak_oxide_intonation_{}", std::process::id()));
        std::fs::write(&path, "name test\nlanguage en\nintonation 2\n")
            .expect("write the voice file");
        VoiceFile(path)
    }
}

impl Drop for VoiceFile {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).ok();
    }
}

fn samples(ops: &[Op], text: &str) -> usize {
    let mut e = EspeakNg::new("en").expect("create the en engine");
    let (warm, _) = e.synth("x").expect("warm-up synthesis");
    assert!(!warm.is_empty(), "warm-up synthesis produced no samples");
    e.set_rand_seed(1);
    e.set_no_final_pause(true);
    e.set_markup(text.starts_with('<'));
    let mut files = Vec::new();
    for op in ops {
        match op {
            Op::Voice(v) => e.set_voice(v),
            Op::Intonation(v) => e.set_parameter(Parameter::Intonation, *v),
            Op::File => {
                let file = VoiceFile::new();
                let entry = espeak_ng::voices::load_voice_file(&file.0);
                assert!(entry.is_some(), "the voice file loads");
                e.set_voice_file(entry);
                files.push(file);
            }
        }
    }
    e.globals()
        .restore(&espeak_ng::synthesize::cgen::SynthGlobals::default());
    let n = e.synth(text).expect("synthesis").0.len();
    assert!(n > 0, "{text:?} produced no samples");
    n
}

#[test]
fn intonation_parameter_matches_c() {
    use Op::{File as F, Intonation as I, Voice as V};
    if !std::path::Path::new("espeak-ng-data/en_dict").exists() {
        eprintln!("[SKIP] espeak-ng-data/en_dict not found");
        return;
    }
    let rows: &[(&[Op], &str, usize)] = &[
        (&[], HELLO, 41509),
        (&[I(1)], HELLO, 41748),
        (&[I(2)], HELLO, 41659),
        // A zero low byte keeps the group the last value set.
        (&[I(2), I(0x100)], HELLO, 41659),
        (&[I(2), I(0)], HELLO, 41659),
        (&[I(0x200)], HELLO, 41717),
        // A voice selected later takes its own group; `de` has no `intonation`
        // keyword, so the tone flags stay.
        (&[I(3), V("de")], HELLO, 48325),
        (&[I(0x200), V("de")], HELLO, 47930),
        // `en+m5` has `intonation 2`, which also overwrites the tone flags.
        (&[I(1), V("en+m5")], HELLO, 41659),
        (&[I(0x200), V("en+m5")], HELLO, 41659),
        // 0x100 emphasizes words in capitals.
        (&[], CAPS, 55469),
        (&[I(0x100)], CAPS, 58502),
        (&[I(0x100), V("en+m5")], CAPS, 55377),
        (&[V("de"), I(0x100)], CAPS, 64538),
        // The flags `en+m5` loaded stay when `de`, which has no keyword, is selected next.
        (&[I(0x100), V("en+m5"), V("de")], CAPS, 63044),
        // A voice's own `intonation` reaches translation and outlives the voice.
        // `robosoft2` has `intonation -25`, which sets 0x100 and 0x200.
        (&[V("en+robosoft2")], CAPS, 48988),
        (&[V("en+robosoft2"), V("en")], CAPS, 58535),
        (&[V("en+robosoft2"), V("de")], CAPS, 64785),
        (&[V("en+robosoft2"), I(0)], CAPS, 47041),
        (&[I(0), V("en+robosoft2")], CAPS, 48988),
        // A voice file is a voice selection: it drops the group and overwrites the flags.
        (&[I(3), F], HELLO, 41659),
        (&[I(0x100), F], CAPS, 55377),
        // A voice selected inside the text: its keyword replaces the flags for what follows,
        // and a voice without one leaves them.
        (&[I(0x100)], "<voice xml:lang=\"pl\">tak</voice> This is VERY IMPORTANT news for everyone here.", 62257),
        (&[I(0x100)], "<voice name=\"en+m5\">tak</voice> This is VERY IMPORTANT news for everyone here.", 63905),
        (&[V("en+robosoft2")], "<voice name=\"en\">ok</voice> This is VERY IMPORTANT news for everyone here.", 54284),
        (&[V("en")], "<voice name=\"en+robosoft2\">tak</voice> This is VERY IMPORTANT news for everyone here.", 61303),
        (&[V("en+robosoft2")], "<voice name=\"pl\">tak</voice> This is VERY IMPORTANT news for everyone here.", 55553),
    ];
    for (ops, text, want) in rows {
        assert_eq!(
            samples(ops, text),
            *want,
            "{text:?} after {} ops",
            ops.len()
        );
    }
}

/// C's `espeak_GetParameter(espeakINTONATION, 1)` returns the last value set: 256 after
/// `espeak_SetParameter(espeakINTONATION, 256)` and a `<voice xml:lang="pl">` (`intonation 2`).
#[test]
fn restored_tone_flags_leave_the_parameter_value() {
    if !std::path::Path::new("espeak-ng-data/en_dict").exists() {
        eprintln!("[SKIP] espeak-ng-data/en_dict not found");
        return;
    }
    let mut e = EspeakNg::new("en").expect("create the en engine");
    e.set_parameter(Parameter::Intonation, 256);
    e.set_intonation_state(None, 2);
    assert_eq!(e.get_parameter(Parameter::Intonation), 256);
    let mut fresh = EspeakNg::new("en").expect("create the en engine");
    fresh.set_intonation_state(None, 2);
    assert_eq!(fresh.get_parameter(Parameter::Intonation), 0);
}

/// The samples of the last of `texts`, spoken one call after another on one engine.
fn last_of_calls(ops: &[Op], texts: &[&str]) -> usize {
    let mut e = EspeakNg::new("en").expect("create the en engine");
    e.set_rand_seed(1);
    e.set_no_final_pause(true);
    for op in ops {
        match op {
            Op::Voice(v) => e.set_voice(v),
            Op::Intonation(v) => e.set_parameter(Parameter::Intonation, *v),
            Op::File => unreachable!("no voice file in these rows"),
        }
    }
    e.globals()
        .restore(&espeak_ng::synthesize::cgen::SynthGlobals::default());
    let mut last = 0;
    for text in texts {
        e.set_markup(text.starts_with('<'));
        last = e.synth(text).expect("synthesis").0.len();
    }
    last
}

/// The `intonation` keyword of a voice selected inside the text of a call stays in
/// `option_tone_flags` for the calls after it.  Counts are of the second call, from espeak-ng
/// `f0fb11a8`.
#[test]
fn voice_in_the_text_leaves_its_intonation_flags_for_the_next_call() {
    use Op::{Intonation as I, Voice as V};
    if !std::path::Path::new("espeak-ng-data/en_dict").exists() {
        eprintln!("[SKIP] espeak-ng-data/en_dict not found");
        return;
    }
    let pl = "<voice xml:lang=\"pl\">tak</voice>";
    let m5 = "<voice name=\"en+m5\">tak</voice>";
    let robosoft = "<voice name=\"en+robosoft2\">tak</voice>";
    let en = "<voice name=\"en\">ok</voice>";
    let rows: &[(&[Op], &str, usize)] = &[
        (&[I(0x100)], pl, 55480),
        (&[I(0x100)], m5, 58499),
        (&[], robosoft, 55480),
        // `en` has no `intonation` keyword, so the flags `robosoft2` loaded stay.
        (&[V("en+robosoft2")], en, 48988),
    ];
    for (ops, tag, want) in rows {
        assert_eq!(last_of_calls(ops, &[tag, CAPS]), *want, "{tag:?}");
    }
}

/// The flags a call's `<voice>` left stay when a voice without an `intonation` keyword is
/// selected next (`en`), and reach the next input of one stream.  Counts from espeak-ng `f0fb11a8`.
#[test]
fn markup_voice_flags_survive_a_keyword_free_voice_and_the_next_streamed_input() {
    if !std::path::Path::new("espeak-ng-data/en_dict").exists() {
        eprintln!("[SKIP] espeak-ng-data/en_dict not found");
        return;
    }
    let pl = "<voice xml:lang=\"pl\">tak</voice>";
    let engine = || {
        let mut e = EspeakNg::new("en").expect("create the en engine");
        e.set_rand_seed(1);
        e.set_no_final_pause(true);
        e.set_parameter(Parameter::Intonation, 0x100);
        e.globals()
            .restore(&espeak_ng::synthesize::cgen::SynthGlobals::default());
        e
    };

    // `Intonation(256)`, the `pl` markup, `set_voice("en")`, then capitals.
    let mut e = engine();
    e.set_markup(true);
    e.synth(pl).expect("synthesis");
    e.set_voice("en");
    e.set_markup(false);
    assert_eq!(e.synth(CAPS).expect("synthesis").0.len(), 55480);

    // The same two inputs as one stream: 6931 + 55480, as two separate calls give.
    let mut e = engine();
    e.set_markup(true);
    let mut n = 0;
    e.synth_streaming_texts(&[pl, CAPS], |chunk, _| {
        n += chunk.len();
        false
    })
    .expect("synthesis");
    assert_eq!(n, 6931 + 55480);
}

/// A markup stream stopped in a later input keeps only the voices read up to the stop: the
/// second input's `pl` sets flags 2, so the next call has no capitals emphasis (58502 marks the
/// `en` group with caps emphasis, and 55480 the same text with flags 2).  C's exact count for a
/// stop depends on which 1324-sample callback buffer it lands on; this stream delivers whole
/// clauses, so the test pins the state, not a C sample count.
#[test]
fn a_stopped_markup_stream_keeps_the_later_inputs_voice() {
    if !std::path::Path::new("espeak-ng-data/en_dict").exists() {
        eprintln!("[SKIP] espeak-ng-data/en_dict not found");
        return;
    }
    let pl = "<voice xml:lang=\"pl\">tak</voice>";
    let mut e = EspeakNg::new("en").expect("create the en engine");
    e.set_rand_seed(1);
    e.set_no_final_pause(true);
    e.set_parameter(Parameter::Intonation, 0x100);
    e.globals()
        .restore(&espeak_ng::synthesize::cgen::SynthGlobals::default());
    e.set_markup(true);
    let mut calls = 0;
    e.synth_streaming_texts(&["Hello there.", pl], |_, _| {
        calls += 1;
        calls == 2
    })
    .expect("stream");
    e.set_markup(false);
    let after = e.synth(CAPS).expect("synthesis").0.len();
    assert!(
        (54_000..57_000).contains(&after),
        "no caps emphasis after the stopped stream, got {after}"
    );
}
