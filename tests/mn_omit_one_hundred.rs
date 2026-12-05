// Mongolian omits "one" before "hundred" (NUM_OMIT_1_HUNDRED).
// Expected values come from C espeak-ng f0fb11a8.

mod repo_data;

use espeak_ng::Translator;

#[test]
fn mongolian_bare_hundred() {
    let Some(t) = repo_data::load(|dir| Translator::new("mn", Some(dir))) else {
        return;
    };
    assert_eq!(t.text_to_ipa("100").unwrap(), "zˈU:n");
    assert_eq!(t.text_to_ipa("101").unwrap(), "zˈU:n neɡ");
    assert_eq!(t.text_to_ipa("100000").unwrap(), "zˈU:n mjaŋɡa");
}
