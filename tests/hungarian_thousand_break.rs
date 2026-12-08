// When the leading "one" of a thousand is omitted (hu 1000..1999), C's
// LookupNum3 leaves its end-of-word marker in front, so `-x` prints a space
// after the vowel-initial break. Expected mnemonics are from C espeak-ng master.

#[path = "common/bundled.rs"]
mod bundled;
mod repo_data;

fn mnemonics(text: &str) -> Option<String> {
    bundled::mnemonics("hu", "hu", text, " ")
}

#[test]
fn omitted_one_leaves_the_break() {
    let cases = [
        ("1000", "_! 'EzER2"),
        ("1001", "_! 'EzER2 EJ"),
        ("1234", "_! 'EzER2 ke:tsa:z hAR2mintsne:J"),
        ("2000", "k'e:tEzER2"),
        ("9999", "k'ilEnts EzER2 kilEntssa:z kilEntsvEnkilEnts"),
    ];
    for (text, want) in cases {
        let Some(got) = mnemonics(text) else {
            eprintln!("[SKIP] no hu data");
            return;
        };
        assert_eq!(got, want, "{text}");
    }
}
