#[path = "common/reader_rows.rs"]
mod reader_rows;
#[path = "common/reader_rows_default.rs"]
mod reader_rows_default;

use reader_rows::Row;
use reader_rows_default::assert_reader_rows;

#[test]
fn clauses_on_one_line_are_spaced_in_mnemonics_and_ipa() {
    assert_reader_rows(&[Row {
        voice: "hr",
        input: "你好»\n\n",
        x: Some("_:(en)tS'aIni:z(hr)slovo _:(en)tS'aIni:z(hr)slovo\n"),
        ipa: Some("(en)tʃˈaɪniːz(hr)slovo (en)tʃˈaɪniːz(hr)slovo\n"),
        wav: Some((98934, 0x6ce2_3fb8_23d4_910f)),
        events: Some(0xc4f2_6a35_1acc_adac),
    }]);
}

#[test]
fn a_closing_quote_keeps_one_space_between_letter_names() {
    assert_reader_rows(&[Row {
        voice: "lt",
        input: "中文》",
        x: Some("_:(en)tS'aIni:z(lt)l'et@ _:(en)tS'aIni:z(lt)l'et@\n"),
        ipa: Some("(en)tʃˈaɪniːz(lt)l̩ˈetə (en)tʃˈaɪniːz(lt)l̩ˈetə\n"),
        wav: Some((91576, 0x9670_66dc_0328_68fd)),
        events: Some(0x8287_aaba_bbe2_d27c),
    }]);
}

#[test]
fn a_length_past_the_words_own_text_keeps_words_paired_in_order() {
    assert_reader_rows(&[Row {
        voice: "fa",
        input: "+\u{1}1Y<12\n",
        x: Some("(en)pl'Vs(fa) ,alAm,atek'utSekt,aR dav'Azdah\n"),
        wav: Some((107322, 0x6734_e54f_eea9_e7bf)),
        events: Some(0x4264_a77b_3fa4_168b),
        ..Row::default()
    }]);
}

#[test]
fn thousands_groups_match_c_in_every_field() {
    assert_reader_rows(&[Row {
        voice: "en",
        input: "1,234,567",
        x: Some("w'0n m'Ili@n_! t'u:h'VndrI2d@n T'3:ti f'o@ T'aUz@nd_! f'aIvh'VndrI2d@n s'Iksti s'Ev@n\n"),
        ipa: Some("wˈɒn mˈɪliən tˈuːhˈʌndɹɪdən θˈɜːti fˈɔː θˈaʊzənd fˈaɪvhˈʌndɹɪdən sˈɪksti sˈɛvən\n"),
        wav: Some((190354, 0x6eb7_8fec_70fa_0826)),
        events: Some(0x3d52_90c4_1c50_406e),
    }]);
}
