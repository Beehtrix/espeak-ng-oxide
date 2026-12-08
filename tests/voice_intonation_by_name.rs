//! A voice selected by name must read the `intonation` keyword of the voice file the data
//! directory holds for it — not only of a file passed to `set_voice_file`.

use espeak_ng::EspeakNg;

#[test]
fn a_voice_selected_by_name_reads_its_files_intonation() {
    let engine = EspeakNg::new("pt").expect("create the pt engine");
    assert_eq!(engine.voice_tone_flags(), Some(2));
}

#[test]
fn selecting_a_voice_by_name_after_another_reads_its_files_intonation() {
    let mut engine = EspeakNg::new("en").expect("create the en engine");
    assert_eq!(
        engine.voice_tone_flags(),
        None,
        "en has no `intonation` line"
    );
    engine.set_voice("pt");
    assert_eq!(engine.voice_tone_flags(), Some(2));
}
