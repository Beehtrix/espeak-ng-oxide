// In a decimal-comma language C speaks no second separator in `1,234,567`: the
// digits after it are a cardinal of their own. Expected mnemonics are from C
// espeak-ng master.

#[path = "common/bundled.rs"]
mod bundled;
mod repo_data;

fn mnemonics(lang: &str, text: &str) -> Option<String> {
    bundled::mnemonics(lang, lang, text, " ")
}

fn check(cases: &[(&str, &str, &str)]) {
    for (lang, text, want) in cases {
        let Some(got) = mnemonics(lang, text) else {
            eprintln!("[SKIP] no {lang} data");
            return;
        };
        assert_eq!(got, *want, "{lang} {text}");
    }
}

#[test]
fn second_comma_is_not_spoken() {
    check(&[
        (
            "es",
            "1,234,567",
            "'uno k,omaDosTj'entos t**,eIntaikw'at**o kinj'Entos sEs,Entaisj'ete",
        ),
        (
            "de",
            "1,23,45",
            "_'aIns _kOmA: tsv'aI dr'aI f'ynf _|Untf'IrtsIC",
        ),
        (
            "nl",
            "1,234,567",
            "_! 'e:n _k,Oma: tv#,e: dr,i v,ir v'EIfh,Ond@rt z,e:v@nEnz,Est@x",
        ),
    ]);
}
