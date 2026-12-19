//! 글자판 자동 변경 (도구 > 글자판): a word typed with 한/영 the wrong way round — "dkssud" for 안녕, "ㅗ디ㅣㅐ"
//! for hello — is put right when a space or a mark ends it.

const KEY: &str = "auto-keyboard";

pub(crate) fn enabled() -> bool {
    crate::view_layout::flag(KEY, false)
}

/// Switches it and returns the new state.
pub(crate) fn toggle() -> bool {
    let on = !enabled();
    crate::view_layout::set_flag(KEY, on);
    on
}

/// Pairs of consonants English words have inside them, beyond a doubled letter.
const CONSONANT_PAIRS: &str = "bd bl br bs bt ch ck cl cr cs ct cy db dd dg dl dm dn dr ds dv dw fl fr fs ft gg gh gl gm gn gr gs gt gy hl hm hn hr hs ht \
ks kl kn kr kw ky ld lf lg lk ll lm ln lp ls lt lv lw ly lb lc lr mb mf ml mm mn mp ms mt my nb nc nd nf ng nh nj nk nl nm nn np nq nr ns nt nv nw nx ny nz \
pb pc pd pf ph pl pm pn pp pr ps pt pw py rb rc rd rf rg rh rj rk rl rm rn rp rq rr rs rt rv rw ry sb sc sd sf sg sh sk sl sm sn sp sq ss st sw sy \
tb tc tf th tl tm tn tp tr ts tt tw ty tz vy wb wd wh wk wl wm wn wp wr ws wt xc xp xt xh ys yl ym yn yp yr yt yb yc yd yg zz zl zy cc cq cd ff fy hy hd hw \
bb bj bm bn bv by dh df dt dj dy gd gb gw kb kd kf kh km kt kp mc md vr vs";

fn vowel(ch: char) -> bool {
    matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
}

/// Whether `word` (lower case) could be an English word by its letters.
pub(crate) fn reads_as_english(word: &str) -> bool {
    let letters: Vec<char> = word.chars().collect();
    if letters.len() < 2 || !letters.iter().any(|ch| vowel(*ch)) {
        return false;
    }
    // No run of four consonants (but for -ngths, -tchph- and the like, which few words have).
    if letters.windows(4).any(|run| run.iter().all(|ch| !vowel(*ch))) && !["ngth", "tchm", "ghts", "rths", "ntry", "phth"].iter().any(|run| word.contains(run)) {
        return false;
    }
    // A word starts with a vowel, one consonant, or a pair that can start one.
    const STARTS: &str = "bl br ch cl cr dr dw fl fr gh gl gn gr kn kr ph pl pr ps qu rh sc sh sk sl sm sn sp sq st sv sw th tr ts tw wh wr";
    if !vowel(letters[0]) && !vowel(letters[1]) && !STARTS.split(' ').any(|pair| word.starts_with(pair)) {
        return false;
    }
    letters.windows(2).all(|pair| {
        let both: String = pair.iter().collect();
        if pair[0] == 'q' {
            return pair[1] == 'u';
        }
        vowel(pair[0]) || vowel(pair[1]) || CONSONANT_PAIRS.split_ascii_whitespace().any(|known| known == both)
    }) && !["uu", "ii", "aa", "yy", "iu", "uo", "aeo", "oae"].iter().any(|odd| word.contains(odd))
}

/// Whether every syllable of `text` is whole and of a kind Korean writing uses often enough to be
/// meant: no lone jamo, and no endings only rare words have.
fn reads_as_korean(text: &str) -> bool {
    text.chars().count() >= 2 && text.chars().all(|ch| {
        if !('가'..='힣').contains(&ch) {
            return false;
        }
        let index = ch as u32 - 0xAC00;
        // ㄳ, ㄽ, ㄾ and ㄿ, and ㅒ, ㅞ, ㅙ with an ending, are nearly always chance.
        let (middle, last) = (index % 588 / 28, index % 28);
        !matches!(last, 3 | 12 | 13 | 14) && !(matches!(middle, 3 | 15) && last != 0)
    })
}

/// What `word` should have been, when it was plainly typed the wrong way round.
pub(crate) fn corrected(word: &str) -> Option<String> {
    if word.is_ascii() {
        // English letters that are no English word but whole Hangul syllables.
        if word.len() < 4 || !word.chars().all(|ch| ch.is_ascii_alphabetic()) || word.chars().all(|ch| ch.is_ascii_uppercase()) {
            return None;
        }
        // A capital is meant only where 두벌식 has a jamo on Shift.
        if word.chars().any(|ch| ch.is_ascii_uppercase() && !"QWERTOP".contains(ch)) || reads_as_english(&word.to_ascii_lowercase()) {
            return None;
        }
        return Some(crate::own_keyboard::two_set_text(word)).filter(|text| reads_as_korean(text));
    }
    // Hangul with lone jamo in it that reads as an English word.
    let lone = word.chars().filter(|ch| ('ㄱ'..='ㅣ').contains(ch)).count();
    if lone == 0 || word.chars().all(|ch| matches!(ch, 'ㅋ' | 'ㅎ' | 'ㅠ' | 'ㅜ' | 'ㅇ' | 'ㄱ' | 'ㄴ' | 'ㄷ' | 'ㅅ' | 'ㅡ' | 'ㅈ' | 'ㅊ' | 'ㅂ')) {
        return None;
    }
    let keys = crate::own_keyboard::two_set_keys(word)?;
    (keys.len() >= 3 && reads_as_english(&keys.to_ascii_lowercase())).then_some(keys)
}

#[cfg(test)]
mod tests {
    use super::corrected;

    #[test]
    fn words_typed_the_wrong_way_round_come_right_and_others_stay() {
        assert_eq!(corrected("dkssud").as_deref(), Some("안녕"));
        assert_eq!(corrected("ㅗ디ㅣㅐ").as_deref(), Some("hello"));
        for word in ["hello", "with", "document", "안녕", "ㅋㅋㅋ", "HWP"] {
            assert_eq!(corrected(word), None, "{word}");
        }
    }
}
