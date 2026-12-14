//! A port of C espeak-ng's synthesis back end: `CalcPitches`, `CalcLengths`,
//! `Generate` and `wavegen.c`, driven clause by clause from the translator's
//! phoneme codes.

pub mod breath;
pub mod generate;
pub mod klatt;
pub mod langtab;
pub mod lengths;
pub mod phlist;
pub mod pitches;
pub mod speed;
pub mod splayer;
pub mod tone;
pub mod voice;
pub mod voicefile;
pub mod wavegen;

use crate::cast::sat;
use std::path::Path;

use crate::phoneme::PhonemeData;
use crate::soundicon::IconBudget;
use crate::synthesize::intonation::{parse_tunes, Tune};
use crate::synthesize::VoiceParams;
use crate::translate::PhonemeCode;
use phlist::{ClauseCodes, Ph, SFLAG_EMBEDDED};
use speed::Speed;
use voice::{LangSynth, WVoice};
use wavegen::{
    Wavegen, EMBEDDED_DEFAULT, EMBED_A, EMBED_P, EMBED_R, EMBED_S, EMBED_S2, N_EMBEDDED_VALUES,
};

/// What a queued marker announces (`espeakEVENT_*` of `DoMarker`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerKind {
    Word,
    Sentence,
    /// `EMBED_M`: the value is the name's offset in the clause reader's name data.
    Mark,
    /// `EMBED_U`: the value is the audio URI's offset in the clause reader's name data.
    Play,
    /// End of a clause; the value is `count_sentences`.
    End,
    /// `WavegenSetVoice`; the value is the new voice's sample rate.
    SampleRate,
    /// `DoPhonemeMarker`: the phoneme's name in `Marker::name`.
    Phoneme,
}

/// `DoMarker`'s payload: a source position, a word length and a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marker {
    pub kind: MarkerKind,
    pub pos: u32,
    pub len: u8,
    pub value: i32,
    /// The first 8 bytes of a phoneme name (`DoPhonemeMarker`'s `memcpy`); zero-padded.
    pub name: [u8; 8],
}

impl Marker {
    pub const fn new(kind: MarkerKind) -> Self {
        Marker {
            kind,
            pos: 0,
            len: 0,
            value: 0,
            name: [0; 8],
        }
    }

    /// The phoneme name `MarkerEvent` hands out as `id.string`.
    pub fn phoneme_name(&self) -> String {
        let end = self
            .name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.name.len());
        String::from_utf8_lossy(self.name.get(..end).unwrap_or_default()).into_owned()
    }
}

/// A marker the wave generator reached, with the message-wide sample offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawEvent {
    pub marker: Marker,
    pub sample: usize,
}

/// A pitch or amplitude envelope: one of the built-in `envelope_data[]`, or a
/// 128-byte table in `phondata`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Env {
    Builtin(usize),
    Data(usize),
}

/// One entry of C's `wcmdq`.  Frames are indices into the generator's arena.
#[derive(Clone, Debug)]
pub enum Wcmd {
    Pitch {
        len: i32,
        env: Env,
        p1: i32,
        p2: i32,
    },
    Amplitude {
        len: i32,
        env: Option<Env>,
        amp: i32,
    },
    Pause(i32),
    Wave {
        len: i32,
        addr: usize,
        scale: i32,
        amp: i32,
    },
    Wave2 {
        len: i32,
        max: i32,
        addr: usize,
        scale: i32,
        amp: i32,
    },
    Spect {
        spect2: bool,
        len: i32,
        modn: i32,
        fr1: usize,
        fr2: usize,
    },
    FmtAmplitude(i32),
    Embedded {
        cmd: i32,
        value: i32,
    },
    Marker(Marker),
}

/// `EMBED_M`: a named marker.
pub const EMBED_M: usize = 10;

/// `EMBED_*` number for an embedded command letter.
pub fn embed_code(letter: char) -> Option<usize> {
    Some(match letter {
        'P' => 1,
        'S' => 2,
        'A' => 3,
        'R' => 4,
        'H' => 5,
        'T' => 6,
        'I' => 7,
        'Y' => 9,
        'M' => EMBED_M,
        'B' => 12,
        'F' => 13,
        _ => return None,
    })
}

/// `SetEmbedded`'s value update: absolute, or relative by `sign` bits.
pub fn apply_embedded(cur: i32, sign: i32, value: i32, max: i32) -> i32 {
    let v = match sign {
        0x40 => cur.saturating_add(value),
        0x60 => cur.saturating_sub(value),
        _ => value,
    };
    v.clamp(0, max)
}

fn read_tunes_line(data_dir: &Path, lang: &str) -> Option<Vec<String>> {
    let entry = crate::voices::list_voices(data_dir)
        .into_iter()
        .find(|v| v.language.eq_ignore_ascii_case(lang))?;
    let text = std::fs::read_to_string(data_dir.join("voices").join(&entry.file))
        .or_else(|_| std::fs::read_to_string(data_dir.join("lang").join(&entry.file)))
        .ok()?;
    text.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        (it.next() == Some("tunes")).then(|| it.map(str::to_string).collect())
    })
}

/// The translator options for `lang`, with the voice file's overrides.
pub fn lang_synth(data_dir: &Path, voice: &VoiceParams, tunes: &[Tune]) -> LangSynth {
    let lang = voice.lang.as_str();
    let mut t = LangSynth::for_lang(lang);
    t.stress_flags =
        crate::dictionary::stress::StressOpts::for_lang_in(lang, data_dir).stress_flags;
    if let Some(l) = voice.stress_lengths {
        t.stress_lengths = l.map(|v| v as i32);
    }
    for (slot, &a) in t.stress_amps.iter_mut().zip(&voice.stress_amps) {
        if a > 0 {
            *slot = a;
        }
    }
    if let Some(g) = crate::voices::voice_intonation(data_dir, lang) {
        t.intonation_group = g as usize;
    }
    if let Some(names) = read_tunes_line(data_dir, lang) {
        t.intonation_group = 0;
        for (slot, n) in t.tunes.iter_mut().zip(&names) {
            if let Some(k) = tunes.iter().position(|tu| &tu.name == n) {
                *slot = k;
            }
        }
    }
    t
}

fn with_dictionary_flags(mut t: LangSynth, data_dir: &Path, lang: &str) -> LangSynth {
    t.stress_flags =
        crate::dictionary::stress::StressOpts::for_lang_in(lang, data_dir).stress_flags;
    t
}

/// The generator voice for these parameters (`LoadVoice` + variant).
pub fn wvoice(voice: &VoiceParams) -> WVoice {
    let mut v = WVoice::default();
    if let Some((p1, p2)) = voice.voice_pitch {
        v.set_pitch(p1, p2);
    }
    let pcts = voice
        .formant_freq_pct
        .iter()
        .zip(&voice.formant_height_pct)
        .zip(&voice.formant_width_pct);
    for (i, ((&f, &h), &w)) in pcts.enumerate() {
        if (f, h, w) != (100, 100, 100) {
            v.set_formant(i, f, h, w, 0);
        }
    }
    if voice.echo_amp > 0 {
        let delay_ms = voice.echo_delay_samples as u128 * 1000 / 22050;
        v.echo_delay = i32::try_from(delay_ms).unwrap_or(i32::MAX);
        v.echo_amp = voice.echo_amp;
    }
    if voice.flutter > 0 {
        v.flutter = voice.flutter * 32;
    }
    v.tone_adjust = voice.tone_adjust;
    v
}

/// The translator options and generator voice a voice's files give.
fn load_voice(data_dir: &Path, params: &VoiceParams, tunes: &[Tune]) -> (LangSynth, WVoice) {
    match voicefile::load(&params.voice_files, tunes) {
        Some(l) => (with_dictionary_flags(l.tr, data_dir, &params.lang), l.voice),
        None => (lang_synth(data_dir, params, tunes), wvoice(params)),
    }
}

fn speeds_along(list: &[Ph], wpm: &mut i32, voice: &WVoice) -> Vec<Speed> {
    let mut sp = Speed::default();
    sp.set(3, *wpm, voice);
    let mut out = Vec::with_capacity(list.len());
    for p in list {
        if p.synthflags & SFLAG_EMBEDDED != 0 {
            for c in p.embedded.iter().filter(|c| c.letter == 'S') {
                let sign = match c.relative {
                    1 => 0x40,
                    -1 => 0x60,
                    _ => 0,
                };
                *wpm = apply_embedded(*wpm, sign, c.value, 2000);
                sp.set(1, *wpm, voice);
            }
        }
        out.push(sp);
    }
    out
}

/// Renders clause after clause, keeping the C engine's state between them.
pub struct Renderer<'a> {
    phdata: &'a PhonemeData,
    data_dir: std::path::PathBuf,
    base_lang: String,
    active: Option<String>,
    pending_wvoice: Option<WVoice>,
    wave_flag: bool,
    sourceix: u32,
    /// The phoneme data with the sound icons' samples after it; empty without icons.
    icon_wave_data: Vec<u8>,
    icon_clips: Vec<generate::IconClip>,
    icon_budget: IconBudget,
    voice: WVoice,
    tr: LangSynth,
    tunes: Vec<Tune>,
    wavegen: Wavegen,
    speed: Speed,
    wpm_s: i32,
    wpm_s2: i32,
    no_final_pause: bool,
    phoneme_events: u32,
    max_clause_pause: i32,
    switched: std::collections::HashMap<String, PhonemeData>,
    emitted: usize,
    globals: SynthGlobals,
    embedded: [i32; N_EMBEDDED_VALUES],
    stop_in: Option<usize>,
    pub events: Vec<RawEvent>,
}

/// The `amp` and pitches of one slot of C's static `phoneme_list`.
type Leftover = (i32, i32, i32);

/// What C keeps in file-scope statics between `espeak_Synth` calls: the slots of
/// `phoneme_list` and the wave generator. A clone shares the state; `default` starts empty.
#[derive(Clone, Default)]
pub struct SynthGlobals(std::sync::Arc<std::sync::Mutex<Carried>>);

#[derive(Clone)]
struct Carried {
    slots: Vec<Leftover>,
    wavegen: Option<Wavegen>,
    /// A voice was selected since the last call: `DoVoiceChange` queued it, and the wave
    /// generator installs it, and reports the sample rate, when the next call starts.
    voice_changed: bool,
    /// `SetParameter(espeakVOLUME)` ran (`espeak_Cancel` runs it for every parameter), which
    /// recomputes the generator's amplitude and drops the echo's share of it.
    volume_set: bool,
    /// `option_tone_flags` as the `intonation` keyword of a voice selected inside the text of a
    /// call left it; `None` when no call did since the flags were last set.
    tone_flags: Option<i32>,
    /// A `<voice>` in a call's markup replaced the translator, so C's new translator has no
    /// intonation group and the one `SetParameter(INTONATION)` set for the previous voice is gone.
    group_dropped: bool,
    /// `Generate`'s `static int sourceix`, held per engine rather than per process.
    sourceix: u32,
}

impl Default for Carried {
    fn default() -> Self {
        Carried {
            slots: Vec::new(),
            wavegen: None,
            voice_changed: true,
            volume_set: false,
            tone_flags: None,
            group_dropped: false,
            sourceix: 0,
        }
    }
}

impl std::fmt::Debug for SynthGlobals {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SynthGlobals")
    }
}

impl SynthGlobals {
    /// A copy that no longer shares state with `self`.
    pub fn snapshot(&self) -> Self {
        Self(std::sync::Arc::new(std::sync::Mutex::new(
            self.lock().clone(),
        )))
    }

    /// Sets the shared state back to what `snapshot` copied, for a call that renders again.
    pub fn restore(&self, snapshot: &Self) {
        let copy = snapshot.lock().clone();
        *self.lock() = copy;
    }

    /// A voice was selected (`espeak_SetVoiceByName` and its relatives); the next call
    /// installs it. Also true before the first call.
    pub fn mark_voice_changed(&self) {
        self.lock().voice_changed = true;
    }

    /// `espeak_Initialize` after a `Terminate`: `WavegenInit` resets part of the wave generator
    /// and the first call selects the default voice again; `phoneme_list` keeps its slots.
    pub fn reinitialize(&self) {
        let mut carried = self.lock();
        if let Some(wavegen) = carried.wavegen.as_mut() {
            wavegen.reinit();
        }
        carried.voice_changed = true;
    }

    /// `espeak_SetParameter(espeakVOLUME, ...)` or `espeak_Cancel` ran since the last call.
    pub fn mark_volume_set(&self) {
        self.lock().volume_set = true;
    }

    /// A call's markup selected a voice whose `intonation` keyword set `option_tone_flags`,
    /// which stays set for the calls after it.
    pub fn set_tone_flags(&self, flags: i32) {
        self.lock().tone_flags = Some(flags);
    }

    /// The flags a call left, without consuming them.
    pub fn tone_flags(&self) -> Option<i32> {
        self.lock().tone_flags
    }

    /// The flags a call left, handed on to whoever keeps the engine's settings.
    pub fn take_tone_flags(&self) -> Option<i32> {
        self.lock().tone_flags.take()
    }

    /// A call's markup selected a `<voice>`: C's `DoVoiceChange` gives the next call a new
    /// translator, which carries no intonation group set for the previous voice.
    pub fn drop_intonation_group(&self) {
        self.lock().group_dropped = true;
    }

    /// Whether a markup voice change since the last `SetParameter(INTONATION)` dropped the group.
    pub fn intonation_group_dropped(&self) -> bool {
        self.lock().group_dropped
    }

    /// `SetParameter(INTONATION)` set a group again, so the drop no longer applies.
    pub fn restore_intonation_group(&self) {
        self.lock().group_dropped = false;
    }

    /// Whether the next call starts with a voice change, without consuming it.
    pub fn voice_changed(&self) -> bool {
        self.lock().voice_changed
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Carried> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// C's `SetParameter(espeakINTONATION)` on the voice it was set for: the group belongs to that
/// voice's translator, and `option_tone_flags` is the one global value both `SetParameter` and
/// the voice files write.
fn apply_intonation_param(tr: &mut LangSynth, p: crate::synthesize::IntonationParam) {
    if let Some(g) = p.group {
        tr.intonation_group = g;
    }
    if let Some(f) = p.tone_flags {
        tr.option_tone_flags = f;
    }
}

impl<'a> Renderer<'a> {
    pub fn new(phdata: &'a PhonemeData, data_dir: &Path, params: &VoiceParams) -> Self {
        let tunes = parse_tunes(&phdata.intonations);
        let (mut tr, voice) = load_voice(data_dir, params, &tunes);
        if let Some(v) = params.intonation_param {
            apply_intonation_param(&mut tr, v);
        }
        let mut ev: [i32; N_EMBEDDED_VALUES] = EMBEDDED_DEFAULT;
        let rate = params.user_rate_wpm as i32;
        ev[EMBED_S] = rate;
        ev[EMBED_S2] = rate;
        ev[EMBED_P] = params.user_pitch.min(99) as i32;
        ev[EMBED_A] = params.user_volume as i32;
        ev[EMBED_R] = params.user_range.min(99) as i32;
        let mut speed = Speed::default();
        speed.set(3, rate, &voice);
        let wavegen = Wavegen::new(voice.clone(), ev, params.rand_seed);
        Renderer {
            phdata,
            data_dir: data_dir.to_path_buf(),
            base_lang: params.lang.clone(),
            active: None,
            pending_wvoice: None,
            wave_flag: false,
            sourceix: 0,
            icon_wave_data: Vec::new(),
            icon_clips: Vec::new(),
            icon_budget: IconBudget::default(),
            voice,
            tr,
            tunes,
            wavegen,
            speed,
            wpm_s: rate,
            wpm_s2: rate,
            no_final_pause: params.no_final_pause,
            phoneme_events: params.phoneme_events,
            max_clause_pause: 0,
            switched: std::collections::HashMap::new(),
            emitted: 0,
            globals: SynthGlobals::default(),
            embedded: ev,
            stop_in: None,
            events: Vec::new(),
        }
    }

    /// Continues from the state the previous call left in `globals`.
    pub fn with_globals(mut self, globals: &SynthGlobals) -> Self {
        self.globals = globals.clone();
        let (stored, voice_changed, volume_set) = {
            let mut carried = self.globals.lock();
            let flags = (
                std::mem::take(&mut carried.voice_changed),
                std::mem::take(&mut carried.volume_set),
            );
            self.sourceix = carried.sourceix;
            (carried.wavegen.take(), flags.0, flags.1)
        };
        if let Some(mut wavegen) = stored {
            wavegen.resume(self.voice.clone(), self.embedded, voice_changed, volume_set);
            self.wavegen = wavegen;
        }
        self
    }

    /// The caller's callback stops after `samples` of the next clause: the generator freezes
    /// there and nothing after the clause runs, as `SpeakNextClause(2)` leaves C.
    pub fn stop_in_next_clause(&mut self, samples: usize) {
        self.stop_in = Some(samples);
    }

    /// Hands the generator back for the next call.
    fn store_globals(self) -> Vec<RawEvent> {
        let mut carried = self.globals.lock();
        carried.wavegen = Some(self.wavegen);
        carried.sourceix = self.sourceix;
        drop(carried);
        self.events
    }

    /// `MakePhonemeList` never writes `amp` or the pitches of the two closing pauses, so they
    /// keep what the previous clause left in those slots of the static `phoneme_list`.
    fn inherit_closing_pauses(leftovers: &[Leftover], list: &mut [Ph]) {
        let n = list.len();
        for (i, p) in list.iter_mut().enumerate().skip(n.saturating_sub(2)) {
            (p.amp, p.pitch1, p.pitch2) = leftovers.get(i).copied().unwrap_or_default();
        }
    }

    fn remember_slots(leftovers: &mut Vec<Leftover>, list: &[Ph]) {
        if leftovers.len() < list.len() {
            leftovers.resize(list.len(), Leftover::default());
        }
        for (slot, p) in leftovers.iter_mut().zip(list) {
            *slot = (p.amp, p.pitch1, p.pitch2);
        }
    }

    /// Sample offsets of the word markers, in queue order.
    pub fn word_marks(&self) -> Vec<usize> {
        self.marks(MarkerKind::Word)
    }

    /// Sample offsets of the sentence markers, in queue order.
    pub fn sentence_marks(&self) -> Vec<usize> {
        self.marks(MarkerKind::Sentence)
    }

    fn marks(&self, kind: MarkerKind) -> Vec<usize> {
        self.events
            .iter()
            .filter(|e| e.marker.kind == kind)
            .map(|e| e.sample)
            .collect()
    }

    /// `TranslateClause`'s pause: an `empty` clause only makes up the
    /// previous pause, and the `last` clause, when `wordless` or with no end
    /// pause wanted, keeps just 10 ms.
    fn clause_pause(&mut self, pause: i32, empty: bool, wordless: bool, last: bool) -> i32 {
        let pause = if empty {
            let made_up = (pause - self.max_clause_pause).max(0);
            self.max_clause_pause += made_up;
            made_up
        } else {
            self.max_clause_pause = pause;
            pause
        };
        if last && (wordless || self.no_final_pause) {
            10
        } else {
            pause
        }
    }

    /// The sound-icon table (`soundicon_tab`): 16-bit clips `EMBED_I` plays by index.
    pub fn set_icons(&mut self, clips: &[Vec<i16>]) {
        self.icon_wave_data = if clips.is_empty() {
            Vec::new()
        } else {
            let samples = clips.iter().flatten().flat_map(|s| s.to_le_bytes());
            self.phdata
                .phondata
                .iter()
                .copied()
                .chain(samples)
                .collect()
        };
        let mut offset = 0;
        self.icon_clips = clips
            .iter()
            .map(|c| {
                let clip = generate::IconClip {
                    offset,
                    len: sat(c.len()),
                };
                offset += c.len() * 2;
                clip
            })
            .collect();
    }

    /// `SpeakNextClause` for a clause that ends in a voice change (`LoadVoiceVariant`,
    /// `DoVoiceChange`): the next voice is loaded before the clause reaches the generator and
    /// queued behind it, so the wavegen switches before the echo tail plays out. The next clause
    /// uses the new tables and formants; the embedded rate, pitch and volume stay.
    pub fn clause_then_voice(
        &mut self,
        clause: &ClauseCodes,
        start_sentence: bool,
        next: &VoiceParams,
    ) -> Vec<i16> {
        let loaded = load_voice(&self.data_dir, next, &self.tunes);
        self.wavegen.set_global_roughness(loaded.1.roughness);
        self.wavegen.reset_breath();
        self.pending_wvoice = Some(loaded.1.clone());
        let pcm = self.clause(clause, start_sentence);
        self.install_voice(next, loaded);
        pcm
    }

    fn install_voice(&mut self, params: &VoiceParams, (mut tr, voice): (LangSynth, WVoice)) {
        let sets_speed = voice.speed_percent != WVoice::default().speed_percent;
        self.select_table(&params.lang);
        if !tr.sets_tone_flags {
            tr.option_tone_flags = self.tr.option_tone_flags;
        }
        self.tr = tr;
        self.voice = voice;
        if sets_speed {
            self.speed.set(3, self.wpm_s, &self.voice);
        }
    }

    /// `SelectPhonemeTable(voice->phoneme_tab_ix)`: the table of `lang` serves the clauses
    /// that follow; the base language keeps the table the renderer was given.
    fn select_table(&mut self, lang: &str) {
        if lang == self.base_lang {
            self.active = None;
            return;
        }
        if !self.switched.contains_key(lang) {
            let Ok(mut pd) = PhonemeData::load(&self.data_dir) else {
                return;
            };
            if crate::translate::select_phoneme_table(&mut pd, &self.data_dir, lang).is_err() {
                return;
            }
            self.switched.insert(lang.to_string(), pd);
        }
        self.active = Some(lang.to_string());
    }

    /// `TranslateClause` to `CalcLengths`: the clause's phoneme list.  The speed its
    /// embedded commands set stays for the clauses after it.
    fn lengthed_list(
        &mut self,
        clause: &ClauseCodes,
        start_sentence: bool,
        post_pause: i32,
    ) -> phlist::Clause {
        let clause_type = clause.terminator.intonation() as usize;
        let phdata = active_table(self.phdata, &self.switched, self.active.as_deref());
        let mut c = phlist::build_list(
            &clause.codes,
            phdata,
            &self.switched,
            post_pause,
            start_sentence,
            self.tr.stress_flags,
        );
        if let Some(k) = clause.counters {
            let end = c.list.len().saturating_sub(2);
            if let Some(ph) = c.list.get_mut(end) {
                ph.source = Some(crate::translate::SourceIx {
                    ix: u32::from(k.end_ix),
                    len: 0,
                });
            }
        }
        Self::inherit_closing_pauses(&self.globals.lock().slots, &mut c.list);
        pitches::calc_pitches(&mut c.list, &self.tr, &self.tunes, clause_type, phdata);
        let speeds = speeds_along(&c.list, &mut self.wpm_s, &self.voice);
        lengths::calc_lengths(&mut c.list, &self.tr, &|i| {
            speeds.get(i).or(speeds.last()).copied().unwrap_or_default()
        });
        c
    }

    /// `SpeakNextClause` while `skipping_text`: the clause is translated and its lengths
    /// set, but nothing reaches the generator.
    pub fn unspoken_clause(&mut self, clause: &ClauseCodes, start_sentence: bool) {
        let post_pause = self.clause_pause(
            clause.terminator.pause_ms() as i32,
            false,
            false,
            clause.eof,
        );
        let list = self.lengthed_list(clause, start_sentence, post_pause).list;
        Self::remember_slots(&mut self.globals.lock().slots, &list);
    }

    fn next_clause(
        &mut self,
        clause: &ClauseCodes,
        start_sentence: bool,
        unspoken: bool,
        next: Option<&VoiceParams>,
    ) -> Vec<i16> {
        match next {
            _ if unspoken => {
                self.unspoken_clause(clause, start_sentence);
                Vec::new()
            }
            Some(voice) => self.clause_then_voice(clause, start_sentence, voice),
            None => self.clause(clause, start_sentence),
        }
    }

    pub fn clause(&mut self, clause: &ClauseCodes, start_sentence: bool) -> Vec<i16> {
        let empty = clause.codes.iter().all(|c| {
            c.marker.is_none() && (c.code == 0 || c.code == crate::phoneme::PHON_END_WORD)
        });
        let wordless = empty || !phlist::has_speech(&clause.codes);
        let post_pause = self.clause_pause(
            clause.terminator.pause_ms() as i32,
            empty,
            wordless,
            clause.eof,
        );
        let mut c = self.lengthed_list(clause, start_sentence, post_pause);
        let phdata = active_table(self.phdata, &self.switched, self.active.as_deref());
        let mut g =
            generate::Generator::new(phdata, &self.voice, &self.tr, self.speed, self.wpm_s2)
                .with_icons(&self.icon_clips)
                .with_icon_budget(&self.icon_budget)
                .with_wave_flag(self.wave_flag)
                .with_counters(clause.counters)
                .with_phoneme_events(self.phoneme_events)
                .with_sourceix(self.sourceix);
        g.generate(&mut c.list);
        self.sourceix = g.sourceix();
        Self::remember_slots(&mut self.globals.lock().slots, &c.list);
        self.speed = g.speed;
        self.wpm_s2 = g.embedded_s2_value();
        self.wave_flag = g.wave_flag();
        let base = self.emitted;
        let events = &mut self.events;
        let mut on_marker = |marker: &Marker, pos: usize| {
            events.push(RawEvent {
                marker: *marker,
                sample: base + pos,
            })
        };
        let wave_data: &[u8] = if self.icon_wave_data.is_empty() {
            &phdata.phondata
        } else {
            &self.icon_wave_data
        };
        if let Some(samples) = self.stop_in.take() {
            self.wavegen.stop_after(samples);
        }
        self.wavegen
            .run(&g.queue, &g.frames, wave_data, &mut on_marker);
        if self.wavegen.take_stopped() {
            let pcm = std::mem::take(&mut self.wavegen.out);
            self.emitted += pcm.len();
            return pcm;
        }
        if let Some(next) = self.pending_wvoice.take() {
            self.wavegen.change_voice(next);
            let marker = Marker {
                value: wavegen::SAMPLERATE,
                ..Marker::new(MarkerKind::SampleRate)
            };
            self.events.push(RawEvent {
                marker,
                sample: base + self.wavegen.out.len(),
            });
        }
        self.wavegen.finish();
        let pcm = std::mem::take(&mut self.wavegen.out);
        self.emitted += pcm.len();
        pcm
    }
}

fn active_table<'t>(
    base: &'t PhonemeData,
    tables: &'t std::collections::HashMap<String, PhonemeData>,
    active: Option<&str>,
) -> &'t PhonemeData {
    active.and_then(|lang| tables.get(lang)).unwrap_or(base)
}

/// The phoneme tables of the languages `phonSWITCH` markers name; a switched
/// word's phonemes are that table's, as C's `ph` pointers are.
fn switched_tables(
    codes: &[PhonemeCode],
    data_dir: &Path,
    own: &str,
) -> std::collections::HashMap<String, PhonemeData> {
    let mut out = std::collections::HashMap::new();
    load_switched_tables(codes, data_dir, own, &mut out);
    out
}

/// Adds to `out` the tables of the languages `codes` switch to that it lacks.
fn load_switched_tables(
    codes: &[PhonemeCode],
    data_dir: &Path,
    own: &str,
    out: &mut std::collections::HashMap<String, PhonemeData>,
) {
    for c in codes {
        let Some(crate::translate::CodeMarker::LangSwitch(lang)) = &c.marker else {
            continue;
        };
        if lang == own || out.contains_key(lang) {
            continue;
        }
        let Ok(mut pd) = PhonemeData::load(data_dir) else {
            continue;
        };
        if crate::translate::select_phoneme_table(&mut pd, data_dir, lang).is_ok() {
            out.insert(lang.clone(), pd);
        }
    }
}

/// What `render_clauses` needs besides the clauses: the voices a clause can switch to, the
/// sound icons, and the state carried between calls.
pub struct ClauseExtras<'a> {
    pub voices: &'a std::collections::HashMap<String, VoiceParams>,
    pub icons: &'a [Vec<i16>],
    /// How much of `icons` the call may still play.
    pub icon_budget: IconBudget,
    pub globals: &'a SynthGlobals,
    /// The caller's callback stopped inside clause `.0` after `.1` samples (all of the clause
    /// when `None`): later clauses are never read, as `SpeakNextClause(2)` leaves C.
    pub stop: Option<(usize, Option<usize>)>,
    /// How many leading clauses come before the start position; see
    /// [`Renderer::unspoken_clause`].
    pub unspoken: usize,
}

/// Synthesize clauses as the SSML reader ended them (C `SpeakNextClause`): each keeps its
/// terminator and end-of-text flag, and the next clause starts a sentence only when this one
/// ended one.  `sink` receives each clause's audio and whether no further clause is due; it
/// returns `true` to end the rendering there.
pub fn render_clauses(
    clauses: &[ClauseCodes],
    phdata: &PhonemeData,
    data_dir: &Path,
    params: &VoiceParams,
    extras: ClauseExtras<'_>,
    sink: &mut dyn FnMut(&[i16], bool) -> bool,
) -> Vec<RawEvent> {
    let ClauseExtras {
        voices,
        icons,
        icon_budget,
        globals,
        stop,
        unspoken,
    } = extras;
    let mut r = Renderer::new(phdata, data_dir, params).with_globals(globals);
    r.set_icons(icons);
    r.icon_budget = icon_budget;
    let all: Vec<PhonemeCode> = clauses
        .iter()
        .flat_map(|c| c.codes.iter().cloned())
        .collect();
    r.switched = switched_tables(&all, data_dir, &params.lang);
    let mut session = ClauseSession {
        r,
        start_sentence: true,
        unspoken: 0,
    };
    for (ix, c) in clauses.iter().enumerate() {
        let stopping = stop.filter(|(at, _)| *at == ix);
        if let Some((_, Some(samples))) = stopping {
            session.r.stop_in_next_clause(samples);
        }
        let pcm = session.step(c, ix < unspoken, voices);
        let last = stopping.is_some() || ix + 1 == clauses.len();
        if sink(&pcm, last) || stopping.is_some() {
            break;
        }
    }
    session.finish()
}

/// [`render_clauses`] fed one batch at a time, as C's `SpeakNextClause` runs on across
/// `espeak_Synth` calls: the renderer and the sentence start carry from each batch into the
/// next, so the batches sound as one slice of all their clauses would.
pub struct ClauseSession<'a> {
    r: Renderer<'a>,
    start_sentence: bool,
    unspoken: usize,
}

impl<'a> ClauseSession<'a> {
    pub fn new(
        phdata: &'a PhonemeData,
        data_dir: &Path,
        params: &VoiceParams,
        globals: &SynthGlobals,
        icon_budget: IconBudget,
    ) -> Self {
        let mut r = Renderer::new(phdata, data_dir, params).with_globals(globals);
        r.icon_budget = icon_budget;
        ClauseSession {
            r,
            start_sentence: true,
            unspoken: 0,
        }
    }

    /// Does not generate the next `clauses` clauses of the session, across batches; each
    /// still yields an empty chunk.
    #[must_use]
    pub fn with_unspoken(mut self, clauses: usize) -> Self {
        self.unspoken = clauses;
        self
    }

    /// Replaces the sound-icon table with `icons`, which holds every icon loaded so far.
    pub fn set_icons(&mut self, icons: &[Vec<i16>]) {
        self.r.set_icons(icons);
    }

    /// Renders `clauses`, handing `sink` each clause's audio and whether it ends the batch;
    /// `true` from `sink` stops the session there and is returned.
    pub fn render(
        &mut self,
        clauses: &[ClauseCodes],
        voices: &std::collections::HashMap<String, VoiceParams>,
        sink: &mut dyn FnMut(&[i16], bool) -> bool,
    ) -> bool {
        clauses.iter().enumerate().any(|(ix, c)| {
            let skipped = self.unspoken > 0;
            self.unspoken = self.unspoken.saturating_sub(1);
            let pcm = self.step(c, skipped, voices);
            sink(&pcm, ix + 1 == clauses.len())
        })
    }

    /// The events of the clauses rendered since the last call.
    pub fn take_events(&mut self) -> Vec<RawEvent> {
        std::mem::take(&mut self.r.events)
    }

    /// Hands the generator back for the next call and returns the events not yet taken.
    pub fn finish(self) -> Vec<RawEvent> {
        self.r.store_globals()
    }

    fn step(
        &mut self,
        c: &ClauseCodes,
        unspoken: bool,
        voices: &std::collections::HashMap<String, VoiceParams>,
    ) -> Vec<i16> {
        self.load_switched(&c.codes);
        let opens_sentence = c.counters.map_or(self.start_sentence, |k| k.new_sentence);
        let next = c.voice_after.as_ref().and_then(|id| voices.get(id));
        let pcm = self.r.next_clause(c, opens_sentence, unspoken, next);
        self.start_sentence = c.terminator.is_sentence();
        pcm
    }

    fn load_switched(&mut self, codes: &[PhonemeCode]) {
        let r = &mut self.r;
        load_switched_tables(codes, &r.data_dir, &r.base_lang, &mut r.switched);
    }
}

/// Synthesize a whole code stream; `sink` is that of [`render_clauses`].
pub fn render(
    codes: &[PhonemeCode],
    phdata: &PhonemeData,
    data_dir: &Path,
    params: &VoiceParams,
    globals: &SynthGlobals,
    sink: &mut dyn FnMut(&[i16], bool) -> bool,
) -> (Vec<usize>, Vec<usize>) {
    let clauses = phlist::split_clauses(codes);
    let mut r = Renderer::new(phdata, data_dir, params).with_globals(globals);
    r.switched = switched_tables(codes, data_dir, &params.lang);
    let mut start_sentence = true;
    for (ix, c) in clauses.iter().enumerate() {
        let pcm = r.clause(c, start_sentence);
        start_sentence = c.terminator.is_sentence();
        if sink(&pcm, ix + 1 == clauses.len()) {
            break;
        }
    }
    let marks = (r.word_marks(), r.sentence_marks());
    r.store_globals();
    marks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synthesize::Synthesizer;
    use crate::test_data;

    #[test]
    fn restoring_globals_from_themselves_returns() {
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let globals = SynthGlobals::default();
            globals.restore(&globals.clone());
            done.send(()).ok();
        });
        let wait = std::time::Duration::from_secs(5);
        assert!(finished.recv_timeout(wait).is_ok());
    }

    #[test]
    fn a_huge_relative_embedded_value_stops_at_the_limit() {
        assert_eq!(apply_embedded(i32::MAX, 0x40, 1, 2000), 2000);
        assert_eq!(apply_embedded(i32::MIN, 0x60, 1, 2000), 0);
    }

    #[test]
    fn a_huge_echo_delay_converts_to_milliseconds() {
        let delay = |echo_delay_samples| {
            wvoice(&VoiceParams {
                echo_delay_samples,
                echo_amp: 50,
                ..VoiceParams::default()
            })
            .echo_delay
        };
        let largest = if cfg!(target_pointer_width = "64") {
            i32::MAX
        } else {
            194_783_097
        };
        assert_eq!((delay(22_050 * 100), delay(usize::MAX)), (100_000, largest));
    }

    type Marks = (Vec<RawEvent>, Vec<usize>, Vec<usize>);

    fn hello_world_events(dir: &Path) -> crate::Result<Marks> {
        let tr = crate::translate::Translator::new("en", Some(dir))?;
        let mut phdata = PhonemeData::load(dir)?;
        crate::translate::select_phoneme_table(&mut phdata, dir, "en")?;
        let codes = tr.translate_to_codes("hello world")?;
        let params = VoiceParams {
            lang: "en".into(),
            data_dir: Some(dir.to_path_buf()),
            ..VoiceParams::default()
        };
        let mut r = Renderer::new(&phdata, dir, &params);
        for c in phlist::split_clauses(&codes) {
            r.clause(&c, true);
        }
        let (_, words, sentences) =
            Synthesizer::new(params).synthesize_codes_with_marks(&codes, &phdata)?;
        Ok((r.events, words, sentences))
    }

    #[test]
    fn the_source_position_carries_to_the_next_call() {
        let Some(dir) = test_data::dir() else {
            return;
        };
        let phdata = PhonemeData::load(&dir).expect("phdata");
        let params = VoiceParams {
            lang: "en".into(),
            data_dir: Some(dir.clone()),
            ..VoiceParams::default()
        };
        let globals = SynthGlobals::default();
        let mut first = Renderer::new(&phdata, &dir, &params).with_globals(&globals);
        first.sourceix = 7;
        first.store_globals();
        assert_eq!(
            Renderer::new(&phdata, &dir, &params)
                .with_globals(&globals)
                .sourceix,
            7
        );
    }

    fn session_chunks(
        synth: &Synthesizer,
        phdata: &PhonemeData,
        clauses: &[ClauseCodes],
        batch: usize,
    ) -> Vec<Vec<i16>> {
        let voices = std::collections::HashMap::new();
        let mut session = synth.clause_session(phdata).expect("data directory");
        let mut chunks = Vec::new();
        for part in clauses.chunks(batch) {
            session.render(part, &voices, &mut |pcm, _| {
                chunks.push(pcm.to_vec());
                false
            });
        }
        chunks
    }

    fn skipped_session_chunks(dir: &Path) -> crate::Result<[Vec<Vec<i16>>; 3]> {
        let tr = crate::translate::Translator::new("en", Some(dir))?;
        let mut phdata = PhonemeData::load(dir)?;
        crate::translate::select_phoneme_table(&mut phdata, dir, "en")?;
        let mut clauses = phlist::split_clauses(&tr.translate_to_codes("hello")?);
        clauses.extend(phlist::split_clauses(&tr.translate_to_codes("world")?));
        let params = VoiceParams {
            lang: "en".into(),
            data_dir: Some(dir.to_path_buf()),
            ..VoiceParams::default()
        };
        let speaking = Synthesizer::new(params.clone());
        let skipping = Synthesizer::new(params).with_unspoken(1);
        Ok([
            session_chunks(&speaking, &phdata, &clauses, 2),
            session_chunks(&skipping, &phdata, &clauses, 2),
            session_chunks(&skipping, &phdata, &clauses, 1),
        ])
    }

    #[test]
    fn a_clause_session_skips_the_unspoken_clauses_across_batches() {
        let Some([speaking, one_batch, two_batches]) = test_data::load(skipped_session_chunks)
        else {
            return;
        };
        assert!(speaking[0].len() > 1 && !speaking[1].is_empty());
        assert!(one_batch[0].is_empty() && !one_batch[1].is_empty());
        assert_eq!(two_batches, one_batch);
    }

    #[test]
    fn hello_world_queues_sentence_then_two_words() {
        let Some((events, words, sentences)) = test_data::load(hello_world_events) else {
            return;
        };
        let kinds: Vec<MarkerKind> = events.iter().map(|e| e.marker.kind).collect();
        assert_eq!(
            kinds,
            [MarkerKind::Sentence, MarkerKind::Word, MarkerKind::Word]
        );
        let samples: Vec<usize> = events.iter().map(|e| e.sample).collect();
        assert_eq!(samples[0], 0);
        assert_eq!(&samples[1..], words.as_slice());
        assert!(sentences.is_empty());
    }
}
