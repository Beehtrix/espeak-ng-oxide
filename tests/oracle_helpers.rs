//! The oracle helpers skip only when there is no oracle binary.  This file holds
//! one test because it changes the environment of the whole process.

mod common;

use std::panic::catch_unwind;

#[test]
fn a_failing_oracle_is_an_error_and_a_missing_one_is_a_skip() {
    std::env::set_var("ESPEAK_NG_BIN", "/nonexistent/espeak-ng");
    assert_eq!(common::try_espeak_ipa("en", "hello"), None);
    assert_eq!(common::try_espeak_phonemes("en", "hello"), None);
    assert_eq!(common::try_espeak_wav("en", "hello"), None);

    std::env::set_var("ESPEAK_NG_BIN", "false");
    assert!(catch_unwind(|| common::try_espeak_ipa("en", "hello")).is_err());
    assert!(catch_unwind(|| common::try_espeak_phonemes("en", "hello")).is_err());
    assert!(catch_unwind(|| common::try_espeak_wav("en", "hello")).is_err());
}
