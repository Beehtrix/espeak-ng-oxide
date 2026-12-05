// West Armenian takes Armenian's final-syllable stress rule.
// Expected strings are espeak-ng master (f0fb11a8) output.

mod repo_data;

use espeak_ng::Translator;

#[test]
fn west_armenian_stresses_like_armenian() {
    let Some(t) = repo_data::load(|dir| Translator::new("hyw", Some(dir))) else {
        return;
    };
    let cases = [
        ("բարեւ", "pʰaɹˈev"),
        ("աշխարհ", "aʃχˈarh"),
        ("հայերէն", "hˌaɪeɹˈen"),
    ];
    for (text, want) in cases {
        assert_eq!(t.text_to_ipa(text).unwrap(), want, "hyw {text}");
    }
}
