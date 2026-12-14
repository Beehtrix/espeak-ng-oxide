//! Safe operations behind the exported functions.

use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use espeak_ng::dictionary::compile_files::{compile_for_voice, CompileError, CompileVoice};
use espeak_ng::translate::start::StartAt;
use espeak_ng::translate::{
    data_dir_from_path, default_data_dir, resolve_dict_stem, split_voice_variant,
};
use espeak_ng::voices::select::{select_voice as select_voice_request, VoiceRequest};
use espeak_ng::voices::{
    find_catalog_voice, list_catalog, listed_voices, load_variant, load_voice_file, resolve_voice,
    variant_file_name, voice_file_entry, VoiceEntry,
};
use espeak_ng::{EspeakNg, MarkupSynthesis, VoiceSpec};

use crate::blocks::{buffer_samples, build, Block, Ev};
use crate::ptr::VoiceCriteria;
use crate::settings::Settings;
use crate::state::CANCEL;
use crate::types::{
    UriCallback, ENDPAUSE, PHONEMES, POS_CHARACTER_VALUE, POS_SENTENCE_VALUE, POS_WORD_VALUE, SSML,
};

pub const SAMPLE_RATE: i32 = 22050;
pub const VERSION: &str = "1.53.0";

pub fn resolve_data_dir(path: Option<PathBuf>) -> Option<PathBuf> {
    let dir = path
        .and_then(|p| data_dir_from_path(&p))
        .unwrap_or_else(default_data_dir);
    dir.join("phontab").exists().then_some(dir)
}

/// C's `espeak_SetVoiceByName` takes a voice name or file, not a language code.
fn known_voice(data: &std::path::Path, name: &str) -> bool {
    let catalog = list_catalog(data);
    espeak_ng::voices::select_voice_by_name(&catalog, name).is_some()
        || espeak_ng::voices::load_mbrola_voice(data, name).is_some()
}

/// `espeak_SetVoiceByName`: true when the voice exists and is now selected.
pub fn select_voice(settings: &mut Settings, name: &str) -> bool {
    let (base, variant) = split_voice_variant(name);
    let entry = voice_file_entry(&settings.data_dir, base);
    if entry.is_none() && !known_voice(&settings.data_dir, base) {
        return false;
    }
    let spelled = spelled_name(name, entry.is_some());
    let Some(voice) = resolve_voice(&spelled, &settings.data_dir) else {
        return false;
    };
    // C's new translator drops the intonation group set for the previous voice, and an
    // `intonation` keyword in the selected voice's files overwrites `option_tone_flags`.
    let before = (
        settings.voice.clone(),
        settings.current.clone(),
        settings.voice_file.clone(),
    );
    settings.voice = voice;
    adopt_entry(settings, entry, base, variant);
    if settings.voice_changed() {
        true
    } else {
        // The voice's files could not be read, so C's selection fails and the previous voice
        // stays selected.
        settings.voice = before.0;
        settings.current = before.1;
        settings.voice_file = before.2;
        false
    }
}

/// The name to resolve: as given for a voice file, else its language with any variant.
fn spelled_name(name: &str, is_voice_file: bool) -> String {
    let spec = VoiceSpec::by_name(name);
    match (is_voice_file, spec.language.as_deref()) {
        (false, Some(lang)) => match &spec.variant {
            Some(v) => format!("{lang}+{v}"),
            None => lang.to_string(),
        },
        _ => name.to_string(),
    }
}

/// Records the selected voice's file and what `espeak_GetCurrentVoice` reports.
fn adopt_entry(
    settings: &mut Settings,
    entry: Option<VoiceEntry>,
    base: &str,
    variant: Option<&str>,
) {
    settings.current = reported_voice(
        &settings.data_dir,
        entry.clone(),
        base,
        variant,
        settings.current.as_ref(),
    );
    settings.voice_file = entry;
}

/// The voice file's entry, else the catalog's, or `None` without either; C appends the
/// variant file to its identifier and takes the variant's gender.
fn reported_voice(
    data: &Path,
    entry: Option<VoiceEntry>,
    base: &str,
    variant: Option<&str>,
    previous: Option<&VoiceEntry>,
) -> Option<VoiceEntry> {
    let mut voice = keep_gender(entry.or_else(|| find_catalog_voice(base, data))?, previous);
    if let Some((name, params)) = variant.and_then(|v| Some((v, load_variant(data, v)?))) {
        voice.file = format!("{}+{}", voice.file, variant_file_name(name));
        if params.gender != '-' {
            voice.gender = params.gender;
            voice.age = params.age;
        }
    }
    Some(voice)
}

/// C changes the reported gender and age only on a `gender` line; before the first one
/// both are unset.
fn keep_gender(mut voice: VoiceEntry, previous: Option<&VoiceEntry>) -> VoiceEntry {
    if !voice.has_gender_line {
        voice.gender = previous.map_or('-', |p| p.gender);
        voice.age = previous.map_or(0, |p| p.age);
    }
    voice
}

/// `espeak_GetCurrentVoice`: the selected voice, or the default language's before any selection.
pub fn current_voice(settings: &Settings) -> Option<VoiceEntry> {
    let default =
        || find_catalog_voice(&settings.voice, &settings.data_dir).map(|v| keep_gender(v, None));
    settings.current.clone().or_else(default)
}

pub fn select_voice_file(settings: &mut Settings, path: &Path) -> bool {
    let Some(v) = load_voice_file(path) else {
        return false;
    };
    let want = v.dictionary.clone().unwrap_or_else(|| v.language.clone());
    let before = (
        settings.voice.clone(),
        settings.current.clone(),
        settings.voice_file.clone(),
    );
    settings.voice = resolve_dict_stem(&settings.data_dir, &want).unwrap_or(want);
    let selected = VoiceEntry {
        file: path.to_string_lossy().into_owned(),
        ..v.clone()
    };
    settings.current = Some(keep_gender(selected, settings.current.as_ref()));
    settings.voice_file = Some(v);
    if settings.voice_changed() {
        true
    } else {
        settings.voice = before.0;
        settings.current = before.1;
        settings.voice_file = before.2;
        false
    }
}

/// `espeak_ListVoices`: all voices, or those compatible with `language`.
pub fn list(settings: &Settings, language: Option<&str>) -> Vec<VoiceEntry> {
    let data = &settings.data_dir;
    listed_voices(data, list_catalog(data), language)
}

/// `espeak_SetVoiceByProperties`: C's `SelectVoice` ranking by name, language, gender, age and variant.
pub fn select_by_properties(settings: &mut Settings, c: &VoiceCriteria) -> bool {
    let request = VoiceRequest {
        name: c.name.as_deref().filter(|n| !n.is_empty()),
        identifier: c.identifier.as_deref().filter(|n| !n.is_empty()),
        language: c.language.as_deref().filter(|l| !l.is_empty()),
        age: i32::from(c.age),
        gender: i32::from(c.gender),
        variant: i32::from(c.variant),
    };
    let catalog = list_catalog(&settings.data_dir);
    select_catalog_voice(&catalog, &request).is_some_and(|id| select_voice(settings, &id))
}

fn select_catalog_voice(catalog: &[VoiceEntry], request: &VoiceRequest) -> Option<String> {
    select_voice_request(catalog, request)
        .filter(|s| s.found)
        .map(|s| s.id)
}

pub struct Job {
    pub settings: Settings,
    pub text: String,
    pub flags: u32,
    pub start: Option<StartAt>,
    pub buflength_ms: i32,
}

/// `espeak_Synth`'s `position` as a place to start; 0, or an unknown type, is the beginning.
pub fn start_position(position: u32, position_type: i32) -> Option<StartAt> {
    let at = match position_type {
        POS_CHARACTER_VALUE => StartAt::Character,
        POS_WORD_VALUE => StartAt::Word,
        POS_SENTENCE_VALUE => StartAt::Sentence,
        _ => return None,
    };
    (position > 0).then(|| at(position))
}

/// A `<audio src>` the reader handed to the URI callback.
#[derive(Clone, Debug)]
pub struct UriCall {
    /// The clause the reader was in.
    pub clause: usize,
    pub uri: String,
    pub base: Option<String>,
}

/// What only markup has: a phoneme line per clause and the reader's URI callbacks.
pub struct MarkupReport {
    pub lines: Vec<String>,
    pub replaced: Vec<Vec<String>>,
    pub uri_calls: Vec<UriCall>,
    /// `option_tone_flags` after the voices the markup selected, when one had an `intonation`.
    pub tone_flags: Option<i32>,
    /// `tone_flags` once the reader had read each clause.
    pub clause_tone_flags: Vec<Option<i32>>,
    /// The text selected a `<voice>`: C's new translator has no intonation group afterwards.
    pub voice_switched: bool,
    /// `voice_switched` once the reader had read each clause.
    pub clause_voice_switched: Vec<bool>,
}

pub struct Rendered {
    /// The buffers of each clause, in order.
    pub clauses: Vec<Vec<Block>>,
    /// Present for markup, and for plain text spoken from a start position.
    pub markup: Option<MarkupReport>,
}

/// The phoneme string of each clause of plain text, as C prints it to the trace
/// stream and hands it to the phoneme callback.
pub fn phoneme_lines(settings: &Settings, text: &str, mode: i32) -> Vec<String> {
    crate::phonemes::lines(settings, text, mode).unwrap_or_default()
}

/// The `Replace:` lines C prints before each clause's phoneme string when the trace mode has
/// bit 3 set.
pub fn replace_lines(settings: &Settings, text: &str, mode: i32) -> Vec<Vec<String>> {
    if mode & crate::phonemes::PHONEMES_TRACE == 0 {
        return Vec::new();
    }
    crate::phonemes::replace_lines(settings, text, mode).unwrap_or_default()
}

/// `espeak_SetPhonemeTrace`'s mode as the engine's trace format.
pub fn trace_format(mode: i32) -> espeak_ng::PhonemeTrace {
    let glyph = char::from_u32(((mode >> 8) & 0xffff) as u32).filter(|&c| c != '\0');
    let tie = mode & crate::phonemes::PHONEMES_TIE != 0;
    espeak_ng::PhonemeTrace {
        ipa: mode & crate::phonemes::PHONEMES_IPA != 0,
        separator: glyph.filter(|_| !tie),
        tie: glyph.filter(|_| tie),
    }
}

/// `uri_callback(1, uri, xmlbase)`; a URI with an interior NUL is refused.
pub fn call_uri(callback: UriCallback, uri: &str, base: Option<&str>) -> i32 {
    let Ok(uri) = CString::new(uri) else { return 1 };
    let base = base.and_then(|b| CString::new(b).ok());
    let base_ptr = base.as_ref().map_or(std::ptr::null(), |b| b.as_ptr());
    // SAFETY: both pointers are NUL-terminated strings that outlive the call (or null).
    unsafe { callback(1, uri.as_ptr(), base_ptr) }
}

type UriLog = std::sync::Arc<std::sync::Mutex<Vec<(String, Option<String>)>>>;

/// The reader's URI hook: it records each call and answers from `known` (the replies the C
/// callback gave already), accepting any later one until the callback is asked in its turn.
fn recording_hook(known: Vec<i32>, log: UriLog) -> espeak_ng::UriHook {
    Box::new(move |uri, base| {
        let mut calls = log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let reply = known.get(calls.len()).copied().unwrap_or(0);
        calls.push((uri.to_string(), base.map(str::to_string)));
        reply
    })
}

fn engine_for(job: &Job, known: &[i32], log: &UriLog) -> espeak_ng::Result<EspeakNg> {
    let mut engine = job.settings.build_engine()?;
    engine.set_markup(job.flags & SSML != 0);
    engine.set_phoneme_input(job.flags & PHONEMES != 0);
    let wants_uri = crate::state::callbacks().uri.is_some();
    engine.set_uri_callback(wants_uri.then(|| recording_hook(known.to_vec(), log.clone())));
    engine.set_no_final_pause(job.flags & ENDPAUSE == 0);
    Ok(engine)
}

/// C reads clause after clause and stops at the buffer the callback stopped on, so the carried
/// state is that of clause `clause` after `samples` of it (all of it when `None`), not of the
/// whole text; render that much again from the state before the call.
pub fn settle_after_stop(job: &Job, known: &[i32], clause: usize, samples: Option<usize>) {
    let log = UriLog::default();
    if let Ok(engine) = engine_for(job, known, &log) {
        let _ = match &job.start {
            Some(start) => engine.settle_clauses_after_stop(&job.text, start, clause, samples),
            None => engine.settle_after_stop(&job.text, clause, samples),
        };
    }
}

/// Render the job.  For markup, `trace` asks for the phoneme line of each clause and `known` are
/// the replies the URI callback gave so far.
pub fn render(job: &Job, known: &[i32], trace: Option<i32>) -> espeak_ng::Result<Rendered> {
    let log = UriLog::default();
    let engine = engine_for(job, known, &log)?;
    if job.flags & SSML != 0 || job.start.is_some() {
        render_clauses(job, &engine, trace, &log)
    } else {
        render_plain(job, &engine)
    }
}

fn render_plain(job: &Job, engine: &EspeakNg) -> espeak_ng::Result<Rendered> {
    let mut chunks: Vec<Vec<i16>> = Vec::new();
    let mut events = Vec::new();
    let rate = engine.synth_streaming_with_events(&job.text, |chunk, _final, ev| {
        chunks.push(chunk.to_vec());
        events.extend_from_slice(ev);
        CANCEL.load(Ordering::SeqCst)
    })?;
    let size = buffer_samples(job.buflength_ms, rate);
    let events: Vec<Ev> = events.iter().map(Ev::from).collect();
    Ok(Rendered {
        clauses: build(&chunks, &events, size),
        markup: None,
    })
}

/// The buffers of every clause; an unspoken one is a single empty buffer without events.
fn blocks_from(skipped: usize, chunks: &[Vec<i16>], events: &[Ev], size: usize) -> Vec<Vec<Block>> {
    let mut parts = vec![vec![Block::default()]; skipped.min(chunks.len())];
    parts.extend(build(
        chunks.get(skipped..).unwrap_or_default(),
        events,
        size,
    ));
    parts
}

fn speak_clauses(
    job: &Job,
    engine: &EspeakNg,
    trace: Option<i32>,
) -> espeak_ng::Result<MarkupSynthesis> {
    let format = trace.map(trace_format);
    match &job.start {
        Some(start) => engine.synth_clauses_from(&job.text, start, format),
        None => engine.synth_markup_clauses(&job.text, format),
    }
}

fn render_clauses(
    job: &Job,
    engine: &EspeakNg,
    trace: Option<i32>,
    log: &UriLog,
) -> espeak_ng::Result<Rendered> {
    let done = speak_clauses(job, engine, trace)?;
    let size = buffer_samples(job.buflength_ms, engine.sample_rate());
    let events: Vec<Ev> = done.events.iter().map(Ev::from).collect();
    let clauses = blocks_from(done.skipped_clauses, &done.chunks, &events, size);
    let markup = MarkupReport {
        uri_calls: uri_calls(log, &done.uri_clauses),
        lines: done.phoneme_lines,
        tone_flags: done.tone_flags,
        clause_tone_flags: done.clause_tone_flags,
        voice_switched: done.voice_switched,
        clause_voice_switched: done.clause_voice_switched,
        replaced: done.replace_lines,
    };
    Ok(Rendered {
        clauses,
        markup: Some(markup),
    })
}

/// C keeps the `option_tone_flags` a voice selected inside the text loaded, so the next call
/// starts from them.
pub fn keep_tone_flags(settings: &mut Settings, rendered: &Rendered) {
    let markup = rendered.markup.as_ref();
    // A `<voice>` in the text takes C's new translator, which keeps no intonation group.
    if markup.is_some_and(|m| m.voice_switched) {
        settings.clear_intonation_group();
    }
    if let Some(flags) = markup.and_then(|m| m.tone_flags) {
        settings.set_tone_flags(flags);
    }
}

/// A call the synth callback stopped in clause `clause` read the markup only that far, so only
/// the voices selected up to that clause leave their `option_tone_flags` for the next call.
pub fn keep_tone_flags_through(settings: &mut Settings, rendered: &Rendered, clause: usize) {
    let markup = rendered.markup.as_ref();
    if markup.is_some_and(|m| {
        m.clause_voice_switched
            .get(clause)
            .copied()
            .unwrap_or(false)
    }) {
        settings.clear_intonation_group();
    }
    if let Some(flags) = markup.and_then(|m| m.clause_tone_flags.get(clause).copied().flatten()) {
        settings.set_tone_flags(flags);
    }
}

fn uri_calls(log: &UriLog, clauses: &[usize]) -> Vec<UriCall> {
    let logged = log
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let call = |((uri, base), &clause): (&(String, Option<String>), &usize)| UriCall {
        clause,
        uri: uri.clone(),
        base: base.clone(),
    };
    logged.iter().zip(clauses).map(call).collect()
}

/// `espeak_ng_CompileDictionary`: `source` is a file name prefix (default: the
/// working directory) and `name` defaults to the current voice's dictionary.
pub fn compile_dict(
    settings: &Settings,
    source: Option<&Path>,
    name: Option<&str>,
) -> Result<(), CompileError> {
    let data = &settings.data_dir;
    let voice = settings.current.as_ref().map_or_else(
        || CompileVoice::named(data, &settings.voice),
        CompileVoice::of,
    );
    let dictionary = name.unwrap_or(&voice.dictionary);
    let source = source.unwrap_or(Path::new(""));
    compile_for_voice(data, &voice, source.as_os_str(), dictionary).map(drop)
}

/// C's `espeak_Key` for a multi-character name and `espeak_Char`.
pub fn character_markup(code: u32) -> String {
    format!("<say-as interpret-as=\"tts:char\">&#{code};</say-as>")
}
