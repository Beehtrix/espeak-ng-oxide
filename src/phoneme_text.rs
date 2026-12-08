//! Phoneme codes rendered as eSpeak mnemonics, the text `espeak-ng -x` writes
//! and `espeak_TextToPhonemes` returns when IPA is not requested.

use std::path::Path;

use crate::phoneme::PhonemeData;
use crate::translate::ipa_table::{
    PHON_LENGTHEN, PHON_STRESS_2, PHON_STRESS_3, PHON_STRESS_P, PHON_STRESS_P2, PHON_STRESS_PREV,
    PHON_STRESS_TONIC, PHON_STRESS_U,
};
use crate::translate::PhonemeCode;

/// Insert `tie` inside a phoneme's name, before every character after the first
/// that is a letter — C's `--tie` handling in `GetTranslatedPhonemeString`,
/// which turns `tʃ` into `t͡ʃ` and leaves `ˈiː` alone.  Modifier letters and
/// combining marks (U+02B0-U+036F) never take one.
pub fn tie_unit(unit: &str, tie: char) -> String {
    let mut out = String::with_capacity(unit.len() + 2);
    for (i, c) in unit.chars().enumerate() {
        if i > 0 && c.is_alphabetic() && !matches!(c as u32, 0x2b0..=0x36f) {
            out.push(tie);
        }
        out.push(c);
    }
    out
}

struct MnemonicWriter {
    out: String,
    word_units: Vec<String>,
    // A stress marker is written as part of the phoneme it precedes, as in C,
    // where the separator goes *before* the stress: `tS.'i:.z`, not `tS.'.i:.z`.
    pending_stress: String,
    leading_pauses: bool,
    sep: Option<char>,
    tie: Option<char>,
}

impl MnemonicWriter {
    fn new(sep: Option<char>, tie: Option<char>) -> Self {
        Self {
            out: String::new(),
            word_units: Vec::new(),
            pending_stress: String::new(),
            leading_pauses: true,
            sep,
            tie,
        }
    }

    fn push_unit(&mut self, unit: String) {
        if unit.is_empty() {
            return;
        }
        // `--tie` goes inside the phoneme's own name, so apply it here rather
        // than between units.
        let tied = match self.tie {
            Some(t) => tie_unit(&unit, t),
            None => unit,
        };
        let pending = std::mem::take(&mut self.pending_stress);
        self.word_units.push(format!("{pending}{tied}"));
    }

    fn flush_word(&mut self) {
        if self.word_units.is_empty() {
            return;
        }
        let piece = match self.sep {
            None => self.word_units.concat(),
            Some(s) => self.word_units.join(&s.to_string()),
        };
        self.out.push_str(&piece);
        self.word_units.clear();
    }

    fn word_gap(&mut self) {
        self.out.push(' ');
        // A *space* separator is emitted at a word start too, which is why
        // C's `--sep` output has two spaces between words — but only once,
        // even where two boundaries meet (a switched word brings its own).
        if self.sep == Some(' ') && !self.out.ends_with("  ") {
            self.out.push(' ');
        }
    }

    fn lang_switch(&mut self, phdata: &PhonemeData, target: &str, lang: &str) {
        self.flush_word();
        // A *closing* marker binds to the word it follows — upstream writes
        // `(en)h@l'oU(ru) p@-r…`, so the word-boundary space moves after it.
        // (A switched word emits its own word boundary and the separator
        // token emits another, so there can be more than one space here.)
        let trailing_space = target == lang && self.out.ends_with(' ');
        while target == lang && self.out.ends_with(' ') {
            self.out.pop();
        }
        self.out.push_str(&format!(
            "({})",
            crate::translate::switch_marker_name(phdata, target, lang)
        ));
        if trailing_space {
            self.out.push(' ');
        }
    }

    fn word_boundary(&mut self) {
        // A word boundary flushes whatever stress is pending with it.
        if !self.pending_stress.is_empty() {
            self.word_units
                .push(std::mem::take(&mut self.pending_stress));
        }
        self.flush_word();
        self.word_gap();
    }

    fn clause_boundary(&mut self, ends_clause: bool) {
        self.flush_word();
        if ends_clause {
            self.leading_pauses = true;
            self.out.push('\n');
        } else {
            self.out.push(' ');
        }
    }

    fn lengthen(&mut self) {
        if self.pending_stress.is_empty() {
            if let Some(last) = self.word_units.last_mut() {
                last.push(':');
                return;
            }
        }
        self.push_unit(":".to_string());
    }

    fn phoneme(&mut self, code: u8, phdata: &PhonemeData) {
        let Some(ph) = phdata.get(code) else {
            return;
        };
        if ph.typ == 1 && ph.program == 0 {
            match ph.std_length {
                4 => self.pending_stress.push('\''),
                2 | 3 => self.pending_stress.push(','),
                _ => {}
            }
            return;
        }
        // Type-1 phonemes that carry a program are *tone*
        // phonemes (Mandarin `55`/`214`/…), which C writes out
        // with `WritePhMnemonic` like any other phoneme.
        // C marks the first sound after a clause's opening
        // pauses as a word start, so no separator precedes it.
        let is_pause = code == crate::phoneme::PHON_PAUSE;
        if self.leading_pauses && !is_pause {
            self.flush_word();
        }
        self.leading_pauses = self.leading_pauses && is_pause;
        self.push_unit(ph.mnemonic_display());
    }

    fn code(&mut self, pc: &PhonemeCode, phdata: &PhonemeData) {
        if pc.is_boundary && pc.code == 15 {
            self.word_boundary();
            return;
        }
        if pc.is_boundary && pc.code == 0 {
            self.clause_boundary(pc.clause_char.is_some());
            return;
        }
        if pc.code == 15 && !pc.is_boundary {
            self.flush_word();
            self.word_gap();
            return;
        }
        match pc.code {
            PHON_STRESS_P | PHON_STRESS_P2 | PHON_STRESS_TONIC => self.pending_stress.push('\''),
            PHON_STRESS_2 | PHON_STRESS_3 => self.pending_stress.push(','),
            PHON_STRESS_U | PHON_STRESS_PREV => {}
            PHON_LENGTHEN => self.lengthen(),
            0 if !pc.is_boundary => {}
            c => self.phoneme(c, phdata),
        }
    }

    fn finish(mut self) -> String {
        self.flush_word();
        // A suppressed clause boundary (a period before a lowercase word, a comma
        // between digits) leaves the surrounding separators behind; upstream prints
        // a single space there.  With a space separator the doubling is intentional.
        if self.sep != Some(' ') {
            while self.out.contains("  ") {
                self.out = self.out.replace("  ", " ");
            }
        }
        self.out
    }
}

/// Render phoneme codes as eSpeak mnemonics (`-x`).
///
/// A `phonSWITCH` marker in the stream opens `(lang)` and swaps the phoneme
/// table used to resolve the mnemonics that follow, so a mid-clause language
/// switch prints `(en)h@l'oU(ru)` as upstream does instead of leaking the raw
/// marker phoneme.  Clauses are separated by `\n`.
pub fn format_mnemonics(
    codes: &[PhonemeCode],
    phdata: &PhonemeData,
    sep: Option<char>,
    tie: Option<char>,
    data_dir: &Path,
    lang: &str,
) -> String {
    let mut writer = MnemonicWriter::new(sep, tie);
    // The table the codes that follow belong to; `None` = the clause's own.
    let mut switched: Option<String> = None;
    let mut tables = crate::translate::SwitchTables::default();

    for pc in codes {
        if let Some(crate::translate::CodeMarker::LangSwitch(target)) = &pc.marker {
            writer.lang_switch(phdata, target, lang);
            switched = (target != lang).then(|| target.to_string());
            continue;
        }
        // A target with no table keeps resolving with the clause's own.
        let table: &PhonemeData = switched
            .as_deref()
            .and_then(|t| tables.get(data_dir, t))
            .unwrap_or(phdata);
        let table = crate::translate::table_for_code(table, phdata, pc);
        writer.code(pc, table);
    }

    let out = writer.finish();
    // Word boundaries either side of a clause break leave stray spaces at the
    // ends of lines (`'eI \n b'i:` where upstream writes `'eI\nb'i:`).
    let out: String = out
        .split('\n')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n");
    let empty_clauses = crate::translate::trailing_clause_ends(codes).saturating_sub(1);
    format!("{}{}", out.trim_end(), "\n".repeat(empty_clauses))
}
