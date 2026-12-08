// C NUM_AND_HUNDRED (ku, ar): hundreds in a group after a higher group take the "_0and" prefix, fused into one word. Expected strings come from C espeak-ng master (f0fb11a).

mod repo_data;

use espeak_ng::Translator;

fn load(lang: &str) -> Option<Translator> {
    repo_data::load(|dir| Translator::new(lang, Some(dir)))
}

#[test]
fn hundreds_after_thousands_take_the_linking_u() {
    let Some(t) = load("ku") else {
        return;
    };
    let ku = |s: &str| t.text_to_ipa(s).unwrap();
    assert_eq!(ku("12345"), "danzdˈɛ hɛzˈar usˈesˈɛdu tʃˈɪlupˈendʒ");
    assert_eq!(ku("1999"), "hɛzˈar unˈɛhsˈɛdu nˈodunˈɛh");
    assert_eq!(ku("30741"), "sˈi hɛzˈar uhˈɛftsˈɛdu tʃˈɪlujˈɛk");
}

#[test]
fn numbers_without_a_preceding_group_get_no_extra_u() {
    let Some(t) = load("ku") else {
        return;
    };
    let ku = |s: &str| t.text_to_ipa(s).unwrap();
    assert_eq!(ku("101"), "sˈɛdu jˈɛk");
    assert_eq!(ku("1000"), "hɛzˈar");
    assert_eq!(ku("300"), "sˈesˈɛd");
    assert_eq!(ku("100000"), "sˈɛd hɛzˈar");
    assert_eq!(ku("1100000"), "mɪljˈon usˈɛd hɛzˈar");
}

#[test]
fn arabic_hundreds_after_a_higher_group_take_the_prefix() {
    let Some(t) = load("ar") else {
        return;
    };
    assert_eq!(t.text_to_ipa("1100").unwrap(), "ʔˈalf wamˈiʔa");
    assert_eq!(t.text_to_ipa("100100").unwrap(), "mˈiʔa ʔˈalf wamˈiʔa");
}

#[test]
fn units_group_after_thousands_keeps_its_conjunction() {
    let Some(t) = load("ku") else {
        return;
    };
    let out = t.text_to_ipa("2024").unwrap();
    assert!(out.starts_with("dˈʊ hɛzˈar u b"), "{out}");
}
