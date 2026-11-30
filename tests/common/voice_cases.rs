// WAV parity cases that name only a voice.

#[path = "pcm_cases.rs"]
mod pcm_cases;

/// Like `pcm_cases::check` for (voice, text, C sample count, C FNV-1a 64 of the sample bytes).
pub fn check_voices(cases: &[(&str, &str, usize, u64)]) {
    let options: Vec<[&str; 2]> = cases.iter().map(|case| ["-v", case.0]).collect();
    let cases: Vec<pcm_cases::Case<'_>> = cases
        .iter()
        .zip(&options)
        .map(|(&(_, text, samples, hash), args)| (args.as_slice(), text, samples, hash))
        .collect();
    pcm_cases::check(&cases);
}
