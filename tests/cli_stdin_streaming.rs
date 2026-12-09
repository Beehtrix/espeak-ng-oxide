// Default stdin mode announces each line as it arrives, as C's `fgets` loop
// does, instead of waiting for EOF.

#[path = "common/cli.rs"]
mod cli;
mod repo_data;

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Stdio};
use std::sync::mpsc;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(30);

struct Reaped(Child);

impl Drop for Reaped {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn spawn() -> Reaped {
    Reaped(
        cli::espeak_cli()
            .args(["-q", "--ipa", "-v", "en"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn"),
    )
}

fn data_present() -> bool {
    repo_data::load(|dir| std::fs::metadata(dir.join("en_dict"))).is_some()
}

fn run_to_eof(input: &[u8]) -> String {
    let mut child = spawn();
    let mut stdin = child.0.stdin.take().expect("stdin");
    let mut stdout = child.0.stdout.take().expect("stdout");
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut out = String::new();
        let _ = stdout.read_to_string(&mut out);
        let _ = tx.send(out);
    });
    stdin.write_all(input).expect("write");
    drop(stdin);
    rx.recv_timeout(WAIT).expect("output before the timeout")
}

#[test]
fn the_first_line_is_announced_before_the_second_is_written() {
    if !data_present() {
        return;
    }
    let mut child = spawn();
    let mut stdin = child.0.stdin.take().expect("stdin");
    let mut out = BufReader::new(child.0.stdout.take().expect("stdout"));
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for _ in 0..2 {
            let mut line = String::new();
            if out.read_line(&mut line).is_err() || tx.send(line).is_err() {
                return;
            }
        }
    });

    stdin.write_all(b"one\n").expect("write");
    stdin.flush().expect("flush");
    let first = rx
        .recv_timeout(WAIT)
        .expect("no output for the first line while stdin stayed open");
    assert_eq!(first.trim(), "wˈɒn");

    stdin.write_all(b"two\n").expect("write");
    drop(stdin);
    let second = rx.recv_timeout(WAIT).expect("second line");
    assert_eq!(second.trim(), "tˈuː");
}

#[test]
fn a_final_line_without_a_newline_is_announced() {
    if !data_present() {
        return;
    }
    assert_eq!(run_to_eof(b"one").trim(), "wˈɒn");
}

#[test]
fn a_line_past_999_bytes_is_split_without_losing_words() {
    if !data_present() {
        return;
    }
    let line = format!("{}\n", "one, ".repeat(300));
    let out = run_to_eof(line.as_bytes());
    assert_eq!(out.matches("wˈɒn").count(), 300);
}
