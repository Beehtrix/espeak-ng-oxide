// Rules for the test sources: every CLI process reads the repository's data, temporary files
// live in a directory that is removed, and the hash helper exists once.

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read test directory") {
        let path = entry.expect("directory entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The test sources for which `breaks` holds, ignoring the helper that owns the rule.
fn offenders(owner: &str, breaks: impl Fn(&str) -> bool) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    let mut found: Vec<String> = files
        .iter()
        .filter(|path| !path.ends_with(owner) && !path.ends_with("test_hygiene.rs"))
        .filter(|path| breaks(&std::fs::read_to_string(path).expect("read test source")))
        .map(|path| path.display().to_string())
        .collect();
    found.sort();
    found
}

fn spawns_without_data_path(source: &str) -> bool {
    let dense: String = source.split_whitespace().collect();
    let bypasses_helper = ["Command::new(BIN)", "Command::new(cli::BIN)"]
        .iter()
        .any(|call| dense.contains(call));
    bypasses_helper
        || dense.split("CARGO_BIN_EXE_espeak").skip(1).any(|rest| {
            let statement = rest.split(';').next().unwrap_or_default();
            !statement.contains(".env(\"ESPEAK_DATA_PATH\",")
        })
}

#[test]
fn every_cli_command_names_the_repository_data() {
    let found = offenders("common/cli.rs", spawns_without_data_path);
    assert!(
        found.is_empty(),
        "use common/cli.rs in:\n{}",
        found.join("\n")
    );
}

#[test]
fn temporary_files_go_in_a_scratch_directory() {
    let found = offenders("common/scratch.rs", |source| source.contains("temp_dir()"));
    assert!(
        found.is_empty(),
        "use common/scratch.rs in:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_hash_helper_exists_once() {
    let found = offenders("common/fnv.rs", |source| source.contains("fn fnv"));
    assert!(
        found.is_empty(),
        "use common/fnv.rs in:\n{}",
        found.join("\n")
    );
}
