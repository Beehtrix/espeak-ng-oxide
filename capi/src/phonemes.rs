//! Phoneme strings: the one clause per call of `espeak_TextToPhonemes`, and the
//! per-clause lines of the synthesis trace.

use std::path::Path;

use espeak_ng::phoneme::PhonemeData;
use espeak_ng::phoneme_text::format_mnemonics;
use espeak_ng::translate::clause_step::ClauseStep;
use espeak_ng::translate::readclause::ReaderCarry;
use espeak_ng::translate::{select_phoneme_table, Translator};
use espeak_ng::voices::VoiceEntry;

use crate::ptr::Window;
use crate::settings::{Settings, PARAM_WORDGAP};

pub const PHONEMES_IPA: i32 = 0x02;
pub const PHONEMES_TRACE: i32 = 0x08;
pub const PHONEMES_TIE: i32 = 0x80;

/// The code units read at first; a clause that reaches past them doubles it.
const WINDOW_UNITS: usize = 4096;
/// Characters a clause must end short of its window's end before the window is trusted.
const CUT_CHARS: usize = 4;

/// The `Replace:` lines of each clause of `text` (see `Translator::replace_trace_lines`).
pub fn replace_lines(
    settings: &Settings,
    text: &str,
    mode: i32,
) -> espeak_ng::Result<Vec<Vec<String>>> {
    translator_for(settings, mode)?.replace_trace_lines(text)
}

fn translator_for(settings: &Settings, mode: i32) -> espeak_ng::Result<Translator> {
    let mut t = Translator::new(&settings.voice, Some(&settings.data_dir))?;
    t.set_phoneme_input(settings.phoneme_input);
    let format = crate::ops::trace_format(mode);
    t.options.ipa_tie = format.tie;
    t.options.ipa_separator = format.separator;
    Ok(t)
}

/// The phoneme line of each clause of `text`.
pub fn lines(settings: &Settings, text: &str, mode: i32) -> espeak_ng::Result<Vec<String>> {
    let t = translator_for(settings, mode)?;
    let rendered = if mode & PHONEMES_IPA != 0 {
        t.text_to_ipa_clauses(text)?
    } else {
        mnemonics(&t, &settings.data_dir, text)?
    };
    Ok(rendered.split('\n').map(str::to_string).collect())
}

/// The clauses of `text` as phoneme mnemonics, one per line.
fn mnemonics(t: &Translator, data: &Path, text: &str) -> espeak_ng::Result<String> {
    let codes = t.translate_to_clause_codes(text)?;
    let mut phdata = PhonemeData::load(data)?;
    let lang = t.options.lang.as_str();
    select_phoneme_table(&mut phdata, data, lang)?;
    let (sep, tie) = (t.options.ipa_separator, t.options.ipa_tie);
    Ok(format_mnemonics(&codes, &phdata, sep, tie, data, lang))
}

/// The settings a [`Translator`] is built from.
#[derive(PartialEq, Eq)]
struct Key {
    voice: String,
    voice_file: Option<VoiceEntry>,
    word_gap: i32,
    phoneme_input: bool,
}

fn key(settings: &Settings) -> Key {
    Key {
        voice: settings.voice.clone(),
        voice_file: settings.voice_file.clone(),
        word_gap: settings.params[PARAM_WORDGAP],
        phoneme_input: settings.phoneme_input,
    }
}

fn build_translator(settings: &Settings, key: &Key) -> espeak_ng::Result<Translator> {
    let mut t = Translator::new(&key.voice, Some(&settings.data_dir))?;
    t.options.word_gap = key.word_gap;
    t.set_phoneme_input(key.phoneme_input);
    if let Some(bits) = key.voice_file.as_ref().and_then(|v| v.apostrophe) {
        t.options.number_grammar.apostrophe = bits as u8;
    }
    Ok(t)
}

/// One answered `TextToPhonemes` call.
pub struct Heard {
    pub phonemes: String,
    pub terminator: i32,
    /// Bytes from the call's pointer to the next clause; `None` at the end of the text.
    pub advance: Option<usize>,
}

/// What C's statics keep between `TextToPhonemes` calls.
#[derive(Default)]
pub struct Walk {
    translator: Option<(Key, Translator)>,
    /// The address a run goes on from, and the reader's lookahead there.
    resume: Option<(usize, ReaderCarry)>,
}

impl Walk {
    /// Drop the loaded translator, after its dictionary changed on disk.
    pub fn reload(&mut self) {
        self.translator = None;
    }

    fn translator(&mut self, settings: &Settings) -> espeak_ng::Result<&Translator> {
        let wanted = key(settings);
        let current = match self.translator.take().filter(|(k, _)| *k == wanted) {
            Some(found) => found,
            None => {
                let built = build_translator(settings, &wanted)?;
                (wanted, built)
            }
        };
        Ok(&self.translator.insert(current).1)
    }

    /// The clause at address `at`, whose text `read` decodes up to a number of code units.
    pub fn next_clause(
        &mut self,
        settings: &Settings,
        at: usize,
        mode: i32,
        read: &dyn Fn(usize) -> Window,
    ) -> espeak_ng::Result<Heard> {
        let resumed = self.resume.take().filter(|(address, _)| *address == at);
        let carry = resumed.map(|(_, carry)| carry).unwrap_or_default();
        let (window, step) = whole_clause(self.translator(settings)?, carry, mode, read)?;
        let advance = window.offset_after(step.consumed);
        self.resume = advance.map(|bytes| (at + bytes, step.carry));
        let terminator = step.terminator.bits() as i32;
        Ok(Heard {
            phonemes: step.phonemes,
            terminator,
            advance,
        })
    }
}

/// Read ever longer windows until the first clause ends inside one.
fn whole_clause(
    translator: &Translator,
    carry: ReaderCarry,
    mode: i32,
    read: &dyn Fn(usize) -> Window,
) -> espeak_ng::Result<(Window, ClauseStep)> {
    let mut units = WINDOW_UNITS;
    loop {
        let window = read(units);
        let step = translator.translate_next_clause(
            &window.text,
            carry,
            crate::ops::trace_format(mode),
        )?;
        if window.complete || step.consumed + CUT_CHARS < window.ends.len() {
            return Ok((window, step));
        }
        units = units.saturating_mul(2);
    }
}
