//! The words C's `TranslateClause` cuts from a clause, as far as their number and their source
//! positions (`words[].sourceix`, `words[].length`) go.
//!
//! C cuts the clause one character at a time and inserts spaces where a word ends (a letter
//! after a digit, punctuation after a letter, a capital after a lower-case letter, ...).  The
//! tokenizer cuts differently, so this walks the same characters the way C does and only keeps
//! what the events need: how many words C made, and where each one starts and how long it is.
use super::letters;
use super::plain_events::next_position;
use super::ucd_alpha::{is_alpha, is_emoji};
use crate::cast::{sat, wrap_u8};
use crate::phoneme::{PHON_PAUSE, PHON_PAUSE_NOLINK};

const N_CLAUSE_WORDS: usize = 300;
const N_TR_SOURCE: usize = 800;
const SAYAS_KEY: i32 = 0x24;
const SAYAS_SINGLE_CHARS: i32 = 0x14;
const SAYAS_DIGITS: i32 = 0x40;
const CHAR_EMPHASIS: u32 = 0x0530;
const CHAR_COMMA_BREAK: u32 = 0x0557;
const EMBEDDED_COMMANDS: &str = "PSARHTIVYMUBF";

/// The voice settings `TranslateClause` reads while cutting.
#[derive(Clone, Debug)]
pub(crate) struct CutOptions {
    pub lang: String,
    pub letter_bits_offset: u32,
    pub tone_numbers: bool,
    pub ideographs: bool,
    pub caps_in_word: bool,
    pub caps_word_split: bool,
    pub apostrophe: u8,
    pub char_plus_apostrophe: &'static [char],
    pub irish_prefix_capitals: bool,
    pub word_punct: &'static [char],
    pub decimal_sep: char,
    pub dutch_ij: bool,
}

/// One word of `words[]`: the clause character it counts from and its length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CutWord {
    /// The bytes of the clause text the word was cut from, `start == end` for a word of none.
    pub start: usize,
    pub end: usize,
    pub sourceix: i32,
    pub length: usize,
    /// The reader's `charix` of the character the word's text starts with, `0` when that is
    /// a bracket or blank.
    pub first: i32,
    /// The word ends in a tone number the reader kept with its syllable (`有3`): the word is
    /// translated as several, and each reports the whole cut word.
    pub tone: bool,
    /// The word has no phonemes, so no phoneme code takes its position.
    pub silent: bool,
}

/// The word being cut: where it starts in `sbuf` and its position, length and first
/// character in the source.
#[derive(Clone, Copy, Default)]
struct Open {
    start: usize,
    sourceix: i32,
    length: usize,
    first: Option<i32>,
    bytes: Option<(usize, usize)>,
}

struct Cut<'a> {
    o: &'a CutOptions,
    source: Vec<u8>,
    charix: Vec<i32>,
    top: usize,
    sayas: i32,
    sayas_digits: usize,
    embedded_count: usize,
    words: Vec<CutWord>,
    nospace: Vec<bool>,
    replace: &'a [(Vec<char>, String)],
    ignore_next: usize,
    inserts: Vec<u32>,
}

/// The words C cuts from `text` (the clause as the reader left it, closing space included),
/// with the reader's `charix` (the value of a character sits at the byte after it).
pub(crate) fn cut_words(
    text: &str,
    charix: &[i32],
    sayas: i32,
    sayas_digits: usize,
    o: &CutOptions,
    replace: &[(Vec<char>, String)],
) -> Vec<CutWord> {
    let top = charix.len().saturating_sub(1);
    let mut ix = charix.to_vec();
    ix.resize(top + 1, 0);
    ix.extend([0, 0x7fff, 0]);
    let mut cut = Cut {
        o,
        source: text.bytes().chain([0, 0, 0, 0]).collect(),
        charix: ix,
        top,
        sayas,
        sayas_digits,
        embedded_count: 0,
        words: Vec::new(),
        nospace: Vec::new(),
        replace,
        ignore_next: 0,
        inserts: Vec::new(),
    };
    cut.run();
    cut.words
}

impl super::Translator {
    /// The words C cuts from the clause `text` read with `charix`, in the say-as state it starts in.
    pub(crate) fn cut_clause_words(
        &self,
        text: &str,
        charix: &[i32],
        sayas: i32,
        sayas_digits: usize,
    ) -> Vec<CutWord> {
        let g = &self.options.number_grammar;
        let options = CutOptions {
            lang: super::primary_bcp47_subtag(&self.options.lang).to_string(),
            letter_bits_offset: self.options.letter_bits_offset,
            tone_numbers: g.tone_numbers,
            ideographs: g.ideographs,
            caps_in_word: g.caps_mark_stress,
            caps_word_split: g.caps_word_split,
            apostrophe: g.apostrophe,
            char_plus_apostrophe: g.char_plus_apostrophe,
            irish_prefix_capitals: g.irish_prefix_capitals,
            word_punct: g.word_punct,
            decimal_sep: g.decimal_separator,
            dutch_ij: g.dutch_ij,
        };
        // Without loaded dictionary data the clause is cut with no replacement list.
        let data = self.loaded_data().ok();
        let replace = data
            .as_ref()
            .map(|d| d.dict.replace_pairs.as_slice())
            .unwrap_or_default();
        cut_words(text, charix, sayas, sayas_digits, &options, replace)
    }
}

impl CutWord {
    /// The position and length the word's events report.
    pub(crate) fn source(&self) -> super::SourceIx {
        super::SourceIx {
            ix: self.sourceix.max(0) as u32,
            len: wrap_u8(self.length.min(31)),
        }
    }
}

/// Gives each word start the position and length C cut for the word that starts there, or
/// for the word it lies inside when C translated that one word in several pieces.
pub(crate) fn apply_cut_words(codes: &mut [super::PhonemeCode], cut: &[CutWord]) {
    let switched: Vec<bool> = (0..codes.len())
        .map(|i| opens_switch(codes.get(i..).unwrap_or_default()))
        .collect();
    let cut: Vec<CutWord> = cut.iter().copied().filter(|w| !w.silent).collect();
    let starts = codes.iter().filter(|c| c.source.is_some()).count();
    let in_order = starts == cut.len() && cut.iter().any(|w| w.first == 0 || w.sourceix == 0);
    let mut nth = 0;
    let mut owner: Option<(super::SourceIx, super::SourceIx)> = None;
    for (code, switched) in codes.iter_mut().zip(switched) {
        let Some(source) = code.source.as_mut() else {
            continue;
        };
        let original = *source;
        nth += 1;
        let found = if in_order {
            cut.get(nth - 1)
        } else {
            cut.iter()
                .find(|w| w.first > 0 && w.first as u32 == source.ix)
        };
        let inside = |w: &&CutWord| (switched || w.tone) && covers(w, source.ix);
        if let Some(word) = found.or_else(|| cut.iter().find(inside)) {
            *source = word.source();
        } else if let Some((_, word)) = owner.filter(|&(was, _)| next_position(was) == original) {
            *source = next_position(word);
            continue;
        }
        owner = Some((original, *source));
    }
}

/// Whether the word that starts at the first of `codes` is read through another language's
/// dictionary.
fn opens_switch(codes: &[super::PhonemeCode]) -> bool {
    let pause = |c: &super::PhonemeCode| {
        c.marker.is_none() && matches!(c.code, PHON_PAUSE | PHON_PAUSE_NOLINK)
    };
    codes
        .iter()
        .find(|c| !pause(c))
        .or(codes.first())
        .is_some_and(|c| matches!(c.marker, Some(super::CodeMarker::LangSwitch(_))))
}

/// Whether `ix` lies inside the word C cut, past its first character: C translated the word in
/// pieces (one per character) that all report the whole word.
fn covers(word: &CutWord, ix: u32) -> bool {
    let first = word.first.max(0) as u32;
    first > 0 && (first..first + sat::<_, u32>(word.length)).contains(&ix)
}

fn is_digit09(c: u32) -> bool {
    (0x30..=0x39).contains(&c)
}

fn is_digit(c: u32) -> bool {
    char::from_u32(c).is_some_and(|c| c.is_ascii_digit() || (!c.is_ascii() && c.is_numeric()))
}

fn upper(c: u32) -> bool {
    char::from_u32(c).is_some_and(char::is_uppercase)
}

fn lower(c: u32) -> bool {
    char::from_u32(c).is_some_and(char::is_lowercase)
}

fn alpha(c: u32) -> bool {
    char::from_u32(c).is_some_and(is_alpha)
}

fn emoji(c: u32) -> bool {
    char::from_u32(c).is_some_and(is_emoji)
}

fn bracket(c: u32) -> bool {
    c == 0xe000 + u32::from('<') || char::from_u32(c).is_some_and(super::is_bracket)
}

fn iswspace(c: u32) -> bool {
    char::from_u32(c).is_some_and(super::readclause::attrs::is_space)
}

fn is_space(c: u32) -> bool {
    c != 0 && ((0x2500..0x25a0).contains(&c) || (0xfff9..=0xffff).contains(&c) || iswspace(c))
}

fn lowered(c: u32) -> u32 {
    char::from_u32(c)
        .and_then(|c| c.to_lowercase().next())
        .map_or(c, u32::from)
}

fn uppered(c: u32) -> u32 {
    char::from_u32(c)
        .and_then(|c| c.to_uppercase().next())
        .map_or(c, u32::from)
}

/// C's `TranslateChar` for Hangul: syllables and compatibility jamo split into jamo.
fn hangul_char(c: u32) -> Option<(u32, u32)> {
    if (0xac00..=0xd7af).contains(&c) {
        let code = c - 0xac00;
        let (initial, medial, last) = ((code / 28) / 21, (code / 28) % 21, code % 28);
        return Some(if initial == 11 {
            (medial + 0x1161, if last > 0 { last + 0x11a7 } else { 0 })
        } else {
            (
                initial + 0x1100,
                (11 * 28 * 21) + (medial * 28) + last + 0xac00,
            )
        });
    }
    compat_jamo(c).map(|jamo| (jamo, 0))
}

/// The jamo that C's `hangul_compatibility` table gives a compatibility jamo (U+3130..U+3163).
pub(super) fn compat_jamo(c: u32) -> Option<u32> {
    const COMPAT: [u8; 0x34] = [
        0, 0x00, 0x01, 0xaa, 0x02, 0xac, 0xad, 0x03, 0x04, 0x05, 0xb0, 0xb1, 0xb2, 0xb3, 0xb4,
        0xb4, 0xb6, 0x06, 0x07, 0x08, 0xb9, 0x09, 0x0a, 0xbc, 0x0c, 0x0d, 0x0e, 0x0f, 0x10, 0x11,
        0x12, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x6b, 0x6c, 0x6d, 0x6e,
        0x6f, 0x70, 0x71, 0x72, 0x73, 0x74, 0x75,
    ];
    let code = c.checked_sub(0x3130)? as usize;
    COMPAT.get(code).map(|&jamo| u32::from(jamo) + 0x1100)
}

const SCHWA: u32 = 0x0259;

impl Cut<'_> {
    /// C's `TranslateChar` as far as it changes how a word is cut.  `source_index` is the byte
    /// after `c`; Afrikaans drops the `n` of `'n` from the source.
    fn translate_char(
        &mut self,
        prev_in: u32,
        c: u32,
        next_in: u32,
        source_index: usize,
    ) -> (u32, u32) {
        if let Some(split) = hangul_char(c) {
            return split;
        }
        if let Some(schwa) = self.apostrophe_schwa(prev_in, c, next_in, source_index) {
            return (schwa, 0);
        }
        let (new_c, insert) = self.substitute_char(c, next_in, source_index);
        (new_c, self.unrepeated(insert))
    }

    /// Returns `insert` the first time it is made after this source character, else 0,
    /// which ends rules that reinsert each other.
    fn unrepeated(&mut self, insert: u32) -> u32 {
        if insert == 0 || self.inserts.contains(&insert) {
            return 0;
        }
        self.inserts.push(insert);
        insert
    }

    fn apostrophe_schwa(
        &mut self,
        prev_in: u32,
        c: u32,
        next_in: u32,
        source_index: usize,
    ) -> Option<u32> {
        let afrikaans = self.o.lang == "af";
        if !(afrikaans || self.o.lang == "nl") || c != u32::from('\'') || alpha(prev_in) {
            return None;
        }
        let (next2, _) = self.char_at(source_index + 1);
        if !is_space(next2) || (next_in != u32::from('n') && next_in != u32::from('t')) {
            return None;
        }
        if next_in == u32::from('n') && afrikaans {
            if let Some(b) = self.source.get_mut(source_index) {
                *b = b' ';
            }
        }
        Some(SCHWA)
    }

    /// C `SubstituteChar`: what the voice's `.replace` rules make of `c`, and a character to
    /// insert after it. `8` drops a character that an earlier rule matched.
    fn substitute_char(&mut self, c: u32, next_in: u32, at: usize) -> (u32, u32) {
        if self.ignore_next > 0 {
            self.ignore_next -= 1;
            return (8, 0);
        }
        let first = if upper(c) { lowered(c) } else { c };
        let replace = self.replace;
        let found = replace
            .iter()
            .find(|(from, _)| self.replaces(from, first, at));
        let Some((from, to)) = found else {
            return (c, 0);
        };
        let mut to = to.chars().map(u32::from);
        let Some(new_c) = to.next() else {
            return (c, 0);
        };
        let insert = to.next().unwrap_or(0);
        self.ignore_next = from.len().saturating_sub(1);
        if !upper(c) {
            return (new_c, insert);
        }
        (
            uppered(new_c),
            if upper(next_in) {
                uppered(insert)
            } else {
                insert
            },
        )
    }

    /// C `FindReplacementChars`: whether the rule `from` matches `first` and the text at `at`.
    fn replaces(&self, from: &[char], first: u32, mut at: usize) -> bool {
        let mut from = from.iter().map(|&f| u32::from(f));
        from.next() == Some(first)
            && from.all(|expected| {
                let (c, n) = self.char_at(at);
                at += n;
                lowered(c) == expected
            })
    }

    fn at(&self, j: usize) -> i32 {
        self.charix.get(j).copied().unwrap_or(0)
    }

    fn byte(&self, j: usize) -> u8 {
        self.source.get(j).copied().unwrap_or(0)
    }

    /// `utf8_in`: the character at byte `j` and its length.
    fn char_at(&self, j: usize) -> (u32, usize) {
        let rest = self.source.get(j..).unwrap_or_default();
        let n = match rest.first() {
            Some(b) if *b >= 0xf0 => 4,
            Some(b) if *b >= 0xe0 => 3,
            Some(b) if *b >= 0xc0 => 2,
            _ => 1,
        };
        match rest
            .get(..n)
            .and_then(|b| std::str::from_utf8(b).ok())
            .and_then(|s| s.chars().next())
        {
            Some(c) => (u32::from(c), n),
            None => (u32::from(rest.first().copied().unwrap_or(0)), 1),
        }
    }

    /// `utf8_in2(.., 1)`: the character that ends just before byte `j`.
    fn char_before(&self, j: usize) -> u32 {
        let mut from = j.saturating_sub(1);
        while from > 0 && self.byte(from) & 0xc0 == 0x80 {
            from -= 1;
        }
        self.char_at(from).0
    }

    /// `CalcWordLength`: the position of the word at or after `from` and its length.
    fn word_length(&self, from: usize) -> (i32, usize) {
        let mut j = from;
        while j < self.top && self.at(j) <= 0 {
            j += 1;
        }
        let sourceix = self.at(j);
        let mut length = 0;
        while self.at(j) != 0 {
            length += usize::from(self.at(j) != -1);
            j += 1;
        }
        (sourceix, length)
    }

    /// `EmbeddedCommand`: the index after the command at `from`, or `None` when it is no command.
    fn embedded_command(&mut self, from: usize) -> Option<usize> {
        let mut at = from;
        if matches!(self.byte(at), b'+' | b'-') {
            at += 1;
        }
        let rest = self.source.get(at..).unwrap_or_default();
        let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
        let value = rest
            .get(..digits)
            .and_then(|d| std::str::from_utf8(d).ok())
            .and_then(|s| s.parse::<i32>().ok());
        at += digits;
        let letter = self.byte(at);
        at += 1;
        let cmd = EMBEDDED_COMMANDS
            .find(char::from(letter))
            .filter(|_| letter != 0)?;
        if cmd + 1 == 9 {
            self.sayas = value.unwrap_or(0);
            self.sayas_digits = 0;
        }
        Some(at)
    }

    fn run(&mut self) {
        let (sourceix, length) = self.word_length(0);
        let mut scan = Scan::new(sourceix, length);
        while !scan.finished && scan.sbuf.len() < N_TR_SOURCE - 1 {
            self.step(&mut scan);
        }
        if self.words.is_empty() && self.embedded_count > 0 {
            self.words.push(CutWord {
                start: 0,
                end: 0,
                sourceix: 0,
                length: 0,
                first: 0,
                tone: false,
                silent: false,
            });
        }
    }

    fn step(&mut self, s: &mut Scan) {
        let Some(mut st) = self.read_step(s) else {
            return;
        };
        if self.classify(s, &mut st) == Flow::Skip {
            return;
        }
        if is_space(st.c) {
            self.end_word(s, &st);
        } else if s.sbuf.len() < N_TR_SOURCE - 4 {
            s.sbuf.push(st.c);
            let start = s.cur.bytes.map_or(st.prev_source_index, |(start, _)| start);
            s.cur.bytes = Some((start, s.source_index));
            if s.cur.first.is_none() {
                s.cur.first = Some(if st.inserted {
                    0
                } else {
                    self.at(s.source_index)
                });
            }
        }
    }

    fn read_step(&mut self, s: &mut Scan) -> Option<Step> {
        let prev_out2 = s.prev_out;
        s.prev_out = *s.sbuf.last().unwrap_or(&0x20);
        if self.o.tone_numbers && is_digit09(s.prev_out) && alpha(prev_out2) {
            s.prev_out = u32::from('a');
        }
        if s.prev_in_save != 0 {
            s.prev_in = s.prev_in_save;
            s.prev_in_save = 0;
        } else if s.source_index > 0 {
            s.prev_in = self.char_before(s.source_index);
        }
        let prev_source_index = s.source_index;
        let inserted = s.char_inserted != 0;
        let mut c = if inserted {
            std::mem::take(&mut s.char_inserted)
        } else {
            self.inserts.clear();
            let (ch, n) = self.char_at(s.source_index);
            s.source_index += n;
            ch
        };
        let (next_in, next_in_nbytes) = if c == 0 {
            s.finished = true;
            c = 0x20;
            (0x20, 0)
        } else {
            self.char_at(s.source_index)
        };
        let mut st = Step {
            c,
            next_in,
            next_in_nbytes,
            prev_out2,
            inserted,
            prev_source_index,
        };
        if st.c == 1 && self.control_char(s, &mut st) == Flow::Skip {
            return None;
        }
        Some(st)
    }

    fn control_char(&mut self, s: &mut Scan, st: &mut Step) -> Flow {
        let srcix = s.source_index - 1;
        if s.prev_in != 0x20 {
            st.c = 0x20;
            s.prev_in_save = st.c;
            s.source_index -= 1;
            return Flow::Keep;
        }
        if let Some(end) = self.embedded_command(s.source_index) {
            self.embedded_count += 1;
            s.source_index = end;
        }
        s.prev_in_save = s.prev_in;
        self.source
            .iter_mut()
            .take(s.source_index)
            .skip(srcix)
            .for_each(|b| *b = b' ');
        s.source_index = srcix;
        Flow::Skip
    }

    fn classify(&mut self, s: &mut Scan, st: &mut Step) -> Flow {
        if self.sayas == SAYAS_KEY && st.c != 0x20 {
            if s.prev_in == 0x20 && st.next_in == 0x20 {
                self.sayas = SAYAS_SINGLE_CHARS;
            }
            st.c = lowered(st.c);
        }
        if s.phoneme_mode {
            phoneme_mode_char(s, st);
        } else if (self.sayas & 0xf0) == SAYAS_DIGITS {
            self.say_as_digit_char(s, st);
        } else if self.sayas & 0x10 == 0 {
            return self.plain_char(s, st);
        }
        Flow::Keep
    }

    fn say_as_digit_char(&mut self, s: &mut Scan, st: &mut Step) {
        if is_digit09(st.c) {
            self.sayas_digits += 1;
            if self.sayas_digits > (self.sayas & 0xf) as usize {
                s.break_word(st);
                self.sayas_digits = 0;
            }
        } else {
            self.sayas_digits = 0;
            if is_digit09(s.prev_out) {
                s.break_word(st);
            }
        }
    }

    fn plain_char(&mut self, s: &mut Scan, st: &mut Step) -> Flow {
        normalize_quote(s.prev_out, st);
        let (tc, insert) = self.translate_char(s.prev_in, st.c, st.next_in, s.source_index);
        st.c = tc;
        if insert != 0 {
            s.char_inserted = insert;
        }
        if matches!(st.c, 8 | 0xfe0e | 0xfe0f) {
            return Flow::Skip;
        }
        if s.char_inserted != 0 {
            st.next_in = s.char_inserted;
        }
        self.split_after_non_alpha(s, st);
        split_after_digit_or_comma(s, st);
        if is_char(st.c, '[') && st.next_in == 2 {
            s.phoneme_mode = true;
            s.source_index += 1;
            return Flow::Skip;
        }
        self.classify_by_char(s, st);
        Flow::Keep
    }

    fn split_after_non_alpha(&self, s: &mut Scan, st: &mut Step) {
        let o = self.o;
        let c = st.c;
        if alpha(c) || is_space(c) || within_word(o, c) || !alpha(s.prev_out) {
            return;
        }
        let tone_digit = o.tone_numbers && is_digit09(c) && !is_digit09(st.next_in);
        let zwj = c == 0x200d && emoji(s.prev_out) && emoji(st.next_in);
        let tag = (0xe0020..=0xe007f).contains(&c) && emoji(s.prev_out);
        if !(tone_digit || zwj || tag) {
            s.break_word(st);
        }
        s.has_tone |= tone_digit;
    }

    fn classify_by_char(&mut self, s: &mut Scan, st: &mut Step) {
        let c = st.c;
        if alpha(c) {
            self.alpha_char(s, st);
        } else if is_char(c, '-') {
            hyphen_char(s, st);
        } else if is_char(c, '.') {
            self.dot_char(s, st);
        } else if is_char(c, '\'') {
            self.apostrophe_char(s, st);
        } else if is_char(c, '_') {
            st.c = 0x20;
        } else if is_digit09(c) {
            self.digit_char(s, st);
        }
    }

    fn alpha_char(&mut self, s: &mut Scan, st: &mut Step) {
        let o = self.o;
        let (emoji_join, emoji_break) = emoji_joins(s, st.c);
        let foreign = |x: u32| {
            letters::alphabet_from_char(x).is_some_and(|a| a.offset != o.letter_bits_offset)
        };
        let split_ideograph = o.ideographs && (st.c > 0x3040 || s.prev_out > 0x3040);
        let starts_word = emoji_break
            || !alpha(s.prev_out)
            || split_ideograph
            || emoji(st.c) != emoji(s.prev_out)
            || foreign(st.c) != foreign(s.prev_out);
        if !emoji_join && starts_word {
            self.break_before_alpha(s, st);
        }
        if st.c != 0x20 {
            self.count_letter(s, st);
        }
        if upper(st.c) {
            self.upper_char(s, st);
        } else if (s.all_upper || s.other_flags) && s.letter_count > 2 {
            self.lower_after_caps(s, st);
        } else {
            s.all_upper = false;
            s.other_flags = false;
        }
    }

    fn break_before_alpha(&self, s: &mut Scan, st: &mut Step) {
        if !within_word(self.o, s.prev_out) {
            s.letter_count = 0;
        }
        if s.prev_out != 0x20 && !within_word(self.o, s.prev_out) {
            s.break_word(st);
            if !bracket(s.prev_out) {
                s.next_nospace = true;
            }
        } else if s.prev_out == 0x20
            && s.sbuf.iter().rev().nth(1).is_some_and(|&x| is_digit09(x))
            && !is_digit09(s.prev_in)
        {
            s.insert_space_before_word();
        }
    }

    fn count_letter(&self, s: &mut Scan, st: &mut Step) {
        s.letter_count += 1;
        let off = self.o.letter_bits_offset;
        if off > 0
            && ((st.c < 0x250 && s.prev_out >= off)
                || (st.c >= off && s.letter_count > 1 && s.prev_out < 0x250))
            && alpha(s.prev_out)
        {
            s.break_word(st);
        }
    }

    fn upper_char(&mut self, s: &mut Scan, st: &mut Step) {
        st.c = lowered(st.c);
        if self.o.caps_in_word {
            if !s.syllable_marked {
                s.char_inserted = st.c;
                st.c = 0x2c8;
                s.syllable_marked = true;
            }
        } else if lower(s.prev_in) {
            self.split_capital_after_lower(s, st);
        } else if st.c != 0x20 && upper(s.prev_in) && lower(st.next_in) {
            self.split_capital_before_lower(s, st);
        }
    }

    fn split_capital_after_lower(&self, s: &mut Scan, st: &mut Step) {
        let o = self.o;
        let word = s
            .sbuf
            .get(s.cur.start..)
            .unwrap_or_default()
            .iter()
            .filter_map(|&x| char::from_u32(x));
        let keeps = o.irish_prefix_capitals
            && char::from_u32(st.c)
                .is_some_and(|capital| super::irish_prefix_keeps_capital(word, capital));
        if s.prev_out != 0x20 && o.caps_word_split && !keeps {
            st.c = 0x20;
            s.space_inserted = true;
            s.prev_in_save = st.c;
        }
    }

    fn split_capital_before_lower(&self, s: &mut Scan, st: &mut Step) {
        let (next2, _) = self.char_at(s.source_index + st.next_in_nbytes);
        let dutch = self.o.dutch_ij
            && s.letter_count == 2
            && is_char(st.c, 'j')
            && s.prev_in == u32::from('I');
        if !dutch && s.prev_out != 0x20 && alpha(next2) {
            st.c = 0x20;
            s.space_inserted = true;
            s.prev_in_save = st.c;
            s.next_nospace = true;
        }
    }

    fn lower_after_caps(&self, s: &mut Scan, st: &mut Step) {
        if self.o.lang == "en" && is_char(st.c, 's') && st.next_in == 0x20 {
            st.c = 0x20;
            s.other_flags = true;
            if let Some(last) = s.sbuf.last_mut().filter(|l| is_char(**l, '\'')) {
                *last = 0x20;
            }
        } else {
            s.all_upper = false;
            s.other_flags = false;
        }
    }

    fn dot_char(&self, s: &mut Scan, st: &mut Step) {
        if is_char(s.prev_out, '.') {
            s.break_word(st);
        } else if !self.words.is_empty()
            && !self.nospace.last().copied().unwrap_or(false)
            && alpha(s.prev_in)
            && (is_space(st.next_in) || is_char(st.next_in, '-'))
        {
            st.c = 0x20;
        }
    }

    fn apostrophe_char(&self, s: &mut Scan, st: &mut Step) {
        let o = self.o;
        let (prev_in, next_in) = (s.prev_in, st.next_in);
        let in_word = ((is_char(prev_in, '.') && is_char(next_in, 's'))
            || char::from_u32(prev_in).is_some_and(char::is_alphanumeric))
            && alpha(next_in);
        let kept =
            (o.apostrophe & 1 != 0 && alpha(next_in)) || (o.apostrophe & 2 != 0 && alpha(prev_in));
        if in_word || kept {
            s.single_quoted = false;
        } else if char::from_u32(prev_in).is_some_and(|p| o.char_plus_apostrophe.contains(&p))
            && st.prev_out2 == 0x20
        {
            s.single_quoted = false;
            if next_in == 0x20 {
                s.source_index += 1;
            }
        } else if is_char(s.prev_out, 's') && !s.single_quoted {
            st.c = 0x20;
        } else {
            s.single_quoted = is_space(s.prev_out);
            st.c = 0x20;
        }
    }

    fn digit_char(&self, s: &mut Scan, st: &mut Step) {
        let o = self.o;
        if o.tone_numbers && alpha(s.prev_out) && !is_digit(st.next_in) {
            return;
        }
        if s.prev_out != 0x20 && !is_digit09(s.prev_out) {
            if s.prev_out != u32::from(o.decimal_sep)
                || (s.decimal_sep_count && o.decimal_sep == ',')
            {
                s.break_word(st);
            } else {
                s.decimal_sep_count = true;
            }
        } else if s.prev_out == 0x20 && alpha(st.prev_out2) && !alpha(s.prev_in) {
            s.insert_space_before_word();
        }
    }

    fn end_word(&mut self, s: &mut Scan, st: &Step) {
        if s.prev_out == 0x20 {
            return;
        }
        if s.space_inserted {
            s.cur.length = self.inserted_word_length(s);
        }
        s.source_index_word = s.source_index;
        s.sbuf.push(0x20);
        if self.words.len() < N_CLAUSE_WORDS - 1 && s.sbuf.len() > s.cur.start {
            self.push_word(s);
        }
        if s.space_inserted {
            s.source_index = st.prev_source_index;
            s.char_inserted = 0;
            s.space_inserted = false;
        }
    }

    fn inserted_word_length(&self, s: &Scan) -> usize {
        let mut length = 0;
        let mut k = s.source_index as isize - 1;
        while k >= s.source_index_word as isize && self.at(k as usize) != 0 {
            length += usize::from(self.at(k as usize) > 0);
            k -= 1;
        }
        length
    }

    fn push_word(&mut self, s: &mut Scan) {
        self.embedded_count = 0;
        let text = s.sbuf.get(s.cur.start..).unwrap_or_default();
        let (start, end) = s.cur.bytes.unwrap_or_default();
        self.words.push(CutWord {
            start,
            end,
            silent: is_silent(text),
            sourceix: s.cur.sourceix,
            length: s.cur.length,
            first: s.cur.first.unwrap_or(0),
            tone: std::mem::take(&mut s.has_tone),
        });
        self.nospace.push(s.word_nospace);
        let (sourceix, length) = self.word_length(s.source_index);
        s.cur = Open {
            start: s.sbuf.len(),
            sourceix,
            length,
            first: None,
            bytes: None,
        };
        s.word_nospace = s.next_nospace;
        s.next_nospace = false;
        s.all_upper = true;
        s.other_flags = false;
        s.syllable_marked = false;
    }
}

struct Scan {
    sbuf: Vec<u32>,
    source_index: usize,
    source_index_word: usize,
    prev_in: u32,
    prev_out: u32,
    prev_in_save: u32,
    char_inserted: u32,
    letter_count: usize,
    all_upper: bool,
    other_flags: bool,
    space_inserted: bool,
    single_quoted: bool,
    decimal_sep_count: bool,
    phoneme_mode: bool,
    syllable_marked: bool,
    finished: bool,
    word_nospace: bool,
    next_nospace: bool,
    has_tone: bool,
    cur: Open,
}

impl Scan {
    fn new(sourceix: i32, length: usize) -> Self {
        let sbuf: Vec<u32> = vec![0, 0x20, 0x20];
        let cur = Open {
            start: sbuf.len(),
            sourceix,
            length,
            first: None,
            bytes: None,
        };
        Scan {
            sbuf,
            source_index: 0,
            source_index_word: 0,
            prev_in: 0x20,
            prev_out: 0x20,
            prev_in_save: 0,
            char_inserted: 0,
            letter_count: 0,
            all_upper: true,
            other_flags: false,
            space_inserted: false,
            single_quoted: false,
            decimal_sep_count: false,
            phoneme_mode: false,
            syllable_marked: false,
            finished: false,
            word_nospace: false,
            next_nospace: false,
            has_tone: false,
            cur,
        }
    }

    fn break_word(&mut self, st: &mut Step) {
        st.c = 0x20;
        self.space_inserted = true;
    }

    fn insert_space_before_word(&mut self) {
        self.sbuf.push(0x20);
        self.cur.start += 1;
    }
}

struct Step {
    c: u32,
    next_in: u32,
    next_in_nbytes: usize,
    prev_out2: u32,
    inserted: bool,
    prev_source_index: usize,
}

#[derive(PartialEq, Eq)]
enum Flow {
    Keep,
    Skip,
}

fn is_char(c: u32, ch: char) -> bool {
    c == u32::from(ch)
}

fn within_word(o: &CutOptions, x: u32) -> bool {
    x == u32::from('\'')
        || x == 0x2019
        || char::from_u32(x).is_some_and(|x| o.word_punct.contains(&x))
}

/// Whether the word holds an announced-bracket marker and otherwise only clause punctuation,
/// spaces or NULs, which C translates to no phonemes.
fn is_silent(word: &[u32]) -> bool {
    let marker = u32::from(super::readclause::ANNOUNCED_BRACKET);
    let clause_punct = |c: u32| char::from_u32(c).is_some_and(|c| ".,;:!?".contains(c));
    word.contains(&marker)
        && word
            .iter()
            .all(|&c| c == marker || c == 0 || c == 0x20 || clause_punct(c))
}

fn is_regional_indicator(x: u32) -> bool {
    (0x1f1e6..=0x1f1ff).contains(&x)
}

fn phoneme_mode_char(s: &mut Scan, st: &mut Step) {
    s.all_upper = false;
    s.other_flags = true;
    if is_char(st.c, ']') && is_char(st.next_in, ']') {
        s.phoneme_mode = false;
        s.source_index += 1;
        st.c = 0x20;
    }
}

fn normalize_quote(prev_out: u32, st: &mut Step) {
    if matches!(st.c, 0x92 | 0xb4 | 0x2019 | 0x2032) {
        st.c = u32::from('\'');
    }
    if (st.c == 0x2018 || is_char(st.c, '?')) && alpha(prev_out) && alpha(st.next_in) {
        st.c = u32::from('\'');
    }
    if st.c == CHAR_EMPHASIS || st.c == CHAR_COMMA_BREAK {
        st.c = 0x20;
    }
}

fn split_after_digit_or_comma(s: &mut Scan, st: &mut Step) {
    if is_digit09(s.prev_out) {
        if !is_digit09(st.c) && !is_char(st.c, '.') && !is_char(st.c, ',') && st.c != 0x20 {
            s.break_word(st);
        }
    } else if is_char(s.prev_in, ',') {
        if is_char(st.c, ',') {
            st.c = 0x20;
        }
    } else {
        s.decimal_sep_count = false;
    }
}

fn emoji_joins(s: &Scan, c: u32) -> (bool, bool) {
    if s.prev_out == 0x200d && emoji(c) {
        return (emoji(s.sbuf.get(s.cur.start).copied().unwrap_or(0)), false);
    }
    if !(emoji(c) && emoji(s.prev_out)) || (0x1f3fb..=0x1f3ff).contains(&c) {
        return (false, false);
    }
    if is_regional_indicator(c) && is_regional_indicator(s.prev_out) {
        let n_ri = s
            .sbuf
            .get(s.cur.start..)
            .unwrap_or_default()
            .iter()
            .rev()
            .take_while(|&&x| is_regional_indicator(x))
            .count();
        return (false, n_ri % 2 == 0);
    }
    (false, true)
}

fn hyphen_char(s: &mut Scan, st: &mut Step) {
    if !is_space(s.prev_in) && alpha(st.next_in) {
        st.c = 0x20;
        s.space_inserted |= s.prev_out != 0x20;
    } else if s.prev_in == 0x20 && st.next_in == 0x20 {
        st.c = 0x20;
    } else if is_char(st.next_in, '-') {
        s.source_index += 1;
        st.c = 0x20;
    } else if s.prev_out == 0x20 && alpha(st.prev_out2) && !alpha(s.prev_in) {
        s.insert_space_before_word();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    fn cut_with_rules(rules: &[(&str, &str)]) -> Option<usize> {
        let replace: Vec<(Vec<char>, String)> = rules
            .iter()
            .map(|(from, to)| (from.chars().collect(), (*to).to_string()))
            .collect();
        let (done, cut) = mpsc::channel();
        std::thread::spawn(move || {
            let options = CutOptions {
                lang: "haw".to_string(),
                letter_bits_offset: 0,
                tone_numbers: false,
                ideographs: false,
                caps_in_word: false,
                caps_word_split: false,
                apostrophe: 0,
                char_plus_apostrophe: &[],
                irish_prefix_capitals: false,
                word_punct: &[],
                decimal_sep: '.',
                dutch_ij: false,
            };
            let words = cut_words("a ", &[0, 1, 0], 0, 0, &options, &replace);
            done.send(words.len())
        });
        cut.recv_timeout(Duration::from_secs(10)).ok()
    }

    #[test]
    fn a_rule_that_reinserts_its_own_letter_ends() {
        assert_eq!(cut_with_rules(&[("a", "aa")]), Some(1));
    }

    #[test]
    fn rules_that_reinsert_each_other_end() {
        assert_eq!(cut_with_rules(&[("a", "ab"), ("b", "ba")]), Some(1));
    }
}
