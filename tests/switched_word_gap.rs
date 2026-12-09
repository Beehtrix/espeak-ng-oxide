// A word spoken through a `_^_` language switch takes its inter-word pause from the base voice's
// `MakePhonemeList`, not from the switched language: af `amico` is Latin, and Latin's own word
// gap must not add a pause before the switch back.  Expected values come from
// `espeak-ng -v af -w out.wav <text>` of espeak-ng f0fb11a8: the sample count
// ((file bytes - 44) / 2) and the FNV-1a 64 hash of the PCM bytes.

#[path = "common/cli.rs"]
mod cli;
#[path = "common/fnv.rs"]
mod fnv;
mod repo_data;
#[path = "common/scratch.rs"]
mod scratch;

use fnv::fnv1a;

fn render(lang: &str, text: &str) -> Vec<u8> {
    let dir = scratch::Scratch::new();
    let path = dir.join("out.wav");
    let status = cli::espeak_cli()
        .args(["-v", lang, "-w"])
        .arg(&path)
        .arg(text)
        .status()
        .expect("run");
    assert!(status.success());
    let bytes = std::fs::read(&path).expect("wav");
    bytes[44..].to_vec()
}

#[test]
fn afrikaans_latin_words_match_c_sample_for_sample() {
    if repo_data::load(|dir| std::fs::metadata(dir.join("af_dict"))).is_none() {
        return;
    }
    let cases: [(&str, usize, u64); 7] = [
        ("amico", 15547, 0xdb5838f4de4bfd98),
        ("fide", 15025, 0x0dad757089dff7d1),
        ("sine", 14527, 0x3dca55674ffc3ba8),
        ("persona", 19238, 0x6c36c308dc557081),
        ("factum", 18623, 0xeeeba011825a5abf),
        ("fide sine hond", 28215, 0x3c9372dc884a8969),
        ("ek fide.", 18749, 0xd2e6a1aee90f5c88),
    ];
    let bad: Vec<String> = cases
        .iter()
        .filter_map(|&(text, n, hash)| {
            let pcm = render("af", text);
            (pcm.len() / 2 != n || fnv1a(&pcm) != hash)
                .then(|| format!("{text:?}: {} samples (C {n})", pcm.len() / 2))
        })
        .collect();
    assert!(bad.is_empty(), "differs from C:\n{}", bad.join("\n"));
}
