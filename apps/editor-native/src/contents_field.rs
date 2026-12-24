//! The command of Hangul's 차례 필드: what the list gathers and how it is set, as
//! `TableOfContents:set:140:ContentsMake:uint:17 ContentsStyles:wstring:0: ContentsLevel:int:5 …`.
//! The number after `set:` counts the characters after it, the way Hangul counts a 누름틀's.

/// 만들 차례 bits, as the 차례 만들기 action's Make takes them.
const TITLES: u32 = 0x01;
const TABLES: u32 = 0x02;
const PICTURES: u32 = 0x04;
const EQUATIONS: u32 = 0x08;
const OUTLINE: u32 = 0x10;
const STYLES: u32 = 0x20;
const CODES: u32 = 0x40;

/// What a 차례 gathers and how its lines are set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Contents {
    /// 개요 문단으로 모으기: how many levels.
    pub(crate) levels: Option<u8>,
    /// 스타일로 모으기: the styles' numbers.
    pub(crate) styles: Vec<u8>,
    /// Style names a command gives instead of numbers.
    pub(crate) style_names: Vec<String>,
    /// 차례 코드로 모으기.
    pub(crate) codes: bool,
    /// 표, 그림 and 수식 차례.
    pub(crate) objects: [bool; 3],
    /// 문단 오른쪽 끝 자동 탭 rather than 오른쪽 탭.
    pub(crate) auto_tab: bool,
    /// 채울 모양 before the page number: 0 없음, 1 실선, 2 파선, 3 점선.
    pub(crate) leader: u8,
    /// 하이퍼링크 만들기.
    pub(crate) link: bool,
}

impl Contents {
    /// Whether there is anything to gather.
    pub(crate) fn is_empty(&self) -> bool {
        self.levels.is_none() && self.styles.is_empty() && self.style_names.is_empty() && !self.codes && self.objects == [false; 3]
    }

    pub(crate) fn command(&self) -> String {
        let mut make = 0;
        for (on, bit) in [
            (self.levels.is_some() || !self.styles.is_empty() || self.codes, TITLES), (self.objects[0], TABLES), (self.objects[1], PICTURES),
            (self.objects[2], EQUATIONS), (self.levels.is_some(), OUTLINE), (!self.styles.is_empty(), STYLES), (self.codes, CODES),
        ] {
            if on {
                make |= bit;
            }
        }
        let styles = self.styles.iter().map(u8::to_string).collect::<Vec<_>>().join(" ");
        let body = format!(
            "ContentsMake:uint:{make} ContentsStyles:wstring:{}:{styles} ContentsLevel:int:{} ContentsAutoTabRight:int:{} ContentsLeader:int:{} ContentsHyperlink:bool:{} ",
            // Hangul 2024 writes the 개요 수준 counted from 0: its dialog's "3 수준" is stored as 2 (12-24).
            styles.encode_utf16().count(), self.levels.unwrap_or(3).saturating_sub(1), u8::from(self.auto_tab), self.leader, u8::from(self.link),
        );
        format!("TableOfContents:set:{}:{body} ", body.encode_utf16().count())
    }

    /// Reads a 차례 field's command; None for one that is not Hangul's form.
    pub(crate) fn parse(command: &str) -> Option<Self> {
        let body = command.trim_start().strip_prefix("TableOfContents:set:")?.split_once(':')?.1;
        let number = |name: &str| -> Option<u32> {
            let rest = body.split_once(&format!("{name}:"))?.1.split_once(':')?.1;
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        };
        let make = number("ContentsMake")?;
        let styles = body.split_once("ContentsStyles:wstring:").and_then(|(_, rest)| rest.split_once(':')).and_then(|(length, rest)| {
            let length: usize = length.trim().parse().ok()?;
            let units: Vec<u16> = rest.encode_utf16().take(length).collect();
            String::from_utf16(&units).ok()
        }).unwrap_or_default();
        let (mut ids, mut names) = (Vec::new(), Vec::new());
        if make & STYLES != 0 {
            // Numbers apart by blanks, or names apart by a separator.
            let parts: Vec<&str> = if styles.contains([';', ',', '|', '\t', '\n']) {
                styles.split([';', ',', '|', '\t', '\n']).collect()
            } else if styles.split_whitespace().all(|part| part.parse::<u8>().is_ok()) {
                styles.split_whitespace().collect()
            } else {
                vec![styles.as_str()]
            };
            for part in parts.into_iter().map(str::trim).filter(|part| !part.is_empty()) {
                match part.parse::<u8>() {
                    Ok(id) => ids.push(id),
                    Err(_) => names.push(part.to_owned()),
                }
            }
        }
        let level = number("ContentsLevel").map_or(3, |level| level.clamp(0, 9) as u8 + 1);
        Some(Self {
            levels: (make & OUTLINE != 0).then_some(level), styles: ids, style_names: names, codes: make & CODES != 0,
            objects: [make & TABLES != 0, make & PICTURES != 0, make & EQUATIONS != 0],
            auto_tab: number("ContentsAutoTabRight") == Some(1), leader: number("ContentsLeader").map_or(3, |leader| leader.min(3) as u8),
            link: number("ContentsHyperlink") == Some(1) || body.contains("ContentsHyperlink:bool:true"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Contents;

    #[test]
    fn a_command_counts_its_characters_and_reads_back() {
        let made = Contents { levels: Some(5), leader: 3, link: true, ..Default::default() };
        assert_eq!(made.command(), "TableOfContents:set:140:ContentsMake:uint:17 ContentsStyles:wstring:0: ContentsLevel:int:4 ContentsAutoTabRight:int:0 ContentsLeader:int:3 ContentsHyperlink:bool:1  ");
        assert_eq!(Contents::parse(&made.command()), Some(made));
        let styled = Contents { styles: vec![2, 14], codes: true, objects: [true, false, true], auto_tab: true, ..Default::default() };
        assert_eq!(Contents::parse(&styled.command()), Some(styled));
        assert_eq!(Contents::parse("$title"), None);
    }
}
