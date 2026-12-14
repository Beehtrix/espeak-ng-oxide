//! One synthesis call: read the state, render, and deliver until the text is done.

use std::ffi::{c_int, c_uint, c_void};
use std::sync::atomic::Ordering;

use espeak_ng::synthesize::cgen::SynthGlobals;
use espeak_ng::translate::start::StartAt;

use crate::delivery::{deliver, Flow, Target, Trace};
use crate::ops::{self, Job, Rendered};
use crate::ptr::write_out;
use crate::settings::{process_globals, Settings};
use crate::state::{self, with_state, Callbacks, State, CANCEL};
use crate::types::{
    UriCallback, ENS_NOT_INITIALIZED, ENS_NOT_SUPPORTED, ENS_OK, ENS_VOICE_NOT_FOUND, PHONEMES,
    SSML,
};

pub struct Request {
    pub text: String,
    pub flags: c_uint,
    pub start: Option<StartAt>,
}

/// What a synthesis call reads from the library state before it renders.
struct Snapshot {
    settings: Settings,
    buflength_ms: i32,
    uid: c_uint,
    retrieval: bool,
    trace_mode: i32,
    trace_stream: usize,
}

impl Snapshot {
    /// `None` when the library is not initialized.
    fn take(flags: c_uint) -> Option<Self> {
        with_state(|s| Self::read(s, flags))
    }

    /// Takes the next request id and records the phoneme-input flag.
    fn read(s: &mut State, flags: c_uint) -> Self {
        let retrieval = !s.synchronous();
        let uid = if retrieval { s.next_uid } else { 0 };
        s.next_uid += u32::from(retrieval);
        s.settings.phoneme_input = flags & PHONEMES != 0;
        Snapshot {
            settings: s.settings.clone(),
            buflength_ms: s.buflength_ms,
            uid,
            retrieval,
            trace_mode: s.phoneme_trace,
            trace_stream: s.trace_stream,
        }
    }
}

struct Session {
    job: Job,
    callbacks: Callbacks,
    trace_mode: i32,
    trace_stream: usize,
}

impl Session {
    fn new(req: Request, snapshot: Snapshot) -> Self {
        Session {
            job: Job {
                settings: snapshot.settings,
                text: req.text,
                flags: req.flags,
                start: req.start,
                buflength_ms: snapshot.buflength_ms,
            },
            callbacks: state::callbacks(),
            trace_mode: snapshot.trace_mode,
            trace_stream: snapshot.trace_stream,
        }
    }

    fn plain_text(&self) -> bool {
        self.job.flags & SSML == 0
    }

    fn prints_trace(&self) -> bool {
        self.trace_mode & 0xf != 0
    }

    fn wants_lines(&self) -> bool {
        self.prints_trace() || self.callbacks.phoneme.is_some()
    }

    /// Where the audio goes; `None` without a synth callback.
    fn target(&self, uid: c_uint, retrieval: bool, user_data: *mut c_void) -> Option<Target> {
        self.callbacks.synth.map(|callback| Target {
            callback,
            uid,
            user_data,
            retrieval,
            plain_text: self.plain_text(),
        })
    }

    fn replaced_lines(&self, rendered: &Rendered) -> Vec<Vec<String>> {
        let traced = self.trace_mode & crate::phonemes::PHONEMES_TRACE != 0;
        match (&rendered.markup, self.prints_trace()) {
            (Some(markup), true) if traced => markup.replaced.clone(),
            (None, true) => ops::replace_lines(&self.job.settings, &self.job.text, self.trace_mode),
            _ => Vec::new(),
        }
    }

    fn trace(&self, rendered: &Rendered) -> Trace {
        let (job, mode) = (&self.job, self.trace_mode);
        let lines = match &rendered.markup {
            Some(markup) => markup.lines.clone(),
            None if self.wants_lines() => ops::phoneme_lines(&job.settings, &job.text, mode),
            None => Vec::new(),
        };
        Trace {
            lines,
            replaced: self.replaced_lines(rendered),
            print: self.prints_trace(),
            stream: self.trace_stream,
            callback: self.callbacks.phoneme,
        }
    }

    /// Renders once and delivers from clause `from`.
    fn pass(
        &self,
        target: Option<&Target>,
        known: &mut Vec<i32>,
        from: usize,
    ) -> espeak_ng::Result<(Rendered, Flow)> {
        #[cfg(test)]
        state::fault::visit();
        let trace_mode = self.wants_lines().then_some(self.trace_mode);
        let rendered = ops::render(&self.job, known, trace_mode)?;
        #[cfg(test)]
        state::fault::visit();
        let trace = self.trace(&rendered);
        let mut before = |k: usize| answer_uri_calls(&rendered, known, k, self.callbacks.uri);
        let flow = deliver(target, &rendered.clauses, &trace, from, &mut before);
        Ok((rendered, flow))
    }

    fn settle(&self, rendered: &Rendered, known: &[i32], clause: usize, samples: usize) {
        let total: usize = rendered
            .clauses
            .get(clause)
            .map_or(0, |b| b.iter().map(|x| x.samples.len()).sum());
        ops::settle_after_stop(
            &self.job,
            known,
            clause,
            (samples < total).then_some(samples),
        );
    }

    /// One pass from the state before the call; the clause to restart at, or `None` when done.
    ///
    /// `intonation_before` is the sequence from before the first pass: every pass compares against
    /// it, so a callback write in an earlier pass still counts after a [`Flow::Restart`].
    fn step(
        &self,
        target: Option<&Target>,
        pre_call: &SynthGlobals,
        intonation_before: Option<u64>,
        known: &mut Vec<i32>,
        from: usize,
    ) -> espeak_ng::Result<Option<usize>> {
        let globals = process_globals();
        globals.restore(pre_call);
        let (rendered, flow) = self.pass(target, known, from)?;
        // C keeps the flags a call's markup left, unless a callback wrote `espeakINTONATION`
        // while the call delivered audio: that later write stands as `Settings::set_param`
        // stored it, and nothing from the rendering is kept.
        match flow {
            Flow::Done => {
                with_state(|s| {
                    // A callback that wrote the setting is the later write; the final callback
                    // runs after the call's voice changes are undone, as C's does.
                    if intonation_before == Some(s.settings.intonation_seq) {
                        ops::keep_tone_flags(&mut s.settings, &rendered);
                    }
                });
                Ok(None)
            }
            Flow::Restart(k) => Ok(Some(k)),
            Flow::Stopped { clause, samples } => {
                globals.restore(pre_call);
                self.settle(&rendered, known, clause, samples);
                with_state(|s| {
                    if intonation_before == Some(s.settings.intonation_seq) {
                        ops::keep_tone_flags_through(&mut s.settings, &rendered, clause);
                    }
                });
                Ok(None)
            }
        }
    }

    fn run(&self, target: Option<&Target>) -> c_int {
        let pre_call = process_globals().snapshot();
        // Snapshot once: a callback write during any pass is later than the rendered flags of
        // the whole call, including the passes after a URI restart.
        let intonation_before = with_state(|s| s.settings.intonation_seq);
        let (mut known, mut from) = (Vec::new(), 0);
        loop {
            match self.step(target, &pre_call, intonation_before, &mut known, from) {
                Ok(Some(k)) => from = k,
                Ok(None) => return ENS_OK,
                Err(e) => return error_status(&e),
            }
        }
    }
}

/// # Safety
/// `uid_out` is null or writable during the call. `user_data` is handed back to the callbacks
/// unread.
pub unsafe fn synthesize(req: Request, uid_out: *mut c_uint, user_data: *mut c_void) -> c_int {
    let Some(snapshot) = Snapshot::take(req.flags) else {
        return ENS_NOT_INITIALIZED;
    };
    let (uid, retrieval) = (snapshot.uid, snapshot.retrieval);
    // SAFETY: `uid_out` is null or the caller's writable unsigned int.
    unsafe { write_out(uid_out, uid) };
    CANCEL.store(false, Ordering::SeqCst);
    let session = Session::new(req, snapshot);
    let target = session.target(uid, retrieval, user_data);
    session.run(target.as_ref())
}

/// Call the URI callback for the `<audio>` tags the reader met in clauses up to `k`, as C does
/// while it reads a clause.  The rendering assumed the callback accepts each one; true when one
/// refused, which means the clauses from `k` on must be rendered again.
fn answer_uri_calls(
    rendered: &Rendered,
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

fn error_status(e: &espeak_ng::Error) -> c_int {
    match e {
        espeak_ng::Error::VoiceNotFound(_) => ENS_VOICE_NOT_FOUND,
        _ => ENS_NOT_SUPPORTED,
    }
}
