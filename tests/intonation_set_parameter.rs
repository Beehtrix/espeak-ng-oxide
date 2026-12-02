//! `espeak_SetParameter(espeakINTONATION)` must change synthesis like C.
//!
//! Absolute PCM still differs from C, but the sample-count deltas from an
//! unset intonation match espeak-ng 1.52.0 (`espeak_ng_SetRandSeed(1)`, voice
//! `en`, text below): tone 1 → +239, tone 2 → +150.

use espeak_ng::{EspeakNg, Parameter};

const TEXT: &str = "Hello world. How are you today?";
const C_DELTA_1: isize = 239;
const C_DELTA_2: isize = 150;

fn samples(tone: Option<i32>) -> Option<usize> {
    let mut e = EspeakNg::new("en").ok()?;
    if e.synth("x").map(|(s, _)| s.is_empty()).unwrap_or(true) {
        return None;
    }
    e.set_rand_seed(1);
    if let Some(t) = tone {
        e.set_parameter(Parameter::Intonation, t);
    }
    e.globals().restore(&espeak_ng::synthesize::cgen::SynthGlobals::default());
    Some(e.synth(TEXT).expect("synth").0.len())
}

#[test]
fn intonation_parameter_matches_c_sample_deltas() {
    let Some(base) = samples(None) else {
        eprintln!("[SKIP] synthesis unavailable");
        return;
    };
    let t1 = samples(Some(1)).unwrap() as isize;
    let t2 = samples(Some(2)).unwrap() as isize;
    let base = base as isize;
    assert_ne!(t1, t2, "intonation 1 and 2 must change the audio");
    assert_eq!(t1 - base, C_DELTA_1, "intonation=1 delta vs C");
    assert_eq!(t2 - base, C_DELTA_2, "intonation=2 delta vs C");
}
