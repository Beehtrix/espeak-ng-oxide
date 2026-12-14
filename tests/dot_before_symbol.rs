// Expectations: espeak-ng f0fb11a8 `-q --ipa` (TranslateClause, translate.c).

mod repo_data;

use espeak_ng::Translator;

fn ipa(lang: &str, text: &str) -> Option<String> {
    let t = repo_data::load(|dir| Translator::new(lang, Some(dir)))?;
    Some(t.text_to_ipa(text).unwrap())
}

macro_rules! check {
    ($lang:expr, $text:expr, $want:expr) => {
        if let Some(got) = ipa($lang, $text) {
            assert_eq!(got, $want, "{} {:?}", $lang, $text);
        }
    };
}

#[test]
fn a_dot_before_a_silent_symbol_is_silent() {
    check!("hi", ".´", "");
    check!("hi", ".〈", "");
    check!("hi", ".¶", "");
    check!("mr", ".〈", "");
}

#[test]
fn a_dot_before_a_named_symbol_reads_the_run() {
    check!("hi", ".$", "dˈɔlɾ");
    check!("hi", ".#", "(en)dˈɒthaʃ(hi)");
}

#[test]
fn a_dot_after_a_clause_end_opens_the_next_clause() {
    check!("hi", "नमस्ते! .$", "nəmˈʌsteː\ndˈɔlɾ");
}

#[test]
fn a_dot_after_a_rate_command_opens_the_symbol_run() {
    check!("hi", "\u{1}175S.$", "dˈɔlɾ");
}

#[test]
fn a_dot_after_a_word_and_blank_does_not_read_dot() {
    check!("hi", "a .〈", "(en)ˈeɪ(hi)");
}

#[test]
fn english_still_names_the_dot() {
    check!("en", ".〈", "dˈɒt");
}

fn markup_ipa(lang: &str, text: &str) -> Option<String> {
    use espeak_ng::translate::ssml_driver::SsmlSettings;
    let t = repo_data::load(|dir| Translator::new(lang, Some(dir)))?;
    let settings = SsmlSettings {
        rate_wpm: 175,
        break_mul: 100,
        volume: 100,
        pitch: 50,
        range: 50,
        base_variant: String::new(),
    };
    let doc = t.translate_ssml(text, settings).unwrap();
    Some(
        doc.ipa_lines(false)
            .unwrap()
            .iter()
            .map(|l| format!("{l}\n"))
            .collect(),
    )
}

macro_rules! check_markup {
    ($lang:expr, $text:expr, $want:expr) => {
        if let Some(got) = markup_ipa($lang, $text) {
            assert_eq!(got, $want, "-m {} {:?}", $lang, $text);
        }
    };
}

#[test]
fn markup_a_dot_before_a_symbol_the_voice_cannot_name_is_silent() {
    for lang in ["hi", "mr"] {
        for text in [".´", ".×", ".′", "..×", ".×.", "×.×"] {
            check_markup!(lang, text, "\n");
        }
    }
}

#[test]
fn markup_a_run_that_needs_english_is_read_whole_in_english() {
    check_markup!("hi", ".×#", "(en)dɒttˈaɪmzhaʃ(hi)\n");
    check_markup!("hi", "#.×", "(en)hˌaʃdəttˈaɪmz(hi)\n");
}
