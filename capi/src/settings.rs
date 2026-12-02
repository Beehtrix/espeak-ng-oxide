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
        }
    }

    /// `espeak_ng_SetPhonemeEvents`: `ipa` only counts when `enable` is set.
    pub fn set_phoneme_events(&mut self, enable: bool, ipa: bool) {
        self.phoneme_events = if enable { PHONEME_EVENTS | (u32::from(ipa) * PHONEME_IPA) } else { 0 };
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
        matches!(index, PARAM_RATE..=PARAM_RANGE | PARAM_WORDGAP | PARAM_INTONATION | PARAM_SSML_BREAK)
    }

    pub fn build_engine(&self) -> espeak_ng::Result<EspeakNg> {
        let mut engine = EspeakNg::with_data_dir(&self.voice, &self.data_dir)?;
        engine.set_globals(process_globals());
        let p = &self.params;
        engine.set_parameter(Parameter::Rate, p[PARAM_RATE]);
        engine.set_parameter(Parameter::Volume, p[PARAM_VOLUME]);
        engine.set_parameter(Parameter::Pitch, p[PARAM_PITCH]);
        engine.set_parameter(Parameter::Range, p[PARAM_RANGE]);
        engine.set_parameter(Parameter::Capitals, p[PARAM_CAPITALS]);
        engine.set_parameter(Parameter::WordGap, p[PARAM_WORDGAP]);
        engine.set_parameter(Parameter::SsmlBreak, p[PARAM_SSML_BREAK]);
        // C's Initialize does not call SetParameter(espeakINTONATION); the default
        // 0 would clear a voice file's option_tone_flags.  Only an explicit value
        // (anything other than the param default) is applied, as C does when the
        // caller sets it.
        if p[PARAM_INTONATION] != PARAM_DEFAULTS[PARAM_INTONATION] {
            engine.set_parameter(Parameter::Intonation, p[PARAM_INTONATION]);
        }
        engine.set_punctuation_list(self.punct_chars());
        engine.set_voice_pitch(self.voice_file.as_ref().and_then(|v| v.pitch));
        engine.set_voice_file(self.voice_file.clone());
        engine.set_phoneme_events(self.phoneme_events & PHONEME_EVENTS != 0, self.phoneme_events & PHONEME_IPA != 0);
        Ok(engine)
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
    fn default_intonation_is_not_forced_onto_the_engine() {
        let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("espeak-ng-data");
        if !data.join("en_dict").exists() {
            return;
        }
        let s = Settings::new(data);
        let engine = s.build_engine().expect("engine");
        // Default param 0 must not call SetParameter: get returns 0 with no override stored.
        assert_eq!(engine.get_parameter(Parameter::Intonation), 0);
    }

    #[test]
    fn build_engine_applies_intonation_like_c() {
        let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("espeak-ng-data");
        if !data.join("en_dict").exists() {
            return;
        }
        let mut s = Settings::new(data);
        assert!(s.set_param(PARAM_INTONATION, 2, false));
        let engine = s.build_engine().expect("engine");
        assert_eq!(engine.get_parameter(Parameter::Intonation), 2);
    }

    /// Sample-count deltas vs an unset intonation, from espeak-ng 1.52.0 with
    /// `espeak_ng_SetRandSeed(1)`, voice `en`, text below.  Absolute PCM still
    /// differs from C; the deltas match.
    #[test]
    fn intonation_values_match_c_sample_deltas() {
        const TEXT: &str = "Hello world. How are you today?";
        // C: default 41509, tone1 41748 (+239), tone2 41659 (+150).
        const C_DELTA_1: isize = 239;
        const C_DELTA_2: isize = 150;

        let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("espeak-ng-data");
        if !data.join("en_dict").exists() {
            return;
        }

        let samples = |tone: Option<i32>| -> usize {
            let mut s = Settings::new(data.clone());
            s.voice = "en".into();
            if let Some(t) = tone {
                assert!(s.set_param(PARAM_INTONATION, t, false));
            }
            let mut engine = s.build_engine().expect("engine");
            engine.set_rand_seed(1);
            engine.globals().restore(&espeak_ng::synthesize::cgen::SynthGlobals::default());
            engine.synth(TEXT).expect("synth").0.len()
        };

        let base = samples(None) as isize;
        let t1 = samples(Some(1)) as isize;
        let t2 = samples(Some(2)) as isize;
        assert_ne!(t1, t2, "intonation 1 and 2 must change the audio");
        assert_eq!(t1 - base, C_DELTA_1, "intonation=1 delta vs C");
        assert_eq!(t2 - base, C_DELTA_2, "intonation=2 delta vs C");
    }
}
