// Hungarian reads `3.` before a lower-case word as an ordinal, and a number
// followed by a hyphenated `_#-` suffix as an ordinal with that suffix.
// Expected strings are espeak-ng master (f0fb11a8) output.

mod repo_data;

use espeak_ng::Translator;

#[test]
fn dot_and_hyphen_ordinals() {
    let Some(t) = repo_data::load(|dir| Translator::new("hu", Some(dir))) else {
        return;
    };
    let cases = [
        ("3. haus", "hˈɑrmɑdik hˈɑuʃ"),
        ("21.-én", "hˈusonɛɟːɛdikeːn"),
        ("3-án", "hˈɑrmɑdikaːn"),
    ];
    for (text, want) in cases {
        let got = t.text_to_ipa(text).unwrap();
        assert_eq!(got.trim(), want, "hu {text}");
    }
}
