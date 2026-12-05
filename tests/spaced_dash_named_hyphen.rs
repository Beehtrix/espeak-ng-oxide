// `TranslateClause` turns a dash between blanks (and a doubled one) into a blank with a pause
// before the next word.  The word list never sees it, so a language whose list names the
// hyphen (Greek `minus`) does not say that name.
// Expected values come from `espeak-ng -v el -q -x|--ipa <text>` and
// `espeak-ng -v el -w out.wav <text>` (sample count and FNV-1a 64 hash of the PCM bytes),
// C f0fb11a8.

mod repo_data;
#[path = "common/spoken.rs"]
mod spoken;

use spoken::assert_spoken;

/// (input, `-x`, `--ipa`, samples, PCM hash)
type Case = (&'static str, &'static str, &'static str, usize, u64);

const CASES: [Case; 3] = [
    (
        "αβ - αυτό",
        "'av_:_: aft'o",
        "ˈav aftˈo",
        20908,
        0xe485_3fcb_08d5_02a3,
    ),
    (
        "αβ -- αυτό",
        "'av_:_: aft'o",
        "ˈav aftˈo",
        20908,
        0xe485_3fcb_08d5_02a3,
    ),
    (
        "αβ - - αυτό",
        "'av_:_: aft'o",
        "ˈav aftˈo",
        20908,
        0xe485_3fcb_08d5_02a3,
    ),
];

#[test]
fn a_dash_between_blanks_is_a_pause_in_greek() {
    if repo_data::load(|dir| std::fs::metadata(dir.join("el_dict"))).is_none() {
        return;
    }
    let cases = CASES.map(|(input, x, ipa, samples, hash)| {
        (vec!["-v", "el"], input, (x, ipa, 2 * samples, hash))
    });
    assert_spoken((&[], &["--"]), cases);
}
