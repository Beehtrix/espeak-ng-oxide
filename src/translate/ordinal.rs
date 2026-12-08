// src/translate/ordinal.rs
//
// Ordinal numbers, ported from espeak-ng `numbers.c` (`LookupNum2`,
// `LookupNum3`).  The per-language switches are C's `langopts.numbers` and
// `langopts.numbers2` bitmasks, so a language gets the composition C gives it
// (Spanish "vigésimo primero", German "einundzwanzigste", English "hundred
// and first") without a per-language special case here.

use super::{lookup_num_phonemes, trim_lookup, PHON_END_WORD};
use crate::dictionary::file::Dictionary;
use crate::phoneme::load::PhonemeData;
use crate::phoneme::{PHON_PAUSE_SHORT, PHON_STRESS_3, PHON_STRESS_P, PH_VOWEL};

pub(super) const NUM_SWAP_TENS: u32 = 0x10;
pub(super) const NUM_AND_UNITS: u32 = 0x20;
pub(super) const NUM_HUNDRED_AND: u32 = 0x40;
pub(super) const NUM_SINGLE_AND: u32 = 0x80;
pub(super) const NUM_SINGLE_STRESS: u32 = 0x100;
pub(super) const NUM_SINGLE_VOWEL: u32 = 0x200;
pub(super) const NUM_OMIT_1_HUNDRED: u32 = 0x400;
pub(super) const NUM_OMIT_1_THOUSAND: u32 = 0x20_0000;
pub(super) const NUM_ORDINAL_DOT: u32 = 0x1_0000;
pub(super) const NUM_AND_HUNDRED: u32 = 0x4_0000;
pub(super) const NUM_THOUSAND_AND: u32 = 0x8_0000;
pub(super) const NUM_VIGESIMAL: u32 = 0x10_0000;
pub(super) const NUM_ZERO_HUNDRED: u32 = 0x40_0000;
pub(super) const NUM_HUNDRED_AND_DIGIT: u32 = 0x80_0000;
pub(super) const NUM_SINGLE_STRESS_L: u32 = 0x1000_0000;

const NUM2_ORDINAL_NO_AND: u32 = 0x800;
const NUM2_MULTIPLE_ORDINAL: u32 = 0x1000;
const NUM2_NO_TEEN_ORDINALS: u32 = 0x2000;
const NUM2_OMIT_1_HUNDRED_ONLY: u32 = 0x2_0000;
pub(super) const NUM2_ORDINAL_AND_THOUSANDS: u32 = 0x4_0000;
const NUM2_ORDINAL_DROP_VOWEL: u32 = 0x8_0000;
const NUM2_ZERO_TENS: u32 = 0x10_0000;

/// Default `langopts.numbers`: number processing on, nothing else.
const NUM_DEFAULT: u32 = 1;

/// C's `langopts.numbers` and `langopts.numbers2` per language, from
/// `tr_languages.c` (`SetTranslator`).
const C_NUMBER_FLAGS: &[(&str, u32, u32)] = &[
    ("af", 0x10008d0, 0x0),
    ("am", 0x400, 0x0),
    ("an", 0x9200528, 0x800),
    ("ar", 0x2c0470, 0x0),
    ("as", 0x10, 0x0),
    ("az", 0x205508, 0x0),
    ("be", 0x408, 0x42),
    ("bg", 0xb0014e8, 0x0),
    ("bn", 0x10, 0x0),
    ("bpy", 0x1, 0x200),
    ("bs", 0x200454c, 0x14a),
    ("ca", 0x5208528, 0x1800),
    ("cmn", NUM_DEFAULT, 0x0),
    ("cs", 0x1004400, 0x88),
    ("cy", 0x400, 0x0),
    ("da", 0xb010c58, 0x0),
    ("de", 0x1011018, 0x0),
    ("el", 0x108, 0x1802),
    ("en", 0x1000840, 0x0),
    ("eo", 0x1001408, 0x0),
    ("es", 0x5208528, 0x1800),
    ("et", 0x15008, 0x0),
    ("eu", 0x300548, 0x0),
    ("fa", 0x60, 0x0),
    ("fi", 0x15008, 0x0),
    ("fo", 0xb010c58, 0x0),
    ("fr", 0x7129508, 0x0),
    ("ga", 0x200400, 0x0),
    ("gd", 0x200400, 0x0),
    ("grc", 0x108, 0x1802),
    ("gu", 0x10, 0x0),
    ("he", 0x40e0, 0x0),
    ("hi", 0x10, 0x0),
    ("hr", 0x200454c, 0x14a),
    ("ht", 0x1128500, 0x0),
    ("hu", 0xb21b400, 0x0),
    ("hy", 0x1408, 0x0),
    ("ia", 0x5200408, 0x1800),
    ("id", 0x1001008, 0x0),
    ("io", 0x1001468, 0x0),
    ("is", 0x8e8, 0x2),
    ("it", 0xb002608, 0x2000),
    ("jbo", 0x0, 0x0),
    ("ka", 0x130a420, 0x0),
    ("kk", 0xc400, 0x0),
    ("kl", 0xb010c58, 0x0),
    ("kn", 0x1, 0x0),
    ("ko", 0x400, 0x4000),
    ("ku", 0x40460, 0x0),
    ("ky", 0x1, 0x0),
    ("la", 0x1000000, 0x0),
    ("lt", 0x18408, 0x100),
    ("ltg", 0x18408, 0x0),
    ("lv", 0x18408, 0x0),
    ("mk", 0x204428, 0x8a),
    ("mi", 0x0, 0x0),
    ("ml", 0x200400, 0x20000),
    ("mn", 0xc400, 0x0),
    ("my", 0x0, 0x0),
    ("mr", 0x10, 0x0),
    ("ms", 0x1001008, 0x0),
    ("mt", 0x1, 0x0),
    ("nb", 0x11848, 0x0),
    ("ne", 0x10, 0x0),
    ("nl", 0x211c18, 0x0),
    ("no", 0x11848, 0x0),
    ("om", 0x440, 0x200),
    ("or", 0x10, 0x0),
    ("pa", 0x10, 0x0),
    ("pap", 0x5208528, 0x1800),
    ("piqd", 0x0, 0x0),
    ("pl", 0x5008, 0xc0),
    ("pt", 0x2004068, 0x3800),
    ("py", 0x0, 0x0),
    ("qu", 0x0, 0x0),
    ("quc", 0x0, 0x0),
    ("ro", 0x1007028, 0x1e),
    ("ru", 0xa408, 0x20_0042),
    ("rup", 0x7008, 0x0),
    ("sd", 0x10, 0x0),
    ("shn", 0x1, 0x0),
    ("si", 0x1020e000, 0x10000),
    ("sk", 0x1004400, 0x80),
    ("sl", 0x1015418, 0x100),
    ("smj", 0x15418, 0x0),
    ("sq", 0x8068, 0x0),
    ("sr", 0x200454c, 0x14a),
    ("sv", 0x1908, 0x0),
    ("sw", 0x4e0, 0x0),
    ("ta", 0x200000, 0x40000),
    ("te", 0x1, 0x80000),
    ("th", 0x0, 0x0),
    ("tn", 0x4e0, 0x0),
    ("tr", 0x204508, 0x0),
    ("tt", 0x208508, 0x0),
    ("uk", 0xa408, 0x20_0042),
    ("ur", 0x10, 0x0),
    ("uz", 0x0, 0x0),
    ("xex", 0x0, 0x0),
    ("vi", 0xc08008, 0x0),
    ("yue", NUM_DEFAULT, 0x100000),
    ("zh", NUM_DEFAULT, 0x0),
];

/// C's `(langopts.numbers, langopts.numbers2)` for the primary language subtag.
pub(super) fn c_number_flags(lang: &str) -> (u32, u32) {
    C_NUMBER_FLAGS
        .iter()
        .find(|(name, _, _)| *name == lang)
        .map_or((NUM_DEFAULT, 0), |&(_, n1, n2)| (n1, n2))
}

const NUM_THOUS_SPACE: u32 = 0x4;
const NUM_DECIMAL_COMMA: u32 = 0x8;
const NUM_ALLOW_SPACE: u32 = 0x1000;

/// C's `(thousands_sep, decimal_sep)` and whether a space also separates
/// thousands.  `SetTranslator` sets Hungarian, Czech and Slovak by hand;
/// `ProcessLanguageOptions` then lets `NUM_DECIMAL_COMMA` and `NUM_THOUS_SPACE`
/// override whatever came before.
pub(super) fn c_separators(lang: &str, numbers: u32) -> (Option<char>, char, bool) {
    let (mut thousands, mut decimal) = match lang {
        "hu" => (Some(' '), ','),
        "cs" | "sk" => (None, ','),
        _ => (Some(','), '.'),
    };
    if numbers & NUM_DECIMAL_COMMA != 0 {
        (thousands, decimal) = (Some('.'), ',');
    }
    if numbers & NUM_THOUS_SPACE != 0 {
        thousands = None;
    }
    let space = thousands == Some(' ') || numbers & NUM_ALLOW_SPACE != 0;
    (thousands.filter(|&c| c != ' '), decimal, space)
}

/// Everything C's ordinal composition reads: the language switches and the
/// ordinal suffix (`_#<suffix>`) the number carries.
pub(super) struct OrdinalNumbers<'a> {
    pub dict: &'a Dictionary,
    pub phdata: &'a PhonemeData,
    pub numbers: u32,
    pub numbers2: u32,
    pub ph_ordinal2: Vec<u8>,
    pub ph_ordinal2x: Vec<u8>,
    /// Whether the number is an ordinal (C's ordinal bit in `LookupNum3`).
    pub ordinal: bool,
    /// Pronunciation of the last digits found together with the next word
    /// (C `digit_lookup`), and how many digits it covers (`n_digit_lookup`).
    pub digit_lookup: Vec<u8>,
    pub digit_lookup_len: usize,
}

/// C's `NUM_SINGLE_STRESS[_L]`: keep one primary stress in a tens-and-units
/// pair, the last (or with `_L` the first), and demote the others.
pub(super) fn limit_single_stress(numbers: u32, out: &mut [u8]) {
    let demote = |out: &mut [u8], order: &mut dyn Iterator<Item = usize>| {
        let mut seen = false;
        for ix in order {
            if out[ix] == PHON_STRESS_P {
                if seen {
                    out[ix] = PHON_STRESS_3;
                }
                seen = true;
            }
        }
    };
    let len = out.len();
    if numbers & NUM_SINGLE_STRESS_L != 0 {
        demote(out, &mut (0..len));
    } else if numbers & NUM_SINGLE_STRESS != 0 {
        demote(out, &mut (0..len).rev());
    }
}

fn is_stress_code(code: u8) -> bool {
    (2..=8).contains(&code)
}

struct Num2Key {
    value: u32,
    thousandplex: u32,
    control: u32,
    ord_type: char,
    is_ordinal: bool,
    has_digit_lookup: bool,
}

#[derive(Default)]
struct Num2Parts {
    ordinal: Vec<u8>,
    tens: Vec<u8>,
    digits: Vec<u8>,
    found: bool,
    found_ordinal: bool,
}

impl OrdinalNumbers<'_> {
    fn lk(&self, key: &str) -> Vec<u8> {
        trim_lookup(&lookup_num_phonemes(self.dict, key)).to_vec()
    }

    /// C's `Lookup`: the entry replaces `slot` only when it exists.
    fn lk_into(&self, key: &str, slot: &mut Vec<u8>) -> bool {
        let found = self.lk(key);
        let hit = !found.is_empty();
        if hit {
            *slot = found;
        }
        hit
    }

    fn has(&self, flag: u32) -> bool {
        self.numbers & flag != 0
    }

    fn has2(&self, flag: u32) -> bool {
        self.numbers2 & flag != 0
    }

    fn is_vowel(&self, code: u8) -> bool {
        self.phdata.get(code).is_some_and(|p| p.typ == PH_VOWEL)
    }

    fn limit_stress(&self, out: &mut [u8]) {
        limit_single_stress(self.numbers, out);
    }

    /// Tens and units joined by the ordinal rules; returns the phonemes and
    /// whether a conjunction was used.  C `LookupNum2`.
    pub(super) fn num2(&self, value: u32, thousandplex: u32, control: u32) -> (Vec<u8>, bool) {
        if control & 2 != 0 && self.digit_lookup_len == 2 {
            let mut out = self.digit_lookup.clone();
            self.limit_stress(&mut out);
            return (out, false);
        }
        let key = Num2Key {
            value,
            thousandplex,
            control,
            ord_type: if control & 0x20 != 0 { 'q' } else { 'o' },
            is_ordinal: control & 1 != 0,
            has_digit_lookup: !self.digit_lookup.is_empty(),
        };
        let mut parts = Num2Parts::default();

        self.lookup_whole_value(&key, &mut parts);
        if value < 10 && control & 0x10 != 0 {
            parts.tens = self.lk("_0");
        } else if !parts.found {
            self.lookup_tens_and_units(&key, &mut parts);
        }
        self.default_ordinal_suffix(&key, &mut parts);

        let (mut out, used_and) = self.join_parts(&key, parts);
        self.limit_stress(&mut out);
        (out, used_and)
    }

    fn and_variant(&self, thousandplex: u32) -> char {
        if self.has2(NUM2_ORDINAL_AND_THOUSANDS) && thousandplex <= 1 {
            'o'
        } else {
            'a'
        }
    }

    fn lookup_whole_value(&self, k: &Num2Key, p: &mut Num2Parts) {
        if k.has_digit_lookup {
            return;
        }
        if k.control & 8 != 0 {
            p.found = self.lk_into(&format!("_{}fx", k.value), &mut p.digits)
                || self.lk_into(&format!("_{}f", k.value), &mut p.digits);
        } else if k.is_ordinal {
            self.lookup_whole_ordinal(k, p);
        }
        if !p.found {
            self.lookup_whole_cardinal(k, p);
        }
    }

    fn lookup_whole_ordinal(&self, k: &Num2Key, p: &mut Num2Parts) {
        p.ordinal = self.ph_ordinal2.clone();
        if k.control & 4 != 0
            && self.lk_into(&format!("_{}{}x", k.value, k.ord_type), &mut p.digits)
        {
            p.found = true;
            if !self.ph_ordinal2x.is_empty() {
                p.ordinal = self.ph_ordinal2x.clone();
            }
        }
        if !p.found {
            p.found = self.lk_into(&format!("_{}{}", k.value, k.ord_type), &mut p.digits);
        }
        p.found_ordinal = p.found;
    }

    fn lookup_whole_cardinal(&self, k: &Num2Key, p: &mut Num2Parts) {
        if k.control & 2 == 0 {
            let variant = self.and_variant(k.thousandplex);
            p.found = self.lk_into(&format!("_{}{variant}", k.value), &mut p.digits);
        }
        if !p.found && !(k.is_ordinal && self.has2(NUM2_NO_TEEN_ORDINALS)) {
            p.found = self.lk_into(&format!("_{}", k.value), &mut p.digits);
        }
    }

    fn lookup_tens_and_units(&self, k: &Num2Key, p: &mut Num2Parts) {
        let tens = k.value / 10;
        let mut units = k.value % 10;
        if k.is_ordinal && self.lk_into(&format!("_{tens}X{}", k.ord_type), &mut p.tens) {
            p.found_ordinal = true;
            if units != 0 && self.has2(NUM2_MULTIPLE_ORDINAL) {
                p.tens.extend_from_slice(&self.ph_ordinal2);
            }
        }
        if !p.found_ordinal {
            let key = if k.control & 0x200 != 0 {
                format!("_{tens}Xf")
            } else {
                format!("_{tens}X")
            };
            p.tens = self.lk(&key);
        }
        if p.tens.is_empty() && self.has(NUM_VIGESIMAL) {
            units = k.value % 20;
            p.tens = self.lk(&format!("_{}X", tens & 0xfe));
        }
        p.digits.clear();
        if units > 0 {
            self.lookup_units(k, p, units);
        }
    }

    fn lookup_units(&self, k: &Num2Key, p: &mut Num2Parts, units: u32) {
        if k.control & 2 != 0 && k.has_digit_lookup {
            p.digits = self.digit_lookup.clone();
            p.found_ordinal = true;
            p.ordinal.clear();
            return;
        }
        let mut hit = k.control & 8 != 0 && self.lk_into(&format!("_{units}f"), &mut p.digits);
        if k.is_ordinal
            && !self.has(NUM_SWAP_TENS)
            && self.lk_into(&format!("_{units}{}", k.ord_type), &mut p.digits)
        {
            hit = true;
            p.found_ordinal = true;
        }
        if !hit && (k.control & 2 == 0 || self.has(NUM_SWAP_TENS)) {
            let variant = self.and_variant(k.thousandplex);
            hit = self.lk_into(&format!("_{units}{variant}"), &mut p.digits);
        }
        if !hit {
            self.lk_into(&format!("_{units}"), &mut p.digits);
        }
    }

    fn default_ordinal_suffix(&self, k: &Num2Key, p: &mut Num2Parts) {
        if !(k.is_ordinal && !p.found_ordinal && p.ordinal.is_empty()) {
            return;
        }
        if k.value >= 20 && (k.value.is_multiple_of(10) || self.has(NUM_SWAP_TENS)) {
            p.ordinal = self.lk("_ord20");
        }
        if p.ordinal.is_empty() {
            p.ordinal = self.lk("_ord");
        }
    }

    fn join_parts(&self, k: &Num2Key, mut p: Num2Parts) -> (Vec<u8>, bool) {
        if self.has(NUM_SWAP_TENS | NUM_AND_UNITS) && !p.tens.is_empty() && !p.digits.is_empty() {
            let mut ph_and = self.lk("_0and");
            if k.is_ordinal && self.has2(NUM2_ORDINAL_NO_AND) {
                ph_and.clear();
            }
            let (first, second) = if self.has(NUM_SWAP_TENS) {
                (&p.digits, &p.tens)
            } else {
                (&p.tens, &p.digits)
            };
            return (
                [first.as_slice(), &ph_and, second, &p.ordinal].concat(),
                true,
            );
        }
        if self.has(NUM_SINGLE_VOWEL) && !p.digits.is_empty() {
            let next = if is_stress_code(p.digits[0]) {
                p.digits.get(1)
            } else {
                p.digits.first()
            };
            let next_is_vowel = next.is_some_and(|&c| self.is_vowel(c));
            if next_is_vowel && p.tens.last().is_some_and(|&c| self.is_vowel(c)) {
                p.tens.pop();
            }
        }
        let mut out = [p.tens.as_slice(), &p.digits].concat();
        let drop_vowel = self.has2(NUM2_ORDINAL_DROP_VOWEL) && !p.ordinal.is_empty();
        if drop_vowel && out.last().is_some_and(|&c| self.is_vowel(c)) {
            out.pop();
        }
        out.extend_from_slice(&p.ordinal);
        (out, false)
    }

    /// A number below 1000 as the last word of an ordinal.  The result keeps
    /// C's word separators: hundreds and conjunction, then the tens and units.
    /// C `LookupNum3` with the ordinal bit set; `previous_thousands` says a
    /// higher group has already been spoken.
    pub(super) fn num3(
        &self,
        value: u32,
        previous_thousands: bool,
        suppress_null: bool,
    ) -> Vec<u8> {
        let control = 2 | u32::from(previous_thousands);
        let hundreds = value / 100;
        let tensunits = value % 100;
        let say_zero_hundred = self.has(NUM_ZERO_HUNDRED) && previous_thousands;
        let has_hundreds = hundreds > 0 || say_zero_hundred;
        let suppress_null = suppress_null || has_hundreds;
        let mut buf1 = if has_hundreds {
            self.hundreds_phonemes(hundreds, tensunits, previous_thousands, say_zero_hundred)
        } else {
            Vec::new()
        };
        let mut ph_hundred_and = self.hundred_and(value, hundreds, tensunits, previous_thousands);

        let buf2 = if tensunits != 0 || !suppress_null {
            let (ph, used_and) = self.num2(
                tensunits,
                0,
                self.tens_units_control(value, hundreds, previous_thousands) | (control & 0x100),
            );
            if used_and && self.has(NUM_SINGLE_AND) {
                ph_hundred_and.clear();
            }
            ph
        } else if !self.ph_ordinal2.is_empty() {
            if buf1.last() == Some(&PHON_PAUSE_SHORT) {
                buf1.pop();
            }
            self.ph_ordinal2.clone()
        } else {
            Vec::new()
        };

        [buf1.as_slice(), &ph_hundred_and, &[PHON_END_WORD], &buf2].concat()
    }

    fn hundreds_phonemes(
        &self,
        hundreds: u32,
        tensunits: u32,
        previous_thousands: bool,
        say_zero_hundred: bool,
    ) -> Vec<u8> {
        let mut ph_100 = self.hundred_word(tensunits);
        let ph_thousand_and = if self.has(NUM_AND_HUNDRED) && previous_thousands {
            self.lk("_0and")
        } else {
            Vec::new()
        };
        let mut ph_digits = Vec::new();
        let mut found = self.ordinal_hundreds_digits(hundreds, tensunits, &mut ph_digits);
        if hundreds == 0 && say_zero_hundred {
            ph_digits = self.lk("_0");
        } else {
            let only_after_thousands =
                hundreds == 1 && self.has2(NUM2_OMIT_1_HUNDRED_ONLY) && !previous_thousands;
            if !only_after_thousands {
                found = self.cardinal_hundreds_digits(hundreds, tensunits, found, &mut ph_digits);
            }
            if found {
                ph_100.clear();
            } else if !(hundreds == 1 && self.has(NUM_OMIT_1_HUNDRED)) {
                ph_digits = self.num2(hundreds, 0, 0).0;
            }
        }
        [ph_thousand_and.as_slice(), &ph_digits, &ph_100].concat()
    }

    fn hundred_word(&self, tensunits: u32) -> Vec<u8> {
        let mut ph_100 = Vec::new();
        if self.ordinal && tensunits == 0 && self.lk_into("_0Co", &mut ph_100) {
            return ph_100;
        }
        if tensunits == 0 && self.lk_into("_0C0", &mut ph_100) {
            return ph_100;
        }
        self.lk("_0C")
    }

    fn ordinal_hundreds_digits(&self, hundreds: u32, tensunits: u32, digits: &mut Vec<u8>) -> bool {
        if !(self.ordinal && (tensunits == 0 || self.has2(NUM2_MULTIPLE_ORDINAL))) {
            return false;
        }
        let found = self.lk_into(&format!("_{hundreds}Co"), digits);
        if self.has2(NUM2_MULTIPLE_ORDINAL) && tensunits > 0 {
            digits.extend_from_slice(&self.ph_ordinal2);
        }
        found
    }

    fn cardinal_hundreds_digits(
        &self,
        hundreds: u32,
        tensunits: u32,
        mut found: bool,
        digits: &mut Vec<u8>,
    ) -> bool {
        if !found && tensunits == 0 {
            found = self.lk_into(&format!("_{hundreds}C0"), digits);
        }
        if !found {
            found = self.lk_into(&format!("_{hundreds}C"), digits);
        }
        found
    }

    fn hundred_and(
        &self,
        value: u32,
        hundreds: u32,
        tensunits: u32,
        previous_thousands: bool,
    ) -> Vec<u8> {
        let mut ph_hundred_and = Vec::new();
        if tensunits > 0 && !(self.ordinal && self.has2(NUM2_MULTIPLE_ORDINAL)) {
            let wants_and =
                self.has(NUM_HUNDRED_AND) || (self.has(NUM_HUNDRED_AND_DIGIT) && tensunits < 10);
            if (value > 100 || previous_thousands) && wants_and {
                ph_hundred_and = self.lk("_0and");
            }
            if self.has(NUM_THOUSAND_AND) && hundreds == 0 && previous_thousands {
                ph_hundred_and = self.lk("_0and");
            }
        }
        ph_hundred_and
    }

    fn tens_units_control(&self, value: u32, hundreds: u32, previous_thousands: bool) -> u32 {
        let mut x = if self.ordinal { 3 } else { 2 };
        if value < 100 && !previous_thousands {
            x |= 4;
        }
        if self.has2(NUM2_ZERO_TENS) && (previous_thousands || hundreds > 0) {
            x |= 0x10;
        }
        x
    }
}
