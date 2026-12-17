//! Hangul 2024's 한글로 바꾸기 (Alt+F9, 편집 > 글자 바꾸기): the Hanja of a body block become their
//! readings (표시 방식 한글) or get them in brackets after each Hanja word (漢字(한글)), and 구결
//! characters become Hangul. Measured on 12-14 through a private Hangul (`ConvertToHangul` with
//! `HConvertToHangul`'s `Hanja`, `HanjaHangul` and `Gu`):
//!
//! - Hangul has no word dictionary and no automatic 두음법칙 here: a Hanja with one reading
//!   becomes it, and for one with several (李 리/이, 樂 낙/락/료/악/요) it asks in 한글 선택하여
//!   바꾸기 with the readings in 가나다 order and the first chosen; 취소 leaves that Hanja.
//! - Over all 4,888 KS X 1001 Hanja its single readings matched Unihan's `kHangul` (Jueony's
//!   table) wherever Unihan has one; for the 52 in `SINGLE` Unihan lists more and Hangul uses one.
//!   KS X 1001's compatibility ideographs (U+F900..U+FA0B) are asked as the ideograph they stand
//!   for. Extension A and later, and other compatibility ideographs, stay as they are.
//! - 漢字(한글) adds one bracket after each run of convertible Hanja inside the block; a control
//!   (각주 and the like) or any other character ends a run, and a cancelled Hanja adds nothing.
//! - 구결 (Hangul's private characters U+F67E..U+F77C) become Hangul only with 표시 방식 한글.
//!
//! Measured again on 12-18: a 누름틀's end cuts a run as its start does (大韓[民國]人 →
//! 大韓(대한)[民國(민국)]人(인); the wrapper lists field ends among the breaks), and a lone cancelled
//! Hanja gets no bracket. Hangul's lists hold readings from Hancom's own dictionary for 56 KS X
//! 1001 Hanja (理 뢰, 年 녕, 率 렬·수·술); no 두음 rule or open data in the repository yields them
//! (they come without their 두음 forms, and libhangul's meanings would add 168 wrong readings for 4
//! right ones), so the lists stay Unihan's. Outside KS X 1001 Hangul picks one reading without
//! asking, by no rule found (of 63 Hanja with several Unihan readings, 24 took the KS X 1002 one,
//! 14 another, 19 the first or second of two, 6 stayed), so Jueony still asks for those. In
//! 표시 방식 한글 Hangul breaks an Extension B character's surrogate pair (U+20000 became U+A000)
//! and reads U+2F800 as 호; Jueony leaves both.

use std::ops::Range;

/// The 한글로 바꾸기 dialog's choices: 한자를 한글로, 표시 방식 漢字(한글) and 구결을 한글로.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Options {
    pub(crate) hanja: bool,
    pub(crate) bracket: bool,
    pub(crate) gugyeol: bool,
}

impl Options {
    /// Hangul's defaults: both boxes ticked, 표시 방식 한글.
    pub(crate) const DEFAULT: Self = Self { hanja: true, bracket: false, gugyeol: true };
}

/// The ideographs U+F900..U+FA0B stand for (their canonical decompositions).
const COMPATIBILITY: &str = "豈更車賈滑串句龜龜契金喇奈懶癩羅蘿螺裸邏樂洛烙珞落酪駱亂卵欄爛蘭鸞嵐濫藍襤拉臘蠟廊朗浪狼郎來冷勞擄櫓爐盧老蘆虜路露魯鷺碌祿綠菉錄鹿論壟弄籠聾牢磊賂雷壘屢樓淚漏累縷陋勒肋凜凌稜綾菱陵讀拏樂諾丹寧怒率異北磻便復不泌數索參塞省葉說殺辰沈拾若掠略亮兩凉梁糧良諒量勵呂女廬旅濾礪閭驪麗黎力曆歷轢年憐戀撚漣煉璉秊練聯輦蓮連鍊列劣咽烈裂說廉念捻殮簾獵令囹寧嶺怜玲瑩羚聆鈴零靈領例禮醴隸惡了僚寮尿料樂燎療蓼遼龍暈阮劉杻柳流溜琉留硫紐類六戮陸倫崙淪輪律慄栗率隆利吏履易李梨泥理痢罹裏裡里離匿溺吝燐璘藺隣鱗麟林淋臨立笠粒狀炙識什茶刺切度拓糖宅洞暴輻行降見廓";

/// Hanja Hangul reads one way where Unihan lists more: each Hanja and the reading Hangul gives.
const SINGLE: &str = "亘긍兒아員원圻기均균塡전娃왜婉완宿숙實실屎시帥수彗혜愼신撓요昭소柰내梡완楫즙樣양沇연洗세洹원溥부炎염炤소烈렬烋휴焞돈煇휘獰영玧윤珀박畝무眠면約약純순脫탈艾애芋우芸운調조豫예貝패責책贇윤邯감鄲단釗쇠雋준需수鬧료";

/// What Hangul makes of U+F67E..U+F77C; a space where it leaves the character or turns it into
/// one of its own private old-Hangul characters, which Jueony leaves.
const GUGYEOL: &str = " 가가거 거거게겨고고곤과과과과과관곰곰   ㄱㄱ 나나나나난녀녀노노노론료누니니니    ㄴ아ㄴㄴ다다다다디대가가더가뎌뎌뎡뎌뎬 도도두두두디디디디딘    들     라라라라라러러려려로로로로록리리리리리리리린ㄹㄹㄹ마마마마 마만만 매며며며며며면면모믈미미마ㅁㅁ 블ㅂㅂㅂ사사 샤샤샤셔셔셔셔소소쇼시시시시시시신    ㅅㅅ   아아아아아애애야야어어어 언 언얼 여여여여여여예오오오오옥온온와우우 은 의의이이이이이 인인일   자잫 기져여져져져ㅅ지 타타토토하하호호호호홀히히히        ";

/// The readings 한글로 바꾸기 offers for `hanja`, in 가나다 order; empty when Hangul leaves it.
pub(crate) fn readings(hanja: char) -> Vec<char> {
    let code = hanja as u32;
    let base = match code {
        0x4E00..=0x9FFF => hanja,
        0xF900..=0xFA0B => match COMPATIBILITY.chars().nth((code - 0xF900) as usize) {
            Some(base) => base,
            None => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    let single: Vec<char> = SINGLE.chars().collect();
    if let Some(pair) = single.chunks(2).find(|pair| pair[0] == base) {
        return vec![pair[1]];
    }
    let mut list = crate::hanja::readings(base);
    list.sort_unstable();
    list.dedup();
    list
}

/// 구결을 한글로 for one character.
pub(crate) fn gugyeol(ch: char) -> Option<char> {
    let index = (ch as u32).checked_sub(0xF67E)?;
    GUGYEOL.chars().nth(index as usize).filter(|&hangul| hangul != ' ')
}

/// The replacements 한글로 바꾸기 makes in `text[bytes]`, one paragraph's part of the block.
/// `breaks` are the byte offsets with a control just before the character there. `choose` asks
/// for a Hanja with several readings, in text order; None leaves that Hanja.
pub(crate) fn plan(
    text: &str, bytes: Range<usize>, breaks: &[usize], options: Options, choose: &mut dyn FnMut(char, &[char]) -> Option<char>,
) -> Vec<(Range<usize>, String)> {
    let Some(block) = text.get(bytes.clone()) else { return Vec::new() };
    let bracket = options.hanja && options.bracket;
    let mut out = Vec::new();
    // The open run of Hanja for 漢字(한글): where it ends and the readings so far.
    let mut run: Option<(usize, String)> = None;
    for (offset, ch) in block.char_indices() {
        let at = bytes.start + offset;
        let list = if options.hanja { readings(ch) } else { Vec::new() };
        if bracket && (list.is_empty() || breaks.contains(&at)) {
            if let Some((end, read)) = run.take() {
                if !read.is_empty() {
                    out.push((end..end, format!("({read})")));
                }
            }
        }
        if list.is_empty() {
            if let Some(hangul) = gugyeol(ch).filter(|_| options.gugyeol && !bracket) {
                out.push((at..at + ch.len_utf8(), hangul.to_string()));
            }
            continue;
        }
        let reading = match list.as_slice() {
            [only] => Some(*only),
            _ => choose(ch, &list),
        };
        if bracket {
            let (end, read) = run.get_or_insert_with(|| (at, String::new()));
            *end = at + ch.len_utf8();
            read.extend(reading);
        } else if let Some(reading) = reading {
            out.push((at..at + ch.len_utf8(), reading.to_string()));
        }
    }
    if let Some((end, read)) = run.filter(|(_, read)| !read.is_empty()) {
        out.push((end..end, format!("({read})")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert(text: &str, options: Options, answers: &[Option<char>]) -> (String, Vec<char>) {
        let mut asked = Vec::new();
        let mut answers = answers.iter().copied();
        let mut choose = |hanja: char, _: &[char]| {
            asked.push(hanja);
            answers.next().flatten()
        };
        let changes = plan(text, 0..text.len(), &[], options, &mut choose);
        let mut result = text.to_owned();
        for (range, new) in changes.into_iter().rev() {
            result.replace_range(range, &new);
        }
        (result, asked)
    }

    #[test]
    fn readings_follow_hangul() {
        assert_eq!(readings('韓'), ['한']);
        // Several readings, 두음 forms included, in 가나다 order.
        assert_eq!(readings('李'), ['리', '이']);
        assert_eq!(readings('樂'), ['낙', '락', '악', '요']);
        assert_eq!(readings('金'), ['금', '김']);
        // Hangul reads these one way although Unihan lists two.
        assert_eq!(readings('員'), ['원']);
        assert_eq!(readings('宿'), ['숙']);
        // KS X 1001's duplicates are asked as the ideograph they stand for.
        assert_eq!(readings('\u{F914}'), readings('樂'));
        assert_eq!(readings('\u{F90A}'), readings('金'));
        // Hangul leaves other compatibility ideographs, Extension A and B, and non-Hanja.
        for ch in ['\u{FA0C}', '\u{3400}', '\u{20000}', 'a', '한', '\u{F67F}'] {
            assert!(readings(ch).is_empty(), "{ch}");
        }
        assert_eq!(gugyeol('\u{F67F}'), Some('가'));
        assert_eq!(gugyeol('\u{F67E}'), None, "Hangul leaves it");
        assert_eq!(gugyeol('\u{F693}'), None, "Hangul makes a private old-Hangul character of it");
        assert_eq!(gugyeol('\u{F695}'), Some('ㄱ'));
        assert_eq!(gugyeol('\u{F77C}'), None);
        assert_eq!(gugyeol('가'), None);
        assert_eq!(GUGYEOL.chars().count(), 0xF77C - 0xF67E + 1);
        assert_eq!(COMPATIBILITY.chars().count(), 0xFA0B - 0xF900 + 1);
    }

    /// The cases measured in Hangul 2024 on 12-14 (text, options, answers → result).
    #[test]
    fn plans_match_hangul() {
        let hangul = Options::DEFAULT;
        let bracket = Options { bracket: true, ..Options::DEFAULT };
        let (text, asked) = convert("漢字 金氏 韓國 金 漢", hangul, &[None, Some('금')]);
        assert_eq!((text.as_str(), asked.as_slice()), ("한자 金씨 한국 금 한", ['金', '金'].as_slice()));
        assert_eq!(convert("漢字 韓國 a漢b 韓 國家 金氏", bracket, &[Some('금')]).0, "漢字(한자) 韓國(한국) a漢(한)b 韓(한) 國家(국가) 金氏(금씨)");
        assert_eq!(convert("金氏 李氏 金", bracket, &[Some('금'), None, Some('금')]).0, "金氏(금씨) 李氏(씨) 金(금)");
        assert_eq!(convert("金氏 李氏 金", hangul, &[Some('금'), None, Some('금')]).0, "금씨 李씨 금");
        // Other Hanja end a run and stay; 구결 stays with 漢字(한글).
        assert_eq!(convert("漢\u{FA0C}字 漢\u{3400}字", bracket, &[]).0, "漢(한)\u{FA0C}字(자) 漢(한)\u{3400}字(자)");
        assert_eq!(convert("漢\u{F67E}字 \u{F680}韓國", bracket, &[]).0, "漢(한)\u{F67E}字(자) \u{F680}韓國(한국)");
        assert_eq!(convert("\u{F67F}\u{F680}\u{F681}\u{F682} 漢", hangul, &[]).0, "가가거\u{F682} 한");
        assert_eq!(convert("\u{F67F} 漢", Options { hanja: false, ..Options::DEFAULT }, &[]).0, "가 漢");
        assert_eq!(convert("\u{F67F} 漢", Options { gugyeol: false, ..Options::DEFAULT }, &[]).0, "\u{F67F} 한");
        // Only the block: the bracket closes at its end.
        let text = "韓國漢字大韓 끝";
        let changes = plan(text, 0..9, &[], bracket, &mut |_, _| None);
        assert_eq!(changes, [(9..9, "(한국한)".to_owned())]);
        // A control inside a word starts a new run (大韓[각주]民國 → 大韓(대한)[각주]民國(민국)).
        let text = "大韓民國";
        assert_eq!(plan(text, 0..text.len(), &[6], bracket, &mut |_, _| None), [(6..6, "(대한)".to_owned()), (12..12, "(민국)".to_owned())]);
    }
}
