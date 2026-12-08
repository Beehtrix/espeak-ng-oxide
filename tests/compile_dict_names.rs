//! `--compile=<voice>` names the sources and the dictionary after the voice's
//! dictionary and needs the rules file, as `espeak_ng_CompileDictionary` does
//! (`compiledict.c`, `voices.c` `new_dictionary`).

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod repo_data;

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

/// A directory named for this process id, removed when dropped.
struct Scratch(PathBuf);

impl Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A private data directory with the voice files and a stand-in `en_dict`.
fn data_dir(name: &str) -> Option<Scratch> {
    let data =
        repo_data::load(|dir| std::fs::metadata(dir.join("phontab")).map(|_| dir.to_path_buf()))?;
    let unique = format!("{name}-{}", std::process::id());
    let dir = Scratch(Path::new(env!("CARGO_TARGET_TMPDIR")).join(unique));
    std::fs::create_dir(&*dir).expect("new scratch dir");
    copy_tree(&data.join("lang"), &dir.join("lang"));
    for file in ["phontab", "phonindex", "intonations"] {
        std::fs::copy(data.join(file), dir.join(file)).expect("copy data file");
    }
    std::fs::write(dir.join("en_dict"), b"installed").expect("stand-in dictionary");
    Some(dir)
}

fn compile(dir: &Path, voice: &str) -> Output {
    compile_in(dir, dir, voice)
}

fn compile_in(sources: &Path, data: &Path, voice: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_espeak_cli"))
        .current_dir(sources)
        .arg(format!("--compile={voice}"))
        .arg("--path")
        .arg(data)
        .output()
        .expect("run --compile")
}

#[test]
fn sources_in_the_working_directory_win_over_the_data_directory() {
    let (Some(dir), Some(only)) = (
        data_dir("compile_names_cwd"),
        data_dir("compile_names_cwd_reference"),
    ) else {
        return;
    };
    let wanted = ".group h\n\th  h\n";
    let sources = dir.join("dictsource");
    std::fs::create_dir_all(&sources).expect("source dir");
    std::fs::write(sources.join("en_rules"), wanted).expect("rules");
    std::fs::write(dir.join("en_rules"), ".group h\n\th  t\n").expect("decoy");
    std::fs::write(only.join("en_rules"), wanted).expect("reference rules");
    assert!(compile_in(&sources, &dir, "en").status.success());
    assert!(compile(&only, "en").status.success());
    assert_eq!(installed(&dir), installed(&only));
    assert!(!sources.join("en_dict").exists());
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
    let head = "Error processing file 'en_rules': ";
    let stderr = String::from_utf8_lossy(&out.stderr);
    let reason = stderr
        .strip_prefix(head)
        .and_then(|r| r.strip_suffix(".\n"));
    assert!(
        reason.is_some_and(|r| !r.is_empty() && !r.ends_with('.')),
        "{stderr}"
    );
    assert_eq!(installed(&dir), b"installed");
}
