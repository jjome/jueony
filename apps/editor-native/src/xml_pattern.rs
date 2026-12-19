//! XML Schema 정규식(`xs:pattern`)으로 값 전체를 맞춰 본다. 값의 길이와 상태 수에 비례해 끝나므로
//! 파일에 든 어떤 정규식도 검사를 멈추게 하지 못한다.

/// 펼친 명령의 상한. 넘는 정규식은 읽지 않는다.
const LIMIT: usize = 20_000;

#[derive(Clone, Debug)]
enum Item {
    Range(char, char),
    Digit,
    Space,
    Word,
    NameStart,
    Name,
    Letter,
    Upper,
    Lower,
    Punctuation,
    Not(Box<Item>),
}

#[derive(Clone, Debug, Default)]
struct Class {
    negated: bool,
    items: Vec<Item>,
    /// `[a-z-[aeiou]]`의 뺄 부분.
    minus: Option<Box<Class>>,
}

impl Item {
    fn has(&self, letter: char) -> bool {
        match self {
            Self::Range(first, last) => (*first..=*last).contains(&letter),
            Self::Digit => letter.is_numeric() && letter.to_digit(10).is_some(),
            Self::Space => matches!(letter, ' ' | '\t' | '\n' | '\r'),
            Self::Word => letter.is_alphanumeric(),
            Self::NameStart => letter.is_alphabetic() || matches!(letter, '_' | ':'),
            Self::Name => letter.is_alphanumeric() || matches!(letter, '_' | ':' | '-' | '.' | '\u{B7}'),
            Self::Letter => letter.is_alphabetic(),
            Self::Upper => letter.is_uppercase(),
            Self::Lower => letter.is_lowercase(),
            Self::Punctuation => letter.is_ascii_punctuation() || ('\u{2010}'..='\u{2027}').contains(&letter) || ('\u{3001}'..='\u{3011}').contains(&letter),
            Self::Not(item) => !item.has(letter),
        }
    }
}

impl Class {
    fn has(&self, letter: char) -> bool {
        self.items.iter().any(|item| item.has(letter)) != self.negated && !self.minus.as_ref().is_some_and(|minus| minus.has(letter))
    }
}

#[derive(Clone, Debug)]
enum Part {
    One(Class),
    All(Vec<Part>),
    Any(Vec<Part>),
    Repeat(Box<Part>, usize, Option<usize>),
}

#[derive(Debug)]
enum Step {
    Take(Class),
    /// 두 갈래로 나뉜다.
    Fork(usize, usize),
    Done,
}

struct Reader<'a> {
    text: std::iter::Peekable<std::str::Chars<'a>>,
    depth: usize,
}

impl Reader<'_> {
    fn branches(&mut self) -> Option<Part> {
        self.depth += 1;
        if self.depth > 64 {
            return None;
        }
        let mut found = vec![self.branch()?];
        while self.text.next_if_eq(&'|').is_some() {
            found.push(self.branch()?);
        }
        self.depth -= 1;
        Some(if found.len() == 1 { found.remove(0) } else { Part::Any(found) })
    }

    fn branch(&mut self) -> Option<Part> {
        let mut parts = Vec::new();
        while let Some(&next) = self.text.peek() {
            if matches!(next, '|' | ')') {
                break;
            }
            let part = self.atom()?;
            parts.push(self.repeated(part)?);
        }
        Some(Part::All(parts))
    }

    fn repeated(&mut self, part: Part) -> Option<Part> {
        let (least, most) = match self.text.peek() {
            Some('?') => (0, Some(1)),
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('{') => {
                self.text.next();
                let least = self.count()?;
                let most = if self.text.next_if_eq(&',').is_some() {
                    if self.text.peek() == Some(&'}') { None } else { Some(self.count()?) }
                } else {
                    Some(least)
                };
                if self.text.peek() != Some(&'}') || most.is_some_and(|most| most < least) {
                    return None;
                }
                (least, most)
            }
            _ => return Some(part),
        };
        self.text.next();
        Some(Part::Repeat(Box::new(part), least, most))
    }

    fn count(&mut self) -> Option<usize> {
        let mut digits = String::new();
        while let Some(digit) = self.text.next_if(char::is_ascii_digit) {
            digits.push(digit);
        }
        digits.parse().ok().filter(|count| *count <= LIMIT)
    }

    fn atom(&mut self) -> Option<Part> {
        Some(match self.text.next()? {
            '(' => {
                let inside = self.branches()?;
                self.text.next_if_eq(&')')?;
                inside
            }
            '[' => Part::One(self.class()?),
            '.' => Part::One(Class { negated: true, items: vec![Item::Range('\n', '\n'), Item::Range('\r', '\r')], minus: None }),
            '\\' => Part::One(Class { items: vec![self.escaped()?], ..Default::default() }),
            '?' | '*' | '+' | '{' | '}' | ']' | ')' => return None,
            letter => Part::One(Class { items: vec![Item::Range(letter, letter)], ..Default::default() }),
        })
    }

    fn escaped(&mut self) -> Option<Item> {
        let not = |item| Item::Not(Box::new(item));
        Some(match self.text.next()? {
            'n' => Item::Range('\n', '\n'),
            'r' => Item::Range('\r', '\r'),
            't' => Item::Range('\t', '\t'),
            'd' => Item::Digit,
            'D' => not(Item::Digit),
            's' => Item::Space,
            'S' => not(Item::Space),
            'w' => Item::Word,
            'W' => not(Item::Word),
            'i' => Item::NameStart,
            'I' => not(Item::NameStart),
            'c' => Item::Name,
            'C' => not(Item::Name),
            letter @ ('p' | 'P') => {
                self.text.next_if_eq(&'{')?;
                let mut name = String::new();
                while let Some(next) = self.text.next_if(|next| *next != '}') {
                    name.push(next);
                }
                self.text.next()?;
                let item = match name.as_str() {
                    "Lu" => Item::Upper,
                    "Ll" => Item::Lower,
                    "IsBasicLatin" => Item::Range('\0', '\u{7F}'),
                    "IsHangulSyllables" => Item::Range('가', '힣'),
                    "IsHangulJamo" => Item::Range('\u{1100}', '\u{11FF}'),
                    "IsHangulCompatibilityJamo" => Item::Range('\u{3130}', '\u{318F}'),
                    "IsCJKUnifiedIdeographs" => Item::Range('\u{4E00}', '\u{9FFF}'),
                    "N" | "Nd" | "Nl" | "No" => Item::Digit,
                    "Z" | "Zs" => Item::Space,
                    _ if name.starts_with('L') => Item::Letter,
                    _ if name.starts_with('P') => Item::Punctuation,
                    _ => return None,
                };
                if letter == 'p' { item } else { not(item) }
            }
            letter @ ('\\' | '|' | '.' | '-' | '^' | '?' | '*' | '+' | '{' | '}' | '(' | ')' | '[' | ']' | '$') => Item::Range(letter, letter),
            _ => return None,
        })
    }

    /// `[`를 읽은 뒤의 글자 묶음.
    fn class(&mut self) -> Option<Class> {
        self.depth += 1;
        if self.depth > 64 {
            return None;
        }
        let mut class = Class { negated: self.text.next_if_eq(&'^').is_some(), ..Default::default() };
        loop {
            let item = match self.text.next()? {
                ']' if !class.items.is_empty() => break,
                '-' if self.text.peek() == Some(&'[') => {
                    self.text.next();
                    class.minus = Some(Box::new(self.class()?));
                    self.text.next_if_eq(&']')?;
                    break;
                }
                '\\' => self.escaped()?,
                letter => Item::Range(letter, letter),
            };
            // `a-z`: 뒤의 `-`가 범위인지 본다. `-]`와 `-[`는 범위가 아니다.
            if let Item::Range(first, _) = item {
                let mut ahead = self.text.clone();
                if ahead.next() == Some('-') && ahead.peek().is_some_and(|next| !matches!(next, ']' | '[')) {
                    self.text.next();
                    let last = match self.text.next()? {
                        '\\' => match self.escaped()? {
                            Item::Range(last, _) => last,
                            _ => return None,
                        },
                        letter => letter,
                    };
                    if last < first {
                        return None;
                    }
                    class.items.push(Item::Range(first, last));
                    continue;
                }
            }
            class.items.push(item);
        }
        self.depth -= 1;
        Some(class)
    }
}

/// `part` 뒤에 `next`가 오게 명령을 뒤에서부터 놓고, 시작 자리를 돌려준다.
fn lay(part: &Part, next: usize, steps: &mut Vec<Step>, jumps: &mut Vec<usize>) -> Option<usize> {
    let put = |step: Step, after: usize, steps: &mut Vec<Step>, jumps: &mut Vec<usize>| -> Option<usize> {
        if steps.len() >= LIMIT {
            return None;
        }
        steps.push(step);
        jumps.push(after);
        Some(steps.len() - 1)
    };
    match part {
        Part::One(class) => put(Step::Take(class.clone()), next, steps, jumps),
        Part::All(parts) => parts.iter().rev().try_fold(next, |next, part| lay(part, next, steps, jumps)),
        Part::Any(parts) => {
            let mut start = None;
            for part in parts.iter().rev() {
                let branch = lay(part, next, steps, jumps)?;
                start = Some(match start {
                    Some(other) => put(Step::Fork(branch, other), 0, steps, jumps)?,
                    None => branch,
                });
            }
            start
        }
        Part::Repeat(part, least, most) => {
            let mut at = next;
            match most {
                None => {
                    let fork = put(Step::Fork(next, next), 0, steps, jumps)?;
                    let body = lay(part, fork, steps, jumps)?;
                    steps[fork] = Step::Fork(body, next);
                    at = fork;
                }
                Some(most) => {
                    for _ in *least..*most {
                        let body = lay(part, at, steps, jumps)?;
                        at = put(Step::Fork(body, next), 0, steps, jumps)?;
                    }
                }
            }
            for _ in 0..*least {
                let start = lay(part, at, steps, jumps)?;
                // 빈 부분은 몇 번을 되풀이해도 같다.
                if std::mem::replace(&mut at, start) == start {
                    break;
                }
            }
            Some(at)
        }
    }
}

/// `value` 전체가 `pattern`에 맞는지. 읽을 수 없는 정규식이면 `None`.
pub(crate) fn matches(pattern: &str, value: &str) -> Option<bool> {
    let mut reader = Reader { text: pattern.chars().peekable(), depth: 0 };
    let part = reader.branches()?;
    if reader.text.next().is_some() {
        return None;
    }
    let (mut steps, mut jumps) = (vec![Step::Done], vec![0]);
    let start = lay(&part, 0, &mut steps, &mut jumps)?;
    let reach = |from: Vec<usize>| {
        let mut seen = vec![false; steps.len()];
        let mut waiting = from;
        let mut found = Vec::new();
        while let Some(at) = waiting.pop() {
            if std::mem::replace(&mut seen[at], true) {
                continue;
            }
            match steps[at] {
                Step::Fork(first, second) => waiting.extend([first, second]),
                _ => found.push(at),
            }
        }
        found
    };
    let mut states = reach(vec![start]);
    for letter in value.chars() {
        let next = states.iter().filter(|at| matches!(&steps[**at], Step::Take(class) if class.has(letter))).map(|at| jumps[*at]).collect();
        states = reach(next);
        if states.is_empty() {
            return Some(false);
        }
    }
    Some(states.iter().any(|at| matches!(steps[*at], Step::Done)))
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn patterns_match_whole_values() {
        for (pattern, value, expected) in [
            (r"\d{3}-\d{4}", "123-4567", true),
            (r"\d{3}-\d{4}", "123-45678", false),
            ("[가-힣]+( [가-힣]+)?", "홍 길동", true),
            ("[a-z-[aeiou]]*", "bcd", true),
            ("[a-z-[aeiou]]*", "bad", false),
            ("(ab|c){2,}", "abcab", true),
        ] {
            assert_eq!(matches(pattern, value), Some(expected), "{pattern} {value}");
        }
        assert_eq!(matches("(", ""), None);
    }
}
