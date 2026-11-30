// Byte-for-byte WAV parity of the CLI with C.

use std::path::Path;

#[path = "fnv.rs"]
mod fnv;
#[path = "wav.rs"]
mod wav;

/// (CLI options, text, C sample count, C FNV-1a 64 of the sample bytes)
pub type Case<'a> = (&'a [&'a str], &'a str, usize, u64);

fn difference(&(args, text, samples, hash): &Case<'_>) -> Option<String> {
    let pcm = wav::wav_samples(args, &[text]);
    (pcm.len() / 2 != samples || fnv::fnv1a(&pcm) != hash)
        .then(|| format!("{args:?} {text:?}: {} samples (C {samples})", pcm.len() / 2))
}

/// Panics with every case whose audio differs from C.
pub fn check(cases: &[Case<'_>]) {
    if !Path::new("espeak-ng-data/en_dict").exists() {
        eprintln!("[SKIP] no data");
        return;
    }
    let bad: Vec<String> = cases.iter().filter_map(difference).collect();
    assert!(bad.is_empty(), "differs from C:\n{}", bad.join("\n"));
}
