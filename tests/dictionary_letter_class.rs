//! `RULE_NONALPHA` takes its letters from C's `iswalpha`, applied to the whole code point.

use espeak_ng::dictionary::rules::{is_alpha, translate_rules};
use espeak_ng::dictionary::{
    Dictionary, N_HASH_DICT, RULE_GROUP_START, RULE_NONALPHA, RULE_PHONEMES, RULE_POST, RULE_PRE,
};

/// The phonemes of `word` between spaces, under the rules below.
fn phonemes(word: &str) -> String {
    let mut data = Vec::new();
    data.extend_from_slice(&(N_HASH_DICT as u32).to_le_bytes());
    data.extend_from_slice(&(8 + N_HASH_DICT as u32).to_le_bytes());
    data.extend(std::iter::repeat_n(0u8, N_HASH_DICT));
    data.extend_from_slice(&[RULE_GROUP_START, 0]);
    data.extend_from_slice(&[b'o', RULE_PHONEMES, b'0', 0]);
    data.extend_from_slice(&[b'o', RULE_POST, RULE_NONALPHA, RULE_PHONEMES, b'u', 0]);
    data.extend_from_slice(&[b'e', RULE_PHONEMES, b'E', 0]);
    data.extend_from_slice(&[b'e', RULE_PRE, RULE_NONALPHA, RULE_PHONEMES, b'O', 0]);
    data.extend_from_slice("\u{1e01}".as_bytes());
    data.extend_from_slice(&[RULE_PHONEMES, b'i', 0]);
    let dict = Dictionary::from_bytes("xx", data).unwrap();
    let (mut vowels, mut stressed) = (0, 0);
    let buffer = format!(" {word} ");
    let result = translate_rules(
        &dict,
        buffer.as_bytes(),
        1,
        0,
        0,
        &[0u8; 256],
        0,
        &mut vowels,
        &mut stressed,
    );
    String::from_utf8_lossy(&result.phonemes)
        .trim_end_matches('\0')
        .to_owned()
}

#[test]
fn a_space_is_a_non_letter_on_both_sides() {
    assert_eq!(phonemes("o"), "u");
    assert_eq!(phonemes("e"), "O");
}

// With these rules compiled by C, `oḁ` reads `0i:` and `ḁe` reads `i:E`.
#[test]
fn a_letter_past_u02bf_is_a_letter_after_and_before_a_vowel() {
    assert_eq!(phonemes("o\u{1e01}"), "0i");
    assert_eq!(phonemes("\u{1e01}e"), "iE");
}

// U+2141 ends in the byte of `A`, but C's `iswalpha` rejects it.
#[test]
fn a_symbol_with_an_ascii_low_byte_is_a_non_letter_after_and_before_a_vowel() {
    assert_eq!(phonemes("o\u{2141}"), "u");
    assert_eq!(phonemes("\u{2141}e"), "O");
}

#[test]
fn letters_and_symbols_are_told_apart_by_the_whole_code_point() {
    for letter in [
        'a', '\u{aa}', '\u{e9}', '\u{2e0}', '\u{430}', '\u{5d0}', '\u{4e00}',
    ] {
        assert!(is_alpha(u32::from(letter)), "{letter:?} is a letter");
    }
    for symbol in [' ', '1', '\u{d7}', '\u{f7}', '\u{2141}', '\u{3002}'] {
        assert!(!is_alpha(u32::from(symbol)), "{symbol:?} is not a letter");
    }
}
