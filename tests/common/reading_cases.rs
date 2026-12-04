// Separate tables of phoneme, audio and event expectations measured from C.

use std::path::Path;

use espeak_ng::{EspeakNg, EventKind};

#[path = "c_text.rs"]
pub mod c_text;
#[path = "fnv.rs"]
mod fnv;
#[path = "wav.rs"]
mod wav;

use c_text::text;
use fnv::fnv1a;

/// (voice, input, `-x`, `--ipa`)
pub type TextCase = (&'static str, &'static str, &'static str, &'static str);
/// (voice, input, PCM bytes, PCM hash)
pub type WavCase = (&'static str, &'static str, usize, u64);
/// (voice, input, word and end events, then the sample total)
pub type EventCase = (&'static str, &'static str, &'static str);

pub fn assert_text(cases: &[TextCase]) {
    for &(voice, input, x, ipa) in cases {
        assert_eq!(
            text(&["-v", voice, "-q", "-x"], input),
            x,
            "{voice} -x {input:?}"
        );
        assert_eq!(
            text(&["-v", voice, "-q", "--ipa"], input),
            ipa,
            "{voice} --ipa {input:?}"
        );
    }
}

pub fn assert_wav(cases: &[WavCase]) {
    for &(voice, input, len, hash) in cases {
        let got = wav::wav_samples(&["-v", voice], &["--", input]);
        assert_eq!(
            (got.len(), fnv1a(&got)),
            (len, hash),
            "{voice} wav {input:?}"
        );
    }
}

pub fn assert_events(cases: &[EventCase]) {
    for &(voice, input, expected) in cases {
        let got = events(voice, input).unwrap_or_else(|| panic!("no events for {voice} {input:?}"));
        assert_eq!(got, expected, "{voice} events {input:?}");
    }
}

/// Word (type 1) and end (type 5) events as `type:position:length:num=N`, then `samples=N`.
fn events(voice: &str, input: &str) -> Option<String> {
    let dir = Path::new("espeak-ng-data");
    if !dir.join("phontab").exists() {
        return None;
    }
    let e = EspeakNg::builder()
        .voice(voice)
        .data_dir(dir)
        .build()
        .ok()?;
    let (pcm, _rate, events) = e.synth_with_events(input).ok()?;
    let mut parts: Vec<String> = events
        .iter()
        .filter_map(|ev| match ev.kind {
            EventKind::Word(n) => Some(format!("1:{}:{}:num={n}", ev.text_position, ev.length)),
            EventKind::End(n) => Some(format!("5:{}:{}:num={n}", ev.text_position, ev.length)),
            _ => None,
        })
        .collect();
    parts.push(format!("samples={}", pcm.len()));
    Some(parts.join(" "))
}
