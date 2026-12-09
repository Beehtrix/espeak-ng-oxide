//! Expected values come from `espeak_ng_EncodingFromName` and `text_decoder_getc`
//! of C espeak-ng at f0fb11a8.

use espeak_ng::{DecodeMode, Encoding, TextDecoder};

fn decode(mut decoder: TextDecoder) -> Vec<u32> {
    std::iter::from_fn(|| decoder.next_codepoint()).collect()
}

fn utf8(bytes: &[u8]) -> Vec<u32> {
    decode(TextDecoder::utf8(bytes))
}

#[test]
fn a_character_that_ends_an_unterminated_buffer_is_replaced() {
    assert_eq!(utf8(b"\xC3\xA9"), [0xFFFD]);
    assert_eq!(utf8(b"a\xC3\xA9"), [0x61, 0xFFFD]);
    assert_eq!(utf8(b"\xE2\x82\xAC"), [0xFFFD]);
    assert_eq!(utf8(b"\xF0\x9F\x98\x80"), [0xFFFD]);
    assert_eq!(utf8(b"\xC3\xA9a"), [0xE9, 0x61]);
    assert_eq!(utf8(b"\xE2\x82\xACa"), [0x20AC, 0x61]);
}

#[test]
fn a_truncated_character_consumes_the_rest_of_the_buffer() {
    assert_eq!(utf8(b"a\xC3"), [0x61, 0xFFFD]);
    assert_eq!(utf8(b"a\xE2\x82"), [0x61, 0xFFFD]);
    assert_eq!(utf8(b"a\xF0\x9F\x98"), [0x61, 0xFFFD]);
    assert_eq!(utf8(b"\xE2ab"), [0xFFFD]);
    assert_eq!(utf8(b"\xF0abc"), [0xFFFD]);
}

#[test]
fn a_bad_tail_byte_is_decoded_again() {
    assert_eq!(utf8(b"\xC3ab"), [0xFFFD, 0x61, 0x62]);
    assert_eq!(utf8(b"\xE2\x82ab"), [0xFFFD, 0x61, 0x62]);
    assert_eq!(utf8(b"\xF0\x9F\x98ab"), [0xFFFD, 0x61, 0x62]);
}

#[test]
fn auto_mode_reads_an_unterminated_final_character_with_the_code_page() {
    let decoder = TextDecoder::new(b"a\xC3\xA9", Encoding::Iso8859_1, DecodeMode::Auto).unwrap();
    assert_eq!(decode(decoder), [0x61, 0xC3, 0xA9]);
}

#[test]
fn a_terminator_after_the_buffer_keeps_the_final_character() {
    let terminated =
        |bytes| decode(TextDecoder::terminated(bytes, Encoding::Utf8, DecodeMode::Strict).unwrap());
    assert_eq!(terminated(b"\xC3\xA9".as_slice()), [0xE9]);
    assert_eq!(terminated(b"a\xE2\x82".as_slice()), [0x61, 0xFFFD]);
    assert_eq!(terminated(b"\xF0\x9F\x98\x80".as_slice()), [0x1F600]);
}

#[test]
fn a_lead_byte_above_f7_is_replaced() {
    assert_eq!(utf8(b"\xF8\x80\x80\x80a"), [0xFFFD, 0x61]);
}

#[test]
fn names_are_matched_exactly_as_c_spells_them() {
    for (name, encoding) in [
        ("UTF-8", Encoding::Utf8),
        ("csUTF8", Encoding::Utf8),
        ("csASCII", Encoding::UsAscii),
        ("us", Encoding::UsAscii),
        ("latin1", Encoding::Iso8859_1),
        ("cp819", Encoding::Iso8859_1),
        ("csTIS620", Encoding::Iso8859_11),
        ("csISO885913", Encoding::Iso8859_13),
        ("Latin-9", Encoding::Iso8859_15),
        ("csKOI8R", Encoding::Koi8R),
        ("csUnicode", Encoding::Ucs2),
    ] {
        assert_eq!(Encoding::from_name(name), encoding, "{name}");
    }
    for name in [
        "utf-8",
        "UTF8",
        "ASCII",
        "LATIN1",
        "L1",
        "CSKOI8R",
        "UCS-2",
        "latin7",
        "latin9",
        "ISO_8859-11",
        "ISO_8859-13",
    ] {
        assert_eq!(Encoding::from_name(name), Encoding::Unknown, "{name}");
    }
}
