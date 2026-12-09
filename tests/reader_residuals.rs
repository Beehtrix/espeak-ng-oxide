// Clause reader rows (`TranslateClause`, `ReadClause`), each with the C binary's output as the
// expected value.

#[path = "common/reader_rows.rs"]
mod reader_rows;

use reader_rows::{assert_reader_rows_tuned, Row};

fn rows(rows: &[(&'static str, &'static str, &'static str)]) {
    let rows: Vec<Row> = rows
        .iter()
        .map(|&(voice, input, x)| Row {
            voice,
            input,
            x: Some(x),
            ..Row::default()
        })
        .collect();
    assert_reader_rows_tuned(&rows, |_| {}, |_| {});
}

// C blanks an embedded command before it looks for a `?` between two letters, so the
// command's own letter never makes the `?` an apostrophe.
#[test]
fn a_question_mark_behind_a_command_is_not_a_lost_apostrophe() {
    rows(&[
        ("en", "\u{1}2T?A", "_| 'eI\n"),
        ("en", "x \u{1}2T?A", "'Eks _| 'eI\n"),
    ]);
}

// C reads only the letters of its command list; behind any other letter the control character
// is a blank and the digits stay text, so the `?` between letters is still an apostrophe.
#[test]
fn a_question_mark_behind_an_unknown_command_letter_is_a_lost_apostrophe() {
    rows(&[
        ("en", "\u{1}50p?s", "f'Ifti p'i:z\n"),
        ("en", "\u{1}80s?t", "'eIti; 'Est\n"),
    ]);
}

// To C the hyphen behind a command follows a blank: it stays a silent word that carries the
// command, and before a digit it is the minus sign.
#[test]
fn a_hyphen_behind_a_command_is_a_word_of_its_own() {
    rows(&[
        ("en", "\u{1}2T-A", "_| 'eI\n"),
        ("en", "\u{1}2T -A", "_| 'eI\n"),
        ("en", "x \u{1}2T-A", "'Eks _| 'eI\n"),
        ("en", "\u{1}2T-1", "m'aIn@s w'0n\n"),
    ]);
}

#[test]
fn a_hyphen_behind_a_command_before_a_spoken_symbol_is_no_word() {
    rows(&[
        ("en", "x \u{1}2T-$1", "'Eks d'0l3 w'0n\n"),
        ("en", "x \u{1}2T-%", "'Eks p3s'Ent\n"),
        ("en", "x \u{1}2T-+b", "'Eks pl'Vs b'i:\n"),
    ]);
}

// C spells a letter its rules give nothing for and returns before the emphasis stress, so the
// word before an emphasized one keeps its own.
#[test]
fn an_emphasized_letter_read_by_name_does_not_lower_the_word_before() {
    rows(&[
        ("en", "z \u{1}3F\u{4e2d}", "z'Ed_! tS'aIni:zl,Et3\n"),
        (
            "en",
            "cat \u{1}3F\u{4e2d} dog",
            "k'at_! tS'aIni:zl,Et3_! d'0g\n",
        ),
    ]);
}

#[test]
fn a_silent_word_under_emphasis_has_a_pause_before_it() {
    rows(&[
        ("en", "cat \u{1}3F\" dog", "k,at_!_:_: d'0g\n"),
        ("en", "cat \u{1}3F\"dog", "k,at_!_:_: d'0g\n"),
        ("en", "cat \u{1}3F\"\" dog", "k,at_!_:_: d'0g\n"),
        ("en", "cat \u{1}3F\" \"dog", "k,at_!_:_:_:_: d'0g\n"),
        ("en", "\u{1}3F\" dog", "_!_:_:d'0g\n"),
        ("en", "cat \u{1}3F\"", "k'at_!\n"),
        ("en", "5 \u{1}3F( 5", "f,aIv_!_:_: f'aIv\n"),
        ("en", "cat \u{1}3F) dog", "k,at_!_:_: d'0g\n"),
        ("en", "cat \u{1}3F\u{2018}dog", "k,at_!_:_: d'0g\n"),
        ("en", "cat \u{1}3F\u{3008} dog", "k,at_!_! d'0g\n"),
        ("en", "cat \u{1}3F-dog", "k,at_!_! d'0g\n"),
        ("en", "cat \u{1}3F,dog", "k,at_!_! d'0g\n"),
        ("en", "\u{1}3Fcat\"dog", "_!k'at_!_:_: d'0g\n"),
        ("en", "\u{1}3F\u{3008} dog", "_!_!d'0g\n"),
    ]);
}

// C gives every word under emphasis a pre-pause, a symbol read by name included.
#[test]
fn an_emphasized_symbol_has_a_pause_before_it() {
    rows(&[
        ("en", "cat \u{1}3F+ dog", "k,at_! pl'Vs_! d'0g\n"),
        ("en", "cat \u{1}3F# dog", "k,at_! h'aS_! d'0g\n"),
        ("en", "z \u{1}3F$", "z,Ed_! d'0l3\n"),
    ]);
}

// A symbol glued behind a word or a number opens a C word of its own.
#[test]
fn an_emphasized_symbol_glued_behind_a_word_has_a_pause_before_it() {
    rows(&[
        ("en", "\u{1}3Fcat+", "_!k'at_! pl'Vs\n"),
        ("en", "\u{1}3F5#", "_!f'aIv_! h'aS\n"),
        ("en", "\u{1}3Fcat++", "_!k'at_! pl'Vspl'Vs\n"),
    ]);
}

#[test]
fn an_emphasized_symbol_named_by_another_language_has_a_pause_before_it() {
    rows(&[
        ("am", "\u{1}3F~", "_!(en)t'Ild@(am)\n"),
        ("am", "x \u{1}3F~", "(en)'Eks(am)_! (en)t'Ild@(am)\n"),
        ("am", "\u{1}3F5~", "_!?'ammyst_! (en)t'Ild@(am)\n"),
    ]);
}

// C switches back for the emphasis pause, even when the next word is of the same language.
#[test]
fn an_emphasis_pause_separates_two_words_of_the_same_other_language() {
    rows(&[
        (
            "id",
            "\u{1}3F\u{62f}\u{628} \u{62f}\u{628}",
            "_!(ar)d'ub:(id)_! (ar)d'ub:(id)\n",
        ),
        ("am", "\u{1}3Fdog cat", "_!(en)d'0g(am)_! (en)k'at(am)\n"),
    ]);
}

// C reads a symbol another language names without the emphasis stress, so the word before it
// keeps its own.
#[test]
fn an_emphasized_symbol_named_by_another_language_does_not_lower_the_word_before() {
    rows(&[
        ("am", "5\u{1}3F~", "?'ammyst_! (en)t'Ild@(am)\n"),
        (
            "am",
            "1.5\u{1}3F#",
            "?'and _n'@t`yb ?'ammyst_! (en)h'aS(am)\n",
        ),
    ]);
}

// C lowers the word before an emphasized one whichever table the emphasized vowel is in.
#[test]
fn an_emphasized_word_of_another_language_lowers_the_word_before() {
    rows(&[
        ("am", "5\u{1}3Fdog", "?,ammyst_! (en)d'0g(am)\n"),
        ("am", "5 \u{1}3Fdog", "?,ammyst_! (en)d'0g(am)\n"),
        ("am", "5\u{1}3F+", "?,ammyst_! (en)pl'Vs(am)\n"),
        ("am", "5\u{1}3Fabout", "?,ammyst_! (en)a#b'aUt(am)\n"),
        ("am", "x \u{1}3Fdog", "(en),Eks(am)_! (en)d'0g(am)\n"),
        ("am", "cat\u{1}3Fdog", "(en)k,at(am)_! (en)d'0g(am)\n"),
        (
            "am",
            "\u{1230}\u{120b}\u{121d}\u{1}3Fdog",
            "s,@lam_! (en)d'0g(am)\n",
        ),
    ]);
}

// A dash that opens the text is one C word with the brackets glued to it, and pauses once.
#[test]
fn brackets_glued_to_an_opening_dash_share_its_pause() {
    rows(&[
        ("en", "\u{2014})1", "_:_:w'0n\n"),
        ("en", "\u{2014}) 1", "_:_:w'0n\n"),
        ("en", "\u{2014}((1", "_:_:w'0n\n"),
        ("en", "\u{2014})dog", "_:_:d'0g\n"),
        ("en", "\u{2014})\u{2014}1", "_:_:w'0n\n"),
        ("en", "\u{2014} )1", "_:_:_:_:w'0n\n"),
    ]);
}

// A bracket glued behind an announced one takes the longer of the two pauses, not their sum.
#[test]
fn a_bracket_glued_behind_an_announced_one_does_not_add_its_pause() {
    let rows: Vec<Row> = [
        ("en", "}(0", "r'aItbreIs_:_: z'i@roU\n"),
        ("en", "}\u{2018}dog", "r'aItbreIs_:_: d'0g\n"),
        ("en", "}0", "r'aItbreIs_: z'i@roU\n"),
        ("lv", "}\u{2018}0", "f'igu:Riekava ts'iet_:_: n'ulle\n"),
        ("lv", "} \u{2018}0", "f'igu:Riekava ts'iet_:_:_: n'ulle\n"),
    ]
    .iter()
    .map(|&(voice, input, x)| Row {
        voice,
        input,
        x: Some(x),
        ..Row::default()
    })
    .collect();
    assert_reader_rows_tuned(&rows, |t| t.options.punct = Some(vec!['}']), |_| {});
}

// A character C reads as a silent word does not give a clause-opening pause a word break.
#[test]
fn a_silent_character_behind_a_clause_opening_bracket_leaves_no_word_break() {
    rows(&[
        ("en", "\u{2014}\u{3008}1", "_:_:w'0n\n"),
        ("en", "\u{2014} \u{3008} 1", "_:_:w'0n\n"),
        ("en", "(\u{e000}1", "_:_:w'0n\n"),
    ]);
}

// A silent character is a C word, so a dash or quote behind it is not clause-initial.
#[test]
fn a_pause_behind_a_clause_opening_silent_character_is_kept() {
    rows(&[
        ("en", "\u{3008} --a", "_:_:'eI\n"),
        ("en", "x. \u{3008}--a", "'Eks\n_:_:'eI\n"),
        ("en", "\u{3008}\u{2019} a", "_:_:'eI\n"),
        ("en", "\u{3008}\u{3008}--a", "_:_:'eI\n"),
        ("en", "\u{3008} --(a", "_:_:_:_:'eI\n"),
    ]);
}

// C gives the word behind a bracket the longer of the bracket's pause and the quote's or dash's.
#[test]
fn a_quote_or_dash_behind_a_pending_bracket_pause_adds_none() {
    rows(&[
        ("en", "( 'a", "_:_:'eI\n"),
        ("en", "x. ( 'a", "'Eks\n_:_:'eI\n"),
        ("en", "\"\u{3008} --a", "_:_:'eI\n"),
    ]);
}

// A silent character or bracket is a C word, so the word before it is not at the clause end.
#[test]
fn a_word_followed_by_a_silent_character_is_not_at_the_clause_end() {
    rows(&[
        ("en", "a\u{3008}", "'a#\n"),
        ("en", "a )", "'a#\n"),
        ("en", "a \"", "'a#\n"),
        ("en", "a '", "'eI\n"),
        ("en", "a -", "'eI\n"),
    ]);
}

// A letter glued behind a number is read after the number's digit, wherever the clause goes on.
#[test]
fn a_letter_glued_behind_a_number_is_read_after_its_digit() {
    rows(&[
        ("en", "3a\u{3008}", "Tr'i:; 'eI\n"),
        ("en", "3a )", "Tr'i:; 'eI\n"),
        ("en", "3a \"", "Tr'i:; 'eI\n"),
        ("en", "3a dog", "Tr'i:; 'eI d'0g\n"),
        ("en", "3a b", "Tr'i:; 'eI b'i:\n"),
        ("en", "3 a )", "Tr'i:; a#\n"),
    ]);
}

// Quote and dash pauses with no C word between them keep the longest, not their sum.
#[test]
fn a_quote_behind_a_pause_in_the_same_c_word_gap_adds_none() {
    rows(&[
        ("en", "\u{ff1f}\u{201d} \u{2019}b", "_:_:b'i:\n"),
        ("en", "a. \u{ff1f}\u{201d} \u{2019}b", "'eI\n_:_:b'i:\n"),
        ("en", "\u{ff1f}--\u{2019}a", "_:_:'eI\n"),
    ]);
}

// The pause a silent character keeps opens the clause, so no word break precedes a number.
#[test]
fn a_number_behind_a_clause_opening_silent_character_has_no_word_break() {
    rows(&[
        ("en", "\u{ff01}--3", "_:_:Tr'i:\n"),
        ("en", "\u{3008} --30", "_:_:T'3:ti\n"),
        ("en", "x. \u{ff01}--3", "'Eks\n_:_:Tr'i:\n"),
    ]);
}

// A quote the rules leave unmatched pauses the next word, also when it is in a replacement.
#[test]
fn a_quote_in_a_text_replacement_pauses_the_next_word() {
    rows(&[
        ("mt", "km x", "k,i:lom'etrI_:_: 'eSSe\n"),
        ("mt", "mm x", "m,IlIm'etrI_:_: 'eSSe\n"),
        ("mt", "km (x", "k,i:lom'etrI_:_:_:_: 'eSSe\n"),
        (
            "mt",
            "km (\u{435}\u{442}",
            "k,i:lom'etrI_:_: _:(en)sI2r'IlIk_:j'E: _:sI2r'IlIk_:t'E:(mt)\n",
        ),
        (
            "mt",
            "km \u{435}\u{442}",
            "k,i:lom'etrI _:(en)sI2r'IlIk_:j'E: _:sI2r'IlIk_:t'E:(mt)\n",
        ),
        (
            "mt",
            "km -- \u{435}\u{442}",
            "k,i:lom'etrI _:(en)sI2r'IlIk_:j'E: _:sI2r'IlIk_:t'E:(mt)\n",
        ),
        ("mt", "x km", "'eSSe k,i:lom'etrI\n"),
        ("mt", "km, x", "k,i:lom'etrI\n'eSSe\n"),
        ("mt", "km 'x", "k,i:lom'etrI_:_: 'eSSe\n"),
        (
            "el",
            "\u{3c3}' (\u{3b1}\u{3c5}\u{3c4}\u{3cc}",
            "s_:_: aft'o\n",
        ),
    ]);
}

// C inserts no pause before a word its rules abandon and respell letter by letter.
#[test]
fn a_word_respelled_letter_by_letter_drops_the_pause_before_it() {
    rows(&[
        ("en", "x (\u{438}\u{432}", "'Eks 'I: v'E:\n"),
        ("en", "x \u{2019}\u{438}\u{432}", "'Eks 'I: v'E:\n"),
        ("en", "x -- \u{438}\u{432}", "'Eks 'I: v'E:\n"),
        ("en", "\u{ff1b}\u{2019}\u{438}\u{432}", "'I: v'E:\n"),
        (
            "mt",
            "\u{ff1b}\u{2019}\u{438}\u{432}",
            "_:(en)sI2r'IlIk_:'I: _:sI2r'IlIk_:v'E:(mt)\n",
        ),
        ("en", "x (\u{438}", "'Eks_:_: 'I:\n"),
        (
            "ms",
            ")\u{1}@\u{fb01}e",
            "_:_:a k'EOng k,odeh'uR2uf_|'Ef_|b'i:_|k'osoN_|s'atu_: 'i:\n",
        ),
    ]);
}

/// A mark glued to a bracket or dash is part of its C word, so the respelled word after it
/// takes the pause; an apostrophe or a blank leaves the pause with the mark.
#[test]
fn a_mark_between_a_pause_and_a_respelled_word_takes_the_pause_when_it_is_its_own_word() {
    rows(&[
        (
            "mt",
            "x )@\u{438}\u{432}",
            "'eSSe _'at _:(en)sI2r'IlIk_:'I: _:sI2r'IlIk_:v'E:(mt)\n",
        ),
        (
            "mt",
            "x \u{2014}@\u{438}\u{432}",
            "'eSSe _'at _:(en)sI2r'IlIk_:'I: _:sI2r'IlIk_:v'E:(mt)\n",
        ),
        (
            "mt",
            "x ) @\u{438}\u{432}",
            "'eSSe_:_: _'at _:(en)sI2r'IlIk_:'I: _:sI2r'IlIk_:v'E:(mt)\n",
        ),
        (
            "mt",
            "x ) (\u{438}\u{432}",
            "'eSSe_:_: _:(en)sI2r'IlIk_:'I: _:sI2r'IlIk_:v'E:(mt)\n",
        ),
        (
            "mt",
            "x \u{2019}@\u{438}\u{432}",
            "'eSSe_:_: _'at _:(en)sI2r'IlIk_:'I: _:sI2r'IlIk_:v'E:(mt)\n",
        ),
        (
            "mt",
            "x \u{2019})\u{438}\u{432}",
            "'eSSe_:_: _:(en)sI2r'IlIk_:'I: _:sI2r'IlIk_:v'E:(mt)\n",
        ),
        (
            "mt",
            "x \u{2019}'\u{438}\u{432}",
            "'eSSe _:(en)sI2r'IlIk_:'I: _:sI2r'IlIk_:v'E:(mt)\n",
        ),
        (
            "mt",
            "x --@\u{438}\u{432}",
            "'eSSe_:_: _'at _:(en)sI2r'IlIk_:'I: _:sI2r'IlIk_:v'E:(mt)\n",
        ),
        (
            "mt",
            "x -- -\u{438}\u{432}",
            "'eSSe_:_: _:(en)sI2r'IlIk_:'I: _:sI2r'IlIk_:v'E:(mt)\n",
        ),
        (
            "pt",
            "x \u{2019}\u{201e}i\u{1ec7}",
            "S'is#_:_: 'i l'etR&__|'um_|'E_|s'e_|s'Ety_:\n",
        ),
        (
            "ja",
            "x \u{b4}>\u{e7}a",
            "_:(en)'Eks(ja)_:_: _:(en)s,i:_|s@d'Ila#_| _:'eI(ja)\n",
        ),
    ]);
}

// C ends a word at the apostrophe, so a bracket glued after it is a silent word that takes
// the apostrophe's pause and leaves its own for the next word.
#[test]
fn a_bracket_glued_after_an_apostrophe_pauses_twice() {
    rows(&[
        ("en", "x ') c", "'Eks_:_:_:_: s'i:\n"),
        ("en", "x ')", "'Eks_:_:\n"),
        ("en", "x \u{2019}\u{201d} c", "'Eks_:_:_:_: s'i:\n"),
        ("en", "/'( c", "sl'aS_:_:_:_: s'i:\n"),
        ("en", "<')c", "_:_:_:_:s'i:\n"),
        ("en", "x ') ') c", "'Eks_:_:_:_:_:_: s'i:\n"),
        ("en", "x '' c", "'Eks_:_: s'i:\n"),
        ("en", "') c", "_:_:s'i:\n"),
        ("en", "x s') c", "'Eks 'Es_:_: s'i:\n"),
        ("en", "x ')\u{b4} c", "'Eks_:_:_:_: s'i:\n"),
        ("en", "x ')) c", "'Eks_:_:_:_: s'i:\n"),
        ("en", "x '\u{201d}\u{201d} c", "'Eks_:_:_:_: s'i:\n"),
    ]);
}

// A symbol glued after the bracket joins it in one word, which takes only the apostrophe's pause.
#[test]
fn a_bracket_glued_to_a_symbol_after_an_apostrophe_pauses_once() {
    rows(&[
        ("en", "x '\"\\", "'Eks_:_: b'akslaS\n"),
        ("en", "x '\u{2018}+", "'Eks_:_: pl'Vs\n"),
        ("en", "x ')+", "'Eks_:_: pl'Vs\n"),
        ("en", "x '\u{2014}", "'Eks\n"),
    ]);
}

// A silent character between a switched word and the next one does not hold back the switch.
#[test]
fn a_switch_closes_on_its_word_across_a_silent_character() {
    rows(&[
        ("yue", "o\u{3008} 1", "(en)'oU1(yue)_| j'a1t_|\n"),
        ("yue", "o \u{3008} 1", "(en)'oU1(yue)_| j'a1t_|\n"),
        ("yue", "o\u{3008}, o", "(en)'oU1(yue)_|\n(en)'oU1(yue)_|\n"),
        ("yue", "o\u{3008}", "(en)'oU1(yue)_|\n"),
        (
            "cmn",
            "\u{627}\u{645}\u{3008} 1",
            "(ar)'a55m(cmn)_| j'i55_|\n",
        ),
        (
            "cmn",
            "\u{627}\u{645}\u{3008} \u{627}\u{645}",
            "(ar)'a55m_| 'a55m(cmn)_|\n",
        ),
    ]);
}

// C `CalcPitches` returns before the emphasis lowering for a tone language.
#[test]
fn a_tone_language_does_not_lower_the_word_before_an_emphasized_one() {
    rows(&[
        ("vi", "x \u{1}3Fca", "'i3c_!_| k'a:7_|\n"),
        (
            "yue",
            "x \u{1}3Fca",
            "(en)'E1ks(yue)_!_| (en)k'A:1(yue)_|\n",
        ),
    ]);
}

// A symbol glued to the one before it is part of the same C word and takes no pause of its own.
#[test]
fn a_symbol_glued_behind_a_dot_has_no_second_emphasis_pause() {
    let engine = espeak_ng::EspeakNg::builder()
        .voice("sk")
        .data_dir(std::path::Path::new("espeak-ng-data"))
        .build()
        .expect("sk data loads");
    assert_eq!(engine.synth("\u{1}3F.@").expect("synth").0.len(), 19893);
}

// Sample count from espeak-ng f0fb11a8 `-v en -w`. A `.` between two symbols is part of their C word.
#[test]
fn a_dot_between_symbols_has_no_emphasis_pause_of_its_own() {
    let engine = espeak_ng::EspeakNg::builder()
        .voice("en")
        .data_dir(std::path::Path::new("espeak-ng-data"))
        .build()
        .expect("en data loads");
    assert_eq!(engine.synth("\u{1}3F#.×").expect("synth").0.len(), 28961);
}

// C emphasizes a word before it translates it, so a word read in another language takes the
// emphasis stress and the pause too.
#[test]
fn an_emphasized_word_of_another_language_keeps_its_emphasis() {
    rows(&[
        ("id", "\u{1}3F\u{62d}\u{628}", "_!(ar)H'ub:(id)\n"),
        (
            "id",
            "\u{1}3F\u{62d}\u{628} *",
            "_!(ar)H'ub:(id)_! b'intaN\n",
        ),
        (
            "en",
            "x \u{1}3F\u{62d}\u{628} \u{1}1F dog",
            ",Eks_! (ar)H'ub:(en) d'0g\n",
        ),
    ]);
}

// C blanks the second dash of a pair, so an apostrophe behind `--` still opens the clause.
#[test]
fn an_apostrophe_behind_a_dash_pair_still_opens_the_clause() {
    rows(&[
        ("en", "--'hello' he said.", "h@l'oU_:_: hi: s'Ed\n"),
        ("en", "Wait. --'No,' she said.", "w'eIt\nn'oU\nSi: s'Ed\n"),
        ("en", "--'a", "'eI\n"),
        ("en", "--\u{2019}a", "'eI\n"),
        ("en", "--\u{b4}a", "'eI\n"),
        ("en", "--'3", "Tr'i:\n"),
        ("en", "----'a", "'eI\n"),
        ("en", "---'a", "_:_:'eI\n"),
    ]);
}

// C drops a soft hyphen, a zero width non-joiner and a variation selector, so none is a word.
#[test]
fn an_ignored_character_is_not_a_word() {
    rows(&[
        ("en", "to \u{ad}", "t'u:\n"),
        ("en", "to \u{fe0f}", "t'u:\n"),
        ("en", "to \u{200c}", "t'u:\n"),
        ("en", "a \u{ad}\u{ad}", "'eI\n"),
        ("en", "\u{ad}'dog", "d'0g\n"),
        ("en", "\u{200c}'dog", "d'0g\n"),
        ("en", "\u{ad}'s", "'Es\n"),
        ("de", "\u{ad}'dog", "d'o:k\n"),
        ("en", "\u{1}3F\u{ad}\u{1}1F a", "'eI\n"),
        ("en", "\u{1}3Fa \u{ad}", "_!'eI\n"),
        ("en", "'\u{ad}' a", "'eI\n"),
    ]);
}

// A bracket's pause opens the clause, so no word break comes between it and a number, whether or
// not a blank follows the bracket.
#[test]
fn a_number_behind_a_clause_opening_bracket_has_no_word_break() {
    rows(&[
        ("en", "\u{2014} 1", "_:_:w'0n\n"),
        ("en", "\u{2014}\u{a0}10", "_:_:t'En\n"),
        ("en", "( ( 10", "_:_:_:_:t'En\n"),
        ("sw", "a\n\n\u{2014}\u{a0}10", "'a\n_:_:k'umi\n"),
    ]);
}

// C names a mark from the dictionary of the voice and then of English, never from English rules,
// so `+` and a soft hyphen stay silent under `--punct` where no entry names them.
#[test]
fn a_mark_without_a_dictionary_name_is_not_named_under_punct() {
    let rows: Vec<Row> = [
        ("ja", "+", "\n"),
        ("ja", "x + y", "_:(en)'Eks _:w'aI(ja)\n"),
        ("he", "1 + 1", "aX'at aX'at\n"),
        ("de", "\u{ad}", "\n"),
    ]
    .iter()
    .map(|&(voice, input, x)| Row {
        voice,
        input,
        x: Some(x),
        ..Row::default()
    })
    .collect();
    assert_reader_rows_tuned(&rows, |t| t.options.punct = Some(Vec::new()), |_| {});
}
