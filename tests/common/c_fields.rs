// One input compared with C in up to four fields.

use std::path::Path;

use espeak_ng::{EspeakNg, EventKind};

#[path = "c_text.rs"]
mod c_text;
#[path = "fnv.rs"]
mod fnv;
#[path = "wav.rs"]
mod wav;

use c_text::text;
use fnv::fnv1a;

/// The C result of each field; `None` leaves the field unchecked.
pub struct Expected<'a> {
    pub x: Option<&'a str>,
    pub ipa: Option<&'a str>,
    /// PCM byte count and FNV-1a 64 hash.
    pub wav: Option<(usize, u64)>,
    /// FNV-1a 64 hash of the transcript lines `ev <pos> <len> <ms> <sample> <type> num=<n>`
    /// and `samples=<n>`.
    pub events: Option<u64>,
}

/// The names of the fields that differ from `want`; `args` are the CLI options before `-q` or `-w`.
pub fn differing_fields(args: &[&str], voice: &str, input: &str, want: &Expected<'_>) -> Vec<&'static str> {
    let quiet = |flag| text(&[args, &["-q", flag]].concat(), input);
    let audio = || {
        let bytes = wav::wav_samples(args, &["--", input]);
        (bytes.len(), fnv1a(&bytes))
    };
    let checks = [
        ("-x", want.x.map(|x| quiet("-x") == x)),
        ("--ipa", want.ipa.map(|ipa| quiet("--ipa") == ipa)),
        ("wav", want.wav.map(|wav| audio() == wav)),
        ("events", want.events.map(|hash| transcript_hash(voice, input) == hash)),
    ];
    checks.into_iter().filter(|&(_, same)| same == Some(false)).map(|(field, _)| field).collect()
}

fn transcript_hash(voice: &str, input: &str) -> u64 {
    let engine = EspeakNg::builder().voice(voice).data_dir(Path::new("espeak-ng-data")).build().expect("engine");
    let (samples, _rate, events) = engine.synth_with_events(input).expect("synth");
    let mut out = String::new();
    for ev in &events {
        let kind = match &ev.kind {
            EventKind::Word(n) => format!("1 num={n}"),
            EventKind::Sentence(n) => format!("2 num={n}"),
            EventKind::End(n) => format!("5 num={n}"),
            _ => continue,
        };
        out.push_str(&format!("ev {} {} {} {} {kind}\n", ev.text_position, ev.length, ev.audio_position_ms, ev.sample));
    }
    out.push_str(&format!("samples={}\n", samples.len()));
    fnv1a(out.as_bytes())
}
