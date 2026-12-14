// C starts the SSML parameter stack from the engine's volume, pitch and range
// (`SetParameter` writes `param_stack[0]`), so `<prosody>` scales those values and not
// the defaults.  The checksums are FNV-1a over the PCM of the C oracle's WAV for
// `espeak-ng -m -v en <option> <text>` (f0fb11a8).  Skips when `espeak-ng-data` is absent.

#[path = "common/fnv.rs"]
mod fnv;
mod repo_data;

use espeak_ng::{EspeakNg, Parameter};
use fnv::fnv1a;

const TEXT: &str = "<speak>Hello <prosody range=\"+40%\" pitch=\"+20%\" volume=\"80%\">there my friend</prosody> again.</speak>";

fn render(parameter: Option<(Parameter, i32)>) -> Option<(usize, u64)> {
    let mut e = repo_data::load(|dir| EspeakNg::with_data_dir("en", dir))?;
    e.set_markup(true);
    if let Some((p, v)) = parameter {
        e.set_parameter(p, v);
    }
    let pcm = e.synth(TEXT).expect("synth").0;
    let bytes: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
    Some((pcm.len(), fnv1a(&bytes)))
}

#[test]
fn prosody_scales_the_engine_range() {
    let Some(got) = render(Some((Parameter::Range, 80))) else {
        return;
    };
    assert_eq!(got, (36104, 0xb7bc_893c_0e51_dfca));
}

#[test]
fn prosody_scales_the_engine_pitch() {
    let Some(got) = render(Some((Parameter::Pitch, 70))) else {
        return;
    };
    assert_eq!(got, (36323, 0xfbea_6503_0d93_6844));
}

#[test]
fn prosody_scales_the_engine_volume() {
    let Some(got) = render(Some((Parameter::Volume, 150))) else {
        return;
    };
    assert_eq!(got, (36587, 0x9235_3942_9531_90be));
}

#[test]
fn prosody_scales_the_default_settings() {
    let Some(got) = render(None) else { return };
    assert_eq!(got, (36587, 0x2067_c28d_a088_7446));
}
