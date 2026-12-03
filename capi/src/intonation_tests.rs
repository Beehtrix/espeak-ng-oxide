//! What an `espeak_Synth` call leaves of `espeakINTONATION` for the next call, through the C ABI.
//!
//! Expected sample counts are from espeak-ng `f0fb11a8` through its C API with
//! `espeak_ng_SetRandSeed(1)`, no `espeakENDPAUSE` and a fresh process per row.

use std::ffi::{c_uint, c_void, CString};

use espeak_ng::synthesize::cgen::SynthGlobals;

use crate::api::{
    espeak_GetParameter, espeak_SetParameter, espeak_SetVoiceByName, espeak_Synth, espeak_Terminate,
};
use crate::panic_tests::{data_parent, initialize, SAMPLES, TURN};
use crate::types::{CHARS_UTF8, EE_OK, SSML};

const PARAM_INTONATION: i32 = 9;
const CAPS: &str = "This is VERY IMPORTANT news for everyone here.";

/// The samples one `espeak_Synth` of `text` delivered.
fn synth(text: &str, flags: c_uint) -> usize {
    SAMPLES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
    let text = CString::new(text).expect("text without NUL");
    let bytes = text.as_bytes_with_nul();
    let mut uid: c_uint = 0;
    let status = unsafe {
        espeak_Synth(bytes.as_ptr().cast::<c_void>(), bytes.len(), 0, 1, 0, CHARS_UTF8 | flags, &mut uid, std::ptr::null_mut())
    };
    assert_eq!(status, EE_OK);
    SAMPLES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len()
}

/// The sample counts of each text spoken in turn after `espeakINTONATION` was set to `value`
/// (when given), and what `espeak_GetParameter` reports at the end.
fn calls(value: Option<i32>, texts: &[(&str, c_uint)]) -> (Vec<usize>, i32) {
    let parent = data_parent().expect("espeak-ng-data");
    assert!(initialize(&parent) > 0);
    assert_eq!(unsafe { espeak_SetVoiceByName(c"en".as_ptr()) }, EE_OK);
    if let Some(value) = value {
        assert_eq!(espeak_SetParameter(PARAM_INTONATION, value, 0), EE_OK);
    }
    crate::settings::process_globals().restore(&SynthGlobals::default());
    let counts = texts.iter().map(|(text, flags)| synth(text, *flags)).collect();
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
    let _turn = TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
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
