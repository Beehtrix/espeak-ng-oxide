// A spelled letter is looked up with the voice's dictionary conditions, so
// Latin-American Spanish says `w` as "doble ve" (`?2 w`). Expected strings are
// from C espeak-ng master f0fb11a8.

mod repo_data;

use espeak_ng::Translator;

#[test]
fn spelled_letters_honour_dictionary_conditions() {
    let Some(t) = repo_data::load(|dir| Translator::new("es-419", Some(dir))) else {
        return;
    };
    let got = t.text_to_ipa("qw").unwrap();
    assert_eq!(got, "kˌuðˌoβleβˈe");
}
