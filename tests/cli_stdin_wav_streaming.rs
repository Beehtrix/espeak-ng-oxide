// Speaking stdin or a FIFO `-f` to a WAV stream renders each line as C's `fgets` loop reads
// it, so audio reaches the reader while the input stays open. Expected sizes and FNV-1a 64
// hashes come from C espeak-ng f0fb11a8 fed `one\ntwo\n`.

#[path = "common/cli.rs"]
mod cli;
#[path = "common/fnv.rs"]
mod fnv;
#[cfg(unix)]
#[path = "common/scratch.rs"]
mod scratch;

use std::ffi::OsStr;
use std::io::{Read, Write};
use std::process::{Child, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(30);
const WAV_HEADER: usize = 44;

struct Reaped(Child);

impl Drop for Reaped {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

const CASES: [(&[&str], usize, u64); 2] = [
    (&["--stdout"], 55498, 0xf0eb_bc60_960e_00f8),
    (&["-x", "--stdout"], 55508, 0x65e3_8d4e_cb22_7eba),
];

fn spawn(args: &[&OsStr], stdin: Stdio) -> Reaped {
    Reaped(
        cli::espeak_cli()
            .args(args)
            .stdin(stdin)
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn"),
    )
}

fn forward_chunks(mut stdout: impl Read + Send + 'static) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = [0u8; 1 << 16];
        while let Ok(n @ 1..) = stdout.read(&mut buf) {
            if tx.send(buf[..n].to_vec()).is_err() {
                return;
            }
        }
    });
    rx
}

fn pcm_started(out: &[u8]) -> bool {
    out.windows(4)
        .position(|w| w == b"RIFF")
        .is_some_and(|riff| out.len() > riff + WAV_HEADER)
}

fn receive_pcm(rx: &mpsc::Receiver<Vec<u8>>, out: &mut Vec<u8>) {
    let deadline = Instant::now() + WAIT;
    while !pcm_started(out) {
        let left = deadline.saturating_duration_since(Instant::now());
        let chunk = rx
            .recv_timeout(left)
            .unwrap_or_else(|_| panic!("only {} bytes while stdin stayed open", out.len()));
        out.extend(chunk);
    }
}

fn receive_to_end(rx: &mpsc::Receiver<Vec<u8>>, out: &mut Vec<u8>) {
    let deadline = Instant::now() + WAIT;
    loop {
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(chunk) => out.extend(chunk),
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => panic!("stdout still open after {WAIT:?}"),
        }
    }
}

fn exit_status(child: &mut Child) -> ExitStatus {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(status) = child.try_wait().expect("try_wait") {
            return status;
        }
        assert!(Instant::now() < deadline, "still running after {WAIT:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn feed_two_lines(mut child: Reaped, mut input: impl Write) -> Vec<u8> {
    let rx = forward_chunks(child.0.stdout.take().expect("stdout"));
    let mut out = Vec::new();

    input.write_all(b"one\n").expect("write");
    input.flush().expect("flush");
    receive_pcm(&rx, &mut out);

    input.write_all(b"two\n").expect("write");
    drop(input);
    receive_to_end(&rx, &mut out);
    let status = exit_status(&mut child.0);
    assert!(status.success(), "{status}");
    out
}

fn os_args<'a>(args: &[&'a str]) -> Vec<&'a OsStr> {
    args.iter().map(|arg| OsStr::new(*arg)).collect()
}

#[test]
fn stdout_wav_carries_the_first_line_before_the_second_is_written() {
    for (args, len, hash) in CASES {
        let mut child = spawn(&os_args(args), Stdio::piped());
        let stdin = child.0.stdin.take().expect("stdin");
        let out = feed_two_lines(child, stdin);
        assert_eq!((out.len(), fnv::fnv1a(&out)), (len, hash), "{args:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_fifo_file_streams_each_line_even_with_stdin_flag() {
    let dir = scratch::Scratch::new();
    let fifo = dir.join("in.fifo");
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    assert!(made.expect("mkfifo").success());
    for (args, len, hash) in CASES {
        for stdin_flag in [&[][..], &["--stdin"][..]] {
            let mut all = os_args(args);
            all.extend(os_args(stdin_flag));
            all.extend([OsStr::new("-f"), fifo.as_os_str()]);
            let child = spawn(&all, Stdio::null());
            let input = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&fifo);
            let out = feed_two_lines(child, input.expect("open fifo"));
            assert_eq!((out.len(), fnv::fnv1a(&out)), (len, hash), "{all:?}");
        }
    }
}
