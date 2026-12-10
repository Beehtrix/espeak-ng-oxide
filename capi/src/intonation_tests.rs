//! What an `espeak_Synth` call leaves of `espeakINTONATION` for the next call, through the C ABI.
//!
//! Expected sample counts are from espeak-ng `f0fb11a8` through its C API with
//! `espeak_ng_SetRandSeed(1)`, no `espeakENDPAUSE` and a fresh process per row.

use std::ffi::{c_char, c_uint, c_void, CString};

use espeak_ng::synthesize::cgen::SynthGlobals;

use std::ffi::c_int;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::api::{
    espeak_GetParameter, espeak_SetParameter, espeak_SetSynthCallback, espeak_SetUriCallback,
    espeak_SetVoiceByName, espeak_Synth, espeak_Terminate,
};
use crate::panic_tests::{collect, data_parent, initialize, SAMPLES, TURN};
use crate::types::{EspeakEvent, CHARS_UTF8, EE_OK, SSML};

const PARAM_INTONATION: i32 = 9;
const CAPS: &str = "This is VERY IMPORTANT news for everyone here.";

/// The samples one `espeak_Synth` of `text` delivered.
fn synth(text: &str, flags: c_uint) -> usize {
    SAMPLES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
    let text = CString::new(text).expect("text without NUL");
    let bytes = text.as_bytes_with_nul();
    let mut uid: c_uint = 0;
    // SAFETY: `bytes` is NUL-terminated and outlives the call, `uid` is a valid out pointer, and
    // a null user data pointer is allowed.
    let status = unsafe {
        espeak_Synth(
            bytes.as_ptr().cast::<c_void>(),
            bytes.len(),
            0,
            1,
            0,
            CHARS_UTF8 | flags,
            &mut uid,
            std::ptr::null_mut(),
        )
    };
    assert_eq!(status, EE_OK);
    SAMPLES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .len()
}

/// The sample counts of each text spoken in turn after `espeakINTONATION` was set to `value`
/// (when given), and what `espeak_GetParameter` reports at the end.
fn calls(value: Option<i32>, texts: &[(&str, c_uint)]) -> (Vec<usize>, i32) {
    let parent = data_parent().expect("espeak-ng-data");
    assert!(initialize(&parent) > 0);
    // SAFETY: the name is a NUL-terminated literal.
    assert_eq!(unsafe { espeak_SetVoiceByName(c"en".as_ptr()) }, EE_OK);
    if let Some(value) = value {
        assert_eq!(espeak_SetParameter(PARAM_INTONATION, value, 0), EE_OK);
    }
    crate::settings::process_globals().restore(&SynthGlobals::default());
    let counts = texts
        .iter()
        .map(|(text, flags)| synth(text, *flags))
        .collect();
    let reported = espeak_GetParameter(PARAM_INTONATION, 1);
    espeak_Terminate();
    (counts, reported)
}

#[test]
fn the_intonation_keyword_of_a_voice_in_the_text_outlives_the_call_like_c() {
    if data_parent().is_none() {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    }
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // `pl` has an `intonation` keyword without 0x100, which replaces the flags set before.
    let pl = "<voice xml:lang=\"pl\">tak</voice>";
    let (counts, reported) = calls(Some(0x100), &[(pl, SSML), (CAPS, 0)]);
    assert_eq!(counts, [6931, 55480]);
    // `espeak_GetParameter` still reports what `espeak_SetParameter` set.
    assert_eq!(reported, 0x100);
    // Without a voice in the text, the flags stay as `espeak_SetParameter` set them.
    let (counts, _) = calls(Some(0x100), &[(CAPS, 0)]);
    assert_eq!(counts, [58502]);
    // `robosoft2` sets `intonation -25`, which includes 0x100.
    let robosoft = "<voice name=\"en+robosoft2\">tak</voice>";
    let (counts, _) = calls(None, &[(robosoft, SSML), (CAPS, 0)]);
    assert_eq!(counts, [7202, 55480]);
}

/// Callbacks [`stop_at`] lets through before it returns 1 (stop) on the next one.
static LET_THROUGH: AtomicUsize = AtomicUsize::new(0);
/// Whether [`stop_at`] has stopped a call.
static STOPPED: AtomicBool = AtomicBool::new(false);

/// A synth callback that stops the call at callback `LET_THROUGH + 1`.
///
/// # Safety
/// As [`collect`]: `wav` is null or points to `count` samples.
unsafe extern "C" fn stop_at(wav: *mut i16, count: c_int, events: *mut EspeakEvent) -> c_int {
    if LET_THROUGH
        .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
        .is_err()
    {
        STOPPED.store(true, Ordering::SeqCst);
        return 1;
    }
    // SAFETY: the library passes its own buffer of `count` samples and its event list.
    unsafe { collect(wav, count, events) }
}

/// A call the synth callback stops keeps the `intonation` keyword of the voices read before the
/// stop: `pl` (`intonation 2`, no 0x100) is read in the first clause, the call is stopped at its
/// 8th callback, and the next call speaks capitals without emphasis, as C does.
#[test]
fn a_stopped_call_keeps_the_intonation_of_the_voices_read_before_the_stop_like_c() {
    let Some(parent) = data_parent() else {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    };
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert!(initialize(&parent) > 0);
    assert_eq!(espeak_SetParameter(PARAM_INTONATION, 0x100, 0), EE_OK);
    crate::settings::process_globals().restore(&SynthGlobals::default());
    LET_THROUGH.store(7, Ordering::SeqCst);
    espeak_SetSynthCallback(Some(stop_at));
    synth(
        "<voice xml:lang=\"pl\">tak</voice> Hello there. Goodbye now.",
        SSML,
    );
    espeak_SetSynthCallback(Some(collect));
    let after = synth(CAPS, 0);
    espeak_Terminate();
    assert_eq!(after, 55480);
}

/// Sets `espeakINTONATION` on the closing callback, which C calls with no audio, then collects.
///
/// # Safety
/// As [`collect`]: `wav` is null or points to `count` samples.
unsafe extern "C" fn set_flags_on_final(
    wav: *mut i16,
    count: c_int,
    events: *mut EspeakEvent,
) -> c_int {
    if wav.is_null() {
        assert_eq!(espeak_SetParameter(PARAM_INTONATION, 0x100, 0), EE_OK);
    }
    // SAFETY: the library passes its own buffer of `count` samples and its event list.
    unsafe { collect(wav, count, events) }
}

/// A final callback that sets `espeakINTONATION` to 256 after `<voice xml:lang="pl">` is the
/// last write: C keeps 256, while the voice's group 2 also stays, so the next call emphasizes
/// capitals in that group (58492 samples, not the 58502 of the `en` group).
#[test]
fn a_final_callback_parameter_outlives_the_rendered_voice_like_c() {
    let Some(parent) = data_parent() else {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    };
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert!(initialize(&parent) > 0);
    crate::settings::process_globals().restore(&SynthGlobals::default());
    espeak_SetSynthCallback(Some(set_flags_on_final));
    synth("<voice xml:lang=\"pl\">tak</voice>", SSML);
    espeak_SetSynthCallback(Some(collect));
    let after = synth(CAPS, 0);
    espeak_Terminate();
    assert_eq!(after, 58492);
}

/// A `<voice name="pt">` call drops the intonation group; the next `espeakINTONATION` value
/// that names a group (2) applies it, so `Hello world` renders group 2 (16164), not the 16195
/// of no group, as C.
#[test]
fn a_parameter_after_a_voice_in_the_text_applies_its_group_like_c() {
    let Some(parent) = data_parent() else {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    };
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert!(initialize(&parent) > 0);
    crate::settings::process_globals().restore(&SynthGlobals::default());
    synth("<voice name=\"pt\">tak</voice>", SSML);
    assert_eq!(espeak_SetParameter(PARAM_INTONATION, 2, 0), EE_OK);
    let after = synth("Hello world", 0);
    espeak_Terminate();
    assert_eq!(after, 16164);
}

/// A voice whose clause comes after the stop is not read: the flags stay those
/// `espeak_SetParameter` set, so the next call still emphasizes capitals.
#[test]
fn a_voice_after_the_stop_is_not_read_like_c() {
    let Some(parent) = data_parent() else {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    };
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert!(initialize(&parent) > 0);
    assert_eq!(espeak_SetParameter(PARAM_INTONATION, 0x100, 0), EE_OK);
    crate::settings::process_globals().restore(&SynthGlobals::default());
    // Stop at the first callback, before the clause holding the `<voice>`.
    LET_THROUGH.store(0, Ordering::SeqCst);
    STOPPED.store(false, Ordering::SeqCst);
    espeak_SetSynthCallback(Some(stop_at));
    synth(
        "Hello there. Goodbye now. <voice xml:lang=\"pl\">tak</voice>",
        SSML,
    );
    assert!(STOPPED.load(Ordering::SeqCst), "the call stopped");
    espeak_SetSynthCallback(Some(collect));
    let after = synth(CAPS, 0);
    espeak_Terminate();
    // The C count for these flags on this text: the capitals are still emphasized.
    assert_eq!(after, 58502);
}

/// Whether [`set_flags_once`] wrote `espeakINTONATION` during this call.
static WROTE_FLAGS: AtomicBool = AtomicBool::new(false);
/// How often [`refuse_audio`] was asked.
static URI_CALLS: AtomicUsize = AtomicUsize::new(0);
/// Whether a URI callback ran after the synth callback wrote the parameter.
static URI_AFTER_WRITE: AtomicBool = AtomicBool::new(false);

/// Sets `espeakINTONATION` to 0x100 on the first audio callback, then collects.
///
/// # Safety
/// As [`collect`]: `wav` is null or points to `count` samples.
unsafe extern "C" fn set_flags_once(
    wav: *mut i16,
    count: c_int,
    events: *mut EspeakEvent,
) -> c_int {
    if !wav.is_null() && !WROTE_FLAGS.swap(true, Ordering::SeqCst) {
        assert_eq!(espeak_SetParameter(PARAM_INTONATION, 0x100, 0), EE_OK);
    }
    // SAFETY: the library passes its own buffer of `count` samples and its event list.
    unsafe { collect(wav, count, events) }
}

/// Refuses every `<audio>` URI, so the call restarts at that clause.
///
/// # Safety
/// The library passes its own NUL-terminated strings (or null); neither is read here.
unsafe extern "C" fn refuse_audio(
    _kind: c_int,
    _uri: *const c_char,
    _base: *const c_char,
) -> c_int {
    URI_CALLS.fetch_add(1, Ordering::SeqCst);
    if WROTE_FLAGS.load(Ordering::SeqCst) {
        URI_AFTER_WRITE.store(true, Ordering::SeqCst);
    }
    1
}

/// A callback write in the pass before a URI restart is still the later write: the voice's
/// `intonation 2` must not replace 0x100 when the call finishes, so the next call emphasizes
/// capitals: C gives 58494 here, not the 55480 of the `pl` voice's flags.
#[test]
fn a_callback_write_before_a_uri_restart_survives_the_second_pass_like_c() {
    let Some(parent) = data_parent() else {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    };
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert!(initialize(&parent) > 0);
    crate::settings::process_globals().restore(&SynthGlobals::default());
    WROTE_FLAGS.store(false, Ordering::SeqCst);
    URI_CALLS.store(0, Ordering::SeqCst);
    URI_AFTER_WRITE.store(false, Ordering::SeqCst);
    espeak_SetUriCallback(Some(refuse_audio));
    espeak_SetSynthCallback(Some(set_flags_once));
    synth(
        "<voice xml:lang=\"pl\">tak</voice> Hello there. \
         <audio src=\"refused.wav\">alt</audio> Goodbye now.",
        SSML,
    );
    assert!(URI_CALLS.load(Ordering::SeqCst) > 0, "the URI callback ran");
    assert!(
        URI_AFTER_WRITE.load(Ordering::SeqCst),
        "the callback write came before the restart"
    );
    espeak_SetUriCallback(None);
    espeak_SetSynthCallback(Some(collect));
    let after = synth(CAPS, 0);
    espeak_Terminate();
    assert_eq!(after, 58494);
}
