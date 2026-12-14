//! Parser for spectral frame sequences in the espeak-ng `phondata` binary.
// src/synthesize/phondata.rs
//
// Parse spectral frame sequences from the espeak-ng `phondata` binary file.
//
// The phondata file contains precomputed acoustic data for each phoneme.
// Frame sequences are stored as either:
//   - SPECT_SEQ  (non-Klatt):  4-byte header + N × 44-byte frame_t2 structs
//   - SPECT_SEQK (Klatt):      4-byte header + N × 64-byte frame_t  structs
//
// Which variant is used is determined by `frame[0].frflags & FRFLAG_KLATT`.
//
// References: synthesize.h (frame_t, SPECT_SEQ, SPECT_SEQK)

use crate::cast::sat;

/// Maximum frames in a spectral sequence (N_SEQ_FRAMES in synthesize.h)
pub const N_SEQ_FRAMES: usize = 25;

/// FRFLAG_KLATT: frame uses extra Klatt parameters (64-byte layout)
pub const FRFLAG_KLATT: u16 = 0x01;
/// FRFLAG_VOWEL_CENTRE: marks the centre point of a vowel
pub const FRFLAG_VOWEL_CENTRE: u16 = 0x02;
/// FRFLAG_BREAK_LF: break, but keep F3 and above continuous
pub const FRFLAG_BREAK_LF: u16 = 0x08;
/// FRFLAG_BREAK: don't merge with next frame
pub const FRFLAG_BREAK: u16 = 0x10;
/// FRFLAG_FORMANT_RATE: allow an increased rate of formant-frequency change
pub const FRFLAG_FORMANT_RATE: u16 = 0x20;

/// Size of the non-Klatt frame_t2 struct in C (bytes)
pub const FRAME_T2_SIZE: usize = 44;
/// Size of the full Klatt frame_t struct in C (bytes)
pub const FRAME_T_SIZE: usize = 64;

fn bytes_at<const N: usize>(data: &[u8], start: usize) -> Option<[u8; N]> {
    data.get(start..start.checked_add(N)?)?.try_into().ok()
}

fn frame_array<const N: usize>(bytes: Vec<u8>) -> crate::Result<[u8; N]> {
    let len = bytes.len();
    bytes.try_into().map_err(|_| {
        crate::Error::InvalidData(format!("spectral frame is {len} bytes, expected {N}"))
    })
}

// ---------------------------------------------------------------------------
// SpectFrame — a single formant synthesis frame
// ---------------------------------------------------------------------------

/// Spectral synthesis frame — mirrors `frame_t` from synthesize.h.
///
/// For non-Klatt sequences only the first set of fields (matching `frame_t2`)
/// are meaningful.
#[derive(Debug, Clone, Default)]
pub struct SpectFrame {
    /// Frame flags (FRFLAG_* bitmask)
    pub frflags: u16,
    /// Formant frequencies F0–F6 in Hz
    pub ffreq: [i16; 7],
    /// Frame duration in STEPSIZE units (64 samples ≈ 2.9 ms at 22050 Hz).
    /// `phondata` stores one byte; scaling for synthesis can exceed it.
    pub length: u16,
    /// Relative amplitude (root-mean-square)
    pub rms: u8,
    /// Formant heights (amplitude of each formant), F0–F7
    pub fheight: [u8; 8],
    /// Formant widths / 4, F0–F5
    pub fwidth: [u8; 6],
    /// Right-side formant widths / 4, F0–F2
    pub fright: [u8; 3],
    /// Klatt bandwidths / 2: BNZ, F1, F2, F3
    pub bw: [u8; 4],
    /// Klatt parameters: AV, FNZ, Tilt, Aspr, Skew
    pub klattp: [u8; 5],
    /// Extended Klatt parameters, continuing `klattp` from index 5:
    /// Kopen, AVp, Fric, FricBP, Turb
    pub klattp2: [u8; 5],
    /// Klatt parallel amplitudes F0–F6
    pub klatt_ap: [u8; 7],
    /// Klatt parallel bandwidths / 2, F0–F6
    pub klatt_bp: [u8; 7],
}

impl SpectFrame {
    /// Parse a non-Klatt frame_t2 from 44 bytes.
    pub fn from_bytes_t2(data: &[u8]) -> Option<Self> {
        if data.len() < FRAME_T2_SIZE {
            return None;
        }
        Self::from_common_bytes(data)
    }

    /// Parse the 44 bytes shared by `frame_t2` and `frame_t`.
    fn from_common_bytes(data: &[u8]) -> Option<Self> {
        let mut f = SpectFrame {
            frflags: u16::from_le_bytes(bytes_at(data, 0)?),
            length: u16::from(*data.get(16)?),
            rms: *data.get(17)?,
            fheight: bytes_at(data, 18)?,
            fwidth: bytes_at(data, 26)?,
            fright: bytes_at(data, 32)?,
            bw: bytes_at(data, 35)?,
            klattp: bytes_at(data, 39)?,
            ..SpectFrame::default()
        };
        for (i, fq) in f.ffreq.iter_mut().enumerate() {
            *fq = i16::from_le_bytes(bytes_at(data, 2 + i * 2)?);
        }
        Some(f)
    }

    fn length_byte(&self) -> crate::Result<u8> {
        u8::try_from(self.length)
            .map_err(|_| crate::Error::InvalidData("spectral frame length over 255".into()))
    }

    /// Serialize a non-Klatt `frame_t2` to 44 bytes — the inverse of
    /// [`from_bytes_t2`](Self::from_bytes_t2).  Part of the `phondata`
    /// acoustic-data compiler (§1.6).
    ///
    /// # Errors
    /// [`Error::InvalidData`](crate::Error::InvalidData) if `length` does not fit a byte.
    pub fn to_bytes_t2(&self) -> crate::Result<[u8; FRAME_T2_SIZE]> {
        let length = self.length_byte()?;
        let mut d = Vec::with_capacity(FRAME_T2_SIZE);
        d.extend_from_slice(&self.frflags.to_le_bytes());
        for freq in &self.ffreq {
            d.extend_from_slice(&freq.to_le_bytes());
        }
        d.extend_from_slice(&[length, self.rms]);
        d.extend_from_slice(&self.fheight);
        d.extend_from_slice(&self.fwidth);
        d.extend_from_slice(&self.fright);
        d.extend_from_slice(&self.bw);
        d.extend_from_slice(&self.klattp);
        frame_array(d)
    }

    /// Serialize a Klatt `frame_t` to 64 bytes — the inverse of
    /// [`from_bytes_t`](Self::from_bytes_t).  The first 44 bytes match
    /// [`to_bytes_t2`](Self::to_bytes_t2); the tail adds the Klatt parameters.
    ///
    /// # Errors
    /// As [`to_bytes_t2`](Self::to_bytes_t2).
    pub fn to_bytes_t(&self) -> crate::Result<[u8; FRAME_T_SIZE]> {
        let mut d = Vec::with_capacity(FRAME_T_SIZE);
        d.extend_from_slice(&self.to_bytes_t2()?);
        d.extend_from_slice(&self.klattp2);
        d.extend_from_slice(&self.klatt_ap);
        d.extend_from_slice(&self.klatt_bp);
        d.push(0);
        frame_array(d)
    }

    /// Parse a Klatt frame_t from 64 bytes.
    pub fn from_bytes_t(data: &[u8]) -> Option<Self> {
        if data.len() < FRAME_T_SIZE {
            return None;
        }
        Some(SpectFrame {
            klattp2: bytes_at(data, 44)?,
            klatt_ap: bytes_at(data, 49)?,
            klatt_bp: bytes_at(data, 56)?,
            ..Self::from_common_bytes(data)?
        })
    }

    /// Return the F1 frequency in Hz (for synthesis).
    #[inline]
    pub fn f1_hz(&self) -> f64 {
        self.ffreq[1] as f64
    }

    /// Return the F2 frequency in Hz.
    #[inline]
    pub fn f2_hz(&self) -> f64 {
        self.ffreq[2] as f64
    }

    /// Return the F3 frequency in Hz.
    #[inline]
    pub fn f3_hz(&self) -> f64 {
        self.ffreq[3] as f64
    }

    /// Return duration in samples at 22050 Hz (STEPSIZE = 64 samples).
    #[inline]
    pub fn dur_samples(&self, speed_factor: f64) -> usize {
        let base = (self.length as usize) * 64;
        sat::<f64, usize>(base as f64 * speed_factor).max(1)
    }
}

/// Compile a non-Klatt `SPECT_SEQ` to `phondata` bytes — the inverse of
/// [`SpectSeq::parse`], and the acoustic-data half of the phoneme compiler
/// (`compiledata.c`, §1.6).  Header = `length_total(i16)` (sum of frame lengths)
/// + `n_frames(u8)` + `sqflags(u8)`, followed by the 44-byte `frame_t2` entries.
///
/// # Errors
/// [`Error::InvalidData`](crate::Error::InvalidData) unless there are 1 to [`N_SEQ_FRAMES`] frames,
/// each with a `length` that fits a byte.
pub fn compile_spect_seq(frames: &[SpectFrame]) -> crate::Result<Vec<u8>> {
    let count = u8::try_from(frames.len())
        .ok()
        .filter(|_| (1..=N_SEQ_FRAMES).contains(&frames.len()))
        .ok_or_else(|| {
            let n = frames.len();
            crate::Error::InvalidData(format!("spectral sequence of {n} frames"))
        })?;
    // Klatt vs non-Klatt is chosen (and detected on read) from the first frame's
    // FRFLAG_KLATT bit, matching `SpectSeq::parse`.
    let is_klatt = frames
        .first()
        .is_some_and(|f| f.frflags & FRFLAG_KLATT != 0);
    let frame_size = if is_klatt {
        FRAME_T_SIZE
    } else {
        FRAME_T2_SIZE
    };
    let length_total = frames.iter().try_fold(0i16, |total, f| {
        f.length_byte().map(|length| total + i16::from(length))
    })?;
    let mut out = Vec::with_capacity(4 + frames.len() * frame_size);
    out.extend_from_slice(&length_total.to_le_bytes());
    out.push(count);
    out.push(0); // sqflags
    for f in frames {
        if is_klatt {
            out.extend_from_slice(&f.to_bytes_t()?);
        } else {
            out.extend_from_slice(&f.to_bytes_t2()?);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// SpectSeq — sequence of frames for one phoneme
// ---------------------------------------------------------------------------

/// A spectral frame sequence as stored in phondata.
///
/// Mirrors `SPECT_SEQ` / `SPECT_SEQK` from synthesize.h.
#[derive(Debug, Clone)]
pub struct SpectSeq {
    /// The individual frames (in display order).
    pub frames: Vec<SpectFrame>,
    /// True if this is a Klatt sequence (frame_t, 64 bytes each).
    pub is_klatt: bool,
}

impl SpectSeq {
    /// Parse a `SPECT_SEQ` or `SPECT_SEQK` from `phondata` at a given offset.
    ///
    /// Returns `None` if the data is truncated or the frame count is 0.
    pub fn parse(phondata: &[u8], offset: usize) -> Option<Self> {
        // Header: length_total(i16) + n_frames(u8) + sqflags(u8) = 4 bytes
        if offset.checked_add(4)? > phondata.len() {
            return None;
        }
        let data = phondata.get(offset..)?;
        let n_frames = usize::from(*data.get(2)?);
        if n_frames == 0 || n_frames > N_SEQ_FRAMES {
            return None;
        }

        // Determine Klatt vs non-Klatt from first frame's frflags
        let first_frflags = u16::from_le_bytes(bytes_at(data, 4)?);
        let is_klatt = (first_frflags & FRFLAG_KLATT) != 0;
        let frame_size = if is_klatt {
            FRAME_T_SIZE
        } else {
            FRAME_T2_SIZE
        };

        let frames = data
            .get(4..4 + n_frames * frame_size)?
            .chunks_exact(frame_size)
            .map(|frame_data| {
                if is_klatt {
                    SpectFrame::from_bytes_t(frame_data)
                } else {
                    SpectFrame::from_bytes_t2(frame_data)
                }
            })
            .collect::<Option<Vec<_>>>()?;

        Some(SpectSeq { frames, is_klatt })
    }

    /// True if the sequence is intended for a voiced phoneme.
    ///
    /// A sequence is considered voiced if any frame has non-zero klattp[0] (AV).
    /// For non-Klatt frames, we check whether F1 is non-zero.
    pub fn is_voiced(&self) -> bool {
        self.frames
            .iter()
            .any(|f| f.klattp[0] > 0 || f.ffreq[1] > 0)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spect_seq_compile_round_trip() {
        let f1 = SpectFrame {
            frflags: 0x0002, // not FRFLAG_KLATT → frame_t2
            ffreq: [120, 730, 1090, 2440, 3400, 4000, 4500],
            length: 20,
            rms: 40,
            fheight: [1, 2, 3, 4, 5, 6, 7, 8],
            fwidth: [9, 10, 11, 12, 13, 14],
            fright: [1, 2, 3],
            bw: [4, 5, 6, 7],
            klattp: [50, 1, 2, 3, 4],
            ..SpectFrame::default()
        };
        let mut f2 = f1.clone();
        f2.ffreq[1] = 700;
        f2.length = 25;

        let frames = vec![f1.clone(), f2.clone()];
        let bytes = compile_spect_seq(&frames).expect("compile");
        let seq = SpectSeq::parse(&bytes, 0).expect("parse compiled SPECT_SEQ");

        assert!(!seq.is_klatt);
        assert_eq!(seq.frames.len(), 2);
        // Full byte-level round-trip of each frame.
        let bytes_of = |f: &SpectFrame| f.to_bytes_t2().expect("serialize");
        assert_eq!(bytes_of(&seq.frames[0]), bytes_of(&f1));
        assert_eq!(bytes_of(&seq.frames[1]), bytes_of(&f2));
        assert_eq!(seq.frames[0].length, 20);
        assert_eq!(seq.frames[1].ffreq[1], 700);
    }

    #[test]
    fn a_sequence_without_frames_or_with_too_many_is_rejected() {
        let longest = SpectFrame {
            length: u16::from(u8::MAX),
            ..SpectFrame::default()
        };
        let compiles = |n| compile_spect_seq(&vec![longest.clone(); n]).is_ok();
        let counts = [0, 1, N_SEQ_FRAMES, N_SEQ_FRAMES + 1];
        assert_eq!(counts.map(compiles), [false, true, true, false]);
    }

    #[test]
    fn a_frame_length_past_a_byte_is_rejected() {
        let frame = SpectFrame {
            length: u16::from(u8::MAX) + 1,
            ..SpectFrame::default()
        };
        assert!(frame.to_bytes_t2().is_err());
        assert!(frame.to_bytes_t().is_err());
        assert!(compile_spect_seq(&[frame]).is_err());
    }

    #[test]
    fn frame_lengths_that_overflow_the_header_total_are_rejected() {
        let frame = SpectFrame {
            length: 20_000,
            ..SpectFrame::default()
        };
        assert!(compile_spect_seq(&[frame.clone(), frame]).is_err());
    }

    #[test]
    fn spect_seqk_klatt_compile_round_trip() {
        // A Klatt sequence (first frame carries FRFLAG_KLATT → 64-byte frame_t).
        let f = SpectFrame {
            frflags: FRFLAG_KLATT,
            ffreq: [130, 700, 1200, 2500, 3300, 3900, 4400],
            length: 18,
            rms: 45,
            klattp: [50, 1, 2, 3, 4],
            klattp2: [5, 6, 7, 8, 9],
            klatt_ap: [1, 2, 3, 4, 5, 6, 7],
            klatt_bp: [8, 9, 10, 11, 12, 13, 14],
            ..SpectFrame::default()
        };

        let frames = vec![f.clone(), f.clone()];
        let bytes = compile_spect_seq(&frames).expect("compile");
        let seq = SpectSeq::parse(&bytes, 0).expect("parse compiled SPECT_SEQK");
        assert!(seq.is_klatt, "should be detected as a Klatt sequence");
        assert_eq!(seq.frames.len(), 2);
        let bytes_of = |f: &SpectFrame| f.to_bytes_t().expect("serialize");
        assert_eq!(bytes_of(&seq.frames[0]), bytes_of(&f));
        assert_eq!(seq.frames[0].klatt_bp, [8, 9, 10, 11, 12, 13, 14]);
    }

    // Minimal valid SPECT_SEQ (non-Klatt, 1 frame):
    // Header: length_total=0 (i16 LE), n_frames=1, sqflags=0
    // Frame (44 bytes): frflags=0, ffreq=[500,1500,2500,...], length=4, rms=100, ...
    fn make_seq_1frame() -> Vec<u8> {
        let mut data = vec![0u8; 4 + FRAME_T2_SIZE];
        data[2] = 1; // n_frames

        // Frame starts at offset 4
        // frflags = 0 (non-Klatt)
        // ffreq[1] = 500 Hz (F1)
        let f1 = 500i16.to_le_bytes();
        let f2 = 1500i16.to_le_bytes();
        data[4 + 2..4 + 4].copy_from_slice(&[0, 0]); // ffreq[0] = 0
        data[4 + 4..4 + 6].copy_from_slice(&f1); // ffreq[1] = 500
        data[4 + 6..4 + 8].copy_from_slice(&f2); // ffreq[2] = 1500
        data[4 + 16] = 4; // length = 4 steps
        data[4 + 17] = 80; // rms = 80
        data
    }

    #[test]
    fn parse_basic_seq() {
        let raw = make_seq_1frame();
        let seq = SpectSeq::parse(&raw, 0).expect("should parse");
        assert_eq!(seq.frames.len(), 1);
        assert!(!seq.is_klatt);
        assert_eq!(seq.frames[0].f1_hz(), 500.0);
        assert_eq!(seq.frames[0].f2_hz(), 1500.0);
        assert_eq!(seq.frames[0].length, 4);
        assert_eq!(seq.frames[0].rms, 80);
    }

    #[test]
    fn parse_too_short_returns_none() {
        let raw = vec![0u8; 3];
        assert!(SpectSeq::parse(&raw, 0).is_none());
    }

    #[test]
    fn parse_zero_frames_returns_none() {
        let raw = vec![0u8; 8]; // header with n_frames=0
        assert!(SpectSeq::parse(&raw, 0).is_none());
    }

    #[test]
    fn parse_at_offset() {
        let mut raw = vec![0xff_u8; 8]; // garbage prefix
        let seq_data = make_seq_1frame();
        raw.extend_from_slice(&seq_data);
        let seq = SpectSeq::parse(&raw, 8).expect("should parse at offset 8");
        assert_eq!(seq.frames.len(), 1);
        assert_eq!(seq.frames[0].f1_hz(), 500.0);
    }

    #[test]
    fn frame_t2_round_trip() {
        let mut raw = [0u8; FRAME_T2_SIZE];
        // frflags = 2
        raw[0] = 2;
        raw[1] = 0;
        // ffreq[0]=100, ffreq[1]=500, ffreq[2]=1500
        raw[2] = 100;
        raw[3] = 0;
        raw[4] = 244;
        raw[5] = 1; // 500 = 0x01F4
        raw[6] = 220;
        raw[7] = 5; // 1500 = 0x05DC
        raw[16] = 8; // length
        raw[17] = 60; // rms
        let frame = SpectFrame::from_bytes_t2(&raw).unwrap();
        assert_eq!(frame.frflags, 2);
        assert_eq!(frame.ffreq[1], 500);
        assert_eq!(frame.ffreq[2], 1500);
        assert_eq!(frame.length, 8);
        assert_eq!(frame.rms, 60);
    }

    #[test]
    fn frame_t_round_trip() {
        let mut raw = [0u8; FRAME_T_SIZE];
        raw[0] = 1; // frflags = FRFLAG_KLATT
        let frame = SpectFrame::from_bytes_t(&raw).unwrap();
        assert_eq!(frame.frflags, 1);
    }

    #[test]
    fn klatt_seq_detected() {
        let mut raw = vec![0u8; 4 + FRAME_T_SIZE];
        raw[2] = 1; // n_frames=1
        raw[4] = 1; // first frame frflags bit 0 = FRFLAG_KLATT
        let seq = SpectSeq::parse(&raw, 0).expect("should parse");
        assert!(seq.is_klatt);
        assert_eq!(seq.frames.len(), 1);
    }

    #[test]
    fn voiced_detection() {
        let mut raw = make_seq_1frame();
        // set klattp[0] (AV) = 0 initially → not voiced
        // klattp starts at offset 4+39 = 43
        raw[4 + 39] = 0;
        let seq_unvoiced = SpectSeq::parse(&raw, 0).unwrap();
        // F1 is 500, so is_voiced via ffreq check
        assert!(seq_unvoiced.is_voiced(), "non-zero F1 → voiced");

        // Now set F1 = 0 and AV = 0 → unvoiced
        raw[4 + 4] = 0;
        raw[4 + 5] = 0; // ffreq[1] = 0
        let seq_v2 = SpectSeq::parse(&raw, 0).unwrap();
        assert!(!seq_v2.is_voiced());
    }

    #[test]
    fn dur_samples_speed_factor() {
        let f = SpectFrame {
            length: 4,
            ..SpectFrame::default()
        };
        // 4 * 64 = 256 samples at speed 1.0
        assert_eq!(f.dur_samples(1.0), 256);
        // double speed → 128
        assert_eq!(f.dur_samples(0.5), 128);
    }
}
