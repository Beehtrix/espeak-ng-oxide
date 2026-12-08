// tests/synth_parity_empty_text.rs
//
// Byte-for-byte WAV parity with C espeak-ng master (f0fb11a8) for text with
// nothing to say.  Each expected value is the FNV-1a 64 hash of the PCM samples
// the C binary writes, plus its sample count.

mod repo_data;

#[path = "common/pcm_cases.rs"]
mod pcm_cases;

use pcm_cases::check;

/// An empty text is one empty clause: C writes its closing pause.
#[test]
fn an_empty_text_is_one_empty_clause() {
    check(&[
        (&["-v", "en"], "", 154, 0xc10fa6af0a66b7b5),
        (&["-v", "de"], "", 154, 0xc10fa6af0a66b7b5),
        (&["-v", "ru"], "", 154, 0xc10fa6af0a66b7b5),
        (&["-v", "en"], "   ", 154, 0xc10fa6af0a66b7b5),
        (&["-v", "en"], "?", 6637, 0xc3bcf1d6f6c00dcd),
        (&["-v", "fr"], "?!", 6637, 0xc3bcf1d6f6c00dcd),
    ]);
}
