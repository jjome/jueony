//! Reading a macro script: its words and its grammar. Anything outside the small JScript subset of
//! `macro_script.rs` is an error with its line; nothing is skipped or guessed.
use super::{Outcome, error};

const MAX_SOURCE: usize = 256 * 1024;
const MAX_DEPTH: usize = 64;

#[derive(Clone, Debug, PartialEq)]
enum Word {
    Name(String),
    Number(f64),
    Text(String),
    Sign(&'static str),
    End,
}

/// Longer signs first, so `==` is not read as two `=`.
const SIGNS: [&str; 34] = [
    "===", "!==", "==", "!=", "<=", ">=", "&&", "||", "++", "--", "+=", "-=", "*=", "/=", "(", ")", "{", "}", "[", "]", ";", ",",
    ".", "=", "<", ">", "!", "+", "-", "*", "/", "%", "?", ":",
];

struct Letters {
    chars: Vec<char>,
    at: usize,
    line: usize,
}

impl Letters {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn take(&mut self) -> Option<char> {
        let ch = self.peek(0)?;
        self.at += 1;
        self.line += usize::from(ch == '\n');
        Some(ch)
    }

    fn take_while(&mut self, fits: impl Fn(char) -> bool) -> String {
        let mut taken = String::new();
        while let Some(ch) = self.peek(0).filter(|ch| fits(*ch)) {
            taken.push(ch);
            self.take();
        }
        taken
    }

    /// The text after the opening `quote`, up to the closing one.
    fn text(&mut self, quote: char) -> Outcome<String> {
        let line = self.line;
        let mut text = String::new();
        loop {
            match self.take() {
                None | Some('\n') => return error(line, "문자열이 끝나지 않았습니다."),
                Some(ch) if ch == quote => return Ok(text),
                Some('\\') => match self.take() {
                    None => return error(line, "문자열이 끝나지 않았습니다."),
                    Some('n') => text.push('\n'),
                    Some('r') => text.push('\r'),
                    Some('t') => text.push('\t'),
                    Some('u') => {
                        let digits: String = (0..4).filter_map(|_| self.take()).collect();
                        let code = u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32).filter(|_| digits.len() == 4);
                        let Some(code) = code else { return error(line, "\\u 뒤의 글자 코드를 읽을 수 없습니다.") };
                        text.push(code);
                    }
                    Some(other) => text.push(other),
                },
                Some(other) => text.push(other),
            }
        }
    }

    fn number(&mut self) -> Outcome<f64> {
        let line = self.line;
        let value = if self.peek(0) == Some('0') && matches!(self.peek(1), Some('x' | 'X')) {
            self.at += 2;
            let digits = self.take_while(|ch| ch.is_ascii_hexdigit());
            u32::from_str_radix(&digits, 16).ok().map(f64::from)
        } else {
            self.take_while(|ch| ch.is_ascii_digit() || ch == '.').parse().ok()
        };
        value.map_or_else(|| error(line, "숫자를 읽을 수 없습니다."), Ok)
    }
}

fn words(source: &str) -> Outcome<Vec<(Word, usize)>> {
    if source.len() > MAX_SOURCE {
        return error(1, "스크립트가 너무 깁니다.");
    }
    let mut letters = Letters { chars: source.chars().collect(), at: 0, line: 1 };
    let mut found = Vec::new();
    while let Some(ch) = letters.peek(0) {
        let line = letters.line;
        if ch.is_whitespace() || ch == '\u{feff}' || ch == '\0' {
            letters.take();
        } else if ch == '/' && letters.peek(1) == Some('/') {
            letters.take_while(|ch| ch != '\n');
        } else if ch == '/' && letters.peek(1) == Some('*') {
            letters.at += 2;
            while !(letters.peek(0) == Some('*') && letters.peek(1) == Some('/')) {
                if letters.take().is_none() {
                    return error(line, "설명문이 끝나지 않았습니다.");
                }
            }
            letters.at += 2;
        } else if ch == '"' || ch == '\'' {
            letters.take();
            found.push((Word::Text(letters.text(ch)?), line));
        } else if ch.is_ascii_digit() {
            found.push((Word::Number(letters.number()?), line));
        } else if ch.is_alphabetic() || matches!(ch, '_' | '$') {
            found.push((Word::Name(letters.take_while(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '$'))), line));
        } else {
            let sign = SIGNS.iter().copied()
                .find(|sign| sign.chars().enumerate().all(|(offset, part)| letters.peek(offset) == Some(part)));
            let Some(sign) = sign else { return error(line, format!("쓸 수 없는 글자입니다: {ch}")) };
            letters.at += sign.len();
            found.push((Word::Sign(sign), line));
        }
    }
    found.push((Word::End, letters.line));
    Ok(found)
}

#[derive(Clone, Debug)]
pub(super) enum Expression {
    Number(f64),
    Text(String),
    Truth(bool),
    /// A variable or an object's member, such as `HParameterSet.HInsertText.Text`.
    Path(String),
    Not(Box<Node>),
    Negative(Box<Node>),
    /// `condition ? yes : no`.
    Choose(Box<Node>, Box<Node>, Box<Node>),
    Binary(&'static str, Box<Node>, Box<Node>),
    /// `=`, `+=` and the like; `++` and `--` add or take one. `old` gives the value before it.
    Assign { path: String, sign: &'static str, value: Box<Node>, old: bool },
    Call { path: String, arguments: Vec<Node> },
}

#[derive(Clone, Debug)]
pub(super) struct Node {
    pub(super) line: usize,
    pub(super) what: Expression,
}

#[derive(Clone, Debug)]
pub(super) enum Statement {
    Expression(Node),
    Variable(String, Option<Node>),
    If(Node, Box<Statement>, Option<Box<Statement>>),
    /// Start, condition, step and body; `first` (do … while) runs the body before the condition.
    Loop { start: Option<Box<Statement>>, condition: Option<Node>, step: Option<Node>, body: Box<Statement>, first: bool },
    With(String, Box<Statement>),
    Block(Vec<Statement>),
    Return(Option<Node>),
    Break,
    Continue,
}

#[derive(Clone, Debug)]
pub(super) struct Function {
    pub(super) parameters: Vec<String>,
    pub(super) body: Vec<Statement>,
}

/// A script that was read without an error.
#[derive(Clone, Debug)]
pub(crate) struct Script {
    pub(super) functions: Vec<(String, Function)>,
    pub(super) body: Vec<Statement>,
}

impl Script {
    pub(crate) fn read(source: &str) -> Outcome<Self> {
        let mut reader = Reader { words: words(source)?, at: 0, depth: 0 };
        let mut script = Script { functions: Vec::new(), body: Vec::new() };
        while *reader.peek() != Word::End {
            let line = reader.line();
            if reader.word("function") {
                let (name, function) = reader.function()?;
                if script.functions.iter().any(|(known, _)| *known == name) {
                    return error(line, format!("함수 {name}이(가) 두 번 있습니다."));
                }
                script.functions.push((name, function));
            } else {
                script.body.push(reader.statement()?);
            }
        }
        Ok(script)
    }

    /// The functions without parameters, which can be run as macros.
    pub(crate) fn macros(&self) -> Vec<&str> {
        self.functions.iter().filter(|(_, function)| function.parameters.is_empty()).map(|(name, _)| name.as_str()).collect()
    }
}

struct Reader {
    words: Vec<(Word, usize)>,
    at: usize,
    depth: usize,
}

const KEYWORDS: [&str; 24] = [
    "function", "var", "let", "const", "if", "else", "for", "while", "do", "return", "break", "continue", "with", "true", "false",
    "new", "this", "try", "catch", "throw", "switch", "typeof", "delete", "in",
];

/// Binary signs from the loosest to the tightest.
const LEVELS: [&[&str]; 6] = [&["||"], &["&&"], &["===", "!==", "==", "!="], &["<=", ">=", "<", ">"], &["+", "-"], &["*", "/", "%"]];

impl Reader {
    fn line(&self) -> usize {
        self.words[self.at].1
    }

    fn peek(&self) -> &Word {
        &self.words[self.at].0
    }

    /// The next word, which is taken unless it is the end.
    fn advance(&mut self) -> Word {
        let word = self.words[self.at].0.clone();
        if self.at + 1 < self.words.len() {
            self.at += 1;
        }
        word
    }

    fn takes(&mut self, sign: &str) -> bool {
        let matched = matches!(self.peek(), Word::Sign(found) if *found == sign);
        if matched {
            self.advance();
        }
        matched
    }

    /// The first of `signs` that stands here, taken.
    fn takes_one(&mut self, signs: &[&'static str]) -> Option<&'static str> {
        signs.iter().copied().find(|sign| self.takes(sign))
    }

    fn word(&mut self, keyword: &str) -> bool {
        let matched = matches!(self.peek(), Word::Name(found) if found == keyword);
        if matched {
            self.advance();
        }
        matched
    }

    fn expect(&mut self, sign: &str) -> Outcome<()> {
        if self.takes(sign) { Ok(()) } else { error(self.line(), format!("‘{sign}’이(가) 있어야 합니다.")) }
    }

    fn name(&mut self) -> Outcome<String> {
        let line = self.line();
        match self.advance() {
            Word::Name(name) if !KEYWORDS.contains(&name.as_str()) => Ok(name),
            _ => error(line, "이름이 있어야 합니다."),
        }
    }

    fn deeper<T>(&mut self, read: impl FnOnce(&mut Self) -> Outcome<T>) -> Outcome<T> {
        if self.depth >= MAX_DEPTH {
            return error(self.line(), "스크립트가 너무 깊이 겹쳐 있습니다.");
        }
        self.depth += 1;
        let result = read(self);
        self.depth -= 1;
        result
    }

    /// A function after the word `function`.
    fn function(&mut self) -> Outcome<(String, Function)> {
        let name = self.name()?;
        self.expect("(")?;
        let mut parameters = Vec::new();
        if !self.takes(")") {
            loop {
                parameters.push(self.name()?);
                if !self.takes(",") {
                    break;
                }
            }
            self.expect(")")?;
        }
        self.expect("{")?;
        let body = self.block()?;
        Ok((name, Function { parameters, body }))
    }

    /// Statements up to the closing brace, which is taken too.
    fn block(&mut self) -> Outcome<Vec<Statement>> {
        let mut statements = Vec::new();
        while !self.takes("}") {
            if *self.peek() == Word::End {
                return error(self.line(), "‘}’이(가) 있어야 합니다.");
            }
            statements.push(self.statement()?);
        }
        Ok(statements)
    }

    /// As in JScript, a statement ends with `;`, its line, or the block it is in.
    fn end_of_statement(&mut self) -> Outcome<()> {
        let ended = self.takes(";") || matches!(self.peek(), Word::End | Word::Sign("}"))
            || (self.at > 0 && self.words[self.at - 1].1 < self.line());
        if ended { Ok(()) } else { error(self.line(), "‘;’이(가) 있어야 합니다.") }
    }

    fn statement(&mut self) -> Outcome<Statement> {
        self.deeper(Self::statement_inside)
    }

    /// An expression in parentheses, as after `if`.
    fn condition(&mut self) -> Outcome<Node> {
        self.expect("(")?;
        let condition = self.assignment()?;
        self.expect(")")?;
        Ok(condition)
    }

    fn variables(&mut self) -> Outcome<Statement> {
        let mut declared = Vec::new();
        loop {
            let name = self.name()?;
            let value = if self.takes("=") { Some(self.assignment()?) } else { None };
            declared.push(Statement::Variable(name, value));
            if !self.takes(",") {
                return Ok(Statement::Block(declared));
            }
        }
    }

    fn declares(&mut self) -> bool {
        self.word("var") || self.word("let") || self.word("const")
    }

    fn statement_inside(&mut self) -> Outcome<Statement> {
        let line = self.line();
        if self.takes(";") {
            return Ok(Statement::Block(Vec::new()));
        }
        if self.takes("{") {
            return Ok(Statement::Block(self.block()?));
        }
        if self.declares() {
            let variables = self.variables()?;
            self.end_of_statement()?;
            return Ok(variables);
        }
        if self.word("if") {
            let condition = self.condition()?;
            let then = Box::new(self.statement()?);
            let other = if self.word("else") { Some(Box::new(self.statement()?)) } else { None };
            return Ok(Statement::If(condition, then, other));
        }
        if self.word("while") {
            let condition = Some(self.condition()?);
            let body = Box::new(self.statement()?);
            return Ok(Statement::Loop { start: None, condition, step: None, body, first: false });
        }
        if self.word("do") {
            let body = Box::new(self.statement()?);
            if !self.word("while") {
                return error(self.line(), "do 뒤에 while이 있어야 합니다.");
            }
            let condition = Some(self.condition()?);
            self.end_of_statement()?;
            return Ok(Statement::Loop { start: None, condition, step: None, body, first: true });
        }
        if self.word("for") {
            return self.counted_loop();
        }
        if self.word("with") {
            let scope = self.condition()?;
            let Expression::Path(path) = scope.what else { return error(line, "with에는 개체 이름을 쓰세요.") };
            return Ok(Statement::With(path, Box::new(self.statement()?)));
        }
        if self.word("return") {
            let alone = matches!(self.peek(), Word::End | Word::Sign(";" | "}")) || self.line() != line;
            let value = if alone { None } else { Some(self.assignment()?) };
            self.end_of_statement()?;
            return Ok(Statement::Return(value));
        }
        if self.word("break") {
            self.end_of_statement()?;
            return Ok(Statement::Break);
        }
        if self.word("continue") {
            self.end_of_statement()?;
            return Ok(Statement::Continue);
        }
        let expression = self.assignment()?;
        self.end_of_statement()?;
        Ok(Statement::Expression(expression))
    }

    /// `for (start; condition; step) body`, after the word `for`.
    fn counted_loop(&mut self) -> Outcome<Statement> {
        self.expect("(")?;
        let mut start = None;
        if !self.takes(";") {
            start = Some(Box::new(if self.declares() { self.variables()? } else { Statement::Expression(self.assignment()?) }));
            self.expect(";")?;
        }
        let mut condition = None;
        if !self.takes(";") {
            condition = Some(self.assignment()?);
            self.expect(";")?;
        }
        let mut step = None;
        if !self.takes(")") {
            step = Some(self.assignment()?);
            self.expect(")")?;
        }
        let body = Box::new(self.statement()?);
        Ok(Statement::Loop { start, condition, step, body, first: false })
    }

    fn assignment(&mut self) -> Outcome<Node> {
        self.deeper(|reader| {
            let target = reader.binary(0)?;
            if reader.takes("?") {
                let yes = reader.assignment()?;
                reader.expect(":")?;
                let no = reader.assignment()?;
                return Ok(Node { line: target.line, what: Expression::Choose(Box::new(target), Box::new(yes), Box::new(no)) });
            }
            let Some(sign) = reader.takes_one(&["=", "+=", "-=", "*=", "/="]) else { return Ok(target) };
            let value = reader.assignment()?;
            Self::assign(target, sign, value, false)
        })
    }

    fn assign(target: Node, sign: &'static str, value: Node, old: bool) -> Outcome<Node> {
        let line = target.line;
        let Expression::Path(path) = target.what else { return error(line, "값을 넣을 수 없는 식입니다.") };
        Ok(Node { line, what: Expression::Assign { path, sign, value: Box::new(value), old } })
    }

    fn binary(&mut self, level: usize) -> Outcome<Node> {
        let Some(signs) = LEVELS.get(level).copied() else { return self.prefix() };
        let mut left = self.binary(level + 1)?;
        while let Some(sign) = self.takes_one(signs) {
            let right = self.binary(level + 1)?;
            left = Node { line: left.line, what: Expression::Binary(sign, Box::new(left), Box::new(right)) };
        }
        Ok(left)
    }

    fn prefix(&mut self) -> Outcome<Node> {
        let line = self.line();
        let one = Node { line, what: Expression::Number(1.0) };
        self.deeper(|reader| {
            if let Some(sign) = reader.takes_one(&["++", "--"]) {
                let target = reader.prefix()?;
                return Self::assign(target, if sign == "++" { "+=" } else { "-=" }, one, false);
            }
            if reader.takes("!") {
                return Ok(Node { line, what: Expression::Not(Box::new(reader.prefix()?)) });
            }
            if reader.takes("-") {
                return Ok(Node { line, what: Expression::Negative(Box::new(reader.prefix()?)) });
            }
            // +x is x as a number, as taking 0 from it gives.
            if reader.takes("+") {
                let none = Node { line, what: Expression::Number(0.0) };
                return Ok(Node { line, what: Expression::Binary("-", Box::new(reader.prefix()?), Box::new(none)) });
            }
            let value = reader.value()?;
            match reader.takes_one(&["++", "--"]) {
                Some(sign) => Self::assign(value, if sign == "++" { "+=" } else { "-=" }, one, true),
                None => Ok(value),
            }
        })
    }

    fn value(&mut self) -> Outcome<Node> {
        let line = self.line();
        let what = match self.advance() {
            Word::Number(number) => Expression::Number(number),
            Word::Text(text) => Expression::Text(text),
            Word::Sign("(") => {
                let inner = self.assignment()?;
                self.expect(")")?;
                return Ok(inner);
            }
            Word::Name(name) if name == "true" || name == "false" => Expression::Truth(name == "true"),
            Word::Name(name) if KEYWORDS.contains(&name.as_str()) => return error(line, format!("지원하지 않는 문법입니다: {name}")),
            Word::Name(mut path) => {
                while self.takes(".") {
                    path.push('.');
                    path.push_str(&self.name()?);
                }
                if self.takes("(") { self.call(path)? } else { Expression::Path(path) }
            }
            Word::Sign(sign) => return error(line, format!("여기에 ‘{sign}’을(를) 쓸 수 없습니다.")),
            Word::End => return error(line, "스크립트가 끝나지 않았습니다."),
        };
        Ok(Node { line, what })
    }

    /// The arguments of a call after its opening parenthesis.
    fn call(&mut self, path: String) -> Outcome<Expression> {
        let mut arguments = Vec::new();
        if !self.takes(")") {
            loop {
                arguments.push(self.assignment()?);
                if !self.takes(",") {
                    break;
                }
            }
            self.expect(")")?;
        }
        Ok(Expression::Call { path, arguments })
    }
}
