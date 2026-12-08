// Punctuation before any letter or digit in a clause does not end it, so a
// leading `¿` or `¡` leaves no empty clause.  Expected mnemonics are from C
// espeak-ng master.

#[path = "common/bundled.rs"]
mod bundled;
mod repo_data;

fn mnemonics(lang: &str, text: &str) -> Option<String> {
    bundled::mnemonics("en", lang, text, "|")
}

#[test]
fn inverted_marks_before_a_word_start_no_clause() {
    let cases = [
        ("es", "¿Cómo estás?", "k'omo est'as"),
        ("es", "¡Bien!", "bj'en"),
        ("es", "Hola. ¡Bien!", "'ola|bj'en"),
        ("es", "a. ¡Bien!", "'a|bj'en"),
        ("es", "¿Cómo estás? ¡Bien!", "k'omo est'as|bj'en"),
        ("es", "Hola, ¿qué tal?", "'ola|k'e t'al"),
    ];
    for (lang, text, want) in cases {
        let Some(got) = mnemonics(lang, text) else {
            eprintln!("[SKIP] no data");
            return;
        };
        assert_eq!(got, want, "{lang} {text}");
    }
}
