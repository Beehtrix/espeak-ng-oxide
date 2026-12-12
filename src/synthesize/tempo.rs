//! Pitch-preserving tempo and duration-preserving pitch scaling through `libsonic`,
//! the safe Rust port of Bill Cox's `sonic` that upstream espeak-ng links.

use crate::cast::sat;
use libsonic::SonicStream;

use crate::error::Result;

const PCM_SCALE: f32 = 32767.0;

fn to_f32(pcm: &[i16]) -> Vec<f32> {
    pcm.iter().map(|&s| f32::from(s) / PCM_SCALE).collect()
}

fn to_i16(samples: &[f32]) -> Vec<i16> {
    samples
        .iter()
        .map(|&s| sat((s * PCM_SCALE).round().clamp(-PCM_SCALE, PCM_SCALE)))
        .collect()
}

fn is_identity(factor: f64) -> bool {
    !factor.is_finite() || factor <= 0.0 || (factor - 1.0).abs() < 1e-3
}

fn run(pcm: &[i16], rate: u32, speed: f32, pitch: f32) -> Result<Vec<i16>> {
    let mut stream = SonicStream::new(rate, 1)?;
    stream.set_speed(speed);
    stream.set_pitch(pitch);
    stream.write_f32(&to_f32(pcm));
    stream.flush();
    Ok(to_i16(&stream.read_f32(stream.available_frames())))
}

/// Time-scales `pcm` by `speed` without shifting pitch: `speed > 1.0` shortens it and
/// `speed < 1.0` lengthens it.  Returns an unchanged copy for empty input or a `speed`
/// that is non-positive, non-finite or within 1e-3 of `1.0`.  Other speeds are clamped
/// to `0.05..=20.0`.
///
/// # Errors
///
/// Fails when `sample_rate` is outside `1000..=500000` Hz.
pub fn change_tempo(pcm: &[i16], speed: f64, sample_rate: u32) -> Result<Vec<i16>> {
    if pcm.is_empty() || is_identity(speed) {
        return Ok(pcm.to_vec());
    }
    run(pcm, sample_rate, sat(speed), 1.0)
}

/// Shifts the pitch of `pcm` by `factor`: `factor > 1.0` raises it, `factor < 1.0` lowers
/// it.  The duration is approximately unchanged: expect about 1.5% drift for factors in
/// `0.5..=2.0` on buffers of 0.5 s or longer, and about 10% at `20.0`.  Returns an
/// unchanged copy for empty input or a `factor` that is non-positive, non-finite or within
/// 1e-3 of `1.0`.  Other factors are clamped to `0.05..=20.0`.
///
/// # Errors
///
/// Fails when `sample_rate` is outside `1000..=500000` Hz.
pub fn change_pitch(pcm: &[i16], factor: f64, sample_rate: u32) -> Result<Vec<i16>> {
    if pcm.is_empty() || is_identity(factor) {
        return Ok(pcm.to_vec());
    }
    run(pcm, sample_rate, 1.0, sat(factor))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 22050;

    fn sine(freq: f64, n: usize) -> Vec<i16> {
        (0..n)
            .map(|i| {
                let t = i as f64 / SR as f64;
                sat::<f64, i16>(10_000.0 * (2.0 * std::f64::consts::PI * freq * t).sin())
            })
            .collect()
    }

    fn est_freq(s: &[i16]) -> f64 {
        let crossings: Vec<usize> = (1..s.len())
            .filter(|&i| s[i - 1] < 0 && s[i] >= 0)
            .collect();
        if crossings.len() < 2 {
            return 0.0;
        }
        let span = (crossings[crossings.len() - 1] - crossings[0]) as f64;
        SR as f64 * (crossings.len() - 1) as f64 / span
    }

    #[test]
    fn speed_one_is_unchanged() {
        let s = sine(200.0, 8000);
        assert_eq!(change_tempo(&s, 1.0, SR).unwrap(), s);
    }

    #[test]
    fn faster_shortens_but_keeps_pitch() {
        let s = sine(200.0, 20_000);
        let fast = change_tempo(&s, 2.0, SR).unwrap();
        let ratio = fast.len() as f64 / s.len() as f64;
        assert!(
            (ratio - 0.5).abs() < 0.12,
            "expected ~0.5x length, got {ratio:.3}"
        );
        let f = est_freq(&fast);
        assert!(
            (f - 200.0).abs() < 20.0,
            "pitch should stay ~200 Hz, got {f:.0}"
        );
    }

    #[test]
    fn slower_lengthens_but_keeps_pitch() {
        let s = sine(150.0, 20_000);
        let slow = change_tempo(&s, 0.5, SR).unwrap();
        let ratio = slow.len() as f64 / s.len() as f64;
        assert!(
            (ratio - 2.0).abs() < 0.25,
            "expected ~2x length, got {ratio:.3}"
        );
        let f = est_freq(&slow);
        assert!(
            (f - 150.0).abs() < 15.0,
            "pitch should stay ~150 Hz, got {f:.0}"
        );
    }

    #[test]
    fn degenerate_speed_is_passthrough() {
        let s = sine(200.0, 20_000);
        assert_eq!(change_tempo(&s, 0.0, SR).unwrap(), s);
        assert_eq!(change_tempo(&s, f64::NAN, SR).unwrap(), s);
        assert!(change_tempo(&[], 2.0, SR).unwrap().is_empty());
    }

    #[test]
    fn unsupported_rate_is_an_error() {
        let s = sine(200.0, 2000);
        assert!(change_tempo(&s, 2.0, 0).is_err());
        assert!(change_pitch(&s, 1.5, 0).is_err());
    }

    #[test]
    fn raise_pitch_keeps_duration() {
        let s = sine(200.0, 20_000);
        let up = change_pitch(&s, 1.5, SR).unwrap();
        let drift = up.len().abs_diff(s.len()) as f64 / s.len() as f64;
        assert!(drift < 0.02, "pitch shift changed length by {drift:.3}");
        let f = est_freq(&up);
        assert!((f - 300.0).abs() < 30.0, "expected ~300 Hz, got {f:.0}");
    }

    #[test]
    fn lower_pitch_keeps_duration() {
        let s = sine(300.0, 20_000);
        let down = change_pitch(&s, 0.5, SR).unwrap();
        let drift = down.len().abs_diff(s.len()) as f64 / s.len() as f64;
        assert!(drift < 0.02, "pitch shift changed length by {drift:.3}");
        let f = est_freq(&down);
        assert!((f - 150.0).abs() < 20.0, "expected ~150 Hz, got {f:.0}");
    }
}
