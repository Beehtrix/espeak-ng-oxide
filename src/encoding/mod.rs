//! Text encoding detection and decoding.
//!
//! Rust port of `encoding.c` and `encoding.h`.
//!
//! The C original uses a vtable of function pointers (`espeak_ng_TEXT_DECODER`).
//! Here we use an enum + method dispatch instead, which is idiomatic Rust and
//! avoids `unsafe`.
//!
//! # Supported encodings
//! UTF-8, US-ASCII, ISO-8859-1 through -16, KOI8-R, ISCII, UCS-2.
//!
//! # Example
//! ```rust
//! use espeak_ng::encoding::{Encoding, TextDecoder, DecodeMode};
//!
//! let enc = Encoding::from_name("UTF-8");
//! assert_eq!(enc, Encoding::Utf8);
//!
//! let mut dec = TextDecoder::utf8("héllo".as_bytes());
//! let codepoints = dec.collect_codepoints();
//! assert_eq!(codepoints[0], 'h' as u32);
//! ```
pub mod codepages;

use crate::error::{Error, Result};

// ---------------------------------------------------------------------------
// Encoding enum
// ---------------------------------------------------------------------------

/// Text encoding, mirroring `espeak_ng_ENCODING` from `encoding.h`.
///
/// Variants are in the same order as the C enum so that casting a raw integer
/// (e.g. from a binary data file) to `Encoding` works correctly.
///
/// Use [`Encoding::from_name`] to resolve an IANA/MIME name, and
/// [`TextDecoder`] to decode byte streams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
#[allow(missing_docs)] // variant names match standard ISO/IANA charset names
pub enum Encoding {
    /// Encoding not recognised.
    Unknown = 0,
    /// 7-bit US-ASCII.
    UsAscii = 1,
    /// ISO-8859-1 (Latin-1 — Western European).
    Iso8859_1 = 2,
    /// ISO-8859-2 (Latin-2 — Central European).
    Iso8859_2 = 3,
    /// ISO-8859-3 (Latin-3 — South European).
    Iso8859_3 = 4,
    /// ISO-8859-4 (Latin-4 — North European).
    Iso8859_4 = 5,
    /// ISO-8859-5 (Cyrillic).
    Iso8859_5 = 6,
    /// ISO-8859-6 (Arabic).
    Iso8859_6 = 7,
    /// ISO-8859-7 (Greek).
    Iso8859_7 = 8,
    /// ISO-8859-8 (Hebrew).
    Iso8859_8 = 9,
    /// ISO-8859-9 (Latin-5 — Turkish).
    Iso8859_9 = 10,
    /// ISO-8859-10 (Latin-6 — Nordic).
    Iso8859_10 = 11,
    /// ISO-8859-11 (Thai).
    Iso8859_11 = 12,
    /// ISO-8859-13 (Latin-7 — Baltic Rim).  Note: 12 is not a valid ISO-8859 number.
    Iso8859_13 = 13,
    /// ISO-8859-14 (Latin-8 — Celtic).
    Iso8859_14 = 14,
    /// ISO-8859-15 (Latin-9 — Western European with €).
    Iso8859_15 = 15,
    /// ISO-8859-16 (Latin-10 — South-Eastern European).
    Iso8859_16 = 16,
    /// KOI8-R (Russian Cyrillic).
    Koi8R = 17,
    /// ISCII (Indian scripts).
    Iscii = 18,
    /// UTF-8 Unicode.
    Utf8 = 19,
    /// UCS-2 little-endian (16-bit Unicode, no surrogates).
    Ucs2 = 20,
}

impl Encoding {
    /// Resolve an encoding from its IANA/MIME name.
    ///
    /// Mirrors `espeak_ng_EncodingFromName()` in encoding.c: the names of the
    /// `mnem_encoding[]` table, compared exactly.
    pub fn from_name(name: &str) -> Self {
        match name {
            "ANSI_X3.4-1968" | "ANSI_X3.4-1986" | "IBM367" | "ISO_646.irv:1991" | "ISO646-US"
            | "US-ASCII" | "cp367" | "csASCII" | "iso-ir-6" | "us" => Encoding::UsAscii,
            "IBM819" | "ISO_8859-1" | "ISO_8859-1:1987" | "ISO-8859-1" | "cp819"
            | "csISOLatin1" | "iso-ir-100" | "latin1" | "l1" => Encoding::Iso8859_1,
            "ISO_8859-2" | "ISO_8859-2:1987" | "ISO-8859-2" | "csISOLatin2" | "iso-ir-101"
            | "latin2" | "l2" => Encoding::Iso8859_2,
            "ISO_8859-3" | "ISO_8859-3:1988" | "ISO-8859-3" | "csISOLatin3" | "iso-ir-109"
            | "latin3" | "l3" => Encoding::Iso8859_3,
            "ISO_8859-4" | "ISO_8859-4:1988" | "ISO-8859-4" | "csISOLatin4" | "iso-ir-110"
            | "latin4" | "l4" => Encoding::Iso8859_4,
            "ISO_8859-5" | "ISO_8859-5:1988" | "ISO-8859-5" | "csISOLatinCyrillic" | "cyrillic"
            | "iso-ir-144" => Encoding::Iso8859_5,
            "ASMO-708" | "ECMA-114" | "ISO_8859-6" | "ISO_8859-6:1987" | "ISO-8859-6"
            | "csISOLatinArabic" | "arabic" | "iso-ir-127" => Encoding::Iso8859_6,
            "ECMA-118" | "ELOT_928" | "ISO_8859-7" | "ISO_8859-7:1987" | "ISO-8859-7"
            | "csISOLatinGreek" | "greek" | "greek8" | "iso-ir-126" => Encoding::Iso8859_7,
            "ISO_8859-8" | "ISO_8859-8:1988" | "ISO-8859-8" | "csISOLatinHebrew" | "hebrew"
            | "iso-ir-138" => Encoding::Iso8859_8,
            "ISO_8859-9" | "ISO_8859-9:1989" | "ISO-8859-9" | "csISOLatin5" | "iso-ir-148"
            | "latin5" | "l5" => Encoding::Iso8859_9,
            "ISO_8859-10" | "ISO_8859-10:1992" | "ISO-8859-10" | "csISOLatin6" | "iso-ir-157"
            | "latin6" | "l6" => Encoding::Iso8859_10,
            "ISO-8859-11" | "TIS-620" | "csTIS620" => Encoding::Iso8859_11,
            "ISO-8859-13" | "csISO885913" => Encoding::Iso8859_13,
            "ISO_8859-14" | "ISO_8859-14:1998" | "ISO-8859-14" | "csISO885914" | "iso-celtic"
            | "iso-ir-199" | "latin8" | "l8" => Encoding::Iso8859_14,
            "ISO_8859-15" | "ISO-8859-15" | "Latin-9" | "csISO885915" => Encoding::Iso8859_15,
            "ISO_8859-16" | "ISO_8859-16:2001" | "ISO-8859-16" | "csISO885916" | "iso-ir-226"
            | "latin10" | "l10" => Encoding::Iso8859_16,
            "KOI8-R" | "csKOI8R" => Encoding::Koi8R,
            "ISCII" => Encoding::Iscii,
            "UTF-8" | "csUTF8" => Encoding::Utf8,
            "ISO-10646-UCS-2" | "csUnicode" => Encoding::Ucs2,
            _ => Encoding::Unknown,
        }
    }

    /// Returns `true` if this is a single-byte encoding (includes ASCII).
    pub fn is_single_byte(self) -> bool {
        matches!(
            self,
            Encoding::UsAscii
                | Encoding::Iso8859_1
                | Encoding::Iso8859_2
                | Encoding::Iso8859_3
                | Encoding::Iso8859_4
                | Encoding::Iso8859_5
                | Encoding::Iso8859_6
                | Encoding::Iso8859_7
                | Encoding::Iso8859_8
                | Encoding::Iso8859_9
                | Encoding::Iso8859_10
                | Encoding::Iso8859_11
                | Encoding::Iso8859_13
                | Encoding::Iso8859_14
                | Encoding::Iso8859_15
                | Encoding::Iso8859_16
                | Encoding::Koi8R
                | Encoding::Iscii
        )
    }

    /// Return the codepage table for single-byte encodings, if one exists.
    /// The table maps bytes 0x80–0xFF (index = byte - 0x80) to Unicode codepoints.
    pub fn codepage(self) -> Option<&'static [u16; 128]> {
        use codepages::*;
        match self {
            Encoding::Iso8859_1 => Some(&ISO_8859_1),
            Encoding::Iso8859_2 => Some(&ISO_8859_2),
            Encoding::Iso8859_3 => Some(&ISO_8859_3),
            Encoding::Iso8859_4 => Some(&ISO_8859_4),
            Encoding::Iso8859_5 => Some(&ISO_8859_5),
            Encoding::Iso8859_6 => Some(&ISO_8859_6),
            Encoding::Iso8859_7 => Some(&ISO_8859_7),
            Encoding::Iso8859_8 => Some(&ISO_8859_8),
            Encoding::Iso8859_9 => Some(&ISO_8859_9),
            Encoding::Iso8859_10 => Some(&ISO_8859_10),
            Encoding::Iso8859_11 => Some(&ISO_8859_11),
            Encoding::Iso8859_13 => Some(&ISO_8859_13),
            Encoding::Iso8859_14 => Some(&ISO_8859_14),
            Encoding::Iso8859_15 => Some(&ISO_8859_15),
            Encoding::Iso8859_16 => Some(&ISO_8859_16),
            Encoding::Koi8R => Some(&KOI8_R),
            Encoding::Iscii => Some(&ISCII),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Replacement character
// ---------------------------------------------------------------------------

/// Unicode Replacement Character U+FFFD, used for invalid sequences.
pub const REPLACEMENT_CHAR: u32 = 0xFFFD;

// ---------------------------------------------------------------------------
// UTF-8 decoding (standalone, stateless)
// ---------------------------------------------------------------------------

/// Decode one UTF-8 codepoint from `buf`.
///
/// Returns `(codepoint, bytes_consumed)`.  A truncated sequence yields U+FFFD
/// and consumes all of `buf`.  A bad tail byte yields U+FFFD and consumes the
/// bytes before it, so the caller decodes it again.
///
/// Mirrors `string_decoder_getc_utf_8()` in encoding.c, including the
/// "I umlaut a half" workaround: a complete 3-byte sequence for U+FFFD yields U+001A.
///
/// # Panics
/// Panics in debug builds if `buf` is empty.
pub fn utf8_decode_one(buf: &[u8]) -> (u32, usize) {
    debug_assert!(!buf.is_empty(), "utf8_decode_one called on empty buffer");

    let Some(&lead) = buf.first() else {
        return (REPLACEMENT_CHAR, 0);
    };
    let len = sequence_len(lead);
    if len == 1 {
        let cp = if lead < 0x80 {
            u32::from(lead)
        } else {
            REPLACEMENT_CHAR
        };
        return (cp, 1);
    }
    if buf.len() < len {
        return (REPLACEMENT_CHAR, buf.len());
    }
    let tail = buf.get(1..len).unwrap_or_default();
    if let Some(good) = tail.iter().position(|&b| b & 0xC0 != 0x80) {
        return (REPLACEMENT_CHAR, good + 1);
    }
    // C keeps four lead bits for a 4-byte sequence, so leads above F7 overflow.
    let lead_mask = if len == 2 { 0x1F } else { 0x0F };
    let cp = tail.iter().fold(u32::from(lead) & lead_mask, |cp, &b| {
        (cp << 6) | u32::from(b & 0x3F)
    });
    (c_value(cp, len), len)
}

/// The number of bytes C reads for a sequence that starts with `lead`.
fn sequence_len(lead: u8) -> usize {
    match lead >> 4 {
        0xC | 0xD => 2,
        0xE => 3,
        0xF => 4,
        _ => 1,
    }
}

fn c_value(cp: u32, len: usize) -> u32 {
    match cp {
        REPLACEMENT_CHAR if len == 3 => 0x001A,
        0..=0x10_FFFF => cp,
        _ => REPLACEMENT_CHAR,
    }
}

/// Encode a Unicode codepoint as UTF-8.
///
/// Mirrors `utf8_out()` / `out_ptr` logic from various files.
/// Returns the number of bytes written into `buf` (1–4), or `None`, writing
/// nothing, when `cp` is not a Unicode scalar value or `buf` is too small.
pub fn utf8_encode_one(cp: u32, buf: &mut [u8]) -> Option<usize> {
    let ch = char::from_u32(cp)?;
    let len = ch.len_utf8();
    let out = buf.get_mut(..len)?;
    ch.encode_utf8(out);
    Some(len)
}

// ---------------------------------------------------------------------------
// TextDecoder – the main streaming decoder
// ---------------------------------------------------------------------------

/// Decoding mode, controlling how the auto-detection heuristic works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeMode {
    /// Strict: use exactly the encoding provided, no auto-detection.
    Strict,
    /// Auto: try UTF-8 first; fall back to the provided single-byte encoding
    /// on the first invalid byte (mirrors `espeakCHARS_AUTO`).
    Auto,
}

/// A streaming text decoder that produces Unicode codepoints from an in-memory
/// byte slice.
///
/// Mirrors the `espeak_ng_TEXT_DECODER` C struct + its associated functions.
///
/// The decoder borrows the input slice for its lifetime so no allocation is
/// needed.
pub struct TextDecoder<'a> {
    buf: &'a [u8],
    pos: usize,
    encoding: Encoding,
    mode: DecodeMode,
    /// When `mode == Auto` and we have fallen back to the codepage, this flag
    /// records that the switch has happened so we stop trying UTF-8.
    fell_back: bool,
    /// A NUL follows `buf`.
    nul_follows: bool,
}

impl<'a> TextDecoder<'a> {
    /// Create a decoder for text that a NUL follows, as when C is given the
    /// length -1.  The NUL is not part of `buf` and is not decoded.
    pub fn terminated(buf: &'a [u8], encoding: Encoding, mode: DecodeMode) -> Result<Self> {
        Ok(TextDecoder {
            nul_follows: true,
            ..Self::new(buf, encoding, mode)?
        })
    }

    /// Create a new decoder for `buf` with the given `encoding` and `mode`.
    ///
    /// Nothing follows `buf`, so a multibyte UTF-8 character that ends it
    /// decodes to U+FFFD, as in C.  Use [`TextDecoder::terminated`] for a whole
    /// string.
    pub fn new(buf: &'a [u8], encoding: Encoding, mode: DecodeMode) -> Result<Self> {
        if encoding == Encoding::Unknown {
            return Err(Error::UnknownTextEncoding(
                "cannot decode with Encoding::Unknown".to_string(),
            ));
        }
        Ok(TextDecoder {
            buf,
            pos: 0,
            encoding,
            mode,
            fell_back: false,
            nul_follows: false,
        })
    }

    /// Convenience: UTF-8 strict decoder (the most common case).
    pub fn utf8(buf: &'a [u8]) -> Self {
        TextDecoder {
            buf,
            pos: 0,
            encoding: Encoding::Utf8,
            mode: DecodeMode::Strict,
            fell_back: false,
            nul_follows: false,
        }
    }

    /// Returns `true` when all bytes have been consumed.
    pub fn is_eof(&self) -> bool {
        self.pos >= self.buf.len()
    }

    /// Remaining bytes (useful for slicing the original buffer).
    pub fn remaining(&self) -> &[u8] {
        self.buf.get(self.pos..).unwrap_or_default()
    }

    /// Peek at the next codepoint without advancing the position.
    pub fn peek(&self) -> Option<u32> {
        if self.is_eof() {
            return None;
        }
        // We clone just the position to avoid borrowing issues.
        let mut clone = TextDecoder {
            buf: self.buf,
            pos: self.pos,
            encoding: self.encoding,
            mode: self.mode,
            fell_back: self.fell_back,
            nul_follows: self.nul_follows,
        };
        clone.next_codepoint()
    }

    /// Consume and return the next codepoint, or `None` at EOF.
    pub fn next_codepoint(&mut self) -> Option<u32> {
        if self.is_eof() {
            return None;
        }
        let cp = self.decode_one();
        Some(cp)
    }

    /// Collect all remaining codepoints into a `Vec`.
    pub fn collect_codepoints(&mut self) -> Vec<u32> {
        let mut out = Vec::with_capacity(self.buf.len() - self.pos);
        while let Some(cp) = self.next_codepoint() {
            if cp == 0 {
                break; // null-terminated, as the C code does
            }
            out.push(cp);
        }
        out
    }

    /// Collect and decode to a Rust `String` (replacing invalid codepoints
    /// with U+FFFD, mirroring C behaviour).
    pub fn decode_to_string(&mut self) -> String {
        let codepoints = self.collect_codepoints();
        codepoints
            .into_iter()
            .map(|cp| char::from_u32(cp).unwrap_or('\u{FFFD}'))
            .collect()
    }

    // ----- private ----------------------------------------------------------

    fn decode_one(&mut self) -> u32 {
        match self.encoding {
            Encoding::UsAscii => self.decode_ascii(),
            Encoding::Utf8 => self.decode_utf8(),
            Encoding::Ucs2 => self.decode_ucs2(),
            enc if enc.is_single_byte() => {
                if self.mode == DecodeMode::Auto && !self.fell_back {
                    self.decode_auto()
                } else {
                    self.decode_codepage()
                }
            }
            _ => {
                self.pos += 1;
                REPLACEMENT_CHAR
            }
        }
    }

    fn decode_ascii(&mut self) -> u32 {
        let Some(&b) = self.buf.get(self.pos) else {
            return REPLACEMENT_CHAR;
        };
        self.pos += 1;
        if b < 0x80 {
            b as u32
        } else {
            REPLACEMENT_CHAR
        }
    }

    /// The next UTF-8 character and its length.  C treats a multibyte sequence
    /// that reaches the end of its buffer as truncated, even when complete,
    /// unless a NUL follows it.
    fn next_utf8(&self) -> (u32, usize) {
        let rest = self.remaining();
        let Some(&lead) = rest.first() else {
            return (REPLACEMENT_CHAR, 0);
        };
        let len = sequence_len(lead);
        if len > 1 && rest.len() + usize::from(self.nul_follows) <= len {
            return (REPLACEMENT_CHAR, rest.len());
        }
        utf8_decode_one(rest)
    }

    fn decode_utf8(&mut self) -> u32 {
        let (cp, consumed) = self.next_utf8();
        self.pos += consumed;
        cp
    }

    fn decode_codepage(&mut self) -> u32 {
        let Some(&b) = self.buf.get(self.pos) else {
            return REPLACEMENT_CHAR;
        };
        self.pos += 1;
        if b < 0x80 {
            b as u32
        } else {
            self.encoding
                .codepage()
                .and_then(|table| table.get(usize::from(b - 0x80)))
                .map_or(REPLACEMENT_CHAR, |&c| u32::from(c))
        }
    }

    /// Auto mode: try UTF-8; on first failure, switch to the codepage.
    /// Mirrors `string_decoder_getc_auto()` in encoding.c.
    fn decode_auto(&mut self) -> u32 {
        let (cp, consumed) = self.next_utf8();
        if cp == REPLACEMENT_CHAR {
            // UTF-8 failed; fall back permanently to the codepage
            self.fell_back = true;
            self.decode_codepage()
        } else {
            self.pos += consumed;
            cp
        }
    }

    fn decode_ucs2(&mut self) -> u32 {
        let (Some(&lo), Some(&hi)) = (self.buf.get(self.pos), self.buf.get(self.pos + 1)) else {
            self.pos = self.buf.len();
            return REPLACEMENT_CHAR;
        };
        self.pos += 2;
        u32::from(lo) | (u32::from(hi) << 8)
    }
}

// ---------------------------------------------------------------------------
// Iterator impl
// ---------------------------------------------------------------------------

impl<'a> Iterator for TextDecoder<'a> {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        if self.is_eof() {
            return None;
        }
        let cp = self.decode_one();
        if cp == 0 {
            // null terminator – signal end like the C code does
            self.pos = self.buf.len();
            return None;
        }
        Some(cp)
    }
}

// ---------------------------------------------------------------------------
// Convenience free functions (mirrors the C public API)
// ---------------------------------------------------------------------------

/// Decode a whole UTF-8 string held in a byte slice.
///
/// Invalid sequences are replaced as C replaces them in a NUL-terminated
/// string.
pub fn decode_utf8_to_string(bytes: &[u8]) -> String {
    let mut dec = TextDecoder {
        nul_follows: true,
        ..TextDecoder::utf8(bytes)
    };
    dec.decode_to_string()
}

/// Decode a whole string held in a byte slice with the given encoding.
pub fn decode_to_string(bytes: &[u8], encoding: Encoding) -> Result<String> {
    let mut dec = TextDecoder::terminated(bytes, encoding, DecodeMode::Strict)?;
    Ok(dec.decode_to_string())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // ---- utf8_decode_one ---------------------------------------------------

    #[test]
    fn utf8_decode_ascii_range() {
        for b in 0u8..0x80 {
            let (cp, n) = utf8_decode_one(&[b]);
            assert_eq!(cp, b as u32, "ascii byte 0x{b:02x}");
            assert_eq!(n, 1);
        }
    }

    #[test]
    fn utf8_decode_two_byte() {
        // U+00E9 LATIN SMALL LETTER E WITH ACUTE  →  0xC3 0xA9
        let (cp, n) = utf8_decode_one(&[0xC3, 0xA9]);
        assert_eq!(cp, 0x00E9);
        assert_eq!(n, 2);
    }

    #[test]
    fn utf8_decode_three_byte() {
        // U+20AC EURO SIGN  →  0xE2 0x82 0xAC
        let (cp, n) = utf8_decode_one(&[0xE2, 0x82, 0xAC]);
        assert_eq!(cp, 0x20AC);
        assert_eq!(n, 3);
    }

    #[test]
    fn utf8_decode_four_byte() {
        // U+1F600 GRINNING FACE  →  0xF0 0x9F 0x98 0x80
        let (cp, n) = utf8_decode_one(&[0xF0, 0x9F, 0x98, 0x80]);
        assert_eq!(cp, 0x1F600);
        assert_eq!(n, 4);
    }

    #[test]
    fn utf8_decode_overlong_replacement() {
        // Continuation byte in lead position → replacement char, skip 1
        let (cp, n) = utf8_decode_one(&[0x80]);
        assert_eq!(cp, REPLACEMENT_CHAR);
        assert_eq!(n, 1);
    }

    #[test]
    fn utf8_decode_bad_continuation() {
        // Lead byte says 2-byte, but second byte is ASCII (not 10xxxxxx)
        let (cp, n) = utf8_decode_one(&[0xC3, 0x20]);
        assert_eq!(cp, REPLACEMENT_CHAR);
        assert_eq!(n, 1);
    }

    #[test]
    fn utf8_decode_codepoint_max() {
        // U+10FFFF — maximum valid codepoint (4 bytes)
        let (cp, n) = utf8_decode_one(&[0xF4, 0x8F, 0xBF, 0xBF]);
        assert_eq!(cp, 0x10FFFF);
        assert_eq!(n, 4);
    }

    #[test]
    fn utf8_decode_above_max_is_replacement() {
        // Byte pattern that would give cp > 0x10FFFF  (0xF4 0x90 0x80 0x80 → U+110000)
        let (cp, _) = utf8_decode_one(&[0xF4, 0x90, 0x80, 0x80]);
        assert_eq!(cp, REPLACEMENT_CHAR);
    }

    #[test]
    fn utf8_decode_iumlaut_half_bug_workaround() {
        // The C code maps U+FFFD from a 3-byte sequence to U+001A.
        // The 3-byte encoding of U+FFFD is EF BF BD.
        let (cp, n) = utf8_decode_one(&[0xEF, 0xBF, 0xBD]);
        // Normal: should be 0xFFFD but the C workaround makes it 0x001A
        assert_eq!(
            cp, 0x001A,
            "expected the C workaround U+001A, got 0x{cp:04x}"
        );
        assert_eq!(n, 3);
    }

    // ---- round-trip --------------------------------------------------------

    #[test]
    fn utf8_roundtrip_bmp() {
        let mut buf = [0u8; 4];
        // A selection of BMP codepoints including surrogates (which are invalid
        // in UTF-8 but let's not crash on them).
        for cp in [0u32, 0x41, 0xFF, 0x100, 0x7FF, 0x800, 0xFFFE, 0xFFFF] {
            if let Some(ch) = char::from_u32(cp) {
                let s = ch.encode_utf8(&mut buf);
                let (decoded, _) = utf8_decode_one(s.as_bytes());
                // Account for the C workaround: U+FFFD maps to U+001A in 3-byte
                let expected = if cp == 0xFFFD { 0x001A } else { cp };
                assert_eq!(decoded, expected, "cp=U+{cp:04X}");
            }
        }
    }

    // ---- utf8_encode_one ---------------------------------------------------

    #[test]
    fn utf8_encode_ascii() {
        let mut buf = [0u8; 4];
        assert_eq!(utf8_encode_one(b'A' as u32, &mut buf), Some(1));
        assert_eq!(buf[0], b'A');
    }

    #[test]
    fn utf8_encode_two_byte() {
        let mut buf = [0u8; 4];
        let n = utf8_encode_one(0x00E9, &mut buf); // é
        assert_eq!(n, Some(2));
        assert_eq!(&buf[..2], &[0xC3, 0xA9]);
    }

    #[test]
    fn utf8_encode_three_byte() {
        let mut buf = [0u8; 4];
        let n = utf8_encode_one(0x20AC, &mut buf); // €
        assert_eq!(n, Some(3));
        assert_eq!(&buf[..3], &[0xE2, 0x82, 0xAC]);
    }

    #[test]
    fn utf8_encode_four_byte() {
        let mut buf = [0u8; 4];
        let n = utf8_encode_one(0x1F600, &mut buf); // 😀
        assert_eq!(n, Some(4));
        assert_eq!(&buf[..4], &[0xF0, 0x9F, 0x98, 0x80]);
    }

    #[test]
    fn utf8_encode_refuses_a_short_buffer() {
        for (cp, needed) in [(0x41, 1), (0xE9, 2), (0x20AC, 3), (0x1F600, 4)] {
            let mut buf = [0u8; 4];

            let written = utf8_encode_one(cp, &mut buf[..needed - 1]);

            assert_eq!((written, buf), (None, [0u8; 4]), "cp=U+{cp:04X}");
        }
    }

    #[test]
    fn utf8_encode_refuses_a_code_point_that_is_not_a_scalar_value() {
        for cp in [0xD800, 0xDFFF, 0x11_0000, u32::MAX] {
            let mut buf = [0u8; 4];

            assert_eq!(utf8_encode_one(cp, &mut buf), None, "cp={cp:#X}");
        }
    }

    // ---- Encoding::from_name -----------------------------------------------

    #[test]
    fn encoding_from_name_utf8() {
        assert_eq!(Encoding::from_name("UTF-8"), Encoding::Utf8);
        assert_eq!(Encoding::from_name("csUTF8"), Encoding::Utf8);
        assert_eq!(Encoding::from_name("UTF8"), Encoding::Unknown);
        assert_eq!(Encoding::from_name("utf-8"), Encoding::Unknown);
    }

    #[test]
    fn encoding_from_name_ascii_aliases() {
        for alias in &["csASCII", "US-ASCII", "ANSI_X3.4-1968", "IBM367"] {
            assert_eq!(
                Encoding::from_name(alias),
                Encoding::UsAscii,
                "alias: {alias}"
            );
        }
    }

    #[test]
    fn encoding_from_name_latin1_aliases() {
        for alias in &["ISO-8859-1", "ISO_8859-1", "latin1", "l1", "IBM819"] {
            assert_eq!(
                Encoding::from_name(alias),
                Encoding::Iso8859_1,
                "alias: {alias}"
            );
        }
    }

    #[test]
    fn encoding_from_name_koi8r() {
        assert_eq!(Encoding::from_name("KOI8-R"), Encoding::Koi8R);
        assert_eq!(Encoding::from_name("csKOI8R"), Encoding::Koi8R);
    }

    #[test]
    fn encoding_from_name_unknown() {
        assert_eq!(Encoding::from_name("bogus"), Encoding::Unknown);
        assert_eq!(Encoding::from_name(""), Encoding::Unknown);
        assert_eq!(Encoding::from_name("SHIFT_JIS"), Encoding::Unknown); // not supported
    }

    // ---- codepage tables ---------------------------------------------------

    #[test]
    fn iso8859_1_is_identity() {
        // ISO-8859-1 bytes 0x80–0xFF should map 1-to-1 to Unicode.
        let table = Encoding::Iso8859_1.codepage().unwrap();
        for (i, &cp) in table.iter().enumerate().take(128) {
            assert_eq!(cp as usize, i + 0x80, "byte 0x{:02X}", i + 0x80);
        }
    }

    #[test]
    fn iso8859_15_euro_sign() {
        // In ISO-8859-15 byte 0xA4 is U+20AC EURO SIGN (not U+00A4 as in ISO-8859-1).
        let table = Encoding::Iso8859_15.codepage().unwrap();
        let idx = 0xA4usize - 0x80; // = 36
        assert_eq!(table[idx], 0x20AC);
    }

    #[test]
    fn koi8r_sample() {
        // The espeak-ng KOI8-R table actually contains ISO-8859-16 data
        // (a quirk of the C implementation we faithfully reproduce).
        // At byte 0xC1 the C table returns U+00C1 (LATIN CAPITAL A WITH ACUTE).
        let table = Encoding::Koi8R.codepage().unwrap();
        let idx = 0xC1usize - 0x80; // = 65
        assert_eq!(
            table[idx], 0x00C1,
            "espeak-ng KOI8-R table at 0xC1 should be U+00C1 (mirrors C source)"
        );
    }

    // ---- TextDecoder -------------------------------------------------------

    #[test]
    fn text_decoder_utf8_hello() {
        let input = b"hello";
        let codepoints: Vec<u32> = TextDecoder::utf8(input).collect();
        assert_eq!(
            codepoints,
            vec![
                b'h' as u32,
                b'e' as u32,
                b'l' as u32,
                b'l' as u32,
                b'o' as u32
            ]
        );
    }

    #[test]
    fn text_decoder_utf8_multibyte() {
        // "café" = c a f U+00E9
        let input = "café".as_bytes();
        let codepoints: Vec<u32> =
            TextDecoder::terminated(input, Encoding::Utf8, DecodeMode::Strict)
                .unwrap()
                .collect();
        assert_eq!(
            codepoints,
            vec![b'c' as u32, b'a' as u32, b'f' as u32, 0x00E9]
        );
    }

    #[test]
    fn text_decoder_null_terminates() {
        let input = b"hi\x00world";
        let codepoints: Vec<u32> = TextDecoder::utf8(input).collect();
        // Should stop at the null byte
        assert_eq!(codepoints, vec![b'h' as u32, b'i' as u32]);
    }

    #[test]
    fn text_decoder_iso8859_1() {
        // byte 0xE9 in ISO-8859-1 → U+00E9 (é)
        let input = &[0xE9u8];
        let mut dec = TextDecoder::new(input, Encoding::Iso8859_1, DecodeMode::Strict).unwrap();
        let cp = dec.next_codepoint().unwrap();
        assert_eq!(cp, 0x00E9);
    }

    #[test]
    fn text_decoder_iso8859_15_euro() {
        // byte 0xA4 in ISO-8859-15 → U+20AC (€)
        let input = &[0xA4u8];
        let mut dec = TextDecoder::new(input, Encoding::Iso8859_15, DecodeMode::Strict).unwrap();
        let cp = dec.next_codepoint().unwrap();
        assert_eq!(cp, 0x20AC);
    }

    #[test]
    fn text_decoder_ascii_rejects_high_bytes() {
        let input = &[0x80u8];
        let mut dec = TextDecoder::new(input, Encoding::UsAscii, DecodeMode::Strict).unwrap();
        let cp = dec.next_codepoint().unwrap();
        assert_eq!(cp, REPLACEMENT_CHAR);
    }

    #[test]
    fn text_decoder_auto_mode_utf8_first() {
        // "hello" in UTF-8 – auto mode should use UTF-8 cleanly
        let mut dec = TextDecoder::new(
            b"hi",
            Encoding::Iso8859_1, // fallback encoding
            DecodeMode::Auto,
        )
        .unwrap();
        assert_eq!(dec.next_codepoint(), Some(b'h' as u32));
        assert_eq!(dec.next_codepoint(), Some(b'i' as u32));
        assert!(!dec.fell_back, "should not have fallen back");
    }

    #[test]
    fn text_decoder_auto_mode_fallback_on_bad_utf8() {
        // 0xA4 is not valid UTF-8 lead byte; in auto mode with ISO-8859-15
        // it should fall back to the codepage and return U+20AC.
        let mut dec = TextDecoder::new(&[0xA4u8], Encoding::Iso8859_15, DecodeMode::Auto).unwrap();
        let cp = dec.next_codepoint().unwrap();
        assert_eq!(cp, 0x20AC, "expected euro sign U+20AC");
        assert!(dec.fell_back, "should have fallen back to codepage");
    }

    #[test]
    fn text_decoder_ucs2_hello() {
        // "Hi" in little-endian UCS-2: 0x48 0x00 0x69 0x00
        let input = &[0x48u8, 0x00, 0x69, 0x00];
        let codepoints: Vec<u32> = TextDecoder::new(input, Encoding::Ucs2, DecodeMode::Strict)
            .unwrap()
            .collect();
        assert_eq!(codepoints, vec![b'H' as u32, b'i' as u32]);
    }

    #[test]
    fn text_decoder_eof_flag() {
        let mut dec = TextDecoder::utf8(b"x");
        assert!(!dec.is_eof());
        dec.next_codepoint();
        assert!(dec.is_eof());
    }

    #[test]
    fn decode_utf8_to_string_emoji() {
        let s = "😀 world";
        let decoded = decode_utf8_to_string(s.as_bytes());
        assert_eq!(decoded, s);
    }

    #[test]
    fn decode_to_string_iso8859_1_cafe() {
        // "café" in ISO-8859-1 = b"caf\xE9"
        let input = b"caf\xE9";
        let s = decode_to_string(input, Encoding::Iso8859_1).unwrap();
        assert_eq!(s, "café");
    }

    #[test]
    fn decoder_error_on_unknown_encoding() {
        let result = TextDecoder::new(b"x", Encoding::Unknown, DecodeMode::Strict);
        assert!(result.is_err());
    }
}
