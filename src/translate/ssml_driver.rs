//! Markup mode as C `SpeakNextClause` runs it: the clause reader ends each clause, the
//! translator of the current voice translates it, and a voice change takes effect after the
//! clause that carried it.
use crate::cast::{sat, wrap_u16};

use super::readclause::ssml_tag::{
    NameData, SsmlEnv, SsmlState, N_SPEECH_PARAM, P_CAPITALS, P_PITCH, P_PUNCTUATION, P_RANGE,
    P_RATE, P_SSML_BREAK_MUL, P_VOLUME,
};
use super::readclause::voice_stack::{BaseVoice, EntryCatalog};
use super::readclause::{
    CharMap, ClauseReader, ReaderLang, ReaderOptions, SourceClause, SsmlTags, Terminator,
};
use super::start::{self, Reading, StartAt};
use super::{CodeMarker, PhonemeCode, Result, Token, Translator};
use crate::synthesize::cgen::phlist::{ClauseCodes, ClauseCounters};
use crate::voices::{list_catalog, list_voices, select_voice_by_name, VoiceEntry};

/// How the token stream of one translation call is cut into clauses.
#[derive(Clone, Copy)]
pub(crate) enum TokenizeMode {
    Plain,
    /// The text is one clause already: only a closing boundary ends it.  `no_tonic` is C
    /// `CalcPitches` `clause_type == 4`: the clause gets no tonic syllable.
    Clause {
        no_tonic: bool,
    },
}

impl TokenizeMode {
    pub(crate) fn apply(self, tokens: Vec<Token>) -> Vec<Token> {
        match self {
            TokenizeMode::Plain => tokens,
            TokenizeMode::Clause { .. } => single_clause(tokens),
        }
    }

    pub(crate) fn no_tonic(self) -> bool {
        matches!(self, TokenizeMode::Clause { no_tonic: true })
    }
}

pub(super) const INTONATION_NONE: u8 = 4;

/// The translator statics C keeps across the clauses of one text (`option_emphasis` and
/// `word_emphasis`, reset only by `InitText`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ClauseCarry {
    pub emphasis: i32,
    pub say_as: super::say_as::SayAs,
    pub counts: MessageCounts,
}

/// `count_words`, `count_sentences` and `new_sentence`: kept for the whole message, across
/// voice changes, and reset only by `InitText`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MessageCounts {
    words: u32,
    sentences: u32,
    new_sentence: bool,
}

impl Default for MessageCounts {
    fn default() -> Self {
        MessageCounts {
            words: 0,
            sentences: 0,
            new_sentence: true,
        }
    }
}

impl MessageCounts {
    /// `TranslateClause`'s bookkeeping around one clause.  A clause of blanks is no sentence
    /// and hands its sentence start on to the next clause.
    fn clause(
        &mut self,
        source: &SourceClause,
        terminator: Terminator,
        codes: &[PhonemeCode],
        words: u32,
    ) -> ClauseCounters {
        // C's `isspace2`, unlike `char::is_whitespace`, takes only bytes up to the space.
        let blank = source.text.bytes().all(|b| (1..=b' ').contains(&b));
        let opens = self.new_sentence && !blank;
        self.sentences += u32::from(opens);
        let counters = ClauseCounters {
            start_char: source.start_char.max(0) as u32,
            start_word: self.words + 1,
            sentences: self.sentences,
            new_sentence: opens,
            end_char: source.end_char.max(0) as u32,
            end_ix: closing_pause_ix(source, codes),
        };
        self.words += words;
        self.new_sentence = terminator.is_sentence() || (blank && self.new_sentence);
        counters
    }
}

/// `sourceix` of the clause's closing pauses, which carry a mark after the last word.
/// `TranslateClause` leaves `source_index` one past the clause text's NUL.  A mark in a
/// clause with no word sits on the dummy phoneme of the empty `words[0]` (`sourceix` 0),
/// which the closing pause stands in for here.
fn closing_pause_ix(source: &SourceClause, codes: &[PhonemeCode]) -> u16 {
    let has_word = codes.iter().any(|c| !c.is_boundary && c.marker.is_none());
    if has_word || !carries_a_mark(&source.text) {
        wrap_u16((source.text.len() + 1) & 0x7ff)
    } else {
        0
    }
}

/// Whether the clause text holds the reader's embedded `<mark>` command.
fn carries_a_mark(text: &str) -> bool {
    text.split('\u{1}').skip(1).any(|command| {
        command
            .trim_start_matches(|c: char| c.is_ascii_digit())
            .starts_with('M')
    })
}

/// Character of the [`Token::ClauseBoundary`] that ends a clause the reader or the length
/// limit cut, and that the driver adds when a clause text has none of its own.  The tokenizer
/// never maps it from text, where it is an ordinary private-use character as in C.
pub(crate) const TAG_CLAUSE_END: char = '\u{E002}';

/// Character of the [`Token::ClauseBoundary`] that ends the clause at an embedded voice change,
/// which C ends with `CLAUSE_VOICE`: no pause, no intonation, no sentence.
pub(crate) const VOICE_CLAUSE_END: char = '\u{E003}';

fn single_clause(mut tokens: Vec<Token>) -> Vec<Token> {
    let last = tokens.iter().rposition(|t| !matches!(t, Token::Space));
    let closing = last.filter(|&i| matches!(tokens.get(i), Some(Token::ClauseBoundary(_))));
    let kept_dots: Vec<bool> = (0..tokens.len())
        .map(|i| super::follows_colon_digits(&tokens, i))
        .collect();
    for (i, (t, kept_dot)) in tokens.iter_mut().zip(kept_dots).enumerate() {
        match *t {
            Token::ClauseBoundary(_) if Some(i) == closing => {}
            Token::ClauseBoundary('.') if kept_dot => *t = Token::Punctuation(' '),
            Token::ClauseBoundary('.') => *t = Token::Space,
            Token::ClauseBoundary(c) => *t = Token::Punctuation(c),
            _ => {}
        }
    }
    if closing.is_none() {
        tokens.push(Token::ClauseBoundary(TAG_CLAUSE_END));
    }
    tokens
}

/// Index of the first sounding code of each word group, words being what the boundary codes
/// delimit.
fn word_group_starts(codes: &[PhonemeCode]) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut open = true;
    for (i, c) in codes.iter().enumerate() {
        if c.is_boundary {
            open = true;
        } else if open && c.marker.is_none() {
            starts.push(i);
            open = false;
        }
    }
    starts
}

/// C gives a word whose `CalcWordLength` read no `charix` (the alias text of `<sub>` past the
/// reader's `charix_top`) a `sourceix` of 0: it starts no word in the phoneme list. A group
/// with a source on any code was read from the clause, so it is never sourceless.
fn mark_sourceless_words(codes: &mut [PhonemeCode], cut: &[super::c_words::CutWord]) {
    let starts = word_group_starts(codes);
    if starts.len() != cut.len() {
        return;
    }
    for (&at, word) in starts.iter().zip(cut) {
        if word.sourceix != 0 || word.length != 0 {
            continue;
        }
        if let Some(group) = codes.get_mut(at..).filter(|g| !group_has_source(g)) {
            if let Some(first) = group.first_mut() {
                first.source = Some(super::SourceIx::default());
            }
        }
    }
}

fn group_has_source(group: &[PhonemeCode]) -> bool {
    group
        .iter()
        .take_while(|c| !c.is_boundary)
        .any(|c| c.source.is_some())
}

fn variant_gender(gender: char) -> i32 {
    match gender {
        'M' => 1,
        'F' => 2,
        _ => 0,
    }
}

/// The codes with the word boundary before each sourceless word removed: C writes no space
/// where `sourceix` is 0, because that phoneme starts no word.
fn without_sourceless_gaps(codes: &[PhonemeCode]) -> Vec<PhonemeCode> {
    let sourceless = Some(super::SourceIx::default());
    let mut gap = vec![false; codes.len()];
    let is_gap = |k: &PhonemeCode| k.is_boundary && k.code == super::PHON_END_WORD;
    for at in (0..codes.len()).filter(|&i| codes.get(i).is_some_and(|c| c.source == sourceless)) {
        let run = codes
            .iter()
            .take(at)
            .rev()
            .take_while(|k| k.marker.is_some() || is_gap(k))
            .count();
        let start = at - run;
        for (flag, k) in gap.iter_mut().zip(codes).skip(start).take(run) {
            *flag |= is_gap(k);
        }
    }
    codes
        .iter()
        .zip(gap)
        .filter(|(_, g)| !g)
        .map(|(c, _)| c.clone())
        .collect()
}

/// Speech settings the SSML parameter stack starts from (C `param_stack[0]`).
#[derive(Clone, Debug)]
pub struct SsmlSettings {
    pub rate_wpm: i32,
    /// `espeakSSML_BREAK_MUL` as a percentage.
    pub break_mul: i32,
    /// `espeakVOLUME`, the amplitude that `<prosody volume>` scales.
    pub volume: i32,
    /// `espeakPITCH`, the base pitch that `<prosody pitch>` scales.
    pub pitch: i32,
    /// `espeakRANGE`, the pitch range that `<prosody range>` scales.
    pub range: i32,
    /// The `+variant` of the base voice as it was named (`m3`, `whisper`, `3`); empty for none.
    pub base_variant: String,
}

impl Default for SsmlSettings {
    fn default() -> Self {
        SsmlSettings {
            rate_wpm: 175,
            break_mul: 100,
            volume: 100,
            pitch: 50,
            range: 50,
            base_variant: String::new(),
        }
    }
}

/// One clause after `TranslateClause`.
#[derive(Clone, Debug)]
pub struct TranslatedClause {
    pub codes: Vec<PhonemeCode>,
    pub terminator: Terminator,
    pub eof: bool,
    /// The voice id to switch to once this clause is spoken.
    pub voice_after: Option<String>,
    /// Index into [`SsmlDocument::voices`] of the voice that translated the clause.
    pub voice: usize,
    pub counters: ClauseCounters,
    /// The `sourceix` of each entry of C's `words[]`, which word numbers count.
    pub(super) word_ix: Vec<u32>,
}

/// The clauses of a markup text and the voices that translated them; voice 0 is the base.
pub struct SsmlDocument<'a> {
    base: &'a Translator,
    others: Vec<(String, Translator)>,
    pub clauses: Vec<TranslatedClause>,
    names: NameData,
    /// The clause the reader was in at each URI callback, in call order.
    pub uri_clauses: Vec<usize>,
    skipped: usize,
    /// The last `intonation` keyword of the voices the text selected, C's `option_tone_flags`.
    pub tone_flags: Option<i32>,
    /// `tone_flags` once the reader had read each clause.
    clause_tone_flags: Vec<Option<i32>>,
    /// A `<voice>` was selected by the text: C's new translator has no intonation group.
    voice_switched: bool,
    /// `voice_switched` once the reader had read each clause.
    clause_voice_switched: Vec<bool>,
}

impl SsmlDocument<'_> {
    /// C's `option_tone_flags` once the reader has read clause `clause`: the last `intonation`
    /// keyword of the voices selected up to and including it.  A call the synth callback stops
    /// in that clause leaves this, not [`tone_flags`](Self::tone_flags).
    pub fn tone_flags_through(&self, clause: usize) -> Option<i32> {
        self.clause_tone_flags
            .get(clause)
            .copied()
            .unwrap_or(self.tone_flags)
    }

    /// Whether the text selected a `<voice>` at all.
    pub fn has_voice_switch(&self) -> bool {
        self.voice_switched
    }

    /// Whether the reader had selected a `<voice>` once it had read clause `clause`.
    pub fn voice_switched_through(&self, clause: usize) -> bool {
        self.clause_voice_switched
            .get(clause)
            .copied()
            .unwrap_or(self.voice_switched)
    }

    /// How many leading clauses come before the start position and are not spoken.
    pub fn skipped_clauses(&self) -> usize {
        self.skipped
    }

    /// The `<mark>` name a marker's value addresses (`namedata + value`).
    pub fn mark_name(&self, value: i32) -> Option<&str> {
        self.names.get(usize::try_from(value).ok()?)
    }

    pub fn translator(&self, voice: usize) -> &Translator {
        voice
            .checked_sub(1)
            .and_then(|ix| self.others.get(ix))
            .map_or(self.base, |(_, translator)| translator)
    }

    /// The voice ids in the order of [`TranslatedClause::voice`]; the base voice is `None`.
    pub fn voice_id(&self, voice: usize) -> Option<&str> {
        voice
            .checked_sub(1)
            .and_then(|ix| self.others.get(ix))
            .map(|(id, _)| id.as_str())
    }

    /// The `Replace:` lines of each clause; empty unless the translation ran traced.
    pub fn replace_lines(&self) -> Vec<Vec<String>> {
        let lines = |c: &TranslatedClause| {
            c.codes
                .iter()
                .filter_map(|code| match &code.marker {
                    Some(CodeMarker::Replaced(line)) => Some(line.clone()),
                    _ => None,
                })
                .collect()
        };
        self.clauses.iter().map(lines).collect()
    }

    /// One `--ipa` line per clause, empty clauses included (C prints `"%s\n"` per clause).
    pub fn ipa_lines(&self, preserve_punctuation: bool) -> Result<Vec<String>> {
        let line = |c: &TranslatedClause| {
            let t = self.translator(c.voice);
            t.clause_ipa(
                &c.codes,
                preserve_punctuation,
                t.options.ipa_separator,
                t.options.ipa_tie,
            )
        };
        self.clauses.iter().map(line).collect()
    }

    /// The clauses for synthesis.  A clause of another voice reads its phonemes from that
    /// voice's table, the way a `phonSWITCH` word does.
    pub fn clause_codes(&self) -> Vec<ClauseCodes> {
        self.clauses.iter().map(|c| self.synth_clause(c)).collect()
    }

    fn synth_clause(&self, clause: &TranslatedClause) -> ClauseCodes {
        let spoken: Vec<PhonemeCode> = clause
            .codes
            .iter()
            .filter(|c| !(c.code == 0 && c.is_boundary && c.marker.is_none()))
            .cloned()
            .collect();
        ClauseCodes {
            codes: spoken,
            terminator: clause.terminator,
            eof: clause.eof,
            voice_after: clause.voice_after.clone(),
            counters: Some(clause.counters),
        }
    }

    /// One `-x` line per clause.
    pub fn mnemonic_lines(&self, sep: Option<char>, tie: Option<char>) -> Result<Vec<String>> {
        self.clauses
            .iter()
            .map(|c| {
                self.translator(c.voice)
                    .clause_mnemonics(&c.codes, sep, tie)
            })
            .collect()
    }
}

impl Translator {
    /// Read and translate a markup text clause by clause.
    pub fn translate_ssml(&self, text: &str, settings: SsmlSettings) -> Result<SsmlDocument<'_>> {
        self.translate_ssml_with_sounds(text, settings, &|_| None)
    }

    /// As [`translate_ssml`](Self::translate_ssml); `load_sound` is `LoadSoundFile2`: the
    /// sound-icon index of an `<audio src>` file, or `None` when it cannot be loaded.
    pub fn translate_ssml_with_sounds(
        &self,
        text: &str,
        settings: SsmlSettings,
        load_sound: &dyn Fn(&str) -> Option<i32>,
    ) -> Result<SsmlDocument<'_>> {
        self.translate_ssml_with_hooks(text, settings, load_sound, None)
    }

    /// As [`translate_ssml_with_sounds`](Self::translate_ssml_with_sounds); `uri_callback` is the
    /// `espeak_SetUriCallback` hook: `<audio src>` goes to it as `(uri, xmlbase)` and a result of 0
    /// accepts the audio as a PLAY event.
    pub fn translate_ssml_with_hooks(
        &self,
        text: &str,
        settings: SsmlSettings,
        load_sound: &dyn Fn(&str) -> Option<i32>,
        uri_callback: Option<&super::readclause::ssml_tag::UriCallback>,
    ) -> Result<SsmlDocument<'_>> {
        let reading = Reading {
            ssml: true,
            start: None,
        };
        self.translate_message(text, settings, reading, load_sound, uri_callback)
    }

    /// As [`translate_ssml_with_hooks`](Self::translate_ssml_with_hooks), for markup or
    /// plain text, speaking from `reading.start`: the clauses before it keep their counts
    /// but have no phonemes (see [`SsmlDocument::skipped_clauses`]).
    pub fn translate_message(
        &self,
        text: &str,
        settings: SsmlSettings,
        reading: Reading<'_>,
        load_sound: &dyn Fn(&str) -> Option<i32>,
        uri_callback: Option<&super::readclause::ssml_tag::UriCallback>,
    ) -> Result<SsmlDocument<'_>> {
        let voices = list_voices(&self.data_dir);
        let all_voices = list_catalog(&self.data_dir);
        let catalog = EntryCatalog(&all_voices);
        let env = self.ssml_env(&catalog, load_sound, uri_callback);
        let mut state = self.opening_state(&voices, &catalog, &settings);
        state.skip_marker = start::skip_marker(reading.start);
        let options = ReaderOptions {
            ssml: reading.ssml,
            phoneme_input: self.phoneme_input,
            ..self.reader_options()
        };
        let mut reader = ClauseReader::new(text, options, SsmlTags::new(state, env));
        start::arm(reading.start, &mut reader);
        let mut doc = SsmlDocument::empty(self);
        doc.read(&mut reader, reading.start, (&voices, &all_voices))?;
        Ok(doc)
    }

    fn ssml_env<'e>(
        &self,
        voices: &'e EntryCatalog<'e>,
        load_sound: &'e dyn Fn(&str) -> Option<i32>,
        uri_callback: Option<&'e super::readclause::ssml_tag::UriCallback>,
    ) -> SsmlEnv<'e> {
        SsmlEnv {
            voices,
            tone_language: crate::dictionary::rules::tone_language(&self.options.lang),
            n_outbuf: ReaderOptions::default().n_buf,
            pause_factors: &pause_factors,
            load_sound,
            uri_callback,
        }
    }

    /// The reader's markup state as a message starts.
    fn opening_state(
        &self,
        voices: &[VoiceEntry],
        catalog: &EntryCatalog<'_>,
        settings: &SsmlSettings,
    ) -> SsmlState {
        let variant = crate::voices::variant_file_name(&settings.base_variant);
        let base = self.base_voice(voices, &settings.base_variant);
        let mut state = SsmlState::new(self.speech_defaults(settings), base, &variant);
        state.voice.current_voice_id = state.voice.voice_from_stack(catalog, 1);
        state
    }

    pub(super) fn translate_source_clause(
        &self,
        clause: SourceClause,
        voice: usize,
        carry: &mut ClauseCarry,
    ) -> Result<TranslatedClause> {
        let terminator = match clause.tone_override {
            Some(tone) => Terminator::from_bits(
                (clause.terminator.bits() & !0x7000) | (u32::from(tone) << 12),
            ),
            None => clause.terminator,
        };
        let no_tonic = u32::from(terminator.intonation()) == u32::from(INTONATION_NONE);
        let say_as = carry.say_as;
        let cut = self.cut_clause_words(&clause.text, &clause.charix, say_as.mode, say_as.digits());
        let mut codes = self.translate_clause(&clause.text, no_tonic, carry, &cut)?;
        mark_sourceless_words(&mut codes, &cut);
        let abbreviated = clause.terminator.dot_after_last_word()
            && codes
                .iter()
                .any(|c| matches!(c.marker, Some(CodeMarker::AbbreviationDot)));
        let terminator = if abbreviated {
            terminator.after_abbreviation()
        } else {
            terminator
        };
        let counters = carry
            .counts
            .clause(&clause, terminator, &codes, sat(cut.len()));
        let word_ix = cut.iter().map(|w| w.sourceix.max(0) as u32).collect();
        Ok(TranslatedClause {
            codes,
            terminator,
            eof: clause.eof,
            voice_after: clause.voice_change,
            voice,
            counters,
            word_ix,
        })
    }

    fn speech_defaults(&self, settings: &SsmlSettings) -> [i32; N_SPEECH_PARAM] {
        let mut d = [0; N_SPEECH_PARAM];
        d[P_RATE] = settings.rate_wpm;
        d[P_VOLUME] = settings.volume;
        d[P_PITCH] = settings.pitch;
        d[P_RANGE] = settings.range;
        d[P_PUNCTUATION] = i32::from(self.options.punct.is_some());
        d[P_CAPITALS] = i32::from(self.options.capitals);
        d[P_SSML_BREAK_MUL] = settings.break_mul;
        d
    }

    fn own_voice_entry<'v>(&self, voices: &'v [VoiceEntry]) -> Option<&'v VoiceEntry> {
        select_voice_by_name(voices, &self.options.lang).or_else(|| {
            voices
                .iter()
                .find(|v| v.language.eq_ignore_ascii_case(&self.options.lang))
        })
    }

    /// `SetVoiceStack` after `espeak_ng_SetVoiceByName`: the name as given, the identifier of the
    /// voice file that `LoadVoice` loaded and its language. The variant file's `gender` line sets
    /// the gender `espeak_GetCurrentVoice` reports.
    fn base_voice(&self, voices: &[VoiceEntry], variant: &str) -> BaseVoice {
        let entry = self.own_voice_entry(voices);
        let languages = entry
            .map(|v| v.languages.iter().map(|(l, _)| l.clone()).collect())
            .unwrap_or_else(|| vec![self.options.lang.clone()]);
        let with_variant = |stem: &str, v: &str| {
            if variant.is_empty() {
                stem.to_string()
            } else {
                format!("{stem}+{v}")
            }
        };
        let file =
            crate::voices::load_variant(&self.data_dir, variant).filter(|_| !variant.is_empty());
        BaseVoice {
            identifier: entry
                .map(|v| with_variant(&v.file, &crate::voices::variant_file_name(variant))),
            name: with_variant(&self.options.lang, variant),
            languages,
            current_gender: file.map(|v| variant_gender(v.gender)),
            ..BaseVoice::default()
        }
    }

    pub(super) fn reader_options(&self) -> ReaderOptions {
        let punctlist = self.options.punct.clone().unwrap_or_default();
        ReaderOptions {
            ssml: true,
            punctuation: match &self.options.punct {
                Some(list) if list.is_empty() => 1,
                Some(_) => 2,
                None => 0,
            },
            punctlist,
            capitals: u32::from(self.options.capitals),
            ..ReaderOptions::default()
        }
    }

    /// The phoneme string of one clause in `format`.
    pub(super) fn clause_line(
        &self,
        codes: &[PhonemeCode],
        format: crate::engine::PhonemeTrace,
    ) -> Result<String> {
        if format.ipa {
            self.clause_ipa(codes, false, format.separator, format.tie)
        } else {
            self.clause_mnemonics(codes, format.separator, format.tie)
        }
    }

    fn clause_ipa(
        &self,
        codes: &[PhonemeCode],
        preserve_punctuation: bool,
        separator: Option<char>,
        tie: Option<char>,
    ) -> Result<String> {
        let loaded = self.loaded_data()?;
        let codes = self.lowered_codes(codes, &loaded.phdata);
        let ipa = super::phoneme_ipa::codes_to_ipa_opts(
            &codes,
            &loaded.phdata,
            &self.data_dir,
            &self.options.lang,
            preserve_punctuation,
            tie,
            separator,
        );
        Ok(ipa.trim_end_matches('\n').replace('\n', " "))
    }

    fn clause_mnemonics(
        &self,
        codes: &[PhonemeCode],
        sep: Option<char>,
        tie: Option<char>,
    ) -> Result<String> {
        let loaded = self.loaded_data()?;
        let codes = self.lowered_codes(codes, &loaded.phdata);
        let x = crate::phoneme_text::format_mnemonics(
            &codes,
            &loaded.phdata,
            sep,
            tie,
            &self.data_dir,
            &self.options.lang,
        );
        Ok(x.trim_end_matches('\n').replace('\n', " "))
    }

    fn lowered_codes(
        &self,
        codes: &[PhonemeCode],
        phdata: &crate::phoneme::PhonemeData,
    ) -> Vec<PhonemeCode> {
        let codes = without_sourceless_gaps(codes);
        if crate::dictionary::rules::tone_language(&self.options.lang) {
            return codes.to_vec();
        }
        super::lower_stress_before_emphasis(&codes, phdata, &self.data_dir, &self.options.lang)
    }
}

impl<'a> SsmlDocument<'a> {
    fn empty(base: &'a Translator) -> SsmlDocument<'a> {
        SsmlDocument {
            base,
            others: Vec::new(),
            clauses: Vec::new(),
            names: NameData::default(),
            uri_clauses: Vec::new(),
            skipped: 0,
            tone_flags: None,
            clause_tone_flags: Vec::new(),
            voice_switched: false,
            clause_voice_switched: Vec::new(),
        }
    }

    /// `SpeakNextClause` until the reader is at the end; `voices` are the language
    /// voices and the whole catalog.
    fn read(
        &mut self,
        reader: &mut ClauseReader<SsmlTags<'_>>,
        start: Option<&StartAt>,
        (voices, all_voices): (&[VoiceEntry], &[VoiceEntry]),
    ) -> Result<()> {
        let (mut voice, mut carry) = (0, ClauseCarry::default());
        let mut caps = self.base.options.emphasize_allcaps;
        while !reader.at_end() {
            let translated = self.next_clause(reader, start, voice, &mut carry)?;
            if let Some(id) = &translated.voice_after {
                self.voice_switched = true;
                if let Some(flags) = self.voice_tone_flags(id, all_voices) {
                    caps = flags & 0x100 != 0;
                    self.tone_flags = Some(flags);
                }
                voice = self.voice_for(id, voices, caps);
                if let Some(entry) = voice_file_entry(all_voices, id) {
                    reader
                        .tags_mut()
                        .state
                        .voice
                        .voice_loaded(language_names(entry), id);
                }
            }
            self.clauses.push(translated);
            self.clause_tone_flags.push(self.tone_flags);
            self.clause_voice_switched.push(self.voice_switched);
        }
        self.names = reader.tags_mut().state.names.clone();
        self.uri_clauses = std::mem::take(&mut reader.tags_mut().state.uri_clauses);
        Ok(())
    }

    fn next_clause(
        &mut self,
        reader: &mut ClauseReader<SsmlTags<'_>>,
        start: Option<&StartAt>,
        voice: usize,
        carry: &mut ClauseCarry,
    ) -> Result<TranslatedClause> {
        reader.tags_mut().state.reading_clause = self.clauses.len();
        let clause = reader.next_clause(&ClauseLang(self.translator(voice)));
        let unspoken = reader.skipping();
        let mut translated = self
            .translator(voice)
            .translate_source_clause(clause, voice, carry)?;
        if unspoken && start::skip(start, reader, &mut translated) {
            self.skipped += 1;
        }
        Ok(translated)
    }

    /// `option_tone_flags` after `LoadVoiceVariant(id)`: the `intonation` keyword of the voice
    /// file or its variant, `None` when neither has one.
    fn voice_tone_flags(&self, id: &str, all_voices: &[VoiceEntry]) -> Option<i32> {
        let (_, variant) = super::split_voice_variant(id);
        let files = crate::voices::voice_file_texts(
            &self.base.data_dir,
            voice_file_entry(all_voices, id),
            variant,
        );
        crate::synthesize::cgen::voicefile::tone_flags(&files)
    }

    /// The translator for the voice `id`, with the capitals emphasis the tone flags give.
    fn voice_for(&mut self, id: &str, voices: &[VoiceEntry], caps: bool) -> usize {
        if let Some(ix) = self
            .others
            .iter()
            .position(|(v, t)| v == id && t.options.emphasize_allcaps == caps)
        {
            return ix + 1;
        }
        let file = id.split('+').next().unwrap_or(id);
        let lang = voices
            .iter()
            .find(|v| v.file == file)
            .map(|v| v.language.clone());
        let own = lang.as_deref() == Some(self.base.options.lang.as_str())
            || self.base_id_is(file, voices);
        let dir = &self.base.data_dir;
        let tr = match lang
            .filter(|_| !own)
            .and_then(|l| Translator::new(&l, Some(dir)).ok())
        {
            Some(mut tr) => {
                tr.set_phoneme_input(self.base.phoneme_input);
                tr.options.emphasize_allcaps = caps;
                tr
            }
            None if self.base.options.emphasize_allcaps == caps => return 0,
            None => self.base.with_emphasize_allcaps(caps),
        };
        self.others.push((id.to_string(), tr));
        self.others.len()
    }

    fn base_id_is(&self, file: &str, voices: &[VoiceEntry]) -> bool {
        self.base
            .own_voice_entry(voices)
            .is_some_and(|v| v.file == file)
    }
}

/// The voice file a voice id (`file` or `file+variant`) names.
fn voice_file_entry<'v>(voices: &'v [VoiceEntry], id: &str) -> Option<&'v VoiceEntry> {
    let file = id.split('+').next().unwrap_or(id);
    voices.iter().find(|v| v.file == file)
}

/// `voice_languages` after `LoadVoice`: every `language` line except `variant`.
fn language_names(entry: &VoiceEntry) -> Vec<String> {
    entry
        .languages
        .iter()
        .filter(|(l, _)| l != "variant")
        .map(|(l, _)| l.clone())
        .collect()
}

fn pause_factors(wpm: i32) -> (i32, i32) {
    let mut speed = crate::synthesize::cgen::speed::Speed::default();
    speed.set(3, wpm, &crate::synthesize::cgen::voice::WVoice::default());
    (speed.pause_factor, speed.clause_pause_factor)
}

/// The language hooks `ReadClause` reads off the translator.
pub(super) struct ClauseLang<'a>(pub(super) &'a Translator);

fn translator_name(lang: &str) -> u32 {
    let base = super::primary_bcp47_subtag(lang);
    base.bytes()
        .take(3)
        .fold(0, |acc, b| (acc << 8) | u32::from(b))
}

impl ReaderLang for ClauseLang<'_> {
    fn translator_name(&self) -> u32 {
        translator_name(&self.0.options.lang)
    }

    fn ordinal_dot(&self) -> bool {
        self.0.options.number_grammar.ordinals.dot_marks_ordinal
    }

    fn lowercase_sentence(&self) -> bool {
        self.0.options.number_grammar.lowercase_sentence
    }

    fn ignore_or_replace(&self, _c: u32) -> CharMap {
        CharMap::Keep
    }

    fn lookup_special(&self, word: &str) -> Option<String> {
        let dict = self.0.load_dictionary()?;
        crate::dictionary::lookup::lookup(&dict, word, &Default::default())?;
        let loaded = self.0.loaded_data().ok()?;
        let found = super::word_to_phonemes(
            word,
            &dict,
            &loaded.phdata,
            &loaded.stress_opts,
            &self.0.options,
        );
        let phonemes: Vec<u8> = found.phonemes.into_iter().filter(|&b| b != 0).collect();
        (!phonemes.is_empty())
            .then(|| self.0.phoneme_mode_text(&phonemes))
            .flatten()
    }

    /// C `LookupCharName`: with `only`, the character's own list entry and nothing else.
    fn lookup_char_name(&self, c: u32, only: bool) -> String {
        let Some(c) = char::from_u32(c) else {
            return String::new();
        };
        if only {
            return self.lookup_special(&c.to_string()).unwrap_or_default();
        }
        let own = self
            .0
            .char_name_phonemes(c)
            .filter(|ph| ph.first() != Some(&crate::phoneme::PHON_SWITCH));
        own.and_then(|ph| self.0.phoneme_mode_text(&ph))
            .or_else(|| self.0.english_char_name(c))
            .unwrap_or_else(|| format!("[{}(X1)(X1)(X1)]]", super::PHONEME_TEXT_MARK))
    }
}

impl Translator {
    /// C `DecodeWithPhonemeMode`: phonemes as text the translator reads back verbatim.
    fn phoneme_mode_text(&self, phonemes: &[u8]) -> Option<String> {
        let text = self.decoded_name(phonemes)?;
        Some(format!("[{}{text}]]", super::PHONEME_TEXT_MARK))
    }

    fn decoded_name(&self, phonemes: &[u8]) -> Option<String> {
        let loaded = self.loaded_data().ok()?;
        let decoded = crate::dictionary::decode_phonemes(phonemes, &loaded.phdata);
        Some(decoded.strip_prefix("* ").unwrap_or(&decoded).to_string())
    }

    /// C `LookupCharName`'s second try: the English name, between switches to English and back.
    fn english_char_name(&self, c: char) -> Option<String> {
        let own = super::primary_bcp47_subtag(&self.options.lang);
        if own == "en" {
            return None;
        }
        let english = self
            .english
            .get_or_init(|| {
                Translator::new("en", Some(&self.data_dir))
                    .ok()
                    .map(Box::new)
            })
            .as_deref()?;
        let name = english.decoded_name(&english.listed_char_name_phonemes(c)?)?;
        Some(format!(
            "[{}_^_en {name} _^_{own}]]",
            super::PHONEME_TEXT_MARK
        ))
    }
}
