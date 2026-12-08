// The `yue-Latn-jyutping` voice file sets `dictrules 2`, which selects the
// jyutping letter rules for Latin text. Expected mnemonics are from C
// espeak-ng master.

#[path = "common/bundled.rs"]
mod bundled;
mod repo_data;

fn mnemonics(lang: &str, text: &str) -> Option<String> {
    bundled::mnemonics("yue", lang, text, "/")
}

#[test]
fn jyutping_voice_reads_latin_as_jyutping() {
    let cases = [
        ("gin3", "g'i3n_|"),
        ("maan5", "m'aa5n_|"),
        ("baat3", "b'aa3t_|"),
        ("ngo5 oi3", "N'o5_| 'oi3_|"),
    ];
    for (text, want) in cases {
        let Some(got) = mnemonics("yue-Latn-jyutping", text) else {
            eprintln!("[SKIP] no data");
            return;
        };
        assert_eq!(got, want, "{text}");
    }
}
