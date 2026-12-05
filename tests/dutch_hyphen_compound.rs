// A hyphen joins two words without a word boundary in C's phoneme list: the
// first part keeps its final consonant voiced and the second loses its opening
// pause. Expected mnemonics are from C espeak-ng master.

#[path = "common/bundled.rs"]
mod bundled;
mod repo_data;

fn mnemonics(lang: &str, text: &str) -> Option<String> {
    bundled::mnemonics("nl", lang, text, " ")
}

#[test]
fn hyphen_compound_has_no_devoicing_or_pause_at_the_join() {
    let cases = [
        ("nl", "Zuid-Afrika", "z'Wyd'a:frik,a:"),
        ("nl", "Noord-Holland", "n'O:rdh'OlAnt"),
    ];
    for (lang, text, want) in cases {
        let Some(got) = mnemonics(lang, text) else {
            eprintln!("[SKIP] no data");
            return;
        };
        assert_eq!(got, want, "{lang} {text}");
    }
}
