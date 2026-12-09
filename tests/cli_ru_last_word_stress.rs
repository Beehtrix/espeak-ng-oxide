// The last word of a clause keeps its stress for `diminish_unstressed`
// (C `MakePhonemeList`, `word_stress`).
//
// Expected values were recorded from C espeak-ng `f0fb11a8`.

#[path = "common/cli.rs"]
mod cli;
#[path = "common/fnv.rs"]
mod fnv;
mod repo_data;
#[path = "common/scratch.rs"]
mod scratch;

use scratch::Scratch;

fn ru_wav(text: &str) -> Vec<u8> {
    let dir = Scratch::new();
    let path = dir.join("ru.wav");
    let status = cli::espeak_cli()
        .args(["-v", "ru", "-w"])
        .arg(&path)
        .args(["--", text])
        .status()
        .expect("run");
    assert!(status.success());
    std::fs::read(&path).expect("read wav")
}

#[test]
fn russian_audio_matches_c_when_the_last_word_is_stressed() {
    if repo_data::load(|dir| std::fs::metadata(dir.join("ru_dict"))).is_none() {
        return;
    }
    for (text, len, hash) in [
        ("мама и наш театр", 47_902, 0xd778_6eee_75fd_4bce),
        ("мама и наш", 35_562, 0x0961_0bbf_f187_357a),
        ("один два три четыре", 58_180, 0xf28c_f145_9262_3153),
    ] {
        let wav = ru_wav(text);
        assert_eq!(wav.len(), len, "{text}");
        assert_eq!(fnv::fnv1a(&wav), hash, "{text}");
    }
}
