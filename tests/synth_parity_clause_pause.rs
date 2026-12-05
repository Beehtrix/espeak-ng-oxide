// tests/synth_parity_clause_pause.rs
//
// The pause of a clause that has no words, and of the last clause of the text,
// against C espeak-ng master (f0fb11a8): sample counts and FNV-1a hashes of
// the sample bytes were measured from the C binary with `-w`.

mod repo_data;

#[path = "common/pcm_cases.rs"]
mod pcm_cases;

use pcm_cases::check;

/// (args, text, C sample count, C FNV-1a of the sample bytes)
const CASES: &[(&[&str], &str, usize, u64)] = &[
    (&["-v", "en"], ".", 154, 0xc10fa6af0a66b7b5),
    (&["-v", "en"], "hello . .", 15952, 0x0a594482a775c19e),
    (&["-v", "en"], "hello . . .", 15952, 0x0a594482a775c19e),
    (&["-v", "en"], "hello , .", 12668, 0xf86c498e05bf413c),
    (&["-v", "en"], "hello ; .", 14344, 0x5d7abc389b92bfbc),
    (&["-v", "en"], "hello ! .", 16939, 0x527b099dcffe8e4e),
    (&["-v", "de"], "Guten Tag . .", 22224, 0x9eaf785c4e7723a1),
    (
        &["-v", "en", "-z"],
        "hello world",
        16192,
        0x3589dad743071683,
    ),
    (&["-v", "en", "-z"], "hello.", 9315, 0x964da1f12970872e),
];

#[test]
fn empty_and_final_clause_pauses_match_c() {
    check(CASES);
}
