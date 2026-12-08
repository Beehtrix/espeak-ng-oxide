// A suffix rule flagged `t` leaves the stem's stress alone: the stem is stressed
// first and the ending's phonemes are added afterwards.
//
// Values from C espeak-ng master (f0fb11a8).

mod repo_data;

use espeak_ng::Translator;

fn check(lang: &str, cases: &[(&str, &str)]) {
    let Some(t) = repo_data::load(|dir| Translator::new(lang, Some(dir))) else {
        return;
    };
    for (word, ipa) in cases {
        assert_eq!(t.text_to_ipa(word).unwrap(), *ipa, "{lang} {word}");
    }
}

#[test]
fn polish_name_endings_keep_the_stem_stress() {
    check(
        "pl",
        &[
            ("alison", "ˈalisɔn"),
            ("malison", "mˈalisɔn"),
            ("edison", "ˈɛdʲisɔn"),
            ("eriksen", "ˈɛriksɛn"),
            ("wellington", "vˈɛlliŋktɔn"),
            ("heisenberg", "xɛˈisɛnbɛrɡ"),
        ],
    );
}

#[test]
fn polish_prefix_before_a_stem_with_such_an_ending() {
    check(
        "pl",
        &[
            ("mcalison", "mˈɛkˌalisɔn"),
            ("vicegregson", "witsɛɡrˈɛksɔn"),
        ],
    );
}

#[test]
fn spanish_mente_keeps_both_stresses() {
    check(
        "es",
        &[
            ("aprox", "ˌapɾoksimˈaðamˈente"),
            ("aproximadamente", "ˌapɾoksimˈaðamˈente"),
            ("rápidamente", "rˈapiðamˈente"),
            ("claramente", "klˈaɾamˈente"),
            ("felizmente", "felˈiθmˈente"),
        ],
    );
}

#[test]
fn catalan_ment_keeps_both_stresses() {
    check(
        "ca",
        &[
            ("exactament", "əɡzˈaktəmˈen"),
            ("ràpidament", "rˈapiðəmˈen"),
            ("l'exactament", "ləɡzˈaktəmˈen"),
        ],
    );
}
