// tests/dictionary_integration.rs
//
// Integration tests for the dictionary module.
//
// These tests exercise the full dictionary pipeline against the repository's
// espeak-ng-data directory.

use espeak_ng::dictionary::{
    hash_word, lookup, transpose_alphabet, Dictionary, LookupCtx, TransposeConfig,
};
use espeak_ng::phoneme::load::PhonemeData;
use std::path::PathBuf;

mod repo_data;

fn data_dir() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/espeak-ng-data"))
}

fn en_dict() -> Option<Dictionary> {
    Some(Dictionary::load("en", &data_dir()).expect("load en_dict"))
}

// ── Hash function ──────────────────────────────────────────────────────────

#[test]
fn hash_reference_values() {
    // Values computed by the Python reference implementation of HashDictionary.
    assert_eq!(hash_word(b"hello"), 48);
    assert_eq!(hash_word(b"the"), 200); // raw 'the' hash (before compression)
    assert_eq!(hash_word(b"a"), 98);
    assert_eq!(hash_word(b""), 0);
}

// ── TransposeAlphabet ─────────────────────────────────────────────────────

#[test]
fn transpose_a_single() {
    let r = transpose_alphabet("a", &TransposeConfig::LATIN);
    assert!(r.is_compressed());
    assert_eq!(r.bytes, &[0x04]);
}

#[test]
fn transpose_the_word() {
    let r = transpose_alphabet("the", &TransposeConfig::LATIN);
    assert!(r.is_compressed());
    assert_eq!(r.bytes, &[0x50, 0x81, 0x40]);
    assert_eq!(r.wlen, 0x43); // 3 bytes | 0x40 compressed flag
}

#[test]
fn transpose_non_latin_no_compress() {
    // Digits are outside the transpose range
    let r = transpose_alphabet("abc1", &TransposeConfig::LATIN);
    assert!(!r.is_compressed());
}

// ── Dictionary lookup ─────────────────────────────────────────────────────

#[test]
fn lookup_common_words() {
    let dict = match en_dict() {
        Some(d) => d,
        None => return,
    };
    let ctx = LookupCtx {
        lookup_symbol: true,
        ..Default::default()
    };

    for word in &["the", "a", "and", "is", "in", "to", "of", "it"] {
        let result = lookup(&dict, word, &ctx);
        assert!(result.is_some(), "'{}' should be in en_dict", word);
        let r = result.unwrap();
        assert!(r.flags1.found(), "FLAG_FOUND should be set for '{}'", word);
    }
}

#[test]
fn lookup_not_in_dict() {
    let dict = match en_dict() {
        Some(d) => d,
        None => return,
    };
    let ctx = LookupCtx::default();

    // Gibberish words should not be found
    for word in &["xzqfgh", "aaabbbccc", "qqqqqq"] {
        assert!(
            lookup(&dict, word, &ctx).is_none(),
            "'{}' should not be in en_dict",
            word
        );
    }
}

#[test]
fn lookup_the_has_phonemes() {
    let dict = match en_dict() {
        Some(d) => d,
        None => return,
    };
    let ctx = LookupCtx {
        lookup_symbol: true,
        ..Default::default()
    };

    let r = lookup(&dict, "the", &ctx).expect("'the' in dict");
    assert!(!r.phonemes.is_empty(), "'the' should have phonemes");
    // 'the' phoneme bytes should not be all-zero
    assert!(
        r.phonemes.iter().any(|&b| b != 0),
        "phoneme bytes should contain non-zero codes"
    );
}

#[test]
fn lookup_preserves_case_sensitivity() {
    let dict = en_dict().expect("en_dict");
    let ctx = LookupCtx::default();

    assert!(lookup(&dict, "the", &ctx).is_some());
    assert!(lookup(&dict, "THE", &ctx).is_none());
}

#[test]
fn lookup_short_words() {
    let dict = match en_dict() {
        Some(d) => d,
        None => return,
    };
    let ctx = LookupCtx {
        lookup_symbol: true,
        ..Default::default()
    };

    // Single-letter words
    for word in &["a", "i"] {
        let r = lookup(&dict, word, &ctx);
        assert!(r.is_some(), "single-letter '{}' should be in en_dict", word);
    }
}

// ── Rule group indexing ────────────────────────────────────────────────────

#[test]
fn rule_groups_set_for_common_letters() {
    let dict = match en_dict() {
        Some(d) => d,
        None => return,
    };

    // All lowercase vowels should have rule chains in English
    for c in b"aeiou".iter() {
        assert!(
            dict.group1(*c).is_some(),
            "groups1['{}']: should be set for English",
            *c as char
        );
    }
    // Common consonants too
    for c in b"bcdfghjklmnpqrstvwxyz".iter() {
        assert!(
            dict.group1(*c).is_some(),
            "groups1['{}']: should be set for English",
            *c as char
        );
    }
}

#[test]
fn rule_groups_default_group_set() {
    let dict = match en_dict() {
        Some(d) => d,
        None => return,
    };
    assert!(
        dict.group1(0).is_some(),
        "default rule chain (groups1[0]) must be set"
    );
}

// ── Multi-language loading ────────────────────────────────────────────────

#[test]
fn load_multiple_languages() {
    let langs = ["de", "fr", "es", "it"];
    for lang in langs {
        let Some(dict) = repo_data::load(|dir| Dictionary::load(lang, dir)) else {
            return;
        };
        assert_eq!(dict.lang, lang);
        assert!(dict.rules_offset > 0);
    }
}

// ── Hash bucket distribution sanity ───────────────────────────────────────

#[test]
fn hash_bucket_distribution() {
    let dict = match en_dict() {
        Some(d) => d,
        None => return,
    };
    let data = &dict.data;

    // Count non-empty buckets
    let mut non_empty = 0;
    for &start in dict.hashtab.iter() {
        if start < data.len() && data[start] != 0 {
            non_empty += 1;
        }
    }
    // For English, most buckets should be non-empty (good hash distribution)
    let fill_rate = non_empty as f64 / 1024.0;
    assert!(
        fill_rate > 0.5,
        "hash table fill rate too low: {:.1}%",
        fill_rate * 100.0
    );
}

#[test]
fn groups1_has_single_letters() {
    let dict = match en_dict() {
        Some(d) => d,
        None => return,
    };
    // groups1['e'] should be Some (there is a single-letter 'e' rule group)
    assert!(
        dict.groups.groups1[b'e' as usize].is_some(),
        "groups1['e'] should be Some"
    );
    assert!(
        dict.groups.groups1[b'h' as usize].is_some(),
        "groups1['h'] should be Some"
    );
    assert!(
        dict.groups.groups1[b'b' as usize].is_some(),
        "groups1['b'] should be Some"
    );
}

// ── Compiled entry layout ─────────────────────────────────────────────────

/// The length byte and stored word of every entry in a hash bucket.
fn bucket_words(dict: &Dictionary, bucket: usize) -> impl Iterator<Item = (u8, &[u8])> {
    let data = &dict.data[..];
    let mut pos = dict.hashtab[bucket];
    std::iter::from_fn(move || {
        let entry_len = usize::from(data[pos]);
        if entry_len == 0 {
            return None;
        }
        let info = data[pos + 1] & 0x7f;
        let word = &data[pos + 2..pos + 2 + usize::from(info & 0x3f)];
        pos += entry_len;
        Some((info, word))
    })
}

#[test]
fn an_uncompressed_entry_is_filed_under_the_hash_of_its_word() {
    let dict = en_dict().expect("en_dict");
    let mut entries = 0usize;
    for bucket in 0..dict.hashtab.len() {
        for (_, word) in bucket_words(&dict, bucket).filter(|(info, _)| info & 0x40 == 0) {
            assert_eq!(hash_word(word), bucket, "{word:?}");
            entries += 1;
        }
    }
    assert!(entries > 100, "only {entries} entries");
}

/// C's `TransposeAlphabet` leaves the tail of the word behind the shorter
/// compressed form, and `HashDictionary` hashes both.
#[test]
fn a_compressed_entry_is_hashed_with_the_tail_of_its_word() {
    let dict = en_dict().expect("en_dict");
    let stored = transpose_alphabet("hello", &dict.transpose);
    let hashed = [&stored.bytes[..], &b"hello"[stored.bytes.len()..]].concat();
    assert!(bucket_words(&dict, hash_word(&hashed))
        .any(|(info, word)| info == stored.wlen && word == stored.bytes));
}

#[test]
fn listed_words_decode_to_their_phonemes() {
    let dict = en_dict().expect("en_dict");
    let mut phdata = PhonemeData::load(&data_dir()).expect("phoneme data");
    phdata.select_table_by_name("en").expect("en table");
    let spoken = |word: &str| -> String {
        let found = lookup(&dict, word, &LookupCtx::default()).expect(word);
        found
            .phonemes
            .iter()
            .take_while(|&&code| code != 0)
            .map(|&code| phdata.get(code).expect(word).mnemonic_str())
            .collect()
    };
    assert_eq!(spoken("hello"), "h@loU");
}

#[test]
fn the_low_phoneme_codes_are_stress_marks() {
    let mut phdata = PhonemeData::load(&data_dir()).expect("phoneme data");
    phdata.select_table_by_name("en").expect("en table");
    for code in 2..=7 {
        let phoneme = phdata.get(code).expect("stress phoneme");
        assert_eq!(phoneme.typ, espeak_ng::phoneme::PH_STRESS, "code {code}");
    }
}
