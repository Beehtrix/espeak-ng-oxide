//! Sound icons — external WAV clips spliced inline into synthesised speech.
//!
//! Port of eSpeak NG's `soundicon.c` plus its two trigger paths:
//!
//! 1. **SSML `<audio src="…">fallback</audio>`** (ssml.c → `LoadSoundFile2`) —
//!    plays an arbitrary WAV file; if the file can't be loaded the *fallback*
//!    text between the tags is spoken instead.
//! 2. **Punctuation announcement** (readclause.c → `LookupSoundicon`) — a
//!    punctuation character mapped to a WAV via a voice's `soundicon <ch> <file>`
//!    directive is replaced by the clip.
//!
//! Unlike the C loader (which requires the file to already be mono / 16-bit / at
//! the engine sample rate and otherwise punts to a commented-out `sox` call),
//! this decoder is robust: it accepts PCM (8/16/24/32-bit) and IEEE-float WAVs,
//! any channel count, and sample rates from 4 to 384 kHz, down-mixing to mono and
//! resampling to the engine rate.
//!
//! Unlike C, the loader also limits what an untrusted `<audio src>` can cost: it
//! reads only regular files of at most 16 MiB with a sample rate of 4 to 384 kHz,
//! and one table holds at most 32 Mi decoded samples.  One render spends one
//! [`IconBudget`]: an icon that no longer fits its samples is skipped, and once its
//! read bytes are used up only [`SoundIconTable::register_punct`] still opens files.
//!
//! Sound icons carry **no shipped data** — they are entirely opt-in.  Register
//! punctuation icons with [`EspeakNg::add_soundicon`](crate::EspeakNg::add_soundicon)
//! and enable SSML `<audio>` with
//! [`EspeakNg::set_markup`](crate::EspeakNg::set_markup).
use crate::cast::sat;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::{Error, Result};

/// Maximum number of sound-icon slots (mirrors `N_SOUNDICON_TAB`).
pub const N_SOUNDICON_TAB: usize = 80;

const MAX_FILE_BYTES: u64 = 16 << 20;
const MAX_TABLE_SAMPLES: usize = 32 << 20;
const MAX_READ_BYTES: u64 = 16 * MAX_FILE_BYTES;
const SOURCE_RATES: RangeInclusive<u32> = 4_000..=384_000;

/// A single sound-icon entry (mirrors `SOUND_ICON`).
#[derive(Debug, Clone, Default)]
pub struct SoundIcon {
    /// Punctuation character that triggers this icon (`None` for `<audio>` icons).
    pub name: Option<char>,
    /// Decoded mono 16-bit PCM at the engine sample rate (empty until loaded).
    pub samples: Vec<i16>,
    /// Source file path (used for lazy loading and de-duplication).
    pub filename: Option<PathBuf>,
}

/// The engine's table of registered / loaded sound icons.
#[derive(Debug, Clone)]
pub struct SoundIconTable {
    icons: Vec<SoundIcon>,
    sample_rate: u32,
    budget: IconBudget,
}

impl SoundIconTable {
    /// Create an empty table targeting `sample_rate` Hz (icons are resampled to
    /// this rate on load).
    pub fn new(sample_rate: u32) -> Self {
        SoundIconTable {
            icons: Vec::new(),
            sample_rate: sample_rate.max(1),
            budget: IconBudget::default(),
        }
    }

    /// A copy of the table whose reads are charged to `budget`.
    pub(crate) fn for_render(&self, budget: &IconBudget) -> Self {
        SoundIconTable {
            budget: budget.clone(),
            ..self.clone()
        }
    }

    /// Number of registered icons.
    pub fn len(&self) -> usize {
        self.icons.len()
    }

    /// `true` if no icons are registered (the common case; enables the fast path).
    pub fn is_empty(&self) -> bool {
        self.icons.is_empty()
    }

    /// The icon at `idx`, if any.
    pub fn get(&self, idx: usize) -> Option<&SoundIcon> {
        self.icons.get(idx)
    }

    /// The decoded PCM of icon `idx` (empty slice if out of range / unloaded).
    pub fn samples(&self, idx: usize) -> &[i16] {
        self.icons
            .get(idx)
            .map(|i| i.samples.as_slice())
            .unwrap_or(&[])
    }

    /// Register (and eagerly load) a punctuation → file mapping.  Mirrors the
    /// `soundicon <char> <file>` voice directive; returns the icon index.
    ///
    /// `base_dir` resolves relative paths (typically `<data>/soundicons`).  The
    /// read is charged to a fresh budget, not to a render's [`IconBudget`].
    pub fn register_punct(
        &mut self,
        ch: char,
        path: impl Into<PathBuf>,
        base_dir: &Path,
    ) -> Result<usize> {
        // If this character is already registered, reload it in place.
        if let Some(idx) = self.icons.iter().position(|i| i.name == Some(ch)) {
            if let Some(icon) = self.icons.get_mut(idx) {
                icon.filename = Some(path.into());
                icon.samples.clear();
            }
            self.load(idx, base_dir, &IconBudget::default())?;
            return Ok(idx);
        }
        // C registers the mapping before loading, so a failed load keeps it.
        let idx = self.push(SoundIcon {
            name: Some(ch),
            samples: Vec::new(),
            filename: Some(path.into()),
        })?;
        self.load(idx, base_dir, &IconBudget::default())?;
        Ok(idx)
    }

    fn push(&mut self, icon: SoundIcon) -> Result<usize> {
        if self.icons.len() >= N_SOUNDICON_TAB {
            return Err(Error::InvalidData("soundicon table full".into()));
        }
        self.icons.push(icon);
        Ok(self.icons.len() - 1)
    }

    /// Look up (lazily loading if needed) the icon for a punctuation character.
    /// Mirrors `LookupSoundicon`; returns `None` if there is no mapping or the
    /// file can't be loaded.
    pub fn lookup_punct(&mut self, ch: char, base_dir: &Path) -> Option<usize> {
        let idx = self.icons.iter().position(|i| i.name == Some(ch))?;
        if self.is_unloaded(idx) && self.load(idx, base_dir, &self.budget.clone()).is_err() {
            return None;
        }
        Some(idx)
    }

    /// Load an arbitrary WAV file (SSML `<audio src>`), de-duplicating by path.
    /// Mirrors `LoadSoundFile2`; returns the icon index.
    pub fn load_file(&mut self, path: impl Into<PathBuf>, base_dir: &Path) -> Result<usize> {
        let path = path.into();
        if let Some(idx) = self
            .icons
            .iter()
            .position(|i| i.filename.as_deref() == Some(path.as_path()))
        {
            if self.is_unloaded(idx) {
                self.load(idx, base_dir, &self.budget.clone())?;
            }
            return Ok(idx);
        }
        let idx = self.push(SoundIcon {
            name: None,
            samples: Vec::new(),
            filename: Some(path),
        })?;
        // Unlike a punctuation mapping, a failed load frees the slot, as C `LoadSoundFile2` does.
        if let Err(e) = self.load(idx, base_dir, &self.budget.clone()) {
            self.icons.pop();
            return Err(e);
        }
        Ok(idx)
    }

    fn is_unloaded(&self, idx: usize) -> bool {
        self.icons.get(idx).is_some_and(|i| i.samples.is_empty())
    }

    /// Decode the WAV file for icon `idx` into mono 16-bit PCM at the table rate.
    fn load(&mut self, idx: usize, base_dir: &Path, budget: &IconBudget) -> Result<()> {
        let fname = self
            .icons
            .get(idx)
            .and_then(|i| i.filename.clone())
            .ok_or_else(|| Error::InvalidData("soundicon has no filename".into()))?;
        let full = resolve_path(&fname, base_dir);
        let bytes = read_bounded(&full, budget)?;
        let held: usize = self.icons.iter().map(|i| i.samples.len()).sum();
        let room = MAX_TABLE_SAMPLES.saturating_sub(held);
        let samples = decode_bounded(&bytes, self.sample_rate, room).and_then(|samples| {
            if samples.is_empty() {
                return Err(Error::InvalidData(format!(
                    "soundicon file has no audio: {}",
                    full.display()
                )));
            }
            Ok(samples)
        });
        let samples = samples?;
        if let Some(icon) = self.icons.get_mut(idx) {
            icon.samples = samples;
        }
        Ok(())
    }
}

/// Resolve `fname` against `base_dir` for relative paths (mirrors C's
/// `path_home/soundicons/<file>`); absolute paths are used verbatim.
fn resolve_path(fname: &Path, base_dir: &Path) -> PathBuf {
    if fname.is_absolute() {
        fname.to_path_buf()
    } else {
        base_dir.join(fname)
    }
}

fn read_bounded(path: &Path, budget: &IconBudget) -> Result<Vec<u8>> {
    check_before_open(path, budget)?;
    let file = open_regular(path)
        .map_err(Error::Io)?
        .ok_or_else(|| refused(path, "is not a regular file"))?;
    let bytes = read_charged(file, budget).map_err(|e| match e.kind() {
        std::io::ErrorKind::FileTooLarge => refused(path, "exceeds the read limit"),
        _ => Error::Io(e),
    })?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(refused(path, "is too large"));
    }
    Ok(bytes)
}

fn refused(path: &Path, why: &str) -> Error {
    Error::InvalidData(format!("soundicon file {why}: {}", path.display()))
}

/// Refuses without opening: opening a device can have side effects.
fn check_before_open(path: &Path, budget: &IconBudget) -> Result<()> {
    let meta = std::fs::metadata(path).map_err(Error::Io)?;
    if !meta.is_file() {
        return Err(refused(path, "is not a regular file"));
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(refused(path, "is too large"));
    }
    if !budget.can_read() {
        return Err(refused(path, "exceeds the read limit"));
    }
    Ok(())
}

/// `None` unless the opened file is regular.  On Unix the open does not block on a
/// FIFO that replaced `path` after [`check_before_open`].
fn open_regular(path: &Path) -> std::io::Result<Option<File>> {
    let mut options = File::options();
    options.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, libc::O_NONBLOCK);
    let file = options.open(path)?;
    let regular = file.metadata()?.is_file();
    Ok(regular.then_some(file))
}

/// Reads one byte past [`IconBudget::read_allowance`] at most, for a file that grows
/// or reports no length.  Charges `budget` up to the allowance, even when the read
/// fails.
fn read_charged(source: impl Read, budget: &IconBudget) -> std::io::Result<Vec<u8>> {
    let allowed = budget.read_allowance();
    let mut bytes = Vec::new();
    let read = source.take(allowed + 1).read_to_end(&mut bytes);
    budget.charge_read(bytes.len().min(sat(allowed)));
    read?;
    uncut(bytes, allowed)
}

/// Fails with `FileTooLarge` when the budget, not the file limit, cut `bytes` short.
fn uncut(bytes: Vec<u8>, allowed: u64) -> std::io::Result<Vec<u8>> {
    if allowed < MAX_FILE_BYTES && bytes.len() as u64 > allowed {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    Ok(bytes)
}

/// Scale a sound icon's PCM by the same factor eSpeak NG's `PlayWave` applies to
/// the `EMBED_I` (sound-icon) command: a `WCMD_WAVE` with 16-bit data and amp
/// `0x15` (21):
///
/// `out = sample * consonant_amp(26) * general_amplitude(55) >> 10 * 21 / 32`
/// (≈ 0.92×).
pub fn scale_icon_samples(samples: &[i16]) -> Vec<i16> {
    const CONSONANT_AMP: i32 = 26;
    const GENERAL_AMPLITUDE: i32 = 55;
    const AMP: i32 = 21;
    samples
        .iter()
        .map(|&s| {
            let v = (s as i32 * CONSONANT_AMP * GENERAL_AMPLITUDE) >> 10;
            sat((v * AMP / 32).clamp(-32768, 32767))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Text → pieces (the two trigger paths)
// ---------------------------------------------------------------------------

/// One unit of a piece-split input: a run of speakable text, or a sound-icon
/// event (index into the [`SoundIconTable`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Text to be synthesised normally.
    Text(String),
    /// Play the sound icon at this table index.
    Icon(usize),
}

/// Split `text` into speakable runs and sound-icon events.
///
/// Any character with a registered punctuation icon becomes a [`Piece::Icon`] (the character
/// itself is consumed).  With `markup`, SSML tags (`<audio src="…"/>` included) stay whole:
/// the clause reader loads the clip and the generator plays it (`EMBED_I`).
pub fn split_pieces(
    text: &str,
    table: &mut SoundIconTable,
    base_dir: &Path,
    markup: bool,
) -> Vec<Piece> {
    split_with(text, markup, &mut |c| table.lookup_punct(c, base_dir))
}

fn split_with(
    text: &str,
    markup: bool,
    lookup: &mut dyn FnMut(char) -> Option<usize>,
) -> Vec<Piece> {
    // C retries a failed load at every occurrence; one try per call still sees a file that appears later.
    let mut icons: HashMap<char, Option<usize>> = HashMap::new();
    let chars: Vec<char> = text.chars().collect();
    let mut pieces: Vec<Piece> = Vec::new();
    let mut cur = String::new();
    let mut i = 0;

    macro_rules! flush {
        () => {
            if !cur.is_empty() {
                pieces.push(Piece::Text(std::mem::take(&mut cur)));
            }
        };
    }

    while let Some(&c) = chars.get(i) {
        if markup
            && c == '<'
            && chars
                .get(i + 1)
                .is_some_and(|&c| c == '/' || c == '!' || c == '?' || c.is_alphabetic())
        {
            // C's ReadClause swallows a whole SSML tag up to `>` before any punctuation lookup.
            let rest = chars.get(i..).unwrap_or_default();
            let len = rest
                .iter()
                .position(|&c| c == '>')
                .map_or(rest.len(), |p| p + 1);
            cur.extend(rest.iter().take(len));
            i += len;
            continue;
        }
        if let Some(idx) = *icons.entry(c).or_insert_with(|| lookup(c)) {
            flush!();
            pieces.push(Piece::Icon(idx));
            i += 1;
            continue;
        }
        cur.push(c);
        i += 1;
    }
    flush!();
    pieces
}

// ---------------------------------------------------------------------------
// WAV decoding (robust: any bit depth / channels / sample rate)
// ---------------------------------------------------------------------------

/// Decode a WAV byte stream to mono 16-bit PCM at `target_rate` Hz.
///
/// Supports PCM (8/16/24/32-bit) and IEEE-float (32/64-bit), any channel count
/// (down-mixed to mono), and a source rate of 4 to 384 kHz (linearly resampled).
/// Fails if the result would exceed 32 Mi samples.
pub fn decode_wav_mono16(bytes: &[u8], target_rate: u32) -> Result<Vec<i16>> {
    decode_bounded(bytes, target_rate, MAX_TABLE_SAMPLES)
}

// `WAVE_FORMAT_EXTENSIBLE` keeps the real format tag in its SubFormat GUID at offset 24.
fn parse_fmt(body: &[u8], size: usize) -> Option<(u16, u16, u32, u16)> {
    let &[a0, a1, c0, c1, r0, r1, r2, r3, _, _, _, _, _, _, b0, b1, ref ext @ ..] = body else {
        return None;
    };
    let format = match ext {
        &[_, _, _, _, _, _, _, _, g0, g1, ..] if size >= 26 && [a0, a1] == [0xFE, 0xFF] => {
            u16::from_le_bytes([g0, g1])
        }
        _ => u16::from_le_bytes([a0, a1]),
    };
    Some((
        format,
        u16::from_le_bytes([c0, c1]),
        u32::from_le_bytes([r0, r1, r2, r3]),
        u16::from_le_bytes([b0, b1]),
    ))
}

fn decode_bounded(bytes: &[u8], target_rate: u32, max_samples: usize) -> Result<Vec<i16>> {
    let err = |m: &str| Error::InvalidData(format!("soundicon WAV: {m}"));
    if bytes.get(0..4) != Some(b"RIFF".as_slice()) || bytes.get(8..12) != Some(b"WAVE".as_slice()) {
        return Err(err("not a RIFF/WAVE file"));
    }

    let mut fmt: Option<(u16, u16, u32, u16)> = None; // (format, channels, rate, bits)
    let mut data: Option<&[u8]> = None;

    let mut pos = 12;
    while let Some(&[i0, i1, i2, i3, s0, s1, s2, s3, ..]) = bytes.get(pos..) {
        let size = u32::from_le_bytes([s0, s1, s2, s3]) as usize;
        let bs = pos + 8;
        let end = bs.saturating_add(size);
        let body = bytes.get(bs..end.min(bytes.len())).unwrap_or_default();
        match &[i0, i1, i2, i3] {
            b"fmt " if size >= 16 => {
                if let Some(parsed) = parse_fmt(body, size) {
                    fmt = Some(parsed);
                }
            }
            b"data" => data = Some(body),
            _ => {}
        }
        pos = end.saturating_add(size & 1); // chunks are word-aligned
    }

    let (af, channels, rate, bits) = fmt.ok_or_else(|| err("no fmt chunk"))?;
    let data = data.ok_or_else(|| err("no data chunk"))?;
    let channels = channels.max(1) as usize;
    if !SOURCE_RATES.contains(&rate) {
        return Err(err(&format!("implausible sample rate {rate}")));
    }
    let frames = (data.len() / usize::from(bits / 8).max(1)).div_ceil(channels);
    if resampled_len(frames, rate, target_rate) > max_samples {
        return Err(err("too long"));
    }

    // Decode to interleaved f32 in [-1, 1].
    let interleaved: Vec<f32> = match (af, bits) {
        (1, 8) => data.iter().map(|&b| (b as f32 - 128.0) / 128.0).collect(),
        (1, 16) => data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
            .collect(),
        (1, 24) => data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|c| {
                // little-endian signed 24-bit → sign-extend into i32
                let v = ((c[0] as i32) | ((c[1] as i32) << 8) | ((c[2] as i32) << 16)) << 8 >> 8;
                v as f32 / 8_388_608.0
            })
            .collect(),
        (1, 32) => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f32 / 2_147_483_648.0)
            .collect(),
        (3, 32) => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect(),
        (3, 64) => data
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| {
                sat(f64::from_le_bytes([
                    c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7],
                ]))
            })
            .collect(),
        _ => return Err(err(&format!("unsupported format tag {af} / {bits}-bit"))),
    };

    // Down-mix to mono.
    let mono: Vec<f32> = if channels <= 1 {
        interleaved
    } else {
        interleaved
            .chunks(channels)
            .map(|fr| fr.iter().sum::<f32>() / fr.len() as f32)
            .collect()
    };

    // Resample to the target rate.
    let resampled = resample_linear(&mono, rate, target_rate);

    Ok(resampled
        .iter()
        .map(|&v| sat((v.clamp(-1.0, 1.0) * 32767.0).round()))
        .collect())
}

/// What one render may still spend on sound icons: 32 Mi played samples and 256 MiB
/// of files read.  Clones share it.
#[derive(Debug, Clone)]
pub struct IconBudget(Arc<Mutex<Remaining>>);

#[derive(Debug)]
struct Remaining {
    samples: usize,
    bytes: u64,
}

impl Default for IconBudget {
    fn default() -> Self {
        IconBudget(Arc::new(Mutex::new(Remaining {
            samples: MAX_TABLE_SAMPLES,
            bytes: MAX_READ_BYTES,
        })))
    }
}

impl IconBudget {
    /// Takes `samples` from the budget; `false`, leaving it as it was, if they don't fit.
    pub fn take(&self, samples: usize) -> bool {
        let mut left = self.remaining();
        left.samples
            .checked_sub(samples)
            .map(|rest| left.samples = rest)
            .is_some()
    }

    fn can_read(&self) -> bool {
        self.remaining().bytes > 0
    }

    /// The longest file the next read may accept.
    fn read_allowance(&self) -> u64 {
        self.remaining().bytes.min(MAX_FILE_BYTES)
    }

    fn charge_read(&self, bytes: usize) {
        let mut left = self.remaining();
        left.bytes = left.bytes.saturating_sub(bytes as u64);
    }

    fn remaining(&self) -> MutexGuard<'_, Remaining> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn resampled_len(frames: usize, src_rate: u32, dst_rate: u32) -> usize {
    if src_rate == dst_rate || frames == 0 {
        return frames;
    }
    let scaled = frames as f64 * (dst_rate as f64 / src_rate as f64);
    sat::<f64, usize>(scaled.round()).max(1)
}

/// Linear resampler from `src_rate` to `dst_rate`.
fn resample_linear(input: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if src_rate == dst_rate || input.is_empty() {
        return input.to_vec();
    }
    let ratio = dst_rate as f64 / src_rate as f64;
    let out_len = resampled_len(input.len(), src_rate, dst_rate);
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_pos = i as f64 / ratio;
        let idx: usize = sat(src_pos.floor());
        let frac: f32 = sat(src_pos - idx as f64);
        let a = input.get(idx).copied().unwrap_or(0.0);
        let b = input.get(idx + 1).copied().unwrap_or(a);
        out.push(a + (b - a) * frac);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    /// Build a minimal PCM WAV from mono i16 samples at `rate`.
    fn make_wav(samples: &[i16], rate: u32, channels: u16) -> Vec<u8> {
        let bits = 16u16;
        let block_align = channels * bits / 8;
        let byte_rate = rate.saturating_mul(u32::from(block_align));
        let data_len = samples.len() * 2;
        let mut w = Vec::new();
        w.extend_from_slice(b"RIFF");
        w.extend_from_slice(&sat::<usize, u32>(36 + data_len).to_le_bytes());
        w.extend_from_slice(b"WAVE");
        w.extend_from_slice(b"fmt ");
        w.extend_from_slice(&16u32.to_le_bytes());
        w.extend_from_slice(&1u16.to_le_bytes()); // PCM
        w.extend_from_slice(&channels.to_le_bytes());
        w.extend_from_slice(&rate.to_le_bytes());
        w.extend_from_slice(&byte_rate.to_le_bytes());
        w.extend_from_slice(&block_align.to_le_bytes());
        w.extend_from_slice(&bits.to_le_bytes());
        w.extend_from_slice(b"data");
        w.extend_from_slice(&sat::<usize, u32>(data_len).to_le_bytes());
        for &s in samples {
            w.extend_from_slice(&s.to_le_bytes());
        }
        w
    }

    #[test]
    fn decode_16bit_mono_same_rate() {
        let samples: Vec<i16> = (0..100).map(|i| sat::<i32, i16>(i * 100)).collect();
        let wav = make_wav(&samples, 22_050, 1);
        let out = decode_wav_mono16(&wav, 22_050).unwrap();
        assert_eq!(out, samples);
    }

    #[test]
    fn decode_downmixes_stereo() {
        // L=1000, R=3000 → mono 2000.
        let stereo: Vec<i16> = vec![1000, 3000, 1000, 3000];
        let wav = make_wav(&stereo, 22_050, 2);
        let out = decode_wav_mono16(&wav, 22_050).unwrap();
        assert_eq!(out.len(), 2);
        assert!((out[0] - 2000).abs() <= 1, "downmix {}", out[0]);
    }

    #[test]
    fn decode_resamples_up() {
        let samples: Vec<i16> = vec![0; 100];
        let wav = make_wav(&samples, 11_025, 1);
        let out = decode_wav_mono16(&wav, 22_050).unwrap();
        // 11025 → 22050 doubles the sample count (± rounding).
        assert!(
            (sat::<usize, i32>(out.len()) - 200).abs() <= 2,
            "len {}",
            out.len()
        );
    }

    #[test]
    fn table_register_and_lookup() {
        let dir = Scratch::new();
        let path = dir.join("icon.wav");
        std::fs::write(&path, make_wav(&[500i16; 50], 22_050, 1)).unwrap();

        let mut table = SoundIconTable::new(22_050);
        let idx = table.register_punct('!', &path, &dir).unwrap();
        assert_eq!(table.lookup_punct('!', &dir), Some(idx));
        assert_eq!(table.lookup_punct('?', &dir), None);
        assert_eq!(table.samples(idx).len(), 50);
    }

    #[test]
    fn unloadable_files_take_no_slot() {
        let dir = std::env::temp_dir();
        let mut table = SoundIconTable::new(22_050);
        for n in 0..=N_SOUNDICON_TAB {
            assert!(table
                .load_file(format!("oxide-no-such-icon-{n}.wav"), &dir)
                .is_err());
        }
        assert!(table.is_empty());
    }

    #[test]
    fn a_punct_mapping_survives_a_load_failure() {
        let dir = std::env::temp_dir();
        let mut table = SoundIconTable::new(22_050);
        assert!(table
            .register_punct('!', "oxide-no-such-icon.wav", &dir)
            .is_err());
        assert_eq!(table.len(), 1);
        assert_eq!(table.lookup_punct('!', &dir), None);
    }

    fn scratch_dir() -> Scratch {
        let dir = Scratch::new();
        std::fs::create_dir(dir.join("d")).unwrap();
        dir
    }

    fn load_error(table: &mut SoundIconTable, path: &Path, base: &Path) -> String {
        table.load_file(path, base).unwrap_err().to_string()
    }

    #[cfg(unix)]
    #[test]
    fn a_device_file_is_not_read() {
        let mut table = SoundIconTable::new(22_050);
        let error = load_error(&mut table, Path::new("/dev/null"), Path::new("/"));
        assert!(error.contains("not a regular file"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn a_fifo_swapped_in_after_the_type_check_does_not_block_the_open() {
        let dir = scratch_dir();
        let pipe = dir.join("pipe.wav");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.is_ok_and(|status| status.success()));

        let (sent, opened) = std::sync::mpsc::channel();
        std::thread::spawn(move || sent.send(open_regular(&pipe).map(|file| file.is_none())));
        let refused = opened.recv_timeout(std::time::Duration::from_secs(10));

        assert!(matches!(refused, Ok(Ok(true))), "{refused:?}");
    }

    #[test]
    fn an_oversized_file_is_rejected() {
        let dir = scratch_dir();
        let path = dir.join("big.wav");
        std::fs::write(&path, make_wav(&[500i16; 50], 22_050, 1)).unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_len((16 << 20) + 1).unwrap();

        let mut table = SoundIconTable::new(22_050);
        let error = load_error(&mut table, &path, &dir);
        assert!(error.contains("too large"), "{error}");
    }

    #[test]
    fn a_read_is_charged_even_when_the_file_proves_too_long() {
        let budget = IconBudget::default();
        let endless = || std::io::repeat(0).take((16 << 20) + 100);
        for _ in 0..16 {
            assert!(budget.can_read());
            let read = read_charged(endless(), &budget).unwrap();
            assert_eq!(read.len(), (16 << 20) + 1);
        }

        assert!(!budget.can_read());
    }

    #[test]
    fn a_partly_spent_budget_caps_the_next_read() {
        let budget = IconBudget::default();
        budget.charge_read((256 << 20) - 1000);

        let mut source = std::io::Cursor::new(vec![0u8; 5000]);
        let read = read_charged(&mut source, &budget);

        assert!(read.is_err());
        assert_eq!(source.position(), 1001);
        assert!(!budget.can_read());
    }

    #[test]
    fn a_file_must_fit_what_is_left_of_the_read_budget() {
        let dir = scratch_dir();
        let (fits, over) = (dir.join("fits.wav"), dir.join("over.wav"));
        std::fs::write(&fits, [0u8; 1000]).unwrap();
        std::fs::write(&over, [0u8; 1001]).unwrap();
        let nearly_spent = || {
            let budget = IconBudget::default();
            budget.charge_read((256 << 20) - 1000);
            budget
        };

        assert_eq!(read_bounded(&fits, &nearly_spent()).unwrap().len(), 1000);
        let error = read_bounded(&over, &nearly_spent()).unwrap_err();
        assert!(error.to_string().contains("read limit"), "{error}");
    }

    #[test]
    fn a_table_stops_reading_clips_that_keep_failing() {
        let dir = scratch_dir();
        let junk = dir.join("junk.wav");
        let file = std::fs::File::create(&junk).unwrap();
        file.set_len(16 << 20).unwrap();
        let good = dir.join("good.wav");
        std::fs::write(&good, make_wav(&[500i16; 50], 22_050, 1)).unwrap();

        let mut table = SoundIconTable::new(22_050);
        for _ in 0..16 {
            let error = load_error(&mut table, &junk, &dir);
            assert!(error.contains("not a RIFF/WAVE file"), "{error}");
        }
        let error = load_error(&mut table, &good, &dir);

        assert!(error.contains("exceeds the read limit"), "{error}");
    }

    #[test]
    fn a_chunk_longer_than_the_file_ends_the_scan() {
        let mut bytes = b"RIFF\0\0\0\0WAVEjunk".to_vec();
        bytes.extend_from_slice(&u32::MAX.to_le_bytes());

        let error = decode_wav_mono16(&bytes, 22_050).unwrap_err().to_string();

        assert!(error.contains("no fmt chunk"), "{error}");
    }

    #[test]
    fn an_implausible_sample_rate_is_rejected() {
        for rate in [0, 1, 3_999, 384_001, u32::MAX] {
            let wav = make_wav(&[500i16; 100], rate, 1);
            assert!(decode_wav_mono16(&wav, 22_050).is_err(), "rate {rate}");
        }
        for rate in [4_000, 384_000] {
            let wav = make_wav(&[500i16; 100], rate, 1);
            assert!(decode_wav_mono16(&wav, 22_050).is_ok(), "rate {rate}");
        }
    }

    #[test]
    fn a_table_holds_a_bounded_amount_of_audio() {
        let dir = scratch_dir();
        std::fs::write(
            dir.join("a.wav"),
            make_wav(&vec![500i16; 4 << 20], 22_050, 1),
        )
        .unwrap();

        let mut table = SoundIconTable::new(22_050);
        let loaded = (1..=12)
            .filter(|&n| {
                let alias = format!("{}a.wav", "d/../".repeat(n));
                table.load_file(alias, &dir).is_ok()
            })
            .count();
        let held: usize = (0..table.len()).map(|i| table.samples(i).len()).sum();
        assert_eq!(loaded, 8);
        assert!(held <= 32 << 20, "{held}");
    }

    #[test]
    fn a_clip_that_resamples_to_one_sample_does_not_fit_a_full_table() {
        let wav = make_wav(&[500i16], 384_000, 1);
        let full = decode_bounded(&wav, 22_050, 0).map(|samples| samples.len());
        let one_left = decode_bounded(&wav, 22_050, 1).map(|samples| samples.len());
        assert!(full.is_err(), "{full:?}");
        assert_eq!(one_left.ok(), Some(1));
    }

    #[test]
    fn a_clip_longer_than_the_budget_once_resampled_is_rejected() {
        let wav = make_wav(&vec![500i16; 7 << 20], 4_000, 1);
        let error = decode_wav_mono16(&wav, 22_050).unwrap_err().to_string();
        assert!(error.contains("too long"), "{error}");
    }

    #[test]
    fn split_punctuation_icon() {
        let dir = Scratch::new();
        let path = dir.join("bell.wav");
        std::fs::write(&path, make_wav(&[300i16; 20], 22_050, 1)).unwrap();

        let mut table = SoundIconTable::new(22_050);
        let idx = table.register_punct('#', &path, &dir).unwrap();

        let pieces = split_pieces("a#b", &mut table, &dir, false);
        assert_eq!(
            pieces,
            vec![
                Piece::Text("a".into()),
                Piece::Icon(idx),
                Piece::Text("b".into())
            ]
        );
    }

    #[test]
    fn split_looks_each_character_up_once() {
        let mut asked = Vec::new();
        let pieces = split_with("a!b!a!", false, &mut |c| {
            asked.push(c);
            None
        });
        assert_eq!(asked, vec!['a', '!', 'b']);
        assert_eq!(pieces, vec![Piece::Text("a!b!a!".into())]);
    }

    #[test]
    fn scale_icon_reduces_amplitude() {
        let out = scale_icon_samples(&[10000, -10000]);
        // ≈ 0.916× (arithmetic shift floors negatives, so ±1 asymmetry is OK).
        assert!((out[0] - 9160).abs() < 200, "scaled {}", out[0]);
        assert!(
            (out[1] + out[0]).abs() <= 1,
            "asymmetric: {} vs {}",
            out[0],
            out[1]
        );
    }
}
