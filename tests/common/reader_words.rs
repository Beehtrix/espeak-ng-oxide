use std::path::Path;

use espeak_ng::translate::start::StartAt;
use espeak_ng::{EspeakNg, EventKind};

#[path = "../repo_data/mod.rs"]
mod repo_data;

/// Whether the checkout has the data these tests read.
pub fn has_data() -> bool {
    repo_data::load(|dir| std::fs::metadata(dir.join("en_dict"))).is_some()
}

/// The position and length of every word event.
pub fn words(voice: &str, punct: Option<&str>, input: &str) -> Vec<(u32, u32)> {
    let data = Path::new("espeak-ng-data");
    let mut engine = EspeakNg::builder()
        .voice(voice)
        .data_dir(data)
        .build()
        .expect("engine");
    engine.set_punctuation_list(punct.map(|list| list.chars().collect()));
    let synthesis = engine
        .synth_clauses_from(input, &StartAt::Character(0), None)
        .expect("synth");
    synthesis
        .events
        .iter()
        .filter(|ev| matches!(ev.kind, EventKind::Word(_)))
        .map(|ev| (ev.text_position, ev.length))
        .collect()
}
