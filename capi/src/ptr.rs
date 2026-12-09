//! Every read of a caller-supplied pointer lives here.
//!
//! Each function takes a possibly-null pointer and returns `None` for null.
//! The caller of the exported C function guarantees that a non-null pointer
//! refers to a NUL-terminated buffer of the element type the C header names;
//! that is the same contract the C library relies on.

use std::ffi::{c_char, c_void, CStr};
use std::path::PathBuf;

use espeak_ng::{DecodeMode, Encoding, TextDecoder};

use crate::types::{WChar, CHARS_16BIT, CHARS_8BIT, CHARS_UTF8, CHARS_WCHAR};

/// # Safety
/// `p` is null or points to a NUL-terminated C string.
pub unsafe fn c_string(p: *const c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    Some(CStr::from_ptr(p).to_string_lossy().into_owned())
}

/// A copy of a file path.  Unix keeps its bytes; elsewhere invalid UTF-8 is replaced.
///
/// # Safety
/// `p` is null or points to a NUL-terminated C string.
pub unsafe fn c_path(p: *const c_char) -> Option<PathBuf> {
    if p.is_null() {
        return None;
    }
    Some(path_of(CStr::from_ptr(p)))
}

#[cfg(unix)]
fn path_of(text: &CStr) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(std::ffi::OsStr::from_bytes(text.to_bytes()))
}

#[cfg(not(unix))]
fn path_of(text: &CStr) -> PathBuf {
    PathBuf::from(text.to_string_lossy().into_owned())
}

/// At most `max` elements of the array at `p`; the flag says its terminator follows them.
///
/// # Safety
/// `p` points to a NUL-terminated array of `T`.
unsafe fn units<T: Copy + PartialEq + Default>(p: *const T, max: usize) -> (Vec<T>, bool) {
    let zero = T::default();
    let mut out = Vec::new();
    while out.len() < max {
        let unit = *p.add(out.len());
        if unit == zero {
            return (out, true);
        }
        out.push(unit);
    }
    (out, false)
}

/// # Safety
/// `p` is null or points to a NUL-terminated array of `T`.
unsafe fn terminated<T: Copy + PartialEq + Default>(p: *const T) -> Option<Vec<T>> {
    (!p.is_null()).then(|| units(p, usize::MAX).0)
}

/// The decoded start of a NUL-terminated text.
pub struct Window {
    pub text: String,
    /// The byte offset just past each character.
    pub ends: Vec<usize>,
    /// The window reaches the terminator.
    pub complete: bool,
}

impl Window {
    /// A window from each character and the number of `unit`-byte code units it took.
    fn new(chars: impl IntoIterator<Item = (char, usize)>, unit: usize, complete: bool) -> Window {
        let mut at = 0;
        let (text, ends) = chars
            .into_iter()
            .map(|(c, width)| {
                at += width * unit;
                (c, at)
            })
            .unzip();
        Window {
            text,
            ends,
            complete,
        }
    }

    /// The byte offset after `consumed` characters; `None` when they include the terminator.
    pub fn offset_after(&self, consumed: usize) -> Option<usize> {
        if consumed > self.ends.len() {
            return None;
        }
        Some(
            consumed
                .checked_sub(1)
                .and_then(|i| self.ends.get(i))
                .copied()
                .unwrap_or(0),
        )
    }
}

fn utf16_chars(units: &[u16]) -> impl Iterator<Item = (char, usize)> + '_ {
    char::decode_utf16(units.iter().copied())
        .map(|c| c.map_or((char::REPLACEMENT_CHARACTER, 1), |c| (c, c.len_utf16())))
}

#[cfg(windows)]
fn wide_chars(units: &[WChar]) -> impl Iterator<Item = (char, usize)> + '_ {
    utf16_chars(units)
}

#[cfg(not(windows))]
fn wide_chars(units: &[WChar]) -> impl Iterator<Item = (char, usize)> + '_ {
    units.iter().map(|&u| (scalar(u as u32), 1))
}

fn scalar(code: u32) -> char {
    char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
}

fn byte_chars(bytes: &[u8], encoding: Encoding, mode: DecodeMode) -> Vec<(char, usize)> {
    let Ok(mut decoder) = TextDecoder::terminated(bytes, encoding, mode) else {
        return Vec::new();
    };
    let mut left = bytes.len();
    std::iter::from_fn(|| {
        let c = decoder.next_codepoint()?;
        let width = left - decoder.remaining().len();
        left = decoder.remaining().len();
        Some((scalar(c), width))
    })
    .collect()
}

/// How the bytes of an `espeakCHARS_*` byte mode decode.
fn byte_encoding(mode: u32) -> (Encoding, DecodeMode) {
    match mode {
        CHARS_8BIT => (Encoding::Iso8859_1, DecodeMode::Strict),
        CHARS_UTF8 => (Encoding::Utf8, DecodeMode::Strict),
        _ => (Encoding::Iso8859_1, DecodeMode::Auto),
    }
}

/// The first `max` code units of the text at `p`, decoded as `textmode` says.
///
/// # Safety
/// `p` points to a NUL-terminated buffer of the width `textmode` names.
pub unsafe fn text_window(p: *const c_void, textmode: u32, max: usize) -> Window {
    match textmode & 7 {
        CHARS_WCHAR => {
            let (wide, complete) = units(p.cast::<WChar>(), max);
            Window::new(wide_chars(&wide), std::mem::size_of::<WChar>(), complete)
        }
        CHARS_16BIT => {
            let (wide, complete) = units(p.cast::<u16>(), max);
            Window::new(utf16_chars(&wide), std::mem::size_of::<u16>(), complete)
        }
        mode => byte_window(units(p.cast::<u8>(), max), mode),
    }
}

fn byte_window((bytes, complete): (Vec<u8>, bool), mode: u32) -> Window {
    let (encoding, decode) = byte_encoding(mode);
    Window::new(byte_chars(&bytes, encoding, decode), 1, complete)
}

fn decode_bytes(bytes: &[u8], encoding: Encoding, mode: DecodeMode) -> String {
    TextDecoder::terminated(bytes, encoding, mode)
        .map(|mut d| d.decode_to_string())
        .unwrap_or_else(|_| String::from_utf8_lossy(bytes).into_owned())
}

/// Read the text argument of `espeak_Synth` and friends, decoding it as the
/// `espeakCHARS_*` part of `flags` says.
///
/// # Safety
/// `p` is null or points to a NUL-terminated buffer of the flagged width.
pub unsafe fn text_arg(p: *const c_void, flags: u32) -> Option<String> {
    match flags & 0xf {
        CHARS_WCHAR => terminated(p.cast::<WChar>()).map(|w| wide_to_string(&w)),
        CHARS_16BIT => terminated(p.cast::<u16>()).map(|u| String::from_utf16_lossy(&u)),
        CHARS_8BIT => terminated(p.cast::<u8>())
            .map(|b| decode_bytes(&b, Encoding::Iso8859_1, DecodeMode::Strict)),
        CHARS_UTF8 => {
            terminated(p.cast::<u8>()).map(|b| decode_bytes(&b, Encoding::Utf8, DecodeMode::Strict))
        }
        _ => terminated(p.cast::<u8>())
            .map(|b| decode_bytes(&b, Encoding::Iso8859_1, DecodeMode::Auto)),
    }
}

fn wide_to_string(units: &[WChar]) -> String {
    #[cfg(windows)]
    {
        String::from_utf16_lossy(units)
    }
    #[cfg(not(windows))]
    {
        units
            .iter()
            .filter_map(|&u| char::from_u32(u as u32))
            .collect()
    }
}

/// # Safety
/// `p` is null or points to a NUL-terminated `wchar_t` array.
pub unsafe fn wide_list(p: *const WChar) -> Option<Vec<char>> {
    terminated(p).map(|w| wide_to_string(&w).chars().collect())
}

/// The selection criteria of an `espeak_VOICE` passed by the caller.
pub struct VoiceCriteria {
    pub name: Option<String>,
    pub identifier: Option<String>,
    pub language: Option<String>,
    pub gender: u8,
    pub age: u8,
    pub variant: u8,
}

/// # Safety
/// `spec` is null or points to a readable `espeak_VOICE` whose string fields
/// are null or NUL-terminated.
pub unsafe fn voice_criteria(spec: *const crate::types::EspeakVoice) -> Option<VoiceCriteria> {
    let s = spec.as_ref()?;
    Some(VoiceCriteria {
        name: c_string(s.name),
        identifier: c_string(s.identifier),
        language: c_string(s.languages),
        gender: s.gender,
        age: s.age,
        variant: s.variant,
    })
}

/// # Safety
/// `p` is null or points to a writable `T`.
pub unsafe fn write_out<T>(p: *mut T, value: T) {
    if !p.is_null() {
        p.write(value);
    }
}

/// Read the pointer a `const void **` points at.
///
/// # Safety
/// `pp` is null or points to a readable `*const c_void`.
pub unsafe fn read_ptr(pp: *const *const c_void) -> Option<*const c_void> {
    if pp.is_null() {
        None
    } else {
        Some(pp.read())
    }
}

/// # Safety
/// `pp` is null or points to a writable `*const c_void`.
pub unsafe fn write_ptr(pp: *mut *const c_void, value: *const c_void) {
    write_out(pp, value);
}
