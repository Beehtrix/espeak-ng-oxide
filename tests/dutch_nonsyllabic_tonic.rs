// A clause with no stressed syllable puts the tonic on its last vowel, and C
// counts a non-syllabic vowel (`@-`) as a syllable for that. Expected
// mnemonics are from C espeak-ng master.

#[path = "common/bundled.rs"]
mod bundled;
mod repo_data;

fn mnemonics(text: &str) -> Option<String> {
    bundled::mnemonics("nl", "nl", text, " ")
}

fn check(cases: &[(&str, &str)]) {
    for (text, want) in cases {
        let Some(got) = mnemonics(text) else {
            eprintln!("[SKIP] no nl data");
            return;
        };
        assert_eq!(got, *want, "{text}");
    }
}

#[test]
fn lone_nonsyllabic_schwa_takes_the_tonic() {
    check(&[("ən", "_|'@-n"), ("ət", "_|'@t")]);
}

#[test]
fn nonsyllabic_schwa_before_a_stressed_word_stays_light() {
    check(&[("ən man", "_|@-n m'An"), ("een man", "_|@n m'An")]);
}
