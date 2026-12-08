// C's TranslateRules returns at the first standard ending it matches. The port
// kept scanning and used the last one, so `openen` took the `en` of the second
// syllable (stem `open`, doubled to `opeen`) instead of `enen` (stem `op`,
// doubled to `oop`). Expected mnemonics are from C espeak-ng master.

#[path = "common/bundled.rs"]
mod bundled;
mod repo_data;

fn mnemonics(text: &str) -> Option<String> {
    bundled::mnemonics("nl", "nl", text, " ")
}

#[test]
fn first_matching_ending_wins() {
    let cases = [("openen", "_!'o:p@n@n"), ("heropenen", "hEr_!'o:p@n@n")];
    for (text, want) in cases {
        let Some(got) = mnemonics(text) else {
            eprintln!("[SKIP] no nl data");
            return;
        };
        assert_eq!(got, want, "{text}");
    }
}
