//! One clause per call, as `espeak_TextToPhonemes` walks a text.

use super::readclause::{ClauseReader, NoTags, ReaderCarry, ReaderOptions, Terminator};
use super::ssml_driver::{ClauseCarry, ClauseLang, INTONATION_NONE};
use super::Translator;
use crate::engine::PhonemeTrace;
use crate::error::Result;

/// The first clause of a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClauseStep {
    /// The clause's phoneme string.
    pub phonemes: String,
    /// The terminator `ReadClause` returned for it.
    pub terminator: Terminator,
    /// Characters of the text read; one more than it holds once its end is read.
    pub consumed: usize,
    /// What the call on the rest of the text resumes from.
    pub carry: ReaderCarry,
}

impl Translator {
    /// Read and translate one clause of plain `text` (`espeak_TextToPhonemes`).
    ///
    /// # Errors
    /// When the dictionary or phoneme data cannot be loaded.
    pub fn translate_next_clause(
        &self,
        text: &str,
        carry: ReaderCarry,
        format: PhonemeTrace,
    ) -> Result<ClauseStep> {
        let options = ReaderOptions {
            ssml: false,
            phoneme_input: self.phoneme_input,
            ..self.reader_options()
        };
        let mut reader = ClauseReader::new(text, options, NoTags).resume(carry);
        let mut clause = reader.next_clause(&ClauseLang(self));
        let terminator = clause.terminator;
        // C prints these phonemes before `CalcPitches`, so no syllable is the tonic one.
        clause.tone_override = Some(INTONATION_NONE);
        let translated = self.translate_source_clause(clause, 0, &mut ClauseCarry::default())?;
        let phonemes = self.clause_line(&translated.codes, format)?;
        Ok(ClauseStep {
            phonemes,
            terminator,
            consumed: reader.consumed(),
            carry: reader.carry(),
        })
    }
}
