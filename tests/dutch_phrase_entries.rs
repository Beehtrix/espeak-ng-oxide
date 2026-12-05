// A multi-word list entry such as `(de een)` pronounces its words together and
// the words after the first are left out. Expected mnemonics are from C
// espeak-ng master.

#[path = "common/bundled.rs"]
mod bundled;
mod repo_data;

fn mnemonics(text: &str) -> Option<String> {
    bundled::mnemonics("nl", "nl", text, " ")
}

#[test]
fn phrase_entries_are_stressed_as_one_word() {
    let cases = [
        ("de een", "d@ 'e:n"),
        ("het een", "h@t 'e:n"),
        ("een of", "_!'e:n Of"),
        ("een van", "_!'e:n vAn"),
        ("niet meer", "_n'it m,e:r"),
        ("wil je een of twee", "v#Il j@ _!'e:n Of tv#'e:"),
        ("hij heeft niet meer", "hEI he:ft _n'it m,e:r"),
        ("e-mail", "_!'i:me:l"),
        ("de e-mail", "d@ _!'i:me:l"),
    ];
    for (text, want) in cases {
        let Some(got) = mnemonics(text) else {
            eprintln!("[SKIP] no nl data");
            return;
        };
        assert_eq!(got, want, "{text}");
    }
}
