// C compares a symbol's raw dictionary string (`ph_out` in `LookupWord`) with `phonemes_repeat`,
// a `char[20]` that keeps the first 19 bytes of the last string.  A raw entry of 19 bytes or
// fewer repeats at most three times in a row however long its spoken form grows once stress is
// added; a raw entry of 20 bytes or more never equals its stored copy.  Expected values come from
// `espeak-ng -v <voice> -q -x|--ipa <text>`, `-w out.wav` (PCM sample bytes and FNV-1a 64 hash)
// and the C library's word and end events, C f0fb11a8.

mod repo_data;

#[path = "common/reading_cases.rs"]
mod reading_cases;

use reading_cases::{assert_events, assert_text, assert_wav, EventCase, TextCase, WavCase};

const TEXT_CASES: &[TextCase] = &[
    (
        "fr",
        "¬ ¬ ¬ ¬ ¬",
        "tirE_fakyltat'if tirE_fakyltat'if tirE_fakyltat'if",
        "tiʁɛfakyltatˈif tiʁɛfakyltatˈif tiʁɛfakyltatˈif",
    ),
    (
        "fr",
        "¬ ¬ ¬ ¬",
        "tirE_fakyltat'if tirE_fakyltat'if tirE_fakyltat'if",
        "tiʁɛfakyltatˈif tiʁɛfakyltatˈif tiʁɛfakyltatˈif",
    ),
    ("uk", ", , , , ,", "k'oma k'oma k'oma", "kˈoma kˈoma kˈoma"),
    ("uk", ", , , ,", "k'oma k'oma k'oma", "kˈoma kˈoma kˈoma"),
    (
        "hi",
        "। । । । ।",
        "p'u:rnwI*'a:m p'u:rnwI*'a:m p'u:rnwI*'a:m",
        "pˈuːrnwɪɾˈaːm pˈuːrnwɪɾˈaːm pˈuːrnwɪɾˈaːm",
    ),
    (
        "hi",
        "। । । ।",
        "p'u:rnwI*'a:m p'u:rnwI*'a:m p'u:rnwI*'a:m",
        "pˈuːrnwɪɾˈaːm pˈuːrnwɪɾˈaːm pˈuːrnwɪɾˈaːm",
    ),
    (
        "hi",
        "॥ ॥ ॥ ॥ ॥",
        "d'i:*g@wI*'a:m d'i:*g@wI*'a:m d'i:*g@wI*'a:m",
        "dˈiːɾɡəwɪɾˈaːm dˈiːɾɡəwɪɾˈaːm dˈiːɾɡəwɪɾˈaːm",
    ),
    (
        "hi",
        "॥ ॥ ॥ ॥",
        "d'i:*g@wI*'a:m d'i:*g@wI*'a:m d'i:*g@wI*'a:m",
        "dˈiːɾɡəwɪɾˈaːm dˈiːɾɡəwɪɾˈaːm dˈiːɾɡəwɪɾˈaːm",
    ),
    (
        "cs",
        "! ! ! ! !",
        "v'igR^itSn^i:k v'igR^itSn^i:k v'igR^itSn^i:k",
        "vˈiɡr̝itʃɲiːk vˈiɡr̝itʃɲiːk vˈiɡr̝itʃɲiːk",
    ),
    (
        "cs",
        "! ! ! !",
        "v'igR^itSn^i:k v'igR^itSn^i:k v'igR^itSn^i:k",
        "vˈiɡr̝itʃɲiːk vˈiɡr̝itʃɲiːk vˈiɡr̝itʃɲiːk",
    ),
    (
        "hr",
        ": : : : :",
        "dv'ototSk& dv'ototSk& dv'ototSk&",
        "dvˈototʃkæ dvˈototʃkæ dvˈototʃkæ",
    ),
    (
        "hr",
        ": : : :",
        "dv'ototSk& dv'ototSk& dv'ototSk&",
        "dvˈototʃkæ dvˈototʃkæ dvˈototʃkæ",
    ),
    (
        "hr",
        "! ! ! ! !",
        "'usklItSnIk 'usklItSnIk 'usklItSnIk",
        "ˈusklɪtʃnɪk ˈusklɪtʃnɪk ˈusklɪtʃnɪk",
    ),
    (
        "hr",
        "! ! ! !",
        "'usklItSnIk 'usklItSnIk 'usklItSnIk",
        "ˈusklɪtʃnɪk ˈusklɪtʃnɪk ˈusklɪtʃnɪk",
    ),
    (
        "sr",
        ": : : : :",
        "dv'ot&tSk& dv'ot&tSk& dv'ot&tSk&",
        "dvˈotɐtʃkɐ dvˈotɐtʃkɐ dvˈotɐtʃkɐ",
    ),
    (
        "sr",
        ": : : :",
        "dv'ot&tSk& dv'ot&tSk& dv'ot&tSk&",
        "dvˈotɐtʃkɐ dvˈotɐtʃkɐ dvˈotɐtʃkɐ",
    ),
    (
        "sr",
        "! ! ! ! !",
        "'uzvItSnIk 'uzvItSnIk 'uzvItSnIk",
        "ˈuzvɪtʃnɪk ˈuzvɪtʃnɪk ˈuzvɪtʃnɪk",
    ),
    (
        "sr",
        "! ! ! !",
        "'uzvItSnIk 'uzvItSnIk 'uzvItSnIk",
        "ˈuzvɪtʃnɪk ˈuzvɪtʃnɪk ˈuzvɪtʃnɪk",
    ),
];

const WAV_CASES: &[WavCase] = &[
    ("fr", "¬ ¬ ¬ ¬ ¬", 142252, 0xa5f5c25089fc274e),
    ("fr", "¬ ¬ ¬ ¬", 142252, 0xa5f5c25089fc274e),
    ("uk", ", , , , ,", 71072, 0xdef546e8b4d5c918),
    ("uk", ", , , ,", 71072, 0xdef546e8b4d5c918),
    ("hi", "। । । । ।", 94644, 0x13bbfd1c09b929f7),
    ("hi", "। । । ।", 94644, 0x13bbfd1c09b929f7),
    ("hi", "॥ ॥ ॥ ॥ ॥", 107160, 0x80df43a532ce3782),
    ("hi", "॥ ॥ ॥ ॥", 107160, 0x80df43a532ce3782),
    ("cs", "! ! ! ! !", 112404, 0xa0eea4e039341448),
    ("cs", "! ! ! !", 112404, 0xa0eea4e039341448),
    ("hr", ": : : : :", 93108, 0xacade6b8227c0841),
    ("hr", ": : : :", 93108, 0xacade6b8227c0841),
    ("hr", "! ! ! ! !", 91238, 0x0f3527784c2a721c),
    ("hr", "! ! ! !", 91238, 0x0f3527784c2a721c),
    ("sr", ": : : : :", 93298, 0x2a619580bfda5aa9),
    ("sr", ": : : :", 93298, 0x2a619580bfda5aa9),
    ("sr", "! ! ! ! !", 90602, 0x256a018ca5d1dccb),
    ("sr", "! ! ! !", 90602, 0x256a018ca5d1dccb),
];

const EVENT_CASES: &[EventCase] = &[
    (
        "fr",
        "¬ ¬ ¬ ¬ ¬",
        "1:1:1:num=1 1:3:1:num=2 1:5:1:num=3 5:9:0:num=1 samples=71126",
    ),
    (
        "fr",
        "¬ ¬ ¬ ¬",
        "1:1:1:num=1 1:3:1:num=2 1:5:1:num=3 5:7:0:num=1 samples=71126",
    ),
    (
        "uk",
        ", , , , ,",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:9:0:num=1 samples=35536",
    ),
    (
        "uk",
        ", , , ,",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:7:0:num=1 samples=35536",
    ),
    (
        "hi",
        "। । । । ।",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:9:0:num=1 samples=47322",
    ),
    (
        "hi",
        "। । । ।",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:7:0:num=1 samples=47322",
    ),
    (
        "hi",
        "॥ ॥ ॥ ॥ ॥",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:9:0:num=1 samples=53580",
    ),
    (
        "hi",
        "॥ ॥ ॥ ॥",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:7:0:num=1 samples=53580",
    ),
    (
        "cs",
        "! ! ! ! !",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:9:0:num=1 samples=56202",
    ),
    (
        "cs",
        "! ! ! !",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:7:0:num=1 samples=56202",
    ),
    (
        "hr",
        ": : : : :",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:9:0:num=1 samples=46554",
    ),
    (
        "hr",
        ": : : :",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:7:0:num=1 samples=46554",
    ),
    (
        "hr",
        "! ! ! ! !",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:9:0:num=1 samples=45619",
    ),
    (
        "hr",
        "! ! ! !",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:7:0:num=1 samples=45619",
    ),
    (
        "sr",
        ": : : : :",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:9:0:num=1 samples=46649",
    ),
    (
        "sr",
        ": : : :",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:7:0:num=1 samples=46649",
    ),
    (
        "sr",
        "! ! ! ! !",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:9:0:num=1 samples=45301",
    ),
    (
        "sr",
        "! ! ! !",
        "1:2:1:num=1 1:4:1:num=2 1:6:1:num=3 5:7:0:num=1 samples=45301",
    ),
];

#[test]
fn phonemes_match_c() {
    assert_text(TEXT_CASES);
}

#[test]
fn audio_matches_c() {
    assert_wav(WAV_CASES);
}

#[test]
fn events_match_c() {
    assert_events(EVENT_CASES);
}
