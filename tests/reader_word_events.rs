// Word events of switched and spelled words on the clause reader path, compared with C
// `TranslateClause` and `TranslateWord2`.

#[path = "common/reader_words.rs"]
mod reader_words;

use reader_words::{has_data, words};

type Case = (&'static str, &'static str, &'static [(u32, u32)]);

#[test]
fn each_letter_of_a_switched_word_gets_a_word_event() {
    if !has_data() {
        return;
    }
    let cases: [Case; 3] = [
        ("mt", "שלום=", &[(1, 4), (1, 4), (1, 4), (1, 4), (5, 1)]),
        ("hy", "שלום ", &[(1, 4); 4]),
        ("ru", "!.שלום", &[(3, 4); 4]),
    ];
    for (voice, input, expected) in cases {
        assert_eq!(words(voice, None, input), expected, "{voice} {input:?}");
    }
}

#[test]
fn every_part_of_a_number_gets_a_word_event() {
    if !has_data() {
        return;
    }
    let cases: [Case; 2] = [
        ("eu", "\u{c}1.5", &[(2, 2), (3, 2), (4, 1)]),
        ("ta", "1.5\u{a0}", &[(1, 3), (2, 3), (2, 3)]),
    ];
    for (voice, input, expected) in cases {
        assert_eq!(words(voice, None, input), expected, "{voice} {input:?}");
    }
}

#[test]
fn a_switched_word_in_a_tone_language_keeps_its_word_event() {
    if !has_data() {
        return;
    }
    let cases: [Case; 2] = [
        ("cmn", "好 x", &[(1, 1), (3, 1)]),
        (
            "cmn",
            "12:00:00. x",
            &[(1, 2), (4, 2), (5, 2), (7, 3), (8, 3), (11, 1)],
        ),
    ];
    for (voice, input, expected) in cases {
        assert_eq!(words(voice, None, input), expected, "{voice} {input:?}");
    }
}

#[test]
fn mixed_words_keep_every_word_event() {
    if !has_data() {
        return;
    }
    let cases: [Case; 3] = [
        ("et", "USA—etc॥", &[(1, 0), (5, 3), (6, 3)]),
        (
            "id",
            "OK日本@/〉",
            &[(1, 2), (3, 2), (3, 2), (5, 3), (6, 3), (6, 3)],
        ),
        (
            "am",
            "привет%）",
            &[(1, 6), (1, 6), (1, 6), (1, 6), (1, 6), (1, 6), (7, 2)],
        ),
    ];
    for (voice, input, expected) in cases {
        assert_eq!(words(voice, None, input), expected, "{voice} {input:?}");
    }
}
