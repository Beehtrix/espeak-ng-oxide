// C turns the apostrophe of a standalone 'n / 't into a schwa so the `ən` / `ət`
// dictionary entries read it. Expected mnemonics are from C espeak-ng master.

#[path = "common/bundled.rs"]
mod bundled;
mod repo_data;

fn mnemonics(lang: &str, text: &str) -> Option<String> {
    bundled::mnemonics("nl", lang, text, " ")
}

fn check(lang: &str, cases: &[(&str, &str)]) {
    for (text, want) in cases {
        let Some(got) = mnemonics(lang, text) else {
            eprintln!("[SKIP] no data");
            return;
        };
        assert_eq!(got, *want, "{lang} {text}");
    }
}

#[test]
fn dutch_article_apostrophes_read_as_schwa_words() {
    check(
        "nl",
        &[
            ("'n", "_|'@-n"),
            ("'t", "_|'@t"),
            ("\u{2019}t", "_|'@t"),
            ("'n huis", "_|@-n h'Wys"),
            ("ik zie 't huis", "_|Ik z'i _|@t h'Wys"),
            ("dat is 'n man", "dAt _|Is _|@-n m'An"),
            ("Wat is 't.", "v#At _|Is _|'@t"),
            ("Wat is 't\u{2026}", "v#At _|Is _|'@t"),
        ],
    );
}

#[test]
fn afrikaans_article_apostrophe_drops_the_n() {
    check(
        "af",
        &[("Wat is 't.", "v'at _|Is _|@t"), ("'n, 't", "_|'@ _|'@t")],
    );
}
