// tests/synth_parity_unstressend.rs
//
// A word marked `$unstressend` loses its stress at the end of a clause, which
// changes the intonation and lengths of the audio but not the phoneme string.
// Expected values come from C espeak-ng master (f0fb11a8) with `-w`: sample
// counts and FNV-1a hashes of the sample bytes.

mod repo_data;

#[path = "common/pcm_cases.rs"]
mod pcm_cases;

use pcm_cases::check;

/// (args, text, C sample count, C FNV-1a of the sample bytes)
const CASES: &[(&[&str], &str, usize, u64)] = &[
    (&["-v", "en"], "one", 13894, 0x9e2b0f147eb08c3e),
    (&["-v", "en"], "one,", 10564, 0xb55fba275539af5e),
    (&["-v", "en"], "one, two, three", 34400, 0xf6f5c7f17d9584de),
    (&["-v", "en"], "it is the one", 22921, 0xdeca721cf4dc0fcb),
    (&["-v", "en"], "just one", 18636, 0x2f5b0ffa23f1a3ec),
    (
        &["-v", "en", "-z"],
        "one, two, three",
        27917,
        0x9fd385b9cbbca8ce,
    ),
];

#[test]
fn unstressend_words_lose_stress_at_clause_end_like_c() {
    check(CASES);
}
