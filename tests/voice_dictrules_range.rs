// A voice file's `dictrules` takes condition numbers 1-31 (C `ReadNumbers`:
// `n > 0 && n < 32`); 0 and larger numbers are dropped, and never wrap onto a
// lower bit.

use espeak_ng::voices::load_voice_file;

#[path = "common/scratch.rs"]
mod scratch;

use scratch::Scratch;

fn dict_rules(line: &str) -> Vec<u8> {
    let dir = Scratch::new();
    let path = dir.join("v");
    std::fs::write(&path, format!("name v\nlanguage en\n{line}\n")).expect("write voice");
    load_voice_file(&path).expect("load voice").dict_rules
}

#[test]
fn numbers_from_1_to_31_are_kept() {
    assert_eq!(dict_rules("dictrules 1 2 31"), vec![1, 2, 31]);
}

#[test]
fn zero_is_dropped() {
    assert_eq!(dict_rules("dictrules 0 3"), vec![3]);
}

#[test]
fn numbers_from_32_are_dropped() {
    assert_eq!(dict_rules("dictrules 32"), Vec::<u8>::new());
    assert_eq!(dict_rules("dictrules 255 2 256"), vec![2]);
}
