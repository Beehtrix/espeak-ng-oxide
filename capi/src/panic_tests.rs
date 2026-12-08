//! A panic inside an exported function must not unwind into the C caller, and the library must
//! work again afterwards.  `state::fault::visit` (compiled in tests only) panics at the `n`th of
//! the fault points an `espeak_Synth` call passes: the entry to `with_state` (state lock held,
//! so the lock is poisoned), after the process globals were restored, after the rendering, and
//! before each audio block is delivered to the callback, so later points panic with part of the
//! audio already delivered.

use std::ffi::{c_int, c_uint, c_void, CString};
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::api::{
    espeak_Initialize, espeak_SetParameter, espeak_SetSynthCallback, espeak_SetVoiceByName,
    espeak_Synth, espeak_Terminate,
};
use crate::repo_data;
use crate::state::fault;
use crate::types::{EspeakEvent, AUDIO_OUTPUT_SYNCHRONOUS, CHARS_UTF8, EE_INTERNAL_ERROR, EE_OK};

/// The library state is process-global, so the tests take turns.
pub(crate) static TURN: Mutex<()> = Mutex::new(());
pub(crate) static SAMPLES: Mutex<Vec<i16>> = Mutex::new(Vec::new());

const TEXT: &[u8] = b"Hello world. How are you today? Fine, thanks.\0";

/// # Safety
/// `wav` is null or holds `count` samples.
pub(crate) unsafe extern "C" fn collect(
    wav: *mut i16,
    count: c_int,
    _events: *mut EspeakEvent,
) -> c_int {
    if !wav.is_null() {
        let chunk = std::slice::from_raw_parts(wav, usize::try_from(count).unwrap_or(0));
        locked(&SAMPLES).extend_from_slice(chunk);
    }
    0
}

pub(crate) fn data_parent() -> Option<CString> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    repo_data::load_from(&root.join("espeak-ng-data"), |_| {
        CString::new(root.to_string_lossy().as_bytes())
    })
}

pub(crate) fn initialize(parent: &CString) -> c_int {
    // SAFETY: both strings are NUL-terminated and `collect` matches the callback type.
    unsafe {
        let rate = espeak_Initialize(AUDIO_OUTPUT_SYNCHRONOUS, 0, parent.as_ptr(), 0);
        espeak_SetSynthCallback(Some(collect));
        espeak_SetVoiceByName(c"en".as_ptr());
        rate
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The status of one `espeak_Synth` of `TEXT`.
fn speak_text() -> c_int {
    let mut uid: c_uint = 0;
    // SAFETY: `TEXT` is NUL-terminated UTF-8 and `uid` is writable.
    unsafe {
        espeak_Synth(
            TEXT.as_ptr().cast::<c_void>(),
            TEXT.len(),
            0,
            1,
            0,
            CHARS_UTF8,
            &mut uid,
            std::ptr::null_mut(),
        )
    }
}

/// The status of one `espeak_Synth` of `TEXT` and the samples it delivered.
fn synth() -> (c_int, Vec<i16>) {
    locked(&SAMPLES).clear();
    let status = speak_text();
    let samples = locked(&SAMPLES).clone();
    (status, samples)
}

/// Wave state and pauses carry across synth calls, so a later call differs by a few samples;
/// a poisoned or lost state would give nothing or a different utterance.
fn same_length(got: &[i16], baseline: &[i16]) -> bool {
    got.len().abs_diff(baseline.len()) * 100 <= baseline.len()
}

fn restart(parent: &CString) {
    espeak_Terminate();
    assert!(initialize(parent) > 0);
}

/// The fault points one `espeak_Synth` passes after a fresh initialize.
fn count_fault_points(parent: &CString) -> usize {
    restart(parent);
    fault::reset_visits();
    let _ = synth();
    let accesses = fault::visits();
    assert!(accesses > 0, "synth never reached the state");
    accesses
}

/// Panics at fault point `n`, checks the next call, and returns the samples delivered first.
fn panic_at(parent: &CString, n: usize, accesses: usize, baseline: &[i16]) -> usize {
    restart(parent);
    fault::arm(n);
    let (status, partial) = synth();
    fault::disarm();
    assert_eq!(
        status, EE_INTERNAL_ERROR,
        "panic at fault point {n} of {accesses} became an error code"
    );
    assert_usable_after_panic_at(n, baseline);
    partial.len()
}

fn assert_usable_after_panic_at(n: usize, baseline: &[i16]) {
    let (again_status, again) = synth();
    assert_eq!(again_status, EE_OK, "synth after a panic at access {n}");
    assert!(
        same_length(&again, baseline),
        "{} samples after a panic at access {n}, baseline {}",
        again.len(),
        baseline.len()
    );
}

/// The audio of an undisturbed call on a fresh library.
fn baseline_audio(parent: &CString) -> Vec<i16> {
    assert!(initialize(parent) > 0);
    let (status, baseline) = synth();
    assert_eq!(status, EE_OK);
    assert!(!baseline.is_empty());
    baseline
}

fn assert_sweep_reached_delivery(accesses: usize, delivered: &[usize], full: usize) {
    assert!(
        accesses > 4,
        "the sweep reaches the delivery loop: {accesses} fault points"
    );
    assert!(
        delivered.iter().any(|&n| n > 0 && n < full),
        "some panic came mid-delivery: {delivered:?}"
    );
}

#[test]
fn a_panic_at_any_fault_point_of_synth_leaves_the_library_usable() {
    let Some(parent) = data_parent() else {
        return;
    };
    let _turn = locked(&TURN);
    let baseline = baseline_audio(&parent);

    let accesses = count_fault_points(&parent);
    let delivered: Vec<usize> = (1..=accesses)
        .map(|n| panic_at(&parent, n, accesses, &baseline))
        .collect();
    assert_sweep_reached_delivery(accesses, &delivered, baseline.len());
    espeak_Terminate();
}

/// The status of `call` when the first fault point it passes panics.
fn status_with_fault(call: impl FnOnce() -> c_int) -> c_int {
    fault::arm(1);
    let status = call();
    fault::disarm();
    status
}

fn assert_setup_calls_fail_under_fault() {
    // SAFETY: the name is a NUL-terminated literal.
    let status = status_with_fault(|| unsafe { espeak_SetVoiceByName(c"de".as_ptr()) });
    assert_eq!(status, EE_INTERNAL_ERROR);

    let status = status_with_fault(|| espeak_SetParameter(1, 150, 0));
    assert_eq!(status, EE_INTERNAL_ERROR);
}

#[test]
fn a_panic_during_initialize_and_setup_calls_returns_the_error_default() {
    let Some(parent) = data_parent() else {
        return;
    };
    let _turn = locked(&TURN);
    assert!(initialize(&parent) > 0);
    let (_, baseline) = synth();

    assert_setup_calls_fail_under_fault();
    assert_setup_works_again(&baseline);
    espeak_Terminate();
}

fn assert_setup_works_again(baseline: &[i16]) {
    // SAFETY: the name is a NUL-terminated literal.
    assert_eq!(unsafe { espeak_SetVoiceByName(c"en".as_ptr()) }, EE_OK);
    assert_eq!(espeak_SetParameter(1, 175, 0), EE_OK);
    let (status, again) = synth();
    assert_eq!(status, EE_OK);
    assert!(
        same_length(&again, baseline),
        "{} samples after the panics, baseline {}",
        again.len(),
        baseline.len()
    );
}
