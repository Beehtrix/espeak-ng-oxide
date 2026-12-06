//! `synthesize::tempo` against C `sonic` (`sonicSetSpeed`, `sonicSetPitch`, quality 0).
//!
//! Opt-in: `SONIC_SRC=<dir with sonic.c and sonic.h> cargo test --release --test sonic_oracle -- --ignored --nocapture`.
//! The port is a pitch-synchronous overlap-add, not a transliteration of sonic, so the
//! comparison is on length, fundamental frequency and level, not on samples.

mod repo_data;

use espeak_ng::synthesize::tempo::{change_pitch, change_tempo};
use espeak_ng::EspeakNg;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const RATE: u32 = 22_050;
const MIN_F0_HZ: usize = 60;
const MAX_F0_HZ: usize = 1_000;
const SONIC_QUALITY: &str = "0";

fn sonic_src() -> PathBuf {
    let dir = std::env::var("SONIC_SRC").expect("SONIC_SRC must name the sonic source directory");
    let dir = PathBuf::from(dir);
    for file in ["sonic.c", "sonic.h"] {
        assert!(dir.join(file).is_file(), "{} missing in SONIC_SRC", file);
    }
    dir
}

fn build_driver(src: &Path) -> PathBuf {
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("sonic_driver");
    let status = Command::new("cc")
        .args(["-O2", "-o"])
        .arg(&out)
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/sonic/driver.c"))
        .arg(src.join("sonic.c"))
        .arg("-I")
        .arg(src)
        .arg("-lm")
        .status()
        .expect("cc must run");
    assert!(status.success(), "building the sonic driver failed");
    out
}

fn spawn_driver(driver: &Path, speed: f64, pitch: f64) -> Child {
    Command::new(driver)
        .args([RATE.to_string(), speed.to_string(), pitch.to_string()])
        .arg(SONIC_QUALITY)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("driver must start")
}

fn to_bytes(pcm: &[i16]) -> Vec<u8> {
    pcm.iter().flat_map(|s| s.to_le_bytes()).collect()
}

fn from_bytes(bytes: &[u8]) -> Vec<i16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes(*b))
        .collect()
}

fn run_c(driver: &Path, pcm: &[i16], speed: f64, pitch: f64) -> Vec<i16> {
    let mut child = spawn_driver(driver, speed, pitch);
    let mut stdin = child.stdin.take().expect("stdin");
    let bytes = to_bytes(pcm);
    let writer = std::thread::spawn(move || stdin.write_all(&bytes));
    let out = child.wait_with_output().expect("driver output");
    let written = writer.join().expect("writer thread");
    assert!(out.status.success(), "driver failed");
    written.expect("write to driver");
    from_bytes(&out.stdout)
}

fn tone(f0: f64, secs: f64) -> Vec<i16> {
    let n = (RATE as f64 * secs) as usize;
    (0..n)
        .map(|i| {
            let t = i as f64 / RATE as f64;
            let v: f64 = (1..=6)
                .map(|h| (2.0 * std::f64::consts::PI * f0 * h as f64 * t).sin() / h as f64)
                .sum();
            (v * 6000.0) as i16
        })
        .collect()
}

fn speech() -> Vec<i16> {
    let engine = repo_data::load(|dir| EspeakNg::builder().voice("en").data_dir(dir).build())
        .expect("espeak-ng-data must be present");
    assert_eq!(engine.sample_rate(), RATE);
    let pcm = engine
        .synth("The quick brown fox jumps over the lazy dog, and then it sleeps.")
        .expect("synth")
        .0;
    assert!(!pcm.is_empty(), "synthesis returned no audio");
    pcm.to_vec()
}

fn rms(s: &[i16]) -> f64 {
    (s.iter().map(|&v| (v as f64).powi(2)).sum::<f64>() / s.len().max(1) as f64).sqrt()
}

fn autocorrelation(mid: &[i16], lag: usize) -> f64 {
    let products = mid
        .iter()
        .zip(&mid[lag..])
        .map(|(&a, &b)| a as f64 * b as f64);
    products.sum::<f64>() / (mid.len() - lag) as f64
}

fn max_of(scores: &[f64]) -> f64 {
    scores.iter().cloned().fold(f64::MIN, f64::max)
}

fn first_peak_offset(scores: &[f64]) -> usize {
    let threshold = 0.9 * max_of(scores);
    let first = scores
        .iter()
        .position(|&s| s >= threshold)
        .expect("a lag reaches the peak");
    let window = &scores[first..(first + 8).min(scores.len())];
    let top = max_of(window);
    first
        + window
            .iter()
            .position(|&s| s == top)
            .expect("top in window")
}

fn f0(s: &[i16]) -> f64 {
    let mid = &s[s.len() / 4..s.len() * 3 / 4];
    let (lo, hi) = (RATE as usize / MAX_F0_HZ, RATE as usize / MIN_F0_HZ);
    let scores: Vec<f64> = (lo..hi).map(|lag| autocorrelation(mid, lag)).collect();
    RATE as f64 / (lo + first_peak_offset(&scores)) as f64
}

struct Row {
    label: String,
    len_ratio: f64,
    f0_ratio: f64,
    rms_ratio: f64,
}

fn compare(label: &str, port: &[i16], c: &[i16]) -> Row {
    assert!(!c.is_empty() && !port.is_empty(), "{label}: empty output");
    Row {
        label: label.to_string(),
        len_ratio: port.len() as f64 / c.len() as f64,
        f0_ratio: f0(port) / f0(c),
        rms_ratio: rms(port) / rms(c),
    }
}

fn tempo_row(driver: &Path, name: &str, pcm: &[i16], speed: f64) -> Row {
    let port = change_tempo(pcm, speed, RATE);
    let c = run_c(driver, pcm, speed, 1.0);
    compare(&format!("{name} tempo {speed}"), &port, &c)
}

fn pitch_row(driver: &Path, name: &str, pcm: &[i16], pitch: f64) -> Row {
    let port = change_pitch(pcm, pitch, RATE);
    let c = run_c(driver, pcm, 1.0, pitch);
    compare(&format!("{name} pitch {pitch}"), &port, &c)
}

fn rows_for(driver: &Path, name: &str, pcm: &[i16]) -> Vec<Row> {
    let tempo = [0.5, 0.75, 1.5, 2.0].map(|s| tempo_row(driver, name, pcm, s));
    let pitch = [0.7, 1.4, 2.0].map(|p| pitch_row(driver, name, pcm, p));
    tempo.into_iter().chain(pitch).collect()
}

fn print_table(rows: &[Row]) {
    println!("{:<22} {:>8} {:>8} {:>8}", "case", "len", "f0", "rms");
    for r in rows {
        let (l, f, m) = (r.len_ratio, r.f0_ratio, r.rms_ratio);
        println!("{:<22} {l:>8.3} {f:>8.3} {m:>8.3}", r.label);
    }
}

fn out_of_bounds(r: &Row) -> bool {
    !(0.95..1.05).contains(&r.len_ratio)
        || !(0.97..1.03).contains(&r.f0_ratio)
        || !(0.8..1.25).contains(&r.rms_ratio)
}

#[test]
fn f0_separates_an_octave() {
    let low = f0(&tone(210.0, 2.0));
    let high = f0(&tone(420.0, 2.0));
    assert!((low - 210.0).abs() < 5.0, "210 Hz measured as {low}");
    assert!((high - 420.0).abs() < 10.0, "420 Hz measured as {high}");
}

#[test]
#[ignore = "needs SONIC_SRC and cc"]
fn tempo_and_pitch_track_c_sonic() {
    let driver = build_driver(&sonic_src());
    let signals = [
        ("tone120", tone(120.0, 2.0)),
        ("tone210", tone(210.0, 2.0)),
        ("speech", speech()),
    ];
    let rows: Vec<Row> = signals
        .iter()
        .flat_map(|(name, pcm)| rows_for(&driver, name, pcm))
        .collect();
    print_table(&rows);
    let bad: Vec<&str> = rows
        .iter()
        .filter(|r| out_of_bounds(r))
        .map(|r| r.label.as_str())
        .collect();
    assert!(bad.is_empty(), "port diverges from C sonic: {bad:?}");
}
