// Ligurian names a consonant with a half-long mark when a stressed vowel with
// flag1 precedes it and the next vowel ends the word (`nextVowel(isWordEnd)` in
// ph_ligurian). Expected strings are from C espeak-ng master f0fb11a8.

mod repo_data;

use espeak_ng::Translator;

#[test]
fn consonant_before_final_vowel_is_half_long() {
    let Some(t) = repo_data::load(|dir| Translator::new("lij", Some(dir))) else {
        return;
    };
    let cases = [
        ("f", "ˈɛfˑfe"),
        ("k", "kˈapˑa"),
        ("z", "zˈitˑa"),
        ("unna", "ˈinˑa"),
        ("disegno", "disˈeɲˑo"),
        ("euro", "ˈejˑru"),
        ("tenea", "tˈenˑja"),
    ];
    for (word, want) in cases {
        let got = t.text_to_ipa(word).unwrap();
        assert_eq!(got, want, "{word}");
    }
}
