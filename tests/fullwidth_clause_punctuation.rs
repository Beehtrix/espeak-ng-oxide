// Full-width `，` `！` `？` `；` `：` end a clause on their own, without a
// following space, as the CJK full stop does; they are not rewritten to the
// ASCII marks, which need a space after them. Expected mnemonics are from C
// espeak-ng master.

#[path = "common/bundled.rs"]
mod bundled;
mod repo_data;

fn mnemonics(lang: &str, text: &str) -> Option<String> {
    bundled::mnemonics("cmn", lang, text, "/")
}

#[test]
fn fullwidth_marks_break_the_clause() {
    let want = "ni35X'Au214_|/s.'i.51_| tS;'iE51_|";
    for mark in ["，", "！", "？", "；", "：", "、", "。"] {
        let text = format!("你好{mark}世界");
        let Some(got) = mnemonics("cmn", &text) else {
            eprintln!("[SKIP] no data");
            return;
        };
        assert_eq!(got, want, "{text}");
    }
}

#[test]
fn ascii_comma_without_space_does_not_break() {
    let Some(got) = mnemonics("cmn", "你好,世界。") else {
        eprintln!("[SKIP] no data");
        return;
    };
    assert_eq!(got, "ni35X'Au21_| s.'i.51_| tS;'iE51_|");
}

#[test]
fn fullwidth_comma_in_english_text_breaks_the_clause() {
    let Some(got) = mnemonics("en", "a，b") else {
        eprintln!("[SKIP] no data");
        return;
    };
    assert_eq!(got, "'eI/b'i:");
}
