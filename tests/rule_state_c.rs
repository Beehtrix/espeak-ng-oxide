//! Rule conditions that depend on translator state.  The expected phonemes are
//! what C `espeak-ng -q -x` prints for the same voice and text.

use std::process::Command;

fn phonemes(voice: &str, text: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_espeak-ng-rs"))
        .args(["-q", "-x", "-v", voice, "--", text])
        .env("ESPEAK_DATA_PATH", env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("run espeak-ng-rs");
    assert!(out.status.success(), "{voice} {text}: {:?}", out.status);
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[track_caller]
fn assert_phonemes(voice: &str, cases: &[(&str, &str)]) {
    let got: Vec<_> = cases
        .iter()
        .map(|(text, _)| (*text, phonemes(voice, text)))
        .collect();
    let want: Vec<_> = cases
        .iter()
        .map(|(text, want)| (*text, want.to_string()))
        .collect();
    assert_eq!(got, want, "{voice}");
}

#[test]
fn a_verb_rule_applies_after_a_word_that_announces_a_verb() {
    assert_phonemes(
        "fr",
        &[
            ("ils parent", "il p'ar"),
            ("ils convergent", "il kO~v'ErZ"),
            ("ils ferment", "il f'Erm"),
            ("nous portions", "nu pOrtj'O~"),
            ("ils expédient", "ilz2 Eksped'i"),
            ("ils ne couvent pas", "il n@- k'uv p'a"),
            ("je ne ferment", "Z@- n@- f'Erm"),
        ],
    );
}

#[test]
fn a_verb_rule_does_not_apply_elsewhere() {
    assert_phonemes(
        "fr",
        &[("le couvent", "l@- kuv'A~"), ("les parents", "le- par'A~")],
    );
}

#[test]
fn a_suffix_needs_a_vowel_in_the_stem_where_the_language_says_so() {
    assert_phonemes("tr", &[("tler", "tl'ER"), ("mdan", "md'an")]);
    assert_phonemes("eu", &[("tak", "t'ak")]);
}
