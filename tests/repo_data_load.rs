mod repo_data;

use std::path::Path;

const CHECKOUT: &str = env!("CARGO_MANIFEST_DIR");

#[test]
fn absent_data_directory_skips_without_loading() {
    let loaded = repo_data::load_from(Path::new("no-such-dir"), |_| -> Result<(), String> {
        panic!("nothing to load from")
    });

    assert_eq!(loaded, None);
}

#[test]
fn loaded_value_is_returned() {
    let loaded = repo_data::load_from(Path::new(CHECKOUT), |_| Ok::<_, String>(7));

    assert_eq!(loaded, Some(7));
}

#[test]
#[should_panic(expected = "broken dictionary")]
fn load_error_fails_the_test() {
    repo_data::load_from(Path::new(CHECKOUT), |_| Err::<(), _>("broken dictionary"));
}

#[test]
#[should_panic(expected = "is not a directory")]
fn data_path_that_is_a_file_fails_the_test() {
    let file = Path::new(CHECKOUT).join("Cargo.toml");

    repo_data::load_from(&file, |_| Ok::<_, String>(()));
}

#[cfg(unix)]
#[test]
#[should_panic(expected = "is not a directory")]
fn dangling_data_link_fails_the_test() {
    let link = Path::new(env!("CARGO_TARGET_TMPDIR")).join("dangling-data");
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink("no-such-target", &link).unwrap();

    repo_data::load_from(&link, |_| Ok::<_, String>(()));
}

#[test]
fn loader_receives_the_repository_data_directory() {
    let Some(dir) = repo_data::load(|dir| Ok::<_, String>(dir.to_path_buf())) else {
        return;
    };

    assert_eq!(dir, Path::new(CHECKOUT).join("espeak-ng-data"));
}
