//! Pauses, word gaps and `[[ ]]` input on the clause reader and plain text paths.

use std::path::Path;
use std::process::Command;

use espeak_ng::engine::EventKind;
use espeak_ng::EspeakNg;

fn cli(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_espeak-ng-rs"))
        .arg(concat!("--path=", env!("CARGO_MANIFEST_DIR")))
        .env("ESPEAK_DATA_PATH", env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .expect("run espeak-ng-rs");
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("utf-8")
}

/// Byte count of the PCM data, after the 44-byte header, in the WAV the command line writes for
/// `-m` markup.
fn markup_pcm_bytes(voice: &str, text: &str, nth: usize) -> u64 {
    let wav = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("reader_pauses_{nth}.wav"));
    cli(&[
        "-v",
        voice,
        "-m",
        "-w",
        wav.to_str().expect("path"),
        "--",
        text,
    ]);
    std::fs::metadata(&wav).expect("wav").len() - 44
}

#[test]
fn a_markup_clause_of_only_underscores_keeps_its_pause() {
    let cases: [(&str, &str, u64); 13] = [
        ("en", "<s>_</s> b", 61506),
        ("en", "a <break/> _ <break/> b", 47396),
        ("en", "<p>a</p><p>_</p> b", 105170),
        ("en", "<s>___</s> <s>b</s>", 71780),
        ("en", "<s>_ . </s> b", 61506),
        ("en", "a <s>_</s> b", 71964),
        ("de", "<s>_</s> b", 62096),
        ("fa", "<s>_</s> b", 63182),
        ("ru", "<s>_</s> b", 63182),
        ("hy", "<s>_</s> b", 60664),
        ("ar", "<s>_</s> b", 63182),
        ("en", "_<break time=\"500ms\"/> b", 46908),
        ("en", "_", 308),
    ];
    let bad: Vec<String> = cases
        .iter()
        .enumerate()
        .filter_map(|(nth, &(voice, text, want))| {
            let got = markup_pcm_bytes(voice, text, nth);
            (got != want).then(|| format!("{voice} {text:?}: C {want}, got {got}"))
        })
        .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// C ends a clause at the blank line, which the plain path does not do: the dash pause stands
/// in for it.
#[test]
fn a_dash_next_to_a_blank_line_keeps_a_pause_on_the_plain_path() {
    for text in [
        "cat -\n\ndog",
        "cat\n\n- dog",
        "cat -\r\n\r\ndog",
        "cat -\n \ndog",
        "cat -\n\n\n- dog",
    ] {
        assert_eq!(
            cli(&["-v", "en", "-q", "-x", "--", text]),
            "k'at_:_: d'0g\n",
            "{text:?}"
        );
    }
    assert_eq!(
        cli(&["-v", "en", "-q", "-x", "--", "cat -\u{2029}dog"]),
        "k'at d'0g\n"
    );
}

fn end_event_at_phoneme_input(engine: &mut EspeakNg) -> bool {
    engine.set_markup(true);
    let synthesis = engine
        .synth_markup_clauses("[[ma::]] b", None)
        .expect("synth");
    synthesis
        .events
        .iter()
        .any(|e| matches!(e.kind, EventKind::End(_)) && e.text_position == 6)
}

#[test]
fn double_brackets_are_not_phoneme_input_unless_asked_for() {
    let mut engine = EspeakNg::builder()
        .voice("en")
        .data_dir(Path::new("espeak-ng-data"))
        .build()
        .expect("engine");
    assert!(end_event_at_phoneme_input(&mut engine));
    engine.set_phoneme_input(true);
    assert!(!end_event_at_phoneme_input(&mut engine));
}

#[test]
fn a_word_cut_after_a_number_keeps_its_own_length() {
    for (voice, text, expected) in [
        ("en", "T50\n\no", &[(1, 1), (2, 2), (6, 1)][..]),
        ("xex", "3rd.", &[(1, 1), (2, 2)][..]),
    ] {
        let engine = EspeakNg::builder()
            .voice(voice)
            .data_dir(Path::new("espeak-ng-data"))
            .build()
            .expect("engine");
        let (_, _, events) = engine.synth_with_events(text).expect("synth");
        let words: Vec<(u32, u32)> = events
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Word(_)))
            .map(|e| (e.text_position, e.length))
            .collect();
        assert_eq!(words, expected, "{voice} {text:?}");
    }
}

#[test]
fn symbols_around_an_embedded_command_keep_their_word_positions() {
    let mut engine = EspeakNg::builder()
        .voice("fa")
        .data_dir(Path::new("espeak-ng-data"))
        .build()
        .expect("engine");
    engine.set_punctuation_list(Some(vec!['。', '、']));
    let synthesis = engine
        .synth_markup_clauses("+\u{1}Y<", None)
        .expect("synth");
    let words: Vec<(u32, u32)> = synthesis
        .events
        .iter()
        .filter(|e| matches!(e.kind, EventKind::Word(_)))
        .map(|e| (e.text_position, e.length))
        .collect();
    assert_eq!(words, [(1, 3), (1, 3)]);
}

// A clause of nothing but silent marks keeps its pauses inside the clause, so the line break
// that ends it comes after them.
#[test]
fn a_clause_of_silent_marks_ends_after_its_pauses() {
    let rows = [
        ("en", "a.\n(\u{2019})", "'eI\n_:_:\n", "\u{2c8}e\u{26a}\n\n"),
        ("en", ".\n(\u{2019})", "\n_:_:\n", "\n\n"),
        ("ru", ".\n(\u{2019})", "\n_:_:\n", "\n\n"),
        ("en", "a,\n(')", "'eI\n_:_:\n", "\u{2c8}e\u{26a}\n\n"),
    ];
    let bad: Vec<String> = rows
        .iter()
        .flat_map(|&(voice, text, x, ipa)| {
            [("-x", x), ("--ipa", ipa)].map(|(flag, want)| {
                let got = cli(&["-v", voice, "-q", flag, "--", text]);
                (got != want).then(|| format!("{voice} {flag} {text:?}: {got:?}, want {want:?}"))
            })
        })
        .flatten()
        .collect();
    assert!(bad.is_empty(), "{bad:#?}");
}
