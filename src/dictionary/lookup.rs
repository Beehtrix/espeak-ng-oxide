//! Word-list lookup: `HashDictionary` + `LookupDict2` / `LookupDictList`.
//!
//! C equivalents: `HashDictionary()`, `LookupDict2()`, `LookupDictList()`
//! in `dictionary.c`.
use super::file::Dictionary;
use super::flags::{DictFlags1, DictFlags2};
use super::transpose::transpose_alphabet;
use super::N_WORD_BYTES;

// ─────────────────────────────────────────────────────────────────────────────
// Hash function (must be bit-identical to C)
// ─────────────────────────────────────────────────────────────────────────────

/// Compute the 10-bit hash used to index `dict_hashtab`.
///
/// Equivalent to C's `HashDictionary()`:
/// ```c
/// while ((c = (*string++ & 0xff)) != 0) {
///     hash = hash * 8 + c;
///     hash = (hash & 0x3ff) ^ (hash >> 8);
///     chars++;
/// }
/// return (hash + chars) & 0x3ff;
/// ```
pub fn hash_word(word: &[u8]) -> usize {
    let mut hash: u32 = 0;
    let mut chars: u32 = 0;
    for &c in word {
        if c == 0 {
            break;
        }
        hash = hash.wrapping_mul(8).wrapping_add(c as u32);
        hash = (hash & 0x3ff) ^ (hash >> 8);
        chars += 1;
    }
    ((hash + chars) & 0x3ff) as usize
}

// ─────────────────────────────────────────────────────────────────────────────
// Lookup result
// ─────────────────────────────────────────────────────────────────────────────

/// Result of a single dictionary lookup.
#[derive(Clone, Debug, Default)]
pub struct LookupResult {
    /// Phoneme string (internal espeak-ng encoding, up to N_WORD_PHONEMES bytes).
    /// Empty if the entry sets flags only (FLAGS-only entry).
    pub phonemes: Vec<u8>,
    /// Flags word 0 (found, text-mode, stress-end, …).
    pub flags1: DictFlags1,
    /// Flags word 1 (verb, noun, past, …).
    pub flags2: DictFlags2,
    /// Number of additional input words consumed (for multi-word matches).
    pub skipwords: usize,
}

// ─────────────────────────────────────────────────────────────────────────────
// LookupDict2
// ─────────────────────────────────────────────────────────────────────────────

/// Per-call context for [`lookup`], mirroring the per-call state that the C
/// code derives from the surrounding `Translator` struct.
///
/// Most fields default to `false`/`0`, which gives a plain unconditional
/// lookup suitable for single-word phonemisation.
#[derive(Clone, Copy, Debug, Default)]
pub struct LookupCtx {
    /// `tr->dict_condition` — bitmask of active conditional flags
    pub dict_condition: u32,
    /// `wflags` — e.g. FLAG_FIRST_UPPER, FLAG_ALL_UPPER, FLAG_HAS_DOT
    pub word_flags: u32,
    /// What the C code calls `end_flags` when called from LookupDictList
    pub end_flags: u32,
    /// True when called from `Lookup()` (not from `LookupDictList`)
    pub lookup_symbol: bool,
    /// `tr->expect_verb`
    pub expect_verb: bool,
    /// `tr->expect_past`
    pub expect_past: bool,
    /// `tr->expect_verb_s`
    pub expect_verb_s: bool,
    /// `tr->expect_noun`
    pub expect_noun: bool,
    /// `tr->langopts.textmode` (reversed-flag mode)
    pub textmode_lang: bool,
    /// `tr->clause_terminator` — for FLAG_SENTENCE check
    pub clause_terminator: u32,
    /// True if at end of clause (for FLAG_ATEND check)
    pub at_clause_end: bool,
    /// True if first word of clause (for FLAG_ATSTART)
    pub is_first_word: bool,
    /// Bit `n` is set when the word `n` places after this one (0 = this word) is
    /// emphasized; a multi-word entry covering such a word does not match.
    pub emphasized_words: u32,
}

pub const CLAUSE_TYPE_SENTENCE: u32 = 0x8000;

/// Look up a single word in the hash table.
///
/// Returns `Some(LookupResult)` if found (including "found flags only"
/// entries whose `phonemes` will be empty), `None` if not in dictionary.
///
/// Corresponds to `LookupDict2` in dictionary.c.
pub fn lookup_dict2(
    dict: &Dictionary,
    word: &[u8], // word bytes (no null terminator expected)
    ctx: &LookupCtx,
) -> Option<LookupResult> {
    lookup_dict2_follow(dict, word, ctx, &[])
}

/// [`lookup_dict2`] with the text that follows the word (C's `word2`), so a
/// multi-word entry such as `(1 er)` matches when `follow` starts with the
/// entry's words and a trailing space.  An empty `follow` fails every
/// multi-word entry.
pub fn lookup_dict2_follow(
    dict: &Dictionary,
    word: &[u8],
    ctx: &LookupCtx,
    follow: &[u8],
) -> Option<LookupResult> {
    // Apply TransposeAlphabet compression if configured (all Latin-script langs).
    let word_str = std::str::from_utf8(word).unwrap_or("");
    let transposed = transpose_alphabet(word_str, &dict.transpose);
    let compressed_word = &transposed.bytes;
    let wlen = transposed.wlen; // includes bit 6 if compressed

    // The C code's TransposeAlphabet uses `memcpy(text, buf, ix)` which does NOT
    // null-terminate at position ix. So word_buf[ix..] retains the original word
    // characters. HashDictionary then hashes the compressed bytes PLUS the original
    // word's remaining characters until null.
    //
    // Example: "hello" (5 chars) compresses to 4 bytes [32,83,12,60].
    // word_buf after transpose = [32,83,12,60, 'o'=111, '\0', ...]
    // HashDictionary([32,83,12,60,111]) = 44, not 252.
    let hash = {
        let ix = compressed_word.len();
        let mut hash_buf: Vec<u8> = compressed_word.clone();
        // Append original word chars starting at position ix (until implicit null)
        if let Some(rest) = word.get(ix..) {
            hash_buf.extend_from_slice(rest);
        }
        hash_word(&hash_buf)
    };
    let bucket_start = *dict.hashtab.get(hash)?;

    let data = &dict.data;
    let mut pos = bucket_start;

    while let Some(&len_byte) = data.get(pos) {
        let entry_len = len_byte as usize;
        if entry_len == 0 {
            break;
        } // end of bucket

        let entry_end = pos + entry_len;
        if entry_end > data.len() {
            break;
        }

        // byte 1: word length info
        //   bits 0-5: word byte count
        //   bit  6  : compressed flag
        //   bit  7  : no_phonemes flag
        let Some(&word_info) = data.get(pos + 1) else {
            break;
        };
        let stored_len = word_info & 0x7f; // bits 0-6 must equal wlen (incl. compressed bit)
        let actual_len = (wlen & 0x3f) as usize; // byte count for memcmp

        if stored_len != wlen
            || data.get(pos + 2..pos + 2 + actual_len) != Some(compressed_word.as_slice())
        {
            pos = entry_end;
            continue;
        }

        // ── Found a matching entry ──────────────────────────────────────────
        let no_phonemes = (word_info & 0x80) != 0;

        // advance past the word bytes
        let p = pos + 2 + actual_len;

        // phoneme string (null-terminated), absent if no_phonemes
        let (phonemes, flags_start) = read_phonemes(data, p, entry_end, no_phonemes);
        let decoded = decode_flag_bytes(data, flags_start, entry_end, ctx, follow);

        if decoded.condition_failed || entry_rejected(&decoded.flags1, &decoded.flags2, ctx) {
            pos = entry_end;
            continue;
        }

        let mut flags1 = decoded.flags1;
        flags1.set(super::FLAG_FOUND_ATTRIBUTES);

        if !phonemes.is_empty() {
            flags1.set(super::FLAG_FOUND);
        }

        if ctx.textmode_lang {
            flags1.0 ^= super::FLAG_TEXTMODE;
        }

        return Some(LookupResult {
            phonemes,
            flags1,
            flags2: decoded.flags2,
            skipwords: decoded.skipwords,
        });
    }

    None
}

fn read_phonemes(
    data: &[u8],
    start: usize,
    entry_end: usize,
    no_phonemes: bool,
) -> (Vec<u8>, usize) {
    if no_phonemes {
        return (Vec::new(), start);
    }
    let phonemes: Vec<u8> = data
        .get(start..entry_end)
        .unwrap_or_default()
        .iter()
        .take_while(|&&b| b != 0)
        .copied()
        .collect();
    let mut p = start + phonemes.len();
    if p < entry_end {
        p += 1;
    }
    (phonemes, p)
}

struct DecodedFlags {
    flags1: DictFlags1,
    flags2: DictFlags2,
    skipwords: usize,
    condition_failed: bool,
}

fn decode_flag_bytes(
    data: &[u8],
    start: usize,
    entry_end: usize,
    ctx: &LookupCtx,
    follow: &[u8],
) -> DecodedFlags {
    let mut decoded = DecodedFlags {
        flags1: DictFlags1::default(),
        flags2: DictFlags2::default(),
        skipwords: 0,
        condition_failed: false,
    };
    let mut p = start;
    while p < entry_end {
        let Some(&flag) = data.get(p) else {
            break;
        };
        p += 1;
        if flag > 80 && flag < 100 {
            p = apply_multi_word_flag(
                &mut decoded,
                flag,
                data.get(p..entry_end).unwrap_or_default(),
                ctx,
                follow,
                entry_end,
            );
        } else {
            apply_flag(&mut decoded, flag, ctx);
        }
    }
    decoded
}

fn apply_multi_word_flag(
    decoded: &mut DecodedFlags,
    flag: u8,
    following_words: &[u8],
    ctx: &LookupCtx,
    follow: &[u8],
    entry_end: usize,
) -> usize {
    decoded.skipwords = (flag - 80) as usize;
    let covered = (1u64 << (decoded.skipwords + 1)) - 1;
    if u64::from(ctx.emphasized_words) & covered != 0 {
        decoded.condition_failed = true;
    }
    if !follow.starts_with(following_words) {
        decoded.condition_failed = true;
    }
    entry_end
}

fn apply_flag(decoded: &mut DecodedFlags, flag: u8, ctx: &LookupCtx) {
    if flag >= 132 {
        if ctx.dict_condition & 1u32.wrapping_shl(u32::from(flag - 132)) != 0 {
            decoded.condition_failed = true;
        }
    } else if flag >= 100 {
        if ctx.dict_condition & (1 << (flag - 100)) == 0 {
            decoded.condition_failed = true;
        }
    } else if flag > 64 {
        decoded.flags1.0 = (decoded.flags1.0 & !0xf) | (flag & 0xf) as u32;
        if (flag & 0xc) == 0xc {
            decoded.flags1.set(super::FLAG_STRESS_END);
        }
    } else if flag >= 32 {
        // C's `1L << 32` for flag 64 is truncated away in the 32-bit flag word.
        decoded
            .flags2
            .set(1u32.checked_shl(u32::from(flag - 32)).unwrap_or(0));
    } else {
        decoded.flags1.set(1u32 << flag);
    }
}

fn entry_rejected(flags1: &DictFlags1, flags2: &DictFlags2, ctx: &LookupCtx) -> bool {
    rejected_by_affix(flags2, ctx.end_flags)
        || rejected_by_word_shape(flags1, flags2, ctx)
        || rejected_by_position(flags2, ctx)
        || rejected_by_grammar(flags2, ctx)
}

fn rejected_by_affix(flags2: &DictFlags2, end_flags: u32) -> bool {
    let has_suffix = (end_flags & super::FLAG_SUFX) != 0;
    if !has_suffix && flags2.stem_only() {
        return true;
    }
    if (end_flags & super::SUFX_P != 0) && (flags2.only_form() || flags2.only_s_form()) {
        return true;
    }
    has_suffix
        && (flags2.only_form() || (flags2.only_s_form() && (end_flags & super::FLAG_SUFX_S == 0)))
}

fn rejected_by_word_shape(flags1: &DictFlags1, flags2: &DictFlags2, ctx: &LookupCtx) -> bool {
    (flags2.is_capital() && (ctx.word_flags & super::FLAG_FIRST_UPPER == 0))
        || (flags2.is_allcaps() && (ctx.word_flags & super::FLAG_ALL_UPPER == 0))
        || (flags1.contains(super::FLAG_NEEDS_DOT) && (ctx.word_flags & super::FLAG_HAS_DOT == 0))
}

fn rejected_by_position(flags2: &DictFlags2, ctx: &LookupCtx) -> bool {
    (flags2.contains(DictFlags2::ATEND) && !ctx.at_clause_end && !ctx.lookup_symbol)
        || (flags2.contains(DictFlags2::ATSTART) && !ctx.is_first_word)
        || (flags2.contains(DictFlags2::SENTENCE)
            && (ctx.clause_terminator & CLAUSE_TYPE_SENTENCE == 0))
}

fn rejected_by_grammar(flags2: &DictFlags2, ctx: &LookupCtx) -> bool {
    let end_flags = ctx.end_flags;
    (flags2.is_verb()
        && !ctx.expect_verb
        && !(ctx.expect_verb_s && (end_flags & super::FLAG_SUFX_S != 0)))
        || (flags2.is_past() && !ctx.expect_past)
        || (flags2.is_noun() && (!ctx.expect_noun || (end_flags & super::SUFX_V != 0)))
}

// ─────────────────────────────────────────────────────────────────────────────
// LookupDictList (simplified)
// ─────────────────────────────────────────────────────────────────────────────

/// High-level look-up used by `Lookup()`.
///
/// Strips a trailing nul/space boundary, hashes the word, returns phonemes
/// and flags.  Does NOT handle abbreviation expansion (a.b.c.) or the
/// double-letter removal suffix logic — those are part of `TranslateWord`.
pub fn lookup(dict: &Dictionary, word: &str, ctx: &LookupCtx) -> Option<LookupResult> {
    lookup_with_follow(dict, word, ctx, &[])
}

/// [`lookup`] with the text after the word, so multi-word entries can match.
pub fn lookup_with_follow(
    dict: &Dictionary,
    word: &str,
    ctx: &LookupCtx,
    follow: &[u8],
) -> Option<LookupResult> {
    // Extract the word bytes up to any space or nul
    let word_bytes: Vec<u8> = word.bytes().take_while(|&b| b != 0 && b != b' ').collect();

    if word_bytes.is_empty() || word_bytes.len() >= N_WORD_BYTES {
        return None;
    }

    lookup_dict2_follow(dict, &word_bytes, ctx, follow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn en_dict() -> Option<Dictionary> {
        let dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/espeak-ng-data"));
        Some(Dictionary::load("en", &dir).unwrap())
    }

    // ── hash function must match C bit-for-bit ─────────────────────────────

    #[test]
    fn hash_hello() {
        // Verify against Python-computed reference value (hash of raw "hello"):
        // python3: hash_dict("hello") = 48
        assert_eq!(hash_word(b"hello"), 48);
    }

    #[test]
    fn hash_empty() {
        assert_eq!(hash_word(b""), 0);
    }

    #[test]
    fn hash_nul_terminated() {
        // Stops at the first 0 byte
        assert_eq!(hash_word(b"hi\x00junk"), hash_word(b"hi"));
    }

    #[test]
    fn hash_a() {
        // python3: hash_dict("a") = 98
        assert_eq!(hash_word(b"a"), 98);
    }

    // ── lookup tests ───────────────────────────────────────────────────────

    #[test]
    fn lookup_the() {
        let dict = match en_dict() {
            Some(d) => d,
            None => return,
        };
        let ctx = LookupCtx {
            lookup_symbol: true,
            ..Default::default()
        };
        let result = lookup(&dict, "the", &ctx);
        assert!(result.is_some(), "'the' should be in en_dict");
        let r = result.unwrap();
        // 'the' is definitely in the dictionary and has phonemes
        assert!(r.flags1.found(), "FLAG_FOUND should be set");
        assert!(!r.phonemes.is_empty(), "'the' should have phonemes");
    }

    #[test]
    fn lookup_notaword() {
        let dict = match en_dict() {
            Some(d) => d,
            None => return,
        };
        let ctx = LookupCtx::default();
        let result = lookup(&dict, "xzqfgh", &ctx);
        assert!(result.is_none(), "non-word should not be found");
    }

    #[test]
    fn lookup_a() {
        let dict = match en_dict() {
            Some(d) => d,
            None => return,
        };
        let ctx = LookupCtx {
            lookup_symbol: true,
            ..Default::default()
        };
        let result = lookup(&dict, "a", &ctx);
        assert!(result.is_some(), "'a' should be in en_dict");
    }

    #[test]
    fn lookup_and() {
        let dict = match en_dict() {
            Some(d) => d,
            None => return,
        };
        let ctx = LookupCtx {
            lookup_symbol: true,
            ..Default::default()
        };
        let result = lookup(&dict, "and", &ctx);
        assert!(result.is_some(), "'and' should be in en_dict");
    }

    #[test]
    fn lookup_is() {
        let dict = match en_dict() {
            Some(d) => d,
            None => return,
        };
        let ctx = LookupCtx {
            lookup_symbol: true,
            ..Default::default()
        };
        let result = lookup(&dict, "is", &ctx);
        assert!(result.is_some(), "'is' should be in en_dict");
    }
}
