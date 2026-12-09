//! C ABI behaviour compared with the reference C library: every expected
//! string is what `tests/c/findings_probe.c` prints when linked against it.
#![cfg(target_os = "linux")]

mod common;

use common::*;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

fn probe() -> &'static PathBuf {
    static PROBE: OnceLock<PathBuf> = OnceLock::new();
    PROBE.get_or_init(|| {
        let dist = dist_dir();
        let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("findings_probe");
        let rpath = format!("-Wl,-rpath,{}", dist.display());
        let libdir = format!("-L{}", dist.display());
        let source = manifest_dir().join("tests/c/findings_probe.c");
        compile_c(&source, &out, &[&libdir, "-lespeak-ng", &rpath]);
        out
    })
}

fn run_in(data: &Path, args: &[&OsStr]) -> String {
    String::from_utf8_lossy(&run_bytes_in(data, args)).into_owned()
}

fn run_bytes_in(data: &Path, args: &[&OsStr]) -> Vec<u8> {
    let out = Command::new(probe())
        .args(args)
        .env("ESPEAK_DATA_PATH", data)
        .output()
        .expect("run probe");
    assert!(out.status.success(), "probe failed: {:?}", out.status);
    out.stdout
}

fn run(args: &[&str]) -> String {
    let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
    run_in(&data_root(), &args)
}

#[track_caller]
fn assert_probe(args: &[&str], want: &str) {
    if !have_data() {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    }
    assert_eq!(run(args), want, "{args:?}");
}

// ---------------------------------------------------------------- voices

#[test]
fn current_voice_reports_a_selected_variant() {
    assert_probe(
        &["voice", "en+m3", "en+3", "en-us+f2", "gmw/en+m3", "de+12"],
        "set en+m3=0 id=gmw/en+m3 name=English (Great Britain) langs=2:en-gb,2:en, gender=1\n\
         set en+3=0 id=gmw/en+m3 name=English (Great Britain) langs=2:en-gb,2:en, gender=1\n\
         set en-us+f2=0 id=gmw/en-US+f2 name=English (America) langs=2:en-us,3:en, gender=2\n\
         set gmw/en+m3=0 id=gmw/en+m3 name=English (Great Britain) langs=2:en-gb,2:en, gender=1\n\
         set de+12=0 id=gmw/de+f2 name=German langs=5:de, gender=2\n",
    );
}

#[test]
fn current_voice_gender_changes_only_on_a_gender_line() {
    assert_probe(
        &[
            "gender",
            "fr+klatt",
            "en+nonexist",
            "en+m3",
            "en+nonexist",
            "fr+klatt",
            "en+f2",
            "fr+nonexist",
        ],
        "gender=0\ngender=0\ngender=0\ngender=1\ngender=1\ngender=1\ngender=2\ngender=2\n",
    );
}

// C cuts a voice file path at 59 bytes, so the expectation is its output for a
// short data directory.
#[test]
fn selecting_a_voice_file_without_a_gender_line_keeps_the_gender() {
    if !have_data() {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    }
    let file = format!("file:{}/lang/gmw/en", data_root().display());
    assert_eq!(
        run(&["gender", "fr", &file, "en+f2", &file]),
        "gender=0\ngender=0\ngender=0\ngender=2\ngender=2\n",
    );
}

// C writes trace lines to the unbuffered `stderr`, so they survive an abort.
#[test]
fn trace_lines_reach_stderr_before_an_abort() {
    if !have_data() {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    }
    let out = Command::new(probe())
        .args(["traceabort", "en", "hello world"])
        .env("ESPEAK_DATA_PATH", data_root())
        .output()
        .expect("run probe");
    assert!(!out.status.success(), "the probe aborts");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("h@l'oU"), "no trace lines on stderr: {err:?}");
}

// ------------------------------------------------------ SetVoiceByProperties

#[test]
fn properties_rank_voices_by_gender_age_and_variant_like_c() {
    let cases: [([&str; 5], &str); 12] = [
        (
            ["-", "en", "0", "0", "0"],
            "status=0 English (Great Britain)|gmw/en|0|0\n",
        ),
        (
            ["-", "en", "1", "0", "0"],
            "status=0 English (Great Britain)|gmw/en|0|0\n",
        ),
        (
            ["-", "en", "2", "0", "0"],
            "status=0 English (Great Britain)|gmw/en+f2|2|0\n",
        ),
        (
            ["-", "en", "2", "0", "2"],
            "status=0 English (Great Britain)|gmw/en+f4|2|0\n",
        ),
        (
            ["-", "en", "0", "8", "0"],
            "status=0 English (Great Britain)|gmw/en+f2|2|0\n",
        ),
        (
            ["-", "en", "0", "70", "0"],
            "status=0 English (Great Britain)|gmw/en+m1|1|70\n",
        ),
        (
            ["-", "fr", "2", "0", "0"],
            "status=0 French (France)|roa/fr+f2|2|0\n",
        ),
        (
            ["-", "de", "2", "30", "3"],
            "status=0 German|gmw/de+f1|2|70\n",
        ),
        (
            ["en", "-", "2", "0", "0"],
            "status=0 English (Great Britain)|gmw/en+f2|2|0\n",
        ),
        (
            ["-", "en-us", "2", "0", "0"],
            "status=0 English (America)|gmw/en-US+f2|2|0\n",
        ),
        (
            ["-", "en-gb", "1", "0", "1"],
            "status=0 English (Great Britain)|gmw/en+m2|1|0\n",
        ),
        (["-", "zz", "0", "0", "0"], "status=2\n"),
    ];
    for (spec, want) in cases {
        let args = ["props", spec[0], spec[1], spec[2], spec[3], spec[4]];
        assert_probe(&args, want);
    }
}

#[test]
fn an_mbrola_identifier_keeps_mbrola_voices_among_the_candidates() {
    assert_probe(
        &["props", "english-mb-en1", "-", "1", "0", "0", "mb/mb-en1"],
        "status=0 english-mb-en1|mb/mb-en1|1|0\n",
    );
    assert_probe(
        &["props", "english-mb-en1", "-", "1", "0", "0"],
        "status=0 English (Great Britain)|gmw/en|0|0\n",
    );
}

// ------------------------------------------------------ TextToPhonemes

const WIDE_WANT: &str = "[w,0n] term=41014 next=6\n\
    [t'u:] term=480028 next=11\n\
    [Tr'i:] term=82028 next=18\n\
    [f'o@] term=90028 next=-1\n";

#[test]
fn phonemes_walk_every_clause_of_wide_character_text() {
    assert_probe(&["ttp", "en", "3", "0", "One, two. Three? Four"], WIDE_WANT);
}

// C measures 16-bit input with a byte `strlen` and reads nothing; the port walks
// the code units, so the expectation is C's wide-character output.
#[test]
fn phonemes_walk_every_clause_of_16_bit_text() {
    assert_probe(&["ttp", "en", "4", "0", "One, two. Three? Four"], WIDE_WANT);
}

fn assert_bytes(textmode: &str, text: &[u8], want: &str) {
    if !have_data() {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    }
    let args = ["ttp", "en", textmode, "0"].map(OsStr::new);
    let args: Vec<&OsStr> = args.into_iter().chain([OsStr::from_bytes(text)]).collect();
    assert_eq!(run_in(&data_root(), &args), want);
}

#[test]
fn phonemes_resume_at_the_byte_after_each_8_bit_clause() {
    assert_bytes(
        "2",
        b"Caf\xe9, d\xe9j\xe0 vu. Next one. End",
        "[kaf'eI] term=41014 next=7\n\
         [d,eIZA: v'u:] term=480028 next=16\n\
         [n'Ekst w,0n] term=480028 next=26\n\
         ['End] term=90028 next=-1\n",
    );
}

#[test]
fn phonemes_resume_at_the_byte_after_a_clause_with_invalid_utf8() {
    if !have_data() {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    }
    let text = b"Caf\xe9, d\xc3\xa9j\xc3\xa0 vu. Next \xc3\xa9t\xc3\xa9. End";
    let args = ["ttp", "en", "0", "0"].map(OsStr::new);
    let args: Vec<&OsStr> = args.into_iter().chain([OsStr::from_bytes(text)]).collect();
    let got = run_in(&data_root(), &args);
    let offsets: Vec<&str> = got.lines().filter_map(|l| l.rsplit('=').next()).collect();
    assert_eq!(offsets, ["7", "18", "30", "-1"], "{got}");
}

#[test]
fn phonemes_end_clauses_where_the_engine_does() {
    assert_probe(
        &[
            "ttp",
            "en",
            "1",
            "0",
            "Dr. Smith came. Wait... what? Yes!\nNew line, here (done).",
        ],
        "[d'0kt3] term=480028 next=5\n\
         [sm'IT k'eIm] term=480028 next=17\n\
         [w'eIt] term=24901e next=25\n\
         [w,0t] term=82028 next=31\n\
         [j'Es] term=8302d next=36\n\
         [nj'u: l'aIn] term=41014 next=46\n\
         [h'i@3_:_: d'Vn] term=480028 next=-1\n",
    );
}

#[test]
fn phonemes_follow_a_voice_change_inside_a_run() {
    assert_probe(
        &[
            "ttp",
            "en",
            "1",
            "0",
            "One two. Three four. Five six.",
            "1",
            "de",
        ],
        "[w'0n t'u:] term=480028 next=10\n\
         [tr'e: f'u:r] term=480028 next=22\n\
         [f'i:v@ z'Iks] term=480028 next=-1\n",
    );
}

#[test]
fn phonemes_follow_a_word_gap_change_inside_a_run() {
    assert_probe(
        &[
            "ttp",
            "en",
            "1",
            "0",
            "One, two. Three, four. Five, six.",
            "1",
            "param:7:20",
        ],
        "[w,0n] term=41014 next=6\n\
         [t'u:_] term=480028 next=11\n\
         [Tr'i:_] term=41014 next=18\n\
         [f'o@_] term=480028 next=24\n\
         [f'aIv_] term=41014 next=30\n\
         [s'Iks_] term=480028 next=-1\n",
    );
}

#[test]
fn phonemes_read_double_brackets_as_the_last_synth_asked() {
    assert_probe(
        &["switched", "en", "[[ma]] say [[k]]", "0x101", "0x1"],
        "[_:_:m'A:_:_: s'eI_:_: k'eI]\n[ma s'eI k]\n[_:_:m'A:_:_: s'eI_:_: k'eI]\n",
    );
}

// ------------------------------------------------------------ Synth_Mark

const SPEAK_FLAGS: &str = "0x1011";

#[test]
fn synth_mark_starts_at_the_mark_element_not_a_matching_attribute() {
    assert_probe(
        &["mark", "en", SPEAK_FLAGS, "m", "<speak><voice name=\"m\">Hello.</voice> One two. <mark name='m'/> Three four. <mark name=\"b\"/> Five.</speak>"],
        "ev 1 pos=65 len=5 sample=0 num=4\n\
         ev 1 pos=71 len=5 sample=4955 num=5\n\
         ev 5 pos=94 len=0 sample=19483 num=2\n\
         ev 2 pos=95 len=0 sample=19483 num=3\n\
         ev 1 pos=95 len=3 sample=19483 num=6\n\
         ev 5 pos=105 len=0 sample=35503 num=3\n\
         ev 5 pos=106 len=0 sample=35657 num=3\n\
         result=0 samples=35657\n",
    );
}

#[test]
fn synth_mark_speaks_nothing_when_the_mark_is_absent() {
    assert_probe(
        &[
            "mark",
            "en",
            SPEAK_FLAGS,
            "de",
            "<speak><voice name=\"de\">Hallo.</voice> One two.</speak>",
        ],
        "result=0 samples=0\n",
    );
}

#[test]
fn synth_mark_inside_a_voice_element_reads_the_markup_before_it() {
    assert_probe(
        &["mark", "en", SPEAK_FLAGS, "m", "<speak><voice name=\"de\">Hallo <mark name=\"m\"/> Welt.</voice> One two three.</speak>"],
        "ev 1 pos=48 len=5 sample=0 num=2\n\
         ev 5 pos=62 len=0 sample=14988 num=1\n\
         ev 2 pos=63 len=0 sample=14988 num=2\n\
         ev 1 pos=63 len=2 sample=14988 num=3\n\
         ev 1 pos=66 len=3 sample=19790 num=4\n\
         ev 1 pos=70 len=5 sample=24399 num=5\n\
         ev 5 pos=82 len=0 sample=37868 num=2\n\
         ev 5 pos=83 len=0 sample=38022 num=2\n\
         result=0 samples=38022\n",
    );
}

// -------------------------------------------------------- start position

#[test]
fn a_start_position_inside_a_tag_leaves_the_markup_whole() {
    assert_probe(
        &[
            "synth",
            "en",
            SPEAK_FLAGS,
            "12",
            "1",
            "<speak><prosody rate=\"x-slow\">one two</prosody> three four. five six.</speak>",
        ],
        "ev 1 pos=31 len=3 sample=0 num=2\n\
         ev 1 pos=35 len=3 sample=8447 num=3\n\
         ev 1 pos=49 len=5 sample=15829 num=4\n\
         ev 1 pos=55 len=4 sample=20815 num=5\n\
         ev 1 pos=60 len=1 sample=26065 num=6\n\
         ev 1 pos=66 len=3 sample=32834 num=7\n\
         ev 5 pos=76 len=0 sample=48188 num=1\n\
         ev 5 pos=77 len=0 sample=48342 num=1\n\
         samples=48342\n",
    );
}

#[test]
fn a_start_position_past_the_end_speaks_nothing() {
    assert_probe(
        &["synth", "en", "0x1001", "100", "1", "One two. Three four."],
        "samples=0\n",
    );
}

#[test]
fn a_character_position_starts_at_the_next_word_and_keeps_text_positions() {
    assert_probe(
        &[
            "synth",
            "en",
            "0x1001",
            "10",
            "1",
            "one two three four five. six.",
        ],
        "ev 1 pos=15 len=4 sample=0 num=4\n\
         ev 1 pos=20 len=4 sample=5186 num=5\n\
         ev 1 pos=25 len=1 sample=11964 num=6\n\
         ev 5 pos=29 len=0 sample=27319 num=1\n\
         samples=27319\n",
    );
}

#[test]
fn a_word_position_starts_at_that_word_of_the_text() {
    assert_probe(
        &[
            "synth",
            "en",
            "0x1001",
            "3",
            "2",
            "Alpha bravo, charlie delta. Echo foxtrot.",
        ],
        "ev 1 pos=14 len=7 sample=0 num=3\n\
         ev 1 pos=22 len=5 sample=7193 num=4\n\
         ev 5 pos=28 len=0 sample=22916 num=1\n\
         ev 2 pos=29 len=0 sample=22916 num=2\n\
         ev 1 pos=29 len=4 sample=22916 num=5\n\
         ev 1 pos=34 len=7 sample=28942 num=6\n\
         ev 5 pos=41 len=0 sample=48659 num=2\n\
         samples=48659\n",
    );
}

#[test]
fn a_word_position_counts_a_number_as_one_word_and_keeps_the_next_pause() {
    assert_probe(
        &[
            "synth",
            "en",
            "0x1001",
            "3",
            "2",
            "Numbers 123 and 4567 here.",
        ],
        "ev 2 pos=13 len=0 sample=2424 num=1\n\
         ev 1 pos=13 len=3 sample=2424 num=1\n\
         ev 1 pos=17 len=4 sample=6942 num=2\n\
         ev 1 pos=18 len=4 sample=12134 num=3\n\
         ev 1 pos=18 len=4 sample=22256 num=4\n\
         ev 1 pos=18 len=4 sample=39879 num=5\n\
         ev 1 pos=18 len=4 sample=48948 num=6\n\
         ev 1 pos=22 len=4 sample=57300 num=7\n\
         ev 5 pos=26 len=0 sample=71343 num=1\n\
         samples=71343\n",
    );
}

#[test]
fn a_sentence_position_starts_at_that_sentence_of_the_text() {
    assert_probe(
        &[
            "synth",
            "en",
            "0x1001",
            "2",
            "3",
            "One two. Three four. Five six. Seven.",
        ],
        "ev 2 pos=10 len=0 sample=0 num=2\n\
         ev 1 pos=10 len=5 sample=0 num=3\n\
         ev 1 pos=16 len=4 sample=4955 num=4\n\
         ev 5 pos=21 len=0 sample=19483 num=2\n\
         ev 2 pos=22 len=0 sample=19483 num=3\n\
         ev 1 pos=22 len=4 sample=19483 num=5\n\
         ev 1 pos=27 len=3 sample=26211 num=6\n\
         ev 5 pos=31 len=0 sample=41550 num=3\n\
         ev 2 pos=32 len=0 sample=41550 num=4\n\
         ev 1 pos=32 len=5 sample=41550 num=7\n\
         ev 5 pos=37 len=0 sample=57863 num=4\n\
         samples=57863\n",
    );
}

// ------------------------------------------------------------ dictionary

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("create dir");
    for entry in std::fs::read_dir(from).expect("read dir") {
        let entry = entry.expect("dir entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy file");
        }
    }
}

/// A private data directory holding what compiling an English dictionary needs.
fn private_data(name: impl AsRef<Path>) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let data = data_root();
    for tree in ["lang", "voices"] {
        copy_tree(&data.join(tree), &dir.join(tree));
    }
    for file in ["phontab", "phonindex", "phondata", "intonations", "en_dict"] {
        std::fs::copy(data.join(file), dir.join(file)).expect("copy data file");
    }
    std::fs::create_dir_all(dir.join("src")).expect("source dir");
    dir
}

fn compile(data: &Path, voice: &str, prefix: &str, dictionary: &str) -> String {
    run_in(
        data,
        &["compile", voice, prefix, dictionary].map(OsStr::new),
    )
}

#[test]
fn a_voice_file_gender_line_sets_the_reported_gender() {
    if !have_data() {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    }
    let data = private_data("findings_gender_line");
    std::fs::write(
        data.join("voices/zz_female"),
        "language en\ngender female\n",
    )
    .expect("voice file");
    let args = ["gender", "en+m3", "zz_female", "gmw/en", "nosuchvoice"].map(OsStr::new);
    assert_eq!(
        run_in(&data, &args),
        "gender=0\ngender=1\ngender=2\ngender=2\ngender=2\n"
    );
}

#[test]
fn compiling_without_sources_fails_and_keeps_the_installed_dictionary() {
    if !have_data() {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    }
    let data = private_data("findings_compile_missing");
    let installed = std::fs::read(data.join("en_dict")).expect("installed dictionary");
    let prefix = format!("{}/src/", data.display());
    assert_eq!(compile(&data, "en-us", &prefix, "-"), "status=2\n");
    let after = std::fs::read(data.join("en_dict")).expect("dictionary");
    assert!(after == installed, "en_dict changed: {} bytes", after.len());
    assert!(!data.join("en-us_dict").exists());
}

#[test]
fn compiling_writes_the_dictionary_of_the_current_voice() {
    if !have_data() {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    }
    let data = private_data("findings_compile_voice");
    let installed = std::fs::read(data.join("en_dict")).expect("installed dictionary");
    std::fs::write(data.join("src/en_rules"), ".group h\n\th  h\n").expect("rules");
    let prefix = format!("{}/src/", data.display());
    assert_eq!(compile(&data, "en-us", &prefix, "-"), "status=0\n");
    let after = std::fs::read(data.join("en_dict")).expect("dictionary");
    assert!(after != installed, "en_dict was not rewritten");
    assert!(!data.join("en-us_dict").exists());
}

// APFS rejects file names that are not UTF-8.
#[cfg(not(target_os = "macos"))]
#[test]
fn data_and_source_paths_need_not_be_utf8() {
    if !have_data() {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    }
    let data = private_data(OsStr::from_bytes(b"findings_latin1_\xE9"));
    std::fs::write(
        data.join("voices/zz_female"),
        "language en\ngender female\n",
    )
    .expect("voice file");
    let args = ["gender", "zz_female"].map(OsStr::new);
    assert_eq!(run_in(&data, &args), "gender=0\ngender=2\n");
    let mut file = std::ffi::OsString::from("file:");
    file.push(data.join("voices/zz_female"));
    let args = [OsStr::new("gender"), &file];
    assert_eq!(run_in(&data, &args), "gender=0\ngender=2\n");
    let info = run_bytes_in(&data, &["info", "-"].map(OsStr::new));
    assert_eq!(info, [data.as_os_str().as_bytes(), b"\n"].concat());

    std::fs::write(data.join("src/en_rules"), ".group h\n\th  h\n").expect("rules");
    let mut prefix = data.join("src").into_os_string();
    prefix.push("/");
    let args = [
        OsStr::new("compile"),
        OsStr::new("en"),
        &prefix,
        OsStr::new("-"),
    ];
    assert_eq!(run_in(&data, &args), "status=0\n");
}

#[test]
fn compiling_reads_txt_sources_under_the_given_name() {
    if !have_data() {
        eprintln!("[SKIP] no espeak-ng-data");
        return;
    }
    let data = private_data("findings_compile_txt");
    std::fs::write(data.join("src/zz_rules.txt"), ".group h\n\th  h\n").expect("rules");
    std::fs::write(data.join("src/yy_rules"), ".group h\n\th  h\n").expect("rules");
    let prefix = format!("{}/src/", data.display());
    assert_eq!(compile(&data, "en", &prefix, "zz"), "status=0\n");
    assert_eq!(compile(&data, "en", &prefix, "yy"), "status=0\n");
    let read = |name: &str| std::fs::read(data.join(name)).expect("dictionary");
    assert!(
        read("zz_dict") == read("yy_dict"),
        "zz_rules.txt was not read"
    );
}
