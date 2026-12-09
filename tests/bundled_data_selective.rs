#![cfg(any(
    feature = "bundled-data-en",
    feature = "bundled-data-uk",
    feature = "bundled-data-de"
))]

#[path = "common/scratch.rs"]
mod scratch;

use std::path::Path;

fn assert_core_phoneme_files(dir: &Path) {
    for name in ["phontab", "phonindex", "phondata", "intonations"] {
        assert!(
            dir.join(name).exists(),
            "missing core phoneme data file: {name}"
        );
    }
}

#[cfg(feature = "bundled-data-en")]
#[test]
fn install_bundled_language_en_writes_expected_files() {
    let data_dir = scratch::Scratch::new();

    espeak_ng::install_bundled_language(&data_dir, "en")
        .expect("install selective en bundled data");

    assert_core_phoneme_files(&data_dir);
    assert!(
        data_dir.join("en_dict").exists(),
        "expected en_dict to be installed"
    );

    if !espeak_ng::has_bundled_language("ru") {
        assert!(
            !data_dir.join("ru_dict").exists(),
            "ru_dict should not be installed in this feature set"
        );
    }
}

#[cfg(all(feature = "bundled-data-en", feature = "bundled-data-de"))]
#[test]
fn install_bundled_languages_multiple_writes_each_selected_dict() {
    let data_dir = scratch::Scratch::new();

    espeak_ng::install_bundled_languages(&data_dir, &["en", "de"])
        .expect("install selected bundled languages");

    assert_core_phoneme_files(&data_dir);
    assert!(
        data_dir.join("en_dict").exists(),
        "expected en_dict to be installed"
    );
    assert!(
        data_dir.join("de_dict").exists(),
        "expected de_dict to be installed"
    );
}
