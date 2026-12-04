//! `--compile=<voice>` names the sources and the dictionary after the voice's
//! dictionary and needs the rules file, as `espeak_ng_CompileDictionary` does
//! (`compiledict.c`, `voices.c` `new_dictionary`).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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

/// A private data directory with the voice files and a stand-in `en_dict`.
fn data_dir(name: &str) -> Option<PathBuf> {
    let data = Path::new("espeak-ng-data");
    if !data.join("phontab").exists() {
        eprintln!("[SKIP] no local espeak-ng-data");
        return None;
    }
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    copy_tree(&data.join("lang"), &dir.join("lang"));
    for file in ["phontab", "phonindex", "intonations"] {
        std::fs::copy(data.join(file), dir.join(file)).expect("copy data file");
    }
    std::fs::write(dir.join("en_dict"), b"installed").expect("stand-in dictionary");
    Some(dir)
}

fn compile(dir: &Path, voice: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_espeak_cli"))
        .arg(format!("--compile={voice}"))
        .arg("--path")
        .arg(dir)
        .output()
        .expect("run --compile")
}

fn installed(dir: &Path) -> Vec<u8> {
    std::fs::read(dir.join("en_dict")).expect("en_dict")
}

#[test]
fn a_regional_voice_compiles_the_dictionary_of_its_language() {
    let Some(dir) = data_dir("compile_names_regional") else {
        return;
    };
    std::fs::write(dir.join("en_rules"), ".group h\n\th  h\n").expect("rules");
    let out = compile(&dir, "en-us");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(installed(&dir) != b"installed", "en_dict was not rewritten");
    assert!(!dir.join("en-us_dict").exists());
}

#[test]
fn missing_rules_fail_and_keep_the_installed_dictionary() {
    let Some(dir) = data_dir("compile_names_no_rules") else {
        return;
    };
    std::fs::write(dir.join("en_list"), "hello  h@l'oU\n").expect("list");
    let out = compile(&dir, "en");
    assert_eq!(out.status.code(), Some(1));
    let head = format!(
        "Error processing file '{}': ",
        dir.join("en_rules").display()
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    let reason = stderr
        .strip_prefix(head.as_str())
        .and_then(|r| r.strip_suffix(".\n"));
    assert!(
        reason.is_some_and(|r| !r.is_empty() && !r.ends_with('.')),
        "{stderr}"
    );
    assert_eq!(installed(&dir), b"installed");
}
