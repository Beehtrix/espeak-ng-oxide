//! A voice selected by name must read the `intonation` keyword of the voice file the data
//! directory holds for it, and an SSML `<voice>` switch must drop the intonation group that
//! `espeak_SetParameter(espeakINTONATION)` set for the previous voice, as C's `DoVoiceChange`
//! does. The fixtures come from the repository's own data directory, so an `ESPEAK_DATA_PATH`
//! pointing at a different installation cannot change what is asserted.

mod repo_data;

use espeak_ng::{EspeakNg, Parameter};

fn engine() -> Option<EspeakNg> {
    repo_data::load(|dir| EspeakNg::with_data_dir("en", dir))
}

fn pt_engine() -> Option<EspeakNg> {
    repo_data::load(|dir| EspeakNg::with_data_dir("pt", dir))
}

/// Samples `Hello world` yields after `group` is set and, when given, the markup is spoken first.
fn rendered_after(group: i32, markup: Option<&str>) -> Option<usize> {
    let mut e = engine()?;
    e.set_parameter(Parameter::Intonation, group);
    if let Some(text) = markup {
        e.set_markup(true);
        e.synth(text).expect("synthesize the markup");
    }
    Some(e.synth("Hello world").expect("synthesize").0.len())
}

#[test]
fn a_voice_selected_by_name_reads_its_files_intonation() {
    let Some(e) = pt_engine() else {
        return;
    };
    assert_eq!(e.voice_tone_flags(), Some(2));
}

#[test]
fn selecting_a_voice_by_name_after_another_reads_its_files_intonation() {
    let Some(mut e) = engine() else {
        return;
    };
    assert_eq!(e.voice_tone_flags(), None, "en has no `intonation` line");
    e.set_voice("pt");
    assert_eq!(e.voice_tone_flags(), Some(2));
}

#[test]
fn a_markup_voice_switch_drops_the_group_set_for_the_previous_voice() {
    let switch = "<voice name=\"pt\">Olá</voice>";
    let (Some(no_group), Some(grouped)) = (rendered_after(0, None), rendered_after(2, None)) else {
        return;
    };
    assert_ne!(
        grouped, no_group,
        "group 2 must change plain synthesis, else the next assertion proves nothing"
    );
    let (Some(without_group_after_switch), Some(group_after_switch)) = (
        rendered_after(0, Some(switch)),
        rendered_after(2, Some(switch)),
    ) else {
        return;
    };
    assert_eq!(
        group_after_switch, without_group_after_switch,
        "a `<voice>` switch replaces the translator, so the group set for en is gone"
    );
}
