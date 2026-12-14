//! Plain-data session settings and the pure mapping from them to an engine.

use std::path::PathBuf;
use std::sync::OnceLock;

use espeak_ng::synthesize::cgen::SynthGlobals;
use espeak_ng::voices::VoiceEntry;
use espeak_ng::{EspeakNg, Parameter};

use crate::types::{N_SPEECH_PARAM, PARAM_DEFAULTS};

/// C's `phoneme_list` and wave generator are process-wide statics that survive
/// `espeak_Initialize` and `espeak_Terminate`, so every engine built for a call shares them.
pub fn process_globals() -> SynthGlobals {
    static GLOBALS: OnceLock<SynthGlobals> = OnceLock::new();
    GLOBALS.get_or_init(SynthGlobals::default).clone()
}

pub const PARAM_RATE: usize = 1;
pub const PARAM_VOLUME: usize = 2;
pub const PARAM_PITCH: usize = 3;
pub const PARAM_RANGE: usize = 4;
pub const PARAM_PUNCTUATION: usize = 5;
pub const PARAM_CAPITALS: usize = 6;
pub const PARAM_WORDGAP: usize = 7;
pub const PARAM_INTONATION: usize = 9;
pub const PARAM_SSML_BREAK: usize = 10;

#[derive(Clone)]
pub struct Settings {
    pub data_dir: PathBuf,
    pub voice: String,
    pub voice_file: Option<VoiceEntry>,
    /// What `espeak_GetCurrentVoice` reports once a voice has been selected.
    pub current: Option<VoiceEntry>,
    pub params: [i32; N_SPEECH_PARAM],
    pub punct_list: Vec<char>,
    /// C's `option_phoneme_events`: bit 0 reports phoneme events, bit 1 names them in IPA.
    pub phoneme_events: u32,
    /// What `espeak_SetParameter(espeakINTONATION)` and the voices selected since left in C;
    /// `None` until the first call or a voice with an `intonation` keyword.
    pub intonation: Option<Intonation>,
    /// Bumped on every write that can change `intonation`, so a call can tell whether a
    /// callback set the flags while it delivered audio (the later write, which wins).
    pub intonation_seq: u64,
    /// C's `option_phoneme_input`: the last synthesis call's `espeakPHONEMES` flag.
    pub phoneme_input: bool,
}

/// What the engine must replay to reach C's state after `espeak_SetParameter(espeakINTONATION)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Intonation {
    /// The current voice's group: the last value with a non-zero low byte since the voice was
    /// selected.
    pub group: Option<usize>,
    /// C's `option_tone_flags`: the last value `espeak_SetParameter` set or the last `intonation`
    /// keyword a voice file gave, whichever came later.
    pub tone_flags: i32,
}

pub const PHONEME_EVENTS: u32 = 1;
pub const PHONEME_IPA: u32 = 2;

impl Settings {
    pub fn new(data_dir: PathBuf) -> Self {
        Settings {
            data_dir,
            voice: "en".to_string(),
            voice_file: None,
            current: None,
            params: PARAM_DEFAULTS,
            punct_list: Vec::new(),
            phoneme_events: 0,
            intonation: None,
            intonation_seq: 0,
            phoneme_input: false,
        }
    }

    /// `espeak_ng_SetPhonemeEvents`: `ipa` only counts when `enable` is set.
    pub fn set_phoneme_events(&mut self, enable: bool, ipa: bool) {
        self.phoneme_events = if enable {
            PHONEME_EVENTS | (u32::from(ipa) * PHONEME_IPA)
        } else {
            0
        };
    }

    /// `espeak_Initialize`'s `options`: either bit turns the events on.
    pub fn set_initialize_options(&mut self, options: i32) {
        self.phoneme_events = options as u32 & (PHONEME_EVENTS | PHONEME_IPA);
    }

    /// C's `SetParameter`: absolute values are stored unclamped; a relative
    /// value for the first five parameters is a percentage of the default.
    /// Returns false for the parameters C reports as `EINVAL`.
    pub fn set_param(&mut self, index: usize, value: i32, relative: bool) -> bool {
        let new_value = match (relative, index < 5) {
            (true, true) => {
                let d = PARAM_DEFAULTS[index];
                d.saturating_add(d.saturating_mul(value) / 100)
            }
            _ => value,
        };
        self.params[index] = new_value;
        if index == PARAM_INTONATION {
            self.intonation_seq = self.intonation_seq.wrapping_add(1);
            let group = match new_value & 0xff {
                0 => self.intonation.and_then(|i| i.group),
                low => Some(low as usize),
            };
            self.intonation = Some(Intonation {
                group,
                tone_flags: new_value,
            });
        }
        matches!(
            index,
            PARAM_RATE..=PARAM_RANGE | PARAM_WORDGAP | PARAM_INTONATION | PARAM_SSML_BREAK
        )
    }

    /// A voice (`voice` and `voice_file` already name it) was selected: C's new translator drops
    /// the intonation group, and an `intonation` keyword in the voice's files overwrites
    /// `option_tone_flags`.  False when the data directory is gone, so the voice's files cannot
    /// be read; C's voice selection fails then too.
    pub fn voice_changed(&mut self) -> bool {
        let keyword = match EspeakNg::with_data_dir(&self.voice, &self.data_dir) {
            Ok(mut engine) => {
                engine.set_voice_file(self.voice_file.clone());
                engine.voice_tone_flags()
            }
            Err(_) => return false,
        };
        match (&mut self.intonation, keyword) {
            (Some(i), keyword) => {
                i.group = None;
                if let Some(flags) = keyword {
                    i.tone_flags = flags;
                }
            }
            (None, Some(tone_flags)) => {
                self.intonation = Some(Intonation {
                    group: None,
                    tone_flags,
                })
            }
            (None, None) => {}
        }
        self.intonation_seq = self.intonation_seq.wrapping_add(1);
        true
    }

    /// A `<voice>` selected inside the text took C's new translator, which has no intonation
    /// group; `option_tone_flags` stays.
    pub fn clear_intonation_group(&mut self) {
        if let Some(i) = &mut self.intonation {
            i.group = None;
        }
    }

    /// A voice selected inside the text loaded an `intonation` keyword: it replaces C's
    /// `option_tone_flags` and leaves the group.
    pub fn set_tone_flags(&mut self, tone_flags: i32) {
        let group = self.intonation.and_then(|i| i.group);
        self.intonation = Some(Intonation { group, tone_flags });
    }

    /// Builds an engine from these settings.
    ///
    /// Side effect: it clears the tone flags in the process-wide synthesis state.
    pub fn build_engine(&self) -> espeak_ng::Result<EspeakNg> {
        let mut engine = EspeakNg::with_data_dir(&self.voice, &self.data_dir)?;
        engine.set_voice_file(self.voice_file.clone());
        // Take the shared state first: `set_parameter` and `set_intonation_state` clear the
        // `group_dropped` marker a `<voice>` left, and a later `set_globals` would put it back.
        engine.set_globals(process_globals());
        if let Some(i) = self.intonation {
            engine.set_parameter(Parameter::Intonation, self.params[PARAM_INTONATION]);
            engine.set_intonation_state(i.group, i.tone_flags);
        }
        // `Settings` carries the flags a call's markup left, so the engine's copy in the shared
        // state must not shadow what `espeak_SetParameter` or a voice selection sets later.
        process_globals().take_tone_flags();
        self.set_speech_params(&mut engine);
        engine.set_punctuation_list(self.punct_chars());
        engine.set_voice_pitch(self.voice_file.as_ref().and_then(|v| v.pitch));
        engine.set_phoneme_events(
            self.phoneme_events & PHONEME_EVENTS != 0,
            self.phoneme_events & PHONEME_IPA != 0,
        );
        Ok(engine)
    }

    fn set_speech_params(&self, engine: &mut EspeakNg) {
        let p = &self.params;
        engine.set_parameter(Parameter::Rate, p[PARAM_RATE]);
        engine.set_parameter(Parameter::Volume, p[PARAM_VOLUME]);
        engine.set_parameter(Parameter::Pitch, p[PARAM_PITCH]);
        engine.set_parameter(Parameter::Range, p[PARAM_RANGE]);
        engine.set_parameter(Parameter::Capitals, p[PARAM_CAPITALS]);
        engine.set_parameter(Parameter::WordGap, p[PARAM_WORDGAP]);
        engine.set_parameter(Parameter::SsmlBreak, p[PARAM_SSML_BREAK]);
    }

    fn punct_chars(&self) -> Option<Vec<char>> {
        match self.params[PARAM_PUNCTUATION] {
            1 => Some(Vec::new()),
            2 if !self.punct_list.is_empty() => Some(self.punct_list.clone()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::{MarkupReport, Rendered};
    use crate::repo_data;

    /// The repository data directory, or `None` when it is absent.
    ///
    /// # Panics
    /// Panics when the path exists but is not a directory.
    fn data_dir() -> Option<PathBuf> {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("espeak-ng-data");
        repo_data::load_from(&dir, |d| Ok::<_, String>(d.to_path_buf()))
    }

    /// Serializes with the C API tests: `build_engine` writes the process-wide synthesis state.
    fn turn() -> std::sync::MutexGuard<'static, ()> {
        crate::panic_tests::TURN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn markup(switched: Vec<bool>) -> Rendered {
        Rendered {
            clauses: Vec::new(),
            markup: Some(MarkupReport {
                lines: Vec::new(),
                uri_calls: Vec::new(),
                replaced: Vec::new(),
                tone_flags: None,
                clause_tone_flags: vec![None; switched.len()],
                voice_switched: switched.iter().any(|&s| s),
                clause_voice_switched: switched,
            }),
        }
    }

    /// C's new translator after a `<voice>` has no intonation group, even when the voice file
    /// has no `intonation` keyword; `option_tone_flags` stays what it was.
    #[test]
    fn a_voice_in_the_text_drops_the_intonation_group() {
        let mut s = Settings::new(PathBuf::from("."));
        assert!(s.set_param(PARAM_INTONATION, 1, false));
        assert_eq!(s.intonation.expect("set").group, Some(1));
        crate::ops::keep_tone_flags(&mut s, &markup(vec![true]));
        let state = s.intonation.expect("still set");
        assert_eq!(state.group, None);
        assert_eq!(state.tone_flags, 1);
    }

    /// A voice in a clause the stop came before is not read, so the group stays.
    #[test]
    fn a_voice_after_the_stopped_clause_keeps_the_group() {
        let mut s = Settings::new(PathBuf::from("."));
        assert!(s.set_param(PARAM_INTONATION, 1, false));
        crate::ops::keep_tone_flags_through(&mut s, &markup(vec![false, true]), 0);
        assert_eq!(s.intonation.expect("set").group, Some(1));
    }

    #[test]
    fn relative_rate_is_percent_of_default() {
        let mut s = Settings::new(PathBuf::from("."));
        assert!(s.set_param(PARAM_RATE, 7, true));
        assert_eq!(s.params[PARAM_RATE], 187);
    }

    #[test]
    fn ipa_alone_enables_events_only_through_initialize() {
        let mut s = Settings::new(PathBuf::from("."));
        s.set_initialize_options(2);
        assert_eq!(s.phoneme_events, PHONEME_IPA);
        s.set_phoneme_events(false, true);
        assert_eq!(s.phoneme_events, 0);
        s.set_phoneme_events(true, true);
        assert_eq!(s.phoneme_events, PHONEME_EVENTS | PHONEME_IPA);
    }

    #[test]
    fn punctuation_reports_einval_but_stores() {
        let mut s = Settings::new(PathBuf::from("."));
        assert!(!s.set_param(PARAM_PUNCTUATION, 1, false));
        assert_eq!(s.params[PARAM_PUNCTUATION], 1);
    }

    #[test]
    fn build_engine_applies_intonation_like_c() {
        let Some(data) = data_dir() else {
            return;
        };
        let _turn = turn();
        let mut s = Settings::new(data);
        assert!(s.set_param(PARAM_INTONATION, 2, false));
        let engine = s.build_engine().expect("engine");
        assert_eq!(engine.get_parameter(Parameter::Intonation), 2);
        assert!(!engine.synth("Hello world.").expect("synth").0.is_empty());
    }

    /// C: `espeak_SetParameter(espeakINTONATION, 256)`, a `<voice xml:lang="pl">` (which has
    /// `intonation 2`) and `espeak_GetParameter(espeakINTONATION, 1)` give 256.
    #[test]
    fn voice_keyword_does_not_change_the_parameter_value() {
        let Some(data) = data_dir() else {
            return;
        };
        let _turn = turn();
        let mut s = Settings::new(data);
        assert!(s.set_param(PARAM_INTONATION, 256, false));
        s.set_tone_flags(2);
        let engine = s.build_engine().expect("engine");
        assert_eq!(engine.get_parameter(Parameter::Intonation), 256);
        assert!(!engine.synth("Hello world.").expect("synth").0.is_empty());
    }

    enum Op {
        Voice(&'static str),
        Intonation(i32),
        /// An `espeak_Synth` of SSML, whose audio is dropped.
        Markup(&'static str),
        /// `espeak_ng_SetVoiceByFile` with an English voice file that has `intonation 2`.
        File,
    }

    /// Removes the temporary voice file even when an assertion panics mid-test.
    struct TempVoiceFile(PathBuf);

    impl Drop for TempVoiceFile {
        fn drop(&mut self) {
            match std::fs::remove_file(&self.0) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => eprintln!("could not remove {}: {e}", self.0.display()),
            }
        }
    }

    /// Sample counts from espeak-ng 1.52.0 through its C API, with `espeak_ng_SetRandSeed(1)`,
    /// no `espeakENDPAUSE` and a fresh process per row.  Each engine gets its own fresh state: the process-wide
    /// one is shared with the other tests running at the same time.
    #[test]
    fn intonation_calls_and_voice_changes_match_c() {
        const HELLO: &str = "Hello world. How are you today?";
        const ELEPHANT: &str = "The elephant was enormous!";
        const CAPS: &str = "This is VERY IMPORTANT news for everyone here.";
        const PL: &str = "<voice xml:lang=\"pl\">tak</voice>";
        use Op::{File as F, Intonation as I, Markup as M, Voice as V};

        let Some(data) = data_dir() else {
            return;
        };
        let _turn = turn();
        let voice_file = TempVoiceFile(std::env::temp_dir().join(format!(
            "espeak_oxide_capi_intonation_{}",
            std::process::id()
        )));
        std::fs::write(&voice_file.0, "name test\nlanguage en\nintonation 2\n")
            .expect("write the voice file");
        let samples = |ops: &[Op], text: &str| -> usize {
            let globals = SynthGlobals::default();
            let mut s = Settings::new(data.clone());
            for op in ops {
                match op {
                    Op::Voice(v) => assert!(crate::ops::select_voice(&mut s, v), "{v}"),
                    Op::Intonation(v) => assert!(s.set_param(PARAM_INTONATION, *v, false)),
                    Op::Markup(text) => {
                        let mut engine = s.build_engine().expect("engine");
                        engine.set_globals(globals.clone());
                        engine.set_rand_seed(1);
                        engine.set_no_final_pause(true);
                        engine.set_markup(true);
                        let done = engine.synth_markup_clauses(text, None).expect("markup");
                        // A `<voice>` in the text drops the intonation group, as C's new
                        // translator does; its `intonation` keyword then replaces the flags.
                        if done.voice_switched {
                            s.clear_intonation_group();
                        }
                        if let Some(flags) = done.tone_flags {
                            s.set_tone_flags(flags);
                        }
                    }
                    Op::File => {
                        assert!(
                            crate::ops::select_voice_file(&mut s, voice_file.0.as_path()),
                            "the voice file loads"
                        );
                    }
                }
            }
            let mut engine = s.build_engine().expect("engine");
            engine.set_globals(globals);
            engine.set_rand_seed(1);
            engine.set_no_final_pause(true);
            engine.synth(text).expect("synth").0.len()
        };
        let rows: &[(&[Op], &str, usize)] = &[
            (&[V("en")], HELLO, 41509),
            (&[V("en"), I(1)], HELLO, 41748),
            (&[V("en"), I(2)], HELLO, 41659),
            (&[V("en"), I(2), I(0x100)], HELLO, 41659),
            (&[V("en"), I(0x202), I(0)], HELLO, 41659),
            (&[V("en"), I(3), V("de")], HELLO, 48325),
            (&[V("en"), I(1), V("en+m5")], HELLO, 41659),
            (&[V("en"), I(0x200), V("en+m5")], HELLO, 41659),
            // `robosoft2` sets `intonation -25`, whose tone flags an explicit 0 clears.
            (&[V("en+robosoft2")], ELEPHANT, 25156),
            (&[V("en+robosoft2"), I(0)], ELEPHANT, 25564),
            (&[V("en"), I(0x100)], CAPS, 58502),
            (&[V("en"), I(0x100), V("en+m5")], CAPS, 55377),
            // The flags `en+m5` loaded stay when `de`, which has no `intonation`, is selected next.
            (&[V("en"), I(0x100), V("en+m5"), V("de")], CAPS, 63044),
            // A voice's own `intonation` reaches translation and outlives the voice.
            (&[V("en+robosoft2")], CAPS, 48988),
            (&[V("en+robosoft2"), V("en")], CAPS, 58535),
            (&[V("en+robosoft2"), V("de")], CAPS, 64785),
            (&[V("en+robosoft2"), I(0)], CAPS, 47041),
            (&[V("en"), I(0), V("en+robosoft2")], CAPS, 48988),
            // A voice file is a voice selection: it drops the group and overwrites the flags.
            (&[V("en"), I(3), F], HELLO, 41659),
            (&[V("en"), I(0x100), F], CAPS, 55377),
            (&[V("en"), I(0x100)], "a BIG time fun", 22548),
            (&[V("en"), I(0x100)], "a big-TIME fun", 22041),
            (&[V("en"), I(0x100)], "Read VIII and XIV now.", 47497),
            // An `intonation` keyword a `<voice>` loaded outlives the call (`pl` has `intonation 2`).
            (&[V("en"), I(0x100), M(PL)], CAPS, 55480),
            (
                &[V("en"), I(0x100), M("<voice name=\"de\">tak</voice>")],
                CAPS,
                58504,
            ),
            (&[V("en"), I(0x100), M(PL), I(0)], CAPS, 55480),
            // The base voice is loaded again when the markup leaves `<voice>`, and its keyword wins.
            (&[V("en+robosoft2"), M(PL)], CAPS, 48988),
            (
                &[V("en+robosoft2"), M("<voice xml:lang=\"de\">tak</voice>")],
                CAPS,
                48988,
            ),
        ];
        let got: Vec<usize> = rows
            .iter()
            .map(|(ops, text, _)| samples(ops, text))
            .collect();
        for ((ops, text, want), got) in rows.iter().zip(got) {
            assert_eq!(got, *want, "{text:?} after {} ops", ops.len());
        }
    }
}
