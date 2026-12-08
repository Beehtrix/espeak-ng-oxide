//! The exported C symbols.  Each body runs inside `guard`, so a panic becomes
//! an error code instead of unwinding into C.

use std::ffi::{c_char, c_int, c_long, c_uint, c_void, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::Ordering;
use std::sync::OnceLock;

use espeak_ng::dictionary::compile_files::CompileError;
use espeak_ng::translate::start::StartAt;

use crate::delivery::{deliver, Flow, Target, Trace};
use crate::ops::{self, Job};
use crate::ptr::{
    c_string, read_ptr, text_arg, text_window, voice_criteria, wide_list, write_out, write_ptr,
};
use crate::settings::Settings;
use crate::state::{self, with_state, State, CANCEL};
use crate::types::{
    CFile, EspeakVoice, PhonemeCallback, SynthCallback, UriCallback, WChar, AUDIO_OUTPUT_RETRIEVAL,
    AUDIO_OUTPUT_SYNCHRONOUS, EE_INTERNAL_ERROR, EE_NOT_FOUND, EE_OK, ENOUTPUT_MODE_SPEAK_AUDIO,
    ENOUTPUT_MODE_SYNCHRONOUS, ENS_AUDIO_ERROR, ENS_COMPILE_ERROR, ENS_NOT_INITIALIZED,
    ENS_NOT_SUPPORTED, ENS_OK, ENS_UNKNOWN_TEXT_ENCODING, ENS_VOICE_NOT_FOUND, N_SPEECH_PARAM,
    PARAM_DEFAULTS, PHONEMES, SSML,
};
use crate::voicetab::VoiceTable;

fn guard<T>(default: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(default)
}

fn status_to_ee(status: c_int) -> c_int {
    match status {
        ENS_OK => EE_OK,
        ENS_VOICE_NOT_FOUND => EE_NOT_FOUND,
        _ => EE_INTERNAL_ERROR,
    }
}

fn bool_status(ok: bool, failure: c_int) -> c_int {
    if ok {
        ENS_OK
    } else {
        failure
    }
}

fn error_status(e: &espeak_ng::Error) -> c_int {
    match e {
        espeak_ng::Error::VoiceNotFound(_) => ENS_VOICE_NOT_FOUND,
        _ => ENS_NOT_SUPPORTED,
    }
}

fn start(path: Option<PathBuf>, mode: c_int, buflength: c_int) -> c_int {
    let Some(dir) = ops::resolve_data_dir(path) else {
        return ENS_NOT_INITIALIZED;
    };
    crate::settings::process_globals().reinitialize();
    let mut state = State::new(Settings::new(dir));
    state.output_mode = mode;
    state.buflength_ms = buflength;
    state::install(state);
    ENS_OK
}

// ---------------------------------------------------------------- init

/// # Safety
/// `path` is null or a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn espeak_Initialize(
    output: c_int,
    buflength: c_int,
    path: *const c_char,
    options: c_int,
) -> c_int {
    guard(EE_INTERNAL_ERROR, || {
        let mode = match output {
            AUDIO_OUTPUT_RETRIEVAL => 0,
            AUDIO_OUTPUT_SYNCHRONOUS => ENOUTPUT_MODE_SYNCHRONOUS,
            _ => return EE_INTERNAL_ERROR,
        };
        let path = c_string(path).map(PathBuf::from);
        match start(path, mode, buflength) {
            ENS_OK => {
                with_state(|s| s.settings.set_initialize_options(options));
                ops::SAMPLE_RATE
            }
            _ => EE_INTERNAL_ERROR,
        }
    })
}

/// # Safety
/// `path` is null or a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn espeak_ng_InitializePath(path: *const c_char) {
    guard((), || {
        state::set_pending_path(c_string(path).map(PathBuf::from))
    });
}

/// # Safety
/// `context` is null or writable.
#[no_mangle]
pub unsafe extern "C" fn espeak_ng_Initialize(context: *mut *mut c_void) -> c_int {
    guard(ENS_NOT_INITIALIZED, || {
        write_out(context, ptr::null_mut());
        start(state::pending_path(), ENOUTPUT_MODE_SYNCHRONOUS, 0)
    })
}

/// # Safety
/// `_device` is unused.
#[no_mangle]
pub unsafe extern "C" fn espeak_ng_InitializeOutput(
    mode: c_int,
    buflength: c_int,
    _device: *const c_char,
) -> c_int {
    guard(ENS_NOT_INITIALIZED, || {
        if mode & ENOUTPUT_MODE_SPEAK_AUDIO != 0 {
            return ENS_AUDIO_ERROR;
        }
        let set = with_state(|s| {
            s.output_mode = mode;
            s.buflength_ms = buflength;
        });
        bool_status(set.is_some(), ENS_NOT_INITIALIZED)
    })
}

#[no_mangle]
pub extern "C" fn espeak_ng_GetSampleRate() -> c_int {
    ops::SAMPLE_RATE
}

#[no_mangle]
pub extern "C" fn espeak_Terminate() -> c_int {
    guard(EE_INTERNAL_ERROR, || {
        state::clear();
        EE_OK
    })
}

#[no_mangle]
pub extern "C" fn espeak_ng_Terminate() -> c_int {
    guard(ENS_NOT_INITIALIZED, || {
        state::clear();
        ENS_OK
    })
}

// ----------------------------------------------------------- callbacks

#[no_mangle]
pub extern "C" fn espeak_SetSynthCallback(cb: Option<SynthCallback>) {
    guard((), || state::update_callbacks(|c| c.synth = cb));
}

#[no_mangle]
pub extern "C" fn espeak_SetUriCallback(cb: Option<UriCallback>) {
    guard((), || state::update_callbacks(|c| c.uri = cb));
}

#[no_mangle]
pub extern "C" fn espeak_SetPhonemeCallback(cb: Option<PhonemeCallback>) {
    guard((), || state::update_callbacks(|c| c.phoneme = cb));
}

// ----------------------------------------------------------- synthesis

struct Request {
    text: String,
    flags: c_uint,
    start: Option<StartAt>,
}

fn synthesize(req: Request, uid_out: *mut c_uint, user_data: *mut c_void) -> c_int {
    let snapshot = with_state(|s| {
        let retrieval = !s.synchronous();
        let uid = if retrieval { s.next_uid } else { 0 };
        s.next_uid += u32::from(retrieval);
        s.settings.phoneme_input = req.flags & PHONEMES != 0;
        (
            s.settings.clone(),
            s.buflength_ms,
            uid,
            retrieval,
            (s.phoneme_trace, s.trace_stream),
        )
    });
    let Some((settings, buflength_ms, uid, retrieval, (trace_mode, trace_stream))) = snapshot
    else {
        return ENS_NOT_INITIALIZED;
    };
    let lookup = settings.clone();
    // SAFETY: `uid_out` is null or the caller's writable unsigned int.
    unsafe { write_out(uid_out, uid) };
    CANCEL.store(false, Ordering::SeqCst);
    let req_flags = req.flags;
    let job = Job {
        settings,
        text: req.text,
        flags: req.flags,
        start: req.start,
        buflength_ms,
    };
    let callbacks = state::callbacks();
    let plain_text = req_flags & SSML == 0;
    let target = callbacks.synth.map(|callback| Target {
        callback,
        uid,
        user_data,
        retrieval,
        plain_text,
    });
    let print = trace_mode & 0xf != 0;
    let wants_lines = print || callbacks.phoneme.is_some();
    let mut known: Vec<i32> = Vec::new();
    let mut from = 0;
    let globals = crate::settings::process_globals();
    let pre_call = globals.snapshot();
    loop {
        globals.restore(&pre_call);
        #[cfg(test)]
        state::fault::visit();
        let rendered = match ops::render(&job, &known, wants_lines.then_some(trace_mode)) {
            Ok(r) => r,
            Err(e) => return error_status(&e),
        };
        #[cfg(test)]
        state::fault::visit();
        let lines = match &rendered.markup {
            Some(markup) => markup.lines.clone(),
            None if wants_lines => ops::phoneme_lines(&lookup, &job.text, trace_mode),
            None => Vec::new(),
        };
        let replaced = match plain_text && print {
            true => ops::replace_lines(&lookup, &job.text, trace_mode),
            false => Vec::new(),
        };
        let trace = Trace {
            lines,
            replaced,
            print,
            stream: trace_stream,
            callback: callbacks.phoneme,
        };
        let mut before = |k: usize| answer_uri_calls(&rendered, &mut known, k, callbacks.uri);
        match deliver(
            target.as_ref(),
            &rendered.clauses,
            &trace,
            from,
            &mut before,
        ) {
            Flow::Done => {
                with_state(|s| ops::keep_tone_flags(&mut s.settings, &rendered));
                return ENS_OK;
            }
            Flow::Stopped { clause, samples } => {
                let total: usize = rendered
                    .clauses
                    .get(clause)
                    .map_or(0, |b| b.iter().map(|x| x.samples.len()).sum());
                globals.restore(&pre_call);
                ops::settle_after_stop(&job, &known, clause, (samples < total).then_some(samples));
                with_state(|s| ops::keep_tone_flags_through(&mut s.settings, &rendered, clause));
                return ENS_OK;
            }
            Flow::Restart(k) => from = k,
        }
    }
}

/// Call the URI callback for the `<audio>` tags the reader met in clauses up to `k`, as C does
/// while it reads a clause.  The rendering assumed the callback accepts each one; true when one
/// refused, which means the clauses from `k` on must be rendered again.
fn answer_uri_calls(
    rendered: &ops::Rendered,
    known: &mut Vec<i32>,
    k: usize,
    uri: Option<UriCallback>,
) -> bool {
    let (Some(markup), Some(callback)) = (&rendered.markup, uri) else {
        return false;
    };
    while let Some(call) = markup.uri_calls.get(known.len()).filter(|c| c.clause <= k) {
        let reply = ops::call_uri(callback, &call.uri, call.base.as_deref());
        known.push(reply);
        if reply != 0 {
            return true;
        }
    }
    false
}

/// # Safety
/// As `espeak_Synth`, with `uid_out` as its `unique_identifier`.
unsafe fn synth_text(
    text: *const c_void,
    position: c_uint,
    position_type: c_int,
    flags: c_uint,
    uid_out: *mut c_uint,
    user_data: *mut c_void,
) -> c_int {
    guard(ENS_NOT_SUPPORTED, || match text_arg(text, flags) {
        Some(text) => {
            let start = ops::start_position(position, position_type);
            synthesize(Request { text, flags, start }, uid_out, user_data)
        }
        None => ENS_UNKNOWN_TEXT_ENCODING,
    })
}

/// # Safety
/// `text` is NUL-terminated in the width `flags` names; `unique_identifier`
/// is null or writable.
#[no_mangle]
pub unsafe extern "C" fn espeak_Synth(
    text: *const c_void,
    _size: usize,
    position: c_uint,
    position_type: c_int,
    _end_position: c_uint,
    flags: c_uint,
    unique_identifier: *mut c_uint,
    user_data: *mut c_void,
) -> c_int {
    status_to_ee(synth_text(
        text,
        position,
        position_type,
        flags,
        unique_identifier,
        user_data,
    ))
}

/// # Safety
/// As `espeak_Synth`.
#[no_mangle]
pub unsafe extern "C" fn espeak_ng_Synthesize(
    text: *const c_void,
    _size: usize,
    position: c_uint,
    position_type: c_int,
    _end_position: c_uint,
    flags: c_uint,
    unique_identifier: *mut c_uint,
    user_data: *mut c_void,
) -> c_int {
    synth_text(
        text,
        position,
        position_type,
        flags,
        unique_identifier,
        user_data,
    )
}

/// # Safety
/// As `espeak_Synth_Mark`, with `uid_out` as its `unique_identifier`.
unsafe fn synth_mark(
    text: *const c_void,
    index_mark: *const c_char,
    flags: c_uint,
    uid_out: *mut c_uint,
    user_data: *mut c_void,
) -> c_int {
    guard(ENS_NOT_SUPPORTED, || {
        let Some(text) = text_arg(text, flags) else {
            return ENS_UNKNOWN_TEXT_ENCODING;
        };
        let start = c_string(index_mark).map(StartAt::Mark);
        synthesize(
            Request {
                text,
                flags: flags | SSML,
                start,
            },
            uid_out,
            user_data,
        )
    })
}

/// # Safety
/// As `espeak_Synth`; `index_mark` is null or NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn espeak_Synth_Mark(
    text: *const c_void,
    _size: usize,
    index_mark: *const c_char,
    _end_position: c_uint,
    flags: c_uint,
    unique_identifier: *mut c_uint,
    user_data: *mut c_void,
) -> c_int {
    status_to_ee(synth_mark(
        text,
        index_mark,
        flags,
        unique_identifier,
        user_data,
    ))
}

/// # Safety
/// As `espeak_Synth_Mark`.
#[no_mangle]
pub unsafe extern "C" fn espeak_ng_SynthesizeMark(
    text: *const c_void,
    _size: usize,
    index_mark: *const c_char,
    _end_position: c_uint,
    flags: c_uint,
    unique_identifier: *mut c_uint,
    user_data: *mut c_void,
) -> c_int {
    synth_mark(text, index_mark, flags, unique_identifier, user_data)
}

fn speak_character(code: u32) -> c_int {
    let req = Request {
        text: ops::character_markup(code),
        flags: SSML,
        start: None,
    };
    synthesize(req, ptr::null_mut(), ptr::null_mut())
}

/// # Safety
/// `key` is null or NUL-terminated.
unsafe fn speak_key(key: *const c_char) -> c_int {
    guard(ENS_NOT_SUPPORTED, || match c_string(key) {
        None => ENS_UNKNOWN_TEXT_ENCODING,
        Some(k) => {
            let mut chars = k.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => speak_character(c as u32),
                _ => synthesize(
                    Request {
                        text: k,
                        flags: 0,
                        start: None,
                    },
                    ptr::null_mut(),
                    ptr::null_mut(),
                ),
            }
        }
    })
}

/// # Safety
/// `key_name` is null or NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn espeak_Key(key_name: *const c_char) -> c_int {
    status_to_ee(speak_key(key_name))
}

/// # Safety
/// `key_name` is null or NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn espeak_ng_SpeakKeyName(key_name: *const c_char) -> c_int {
    speak_key(key_name)
}

#[no_mangle]
pub extern "C" fn espeak_Char(character: WChar) -> c_int {
    status_to_ee(guard(ENS_NOT_SUPPORTED, || {
        speak_character(character as u32)
    }))
}

#[no_mangle]
pub extern "C" fn espeak_ng_SpeakCharacter(character: WChar) -> c_int {
    guard(ENS_NOT_SUPPORTED, || speak_character(character as u32))
}

#[no_mangle]
pub extern "C" fn espeak_Cancel() -> c_int {
    guard(EE_INTERNAL_ERROR, || {
        CANCEL.store(true, Ordering::SeqCst);
        crate::settings::process_globals().mark_volume_set();
        EE_OK
    })
}

#[no_mangle]
pub extern "C" fn espeak_ng_Cancel() -> c_int {
    guard(ENS_NOT_INITIALIZED, || {
        CANCEL.store(true, Ordering::SeqCst);
        crate::settings::process_globals().mark_volume_set();
        ENS_OK
    })
}

#[no_mangle]
pub extern "C" fn espeak_IsPlaying() -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn espeak_Synchronize() -> c_int {
    EE_OK
}

#[no_mangle]
pub extern "C" fn espeak_ng_Synchronize() -> c_int {
    ENS_OK
}

// ---------------------------------------------------------- parameters

fn param_index(parameter: c_int) -> Option<usize> {
    usize::try_from(parameter)
        .ok()
        .filter(|&i| i < N_SPEECH_PARAM)
}

fn set_parameter(parameter: c_int, value: c_int, relative: c_int) -> c_int {
    let Some(ix) = param_index(parameter) else {
        return 22;
    };
    match with_state(|s| s.settings.set_param(ix, value, relative != 0)) {
        Some(true) => {
            if ix == crate::settings::PARAM_VOLUME {
                crate::settings::process_globals().mark_volume_set();
            }
            ENS_OK
        }
        Some(false) => 22,
        None => ENS_NOT_INITIALIZED,
    }
}

#[no_mangle]
pub extern "C" fn espeak_SetParameter(parameter: c_int, value: c_int, relative: c_int) -> c_int {
    status_to_ee(guard(22, || set_parameter(parameter, value, relative)))
}

#[no_mangle]
pub extern "C" fn espeak_ng_SetParameter(parameter: c_int, value: c_int, relative: c_int) -> c_int {
    guard(22, || set_parameter(parameter, value, relative))
}

#[no_mangle]
pub extern "C" fn espeak_GetParameter(parameter: c_int, current: c_int) -> c_int {
    guard(0, || {
        let Some(ix) = param_index(parameter) else {
            return 0;
        };
        let live = (current != 0)
            .then(|| with_state(|s| s.settings.params[ix]))
            .flatten();
        live.unwrap_or(PARAM_DEFAULTS[ix])
    })
}

/// # Safety
/// `list` is null or a NUL-terminated `wchar_t` array.
unsafe fn set_punctuation(list: *const WChar) -> c_int {
    guard(ENS_NOT_INITIALIZED, || {
        let chars = wide_list(list).unwrap_or_default();
        bool_status(
            with_state(|s| s.settings.punct_list = chars).is_some(),
            ENS_NOT_INITIALIZED,
        )
    })
}

/// # Safety
/// `punctlist` is null or a NUL-terminated `wchar_t` array.
#[no_mangle]
pub unsafe extern "C" fn espeak_SetPunctuationList(punctlist: *const WChar) -> c_int {
    status_to_ee(set_punctuation(punctlist))
}

/// # Safety
/// As `espeak_SetPunctuationList`.
#[no_mangle]
pub unsafe extern "C" fn espeak_ng_SetPunctuationList(punctlist: *const WChar) -> c_int {
    set_punctuation(punctlist)
}

/// # Safety
/// `stream` is null or a `FILE *` open for writing that stays open while it is set as the trace
/// stream; trace lines go to stderr when it is null.
#[no_mangle]
pub unsafe extern "C" fn espeak_SetPhonemeTrace(phonememode: c_int, stream: *mut CFile) {
    guard((), || {
        with_state(|s| {
            s.phoneme_trace = phonememode;
            s.trace_stream = stream as usize;
        });
    });
}

#[no_mangle]
pub extern "C" fn espeak_ng_SetPhonemeEvents(enable: c_int, ipa: c_int) -> c_int {
    guard(ENS_OK, || {
        with_state(|s| s.settings.set_phoneme_events(enable != 0, ipa != 0));
        ENS_OK
    })
}

// -------------------------------------------------------------- voices

fn voice_status(ok: Option<bool>) -> c_int {
    match ok {
        Some(true) => {
            crate::settings::process_globals().mark_voice_changed();
            ENS_OK
        }
        Some(false) => ENS_VOICE_NOT_FOUND,
        None => ENS_NOT_INITIALIZED,
    }
}

/// # Safety
/// `name` is null or NUL-terminated.
unsafe fn set_voice_name(name: *const c_char) -> c_int {
    guard(ENS_NOT_INITIALIZED, || match c_string(name) {
        Some(n) => voice_status(with_state(|s| ops::select_voice(&mut s.settings, &n))),
        None => ENS_VOICE_NOT_FOUND,
    })
}

/// # Safety
/// `name` is null or NUL-terminated.
unsafe fn set_voice_file(name: *const c_char) -> c_int {
    guard(ENS_NOT_INITIALIZED, || match c_string(name) {
        Some(n) => voice_status(with_state(|s| ops::select_voice_file(&mut s.settings, &n))),
        None => ENS_VOICE_NOT_FOUND,
    })
}

/// # Safety
/// As `espeak_SetVoiceByProperties`, with `spec` as its `voice_spec`.
unsafe fn set_voice_props(spec: *mut EspeakVoice) -> c_int {
    guard(ENS_NOT_INITIALIZED, || match voice_criteria(spec) {
        Some(c) => voice_status(with_state(|s| {
            ops::select_by_properties(&mut s.settings, &c)
        })),
        None => ENS_VOICE_NOT_FOUND,
    })
}

/// # Safety
/// `name` is null or NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn espeak_SetVoiceByName(name: *const c_char) -> c_int {
    status_to_ee(set_voice_name(name))
}

/// # Safety
/// As `espeak_SetVoiceByName`.
#[no_mangle]
pub unsafe extern "C" fn espeak_ng_SetVoiceByName(name: *const c_char) -> c_int {
    set_voice_name(name)
}

/// # Safety
/// `filename` is null or NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn espeak_SetVoiceByFile(filename: *const c_char) -> c_int {
    status_to_ee(set_voice_file(filename))
}

/// # Safety
/// As `espeak_SetVoiceByFile`.
#[no_mangle]
pub unsafe extern "C" fn espeak_ng_SetVoiceByFile(filename: *const c_char) -> c_int {
    set_voice_file(filename)
}

/// # Safety
/// `voice_spec` is null or a readable `espeak_VOICE`.
#[no_mangle]
pub unsafe extern "C" fn espeak_SetVoiceByProperties(voice_spec: *mut EspeakVoice) -> c_int {
    status_to_ee(set_voice_props(voice_spec))
}

/// # Safety
/// As `espeak_SetVoiceByProperties`.
#[no_mangle]
pub unsafe extern "C" fn espeak_ng_SetVoiceByProperties(voice_spec: *mut EspeakVoice) -> c_int {
    set_voice_props(voice_spec)
}

/// # Safety
/// `voice_spec` is null or a readable `espeak_VOICE`.  The returned table is
/// valid until the next call to this function or `espeak_Terminate`.
#[no_mangle]
pub unsafe extern "C" fn espeak_ListVoices(
    voice_spec: *mut EspeakVoice,
) -> *const *const EspeakVoice {
    guard(ptr::null(), || {
        let language = voice_criteria(voice_spec).and_then(|c| c.language);
        with_state(|s| {
            let entries = ops::list(&s.settings, language.as_deref());
            let table = VoiceTable::from_entries(&entries);
            let p = table.list_ptr();
            s.listing = Some(table);
            p
        })
        .unwrap_or(ptr::null())
    })
}

/// The returned voice is valid until the next call or `espeak_Terminate`.
#[no_mangle]
pub extern "C" fn espeak_GetCurrentVoice() -> *mut EspeakVoice {
    guard(ptr::null_mut(), || {
        with_state(|s| {
            let entry = ops::current_voice(&s.settings);
            let table = VoiceTable::from_entries(&entry.into_iter().collect::<Vec<_>>());
            let p = table.first();
            s.current = Some(table);
            p
        })
        .unwrap_or(ptr::null_mut())
    })
}

// ------------------------------------------------------------ phonemes

/// # Safety
/// As `espeak_TextToPhonemesWithTerminator`.
unsafe fn text_to_phonemes(
    textptr: *const *const c_void,
    textmode: c_int,
    phonememode: c_int,
    terminator: *mut c_int,
) -> *const c_char {
    guard(ptr::null(), || {
        let Some(p) = read_ptr(textptr).filter(|p| !p.is_null()) else {
            return ptr::null();
        };
        // SAFETY: the caller's text is NUL-terminated and of the width `textmode` names.
        let read = |units: usize| unsafe { text_window(p, textmode as c_uint, units) };
        let found = with_state(|s| {
            let heard = s
                .walk
                .next_clause(&s.settings, p as usize, phonememode, &read)
                .ok()?;
            s.text_out = CString::new(heard.phonemes.replace('\0', "")).unwrap_or_default();
            Some((s.text_out.as_ptr(), heard.advance, heard.terminator))
        })
        .flatten();
        let advance = found.and_then(|(_, advance, _)| advance);
        write_ptr(
            textptr.cast_mut(),
            advance.map_or(ptr::null(), |bytes| {
                p.cast::<u8>().wrapping_add(bytes).cast()
            }),
        );
        let Some((out, _, term)) = found else {
            return ptr::null();
        };
        write_out(terminator, term);
        out
    })
}

/// # Safety
/// `textptr` points to a pointer to a NUL-terminated text; the result is valid
/// until the next call.
#[no_mangle]
pub unsafe extern "C" fn espeak_TextToPhonemes(
    textptr: *const *const c_void,
    textmode: c_int,
    phonememode: c_int,
) -> *const c_char {
    text_to_phonemes(textptr, textmode, phonememode, ptr::null_mut())
}

/// # Safety
/// As `espeak_TextToPhonemes`; `terminator` is null or writable.
#[no_mangle]
pub unsafe extern "C" fn espeak_TextToPhonemesWithTerminator(
    textptr: *const *const c_void,
    textmode: c_int,
    phonememode: c_int,
    terminator: *mut c_int,
) -> *const c_char {
    text_to_phonemes(textptr, textmode, phonememode, terminator)
}

// --------------------------------------------------------- dictionaries

/// # Safety
/// `dsource` and `dict_name` are each null or NUL-terminated.
unsafe fn compile(dsource: *const c_char, dict_name: *const c_char) -> c_int {
    guard(ENS_NOT_INITIALIZED, || {
        let (source, name) = (c_string(dsource), c_string(dict_name));
        let done = with_state(|s| {
            s.walk.reload();
            ops::compile_dict(&s.settings, source.as_deref(), name.as_deref())
        });
        match done {
            Some(Ok(())) => ENS_OK,
            Some(Err(error)) => compile_status(&error),
            None => ENS_NOT_INITIALIZED,
        }
    })
}

/// A file error is reported as its `errno`, as C's `create_file_error_context` does; the
/// message goes to stderr.
fn compile_status(error: &CompileError) -> c_int {
    eprintln!("{error}");
    match error {
        CompileError::Io { error, .. } => error.raw_os_error().unwrap_or(ENS_COMPILE_ERROR),
        CompileError::Invalid(_) => ENS_COMPILE_ERROR,
    }
}

/// # Safety
/// `path` is null or NUL-terminated; `_log` is not used.
#[no_mangle]
pub unsafe extern "C" fn espeak_CompileDictionary(
    path: *const c_char,
    _log: *mut CFile,
    _flags: c_int,
) {
    guard((), || {
        compile(path, ptr::null());
    });
}

/// # Safety
/// Strings are null or NUL-terminated; `_log` and `context` are not used.
#[no_mangle]
pub unsafe extern "C" fn espeak_ng_CompileDictionary(
    dsource: *const c_char,
    dict_name: *const c_char,
    _log: *mut CFile,
    _flags: c_int,
    _context: *mut *mut c_void,
) -> c_int {
    compile(dsource, dict_name)
}

macro_rules! unsupported {
    ($($name:ident($($arg:ident: $ty:ty),*);)*) => {$(
        /// # Safety
        /// Arguments are not read.
        #[no_mangle]
        pub unsafe extern "C" fn $name($($arg: $ty),*) -> c_int {
            $(let _ = $arg;)*
            ENS_NOT_SUPPORTED
        }
    )*};
}

unsupported! {
    espeak_ng_CompileMbrolaVoice(path: *const c_char, log: *mut CFile, context: *mut *mut c_void);
    espeak_ng_CompilePhonemeData(rate: c_long, log: *mut CFile, context: *mut *mut c_void);
    espeak_ng_CompileIntonation(log: *mut CFile, context: *mut *mut c_void);
    espeak_ng_CompileIntonationPath(src: *const c_char, dst: *const c_char, log: *mut CFile, context: *mut *mut c_void);
    espeak_ng_CompilePhonemeDataPath(rate: c_long, src: *const c_char, dst: *const c_char, log: *mut CFile, context: *mut *mut c_void);
    espeak_ng_SetOutputHooks(hooks: *mut c_void);
    espeak_ng_SetConstF0(f0: c_int);
    espeak_ng_SetRandSeed(seed: c_long);
}

// ---------------------------------------------------------------- info

fn version_cstring() -> &'static CString {
    static V: OnceLock<CString> = OnceLock::new();
    V.get_or_init(|| CString::new(ops::VERSION).unwrap_or_default())
}

/// # Safety
/// `path_data` is null or writable.  The returned strings are valid until
/// `espeak_Terminate`.
#[no_mangle]
pub unsafe extern "C" fn espeak_Info(path_data: *mut *const c_char) -> *const c_char {
    guard(ptr::null(), || {
        let path = with_state(|s| s.info_path.as_ptr()).unwrap_or(ptr::null());
        write_out(path_data, path);
        version_cstring().as_ptr()
    })
}

/// # Safety
/// `context` is null or writable.
#[no_mangle]
pub unsafe extern "C" fn espeak_ng_ClearErrorContext(context: *mut *mut c_void) {
    write_out(context, ptr::null_mut());
}

fn status_message(status: c_int) -> String {
    let fixed = match status {
        0x100001FF => "Compile error",
        0x100002FF => "Wrong version of espeak-ng-data",
        0x100003FF => "The FIFO buffer is full",
        ENS_NOT_INITIALIZED => "The espeak-ng library has not been initialized",
        ENS_AUDIO_ERROR => "Cannot initialize the audio device",
        ENS_VOICE_NOT_FOUND => "The specified espeak-ng voice does not exist",
        0x100007FF => "Could not load the mbrola.dll file",
        0x100008FF => "Could not load the specified mbrola voice file",
        0x100009FF => "The event buffer is full",
        ENS_NOT_SUPPORTED => "The requested functionality has not been built into espeak-ng",
        0x10000BFF => "The phoneme file is not in a supported format",
        0x10000CFF => "The spectral file does not contain any frame data",
        0x10000DFF => "The phoneme manifest file does not contain any phonemes",
        0x10000FFF => "The phoneme feature is not recognised",
        ENS_UNKNOWN_TEXT_ENCODING => "The text encoding is not supported",
        _ => "",
    };
    match (fixed, status) {
        ("", 0..=255) => {
            let text = std::io::Error::from_raw_os_error(status).to_string();
            text.split(" (os error")
                .next()
                .unwrap_or_default()
                .to_string()
        }
        ("", _) => format!("Unspecified error 0x{status:x}"),
        _ => fixed.to_string(),
    }
}

extern "C" {
    fn fputs(s: *const c_char, stream: *mut CFile) -> c_int;
}

/// # Safety
/// `out` is null or an open C `FILE`; `_context` is not read.
#[no_mangle]
pub unsafe extern "C" fn espeak_ng_PrintStatusCodeMessage(
    status: c_int,
    out: *mut CFile,
    _context: *mut c_void,
) {
    guard((), || {
        if out.is_null() {
            return;
        }
        let line =
            CString::new(format!("Error: {}.\n", status_message(status))).unwrap_or_default();
        // SAFETY: `out` is a live `FILE*` supplied by the caller and `line`
        // is NUL-terminated.
        unsafe { fputs(line.as_ptr(), out) };
    });
}

/// # Safety
/// `buffer` is null or writable for `length` bytes.
#[no_mangle]
pub unsafe extern "C" fn espeak_ng_GetStatusCodeMessage(
    status: c_int,
    buffer: *mut c_char,
    length: usize,
) {
    guard((), || {
        if buffer.is_null() || length == 0 {
            return;
        }
        let text = status_message(status);
        let msg = text.as_bytes();
        let n = msg.len().min(length - 1);
        // SAFETY: `buffer` holds `length` bytes and `n + 1 <= length`.
        unsafe {
            ptr::copy_nonoverlapping(msg.as_ptr().cast::<c_char>(), buffer, n);
            buffer.add(n).write(0);
        }
    });
}
