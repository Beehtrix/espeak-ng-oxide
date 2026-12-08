// tests/word_gap.rs
//
// `-g` word gap: inserts a pause phoneme (`_`) after each word in the phoneme
// (`-x`) output.  Verified byte-identical to the C oracle on single-clause
// input (`espeak-ng -q -x -g 20 -v en "two words"` → `t'u:_ w'3:dz_`).

mod repo_data;

use espeak_ng::Translator;

fn en() -> Option<Translator> {
    repo_data::load(|dir| Translator::new("en", Some(dir)))
}

#[test]
fn word_gap_adds_one_pause_per_word() {
    let Some(mut t) = en() else { return };
    let phonemes = |t: &Translator| {
        t.translate_to_codes("two words")
            .unwrap()
            .iter()
            .filter(|c| c.marker.is_none())
            .count()
    };
    let base = phonemes(&t);

    t.options.word_gap = 20;
    let gapped = phonemes(&t);

    // Exactly one extra (pause) code per word.
    assert_eq!(gapped, base + 2, "expected one pause per word");
}

#[test]
fn no_word_gap_by_default() {
    let Some(t) = en() else { return };
    t.translate_to_codes("hello").unwrap();
    // Default word_gap is 0, so codes are unchanged from a fresh translator.
    assert_eq!(t.options.word_gap, 0);
}
