// The test for an unpronounceable word runs the rules with the next word in
// view, so `mc` before a word that starts with a consonant is `m@k`, not letters.
//
// Values from C espeak-ng master (f0fb11a8).

mod repo_data;

use espeak_ng::Translator;

fn en() -> Option<Translator> {
    repo_data::load(|dir| Translator::new("en", Some(dir)))
}

#[test]
fn mc_before_a_consonant_word() {
    let Some(t) = en() else { return };
    let want = "mək dˈɒnəld";
    assert_eq!(t.text_to_ipa("Mc Donald").unwrap(), want);
    assert_eq!(t.text_to_ipa("McDonald").unwrap(), want);
}

#[test]
fn mc_alone_is_spelled() {
    let Some(t) = en() else { return };
    assert_eq!(t.text_to_ipa("Mc").unwrap(), "ˌɛmsˈiː");
}
