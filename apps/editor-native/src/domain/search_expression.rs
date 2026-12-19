//! 찾기's 조건식 사용: 찾을 내용 as an expression. One character: a letter, `.`, `[가-힣]`, `[^0-9]`,
//! `\d` `\w` `\s` (and `\D` `\W` `\S`), `\t`, or `\` before a sign that stands for itself. Around them:
//! `*` `+` `?` `{2}` `{2,}` `{2,5}` (with `?` after for the shortest), `( )`, `|`, and `^` and `$` for a
//! paragraph's start and end.

use std::cell::Cell;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Char(char),
    Any,
    /// Ranges, and whether the characters outside them are meant.
    Class(Vec<(char, char)>, bool),
    Start,
    End,
    Group(Vec<Vec<Node>>),
    Repeat { node: Box<Node>, least: usize, most: usize, short: bool },
}

const DIGITS: &[(char, char)] = &[('0', '9')];
const SPACES: &[(char, char)] = &[(' ', ' '), ('\t', '\r'), ('\u{a0}', '\u{a0}'), ('\u{2000}', '\u{200a}'), ('\u{3000}', '\u{3000}')];
/// How often groups may stand in one another or repeat, and how many places one search tries.
const DEPTH: usize = 400;
const TRIES: u32 = 400_000;

struct Reader<'a> {
    rest: std::iter::Peekable<std::str::Chars<'a>>,
    depth: usize,
}

impl Reader<'_> {
    /// Alternatives up to the end or a closing `)`; None for an expression that cannot be read.
    fn alternatives(&mut self) -> Option<Vec<Vec<Node>>> {
        self.depth += 1;
        if self.depth > 50 {
            return None;
        }
        let mut all = vec![Vec::new()];
        while let Some(&next) = self.rest.peek() {
            match next {
                ')' => break,
                '|' => {
                    self.rest.next();
                    all.push(Vec::new());
                }
                _ => {
                    let node = self.one()?;
                    let node = self.repeated(node)?;
                    all.last_mut()?.push(node);
                }
            }
        }
        self.depth -= 1;
        Some(all)
    }

    fn one(&mut self) -> Option<Node> {
        Some(match self.rest.next()? {
            '.' => Node::Any,
            '^' => Node::Start,
            '$' => Node::End,
            '(' => {
                let inner = self.alternatives()?;
                (self.rest.next() == Some(')')).then_some(Node::Group(inner))?
            }
            '[' => self.class()?,
            '\\' => {
                let sign = self.rest.next()?;
                match named(sign) {
                    Some((ranges, outside)) => Node::Class(ranges, outside),
                    None => Node::Char(escaped(sign)),
                }
            }
            '*' | '+' | '?' => return None,
            ch => Node::Char(ch),
        })
    }

    fn class(&mut self) -> Option<Node> {
        let outside = self.rest.next_if_eq(&'^').is_some();
        let mut ranges = Vec::new();
        loop {
            let mut first = self.rest.next()?;
            if first == ']' && !ranges.is_empty() {
                break;
            }
            if first == '\\' {
                let sign = self.rest.next()?;
                if let Some((more, false)) = named(sign) {
                    ranges.extend(more);
                    continue;
                }
                first = escaped(sign);
            }
            let mut last = first;
            if self.rest.peek() == Some(&'-') {
                self.rest.next();
                if self.rest.peek() == Some(&']') {
                    ranges.push(('-', '-'));
                } else {
                    last = self.rest.next()?;
                    if last == '\\' {
                        last = escaped(self.rest.next()?);
                    }
                }
            }
            (first <= last).then_some(())?;
            ranges.push((first, last));
        }
        Some(Node::Class(ranges, outside))
    }

    fn number(&mut self) -> Option<usize> {
        let mut digits = String::new();
        while let Some(digit) = self.rest.next_if(char::is_ascii_digit) {
            digits.push(digit);
        }
        digits.parse().ok()
    }

    fn repeated(&mut self, node: Node) -> Option<Node> {
        let (least, most) = match self.rest.peek() {
            Some('*') => (0, usize::MAX),
            Some('+') => (1, usize::MAX),
            Some('?') => (0, 1),
            Some('{') => {
                self.rest.next();
                let least = self.number()?;
                let most = if self.rest.next_if_eq(&',').is_some() {
                    if self.rest.peek() == Some(&'}') { usize::MAX } else { self.number()? }
                } else {
                    least
                };
                (self.rest.peek() == Some(&'}') && least <= most).then_some((least, most))?
            }
            _ => return Some(node),
        };
        self.rest.next();
        let short = self.rest.next_if_eq(&'?').is_some();
        Some(Node::Repeat { node: Box::new(node), least, most, short })
    }
}

/// The characters `\d` and its like stand for, and whether those outside are meant.
fn named(sign: char) -> Option<(Vec<(char, char)>, bool)> {
    let ranges = match sign.to_ascii_lowercase() {
        'd' => DIGITS.to_vec(),
        's' => SPACES.to_vec(),
        'w' => vec![('0', '9'), ('A', 'Z'), ('a', 'z'), ('_', '_'), ('ㄱ', 'ㅣ'), ('가', '힣'), ('一', '鿿')],
        _ => return None,
    };
    Some((ranges, sign.is_ascii_uppercase()))
}

fn escaped(sign: char) -> char {
    match sign {
        't' => '\t',
        'n' => '\n',
        sign => sign,
    }
}

struct Matcher<'a> {
    chars: &'a [(usize, char)],
    match_case: bool,
    tries: Cell<u32>,
    depth: Cell<usize>,
}

impl Matcher<'_> {
    /// Whether a node that stands for one character takes `ch`; None for any other node.
    fn takes(&self, node: &Node, ch: char) -> Option<bool> {
        let same = |wanted: char, ch: char| wanted == ch || (!self.match_case && wanted.to_lowercase().eq(ch.to_lowercase()));
        match node {
            Node::Char(wanted) => Some(same(*wanted, ch)),
            Node::Any => Some(ch != '\n'),
            Node::Class(ranges, outside) => {
                let has = |ch: char| ranges.iter().any(|(first, last)| (*first..=*last).contains(&ch));
                let inside = has(ch) || (!self.match_case && (ch.to_lowercase().any(has) || ch.to_uppercase().any(has)));
                Some(inside != *outside)
            }
            _ => None,
        }
    }

    /// Takes `row` from character `at` on and hands each end to `then` until it agrees.
    fn row(&self, row: &[Node], at: usize, then: &mut dyn FnMut(usize) -> bool) -> bool {
        if self.tries.get() == 0 || self.depth.get() > DEPTH {
            return false;
        }
        self.tries.set(self.tries.get() - 1);
        let Some((node, rest)) = row.split_first() else { return then(at) };
        self.depth.set(self.depth.get() + 1);
        let done = match node {
            Node::Start => at == 0 && self.row(rest, at, then),
            Node::End => at == self.chars.len() && self.row(rest, at, then),
            Node::Group(alternatives) => alternatives.iter().any(|one| self.row(one, at, &mut |end| self.row(rest, end, then))),
            Node::Repeat { node, least, most, short } => {
                if matches!(**node, Node::Char(_) | Node::Any | Node::Class(..)) {
                    let run = self.chars[at.min(self.chars.len())..].iter().take(*most)
                        .take_while(|(_, ch)| self.takes(node, *ch) == Some(true)).count();
                    if *short {
                        (*least..=run).any(|count| self.row(rest, at + count, then))
                    } else {
                        (*least..=run).rev().any(|count| self.row(rest, at + count, then))
                    }
                } else {
                    self.repeat(node, 0, (*least, *most, *short), rest, at, then)
                }
            }
            one => self.chars.get(at).is_some_and(|(_, ch)| self.takes(one, *ch) == Some(true)) && self.row(rest, at + 1, then),
        };
        self.depth.set(self.depth.get() - 1);
        done
    }

    fn repeat(
        &self, node: &Node, count: usize, limits: (usize, usize, bool), rest: &[Node], at: usize, then: &mut dyn FnMut(usize) -> bool,
    ) -> bool {
        let (least, most, short) = limits;
        if short && count >= least && self.row(rest, at, then) {
            return true;
        }
        let further = count < most && self.row(std::slice::from_ref(node), at, &mut |end| {
            // A turn that takes nothing would go on for ever.
            (end > at || count < least) && self.repeat(node, count + 1, limits, rest, end, then)
        });
        further || (!short && count >= least && self.row(rest, at, then))
    }
}

/// Every match of `expression` in `text` that takes at least one character, in order; none for an
/// expression that cannot be read.
pub(super) fn matches(text: &str, expression: &str, match_case: bool, allowed: impl Fn(&[(usize, char)], usize, usize) -> bool) -> Vec<Range<usize>> {
    let mut reader = Reader { rest: expression.chars().peekable(), depth: 0 };
    let Some(alternatives) = reader.alternatives().filter(|_| reader.rest.peek().is_none()) else { return Vec::new() };
    let whole = [Node::Group(alternatives)];
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let byte = |index: usize| chars.get(index).map_or(text.len(), |(offset, _)| *offset);
    let mut found = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let matcher = Matcher { chars: &chars, match_case, tries: Cell::new(TRIES), depth: Cell::new(0) };
        let mut reached = None;
        matcher.row(&whole, start, &mut |end| {
            let good = end > start && allowed(&chars, start, end);
            if good {
                reached = Some(end);
            }
            good
        });
        match reached {
            Some(end) => {
                found.push(byte(start)..byte(end));
                start = end;
            }
            None => start += 1,
        }
    }
    found
}
