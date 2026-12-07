use std::path::PathBuf;

use espeak_ng::mbrola::MbrolaTable;
use espeak_ng::synthesize::intonation::{calc_pitches, Syllable};
use espeak_ng::synthesize::tempo::change_tempo;
use espeak_ng::{EspeakNg, Parameter, PhonemeData, Synthesizer, Translator, VoiceParams};

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("espeak-ng-data")
}

fn english() -> espeak_ng::Result<EspeakNg> {
    EspeakNg::builder()
        .voice("en")
        .data_dir(&data_dir())
        .build()
}

#[test]
fn a_relative_parameter_saturates() -> espeak_ng::Result<()> {
    let mut engine = english()?;
    engine.set_parameter(Parameter::WordGap, i32::MAX);

    engine.set_parameter_relative(Parameter::WordGap, 1);

    assert_eq!(engine.get_parameter(Parameter::WordGap), i32::MAX);
    Ok(())
}

#[test]
fn a_huge_word_gap_does_not_panic() -> espeak_ng::Result<()> {
    let mut engine = english()?;
    engine.set_parameter(Parameter::WordGap, i32::MAX);

    let result = engine.synth("one two");

    assert!(result.map_or(true, |(pcm, _)| !pcm.is_empty()));
    Ok(())
}

#[test]
fn a_long_mbrola_line_is_cut_before_the_character_it_would_split() {
    let line = format!("0 a NULL 0 b{}é", " ".repeat(26));

    let table = MbrolaTable::compile(&line);

    assert_eq!(table.entries.len(), 1);
}

#[test]
fn a_huge_relative_embedded_rate_does_not_panic() -> espeak_ng::Result<()> {
    let dir = data_dir();
    let phdata = PhonemeData::load(&dir)?;
    let codes =
        Translator::new("en", Some(&dir))?.translate_to_codes("one \x01+2147483647S two")?;

    let pcm = Synthesizer::new(VoiceParams::default()).synthesize_codes(&codes, &phdata)?;

    assert!(!pcm.is_empty());
    Ok(())
}

#[test]
fn any_syllable_stress_gets_a_pitch() {
    for clause_type in 0..5 {
        let mut syllables: Vec<Syllable> = (0..=u8::MAX).map(Syllable::new).collect();

        calc_pitches(&mut syllables, clause_type, None);

        assert_eq!(syllables.len(), 256);
    }
}

#[test]
fn a_sample_rate_outside_the_supported_range_is_an_error() {
    let pcm = vec![100i16; 64];

    assert!(change_tempo(&pcm, 2.0, 64).is_err());
    assert!(change_tempo(&pcm, 2.0, 0).is_err());
}

#[test]
fn a_near_zero_speed_does_not_panic() {
    let pcm = vec![100i16; 4000];

    let out = change_tempo(&pcm, 1e-300, 22_050).expect("22.05 kHz is supported");

    assert!(out.len() >= pcm.len());
}
