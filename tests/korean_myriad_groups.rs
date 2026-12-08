// Korean groups digits in fours (`NUM2_MYRIADS`): the thousands digit of a
// group takes the scale-0 thousand word (cheon), not the myriad word (man).
// Expected strings are espeak-ng master (f0fb11a8) output.

mod repo_data;

use espeak_ng::Translator;

#[test]
fn thousands_digit_inside_a_myriad_group() {
    let Some(t) = repo_data::load(|dir| Translator::new("ko", Some(dir))) else {
        return;
    };
    let cases = [
        ("4073", "sˈɐ tʃhˈʌn tʃhˈirsˈipsˈɐm"),
        ("2963", "ˈi tʃhˈʌn ɡˈupˈɛq jˈuq sˈipsˈɐm"),
        ("1000", "tʃhˈʌn"),
        ("1234", "tʃhˈʌn ˈipˈɛq sˈɐm sˈipsˈɐ"),
        ("1,234", "tʃhˈʌn ˈipˈɛq sˈɐm sˈipsˈɐ"),
        ("7001", "tʃhˈir tʃhˈʌn ˈir"),
    ];
    for (text, want) in cases {
        assert_eq!(t.text_to_ipa(text).unwrap(), want, "ko {text}");
    }
}

#[test]
fn myriads_above_the_first_group() {
    let Some(t) = repo_data::load(|dir| Translator::new("ko", Some(dir))) else {
        return;
    };
    assert!(t.text_to_ipa("57081").unwrap().contains("tʃhˈʌn"));
}
