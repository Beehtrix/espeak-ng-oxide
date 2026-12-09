// tests/cli_audio_options.rs
//
// The audio-side options: `--split`, `--ssml-break`, `--load`, and the SSML
// `<break>` durations they build on.
//
// Pause lengths are checked as audio *deltas* against the same text without the
// tag, which is what upstream's own `--ssml-break` arithmetic controls; the
// values match a locally built upstream `espeak-ng` (`ba90c8e`) to within a few
// milliseconds.

use std::path::Path;

#[path = "common/cli.rs"]
mod cli;
mod repo_data;
#[path = "common/scratch.rs"]
mod scratch;

use scratch::Scratch;

/// Length of a mono 16-bit WAV, in milliseconds.
fn wav_ms(path: &Path) -> u64 {
    let bytes = std::fs::read(path).expect("read wav");
    assert!(bytes.len() > 44, "{} is not a WAV", path.display());
    let rate = u32::from_le_bytes(bytes[24..28].try_into().unwrap()) as u64;
    ((bytes.len() as u64 - 44) / 2) * 1000 / rate
}

/// Synthesize to a WAV and return its length in ms.
fn speak_ms(args: &[&str]) -> u64 {
    let dir = Scratch::new();
    let out = dir.join("speak.wav");
    let status = cli::espeak_cli()
        .args(args)
        .arg("-w")
        .arg(&out)
        .status()
        .expect("run");
    assert!(status.success());
    wav_ms(&out)
}

macro_rules! skip_without_en {
    () => {
        if repo_data::load(|dir| std::fs::metadata(dir.join("en_dict"))).is_none() {
            return;
        }
    };
}

/// `<break>`: C's six `strength` lengths, and `time` as an explicit duration.
/// Only `medium` and above are clause boundaries; the weaker ones, `none`
/// included, are a `B` command on the next word.
#[test]
fn break_lengths_follow_the_tag() {
    skip_without_en!();
    let plain = speak_ms(&["one two"]);
    let delta = |markup: &str| speak_ms(&["-m", markup]) as i64 - plain as i64;

    // `time` is wall-clock exact, whatever the speaking rate.
    assert!((delta(r#"one<break time="2s"/>two"#) - 2000).abs() < 60);
    assert!((delta(r#"one<break time="500ms"/>two"#) - 500).abs() < 60);
    // C reads only the digits before the `.`, with no unit: `1.5s` is 19234 samples
    // (872 ms) against 18840 (854 ms) for "one two".
    assert_eq!(delta(r#"one<break time="1.5s"/>two"#), 18);
    // `strength` is in clause units, which follow the voice's rate, so these
    // are only checked for order and for being in the right neighbourhood.
    let weak = delta(r#"one<break strength="weak"/>two"#);
    let medium = delta(r#"one<break strength="medium"/>two"#);
    let strong = delta(r#"one<break strength="x-strong"/>two"#);
    // C: a weak break is only the 10 ms pause `DoEmbedded` puts before its
    // `B` command (154 samples; 861 - 854 ms in whole milliseconds).
    assert_eq!(weak, 7, "weak = {weak}");
    assert!(medium > weak, "medium {medium} <= weak {weak}");
    assert!(
        strong > medium + 300,
        "x-strong {strong} vs medium {medium}"
    );
    // `none` is the same command, so the same pause.
    assert_eq!(delta(r#"one<break strength="none"/>two"#), 7);
}

/// `--ssml-break=<percentage>` scales `<break time=…>` and nothing else.
#[test]
fn ssml_break_scales_the_time_attribute() {
    skip_without_en!();
    let plain = speak_ms(&["one two"]);
    let delta = |args: &[&str]| speak_ms(args) as i64 - plain as i64;
    let text = r#"one<break time="1s"/>two"#;

    assert!((delta(&["-m", "--ssml-break=100", text]) - 1000).abs() < 60);
    assert!((delta(&["-m", "--ssml-break=50", text]) - 500).abs() < 60);
    assert!((delta(&["-m", "--ssml-break=200", text]) - 2000).abs() < 60);
    // The option takes a required argument, so the space-separated form works
    // and does not swallow the text.
    assert!((delta(&["-m", "--ssml-break", "50", text]) - 500).abs() < 60);
    // `strength` is not scaled.
    let s = r#"one<break strength="x-strong"/>two"#;
    assert_eq!(delta(&["-m", "--ssml-break=50", s]), delta(&["-m", s]));
}

/// `--split=<minutes>`: a new file at the first sentence boundary past the
/// limit, numbered `_01`, `_02`, … with the extension kept.
#[test]
fn split_writes_numbered_parts() {
    skip_without_en!();
    let text = (1..=30)
        .map(|i| format!("Hello world this is sentence number {i}."))
        .collect::<Vec<_>>()
        .join(" ");
    let dir = Scratch::new();
    let base = dir.join("split.wav");
    let part = |n: u32| {
        base.with_file_name(format!(
            "{}_{n:02}.wav",
            base.file_stem().unwrap().to_string_lossy()
        ))
    };
    let status = cli::espeak_cli()
        .args(["--split=1", "-w"])
        .arg(&base)
        .arg(&text)
        .status()
        .expect("run");
    assert!(status.success());

    assert!(!base.exists(), "the unsplit name must not be written");
    assert!(part(1).exists(), "{} missing", part(1).display());
    assert!(part(2).exists(), "{} missing", part(2).display());
    // The first part runs past the one-minute limit (it is cut at the next
    // sentence boundary), and the whole text is still there.
    let first = wav_ms(&part(1));
    assert!(first > 60_000, "first part is only {first} ms");
    let total: u64 = (1..=2).map(|n| wav_ms(&part(n))).sum();
    let whole = speak_ms(&[&text]);
    assert!(
        total.abs_diff(whole) < 500,
        "split {total} ms vs whole {whole} ms"
    );
    // Without --split the plain name is used.
    assert!(!part(3).exists());
}

/// `--load`: the `-v` value is a voice *file*.  Its language picks the
/// translation and its `pitch` line reaches the synthesizer.
#[test]
fn load_reads_a_voice_definition_from_a_file() {
    if repo_data::load(|dir| std::fs::metadata(dir.join("de_dict"))).is_none() {
        return;
    }
    let dir = Scratch::new();
    let file = dir.join("voice");
    std::fs::write(&file, "name test\nlanguage de\npitch 60 100\n").unwrap();
    let name = file.file_name().unwrap().to_str().unwrap();
    assert!(name.len() <= 39, "{name}");
    let in_tmp = |args: &[&str]| {
        cli::espeak_cli()
            .current_dir(file.parent().unwrap())
            .args(args)
            .output()
            .expect("run")
    };
    let x = |args: &[&str]| {
        String::from_utf8_lossy(&in_tmp(args).stdout)
            .trim()
            .to_string()
    };
    let loaded = x(&["-q", "-x", "--load", "-v", name, "hallo welt"]);
    assert_eq!(loaded, x(&["-q", "-x", "-v", "de", "hallo welt"]));

    // The file's `pitch` is applied, so the audio is not the stock voice's.
    let a = dir.join("load-a.wav");
    let b = dir.join("load-b.wav");
    for (args, out) in [(vec!["--load", "-v", name], &a), (vec!["-v", "de"], &b)] {
        let status = cli::espeak_cli()
            .current_dir(file.parent().unwrap())
            .args(&args)
            .arg("-w")
            .arg(out)
            .arg("hallo welt")
            .status()
            .expect("run");
        assert!(status.success());
    }
    assert_ne!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());

    // A path that is not a voice definition is reported, not spoken.
    let missing = x(&["--load", "-v", "/nonexistent/voice", "hallo"]);
    assert!(missing.is_empty(), "spoke anyway: {missing:?}");
}

/// `--load` reads a path longer than the 39 characters C keeps (#47).
#[test]
fn load_reads_a_voice_path_longer_than_39_characters() {
    skip_without_en!();
    if repo_data::load(|dir| std::fs::metadata(dir.join("de_dict"))).is_none() {
        return;
    }
    let dir = Scratch::new();
    let deep = dir.join("a_directory_name_longer_than_thirty_nine_characters");
    std::fs::create_dir(&deep).unwrap();
    let file = deep.join("voice");
    std::fs::write(&file, "name test\nlanguage de\n").unwrap();
    assert!(file.to_string_lossy().len() > 39);
    let x = |args: &[&str]| {
        let out = cli::espeak_cli().args(args).output().expect("run");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    let path = file.to_str().unwrap();
    let loaded = x(&["-q", "-x", "--load", "-v", path, "hallo welt"]);
    assert!(!loaded.is_empty());
    assert_eq!(loaded, x(&["-q", "-x", "-v", "de", "hallo welt"]));
}
