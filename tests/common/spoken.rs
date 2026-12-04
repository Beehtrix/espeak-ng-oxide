#[path = "c_text.rs"]
pub mod c_text;
#[path = "fnv.rs"]
mod fnv;
#[path = "wav.rs"]
mod wav;

/// (options of the audio run only, what precedes the input in that run)
pub type Style<'a> = (&'a [&'a str], &'a [&'a str]);
/// What C writes: `-x`, `--ipa`, the sample byte count and the FNV-1a 64 of the samples.
pub type Written<'a> = (&'a str, &'a str, usize, u64);
/// (options of every run, input, what C writes)
pub type Case<'a> = (Vec<&'a str>, &'a str, Written<'a>);

fn difference(
    &(audio_options, separator): &Style<'_>,
    (options, input, want): Case<'_>,
) -> Option<String> {
    let quiet = |flag| c_text::text(&[options.as_slice(), &["-q", flag]].concat(), input);
    let audio = wav::wav_samples(
        &[options.as_slice(), audio_options].concat(),
        &[separator, &[input]].concat(),
    );
    let (x, ipa) = (quiet("-x"), quiet("--ipa"));
    let got = (x.as_str(), ipa.as_str(), audio.len(), fnv::fnv1a(&audio));
    (got != want).then(|| format!("{options:?} {input:?}:\n  got {got:?}\n  C   {want:?}"))
}

/// Panics with every case that differs from C.
pub fn assert_spoken<'a>(style: Style<'_>, cases: impl IntoIterator<Item = Case<'a>>) {
    let bad: Vec<String> = cases
        .into_iter()
        .filter_map(|case| difference(&style, case))
        .collect();
    assert!(bad.is_empty(), "differs from C:\n{}", bad.join("\n"));
}
