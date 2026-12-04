use espeak_ng::{EventKind, SynthEvent};

use super::fnv::fnv1a;

/// FNV-1a 64 hash of the word, sentence and end events and the sample count, one line each.
pub fn transcript(events: &[SynthEvent], samples: usize) -> u64 {
    let mut out = String::new();
    for ev in events {
        let kind = match &ev.kind {
            EventKind::Word(n) => format!("1 num={n}"),
            EventKind::Sentence(n) => format!("2 num={n}"),
            EventKind::End(n) => format!("5 num={n}"),
            _ => continue,
        };
        out.push_str(&format!(
            "ev {} {} {} {} {kind}\n",
            ev.text_position, ev.length, ev.audio_position_ms, ev.sample
        ));
    }
    out.push_str(&format!("samples={samples}\n"));
    fnv1a(out.as_bytes())
}
