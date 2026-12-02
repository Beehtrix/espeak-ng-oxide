//! `espeak_SetParameter(espeakINTONATION)` must change synthesis like C.
//!
//! Expected sample counts are from espeak-ng 1.52.0 through its C API, with
//! `espeak_ng_SetRandSeed(1)`, no `espeakENDPAUSE` and a fresh process per row.

use espeak_ng::{EspeakNg, Parameter};

const HELLO: &str = "Hello world. How are you today?";
const CAPS: &str = "This is VERY IMPORTANT news for everyone here.";

enum Op {
    Voice(&'static str),
    Intonation(i32),
}

fn samples(ops: &[Op], text: &str) -> Option<usize> {
    let mut e = EspeakNg::new("en").ok()?;
    if e.synth("x").map(|(s, _)| s.is_empty()).unwrap_or(true) {
        return None;
    }
    e.set_rand_seed(1);
    e.set_no_final_pause(true);
    for op in ops {
        match op {
            Op::Voice(v) => e.set_voice(v),
            Op::Intonation(v) => e.set_parameter(Parameter::Intonation, *v),
        }
    }
    e.globals()
        .restore(&espeak_ng::synthesize::cgen::SynthGlobals::default());
    Some(e.synth(text).expect("synth").0.len())
}

#[test]
fn intonation_parameter_matches_c() {
    use Op::{Intonation as I, Voice as V};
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
    ];
    for (ops, text, want) in rows {
        let Some(got) = samples(ops, text) else {
            eprintln!("[SKIP] synthesis unavailable");
            return;
        };
        assert_eq!(got, *want, "{text:?} after {} ops", ops.len());
    }
}
