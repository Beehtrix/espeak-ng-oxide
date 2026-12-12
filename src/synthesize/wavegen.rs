//! Harmonic additive waveform synthesizer — port of `wavegen.c`.
//!
//! Implements [`wavegen_segment`] (single inter-frame transition) and
//! [`synthesize_frames`] (full [`SpectSeq`] → raw `i32` samples).
//!
//! [`SpectSeq`]: super::phondata::SpectSeq
//!
//! # Algorithm
//!
//! Additive harmonic synthesis, mirroring `Wavegen` and `PeaksToHarmspect`:
//!
//! - Per frame pair, formant peaks (`ffreq`, `fheight`, `fwidth`) build a
//!   harmonic table `htab`, rebuilt every `STEPSIZE` (64) samples while
//!   interpolating the first frame to the second.
//! - Each sample sums `sin_tab[h·waveph >> 5] * htab[h]` over the harmonics.
//! - The glottal oscillator `wavephase` starts at `i32::MAX` and gains
//!   `phaseinc` per sample; `waveph = (wavephase >> 16) as u16`.
//! - Unvoiced phonemes use white noise instead of, or mixed with, the harmonics.
//!
//! C reference: `wavegen.c` (`Wavegen`, `SetSynth`, `PeaksToHarmspect`, `WavegenInit`).

use super::phondata::SpectFrame;
use super::VoiceParams;
use crate::cast::{sat, wrap_i32, wrap_u16};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Maximum harmonic count.  C uses 400 but we cap at 200 for speed.
pub const MAX_HARMONIC: usize = 200;

/// Harmonics below this index are interpolated between STEPSIZE steps.
const N_LOWHARM: usize = 30;

/// Coefficient update interval (samples).  Matches espeak-ng's `STEPSIZE`.
pub const STEPSIZE: usize = 64;

/// Phase increment factor.  C: `0x8000000 / samplerate`.
/// For 22050 Hz: 134217728 / 22050 = 6088 (approx).
const PHASE_INC_FACTOR: i32 = 6088;

// ---------------------------------------------------------------------------
// sin_tab — copied verbatim from sintab.h (2048 entries)
// ---------------------------------------------------------------------------

include!("sintab_data.rs");

// ---------------------------------------------------------------------------
// Peak-shape lookup tables
// ---------------------------------------------------------------------------

/// Peak shape table 2 (used by espeak-ng by default).
/// Source: wavegen.c `pk_shape2[257]`.
pub(crate) static PK_SHAPE2: [u8; 257] = [
    255, 254, 254, 254, 254, 254, 254, 254, 254, 254, 253, 253, 253, 253, 252, 252, 252, 251, 251,
    251, 250, 250, 249, 249, 248, 248, 247, 247, 246, 245, 245, 244, 243, 243, 242, 241, 239, 237,
    235, 233, 231, 229, 227, 225, 223, 221, 218, 216, 213, 211, 208, 205, 203, 200, 197, 194, 191,
    187, 184, 181, 178, 174, 171, 167, 163, 160, 156, 152, 148, 144, 140, 136, 132, 127, 123, 119,
    114, 110, 105, 100, 96, 94, 91, 88, 86, 83, 81, 78, 76, 74, 71, 69, 66, 64, 62, 60, 57, 55, 53,
    51, 49, 47, 44, 42, 40, 38, 36, 34, 32, 30, 29, 27, 25, 23, 21, 19, 18, 16, 14, 12, 11, 9, 7,
    6, 4, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0,
];

/// Wavemult window — Hanning window for HF peak synthesis.
/// Preset for 22050 Hz sample rate; 128 entries (N_WAVEMULT=128).
/// Mirrors `wavemult[N_WAVEMULT]` in wavegen.c.
pub(crate) static WAVEMULT: [u8; 128] = [
    0, 0, 0, 2, 3, 5, 8, 11, 14, 18, 22, 27, 32, 37, 43, 49, 55, 62, 69, 76, 83, 90, 98, 105, 113,
    121, 128, 136, 144, 152, 159, 166, 174, 181, 188, 194, 201, 207, 213, 218, 224, 228, 233, 237,
    240, 244, 246, 249, 251, 252, 253, 253, 253, 253, 252, 251, 249, 246, 244, 240, 237, 233, 228,
    224, 218, 213, 207, 201, 194, 188, 181, 174, 166, 159, 152, 144, 136, 128, 121, 113, 105, 98,
    90, 83, 76, 69, 62, 55, 49, 43, 37, 32, 27, 22, 18, 14, 11, 8, 5, 3, 2, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

/// Compute wavemult_max for 22050 Hz rate.
/// C: wavemult_max = (samplerate * wavemult_fact) / (256 * 50); wavemult_fact = 60.
const WAVEMULT_MAX: usize = (22050 * 60) / (256 * 50); // = 103

/// Wavemult offset (center of window): wavemult_offset = wavemult_max / 2.
const WAVEMULT_OFFSET: i32 = (22050 * 60) / (256 * 50) / 2; // = 51

// ---------------------------------------------------------------------------
// Voice scale factors (default voice)
// ---------------------------------------------------------------------------

/// Default voice frequency scaling per formant (C: `voice.freq[i]`).
/// 256 = unity scaling.
const VOICE_FREQ: [i32; 9] = [256, 256, 256, 256, 256, 256, 256, 256, 256];

/// Default voice height (amplitude) scaling per formant.
/// From voices.c: default_heights = {130,128,120,116,100,100,128,128,128}, ×2 = {260,256,240,232,200,200,256,256,256}
/// HOWEVER: C's actual amplitude formula targets z1 ~ 25000 (no AGC needed).
/// With voice->height[pk]*2 the htab values are too large by ~(256/64)^2=16.
/// Verified empirically by matching C's output RMS. We use voice->height/4.
const VOICE_HEIGHT: [i64; 9] = [65, 64, 60, 58, 50, 50, 64, 64, 64]; // ÷4 of the ×2 values

/// Default voice width scaling per formant.
/// From voices.c: default_widths = {48,40,40,40,40,40,0,0,0}, ×2 = {96,80,80,80,80,80,0,0,0}
const VOICE_WIDTH: [i64; 9] = [96, 80, 80, 80, 80, 80, 80, 80, 80];

/// Number of formant peaks used for harmonic computation (n_harmonic_peaks).
const N_HARMONIC_PEAKS: usize = 5;

// ---------------------------------------------------------------------------
// Peak struct (mirrors wavegen_peaks_t)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default)]
struct Peak {
    freq: i64,   // Hz << 16 (fixed point)
    height: i64, // amplitude (scaled)
    left: i64,   // left bandwidth
    right: i64,  // right bandwidth (= left for f3-f5)
}

/// Apply a `+variant`'s per-formant frequency/height/width scaling
/// (`voice.freq[i]` / `voice.height[i]` / `voice.width[i]`, percent) to a frame.
/// Returns a scaled clone; F0–F6 only (the fixed high peaks F7/F8 are added later
/// in `frame_to_peaks`).  A scale of 100 is exact integer identity, so the
/// default path can skip this call entirely.
fn scale_frame_formants(fr: &SpectFrame, voice: &VoiceParams) -> SpectFrame {
    let scale_u8 = |v: u8, pct: i32| sat::<i32, u8>(i32::from(v) * pct / 100);
    let mut out = fr.clone();
    // Frequency (ffreq[0..7]).
    for ((slot, &f), &pct) in out
        .ffreq
        .iter_mut()
        .zip(&fr.ffreq)
        .zip(&voice.formant_freq_pct)
    {
        *slot = sat::<i32, i16>(i32::from(f) * pct / 100).max(0);
    }
    // Height / amplitude (fheight[0..8]; F7 has no variant entry → unity).
    for (i, (slot, &h)) in out.fheight.iter_mut().zip(&fr.fheight).enumerate() {
        let pct = voice.formant_height_pct.get(i).copied().unwrap_or(100);
        *slot = scale_u8(h, pct);
    }
    // Width / bandwidth (fwidth[0..6], fright[0..3]).
    for ((slot, &w), &pct) in out
        .fwidth
        .iter_mut()
        .zip(&fr.fwidth)
        .zip(&voice.formant_width_pct)
    {
        *slot = scale_u8(w, pct);
    }
    for ((slot, &w), &pct) in out
        .fright
        .iter_mut()
        .zip(&fr.fright)
        .zip(&voice.formant_width_pct)
    {
        *slot = scale_u8(w, pct);
    }
    out
}

/// Convert a `SpectFrame` to a peak array using the default voice scaling.
///
/// Mirrors the `SetSynth()` initialisation in wavegen.c.
fn frame_to_peaks(fr: &SpectFrame) -> [Peak; 9] {
    let mut peaks = [Peak::default(); 9];
    // C runs `for (ix = 0; ix < 8; ix++)`: frequencies for peaks 0 to 6 come from
    // the frame but heights run to peak 7, fixed at 7800 Hz below. Stopping at 6
    // silences it and costs ~10 dB above 5 kHz.
    for (ix, peak) in peaks.iter_mut().enumerate().take(8) {
        if let (Some(&f), Some(&vf)) = (fr.ffreq.get(ix), VOICE_FREQ.get(ix)) {
            peak.freq = (f as i64 * vf as i64) << 8;
        }
        if let (Some(&h), Some(&vh)) = (fr.fheight.get(ix), VOICE_HEIGHT.get(ix)) {
            peak.height = (h as i64 * vh) << 6;
        }
        if let (Some(&w), Some(&vw)) = (fr.fwidth.get(ix), VOICE_WIDTH.get(ix)) {
            let width = (w as i64 * vw) << 10;
            peak.left = width;
            peak.right = fr.fright.get(ix).map_or(width, |&r| (r as i64 * vw) << 10);
        }
    }
    // Peaks 7 and 8 sit at fixed frequencies (C's `SetSynth` hardcodes them).
    // Peak 8's height is never assigned by C either, so it stays silent.
    peaks[7].freq = 7800_i64 << 16;
    peaks[8].freq = 9000_i64 << 16;
    peaks
}

/// Interpolate two peak arrays by factor t ∈ [0, 1].
fn interpolate_peaks(p1: &[Peak; 9], p2: &[Peak; 9], t: f64) -> [Peak; 9] {
    let mut out = [Peak::default(); 9];
    let lerp = |a: i64, b: i64| sat::<f64, i64>(a as f64 + (b - a) as f64 * t);
    for ((o, a), b) in out.iter_mut().zip(p1).zip(p2) {
        o.freq = lerp(a.freq, b.freq);
        o.height = lerp(a.height, b.height);
        o.left = lerp(a.left, b.left);
        o.right = lerp(a.right, b.right);
    }
    out
}

// ---------------------------------------------------------------------------
// PeaksToHarmspect — compute harmonic amplitude table
// ---------------------------------------------------------------------------

/// Compute the harmonic amplitude table from formant peaks.
///
/// `pitch_hz16` — fundamental frequency in Hz << 16 (fixed-point).
/// Returns the highest non-zero harmonic index.
///
/// Mirrors `PeaksToHarmspect()` from wavegen.c.
fn peaks_to_harmspect(
    peaks: &[Peak; 9],
    pitch_hz16: i64,
    htab: &mut [i32; MAX_HARMONIC],
    tone_adjust: &[u8; N_TONE_ADJUST],
) -> usize {
    // Zero out the table first
    htab.fill(0);

    if pitch_hz16 <= 0 {
        return 0;
    }

    // Compute hmax: highest harmonic within 95% of Nyquist (22050 Hz)
    let nyquist_limit = (22050_i64 * 19 / 40) << 16; // 95% of Nyquist in Hz<<16
    let hmax_samplerate: usize = sat(nyquist_limit / pitch_hz16);
    let hmax = {
        // From the highest peak frequency + its width (N_HARMONIC_PEAKS = wvoice->n_harmonic_peaks)
        let top_peak = &peaks[N_HARMONIC_PEAKS];
        let top_freq = top_peak.freq + top_peak.right;
        let hmax_peak = if pitch_hz16 > 0 {
            sat(top_freq / pitch_hz16)
        } else {
            0
        };
        hmax_peak.min(hmax_samplerate).min(MAX_HARMONIC - 1)
    };

    // ── Phase 1: Sum formant peak contributions (WITHOUT >>15 — applied later) ──
    // Mirrors: htab[h++] += pk_shape[...] * p->height;  (C does NOT shift here)
    for p in peaks.iter().take(N_HARMONIC_PEAKS + 1) {
        if p.height == 0 || p.freq == 0 {
            continue;
        }
        let fp = p.freq; // centre freq in Hz<<16
        let fhi = fp + p.right;

        // Starting harmonic at the left edge of this peak.  C is
        // `h = ((p->freq - p->left) / pitch) + 1; if (h <= 0) h = 1;` — the
        // `+1` picks the first harmonic *inside* the peak's skirt.
        let h_start = {
            let edge = if p.left > 0 { fp - p.left } else { fp };
            let h = edge / pitch_hz16 + 1;
            if h <= 0 {
                1usize
            } else {
                sat(h)
            }
        };

        let mut h = h_start;
        let mut f = pitch_hz16 * h as i64;

        // Rising slope (below peak centre)
        // C: htab[h++] += pk_shape[...] * p->height;  (direct, no >>15 here)
        // max: 255 * 204800 = 52M < i32::MAX (2.1G); saturating_add for safety
        while f < fp {
            let Some(slot) = htab.get_mut(h) else {
                break;
            };
            add_peak_shape(slot, fp - f, p.left >> 8, p.height);
            h += 1;
            f += pitch_hz16;
        }
        // Falling slope (above peak centre)
        while f < fhi {
            let Some(slot) = htab.get_mut(h) else {
                break;
            };
            add_peak_shape(slot, f - fp, p.right >> 8, p.height);
            h += 1;
            f += pitch_hz16;
        }
    }

    // ── Phase 2: Add bass boost (BEFORE squaring — mirrors C order) ──
    // C: y = peaks[1].height * 10; h2 = (1000<<16)/pitch; x = y/h2; while(y>0){htab[h++]+=y; y-=x;}
    let bass_h = (1000_i64 << 16) / pitch_hz16; // harmonics below 1000 Hz
    if bass_h > 0 {
        // `frame_to_peaks` stores peaks[1].height as fheight * 64 * 64, the same
        // pre-squaring units as C, so the bass term copies C exactly.
        let bass_y0 = peaks[1].height * 10;
        let bass_step = (bass_y0 / bass_h).max(1);
        let mut y = bass_y0;
        for slot in htab.iter_mut().skip(1) {
            if y <= 0 {
                break;
            }
            *slot = slot.saturating_add(sat::<i64, i32>(y));
            y -= bass_step;
        }
    }

    // Phase 3: x = htab[h]>>15; htab[h] = (x*x)>>8, then the voice's `tone` curve
    // (`wvoice->tone_adjust`, 8 Hz steps). Omitting the default curve leaves
    // the port ~5 dB hot around F2.
    let mut effective_hmax = 0;
    for (h, slot) in htab.iter_mut().enumerate().take(hmax + 1).skip(1) {
        let x = i64::from(*slot >> 15);
        *slot = wrap_i32((x * x) >> 8);
        let ix = ((pitch_hz16 * h as i64) >> 19) as usize;
        if let Some(&adjust) = tone_adjust.get(ix) {
            // Dividing by `TONE_REFERENCE` stands in for C's `>> 13` (a constant
            // ~34 dB here), so the default curve keeps its tuned levels and a
            // `tone` line adds only its difference.
            *slot = wrap_i32((i64::from(*slot) * i64::from(adjust)) / TONE_REFERENCE);
        }
        if *slot > 0 {
            effective_hmax = h;
        }
    }

    // ── Phase 4: First harmonic adjustment — option_harmonic1 = 10 ──
    // C: h1 = htab[1] * option_harmonic1; htab[1] = h1/8;
    if hmax >= 1 {
        htab[1] = htab[1] * 10 / 8;
        if htab[1] > 0 {
            effective_hmax = effective_hmax.max(1);
        }
    }

    effective_hmax.max(1)
}

/// One harmonic's share of a peak's skirt, C's `pk_shape[diff / bw] * height` with `pk_shape` as
/// `PK_SHAPE2` and the index clamped to its last entry.
fn add_peak_shape(slot: &mut i32, diff: i64, bw: i64, height: i64) {
    if bw > 0 {
        let idx = sat::<i64, usize>(diff / bw).min(256);
        let shape = PK_SHAPE2.get(idx).map_or(0, |&s| i64::from(s));
        *slot = slot.saturating_add(sat::<i64, i32>(shape * height));
    }
}

/// The divisor the tone curve is applied against, in place of C's `>> 13`.
///
/// C scales every harmonic by `tone_adjust[ix] / 8192`, which costs a constant
/// ~34 dB that its own amplitude scaling absorbs; applying that literally here
/// buries every voiced sound under the recorded fricatives.  Dividing by the
/// curve's *low-frequency* value instead keeps the levels this port was tuned at
/// while preserving the curve's **shape** — and the shape is the point: the
/// default curve falls from 170 below 600 Hz to 110 above 2 kHz, a 3.8 dB tilt
/// the port used to lose entirely (it divided by the default curve *per index*,
/// which cancels it).
const TONE_REFERENCE: i64 = 170;

/// `N_TONE_ADJUST` — the voice tone curve has 1000 entries in 8 Hz steps (8 kHz).
pub const N_TONE_ADJUST: usize = 1000;

/// `tone_points` — the default tone curve every voice starts from
/// (`voices.c`): flat to 600 Hz, then falling.  `-1` ends the list and extends
/// the last height to the top of the range.
pub const DEFAULT_TONE_POINTS: [i32; 12] = [600, 170, 1200, 135, 2000, 110, 3000, 110, -1, 0, 0, 0];

/// The expanded default curve, used as the reference the applied curve is
/// measured against (see `peaks_to_harmspect`).
pub static DEFAULT_TONE_ADJUST: std::sync::LazyLock<[u8; N_TONE_ADJUST]> =
    std::sync::LazyLock::new(|| set_tone_adjust(&DEFAULT_TONE_POINTS));

/// `SetToneAdjust` — expand `tone <freq> <height> …` pairs into the per-harmonic
/// amplitude table, linearly interpolating between the points.
pub fn set_tone_adjust(tone_pts: &[i32; 12]) -> [u8; N_TONE_ADJUST] {
    let mut out = [0u8; N_TONE_ADJUST];
    let mut freq1 = 0usize;
    let mut height1 = tone_pts[1];

    for (pair_ix, &[freq, height]) in tone_pts.as_chunks::<2>().0.iter().enumerate() {
        let (freq, height2) = match (freq, pair_ix) {
            (-1, 0) => (sat::<usize, i32>(N_TONE_ADJUST * 8), height),
            (-1, _) => (sat::<usize, i32>(N_TONE_ADJUST * 8), height1),
            _ => (freq, height),
        };
        let freq2 = (freq / 8) as usize; // 8 Hz steps
        if freq2 > freq1 {
            let end = freq2.min(N_TONE_ADJUST);
            for (ix, slot) in out.iter_mut().enumerate().take(end).skip(freq1) {
                let y = height1
                    + (sat::<usize, i32>(ix - freq1) * (height2 - height1))
                        / sat::<usize, i32>(freq2 - freq1);
                *slot = y.clamp(0, 255) as u8;
            }
        }
        freq1 = freq2;
        height1 = height2;
    }
    out
}

// ---------------------------------------------------------------------------
// Xorshift32 PRNG (for unvoiced noise)
// ---------------------------------------------------------------------------

struct Xorshift32(u32);
impl Xorshift32 {
    fn new() -> Self {
        Xorshift32(0xBAD_5EED)
    }

    /// Start from an explicit seed (`espeak_ng_SetRandSeed`, the CLI's `-D`).
    ///
    /// Seed 0 keeps the default state: it is the port's "unset" value, and zero
    /// is also absorbing for xorshift, which would produce silence.
    fn seeded(seed: u32) -> Self {
        if seed == 0 {
            Self::new()
        } else {
            Xorshift32(seed)
        }
    }
    #[inline]
    fn next_i32(&mut self) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as i32
    }
}

// ---------------------------------------------------------------------------
// Segment — a synthesis unit between two frames
// ---------------------------------------------------------------------------

/// A synthesis segment: the harmonic-additive transition from `fr1` to `fr2`.
///
/// Corresponds to one inter-frame interval in a [`SpectSeq`].
///
/// [`SpectSeq`]: super::phondata::SpectSeq
#[derive(Debug, Clone)]
pub struct SynthSegment {
    /// Starting formant frame.
    pub fr1: SpectFrame,
    /// Ending formant frame (linearly interpolated towards over `n_samples`).
    pub fr2: SpectFrame,
    /// Number of samples to generate for this segment.
    pub n_samples: usize,
    /// True if this is a voiced segment (glottal source active).
    pub voiced: bool,
    /// Noise fraction mixed in (0.0 = pure tone, 1.0 = pure noise).
    pub noise_frac: f64,
    /// Amplitude multiplier relative to the voice default (1.0 = normal).
    pub amp_factor: f64,
    /// Seed for the unvoiced-noise generator (`espeak_ng_SetRandSeed`); 0 keeps
    /// the built-in default.
    pub rand_seed: u32,
    /// The voice's `tone` curve (`wvoice->tone_adjust`), 8 Hz per entry.
    pub tone_adjust: [u8; N_TONE_ADJUST],
}

// ---------------------------------------------------------------------------
// wavegen_segment — synthesize one segment
// ---------------------------------------------------------------------------

/// Synthesize one segment (transition between two spectral frames) to samples.
///
/// Mirrors the inner loop of `Wavegen()` in wavegen.c.
///
/// # Arguments
/// * `seg`     — segment to synthesize
/// * `f0_hz`  — fundamental frequency (pitch) in Hz
/// * `global_amp` — overall amplitude scale (0.0–1.0)
/// * `wavephase` — carry-over oscillator phase (i32, mutable)
///
/// The `wavephase` state is threaded through calls so that the oscillator
/// continues smoothly across frame boundaries.
pub fn wavegen_segment(
    seg: &SynthSegment,
    f0_hz: f64,
    global_amp: f64,
    wavephase: &mut i32,
) -> Vec<i32> {
    let n = seg.n_samples;
    if n == 0 {
        return Vec::new();
    }

    let mut output = vec![0i32; n];

    let pitch_i32: i32 = wrap_i32(sat::<f64, i64>(f0_hz) * 4096).max(25 * 4096);
    // phaseinc = (pitch >> 7) * PHASE_INC_FACTOR  (from C: pitch is Hz<<12)
    let phaseinc: i32 = wrap_i32(i64::from(pitch_i32 >> 7) * i64::from(PHASE_INC_FACTOR));
    let pitch_hz16: i64 = sat::<f64, i64>(f0_hz) << 16;

    let peaks1 = frame_to_peaks(&seg.fr1);
    let peaks2 = frame_to_peaks(&seg.fr2);

    // C: amplitude2 = wdata.amplitude * (pitch>>8) * amplitude_fmt / 80000.
    // `amp_factor` is wdata_amplitude * amplitude_fmt normalised so primary
    // stress is 1.0 (7500 = 75 * 100), hence amp_scale = global_amp * 7500 * amp_factor.
    let amp_scale: i64 = sat(global_amp * 7500.0 * seg.amp_factor);

    let mut tables = HarmonicTables::new();

    let mut rng = Xorshift32::seeded(seg.rand_seed);
    let tone_adjust = seg.tone_adjust;
    let mut amplitude2: i64 = 0;

    // Peaks above N_HARMONIC_PEAKS (F6 to F8) use the wavemult Hanning window
    // centred on the glottal pulse. C: cbytes = wavemult_offset - cycle_samples/2
    // per cycle; hf_factor = wdata.pitch >> 11 = f0_hz*2.
    const SAMPLERATE: f64 = 22050.0;
    let cycle_samples: i32 = sat(SAMPLERATE / f0_hz);
    let hf_factor = ((sat::<f64, i64>(f0_hz) * 4096) >> 11).max(1); // = f0_hz * 2

    // peak_harmonic[pk-6] = nearest harmonic to F(6+pk)
    // peak_height[pk-6] = amplitude^2 for HF peak
    let (peak_harmonic, peak_height) =
        initial_hf_peaks(seg, f0_hz, sat(f64::from(22050 * 19 / 40) / f0_hz));
    let mut cbytes: i32 = WAVEMULT_OFFSET - cycle_samples / 2; // starts negative
    let cycle_amplitude = (amp_scale * ((pitch_i32 >> 8) as i64)) / (10000 * 8);

    for (i, out_slot) in output.iter_mut().enumerate().take(n) {
        if (i & 63) == 0 {
            tables.refresh(i, n, &peaks1, &peaks2, pitch_hz16, &tone_adjust);
            if i == 0 {
                amplitude2 = cycle_amplitude;
            }
        } else if (i & 7) == 0 {
            tables.interpolate_low_harmonics();
        }

        let old_phase = *wavephase;
        *wavephase = wavephase.wrapping_add(phaseinc);

        // A zero crossing starts a new glottal pulse.
        if old_phase > 0 && *wavephase < 0 {
            amplitude2 = cycle_amplitude;
            cbytes = WAVEMULT_OFFSET - cycle_samples / 2;
        }

        let waveph = (*wavephase >> 16) as u16;

        let mut total: i64 = 0;

        if seg.voiced {
            cbytes += 1;
            let hf_total = hf_peaks_total(&peak_harmonic, &peak_height, waveph, hf_factor, cbytes);
            total = main_peaks_total(hf_total, tables.playing(), waveph, tables.maxh, f0_hz);
        }

        if seg.noise_frac > 0.0 {
            let noise_amp: i64 = sat(seg.noise_frac * amplitude2 as f64);
            total += rng.next_i32() as i64 * noise_amp / (1 << 20);
        }

        // Scale by amplitude
        let z = (total >> 8) * amplitude2 / (1 << 13);
        *out_slot = sat::<i64, i32>(z).max(i32::MIN + 1);
    }

    output
}

/// Peaks 6, 7 and 8, the ones above `N_HARMONIC_PEAKS`.
const N_HF: usize = 3;

/// Nearest harmonic and squared height of each HF peak of the interpolated
/// frame at t = 0; a peak above `hmax_sr` gets no harmonic.
fn initial_hf_peaks(seg: &SynthSegment, f0_hz: f64, hmax_sr: u32) -> ([u32; N_HF], [i64; N_HF]) {
    let mut peak_harmonic = [0u32; N_HF];
    let mut peak_height = [0i64; N_HF];
    let t = 0.0f64;
    let interp = interpolate_peaks(&frame_to_peaks(&seg.fr1), &frame_to_peaks(&seg.fr2), t);
    let hf_peaks = interp.iter().skip(N_HARMONIC_PEAKS + 1);
    for ((harmonic, height), peak) in peak_harmonic.iter_mut().zip(&mut peak_height).zip(hf_peaks) {
        let freq_hz16 = peak.freq;
        let pitch = sat::<f64, i64>(f0_hz) * 4096; // wdata.pitch = Hz<<12
                                                   // C: peak_harmonic = (peaks.freq / (pitch*8) + 1) / 2
                                                   // where peaks.freq is Hz<<16 and pitch is Hz<<12
        let h = if pitch > 0 {
            sat::<i64, u32>((freq_hz16 / (pitch * 8) + 1) / 2)
        } else {
            0
        };
        *harmonic = if h <= hmax_sr { h } else { 0 };
        // C: x = peaks.height >> 14; peak_height = (x*x*5)/2
        let x = peak.height >> 14;
        *height = if *harmonic > 0 { (x * x * 5) / 2 } else { 0 };
    }
    (peak_harmonic, peak_height)
}

/// C `Wavegen`'s two harmonic tables: the playing table (`harmspect`, limit `maxh`)
/// moves towards the table built for the next block (`hspect[hswitch]`, limit `maxh2`)
/// in low-harmonic increments applied every 8 samples.
struct HarmonicTables {
    htab: [[i32; MAX_HARMONIC]; 2],
    harm_inc: [i32; N_LOWHARM],
    hswitch: bool,
    playing: bool,
    maxh: usize,
    maxh2: usize,
}

type HarmonicTable = [i32; MAX_HARMONIC];

fn table(htab: &[HarmonicTable; 2], second: bool) -> &HarmonicTable {
    let [first_table, second_table] = htab;
    if second {
        second_table
    } else {
        first_table
    }
}

fn table_mut(htab: &mut [HarmonicTable; 2], second: bool) -> &mut HarmonicTable {
    let [first_table, second_table] = htab;
    if second {
        second_table
    } else {
        first_table
    }
}

impl HarmonicTables {
    fn new() -> Self {
        HarmonicTables {
            htab: [[0i32; MAX_HARMONIC]; 2],
            harm_inc: [0i32; N_LOWHARM],
            hswitch: false,
            playing: false,
            maxh: 0,
            maxh2: 0,
        }
    }

    fn playing(&self) -> &HarmonicTable {
        table(&self.htab, self.playing)
    }

    /// Every 64 samples: play the table built last and build the next one.
    fn refresh(
        &mut self,
        i: usize,
        n: usize,
        peaks1: &[Peak; 9],
        peaks2: &[Peak; 9],
        pitch_hz16: i64,
        tone_adjust: &[u8; N_TONE_ADJUST],
    ) {
        let t = i as f64 / n as f64;
        let interp_peaks = interpolate_peaks(peaks1, peaks2, t);

        if i == 0 {
            self.hswitch = false;
            self.maxh2 = peaks_to_harmspect(
                &interp_peaks,
                pitch_hz16,
                table_mut(&mut self.htab, false),
                tone_adjust,
            );
        }
        self.maxh = self.maxh2;
        self.playing = self.hswitch;
        self.hswitch = !self.hswitch;
        self.maxh2 = peaks_to_harmspect(
            &interp_peaks,
            pitch_hz16,
            table_mut(&mut self.htab, self.hswitch),
            tone_adjust,
        );
        let next = table(&self.htab, self.hswitch);
        let playing = table(&self.htab, self.playing);
        for ((inc, &n), &p) in self.harm_inc.iter_mut().zip(next).zip(playing).skip(1) {
            *inc = (n - p) >> 3;
        }
    }

    fn interpolate_low_harmonics(&mut self) {
        let last = (N_LOWHARM - 1).min(self.maxh).min(self.maxh2);
        let playing = table_mut(&mut self.htab, self.playing);
        for (slot, &inc) in playing
            .iter_mut()
            .zip(&self.harm_inc)
            .take(last + 1)
            .skip(1)
        {
            *slot = slot.saturating_add(inc);
        }
    }
}

/// C applies the HF contributions first, then multiplies by the wavemult
/// window; that creates the glottal pulse shape.
fn hf_peaks_total(
    peak_harmonic: &[u32; N_HF],
    peak_height: &[i64; N_HF],
    waveph: u16,
    hf_factor: i64,
    cbytes: i32,
) -> i64 {
    let Some(&mult) = usize::try_from(cbytes)
        .ok()
        .filter(|&ix| ix < WAVEMULT_MAX)
        .and_then(|ix| WAVEMULT.get(ix))
    else {
        return 0;
    };
    let mut hf_total: i64 = 0;
    for (&h, &height) in peak_harmonic.iter().zip(peak_height) {
        if h > 0 && height > 0 {
            let theta = wrap_u16(u32::from(waveph).wrapping_mul(h));
            hf_total += sin_tab(theta) * height;
        }
    }
    (hf_total / hf_factor) * i64::from(mult)
}

/// Main peaks (F0-F5), sign-switched above ~900 Hz.
fn main_peaks_total(
    mut total: i64,
    htab: &[i32; MAX_HARMONIC],
    waveph: u16,
    maxh: usize,
    f0_hz: f64,
) -> i64 {
    let mut theta = waveph;
    let mh = maxh.min(MAX_HARMONIC - 1);
    let h_switch_sign = sat::<u32, usize>(890_u32 / sat::<f64, u32>(f0_hz).max(1));
    let h_switch_sign = h_switch_sign.min(mh);

    for &harm in htab.iter().take(h_switch_sign + 1).skip(1) {
        total += sin_tab(theta) * harm as i64;
        theta = theta.wrapping_add(waveph);
    }
    for &harm in htab.iter().take(mh + 1).skip(h_switch_sign + 1) {
        total -= sin_tab(theta) * harm as i64;
        theta = theta.wrapping_add(waveph);
    }
    total
}

/// `sin_tab[theta >> 5]`: one 2048-entry period over the 16-bit phase.
fn sin_tab(theta: u16) -> i64 {
    SIN_TAB
        .get(usize::from(theta >> 5))
        .map_or(0, |&s| i64::from(s))
}

// ---------------------------------------------------------------------------
// synthesize_frames — synthesize a full spectral sequence
// ---------------------------------------------------------------------------

/// Synthesize a full `SpectSeq` (all frames) into raw samples.
///
/// Frames are synthesized in pairs: frame[i] → frame[i+1].
/// The last frame is held for one extra segment (repeated).
///
/// Returns unnormalized i32 samples.
pub fn synthesize_frames(
    seq: &super::phondata::SpectSeq,
    voice: &VoiceParams,
    amp_factor: f64,
    wavephase: &mut i32,
) -> Vec<i32> {
    if seq.frames.is_empty() {
        return Vec::new();
    }

    // `synthesize_phoneme_info` already folds the rate into the frame count;
    // applying `speed_percent` again scales it twice. Only the per-frame `speeds`
    // multiplier (inline `\x01<n>S`) applies here.
    let speed_factor = 1.0;
    let f0_hz = voice.pitch_hz.max(25) as f64;
    let global_amp = voice.amplitude.clamp(0, 100) as f64 / 100.0;

    // Per-formant `+variant` scaling; the all-100 default leaves this unchanged.
    let fscale = voice.formant_scaling_active();

    let mut output = Vec::new();

    for (i, fr1) in seq.frames.iter().enumerate() {
        let fr2 = seq.frames.get(i + 1).unwrap_or(fr1);

        let n_samples = fr1.dur_samples(speed_factor);

        // Determine voiced/noise character from the frame
        let av = fr1.klattp[0]; // AV (voicing amplitude)
                                // `klattp2` continues `klattp` from index 5: Kopen, AVp, Fric, FricBP,
                                // Turb — so frication amplitude is index 2, not 1 (which is AVp).
        let fric = if seq.is_klatt { fr1.klattp2[2] } else { 0 }; // Fric

        let (voiced, noise_frac) = if av > 0 && fr1.ffreq[1] > 0 {
            (true, fric as f64 / 255.0)
        } else if fr1.ffreq[1] == 0 && av == 0 {
            (false, 0.5) // fricative/stop: mostly noise
        } else {
            (av > 0, fric as f64 / 255.0)
        };

        let seg = SynthSegment {
            fr1: if fscale {
                scale_frame_formants(fr1, voice)
            } else {
                fr1.clone()
            },
            fr2: if fscale {
                scale_frame_formants(fr2, voice)
            } else {
                fr2.clone()
            },
            n_samples,
            voiced,
            noise_frac,
            amp_factor,
            rand_seed: voice.rand_seed,
            tone_adjust: voice.tone_adjust,
        };

        let samples = wavegen_segment(&seg, f0_hz, global_amp, wavephase);
        output.extend_from_slice(&samples);
    }

    output
}

/// Synthesize a *run* of formant frames spanning one or more phonemes, with a
/// per-frame amplitude factor and per-frame pitch (Hz).  Because the whole run
/// is one sequence, consecutive frames across phoneme boundaries interpolate
/// continuously (the cross-phoneme continuity the per-phoneme path lacks).
///
/// `amps` and `pitches_hz` are parallel to `frames`.  `voice.speed_percent`
/// still governs the per-frame sample count (frame lengths already encode the
/// duration model).  Returns unnormalised i32 samples.
pub fn synthesize_frames_seq(
    frames: &[super::phondata::SpectFrame],
    amps: &[f64],
    pitches_hz: &[f64],
    // Per-frame duration multiplier: `1.0` is the voice's own rate, and an
    // inline `\x01<n>S` command scales the frames after it.
    speeds: &[f64],
    voice: &VoiceParams,
    wavephase: &mut i32,
) -> Vec<i32> {
    if frames.is_empty() {
        return Vec::new();
    }
    let speed_factor = 100.0 / voice.speed_percent.max(1) as f64;
    let global_amp = voice.amplitude.clamp(0, 100) as f64 / 100.0;

    // Pre-scale formants for a `+variant` (`voice.freq/height/width[i]`); the
    // all-100 default skips this so the standard path is byte-for-byte unchanged.
    let fscale = voice.formant_scaling_active();

    let mut output = Vec::new();
    for (i, fr1) in frames.iter().enumerate() {
        let fr2 = frames.get(i + 1).unwrap_or(fr1);
        let n_samples = fr1.dur_samples(speed_factor * speeds.get(i).copied().unwrap_or(1.0));

        // Voiced/noise character (en voices are non-Klatt, so Fric = 0).
        let av = fr1.klattp[0];
        let (voiced, noise_frac) = if av > 0 && fr1.ffreq[1] > 0 {
            (true, 0.0)
        } else if fr1.ffreq[1] == 0 && av == 0 {
            (false, 0.5)
        } else {
            (av > 0, 0.0)
        };

        let seg = SynthSegment {
            fr1: if fscale {
                scale_frame_formants(fr1, voice)
            } else {
                fr1.clone()
            },
            fr2: if fscale {
                scale_frame_formants(fr2, voice)
            } else {
                fr2.clone()
            },
            n_samples,
            voiced,
            noise_frac,
            amp_factor: amps.get(i).copied().unwrap_or(1.0),
            rand_seed: voice.rand_seed,
            tone_adjust: voice.tone_adjust,
        };
        let f0 = pitches_hz.get(i).copied().unwrap_or(120.0).max(25.0);
        let samples = wavegen_segment(&seg, f0, global_amp, wavephase);
        output.extend_from_slice(&samples);
    }
    output
}

// ---------------------------------------------------------------------------
// f32_to_i16 normalisation
// ---------------------------------------------------------------------------

/// Normalise an i32 sample buffer and clip to i16.
pub fn i32_to_i16(samples: &[i32]) -> Vec<i16> {
    if samples.is_empty() {
        return Vec::new();
    }
    let peak = samples.iter().map(|&x| x.unsigned_abs()).max().unwrap_or(0);
    // Target: 90% of i16 full scale
    let target: i64 = sat(0.90 * 32767.0);
    let scale: i64 = if peak > 0 {
        target * 4096 / i64::from(peak)
    } else {
        0
    };

    samples
        .iter()
        .map(|&x| sat::<i64, i16>((i64::from(x) * scale) >> 12).clamp(-32767, 32767))
        .collect()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn voiced_frame(f1: i16, f2: i16, f3: i16, len: u16) -> SpectFrame {
        let mut f = SpectFrame::default();
        f.ffreq[1] = f1;
        f.ffreq[2] = f2;
        f.ffreq[3] = f3;
        f.fwidth[0] = 25; // F0 width
        f.fwidth[1] = 50; // F1 width
        f.fwidth[2] = 80; // F2 width
        f.fright[0] = 25;
        f.fright[1] = 50;
        f.fright[2] = 80;
        f.fheight = [100, 60, 40, 20, 10, 5, 2, 0];
        f.rms = 50;
        f.klattp[0] = 50; // AV = 50 (voiced)
        f.length = len;
        f
    }

    fn default_voice() -> VoiceParams {
        VoiceParams::default()
    }

    #[test]
    fn scale_frame_formants_scales_freqs() {
        let mut fr = voiced_frame(500, 1500, 2500, 4);
        fr.fheight = [10, 20, 40, 60, 80, 100, 120, 0];
        fr.fwidth = [10, 20, 30, 40, 50, 60];
        // +50 % frequency, +50 % height, −50 % width — each scales exactly.
        let v = VoiceParams {
            formant_freq_pct: [150; 7],
            formant_height_pct: [150; 7],
            formant_width_pct: [50; 7],
            ..VoiceParams::default()
        };
        let up = scale_frame_formants(&fr, &v);
        assert_eq!(up.ffreq[2], 2250);
        assert_eq!(up.fheight[2], 60); // 40 × 1.5
        assert_eq!(up.fwidth[2], 15); // 30 × 0.5
                                      // All 100 % is exact identity.
        let same = scale_frame_formants(&fr, &VoiceParams::default());
        assert_eq!(same.ffreq, fr.ffreq);
        assert_eq!(same.fheight, fr.fheight);
        assert_eq!(same.fwidth, fr.fwidth);
    }

    /// Goertzel power at a single frequency (FFT-free single-bin DFT).
    fn goertzel_power(s: &[i32], f_hz: f64, sr: f64) -> f64 {
        let w = 2.0 * std::f64::consts::PI * f_hz / sr;
        let coeff = 2.0 * w.cos();
        let (mut s1, mut s2) = (0.0f64, 0.0f64);
        for &x in s {
            let s0 = x as f64 + coeff * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0)
    }

    /// A fully-populated voiced frame (all of F1–F5 present, with widths and
    /// heights) so the synthesizer's `hmax` — derived from the F5 peak — is
    /// non-zero and the mid formants actually reach the output.
    fn full_voiced_frame(f1: i16, f2: i16, f3: i16) -> SpectFrame {
        let mut f = SpectFrame {
            ffreq: [0, f1, f2, f3, 3300, 4300, 5300],
            fheight: [0, 100, 80, 60, 45, 30, 15, 0],
            fwidth: [40, 55, 70, 90, 110, 130],
            fright: [40, 55, 70],
            rms: 50,
            length: 40,
            ..SpectFrame::default()
        };
        f.klattp[0] = 50; // AV = 50 (voiced)
        f
    }

    #[test]
    fn formant_scaling_shifts_energy_upward() {
        // Same voiced frames + pitch; only the per-formant scale differs.  Raising
        // the formants by 60 % moves F2 from 1400 Hz to ~2240 Hz, so the spectral
        // energy at the harmonic nearest 2240 Hz (normalised by total energy) must
        // grow markedly.
        let frames: Vec<SpectFrame> = (0..8).map(|_| full_voiced_frame(400, 1400, 2400)).collect();
        let amps = vec![1.0; frames.len()];
        let pitch = vec![120.0; frames.len()];
        const SR: f64 = 22050.0;

        let probe_energy = |pct: [i32; 7], f_hz: f64| -> f64 {
            let voice = VoiceParams {
                formant_freq_pct: pct,
                ..VoiceParams::default()
            };
            let mut phase = i32::MAX;
            let s = synthesize_frames_seq(&frames, &amps, &pitch, &[], &voice, &mut phase);
            let total: f64 = s.iter().map(|&x| (x as f64).powi(2)).sum::<f64>().max(1.0);
            goertzel_power(&s, f_hz, SR) / total
        };

        // Between harmonics, the probe measures spectral leakage rather than the formant.
        let raised_f2_harmonic = 19.0 * 120.0;
        let base = probe_energy([100; 7], raised_f2_harmonic);
        let raised = probe_energy([160; 7], raised_f2_harmonic);
        assert!(
            raised > base * 2.0,
            "raising formants should push energy to the higher band: base {base:.3e} vs raised {raised:.3e}"
        );
    }

    #[test]
    fn formant_height_scaling_boosts_its_band() {
        // Doubling F2's height (freq unchanged) must raise the raw spectral power
        // at the F2 frequency (1400 Hz).
        let frames: Vec<SpectFrame> = (0..8).map(|_| full_voiced_frame(400, 1400, 2400)).collect();
        let amps = vec![1.0; frames.len()];
        let pitch = vec![120.0; frames.len()];
        const SR: f64 = 22050.0;

        let power = |height: [i32; 7]| -> f64 {
            let voice = VoiceParams {
                formant_height_pct: height,
                ..VoiceParams::default()
            };
            let mut phase = i32::MAX;
            let s = synthesize_frames_seq(&frames, &amps, &pitch, &[], &voice, &mut phase);
            goertzel_power(&s, 1400.0, SR)
        };

        let base = power([100; 7]);
        let boosted = power([100, 100, 220, 100, 100, 100, 100]); // F2 × 2.2
        assert!(
            boosted > base * 1.5,
            "boosting F2 height should raise its band's power: base {base:.3e} vs boosted {boosted:.3e}"
        );
    }

    #[test]
    fn first_block_of_a_voiced_segment_is_not_silent() {
        let mut frame = full_voiced_frame(500, 1500, 2500);
        frame.fheight[N_HARMONIC_PEAKS + 1..].fill(0);
        let seg = SynthSegment {
            fr1: frame.clone(),
            fr2: frame,
            n_samples: 512,
            voiced: true,
            noise_frac: 0.0,
            amp_factor: 1.0,
            rand_seed: 0,
            tone_adjust: set_tone_adjust(&DEFAULT_TONE_POINTS),
        };
        let mut phase = i32::MAX;
        let s = wavegen_segment(&seg, 120.0, 1.0, &mut phase);
        assert!(s.iter().skip(64).any(|&x| x != 0), "silent segment");
        assert!(s.iter().take(64).any(|&x| x != 0), "first block is silent");
    }

    #[test]
    fn low_harmonics_step_towards_the_next_table_up_to_both_limits() {
        let mut narrow = full_voiced_frame(500, 1500, 2500);
        narrow.ffreq[N_HARMONIC_PEAKS] = 3000;
        let wide = full_voiced_frame(700, 1100, 2900);
        let (p1, p2) = (frame_to_peaks(&narrow), frame_to_peaks(&wide));
        let tone = set_tone_adjust(&DEFAULT_TONE_POINTS);
        let pitch_hz16 = 300 << 16;
        let mut tables = HarmonicTables::new();
        tables.refresh(0, 128, &p1, &p2, pitch_hz16, &tone);
        tables.refresh(64, 128, &p1, &p2, pitch_hz16, &tone);

        let mut playing = [0; MAX_HARMONIC];
        let mut next = [0; MAX_HARMONIC];
        let maxh = peaks_to_harmspect(
            &interpolate_peaks(&p1, &p2, 0.0),
            pitch_hz16,
            &mut playing,
            &tone,
        );
        let maxh2 = peaks_to_harmspect(
            &interpolate_peaks(&p1, &p2, 0.5),
            pitch_hz16,
            &mut next,
            &tone,
        );
        assert_eq!(tables.playing(), &playing);
        assert!(maxh < maxh2 && maxh2 < N_LOWHARM, "{maxh} {maxh2}");
        assert!((1..=maxh).any(|h| next[h] - playing[h] >= 8));

        tables.interpolate_low_harmonics();
        for h in 1..N_LOWHARM {
            let step = if h <= maxh {
                (next[h] - playing[h]) >> 3
            } else {
                0
            };
            assert_eq!(tables.playing()[h], playing[h] + step, "harmonic {h}");
        }
    }

    #[test]
    fn formant_scaling_active_flag() {
        assert!(!VoiceParams::default().formant_scaling_active());
        let freq = VoiceParams {
            formant_freq_pct: [100, 100, 130, 100, 100, 100, 100],
            ..VoiceParams::default()
        };
        assert!(freq.formant_scaling_active());
        let height = VoiceParams {
            formant_height_pct: [80, 100, 100, 100, 100, 100, 100],
            ..VoiceParams::default()
        };
        assert!(
            height.formant_scaling_active(),
            "height scale must count as active"
        );
        let width = VoiceParams {
            formant_width_pct: [100, 100, 100, 100, 100, 100, 150],
            ..VoiceParams::default()
        };
        assert!(
            width.formant_scaling_active(),
            "width scale must count as active"
        );
    }

    #[test]
    fn peaks_to_harmspect_nonzero() {
        let frame = voiced_frame(500, 1500, 2500, 4);
        let peaks = frame_to_peaks(&frame);
        let mut htab = [0i32; MAX_HARMONIC];
        let hmax = peaks_to_harmspect(
            &peaks,
            118_i64 << 16,
            &mut htab,
            &set_tone_adjust(&DEFAULT_TONE_POINTS),
        );
        // Should produce non-zero harmonics
        assert!(hmax > 0);
        let total: i32 = htab[1..].iter().sum();
        assert!(total > 0, "harmonic table should be non-zero");
    }

    #[test]
    fn wavegen_segment_produces_audio() {
        let fr = voiced_frame(500, 1500, 2500, 4);
        let seg = SynthSegment {
            fr1: fr.clone(),
            fr2: fr.clone(),
            n_samples: 512,
            voiced: true,
            noise_frac: 0.0,
            amp_factor: 1.0,
            rand_seed: 0,
            tone_adjust: set_tone_adjust(&DEFAULT_TONE_POINTS),
        };
        let mut phase = i32::MAX;
        let samples = wavegen_segment(&seg, 118.0, 0.8, &mut phase);
        assert_eq!(samples.len(), 512);
        let max = samples.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0);
        assert!(max > 0, "voiced segment must produce non-zero audio");
    }

    #[test]
    fn wavegen_segment_silence_when_zero_peaks() {
        let fr = SpectFrame::default(); // all zeros
        let seg = SynthSegment {
            fr1: fr.clone(),
            fr2: fr.clone(),
            n_samples: 256,
            voiced: false,
            noise_frac: 0.0,
            amp_factor: 1.0,
            rand_seed: 0,
            tone_adjust: set_tone_adjust(&DEFAULT_TONE_POINTS),
        };
        let mut phase = i32::MAX;
        let samples = wavegen_segment(&seg, 118.0, 0.8, &mut phase);
        assert_eq!(samples.len(), 256);
        // All-zero frame with no voicing and no noise → silence
        let max = samples.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0);
        assert_eq!(max, 0, "zero frame + no voice → silence");
    }

    #[test]
    fn synthesize_frames_uses_all_frames() {
        let seq = super::super::phondata::SpectSeq {
            frames: vec![
                voiced_frame(500, 1500, 2500, 2),
                voiced_frame(510, 1480, 2480, 2),
                voiced_frame(520, 1460, 2460, 2),
            ],
            is_klatt: false,
        };
        let mut phase = i32::MAX;
        let samples = synthesize_frames(&seq, &default_voice(), 1.0, &mut phase);
        // 3 frames × 2 steps × 64 = 384 samples
        let expected = 3 * 2 * 64;
        assert_eq!(
            samples.len(),
            expected,
            "expected {expected} samples, got {}",
            samples.len()
        );
    }

    #[test]
    fn i32_to_i16_normalises() {
        let big = vec![100_000i32, -200_000i32, 150_000i32];
        let out = i32_to_i16(&big);
        assert_eq!(out.len(), 3);
        // Peak should be close to 90% of 32767
        let peak = out.iter().map(|&x| x.unsigned_abs()).max().unwrap();
        assert!(
            peak > 28000,
            "should normalise close to full scale: peak={peak}"
        );
    }

    #[test]
    fn i32_to_i16_empty() {
        assert!(i32_to_i16(&[]).is_empty());
    }

    #[test]
    fn phase_carries_over() {
        // Phase must evolve smoothly across two calls
        let fr = voiced_frame(500, 1500, 2500, 1);
        let seg = SynthSegment {
            fr1: fr.clone(),
            fr2: fr.clone(),
            n_samples: 64,
            voiced: true,
            noise_frac: 0.0,
            amp_factor: 1.0,
            rand_seed: 0,
            tone_adjust: set_tone_adjust(&DEFAULT_TONE_POINTS),
        };
        let mut phase = i32::MAX;
        let _ = wavegen_segment(&seg, 118.0, 0.8, &mut phase);
        let phase_after_first = phase;
        let _ = wavegen_segment(&seg, 118.0, 0.8, &mut phase);
        // Phase should have advanced (not reset)
        assert_ne!(
            phase, phase_after_first,
            "phase should evolve between calls"
        );
    }

    /// `SetToneAdjust` interpolates between the `tone` points and extends the
    /// last height to the top of the range (the `-1` sentinel).
    #[test]
    fn tone_curve_interpolates_between_points() {
        let t = set_tone_adjust(&DEFAULT_TONE_POINTS);
        // Flat at the first height below the first point (600 Hz = index 75).
        assert_eq!(t[0], 170);
        assert_eq!(t[74], 170);
        // 1200 Hz = index 150 → the second height.
        assert_eq!(t[150], 135);
        // Halfway between 600 and 1200 Hz, halfway between the two heights.
        assert_eq!(t[112] as i32, 170 + (112 - 75) * (135 - 170) / (150 - 75));
        // 2000 Hz = index 250 → 110, and `-1` holds it to the end.
        assert_eq!(t[250], 110);
        assert_eq!(t[N_TONE_ADJUST - 1], 110);
    }

    /// Curves scale against `TONE_REFERENCE`: the default curve equals a flat
    /// reference up to 600 Hz and attenuates above it, to 110 from 2 kHz.
    #[test]
    fn default_tone_curve_is_relative_to_the_flat_reference() {
        let peaks = frame_to_peaks(&SpectFrame {
            ffreq: [100, 700, 1200, 2500, 3300, 3700, 7000],
            fheight: [200; 8],
            fwidth: [40; 6],
            fright: [40; 3],
            ..Default::default()
        });
        let mut with_default = [0i32; MAX_HARMONIC];
        let mut flat_reference = [0i32; MAX_HARMONIC];
        peaks_to_harmspect(
            &peaks,
            118_i64 << 16,
            &mut with_default,
            &DEFAULT_TONE_ADJUST,
        );
        peaks_to_harmspect(
            &peaks,
            118_i64 << 16,
            &mut flat_reference,
            &[sat::<i64, u8>(TONE_REFERENCE); N_TONE_ADJUST],
        );
        // 118 Hz harmonics 1..=5 sit below the default curve's 600 Hz point (height 170).
        assert_eq!(with_default[1..=5], flat_reference[1..=5]);
        // Harmonic 17 and up sit past 2 kHz, where the default curve is 110.
        let high = 17..MAX_HARMONIC;
        assert!(high.clone().any(|h| flat_reference[h] > 0));
        assert!(high.clone().all(|h| with_default[h] <= flat_reference[h]));
        assert!(high
            .into_iter()
            .any(|h| with_default[h] < flat_reference[h]));
    }
}
