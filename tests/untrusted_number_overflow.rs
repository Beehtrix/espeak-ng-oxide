// Huge numbers in untrusted text or markup must not overflow (debug builds panic on it).

#[test]
fn long_zero_led_grouped_number_does_not_overflow() {
    let text = format!("0{}", ",000".repeat(12));
    assert!(!espeak_ng::text_to_ipa("en", &text)
        .expect("translate")
        .is_empty());
}

#[test]
fn huge_signed_prosody_rate_does_not_overflow() {
    let engine = espeak_ng::EspeakNg::new("en").expect("engine");
    let ssml = format!(
        r#"<speak><prosody rate="+{}">hello</prosody></speak>"#,
        "9".repeat(20)
    );
    assert!(engine.synth_markup_clauses(&ssml, None).is_ok());
}

#[test]
fn break_after_huge_prosody_rate_does_not_overflow() {
    let engine = espeak_ng::EspeakNg::new("en").expect("engine");
    let ssml = format!(
        r#"<speak><prosody rate="+{}">one<break time="1s"/>two</prosody></speak>"#,
        "9".repeat(20)
    );
    assert!(engine.synth_markup_clauses(&ssml, None).is_ok());
}
