// Embedded commands on the clause reader path, compared with C `ReadClause` and
// `TranslateClause`. Hashes are C values.

#[path = "common/reader_rows.rs"]
mod reader_rows;
#[path = "common/reader_rows_default.rs"]
mod reader_rows_default;

use reader_rows::Row;
use reader_rows_default::assert_reader_rows;

fn spoken(
    voice: &'static str,
    input: &'static str,
    x: &'static str,
    wav: (usize, u64),
    events: u64,
) -> Row<'static> {
    Row {
        voice,
        input,
        x: Some(x),
        wav: Some(wav),
        events: Some(events),
        ..Row::default()
    }
}

#[test]
fn a_punctuation_command_between_words_keeps_c_output() {
    let x = "_:(en)'eI _:b'i:(ja)\n";
    assert_reader_rows(&[
        spoken(
            "ja",
            "a \u{1}B0 b",
            x,
            (38180, 0xd3df329744e41951),
            0x8a2bbca92fbdb318,
        ),
        spoken(
            "ja",
            "a \u{1}B. b",
            x,
            (38180, 0xd3df329744e41951),
            0x8a2bbca92fbdb318,
        ),
    ]);
}

#[test]
fn a_command_between_brackets_adds_no_carrying_pause() {
    assert_reader_rows(&[spoken(
        "ca",
        "\t`\u{1}B \u{1}70A{\u{a0}2024",
        "_:_:_:_:d'oz m,il B,intikw,at**@\n",
        (69452, 0x4cfc1b2e36eeacca),
        0xf7b2c69067d1d792,
    )]);
}

#[test]
fn a_command_cut_off_at_the_end_keeps_c_output() {
    let wav = (23682, 0x8b111589865601bc);
    assert_reader_rows(&[
        spoken("en", "a\u{1}", "'eI\n", wav, 0xc698a8c7d5db8acd),
        spoken("en", "a\u{1}B", "'eI\n", wav, 0xf6f1d81000e7b41d),
        spoken(
            "en",
            "\u{1}",
            "\n",
            (308, 0xc10fa6af0a66b7b5),
            0x38b458b85bf3fab1,
        ),
    ]);
}
