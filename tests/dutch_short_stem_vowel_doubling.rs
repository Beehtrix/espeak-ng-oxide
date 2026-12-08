// Taking `en` off a two-letter stem still restores the doubled vowel: C sees
// the space before the word as a non-vowel, so `open` → `oop` reads long.
// Expected mnemonics are from C espeak-ng master.

#[path = "common/bundled.rs"]
mod bundled;
mod repo_data;

fn mnemonics(text: &str) -> Option<String> {
    bundled::mnemonics("nl", "nl", text, " ")
}

#[test]
fn two_letter_stems_double_their_vowel() {
    let cases = [
        ("open", "_!'o:p@n"),
        ("opent", "_!'o:p@nt"),
        ("graden", "Qr'a:d@n"),
    ];
    for (text, want) in cases {
        let Some(got) = mnemonics(text) else {
            eprintln!("[SKIP] no nl data");
            return;
        };
        assert_eq!(got, want, "{text}");
    }
}
