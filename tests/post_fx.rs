// tests/post_fx.rs
//
// Post-synthesis libsonic tempo/pitch scaling on the engine
// (`EspeakNg::with_post_tempo` / `with_post_pitch`).  The default (factors 1.0)
// must be byte-identical to no post-processing.  Skips when `espeak-ng-data` is absent.

mod repo_data;

use espeak_ng::EspeakNg;

fn engine() -> Option<EspeakNg> {
    repo_data::load(|dir| EspeakNg::builder().voice("en").data_dir(dir).build())
}

#[test]
fn default_post_fx_is_byte_identical() {
    let Some(e) = engine() else { return };
    let base = e.synth("hello there world").expect("synth").0;
    // Explicit 1.0 factors must equal the default (no post-processing).
    let same = engine()
        .unwrap()
        .with_post_tempo(1.0)
        .with_post_pitch(1.0)
        .synth("hello there world")
        .expect("synth")
        .0;
    assert_eq!(
        base, same,
        "1.0 tempo/pitch must be byte-identical to default"
    );
}

#[test]
fn post_tempo_shortens_audio() {
    let Some(e) = engine() else { return };
    let base = e.synth("hello there world").expect("synth").0;
    let fast = engine()
        .unwrap()
        .with_post_tempo(1.6)
        .synth("hello there world")
        .expect("synth")
        .0;
    assert!(
        fast.len() < base.len(),
        "faster tempo → shorter: {} vs {}",
        fast.len(),
        base.len()
    );
    let ratio = fast.len() as f64 / base.len() as f64;
    assert!(
        (0.40..0.85).contains(&ratio),
        "unexpected length ratio {ratio:.2}"
    );
}

#[test]
fn post_pitch_preserves_length_and_alters_audio() {
    let Some(e) = engine() else { return };
    let base = e.synth("hello there world").expect("synth").0;
    let shifted = engine()
        .unwrap()
        .with_post_pitch(1.4)
        .synth("hello there world")
        .expect("synth")
        .0;
    let drift = shifted.len().abs_diff(base.len()) as f64 / base.len() as f64;
    assert!(drift < 0.01, "pitch shift changed duration by {drift:.4}");
    assert_ne!(shifted, base, "pitch shift must change the audio");
}
