// Tens joined to units keep only one primary stress when the language sets
// `NUM_SINGLE_STRESS`: the earlier ones become secondary.
//
// Values from C espeak-ng master (f0fb11a8).

mod repo_data;

use espeak_ng::Translator;

fn check(lang: &str, cases: &[(&str, &str)]) {
    let Some(t) = repo_data::load(|dir| Translator::new(lang, Some(dir))) else {
        return;
    };
    for (text, ipa) in cases {
        assert_eq!(t.text_to_ipa(text).unwrap(), *ipa, "{lang} {text}");
    }
}

#[test]
fn spanish_tens_and_units() {
    check(
        "es",
        &[
            ("34", "tɾˌeɪntaikwˈatɾo"),
            ("41", "kwaɾˌɛntaiˈuno"),
            ("96", "noβˌɛntaisˈeɪs"),
            ("1234", "mˈil ðosθjˈentos tɾˌeɪntaikwˈatɾo"),
        ],
    );
}
