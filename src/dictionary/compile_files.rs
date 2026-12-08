//! The file half of `espeak_ng_CompileDictionary`: which sources are read,
//! under which names, and where the dictionary is written.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use super::compile::{assemble, parse_list_dsl_mode, ListEntry};
use super::transpose::TransposeConfig;
use crate::phoneme::load::PhonemeData;
use crate::voices::{find_catalog_voice, voice_file_entry, VoiceEntry};

/// Why a dictionary was not compiled.
#[derive(Debug)]
pub enum CompileError {
    /// A file could not be opened, read or written.
    Io {
        /// The file.
        path: PathBuf,
        /// The system error.
        error: io::Error,
    },
    /// The phoneme data or the sources do not compile.
    Invalid(String),
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompileError::Io { path, error } => {
                let text = error.to_string();
                let reason = text
                    .split(" (os error")
                    .next()
                    .unwrap_or(&text)
                    .trim_end_matches('.');
                write!(f, "Error processing file '{}': {reason}.", path.display())
            }
            CompileError::Invalid(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for CompileError {}

fn with_suffix(prefix: &OsStr, suffix: &str) -> PathBuf {
    let mut name = OsString::from(prefix);
    name.push(suffix);
    PathBuf::from(name)
}

/// `<prefix><part>.txt`, else `<prefix><part>`; the error names the latter.
fn read_source(prefix: &OsStr, part: &str) -> Result<String, CompileError> {
    let plain = with_suffix(prefix, part);
    let bytes = match std::fs::read(with_suffix(prefix, &format!("{part}.txt"))) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => std::fs::read(&plain),
        found => found,
    };
    bytes
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .map_err(|error| CompileError::Io { path: plain, error })
}

/// The entries of the list files that exist, in the order C reads them.
fn list_entries(
    prefix: &OsStr,
    language: &str,
    phdata: &PhonemeData,
) -> Result<Vec<ListEntry>, CompileError> {
    // Only Chinese declares `langopts.textmode` / `langopts.listx`.
    let chinese = matches!(language, "cmn" | "yue" | "zh" | "zhy");
    // Each file prepends to its hash chains, so the file read last wins.
    let [second, third] = if chinese {
        ["list", "listx"]
    } else {
        ["listx", "list"]
    };
    let mut entries = Vec::new();
    for part in ["roots", second, third, "emoji", "extra"] {
        match read_source(prefix, part) {
            Ok(source) => entries.extend(parse_list_dsl_mode(&source, phdata, chinese)),
            Err(CompileError::Io { error, .. }) if error.kind() == io::ErrorKind::NotFound => {}
            Err(other) => return Err(other),
        }
    }
    Ok(entries)
}

/// Compile the sources named `<prefix>rules` (required) and `<prefix>list`
/// and its companions (optional), each with or without `.txt`, for the
/// translator of `language`.
///
/// # Errors
/// [`CompileError::Io`] when the rules cannot be read.
pub fn compile_dictionary_from(
    prefix: &OsStr,
    language: &str,
    phdata: &PhonemeData,
    transpose: &TransposeConfig,
) -> Result<Vec<u8>, CompileError> {
    let rules = read_source(prefix, "rules")?;
    let entries = list_entries(prefix, language, phdata)?;
    assemble(&rules, &entries, language, phdata, transpose).map_err(CompileError::Invalid)
}

/// What a compilation takes from the current voice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileVoice {
    /// The translator's language: the primary subtag.
    pub language: String,
    /// The dictionary the voice loads.
    pub dictionary: String,
    /// The voice's phoneme table.
    pub phonemes: String,
}

impl CompileVoice {
    fn new(tag: &str, dictionary: Option<String>, phonemes: Option<String>) -> CompileVoice {
        let language = crate::translate::primary_bcp47_subtag(tag).to_string();
        CompileVoice {
            dictionary: dictionary.unwrap_or_else(|| language.clone()),
            phonemes: phonemes.unwrap_or_else(|| language.clone()),
            language,
        }
    }

    /// The settings of a voice file.
    pub fn of(voice: &VoiceEntry) -> CompileVoice {
        CompileVoice::new(
            &voice.language,
            voice.dictionary.clone(),
            voice.phonemes.clone(),
        )
    }

    /// The settings of the voice `name` selects, or of `name` taken as a
    /// language tag when the data directory has no such voice.
    pub fn named(data_dir: &Path, name: &str) -> CompileVoice {
        let base = crate::translate::split_voice_variant(name).0;
        let entry = voice_file_entry(data_dir, base).or_else(|| find_catalog_voice(base, data_dir));
        entry.map_or_else(
            || CompileVoice::new(base, None, None),
            |v| CompileVoice::of(&v),
        )
    }

    fn phoneme_data(&self, data_dir: &Path) -> Result<PhonemeData, CompileError> {
        let invalid = |e: crate::error::Error| CompileError::Invalid(e.to_string());
        let mut phdata = PhonemeData::load(data_dir).map_err(invalid)?;
        if phdata.select_table_by_name(&self.phonemes).is_err()
            && phdata.select_table_by_name(&self.language).is_err()
        {
            phdata.select_table_by_name("en").map_err(invalid)?;
        }
        Ok(phdata)
    }
}

/// `espeak_ng_CompileDictionary`: compile `<source><dictionary>_*` into
/// `<data_dir>/<dictionary>_dict`, returning that path and its size.  `source`
/// is a plain prefix, so a directory needs its trailing separator and an empty
/// one means the working directory.  Nothing is written on failure.
///
/// # Errors
/// As [`compile_dictionary_from`], or when the phoneme data cannot be loaded or
/// the dictionary cannot be written.
pub fn compile_for_voice(
    data_dir: &Path,
    voice: &CompileVoice,
    source: &OsStr,
    dictionary: &str,
) -> Result<(PathBuf, usize), CompileError> {
    let phdata = voice.phoneme_data(data_dir)?;
    let mut prefix = OsString::from(source);
    prefix.push(format!("{dictionary}_"));
    let transpose = TransposeConfig::for_lang(&voice.language);
    let bytes = compile_dictionary_from(&prefix, &voice.language, &phdata, &transpose)?;
    write_dictionary(data_dir.join(format!("{dictionary}_dict")), &bytes)
}

fn write_dictionary(path: PathBuf, bytes: &[u8]) -> Result<(PathBuf, usize), CompileError> {
    match std::fs::write(&path, bytes) {
        Ok(()) => Ok((path, bytes.len())),
        Err(error) => Err(CompileError::Io { path, error }),
    }
}
