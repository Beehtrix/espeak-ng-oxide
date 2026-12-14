//! Where speaking starts in a message: C's `skip_characters`, `skip_words`,
//! `skip_sentences` and `skip_marker`.  Everything before it is read and
//! counted, but not spoken.

use super::readclause::{ClauseReader, TagProcessor};
use super::ssml_driver::TranslatedClause;
use super::{CodeMarker, PhonemeCode};
use crate::cast::sat;
use crate::phoneme::{
    PHON_END_WORD, PHON_PAUSE, PHON_PAUSE_LONG, PHON_PAUSE_NOLINK, PHON_PAUSE_SHORT,
    PHON_PAUSE_VSHORT,
};

/// The place speaking starts.  A number of 0 means the beginning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartAt {
    /// The first word boundary at or after this many characters.
    Character(u32),
    /// The word with this number, counting from 1.
    Word(u32),
    /// The sentence with this number, counting from 1.
    Sentence(u32),
    /// The `<mark>` with this name.  Nothing is spoken when markup has none.
    Mark(String),
}

/// How a message is read.
#[derive(Clone, Copy, Debug)]
pub struct Reading<'a> {
    /// The text is SSML.
    pub ssml: bool,
    /// Where speaking starts; `None` for the beginning.
    pub start: Option<&'a StartAt>,
}

/// `N_MARKER_LENGTH` less the terminating NUL.
const MARK_NAME_BYTES: usize = 49;

/// `skip_marker` as `espeak_Synth_Mark` stores it, cut to [`MARK_NAME_BYTES`].
pub(super) fn skip_marker(start: Option<&StartAt>) -> String {
    let Some(StartAt::Mark(name)) = start else {
        return String::new();
    };
    let fits = |&(at, c): &(usize, char)| at + c.len_utf8() <= MARK_NAME_BYTES;
    name.char_indices()
        .take_while(fits)
        .map(|(_, c)| c)
        .collect()
}

/// Put `reader` in C's `skipping_text` state when `start` asks for it.
pub(super) fn arm<T: TagProcessor>(start: Option<&StartAt>, reader: &mut ClauseReader<T>) {
    match start {
        Some(StartAt::Character(n)) if *n > 0 => reader.skip_characters(*n),
        Some(StartAt::Word(n) | StartAt::Sentence(n)) if *n > 0 => reader.set_skipping(true),
        Some(StartAt::Mark(_)) => reader.set_skipping(true),
        _ => {}
    }
}

/// How many leading words of a clause stay unspoken when a word or sentence
/// start falls in it; `None` when the clause does not reach the start.
fn opening(start: Option<&StartAt>, clause: &TranslatedClause) -> Option<usize> {
    match *start? {
        StartAt::Word(n) => {
            let words: u32 = sat(clause.word_ix.len());
            let first = clause.counters.start_word;
            (n < first.saturating_add(words)).then(|| n.saturating_sub(first) as usize)
        }
        StartAt::Sentence(n) => (clause.counters.sentences >= n).then_some(0),
        StartAt::Character(_) | StartAt::Mark(_) => None,
    }
}

/// Silence the first `words` entries of C's `words[]`; one entry can span several
/// phoneme words (the parts of a number).
fn drop_words(clause: &mut TranslatedClause, words: usize) {
    if words == 0 {
        return;
    }
    let codes = &mut clause.codes;
    let from = clause.word_ix.get(words).copied();
    let reaches = |c: &PhonemeCode| matches!((c.source, from), (Some(s), Some(ix)) if s.ix >= ix);
    let first = codes.iter().position(reaches).unwrap_or(codes.len());
    // The pauses and boundaries ahead of a word are that word's.
    let previous = codes.iter().take(first).rposition(sounds);
    unspeak(codes, previous.map_or(0, |i| i + 1));
}

fn sounds(code: &PhonemeCode) -> bool {
    let silent = matches!(
        code.code,
        PHON_END_WORD
            | PHON_PAUSE
            | PHON_PAUSE_SHORT
            | PHON_PAUSE_NOLINK
            | PHON_PAUSE_VSHORT
            | PHON_PAUSE_LONG
    );
    code.marker.is_none() && !code.is_boundary && !silent
}

fn is_command(code: &PhonemeCode) -> bool {
    matches!(code.marker, Some(CodeMarker::Embedded(_)))
}

/// The clause's embedded commands, one group for each word they come before.
fn command_groups(codes: &[PhonemeCode]) -> Vec<Vec<PhonemeCode>> {
    let commands = |run: &[PhonemeCode]| {
        run.iter()
            .filter(|c| is_command(c))
            .cloned()
            .collect::<Vec<_>>()
    };
    codes
        .split(sounds)
        .map(commands)
        .filter(|group| !group.is_empty())
        .collect()
}

/// Remove the first `end` codes.  C reads a clause's command groups in order whatever
/// it skips, so the places that remain take the first groups.
fn unspeak(codes: &mut Vec<PhonemeCode>, end: usize) {
    let mut groups = command_groups(codes).into_iter();
    let kept = codes.split_off(end.min(codes.len()));
    codes.clear();
    let mut placed = false;
    for code in kept {
        if !is_command(&code) {
            placed &= !sounds(&code);
            codes.push(code);
        } else if !std::mem::replace(&mut placed, true) {
            codes.extend(groups.next().into_iter().flatten());
        }
    }
}

/// Keep only the commands after the last word, the ones C applies to a silent clause.
fn silence(codes: &mut Vec<PhonemeCode>) {
    let after_words = codes.iter().rposition(sounds).map_or(0, |i| i + 1);
    unspeak(codes, after_words);
    codes.retain(is_command);
}

/// Apply `start` to a clause read while skipping; true when it stays silent.
/// A silent clause keeps its counts and trailing commands but loses its phonemes
/// and voice change.
pub(super) fn skip<T: TagProcessor>(
    start: Option<&StartAt>,
    reader: &mut ClauseReader<T>,
    clause: &mut TranslatedClause,
) -> bool {
    match opening(start, clause) {
        Some(words) => {
            reader.set_skipping(false);
            drop_words(clause, words);
            false
        }
        None => {
            silence(&mut clause.codes);
            clause.voice_after = None;
            true
        }
    }
}
