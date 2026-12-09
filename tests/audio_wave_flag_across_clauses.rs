// `DoSpect2`'s `static int wave_flag` outlives a clause: the first formant sequence of the
// next clause cancels a wave still playing (`WCMD_SPECT2`).  Expected values come from
// `espeak-ng -D -v ar -w out.wav <text>`: the sample count ((file bytes - 44) / 2) and the
// FNV-1a 64 hash of the PCM bytes.

#[path = "common/cli.rs"]
mod cli;
#[path = "common/fnv.rs"]
mod fnv;
mod repo_data;
#[path = "common/scratch.rs"]
mod scratch;

use fnv::fnv1a;

fn render(text: &str) -> Vec<u8> {
    let dir = scratch::Scratch::new();
    let path = dir.join("out.wav");
    let status = cli::espeak_cli()
        .args(["-D", "-v", "ar", "-w"])
        .arg(&path)
        .arg(text)
        .status()
        .expect("run");
    assert!(status.success());
    let bytes = std::fs::read(&path).expect("wav");
    bytes[44..].to_vec()
}

#[test]
fn arabic_sentences_match_c_sample_for_sample() {
    if repo_data::load(|dir| std::fs::metadata(dir.join("ar_dict"))).is_none() {
        return;
    }
    let cases: [(&str, usize, u64); 3] = [
        ("أربعة. خمسة.", 32002, 0x67bb2c721a2d382c),
        ("واحد. اثنان. ثلاثة. أربعة. خمسة.", 89864, 0x7cd3f2b9ca12b95c),
        ("مرحبا. كيف حالك؟ أنا بخير.", 72002, 0x12f67968c550004c),
    ];
    let bad: Vec<String> = cases
        .iter()
        .filter_map(|&(text, n, hash)| {
            let pcm = render(text);
            (pcm.len() / 2 != n || fnv1a(&pcm) != hash)
                .then(|| format!("{text:?}: {} samples (C {n})", pcm.len() / 2))
        })
        .collect();
    assert!(bad.is_empty(), "differs from C:\n{}", bad.join("\n"));
}
