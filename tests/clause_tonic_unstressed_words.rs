// A clause made only of unstressed words puts its tonic on the last word.
// Expected mnemonics are from C espeak-ng master.

#[path = "common/bundled.rs"]
mod bundled;
mod repo_data;

fn mnemonics(lang: &str, text: &str) -> Option<String> {
    bundled::mnemonics("en", lang, text, "|")
}

#[test]
fn the_last_unstressed_word_takes_the_tonic() {
    let cases = [
        ("it it", "It 'It"),
        ("is the", "Iz D'@"),
        ("St is", "s@nt 'Iz"),
        ("the St", "D@ s'@nt"),
        ("it it it it", "It It It 'It"),
    ];
    for (text, want) in cases {
        let Some(got) = mnemonics("en", text) else {
            eprintln!("[SKIP] no data");
            return;
        };
        assert_eq!(got, want, "en {text}");
    }
}
