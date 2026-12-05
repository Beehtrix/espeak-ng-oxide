// A `$brk` word puts a short pause before itself, except as the last word of a
// clause.  Expected mnemonics are from C espeak-ng master.

#[path = "common/bundled.rs"]
mod bundled;
mod repo_data;

fn mnemonics(text: &str) -> Option<String> {
    bundled::mnemonics("nl", "nl", text, " ")
}

#[test]
fn brk_words_lose_their_pause_at_the_end_of_a_clause() {
    let cases = [
        ("die", "d'i"),
        ("met", "m'Et"),
        ("door", "d'o:r"),
        ("te", "t'@"),
        ("op", "_|'Op"),
        ("aan.", "_|'a:n"),
        ("ik zie die", "_|Ik z'i di"),
        (
            "hij kijkt naar de ster in",
            "hEI k'EIkt na:r d@ st'Er _|'In",
        ),
        ("kijk, op", "k'EIk _|'Op"),
        ("die man", "_!di m'An"),
        ("met hem", "_!mEt h'Em"),
        ("in huis", "_!_|In h'Wys"),
    ];
    for (text, want) in cases {
        let Some(got) = mnemonics(text) else {
            eprintln!("[SKIP] no nl data");
            return;
        };
        assert_eq!(got, want, "{text}");
    }
}
