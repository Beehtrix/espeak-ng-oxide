//! Clauses with nothing to say, as C `ReadClause` and `SpeakNextClause` count and print them,
//! on the clause reader path.

#[path = "common/reader_rows.rs"]
mod reader_rows;
#[path = "common/reader_rows_default.rs"]
mod reader_rows_default;

use reader_rows::Row;
use reader_rows_default::assert_reader_rows;

/// One input with the C output it must match.
type Case = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    usize,
    u64,
    u64,
);

fn row(&(voice, input, x, ipa, bytes, pcm, events): &Case) -> Row<'static> {
    Row {
        voice,
        input,
        x: Some(x),
        ipa: Some(ipa),
        wav: Some((bytes, pcm)),
        events: Some(events),
    }
}

fn check(cases: &[Case]) {
    assert_reader_rows(&cases.iter().map(row).collect::<Vec<_>>());
}

/// Checks the traces and the sound, not the events.
fn check_sound(
    voice: &'static str,
    input: &'static str,
    x: &'static str,
    ipa: &'static str,
    wav: (usize, u64),
) {
    assert_reader_rows(&[Row {
        voice,
        input,
        x: Some(x),
        ipa: Some(ipa),
        wav: Some(wav),
        events: None,
    }]);
}

/// C `MakePhonemeList` gives the word start to a `pd_INSERTPHONEME`, here the `@-` before `r`.
#[test]
fn an_inserted_phoneme_takes_the_word_start() {
    check(&[(
        "ru",
        "а рот",
        "a# @-r'ot\n",
        "a rˈot\n",
        27260,
        0x646b_6dec_45a0_6c5e,
        0x6338_7b53_945b_9309,
    )]);
}

#[test]
fn russian_underscores_and_lone_letters() {
    check(&[
        (
            "ru",
            "_ _ _ _",
            "\n",
            "\n",
            308,
            0xc10f_a6af_0a66_b7b5,
            0x2d56_5e09_1abf_7352,
        ),
        (
            "ru",
            "я _ _ _ б",
            "'ja b'E\n",
            "ˈja bˈɛ\n",
            29480,
            0x3308_cf97_7a57_78de,
            0x2b43_1dcc_4ba1_41af,
        ),
        (
            "ru",
            "_ a",
            "(en)'eI(ru)\n",
            "(en)ˈeɪ(ru)\n",
            24270,
            0x1acf_5dc8_c013_5aee,
            0xe062_315e_f5d6_cbec,
        ),
        (
            "ru",
            "_",
            "\n",
            "\n",
            308,
            0xc10f_a6af_0a66_b7b5,
            0xfd05_2f61_f36b_7398,
        ),
    ]);
}

#[test]
fn russian_clauses_around_a_control_character() {
    check(&[
        (
            "ru",
            "a \u{1}V Ok",
            "(en)'eI(ru)\n(en),oUk'eI(ru)\n",
            "(en)ˈeɪ(ru)\n(en)ˌəʊkˈeɪ(ru)\n",
            42152,
            0x25ee_6e4a_5a79_09ba,
            0x36af_98b3_b6c7_1514,
        ),
        (
            "ru",
            "a \u{1}V . Ok",
            "(en)'eI(ru)\n(en),oUk'eI(ru)\n",
            "(en)ˈeɪ(ru)\n(en)ˌəʊkˈeɪ(ru)\n",
            42152,
            0x25ee_6e4a_5a79_09ba,
            0x68ec_6d6e_967e_f380,
        ),
    ]);
}

#[test]
fn russian_marks_before_a_word() {
    check(&[
        (
            "ru",
            "~ . ok",
            "t;'ilda# (en),oUk'eI(ru)\n",
            "tʲˈiɭda (en)ˌəʊkˈeɪ(ru)\n",
            43260,
            0xafe0_5493_6dba_b8ce,
            0x1eb5_3456_eccd_e400,
        ),
        (
            "ru",
            "% . ok",
            "p@-rV#ts'Ent (en),oUk'eI(ru)\n",
            "prʌtsˈɛnt (en)ˌəʊkˈeɪ(ru)\n",
            56038,
            0x3fcd_3639_6cd5_ac98,
            0x18ea_43c6_7eb9_3f67,
        ),
        (
            "ru",
            "... . ok",
            "(en),oUk'eI(ru)\n",
            "(en)ˌəʊkˈeɪ(ru)\n",
            33110,
            0x0940_0221_5eeb_8f3f,
            0x9009_48f6_c9f8_c1c4,
        ),
        (
            "ru",
            "~ .) Ok",
            "t;'ilda#_:_: (en),oUk'eI(ru)\n",
            "tʲˈiɭda (en)ˌəʊkˈeɪ(ru)\n",
            48108,
            0x5e8a_623c_afe8_bfce,
            0x6447_3931_65e5_87cc,
        ),
        (
            "ru",
            "-. Ok",
            "(en),oUk'eI(ru)\n",
            "(en)ˌəʊkˈeɪ(ru)\n",
            33110,
            0x0940_0221_5eeb_8f3f,
            0x134c_92d7_77db_3bd4,
        ),
        (
            "ru",
            "~\u{200d}. Ok",
            "t;'ilda# (en),oUk'eI(ru)\n",
            "tʲˈiɭda (en)ˌəʊkˈeɪ(ru)\n",
            43260,
            0xafe0_5493_6dba_b8ce,
            0xfcd7_9975_60c3_b219,
        ),
        (
            "ru",
            "~\u{f0b}. Ok",
            "t;'ilda# (en),oUk'eI(ru)\n",
            "tʲˈiɭda (en)ˌəʊkˈeɪ(ru)\n",
            43260,
            0xafe0_5493_6dba_b8ce,
            0x1eb5_3456_eccd_e400,
        ),
        (
            "ru",
            "~ .- Ok",
            "t;'ilda# (en),oUk'eI(ru)\n",
            "tʲˈiɭda (en)ˌəʊkˈeɪ(ru)\n",
            43260,
            0xafe0_5493_6dba_b8ce,
            0xb33a_d184_875b_4952,
        ),
    ]);
    check_sound(
        "ru",
        "~\u{ad}. Ok",
        "t;'ilda# (en),oUk'eI(ru)\n",
        "tʲˈiɭda (en)ˌəʊkˈeɪ(ru)\n",
        (43260, 0xafe0_5493_6dba_b8ce),
    );
}

#[test]
fn russian_marks_between_dots_and_dashes() {
    check(&[
        (
            "ru",
            "a - b",
            "(en)'eI(ru)_:_: (en)b'i:(ru)\n",
            "(en)ˈeɪ(ru) (en)bˈiː(ru)\n",
            40206,
            0xb02b_b553_def0_6154,
            0x2233_da48_1ca7_bf63,
        ),
        (
            "ru",
            "~ . - . ~",
            "t;'ilda#_:_: t;'ilda#\n",
            "tʲˈiɭda tʲˈiɭda\n",
            39096,
            0x6486_c272_16a6_c35d,
            0x65cf_fea1_9120_0aba,
        ),
        (
            "ru",
            "+ . - . =",
            "pl;'u\"s_:_: @-ravn'o\n",
            "pɭʲˈu\"s ravnˈo\n",
            48600,
            0xb97f_468f_c1b0_07c3,
            0x4aba_5725_4bac_51cf,
        ),
    ]);
}

#[test]
fn polish_marks_before_a_word() {
    check(&[
        (
            "pl",
            "~ . ok",
            "t'ylda Ok'OwO\n",
            "tˈɨlda ɔkˈɔwɔ\n",
            49828,
            0x7d5a_a230_b108_ca59,
            0x0c71_0690_b841_7c4a,
        ),
        (
            "pl",
            "% . ok",
            "pR'OtsEnt Ok'OwO\n",
            "prˈɔtsɛnt ɔkˈɔwɔ\n",
            59608,
            0x0327_a29e_4f12_b7a3,
            0x5873_2020_8ed8_c65a,
        ),
        (
            "pl",
            "... . ok",
            "Ok'OwO\n",
            "ɔkˈɔwɔ\n",
            33620,
            0x0dde_06a9_d67f_555a,
            0x3158_5bed_0a90_00d7,
        ),
        (
            "pl",
            "~ .) Ok",
            "t'ylda_:_: Ok'OwO\n",
            "tˈɨlda ɔkˈɔwɔ\n",
            56328,
            0x78e3_d882_0443_c287,
            0xb97e_c6de_0713_16ef,
        ),
        (
            "pl",
            "-. Ok",
            "Ok'OwO\n",
            "ɔkˈɔwɔ\n",
            33620,
            0x0dde_06a9_d67f_555a,
            0xd148_e135_c3da_2727,
        ),
        (
            "pl",
            "~\u{f0b}. Ok",
            "t'ylda Ok'OwO\n",
            "tˈɨlda ɔkˈɔwɔ\n",
            49828,
            0x7d5a_a230_b108_ca59,
            0x0c71_0690_b841_7c4a,
        ),
    ]);
    check_sound(
        "pl",
        "~\u{ad}. Ok",
        "t'ylda Ok'OwO\n",
        "tˈɨlda ɔkˈɔwɔ\n",
        (49828, 0x7d5a_a230_b108_ca59),
    );
}

#[test]
fn polish_marks_between_dots_and_dashes() {
    check(&[
        (
            "pl",
            "a - b",
            "_!a__:_: b'E\n",
            "a bˈɛ\n",
            33842,
            0xebc2_b5b8_a702_7e37,
            0x3d30_e7b0_57ce_68ff,
        ),
        (
            "pl",
            "~ . - . ~",
            "t'ylda_:_: t'ylda\n",
            "tˈɨlda tˈɨlda\n",
            56150,
            0x0965_8bd3_ebbf_d823,
            0x5abd_8d1f_2b8e_0bed,
        ),
        (
            "pl",
            "+ . - . =",
            "pl'us_:_: R'uvna S;,E\n",
            "plˈus rˈuvna ɕˌɛ\n",
            58874,
            0xf646_e490_01b9_6bf4,
            0x3272_6461_9747_69a1,
        ),
        (
            "pl",
            "- . itd ok",
            ",i tag d'alEj Ok'OwO\n",
            "ˌi taɡ dˈalɛj ɔkˈɔwɔ\n",
            61544,
            0x3ef0_56a7_e0ee_cc8f,
            0x00aa_3a21_3873_9377,
        ),
    ]);
}

#[test]
fn a_lone_separator_ends_with_the_count_c_gives() {
    check(&[
        (
            "fi",
            "\u{2009}",
            "\n",
            "\n",
            308,
            0xc10f_a6af_0a66_b7b5,
            0xfd05_2f61_f36b_7398,
        ),
        (
            "lt",
            "\u{2028}",
            "\n",
            "\n",
            308,
            0xc10f_a6af_0a66_b7b5,
            0xfd05_2f61_f36b_7398,
        ),
        (
            "pt",
            "\u{85}",
            "\n",
            "\n",
            308,
            0xc10f_a6af_0a66_b7b5,
            0xfd05_2f61_f36b_7398,
        ),
        (
            "th",
            "\u{2009}\n\n",
            "\n",
            "\n",
            308,
            0xc10f_a6af_0a66_b7b5,
            0x1026_3a91_5326_7bd6,
        ),
        (
            "ja",
            "\u{1}.\n\n",
            "\n",
            "\n",
            308,
            0xc10f_a6af_0a66_b7b5,
            0xc371_5b52_30ed_fb00,
        ),
    ]);
}

#[test]
fn dash_runs_around_a_dot() {
    check(&[
        (
            "uk",
            "--- . --- so",
            "m'i:nus_:_: m'i:nus (en)s'oU(uk)\n",
            "mˈiːnus mˈiːnus (en)sˈəʊ(uk)\n",
            88338,
            0x73ad_dbe0_b1ec_649f,
            0xb961_de38_f419_941a,
        ),
        (
            "el",
            "--- . --- so",
            "m'i;on_:_: m'i;on (en)s'oU(el)\n",
            "mˈion mˈion (en)sˈəʊ(el)\n",
            58514,
            0x1aca_77d0_80e8_67b0,
            0x82aa_2b7f_31fc_f15c,
        ),
    ]);
}

/// Checks the `-x` trace only.
fn check_trace(voice: &'static str, input: &'static str, x: &'static str) {
    assert_reader_rows(&[Row {
        voice,
        input,
        x: Some(x),
        ipa: None,
        wav: None,
        events: None,
    }]);
}

#[test]
fn a_second_dash_run_keeps_its_pause() {
    check_trace("en", "a --- --- b", "a#_:_:_:_: b'i:\n");
    check_trace("en", "a --- ---- b", "a#_:_:_:_: b'i:\n");
}

#[test]
fn a_pause_still_pending_takes_in_the_next_dash_run() {
    check_trace("en", "a ---- ---- b", "a#_:_: b'i:\n");
    check_trace("en", "a ---- - b", "a#_:_: b'i:\n");
    check_trace("en", "a ---- --- b", "a#_:_: b'i:\n");
    check_trace("en", "a ---- -- b", "a#_:_: b'i:\n");
    check_trace("en", "a ------ - b", "a#_:_: b'i:\n");
}

#[test]
fn a_dash_is_spaced_only_between_literal_spaces() {
    check_trace("en", "a ---\n- b", "a#_:_: b'i:\n");
    check_trace("en", "a ---\t- b", "a#_:_: b'i:\n");
    check_trace("en", "a -\n b", "a# b'i:\n");
    check_trace("en", "a -\tb", "a# b'i:\n");
    check_trace("en", "a\n- b", "a# b'i:\n");
    check_trace("en", "a -\u{a0}b", "a# b'i:\n");
    check_trace("en", "a - \nb", "a#_:_: b'i:\n");
    check_trace("en", "a - \tb", "a#_:_: b'i:\n");
}

#[test]
fn a_dash_inside_a_bracket_word_leaves_the_bracket_pause_pending() {
    check_trace("en", "a (- -- b", "a#_:_: b'i:\n");
    check_trace("en", "a (- --) b", "a#_:_:_:_: b'i:\n");
    check_trace("en", "a (- --( b", "a#_:_:_:_: b'i:\n");
}

#[test]
fn text_with_nothing_to_say() {
    check(&[
        (
            "en",
            "",
            "\n",
            "\n",
            308,
            0xc10f_a6af_0a66_b7b5,
            0x02af_2b0c_1d90_6504,
        ),
        (
            "en",
            "   ",
            "\n",
            "\n",
            308,
            0xc10f_a6af_0a66_b7b5,
            0x82f9_6caf_d2c6_7fb7,
        ),
        (
            "en",
            "\n\n\n",
            "\n",
            "\n",
            308,
            0xc10f_a6af_0a66_b7b5,
            0x82f9_6caf_d2c6_7fb7,
        ),
    ]);
}

#[test]
fn paragraph_separators_break_where_c_breaks() {
    check(&[
        (
            "en",
            "a\r\n\r\nb",
            "'eI\nb'i:\n",
            "ˈeɪ\nbˈiː\n",
            58690,
            0x8427_8856_e0cf_8764,
            0xe5b1_7dc4_40b2_e12a,
        ),
        (
            "en",
            "a\u{2028}\u{2028}b",
            "a# b'i:\n",
            "ɐ bˈiː\n",
            30662,
            0xb163_5c97_12ab_9073,
            0x4d9c_5c82_4ab7_3120,
        ),
    ]);
}
