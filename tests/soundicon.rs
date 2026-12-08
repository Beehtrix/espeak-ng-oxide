// tests/soundicon.rs
//
// End-to-end tests for sound-icon support: punctuation icons and SSML <audio>.
// Skips when `espeak-ng-data` is absent.

mod repo_data;

use std::collections::HashMap;

use espeak_ng::phoneme::PhonemeData;
use espeak_ng::synthesize::{Synthesizer, VoiceParams};
use espeak_ng::translate::ssml_driver::SsmlSettings;
use espeak_ng::translate::Translator;
use espeak_ng::EspeakNg;

/// The engine carries C's `phoneme_list` and wave-generator state from call to call, so each
/// render that is compared with another one starts from the same, empty, state.
fn reset(e: &EspeakNg) {
    e.globals()
        .restore(&espeak_ng::synthesize::cgen::SynthGlobals::default());
}

/// Build a minimal mono 16-bit PCM WAV at 22050 Hz.
fn make_wav(samples: &[i16]) -> Vec<u8> {
    let rate = 22_050u32;
    let data_len = samples.len() * 2;
    let mut w = Vec::new();
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    w.extend_from_slice(b"WAVE");
    w.extend_from_slice(b"fmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes()); // PCM
    w.extend_from_slice(&1u16.to_le_bytes()); // mono
    w.extend_from_slice(&rate.to_le_bytes());
    w.extend_from_slice(&(rate * 2).to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&(data_len as u32).to_le_bytes());
    for &s in samples {
        w.extend_from_slice(&s.to_le_bytes());
    }
    w
}

/// A distinctive 0.25 s tone as the icon audio.
fn write_icon(name: &str) -> std::path::PathBuf {
    let n = 22_050 / 4; // 0.25 s
    let tone: Vec<i16> = (0..n)
        .map(|i| ((i as f32 / 22_050.0 * 880.0 * std::f32::consts::TAU).sin() * 12_000.0) as i16)
        .collect();
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, make_wav(&tone)).unwrap();
    path
}

fn engine() -> Option<EspeakNg> {
    repo_data::load(|dir| EspeakNg::with_data_dir("en", dir))
}

const LONG_CLIP: usize = 4 << 20;

fn write_huge_icon(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("{}-{name}", std::process::id()));
    std::fs::write(&path, make_wav(&vec![1000i16; LONG_CLIP])).unwrap();
    path
}

#[test]
fn replaying_an_audio_tag_is_bounded() {
    let Some(mut eng) = engine() else { return };
    let icon = write_huge_icon("espeak_rs_it_replay_tag.wav");
    eng.set_markup(true);

    let text = format!("<audio src=\"{}\"/> ", icon.display()).repeat(12);
    let (pcm, _) = eng.synth(&text).expect("synth");

    assert!(pcm.len() > 8 * LONG_CLIP, "{}", pcm.len());
    assert!(pcm.len() < 9 * LONG_CLIP, "{}", pcm.len());
    let _ = std::fs::remove_file(&icon);
}

#[test]
fn streamed_markup_texts_share_the_bound() {
    let Some(mut eng) = engine() else { return };
    let icon = write_huge_icon("espeak_rs_it_replay_stream.wav");
    eng.set_markup(true);
    let tags = format!("<audio src=\"{}\"/> ", icon.display()).repeat(6);
    let mut heard = 0;

    eng.synth_streaming_texts(&[&tags, &tags], |chunk, _| {
        heard += chunk.len();
        false
    })
    .expect("stream");

    assert!(heard > 8 * LONG_CLIP, "{heard}");
    assert!(heard < 9 * LONG_CLIP, "{heard}");
    let _ = std::fs::remove_file(&icon);
}

#[test]
fn replaying_a_punctuation_icon_is_bounded() {
    let Some(mut eng) = engine() else { return };
    let icon = write_huge_icon("espeak_rs_it_replay_punct.wav");
    eng.add_soundicon('#', &icon).expect("register icon");

    let (pcm, _) = eng.synth(&"# ".repeat(12)).expect("synth");

    assert!(pcm.len() > 8 * LONG_CLIP, "{}", pcm.len());
    assert!(pcm.len() < 9 * LONG_CLIP, "{}", pcm.len());
    let _ = std::fs::remove_file(&icon);
}

#[test]
fn audio_tags_and_punctuation_icons_share_the_bound() {
    let Some(mut eng) = engine() else { return };
    let icon = write_huge_icon("espeak_rs_it_replay_mixed.wav");
    eng.add_soundicon('#', &icon).expect("register icon");
    eng.set_markup(true);

    let text = format!("<audio src=\"{}\"/> # ", icon.display()).repeat(6);
    let (pcm, _) = eng.synth(&text).expect("synth");

    assert!(pcm.len() > 8 * LONG_CLIP, "{}", pcm.len());
    assert!(pcm.len() < 9 * LONG_CLIP, "{}", pcm.len());
    let _ = std::fs::remove_file(&icon);
}

#[test]
fn spliced_pieces_share_one_read_limit() {
    let Some(mut eng) = engine() else { return };
    const CLIP: usize = 2 << 20;
    let dir = std::env::temp_dir();
    let junk = dir.join(format!("{}-junk.wav", std::process::id()));
    std::fs::File::create(&junk)
        .unwrap()
        .set_len(16 << 20)
        .unwrap();
    let good = dir.join(format!("{}-after-junk.wav", std::process::id()));
    std::fs::write(&good, make_wav(&vec![1000i16; CLIP])).unwrap();
    eng.add_soundicon('#', write_icon("espeak_rs_it_limit.wav"))
        .expect("register icon");
    eng.set_markup(true);
    let spoken = |junk_pieces: usize| {
        let text = format!(
            r#"{}<audio src="{}"/>"#,
            format!(r#"<audio src="{}"/> # "#, junk.display()).repeat(junk_pieces),
            good.display()
        );
        eng.synth(&text).expect("synth").0.len()
    };

    let (few, many) = (spoken(1), spoken(16));

    assert!(few > CLIP, "{few}");
    assert!(many < CLIP, "{many}");
    let _ = std::fs::remove_file(&junk);
    let _ = std::fs::remove_file(&good);
}

fn write_zeros(name: &str, len: u64) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("{}-{name}", std::process::id()));
    std::fs::File::create(&path).unwrap().set_len(len).unwrap();
    path
}

#[test]
fn a_clip_longer_than_the_read_allowance_left_renders_its_fallback() {
    let Some(mut eng) = engine() else { return };
    const FILE_LIMIT: u64 = 16 << 20;
    let clip = make_wav(&vec![1000i16; 22_050]);
    let full = write_zeros("espeak_rs_it_allow_full.wav", FILE_LIMIT);
    let fits = write_zeros(
        "espeak_rs_it_allow_fits.wav",
        FILE_LIMIT - clip.len() as u64,
    );
    let short = write_zeros(
        "espeak_rs_it_allow_short.wav",
        FILE_LIMIT - clip.len() as u64 + 2,
    );
    let good = std::env::temp_dir().join(format!("{}-allow-good.wav", std::process::id()));
    std::fs::write(&good, &clip).unwrap();
    let missing = good.with_extension("missing");
    eng.set_markup(true);
    let spoken = |last_junk: &std::path::Path, src: &std::path::Path| {
        reset(&eng);
        let text = format!(
            r#"{}<audio src="{}"/> <audio src="{}">fallback words</audio>"#,
            format!(r#"<audio src="{}"/> "#, full.display()).repeat(15),
            last_junk.display(),
            src.display()
        );
        eng.synth(&text).expect("synth").0
    };

    let (played, refused) = (spoken(&fits, &good), spoken(&short, &good));
    let (fits_fallback, short_fallback) = (spoken(&fits, &missing), spoken(&short, &missing));

    assert!(!short_fallback.is_empty());
    assert!(played != fits_fallback, "the clip that fits was not played");
    assert!(refused == short_fallback, "the longer clip was not refused");
    for path in [full, fits, short, good] {
        let _ = std::fs::remove_file(path);
    }
}

#[test]
fn a_reused_synthesizer_plays_its_icons_on_every_call() {
    let Some((translator, phdata, voice)) = repo_data::load(|dir| {
        let voice = VoiceParams {
            data_dir: Some(dir.to_path_buf()),
            ..VoiceParams::default()
        };
        Ok::<_, espeak_ng::Error>((
            Translator::new("en", Some(dir))?,
            PhonemeData::load(dir)?,
            voice,
        ))
    }) else {
        return;
    };
    let doc = translator
        .translate_ssml_with_sounds(
            r#"<speak><audio src="a.wav"/></speak>"#,
            SsmlSettings::default(),
            &|_| Some(0),
        )
        .expect("translate");
    let clauses = doc.clause_codes();
    let icons = vec![vec![1000i16; 5 * LONG_CLIP]];
    let synth = Synthesizer::new(voice);
    let render = || {
        synth
            .synthesize_clauses_with_voices(&clauses, &phdata, &HashMap::new(), &icons)
            .expect("synth")
            .len()
    };

    let (first, second) = (render(), render());

    assert!(first > 5 * LONG_CLIP, "{first}");
    assert!(second > 5 * LONG_CLIP, "{second}");
}

#[test]
fn punctuation_soundicon_is_spliced_in() {
    let Some(mut eng) = engine() else { return };
    let icon = write_icon("espeak_rs_it_punct.wav");

    let (base, _) = eng.synth("hello world").expect("base synth");
    eng.add_soundicon('#', &icon).expect("register icon");
    let (with_icon, _) = eng.synth("hello # world").expect("icon synth");

    // The icon clip (~0.25 s = ~5500 samples, scaled) plus a lead-in pause must
    // make the output meaningfully longer than the same words without it.
    assert!(
        with_icon.len() > base.len() + 4000,
        "expected icon splice: base={} with_icon={}",
        base.len(),
        with_icon.len()
    );
    // And it must contain audible non-silence (the tone).
    assert!(with_icon.iter().any(|&s| s.unsigned_abs() > 3000));
    let _ = std::fs::remove_file(&icon);
}

#[test]
fn an_isolated_render_carries_state_between_its_text_runs() {
    let Some(mut eng) = repo_data::load(|dir| EspeakNg::with_data_dir("hu", dir)) else {
        return;
    };
    let icon = write_icon("espeak_rs_it_isolated.wav");
    eng.add_soundicon('#', &icon).expect("register icon");
    let (isolated, _) = eng
        .with_isolated_state(|| eng.synth("ggy # ggy"))
        .expect("isolated synth");
    reset(&eng);
    let (first_call, _) = eng.synth("ggy # ggy").expect("synth");
    assert_eq!(isolated, first_call);
    let _ = std::fs::remove_file(&icon);
}

#[test]
fn no_soundicon_registered_is_unchanged() {
    let Some(eng) = engine() else { return };
    // Fast path must be byte-identical to the plain pipeline.
    reset(&eng);
    let (a, _) = eng.synth("testing one two three").unwrap();
    reset(&eng);
    let (b, _) = eng.synth("testing one two three").unwrap();
    assert_eq!(a, b);
    assert!(!a.is_empty());
}

#[test]
fn ssml_audio_plays_icon_when_markup_enabled() {
    let Some(mut eng) = engine() else { return };
    let icon = write_icon("espeak_rs_it_audio.wav");
    let src = icon.to_string_lossy().to_string();

    // Without markup, the tag text is treated literally (no splice).
    let (plain, _) = eng.synth("start end").unwrap();

    eng.set_markup(true);
    let text = format!("start <audio src=\"{src}\">beep</audio> end");
    let (with_audio, _) = eng.synth(&text).expect("ssml audio synth");

    assert!(
        with_audio.len() > plain.len() + 4000,
        "expected <audio> splice: plain={} with_audio={}",
        plain.len(),
        with_audio.len()
    );
    let _ = std::fs::remove_file(&icon);
}

#[test]
fn ssml_audio_missing_file_speaks_fallback() {
    let Some(mut eng) = engine() else { return };
    eng.set_markup(true);
    // Missing file → fallback text "banana" is spoken instead of failing.
    let (fallback, _) = eng
        .synth("<audio src=\"/no/such/file.wav\">banana</audio>")
        .expect("fallback synth");
    let (spoken, _) = eng.synth("banana").expect("plain synth");
    assert!(!spoken.is_empty());
    // C `espeak-ng -m -v en -w`: 8744 samples. `</audio>` ends the clause with
    // `CLAUSE_NONE`: no tonic fall and no clause pause.
    assert_eq!(fallback.len(), 8744);
}

/// A 3.2 s icon, as long as the speech around it.
fn write_long_icon(name: &str) -> std::path::PathBuf {
    let tone: Vec<i16> = (0..70_560).map(|i| ((i % 100) as i16 - 50) * 100).collect();
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, make_wav(&tone)).unwrap();
    path
}

fn mark_event(events: &[espeak_ng::SynthEvent]) -> &espeak_ng::SynthEvent {
    events
        .iter()
        .find(|e| matches!(e.kind, espeak_ng::EventKind::Mark(_)))
        .expect("mark event")
}

/// The icon is rendered between two text runs that are synthesised on their own, so a mark in
/// the last run sits at: everything before that run (the whole audio less the run's own length)
/// plus the mark's offset in that run.
#[test]
fn mark_after_an_icon_counts_the_icon_audio() {
    let Some(mut eng) = engine() else { return };
    eng.set_markup(true);
    let tail = " eight <mark name=\"m\"/> nine";
    // The tail run starts from the state the run before the icon left behind.
    reset(&eng);
    eng.synth_with_events("one two three four five six seven ")
        .expect("head");
    let (tail_pcm, _, tail_events) = eng.synth_with_events(tail).expect("tail");
    let in_tail = mark_event(&tail_events).sample;
    let text = format!("one two three four five six seven #{tail}");
    reset(&eng);
    let (no_icon_pcm, _, no_icon_events) = eng.synth_with_events(&text).expect("no icon");
    assert!(!no_icon_pcm.is_empty());

    let icon = write_long_icon("espeak_rs_it_long_mark.wav");
    eng.add_soundicon('#', &icon).expect("register icon");
    reset(&eng);
    let (pcm, _, events) = eng.synth_with_events(&text).expect("icon synth");
    let _ = std::fs::remove_file(&icon);

    let mark = mark_event(&events);
    assert_eq!(
        mark.sample,
        pcm.len() as u64 - tail_pcm.len() as u64 + in_tail
    );
    assert!(
        mark.sample > 70_560,
        "the 3.2 s icon comes before the mark: {}",
        mark.sample
    );
    assert_eq!(mark.audio_position_ms, (mark.sample * 1000 / 22_050) as u32);
    assert_eq!(
        mark.text_position,
        mark_event(&no_icon_events).text_position
    );
    reset(&eng);
    assert_eq!(pcm, eng.synth(&text).expect("synth").0);
}
