// An Arabic comma, semicolon or question mark before any letter of the clause
// does not end the clause: it is read as a word, by its name in the list.
// Expected strings are espeak-ng master (f0fb11a8) output.

mod repo_data;

use espeak_ng::Translator;

#[test]
fn leading_arabic_punctuation_is_spoken_in_farsi() {
    let Some(t) = repo_data::load(|dir| Translator::new("fa", Some(dir))) else {
        return;
    };
    let cases = [
        ("،", "vˈirɡul"),
        ("؟", "ˌalɑmˌatesˈoɑl"),
        ("؛", "nˌoq1tevˈirɡul"),
        ("، سلام", "vˈirɡul salˈɑm"),
        ("؟ سلام", "ˌalɑmˌatesˈoɑl salˈɑm"),
        ("، ،", "vˈirɡul vˈirɡul"),
        ("، a", "vˈirɡul (en)ˈeɪ(fa)"),
        ("سلام ،", "salˈɑm"),
    ];
    for (text, want) in cases {
        assert_eq!(t.text_to_ipa(text).unwrap(), want, "fa {text}");
    }
}
