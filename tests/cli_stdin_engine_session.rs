// The command line calls `espeak_Synth` once per stdin line: embedded commands and synth state
// run on into the next line (`SpeakNextClause`), but each call resets the SSML stack
// (`InitText2`). Expected sizes and FNV-1a 64 hashes come from C espeak-ng f0fb11a8.

#[path = "common/cli.rs"]
mod cli;
#[path = "common/fnv.rs"]
mod fnv;

use std::io::Write;
use std::process::Stdio;

const CASES: [(&[&str], &[u8], usize, u64); 6] = [
    (
        &["--stdout"],
        b"\x0130S hello\nworld\n",
        154_968,
        0x59a7_1244_c0d0_5a21,
    ),
    (
        &["-x", "--stdout"],
        b"\x0130S hello\nworld\n",
        154_982,
        0x4c39_fa19_9a07_fd61,
    ),
    (
        &["--stdout"],
        b"\x0190P hello\nworld\n",
        63_720,
        0xe4b5_399c_8ba8_c9dd,
    ),
    (
        &["-m", "--stdout"],
        b"<speak>hello\n</speak>\n",
        31_948,
        0x5559_0589_1a43_fcb1,
    ),
    (
        &["-m", "--stdout"],
        b"<speak><prosody rate=\"slow\">hello\nworld</prosody></speak>\n",
        84_936,
        0xd69a_3895_19a9_2183,
    ),
    (
        &["-m", "-x", "--stdout"],
        b"\x0130S hello\nworld\n",
        154_982,
        0x4c39_fa19_9a07_fd61,
    ),
];

fn speak(args: &[&str], input: &[u8]) -> Vec<u8> {
    let mut child = cli::espeak_cli()
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    let mut stdin = child.stdin.take().expect("stdin");
    stdin.write_all(input).expect("write");
    drop(stdin);
    let out = child.wait_with_output().expect("wait");
    assert!(out.status.success(), "{args:?}: {}", out.status);
    out.stdout
}

#[test]
fn stdin_lines_carry_embedded_and_synth_state_but_not_ssml_as_espeak_synth_does() {
    for (args, input, len, hash) in CASES {
        let out = speak(args, input);
        assert!(!out.is_empty(), "{args:?} {input:?}");
        assert_eq!(
            (out.len(), fnv::fnv1a(&out)),
            (len, hash),
            "{args:?} {input:?}"
        );
    }
}
