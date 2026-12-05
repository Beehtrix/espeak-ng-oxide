#![cfg(feature = "bundled-espeak")]

#[path = "../build/checksum.rs"]
mod checksum;

use std::path::PathBuf;

const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

fn file_with(name: &str, bytes: &[u8]) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

#[test]
fn file_with_the_expected_digest_is_accepted_and_kept() {
    let path = file_with("checksum_match", b"abc");

    assert_eq!(checksum::verify_sha256(&path, ABC_SHA256), Ok(()));
    assert!(path.exists());
}

#[test]
fn file_with_another_digest_is_rejected_and_removed() {
    let path = file_with("checksum_mismatch", b"abd");

    let error = checksum::verify_sha256(&path, ABC_SHA256).expect_err("digest differs");

    assert!(error.contains(ABC_SHA256), "{error}");
    assert!(
        !path.exists(),
        "a rejected download must not be reused by the next build"
    );
}

#[test]
fn only_a_stamp_naming_the_pinned_digest_marks_a_verified_build() {
    let current = file_with("stamp_current", ABC_SHA256.as_bytes());
    let unverified = file_with("stamp_unverified", b"1.52.0");
    let absent = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("stamp_absent");

    assert!(checksum::is_verified_build(&current, ABC_SHA256));
    assert!(!checksum::is_verified_build(&unverified, ABC_SHA256));
    assert!(!checksum::is_verified_build(&absent, ABC_SHA256));
}

#[test]
fn unreadable_file_is_an_error() {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("checksum_absent");

    assert!(checksum::verify_sha256(&path, ABC_SHA256).is_err());
}
