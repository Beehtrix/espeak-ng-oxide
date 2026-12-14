//! `CalcLengths` from `setlengths.c`.
use super::phlist::{Ph, PHLIST_END_OF_CLAUSE, SFLAG_LENGTHEN, SFLAG_SEQCONTINUE, SFLAG_SYLLABLE};
use super::speed::Speed;
use super::voice::LangSynth;
use crate::phoneme::{
    PHON_PAUSE_CLAUSE, PHON_PAUSE_VSHORT, PH_BRKAFTER, PH_FRICATIVE, PH_LENGTHENSTOP, PH_LIQUID,
    PH_NASAL, PH_NONSYLLABIC, PH_NOPAUSE, PH_PAUSE, PH_SIBILANT, PH_STOP, PH_VFRICATIVE,
    PH_VOICELESS, PH_VOWEL, PH_VSTOP,
};
use crate::synthesize::envelopes::ENVELOPE_DATA;

const PITCH_FALL: usize = 0;
const PITCH_RISE: usize = 2;
const S_EO_CLAUSE1: u32 = 0x40000;
const S_NO_EOC_LENGTHEN: u32 = 0x200000;

struct State {
    more_syllables: i32,
    pre_sonorant: bool,
    pre_voiced: bool,
    last_pitch: i32,
}

fn at(list: &[Ph], i: usize) -> Option<&Ph> {
    list.get(i).or_else(|| list.last())
}

fn window(list: &mut [Ph], ix: usize) -> Option<(&Ph, &mut Ph, &[Ph])> {
    let (before, rest) = list.split_at_mut_checked(ix)?;
    let (p, after) = rest.split_first_mut()?;
    Some((before.last()?, p, after))
}

fn next_of(p: &Ph, after: &[Ph]) -> Ph {
    after.first().unwrap_or(p).clone()
}

fn entry(table: &[i32], i: usize) -> i32 {
    table.get(i).copied().unwrap_or(0)
}

fn length_mod_entry(table: &[u8; 100], i: usize) -> i32 {
    table.get(i.min(99)).map_or(0, |&v| i32::from(v))
}

fn envelope_at(env: usize, i: usize) -> i32 {
    ENVELOPE_DATA
        .get(env.min(19))
        .and_then(|e| e.get(i))
        .map_or(0, |&v| i32::from(v))
}

/// Set `length`, `prepause`, `amp` and the consonants' pitch for a clause.
/// `speed_at` gives the speed in force at each phoneme (embedded `S`).
pub fn calc_lengths(list: &mut [Ph], tr: &LangSynth, speed_at: &dyn Fn(usize) -> Speed) {
    let mut st = State {
        more_syllables: 0,
        pre_sonorant: false,
        pre_voiced: false,
        last_pitch: 0,
    };
    for ix in 1..list.len() {
        let sp = speed_at(ix);
        let Some(p) = list.get(ix) else {
            break;
        };
        let typ = if p.synthflags & SFLAG_SYLLABLE != 0 {
            PH_VOWEL
        } else {
            p.typ
        };
        match typ {
            PH_PAUSE => st.last_pitch = 0,
            PH_STOP => stop(list, ix, tr, &mut st),
            PH_VFRICATIVE | PH_FRICATIVE => fricative(list, ix, tr, typ, &mut st),
            PH_VSTOP => vstop(list, ix, tr, &mut st),
            PH_LIQUID | PH_NASAL => sonorant(list, ix, tr, &sp, &mut st),
            PH_VOWEL => vowel(list, ix, tr, &sp, &mut st),
            _ => {}
        }
    }
}

fn stop(list: &mut [Ph], ix: usize, tr: &LangSynth, st: &mut State) {
    st.last_pitch = 0;
    let Some((prev, p, _)) = window(list, ix) else {
        return;
    };
    let stress = i32::from(p.stresslevel & 7);
    let prev_type = prev.typ;
    p.prepause = if prev_type == PH_FRICATIVE {
        25
    } else if st.more_syllables > 0 || stress < 4 {
        48
    } else {
        60
    };
    if prev_type == PH_STOP {
        p.prepause = 60;
    }
    if tr.word_gap & 0x10 != 0 && p.newword != 0 {
        p.prepause = 60;
    }
    if p.ph.phflags & PH_LENGTHENSTOP != 0 {
        p.prepause += 30;
    }
    if p.synthflags & SFLAG_LENGTHEN != 0 {
        p.prepause += tr.long_stop;
    }
}

fn fricative(list: &mut [Ph], ix: usize, tr: &LangSynth, typ: u8, st: &mut State) {
    let Some((prev, p, after)) = window(list, ix) else {
        return;
    };
    let next = next_of(p, after);
    if p.newword != 0 && !(prev.typ == PH_VOWEL && p.ph.phflags & PH_NOPAUSE != 0) {
        p.prepause = 15;
    }
    if next.typ == PH_PAUSE && prev.typ == PH_NASAL && p.ph.phflags & PH_VOICELESS == 0 {
        p.prepause = 25;
    }
    if prev.ph.phflags & PH_BRKAFTER != 0 {
        p.prepause = 30;
    }
    if tr.word_gap & 0x10 != 0 && p.newword != 0 {
        p.prepause = 30;
    }
    p.length = if p.ph.phflags & PH_SIBILANT != 0 && next.typ == PH_STOP && next.newword == 0 {
        if prev.typ == PH_VOWEL {
            200
        } else {
            150
        }
    } else {
        256
    };
    if typ == PH_VFRICATIVE {
        if next.typ == PH_VOWEL {
            st.pre_voiced = true;
        }
        if prev.typ == PH_VOWEL || prev.typ == PH_LIQUID {
            p.length = (255 + prev.length) / 2;
        }
    }
}

fn vstop(list: &mut [Ph], ix: usize, tr: &LangSynth, st: &mut State) {
    let Some((prev, p, after)) = window(list, ix) else {
        return;
    };
    let next = next_of(p, after);
    if prev.typ == PH_VFRICATIVE
        || prev.typ == PH_FRICATIVE
        || prev.ph.phflags & PH_SIBILANT != 0
        || prev.typ == PH_LIQUID
    {
        p.prepause = 30;
    }
    if next.typ == PH_VOWEL || next.typ == PH_LIQUID {
        if next.typ == PH_VOWEL || next.newword == 0 {
            st.pre_voiced = true;
        }
        p.prepause = 40;
        if prev.typ == PH_VOWEL {
            p.prepause = 0;
        } else if prev.typ == PH_PAUSE {
            p.prepause = if prev.length < p.prepause {
                p.prepause - prev.length
            } else {
                0
            };
        } else if p.newword == 0 {
            if prev.typ == PH_LIQUID {
                p.prepause = 20;
            }
            if prev.typ == PH_NASAL {
                p.prepause = 12;
            }
            if prev.typ == PH_STOP && prev.ph.phflags & PH_VOICELESS == 0 {
                p.prepause = 0;
            }
        }
    }
    if tr.word_gap & 0x10 != 0 && p.newword != 0 && p.prepause < 20 {
        p.prepause = 20;
    }
}

fn sonorant(list: &mut [Ph], ix: usize, tr: &LangSynth, sp: &Speed, st: &mut State) {
    let Some((prev, p, after)) = window(list, ix) else {
        return;
    };
    let next = next_of(p, after);
    let later_pitch2 = std::iter::once(&*p)
        .chain(after)
        .find(|q| q.typ == PH_VOWEL)
        .map(|q| q.pitch2);
    p.amp = entry(&tr.stress_amps, 0);
    p.length = 256;
    if p.newword != 0 {
        if prev.typ == PH_LIQUID {
            p.prepause = 25;
        }
        if prev.typ == PH_VOWEL && p.ph.phflags & PH_NOPAUSE == 0 {
            p.prepause = 12;
        }
    }
    if next.typ == PH_VOWEL {
        st.pre_sonorant = true;
        return;
    }
    p.pitch2 = st.last_pitch;
    if prev.typ == PH_VOWEL || prev.typ == PH_LIQUID {
        p.length = prev.length;
        if p.typ == PH_LIQUID {
            p.length = entry(&sp.len_speeds, 0);
        }
        if next.typ == PH_VSTOP {
            p.length = p.length * 160 / 100;
        }
        if next.typ == PH_VFRICATIVE {
            p.length = p.length * 120 / 100;
        }
    } else if let Some(p2) = later_pitch2 {
        p.pitch2 = p2;
    }
    p.pitch1 = if p.pitch2 < 16 { 0 } else { p.pitch2 - 16 };
    p.env = PITCH_FALL;
    st.pre_voiced = false;
}

fn word_end_info(list: &[Ph], ix: usize) -> (i32, bool) {
    let mut more = 0;
    let mut eoc = false;
    let mut j = ix + 1;
    for q in list.iter().skip(j).take_while(|q| q.newword == 0) {
        if q.typ == PH_VOWEL && q.ph.phflags & PH_NONSYLLABIC == 0 {
            more += 1;
        }
        if q.code() == PHON_PAUSE_CLAUSE {
            eoc = true;
        }
        j += 1;
    }
    if at(list, j).is_some_and(|p2| {
        p2.code() == PHON_PAUSE_CLAUSE || (p2.newword & PHLIST_END_OF_CLAUSE != 0 && more == 0)
    }) {
        eoc = true;
    }
    (more, eoc)
}

fn vowel_length_mod(list: &[Ph], ix: usize, tr: &LangSynth, sp: &Speed, more: i32) -> i32 {
    let (mut n1, mut n2, mut n3) = (ix + 1, ix + 2, ix + 3);
    if at(list, n1).is_some_and(|p| p.code() == PHON_PAUSE_VSHORT)
        && at(list, n2).is_some_and(|p| p.typ == PH_PAUSE)
    {
        (n1, n2, n3) = (n2, n3, ix + 4);
    }
    let (Some(next), Some(next2), Some(next3)) = (at(list, n1), at(list, n2), at(list, n3)) else {
        return 8;
    };
    let mut next2type = next2.ph.length_mod as usize;
    let next_lm = next.ph.length_mod as usize;
    let mut length_mod;
    if more == 0 {
        if (next.newword != 0 || next2.newword != 0) && next2type != 1 {
            next2type = 0;
        }
        let len = length_mod_entry(tr.length_mods0, next2type * 10 + next_lm);
        length_mod = if next.newword != 0 && tr.word_gap & 0x20 != 0 {
            (len + length_mod_entry(tr.length_mods0, next_lm * 10 + 1)) / 2
        } else {
            len
        };
    } else {
        length_mod = length_mod_entry(tr.length_mods, next2type * 10 + next_lm);
        if next.typ == PH_NASAL
            && (next2.typ == PH_STOP || next2.typ == PH_VSTOP)
            && next3.ph.phflags & PH_VOICELESS != 0
        {
            length_mod -= 15;
        }
    }
    let [k0, k1, k2] = sp.len_speeds;
    let k = match more {
        0 => k0,
        1 => k1,
        _ => k2,
    };
    (length_mod * k / 128).max(8)
}

fn vowel(list: &mut [Ph], ix: usize, tr: &LangSynth, sp: &Speed, st: &mut State) {
    let near_end = ix + 3 >= list.len();
    let Some(p) = list.get_mut(ix) else {
        return;
    };
    let mut stress = usize::from(p.stresslevel & 7);
    let emphasized = p.stresslevel & 8 != 0;
    if stress <= 1 {
        stress ^= 1;
    }
    let mut amp = if st.pre_sonorant {
        entry(&tr.stress_amps, stress) - 1
    } else {
        entry(&tr.stress_amps, stress)
    };
    if emphasized {
        amp = 25;
    }
    if near_end && amp > tr.maxamp_eoc {
        amp = tr.maxamp_eoc;
    }
    p.amp = amp;
    let (more, eoc) = word_end_info(list, ix);
    st.more_syllables = more;
    let mut length_mod = vowel_length_mod(list, ix, tr, sp, more);
    if stress >= 7 {
        length_mod += tr.lengthen_tonic;
        if emphasized {
            length_mod += tr.lengthen_tonic / 2;
        }
    } else if emphasized {
        length_mod += tr.lengthen_tonic;
    }
    let len = match entry(&tr.stress_lengths, stress) {
        0 => entry(&tr.stress_lengths, 6),
        len => len,
    };
    length_mod *= len;
    let Some(p) = list.get_mut(ix) else {
        return;
    };
    if let Some(pct) = p
        .tone
        .as_ref()
        .map(|t| t.std_length as i32)
        .filter(|&v| v > 0)
    {
        length_mod = length_mod * pct / 100;
    }
    if eoc && tr.stress_flags & S_NO_EOC_LENGTHEN == 0 {
        let len = if tr.stress_flags & S_EO_CLAUSE1 != 0 {
            200
        } else {
            p.ph.std_length as i32 * 2
        };
        length_mod = length_mod * (256 + (280 - len) / 3) / 256;
    }
    length_mod = length_mod.min(tr.max_lengthmod * entry(&sp.len_speeds, 0)) / 128;
    let mut min_drop = 0;
    if p.typ != PH_VOWEL {
        length_mod = 256;
        min_drop = 16;
    }
    p.length = length_mod;
    pre_vocalic(list, ix, st, length_mod);
    post_vocalic(list, ix);
    let Some(p) = list.get_mut(ix) else {
        return;
    };
    if min_drop > 0 && (p.pitch2 - p.pitch1) < min_drop {
        p.pitch1 = (p.pitch2 - min_drop).max(0);
    }
    st.last_pitch = p.pitch1 + ((p.pitch2 - p.pitch1) * envelope_at(p.env, 127)) / 256;
    st.pre_sonorant = false;
    st.pre_voiced = false;
}

fn pre_vocalic(list: &mut [Ph], ix: usize, st: &mut State, length_mod: i32) {
    let Some([prev, p]) = ix
        .checked_sub(1)
        .and_then(|i| list.get_mut(i..=ix))
        .and_then(|pair| <&mut [Ph; 2]>::try_from(pair).ok())
    else {
        return;
    };
    let env2 = p.env + 1;
    let first = if p.tone.is_some() {
        p.tone_env.first
    } else {
        envelope_at(env2, 0)
    };
    let pitch_start = p.pitch1 + ((p.pitch2 - p.pitch1) * first) / 256;
    if !(st.pre_sonorant || st.pre_voiced) {
        return;
    }
    if pitch_start == 255 {
        st.last_pitch = pitch_start;
    }
    if pitch_start - st.last_pitch > 16 {
        st.last_pitch = pitch_start - 16;
    }
    let amp = p.amp;
    let rising = st.last_pitch < pitch_start;
    if rising {
        p.env = env2;
    }
    prev.pitch1 = st.last_pitch;
    prev.pitch2 = pitch_start;
    prev.env = if rising { PITCH_RISE } else { PITCH_FALL };
    prev.length = length_mod;
    prev.amp = amp;
    if prev.typ != PH_LIQUID && prev.amp > 18 {
        prev.amp = 18;
    }
}

fn post_vocalic(list: &mut [Ph], ix: usize) {
    let Some(next2_type) = at(list, ix + 2).map(|p| p.typ) else {
        return;
    };
    let Some(next) = list.get_mut(ix + 1) else {
        return;
    };
    next.synthflags &= !SFLAG_SEQCONTINUE;
    if next.typ == PH_NASAL && next2_type != PH_VOWEL {
        next.synthflags |= SFLAG_SEQCONTINUE;
    }
    if next.typ == PH_LIQUID {
        next.synthflags |= SFLAG_SEQCONTINUE;
        if next2_type == PH_VOWEL {
            next.synthflags &= !SFLAG_SEQCONTINUE;
        }
        if next2_type != PH_VOWEL && next.ph.mnemonic == (b'/' as u32) * 256 + b'r' as u32 {
            next.synthflags &= !SFLAG_SEQCONTINUE;
        }
    }
}
