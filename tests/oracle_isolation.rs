//! The crate's own API stays the port's when the C oracle is built in.
#![cfg(feature = "c-oracle")]

#[test]
fn text_to_pcm_is_the_ports_audio_not_the_c_binarys() {
    // A call that reached the oracle would read `echo`'s arguments back as samples.
    std::env::set_var("ESPEAK_NG_BIN", "echo");
    let text = "hello world, in a sentence longer than a WAV header";

    let port = espeak_ng::EspeakNg::new("en")
        .and_then(|engine| engine.synth(text))
        .unwrap();

    assert_eq!(espeak_ng::text_to_pcm("en", text).unwrap(), port);
}
