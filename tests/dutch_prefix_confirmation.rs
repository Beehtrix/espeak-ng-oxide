// C confirms a standard prefix by finding the word's suffix, removing it, and
// checking that the prefix rule still matches the remainder. If it no longer
// does, the word keeps the suffix and drops the prefix. Expected mnemonics are
// from C espeak-ng master.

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
fn prefix_dropped_when_the_suffix_leaves_it_unrecognised() {
    check(&[
        ("openlijk", "_!'o:p@nl@k"),
        ("ontbijten", "Ontb'EIt@n"),
        ("samenwerken", "s'a:m@nv#,Erk@n"),
    ]);
}

#[test]
fn prefix_kept_when_it_survives_suffix_removal() {
    check(&[("geopend", "Q@_!'o:p@nt"), ("beloven", "b@l'o:v@n")]);
}
