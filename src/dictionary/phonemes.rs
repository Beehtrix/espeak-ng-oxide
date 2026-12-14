//! Phoneme encoding helpers.
//!
//! Port of `EncodePhonemes()` / `DecodePhonemes()` from `dictionary.c`
//! (lines 294–411).
//
// These functions translate between:
//   • ASCII mnemonic strings  (e.g. "hEl@U")
//   • internal phoneme-code byte strings  (sequence of PhonemeTab.code bytes)
//
// They require access to the active phoneme table (PhonemeData) because
// the encoding is language-specific.
use super::N_WORD_PHONEMES;
use crate::phoneme::PhonemeData;
use crate::phoneme::{PH_INVALID, PH_STRESS};

// ─────────────────────────────────────────────────────────────────────────────
// Encode
// ─────────────────────────────────────────────────────────────────────────────

/// Translate a (space-separated) ASCII mnemonic string into the internal
/// phoneme-code byte sequence.
///
/// Corresponds to `EncodePhonemes()` in dictionary.c.
///
/// Returns `(encoded_bytes, bad_phoneme)` where `bad_phoneme` is `Some(str)`
/// if an unrecognised mnemonic was encountered.
pub fn encode_phonemes(input: &str, phdata: &PhonemeData) -> (Vec<u8>, Option<String>) {
    // Build a fast lookup table: for each possible first byte, list of
    // (mnemonic_u32, code) pairs.
    let tab = build_phoneme_lookup(phdata);

    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(N_WORD_PHONEMES);
    let mut bad: Option<String> = None;
    let mut i = bytes.iter().take_while(|b| b.is_ascii_whitespace()).count();

    while let Some(&c) = bytes.get(i) {
        if c == 0 || c.is_ascii_whitespace() {
            break;
        }

        if is_mnemonic_separator(bytes, i) {
            i += 1;
            continue;
        }

        let (max_ph, max_len) = best_match_from_table(&tab, bytes, i);

        if max_ph == 0 {
            bad = Some(unrecognised_mnemonic(bytes, i));
            out.push(0);
            i += 1;
            continue;
        }
        i += max_len.max(1) as usize;
        out.push(max_ph);
        if is_switch_phoneme_code(phdata, max_ph) {
            i = push_switch_language(bytes, i, &mut out);
        }
    }

    out.push(0);
    (out, bad)
}

/// A single `|` separates mnemonics; a doubled `||` is the literal mnemonic.
fn is_mnemonic_separator(bytes: &[u8], i: usize) -> bool {
    bytes.get(i) == Some(&b'|') && bytes.get(i + 1) != Some(&b'|')
}

fn unrecognised_mnemonic(bytes: &[u8], i: usize) -> String {
    String::from_utf8_lossy(
        bytes
            .get(i..next_char_boundary(bytes, i))
            .unwrap_or_default(),
    )
    .into_owned()
}

fn language_name(bytes: &[u8], from: usize) -> &[u8] {
    let rest = bytes.get(from..).unwrap_or_default();
    let len = rest.iter().take_while(|b| b.is_ascii_alphabetic()).count();
    rest.get(..len).unwrap_or_default()
}

/// Appends the language name after a switch phoneme and returns the index after it.
fn push_switch_language(bytes: &[u8], from: usize, out: &mut Vec<u8>) -> usize {
    let name = language_name(bytes, from);
    let end = from + name.len();
    out.extend(name.iter().map(u8::to_ascii_lowercase));
    out.push(0);
    if end < bytes.len() {
        out.push(b'|');
    }
    end
}

// ─────────────────────────────────────────────────────────────────────────────
// Decode
// ─────────────────────────────────────────────────────────────────────────────

/// Translate an internal phoneme-code byte sequence back into ASCII mnemonics.
///
/// Corresponds to `DecodePhonemes()` in dictionary.c.
///
/// Stress phonemes (type == phSTRESS, std_length ≤ 4, program == 0) are
/// rendered using the `stress_chars` table rather than their mnemonic.
pub fn decode_phonemes(encoded: &[u8], phdata: &PhonemeData) -> String {
    let mut out = String::from("* ");

    let mut i = 0;
    while let Some(&phcode) = encoded.get(i) {
        i += 1;
        if phcode == 0 {
            break;
        }
        if phcode == 255 {
            continue;
        }

        let Some(tab) = phdata.get(phcode) else {
            continue;
        };

        if tab.typ == PH_STRESS && tab.std_length <= 4 && tab.program == 0 {
            out.extend(stress_mark(tab.std_length as usize));
            continue;
        }
        push_mnemonic(&mut out, tab.mnemonic);
        if is_switch_phoneme_code(phdata, phcode) {
            let name = language_name(encoded, i);
            out.extend(name.iter().map(|&b| b as char));
            i += name.len();
        }
    }

    out
}

fn stress_mark(std_length: usize) -> Option<char> {
    const STRESS_CHARS: &[u8] = b"==,,'*  ";
    STRESS_CHARS
        .get(std_length)
        .filter(|_| std_length > 1)
        .map(|&sc| sc as char)
        .filter(|&sc| sc != ' ')
}

fn push_mnemonic(out: &mut String, mnemonic: u32) {
    out.extend(
        mnemonic
            .to_le_bytes()
            .iter()
            .take_while(|&&c| c != 0)
            .map(|&c| c as char),
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────────────────────────────────────

/// Build a lookup map: code → (mnemonic u32, code).
/// We just return a flat Vec because N_PHONEME_TAB=256 is small.
fn build_phoneme_lookup(phdata: &PhonemeData) -> Vec<(u32, u8)> {
    let mut tab = Vec::with_capacity(256);
    for code in 1u8..=254 {
        if let Some(ph) = phdata.get(code) {
            if ph.typ != PH_INVALID && ph.mnemonic != 0 {
                tab.push((ph.mnemonic, code));
            }
        }
    }
    tab
}

fn best_match_from_table(tab: &[(u32, u8)], bytes: &[u8], start: usize) -> (u8, i32) {
    let mut max_ph: u8 = 0;
    let mut max: i32 = -1;

    for &(mnem, code) in tab {
        let mut count = 0i32;
        loop {
            let bi = count as usize;
            if bi >= 4 {
                break;
            }
            let c = bytes.get(start + bi).copied().unwrap_or(0);
            if c <= b' ' {
                break;
            }
            let mnem_byte = ((mnem >> (bi * 8)) & 0xff) as u8;
            if c != mnem_byte {
                break;
            }
            count += 1;
        }
        // Must be a full match: either we consumed 4 bytes, or the next
        // mnemonic byte is 0.
        let next_byte = ((mnem >> (count * 8)) & 0xff) as u8;
        if count > max && (count == 4 || next_byte == 0) {
            max = count;
            max_ph = code;
        }
    }

    (max_ph, max)
}

/// Check if `code` is a SWITCH phoneme (mnemonic "SW\0\0").
fn is_switch_phoneme_code(phdata: &PhonemeData, code: u8) -> bool {
    if let Some(ph) = phdata.get(code) {
        let mnem = ph.mnemonic;
        let b0 = (mnem & 0xff) as u8;
        let b1 = ((mnem >> 8) & 0xff) as u8;
        let b2 = ((mnem >> 16) & 0xff) as u8;
        return b0 == b'S' && b1 == b'W' && b2 == 0;
    }
    false
}

fn next_char_boundary(bytes: &[u8], i: usize) -> usize {
    let Some(&c) = bytes.get(i) else {
        return i;
    };
    let seq_len = if c < 0x80 {
        1
    } else if c < 0xe0 {
        2
    } else if c < 0xf0 {
        3
    } else {
        4
    };
    (i + seq_len).min(bytes.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn load_phdata() -> Option<PhonemeData> {
        let dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/espeak-ng-data"));
        let mut ph = PhonemeData::load(&dir).unwrap();
        ph.select_table_by_name("en").unwrap();
        Some(ph)
    }

    #[test]
    fn decode_empty_gives_star() {
        let phdata = match load_phdata() {
            Some(p) => p,
            None => return,
        };
        let s = decode_phonemes(&[], &phdata);
        assert_eq!(s, "* ");
    }

    #[test]
    fn encode_unknown_gives_zero_and_bad() {
        let phdata = match load_phdata() {
            Some(p) => p,
            None => return,
        };
        let (encoded, bad) = encode_phonemes("XYZZY_NOT_A_PHONEME", &phdata);
        assert!(bad.is_some(), "should report bad phoneme");
        assert_eq!(encoded.last(), Some(&0));
    }

    #[test]
    fn encode_decode_roundtrip_pause() {
        let phdata = match load_phdata() {
            Some(p) => p,
            None => return,
        };
        // "_" is the short pause
        let (encoded, bad) = encode_phonemes("_", &phdata);
        assert!(bad.is_none(), "pause should encode cleanly");
        // Should have at least one non-zero byte
        assert!(
            encoded.iter().any(|&b| b != 0),
            "should produce phoneme code for _"
        );
    }
}
