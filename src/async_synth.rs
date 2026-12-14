//! Asynchronous, **streaming** synthesis runtime.
//!
//! Port of eSpeak NG's `fifo.c` / `event.c` / `espeak_command.c`: a background
//! worker processes an ordered, **cancellable command queue** (speak /
//! set-parameter / set-voice) and delivers each utterance's audio to a callback
//! **in chunks** — mirroring `espeak_SetSynthCallback` (`wav`, `numsamples`,
//! return non-zero to stop).  The caller is never blocked during synthesis and
//! can stop from the callback or via [`cancel`](AsyncSynth::cancel) (#172).
//!
//! Rendering is **incremental**: each clause is synthesized and delivered
//! before the next one starts (`EspeakNg::synth_streaming_with_events`), so the
//! first audio of a long utterance is available after its first clause rather
//! than after its last.  Cancellation is checked between chunks, so it takes
//! effect part-way through as well.
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use crate::engine::{EspeakNg, Parameter, SynthEvent};
use crate::error::Result;

/// Number of samples delivered per callback chunk.
const CHUNK_SAMPLES: usize = 4096;

/// A queued command processed in order by the worker (mirrors the
/// `espeak_command.c` command set).
enum Command {
    Speak(String),
    SetParameter(Parameter, i32),
    SetVoice(String),
    SetPhonemeInput(bool),
}

/// One streamed audio chunk handed to the [`AsyncSynth`] callback.  Return
/// `true` from the callback to stop synthesis (drops the rest of this utterance
/// and the queue), like eSpeak's non-zero callback return.
pub struct AsyncChunk<'a> {
    /// The text this audio belongs to.
    pub text: &'a str,
    /// 16-bit mono PCM samples for this chunk.
    pub samples: &'a [i16],
    /// Sample rate in Hz (22 050).
    pub sample_rate: u32,
    /// True for the last chunk of the utterance.
    pub is_final: bool,
    /// Utterance events, delivered on the final chunk (empty otherwise).
    pub events: &'a [SynthEvent],
}

#[derive(Default)]
struct State {
    queue: VecDeque<Command>,
    busy: bool,
    cancel: bool,
    stop: bool,
}

struct Shared {
    state: Mutex<State>,
    work_available: Condvar,
    became_idle: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, cv: &Condvar, st: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        cv.wait(st).unwrap_or_else(PoisonError::into_inner)
    }
}

/// A background streaming-synthesis worker with a cancellable command queue.
/// Dropping it stops the worker and joins its thread.
pub struct AsyncSynth {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl AsyncSynth {
    /// Start a worker for `lang`, streaming each utterance's audio to `callback`
    /// (invoked on the worker thread; return `true` to stop).
    pub fn new<F>(lang: &str, data_dir: Option<PathBuf>, callback: F) -> Result<Self>
    where
        F: FnMut(AsyncChunk) -> bool + Send + 'static,
    {
        let engine = match data_dir {
            Some(dir) => EspeakNg::with_data_dir(lang, &dir)?,
            None => EspeakNg::new(lang)?,
        };
        let shared = Arc::new(Shared {
            state: Mutex::new(State::default()),
            work_available: Condvar::new(),
            became_idle: Condvar::new(),
        });
        let worker_shared = Arc::clone(&shared);
        let mut callback = callback;
        let worker = thread::spawn(move || worker_loop(engine, worker_shared, &mut callback));
        Ok(AsyncSynth {
            shared,
            worker: Some(worker),
        })
    }

    fn enqueue(&self, cmd: Command) {
        self.shared.lock().queue.push_back(cmd);
        self.shared.work_available.notify_one();
    }

    /// Enqueue text for synthesis; returns immediately.
    pub fn speak(&self, text: impl Into<String>) {
        self.enqueue(Command::Speak(text.into()));
    }

    /// Enqueue a parameter change, applied to all *subsequent* queued utterances.
    pub fn set_parameter(&self, param: Parameter, value: i32) {
        self.enqueue(Command::SetParameter(param, value));
    }

    /// Enqueue a voice change, applied to all *subsequent* queued utterances.
    pub fn set_voice(&self, name: impl Into<String>) {
        self.enqueue(Command::SetVoice(name.into()));
    }

    /// Enqueue [`EspeakNg::set_phoneme_input`] for all *subsequent* queued utterances.
    pub fn set_phoneme_input(&self, on: bool) {
        self.enqueue(Command::SetPhonemeInput(on));
    }

    /// Clear the queue and stop the in-flight utterance's delivery (`espeak_Cancel`).
    pub fn cancel(&self) {
        let mut st = self.shared.lock();
        st.queue.clear();
        st.cancel = true;
        drop(st);
        self.shared.became_idle.notify_all();
    }

    /// Block until the queue drains and the worker is idle (`espeak_Synchronize`).
    pub fn synchronize(&self) {
        let mut st = self.shared.lock();
        while !st.queue.is_empty() || st.busy {
            st = self.shared.wait(&self.shared.became_idle, st);
        }
    }

    /// True if the worker is busy or has queued work.
    pub fn is_speaking(&self) -> bool {
        let st = self.shared.lock();
        !st.queue.is_empty() || st.busy
    }
}

impl Drop for AsyncSynth {
    fn drop(&mut self) {
        {
            let mut st = self.shared.lock();
            st.stop = true;
            st.queue.clear();
        }
        self.shared.work_available.notify_all();
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}

fn worker_loop(
    mut engine: EspeakNg,
    shared: Arc<Shared>,
    callback: &mut dyn FnMut(AsyncChunk) -> bool,
) {
    loop {
        let cmd = {
            let mut st = shared.lock();
            let cmd = loop {
                if st.stop {
                    return;
                }
                if let Some(cmd) = st.queue.pop_front() {
                    break cmd;
                }
                shared.became_idle.notify_all();
                st = shared.wait(&shared.work_available, st);
            };
            st.cancel = false;
            st.busy = true;
            cmd
        };

        let _ = catch_unwind(AssertUnwindSafe(|| match cmd {
            Command::SetParameter(p, v) => engine.set_parameter(p, v),
            Command::SetVoice(name) => engine.set_voice(&name),
            Command::SetPhonemeInput(on) => engine.set_phoneme_input(on),
            Command::Speak(text) => {
                // Render clause by clause: the first chunk goes out as soon as
                // the first clause is done, instead of after the whole
                // utterance.  Each clause is then split into `CHUNK_SAMPLES`
                // pieces so cancellation stays responsive within a long one.
                let mut pending: Option<Vec<i16>> = None;
                let rate = engine.sample_rate();
                let _ = engine.synth_streaming_with_events(&text, |samples, is_final, events| {
                    // Check *before* delivering anything: once `cancel` has been
                    // called, no further chunk of this utterance may reach the
                    // callback (upstream #2288 makes the same guarantee for the
                    // audio device).  Checking only between the `CHUNK_SAMPLES`
                    // pieces below let a whole clause through.
                    if shared.lock().cancel {
                        pending = None;
                        return true;
                    }
                    // Hold each chunk back one step so the *last* one can be
                    // flagged final even when the clause split produces an
                    // empty trailing chunk.
                    if let Some(prev) = pending.replace(samples.to_vec()) {
                        if stream_chunk(&shared, callback, &text, &prev, rate, false, &[]) {
                            pending = None;
                            return true;
                        }
                    }
                    if is_final {
                        let last = pending.take().unwrap_or_default();
                        return stream_chunk(&shared, callback, &text, &last, rate, true, events);
                    }
                    false
                });
            }
        }));

        let mut st = shared.lock();
        st.busy = false;
        if st.queue.is_empty() {
            shared.became_idle.notify_all();
        }
    }
}

/// Deliver one clause's PCM in [`CHUNK_SAMPLES`]-sized pieces, honouring
/// cancellation (checked between pieces) and callback-driven stop.
///
/// Returns `true` when synthesis should stop — either the caller cancelled or
/// the callback asked to.
fn stream_chunk(
    shared: &Shared,
    callback: &mut dyn FnMut(AsyncChunk) -> bool,
    text: &str,
    samples: &[i16],
    sample_rate: u32,
    last: bool,
    events: &[SynthEvent],
) -> bool {
    let n = samples.len();
    // An empty final chunk still signals completion (and carries the events).
    if n == 0 {
        if last {
            return callback(AsyncChunk {
                text,
                samples: &[],
                sample_rate,
                is_final: true,
                events,
            });
        }
        return false;
    }
    let mut chunks = samples.chunks(CHUNK_SAMPLES).peekable();
    while let Some(chunk) = chunks.next() {
        if shared.lock().cancel {
            return true;
        }
        let is_final = last && chunks.peek().is_none();
        let stop = callback(AsyncChunk {
            text,
            samples: chunk,
            sample_rate,
            is_final,
            events: if is_final { events } else { &[] },
        });
        if stop {
            // Callback asked to stop: drop the rest of the queue too.
            shared.lock().queue.clear();
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_data;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn streams_utterances_in_chunks() {
        let Some(dir) = test_data::dir() else {
            return;
        };
        let chunks = Arc::new(AtomicUsize::new(0));
        let finals = Arc::new(AtomicUsize::new(0));
        let total = Arc::new(AtomicUsize::new(0));
        let (c, f, t) = (Arc::clone(&chunks), Arc::clone(&finals), Arc::clone(&total));
        let synth = AsyncSynth::new("en", Some(dir.clone()), move |chunk| {
            c.fetch_add(1, Ordering::SeqCst);
            t.fetch_add(chunk.samples.len(), Ordering::SeqCst);
            if chunk.is_final {
                f.fetch_add(1, Ordering::SeqCst);
            }
            false
        })
        .unwrap();

        synth.speak("hello world how are you today");
        synth.speak("goodbye");
        synth.synchronize();

        // Two utterances → two "final" chunks; the long one spans several chunks.
        assert_eq!(finals.load(Ordering::SeqCst), 2, "expected 2 final chunks");
        assert!(
            chunks.load(Ordering::SeqCst) > 2,
            "long utterance should stream >1 chunk"
        );
        // Concatenated chunks equal a direct synth of both.
        let direct: usize = {
            let e = EspeakNg::with_data_dir("en", &dir).unwrap();
            e.synth("hello world how are you today").unwrap().0.len()
                + e.synth("goodbye").unwrap().0.len()
        };
        assert_eq!(
            total.load(Ordering::SeqCst),
            direct,
            "streamed samples must match direct synth"
        );
    }

    #[test]
    fn set_phoneme_input_applies_to_later_utterances() {
        let Some(dir) = test_data::dir() else {
            return;
        };
        let total = Arc::new(AtomicUsize::new(0));
        let t = Arc::clone(&total);
        let synth = AsyncSynth::new("en", Some(dir.clone()), move |chunk| {
            t.fetch_add(chunk.samples.len(), Ordering::SeqCst);
            false
        })
        .unwrap();

        synth.set_phoneme_input(true);
        synth.speak("[[h@l'oU]]");
        synth.synchronize();

        let mut direct = EspeakNg::with_data_dir("en", &dir).unwrap();
        direct.set_phoneme_input(true);
        assert_eq!(
            total.load(Ordering::SeqCst),
            direct.synth("[[h@l'oU]]").unwrap().0.len()
        );
    }

    #[test]
    fn a_panicking_callback_does_not_hang_synchronize_or_later_speech() {
        let Some(dir) = test_data::dir() else {
            return;
        };
        let calls = Arc::new(AtomicUsize::new(0));
        let c = Arc::clone(&calls);
        let synth = AsyncSynth::new("en", Some(dir), move |_chunk| {
            assert!(c.fetch_add(1, Ordering::SeqCst) != 0, "first chunk panics");
            false
        })
        .unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = thread::spawn(move || {
            synth.speak("hello");
            synth.synchronize();
            synth.speak("goodbye");
            synth.synchronize();
            let _ = tx.send(synth.is_speaking());
        });
        let speaking = rx.recv_timeout(std::time::Duration::from_secs(20));
        assert_eq!(speaking, Ok(false), "synchronize hung or a method panicked");
        handle.join().expect("caller thread");
        assert!(
            calls.load(Ordering::SeqCst) >= 2,
            "later speech was not delivered"
        );
    }

    #[test]
    fn callback_stop_drops_remaining() {
        let Some(dir) = test_data::dir() else {
            return;
        };
        let count = Arc::new(AtomicUsize::new(0));
        let c = Arc::clone(&count);
        let synth = AsyncSynth::new("en", Some(dir), move |_chunk| {
            c.fetch_add(1, Ordering::SeqCst);
            true // stop after the very first chunk
        })
        .unwrap();
        for _ in 0..10 {
            synth.speak("the quick brown fox");
        }
        synth.synchronize();
        // Returning `true` on the first chunk drops the rest of the queue.
        assert!(
            (1..10).contains(&count.load(Ordering::SeqCst)),
            "callback stop did not drop the queue"
        );
    }

    #[test]
    fn set_parameter_applies_to_later_utterances() {
        let Some(dir) = test_data::dir() else {
            return;
        };
        // Per-utterance sample totals, accumulated across chunks.
        let per_utt = Arc::new(Mutex::new(Vec::<usize>::new()));
        let running = Arc::new(AtomicUsize::new(0));
        let (p, r) = (Arc::clone(&per_utt), Arc::clone(&running));
        let synth = AsyncSynth::new("en", Some(dir), move |chunk| {
            r.fetch_add(chunk.samples.len(), Ordering::SeqCst);
            if chunk.is_final {
                p.lock().unwrap().push(r.swap(0, Ordering::SeqCst));
            }
            false
        })
        .unwrap();

        synth.speak("hello world"); // default rate
        synth.set_parameter(Parameter::Rate, 90); // slow, applies to the next
        synth.speak("hello world"); // slow rate → longer
        synth.synchronize();

        let utts = per_utt.lock().unwrap();
        assert_eq!(utts.len(), 2, "expected two utterances: {utts:?}");
        assert!(
            utts[1] > utts[0],
            "queued SetParameter(slow) did not lengthen later utterance: {utts:?}"
        );
    }
}
