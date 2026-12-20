//! The script form of a macro: a small JScript subset that Jueony reads, checks and runs itself.
//!
//! A recorded macro is shown as a function of `Key(...)` calls and can be edited. A script may
//! declare functions and variables and use `if`, `for`, `while`, arithmetic and text, so loops over
//! keys need no repetition. What it can do to the document is limited to the calls below; there is
//! no access to files, programs, the network or Hangul's objects, and nothing is handed to Windows'
//! script engines.
//!
//! - `Key("Ctrl+B")`, `Key("Right", 3)`: a key with its modifiers, pressed once or several times.
//! - `InsertText("글")`: types text.
//! - `HAction.Run("MoveRight")`: one of the actions in `macro_actions.rs`.
//! - `HAction.GetDefault("InsertText", ...)`, `HParameterSet.HInsertText.Text = "글"` and
//!   `HAction.Execute("InsertText", ...)`: what Hangul records for typed text, and the same for
//!   글자 모양, 문단 모양, 찾기와 바꾸기, 표 만들기 and 편집 용지.
//! - `Math.floor(x)`, `parseInt(x)`, `text.length`, `text.substr(0, 2)` and the like.
//!
//! A script runs to a list of [`Step`]s before anything is sent, so one that uses an unknown call,
//! loops without end or fails half way changes nothing. For the same reason it cannot read what the
//! document holds.

use std::collections::HashMap;

use crate::dialog_presets::Values;
use crate::document_menu::MenuCommand;
use crate::keyboard_macro::MacroKey;

#[path = "macro_actions.rs"]
pub(crate) mod actions;
use actions::Member;
#[path = "macro_script_reader.rs"]
mod reader;
use reader::{Expression, Node, Statement};
pub(crate) use reader::Script;

const MAX_STEPS: usize = 20_000;
/// Evaluated expressions and statements; stops a loop that never ends.
const MAX_WORK: usize = 2_000_000;
const MAX_TEXT: usize = 100_000;
const MAX_CALLS: usize = 32;

/// One thing a macro does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Key(MacroKey),
    Text(String),
    Command(MenuCommand),
    /// Items of 글자 모양, 문단 모양 or 편집 용지 to change, named as Hangul's parameter sets do.
    CharacterShape(Values),
    ParagraphShape(Values),
    PageSetup(Values),
    Search(actions::Search),
    Table(actions::NewTable),
}

/// Why a script cannot run, with the line it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ScriptError {
    pub(crate) line: usize,
    pub(crate) message: String,
}

impl std::fmt::Display for ScriptError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(output, "{}줄: {}", self.line, self.message)
    }
}

type Outcome<T> = Result<T, ScriptError>;

fn error<T>(line: usize, message: impl Into<String>) -> Outcome<T> {
    Err(ScriptError { line, message: message.into() })
}

/// Named keys: virtual key, scan code and whether it is on the extended part of the keyboard.
const KEYS: [(&str, u16, u16, bool); 46] = [
    ("Enter", 0x0D, 0x1C, false), ("Esc", 0x1B, 0x01, false), ("Tab", 0x09, 0x0F, false), ("Space", 0x20, 0x39, false),
    ("BackSpace", 0x08, 0x0E, false), ("Delete", 0x2E, 0x53, true), ("Insert", 0x2D, 0x52, true), ("Home", 0x24, 0x47, true),
    ("End", 0x23, 0x4F, true), ("PageUp", 0x21, 0x49, true), ("PageDown", 0x22, 0x51, true), ("Left", 0x25, 0x4B, true),
    ("Up", 0x26, 0x48, true), ("Right", 0x27, 0x4D, true), ("Down", 0x28, 0x50, true), ("Hangul", 0x15, 0x72, false),
    ("Hanja", 0x19, 0x71, false), ("CapsLock", 0x14, 0x3A, false), ("F1", 0x70, 0x3B, false), ("F2", 0x71, 0x3C, false),
    ("F3", 0x72, 0x3D, false), ("F4", 0x73, 0x3E, false), ("F5", 0x74, 0x3F, false), ("F6", 0x75, 0x40, false),
    ("F7", 0x76, 0x41, false), ("F8", 0x77, 0x42, false), ("F9", 0x78, 0x43, false), ("F10", 0x79, 0x44, false),
    ("F11", 0x7A, 0x57, false), ("F12", 0x7B, 0x58, false), ("-", 0xBD, 0x0C, false), ("=", 0xBB, 0x0D, false),
    ("[", 0xDB, 0x1A, false), ("]", 0xDD, 0x1B, false), ("Backslash", 0xDC, 0x2B, false), (";", 0xBA, 0x27, false),
    ("Quote", 0xDE, 0x28, false), ("Comma", 0xBC, 0x33, false), (".", 0xBE, 0x34, false), ("/", 0xBF, 0x35, false),
    ("`", 0xC0, 0x29, false), ("NumPlus", 0x6B, 0x4E, false), ("NumMinus", 0x6D, 0x4A, false), ("NumMultiply", 0x6A, 0x37, false),
    ("NumDivide", 0x6F, 0x35, true), ("NumDecimal", 0x6E, 0x53, false),
];

/// Scan codes of A to Z.
const LETTER_SCANS: [u16; 26] = [
    0x1E, 0x30, 0x2E, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26, 0x32, 0x31, 0x18, 0x19, 0x10, 0x13, 0x1F, 0x14, 0x16,
    0x2F, 0x11, 0x2D, 0x15, 0x2C,
];

fn digit_scan(vk: u16) -> u16 {
    if vk == 0x30 { 0x0B } else { vk - 0x31 + 2 }
}

/// The script name of a recorded key, such as `Ctrl+Shift+Left`.
fn key_name(key: &MacroKey) -> String {
    let mut name = String::new();
    for (on, modifier) in [(key.ctrl, "Ctrl+"), (key.alt, "Alt+"), (key.shift, "Shift+")] {
        if on {
            name.push_str(modifier);
        }
    }
    let vk = key.vk;
    let letter = (0x41..=0x5A).contains(&vk) && key.scan == LETTER_SCANS[usize::from(vk - 0x41)];
    let digit = (0x30..=0x39).contains(&vk) && key.scan == digit_scan(vk);
    if (letter || digit) && !key.extended {
        name.push(char::from(vk as u8));
    } else if let Some((known, ..)) = KEYS.iter().find(|known| (known.1, known.2, known.3) == (vk, key.scan, key.extended)) {
        name.push_str(known);
    } else {
        // Any other key keeps its numbers: virtual key, scan code, extended.
        name.push_str(&format!("VK({vk},{},{})", key.scan, u8::from(key.extended)));
    }
    name
}

/// The key a script names; None for a name no key has.
fn parse_key(name: &str) -> Option<MacroKey> {
    let mut key = MacroKey::default();
    let mut rest = name.trim();
    while let Some((modifier, after)) = rest.split_once('+').filter(|(_, after)| !after.is_empty()) {
        match modifier.trim().to_ascii_lowercase().as_str() {
            "ctrl" => key.ctrl = true,
            "alt" => key.alt = true,
            "shift" => key.shift = true,
            _ => return None,
        }
        rest = after.trim();
    }
    if let Some(numbers) = rest.strip_prefix("VK(").and_then(|rest| rest.strip_suffix(')')) {
        let numbers: Vec<u16> = numbers.split(',').map(|number| number.trim().parse().ok()).collect::<Option<_>>()?;
        let [vk, scan, extended] = numbers[..] else { return None };
        (key.vk, key.scan, key.extended) = (vk, scan, extended != 0);
        return ((1..=0xFE).contains(&vk) && scan <= 0xFF).then_some(key);
    }
    let mut letters = rest.chars();
    if let (Some(letter), None) = (letters.next(), letters.next()) {
        let upper = letter.to_ascii_uppercase();
        if upper.is_ascii_uppercase() || upper.is_ascii_digit() {
            key.vk = upper as u16;
            key.scan = if upper.is_ascii_digit() { digit_scan(key.vk) } else { LETTER_SCANS[usize::from(key.vk - 0x41)] };
            return Some(key);
        }
    }
    let known = KEYS.iter().find(|known| known.0.eq_ignore_ascii_case(rest))?;
    (key.vk, key.scan, key.extended) = (known.1, known.2, known.3);
    Some(key)
}

/// The function a slot's script starts with.
fn function_name(title: &str) -> String {
    let name: String = title.chars().map(|ch| if ch.is_alphanumeric() { ch } else { '_' }).collect();
    format!("OnScriptMacro_{}", if name.is_empty() { "매크로" } else { &name })
}

/// The recorded `keys` as a script that does the same.
pub(crate) fn render(title: &str, keys: &[MacroKey]) -> String {
    let mut script = format!("function {}()\r\n{{\r\n", function_name(title));
    let mut at = 0;
    while at < keys.len() {
        let same = keys[at..].iter().take_while(|key| **key == keys[at]).count();
        let name = key_name(&keys[at]);
        script.push_str(&if same > 1 { format!("\tKey(\"{name}\", {same});\r\n") } else { format!("\tKey(\"{name}\");\r\n") });
        at += same;
    }
    script.push_str("}\r\n");
    script
}

/// What a slot's script does: its first function without parameters.
pub(crate) fn slot_steps(source: &str) -> Outcome<Vec<Step>> {
    let script = Script::read(source)?;
    let Some(name) = script.macros().first().map(|name| (*name).to_owned()) else {
        return error(1, "실행할 함수가 없습니다. function 이름() { } 안에 명령을 쓰세요.");
    };
    script.steps(&name)
}

impl Script {
    /// What running `function` does. The statements outside functions run first.
    pub(crate) fn steps(&self, function: &str) -> Outcome<Vec<Step>> {
        let mut run = Run { script: self, globals: HashMap::new(), scopes: Vec::new(), with: Vec::new(), steps: Vec::new(), work: 0, text: 0 };
        run.statements(&self.body)?;
        run.call_function(function, Vec::new(), 1)?;
        Ok(run.steps)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Nothing,
    Number(f64),
    Text(String),
    Truth(bool),
}

impl Value {
    fn truth(&self) -> bool {
        match self {
            Value::Nothing => false,
            Value::Number(number) => *number != 0.0 && !number.is_nan(),
            Value::Text(text) => !text.is_empty(),
            Value::Truth(truth) => *truth,
        }
    }

    fn number(&self) -> f64 {
        match self {
            Value::Nothing => f64::NAN,
            Value::Number(number) => *number,
            Value::Text(text) if text.trim().is_empty() => 0.0,
            Value::Text(text) => text.trim().parse().unwrap_or(f64::NAN),
            Value::Truth(truth) => f64::from(u8::from(*truth)),
        }
    }

    fn text(&self) -> String {
        match self {
            Value::Nothing => "undefined".to_owned(),
            Value::Number(number) => number.to_string(),
            Value::Text(text) => text.clone(),
            Value::Truth(truth) => truth.to_string(),
        }
    }
}

enum Flow {
    Next,
    Break,
    Continue,
    Return(Value),
}

struct Run<'a> {
    script: &'a Script,
    globals: HashMap<String, Value>,
    /// The variables of each function being run.
    scopes: Vec<HashMap<String, Value>>,
    /// The objects of the `with` statements around the current one.
    with: Vec<String>,
    steps: Vec<Step>,
    work: usize,
    text: usize,
}

/// The text Hangul records as typed.
const INSERT_TEXT: &str = "HParameterSet.HInsertText.Text";

fn known_object(path: &str) -> bool {
    matches!(path, "HAction" | "HParameterSet") || actions::member(path).is_some()
}

/// A position in a text a script gives, in letters.
fn place(value: Option<&Value>, otherwise: usize, length: usize) -> usize {
    match value.map(Value::number) {
        Some(number) if number.is_nan() => 0,
        Some(number) => number.clamp(0.0, length as f64) as usize,
        None => otherwise,
    }
}

/// What `text.method(…)` gives; none for a method that is not supported.
fn text_method(text: &str, method: &str, arguments: &[Value]) -> Option<Value> {
    let letters: Vec<char> = text.chars().collect();
    let part = |from: usize, to: usize| Value::Text(letters[from.min(to)..to.max(from)].iter().collect());
    let first = || arguments.first().map(Value::text).unwrap_or_default();
    Some(match method {
        "charAt" => {
            let at = place(arguments.first(), 0, letters.len());
            part(at, (at + 1).min(letters.len()))
        }
        "substring" => part(place(arguments.first(), 0, letters.len()), place(arguments.get(1), letters.len(), letters.len())),
        "substr" | "slice" => {
            // Counted from the end when it is below 0.
            let counted = |value: Option<&Value>| value.map(|value| match value.number() {
                number if number < 0.0 => Value::Number(letters.len() as f64 + number),
                number => Value::Number(number),
            });
            let from = place(counted(arguments.first()).as_ref(), 0, letters.len());
            let to = if method == "substr" { from + place(arguments.get(1), letters.len() - from, letters.len() - from) }
                else { place(counted(arguments.get(1)).as_ref(), letters.len(), letters.len()) };
            part(from, to.max(from))
        }
        "indexOf" => Value::Number(text.find(&first()).map_or(-1.0, |at| text[..at].chars().count() as f64)),
        "replace" => Value::Text(text.replacen(&first(), &arguments.get(1).map(Value::text).unwrap_or_default(), 1)),
        "toUpperCase" => Value::Text(text.to_uppercase()),
        "toLowerCase" => Value::Text(text.to_lowercase()),
        "toString" => Value::Text(text.to_owned()),
        _ => return None,
    })
}

/// What the plain functions of the language, and Hangul's own that only make a number, give.
fn function_value(name: &str, arguments: &[Value]) -> Option<Value> {
    let number = |at: usize| arguments.get(at).map_or(f64::NAN, Value::number);
    let all = || (0..arguments.len()).map(number);
    Some(Value::Number(match name {
        "Math.floor" => number(0).floor(),
        "Math.ceil" => number(0).ceil(),
        "Math.round" => (number(0) + 0.5).floor(),
        "Math.abs" => number(0).abs(),
        "Math.sqrt" => number(0).sqrt(),
        "Math.pow" => number(0).powf(number(1)),
        "Math.min" => all().fold(f64::INFINITY, f64::min),
        "Math.max" => all().fold(f64::NEG_INFINITY, f64::max),
        "Number" | "parseFloat" => number(0),
        "parseInt" => {
            let text = arguments.first()?.text();
            let text = text.trim();
            let end = text.char_indices().find(|(at, ch)| !(ch.is_ascii_digit() || (*at == 0 && matches!(*ch, '-' | '+')))).map_or(text.len(), |(at, _)| at);
            text[..end].parse().unwrap_or(f64::NAN)
        }
        "String" => return Some(Value::Text(arguments.first().map(Value::text).unwrap_or_default())),
        "isNaN" => return Some(Value::Truth(number(0).is_nan())),
        // HWPUNIT: 1/7200 inch.
        "PointToHwpUnit" => (number(0) * 100.0).round(),
        "MiliToHwpUnit" => (number(0) * 7200.0 / 25.4).round(),
        "RGBColor" => {
            let part = |at: usize| number(at).clamp(0.0, 255.0).round();
            part(0) + part(1) * 256.0 + part(2) * 65536.0
        }
        _ => match arguments.first()? {
            Value::Text(named) => actions::constant(name, named)? as f64,
            _ => return None,
        },
    }))
}

impl Run<'_> {
    fn working(&mut self, line: usize) -> Outcome<()> {
        self.work += 1;
        if self.work > MAX_WORK { error(line, "반복이 끝나지 않아 실행하지 않습니다.") } else { Ok(()) }
    }

    fn push(&mut self, step: Step, line: usize) -> Outcome<()> {
        if self.steps.len() >= MAX_STEPS {
            return error(line, "매크로가 하는 일이 너무 많습니다.");
        }
        self.steps.push(step);
        Ok(())
    }

    /// Types `text`; its line ends and tabs are keys.
    fn insert_text(&mut self, text: &str, line: usize) -> Outcome<()> {
        self.text += text.len();
        if self.text > MAX_TEXT {
            return error(line, "매크로가 넣는 글이 너무 깁니다.");
        }
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        for (index, part) in text.split('\n').enumerate() {
            if index > 0 {
                self.push_key("Enter", line)?;
            }
            for (index, run) in part.split('\t').enumerate() {
                if index > 0 {
                    self.push_key("Tab", line)?;
                }
                let plain: String = run.chars().filter(|ch| !ch.is_control()).collect();
                if !plain.is_empty() {
                    self.push(Step::Text(plain), line)?;
                }
            }
        }
        Ok(())
    }

    fn push_key(&mut self, name: &str, line: usize) -> Outcome<()> {
        match parse_key(name) {
            Some(key) => self.push(Step::Key(key), line),
            None => error(line, format!("알 수 없는 키입니다: {name}")),
        }
    }

    fn variable(&self, name: &str) -> Option<&Value> {
        self.scopes.last().and_then(|scope| scope.get(name)).or_else(|| self.globals.get(name))
    }

    /// The full name of `path` inside the `with` statements around it.
    fn full_path(&self, path: &str) -> String {
        if self.variable(path).is_none() {
            let inside = self.with.iter().rev().map(|object| format!("{object}.{path}")).find(|full| known_object(full));
            if let Some(full) = inside {
                return full;
            }
        }
        path.to_owned()
    }

    fn set(&mut self, path: String, value: Value) {
        if let Some(slot) = self.scopes.last_mut().and_then(|scope| scope.get_mut(&path)) {
            *slot = value;
            return;
        }
        self.globals.insert(path, value);
    }

    fn statements(&mut self, statements: &[Statement]) -> Outcome<Flow> {
        for statement in statements {
            match self.statement(statement)? {
                Flow::Next => {}
                flow => return Ok(flow),
            }
        }
        Ok(Flow::Next)
    }

    fn optional(&mut self, node: Option<&Node>) -> Outcome<Value> {
        node.map_or(Ok(Value::Nothing), |node| self.value(node))
    }

    fn statement(&mut self, statement: &Statement) -> Outcome<Flow> {
        self.working(1)?;
        match statement {
            Statement::Expression(node) => {
                self.value(node)?;
            }
            Statement::Variable(name, value) => {
                let value = self.optional(value.as_ref())?;
                let scope = match self.scopes.last_mut() {
                    Some(scope) => scope,
                    None => &mut self.globals,
                };
                scope.insert(name.clone(), value);
            }
            Statement::If(condition, then, other) => {
                if self.value(condition)?.truth() {
                    return self.statement(then);
                }
                if let Some(other) = other {
                    return self.statement(other);
                }
            }
            Statement::Loop { start, condition, step, body, first } => {
                if let Some(start) = start {
                    self.statement(start)?;
                }
                let mut unchecked = *first;
                loop {
                    self.working(1)?;
                    if !unchecked && let Some(condition) = condition && !self.value(condition)?.truth() {
                        break;
                    }
                    unchecked = false;
                    match self.statement(body)? {
                        Flow::Break => break,
                        Flow::Return(value) => return Ok(Flow::Return(value)),
                        Flow::Next | Flow::Continue => {}
                    }
                    if let Some(step) = step {
                        self.value(step)?;
                    }
                }
            }
            Statement::With(path, body) => {
                let full = self.full_path(path);
                if !known_object(&full) {
                    return error(1, format!("지원하지 않는 개체입니다: {path}"));
                }
                self.with.push(full);
                let flow = self.statement(body);
                self.with.pop();
                return flow;
            }
            Statement::Block(statements) => return self.statements(statements),
            Statement::Return(value) => return Ok(Flow::Return(self.optional(value.as_ref())?)),
            Statement::Break => return Ok(Flow::Break),
            Statement::Continue => return Ok(Flow::Continue),
        }
        Ok(Flow::Next)
    }

    fn value(&mut self, node: &Node) -> Outcome<Value> {
        self.working(node.line)?;
        Ok(match &node.what {
            Expression::Number(number) => Value::Number(*number),
            Expression::Text(text) => Value::Text(text.clone()),
            Expression::Truth(truth) => Value::Truth(*truth),
            Expression::Path(path) => {
                let full = self.full_path(path);
                match self.variable(&full) {
                    Some(value) => value.clone(),
                    None if actions::member(&full) == Some(Member::Item) =>
                        return error(node.line, format!("문서의 값은 읽을 수 없습니다. 스크립트에서 먼저 정하세요: {path}")),
                    None if known_object(&full) => Value::Nothing,
                    None if path.ends_with(".length") => match self.text_before(path, ".length") {
                        Some(text) => Value::Number(text.chars().count() as f64),
                        None => return error(node.line, format!("알 수 없는 이름입니다: {path}")),
                    },
                    None => return error(node.line, format!("알 수 없는 이름입니다: {path}")),
                }
            }
            Expression::Not(inner) => Value::Truth(!self.value(inner)?.truth()),
            Expression::Negative(inner) => Value::Number(-self.value(inner)?.number()),
            Expression::Choose(condition, yes, no) => {
                let chosen = if self.value(condition)?.truth() { yes } else { no };
                self.value(chosen)?
            }
            Expression::Binary(sign, left, right) => {
                let left = self.value(left)?;
                if (*sign == "&&" && !left.truth()) || (*sign == "||" && left.truth()) {
                    return Ok(left);
                }
                let right = self.value(right)?;
                binary(sign, left, right, node.line)?
            }
            Expression::Assign { path, sign, value, old } => {
                let value = self.value(value)?;
                let full = self.full_path(path);
                if full.contains('.') && actions::member(&full) != Some(Member::Item) {
                    return error(node.line, format!("지원하지 않는 개체입니다: {path}"));
                }
                let before = self.variable(&full).cloned().unwrap_or(Value::Nothing);
                let new = if *sign == "=" { value } else { binary(&sign[..1], before.clone(), value, node.line)? };
                self.set(full, new.clone());
                if *old { before } else { new }
            }
            Expression::Call { path, arguments } => {
                let mut values = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    values.push(self.value(argument)?);
                }
                self.call(path, values, node.line)?
            }
        })
    }

    /// The text of the variable `path` names before `member`.
    fn text_before(&self, path: &str, member: &str) -> Option<String> {
        match self.variable(path.strip_suffix(member)?)? {
            Value::Text(text) => Some(text.clone()),
            _ => None,
        }
    }

    /// The items the script gave a parameter set, by their names inside it.
    fn items(&self, set: &str) -> Values {
        let start = format!("HParameterSet.{set}.");
        let mut items: Values = self.globals.iter().filter_map(|(path, value)| {
            let text = match value {
                Value::Nothing => return None,
                Value::Truth(truth) => u8::from(*truth).to_string(),
                value => value.text(),
            };
            Some((path.strip_prefix(&start)?.to_owned(), text))
        }).collect();
        items.sort();
        items
    }

    /// `HAction.GetDefault`: the set has nothing but what the script puts in it from here on.
    fn clear_set(&mut self, set: &str) {
        let start = format!("HParameterSet.{set}.");
        self.globals.retain(|path, _| !path.starts_with(&start));
        if set == "HInsertText" {
            self.globals.insert(INSERT_TEXT.to_owned(), Value::Text(String::new()));
        }
    }

    /// `HParameterSet.HCharShape.HSet.SetItem("Height", 1000)` and the like.
    fn set_item(&mut self, full: &str, arguments: &[Value], line: usize) -> Outcome<Value> {
        let Some(object) = full.strip_suffix(".HSet.SetItem") else { return Ok(Value::Nothing) };
        let item = format!("{object}.{}", arguments.first().map(Value::text).unwrap_or_default());
        if actions::member(&item) != Some(Member::Item) {
            return error(line, format!("지원하지 않는 항목입니다: {item}"));
        }
        self.globals.insert(item, arguments.get(1).cloned().unwrap_or(Value::Nothing));
        Ok(Value::Nothing)
    }

    fn call(&mut self, path: &str, arguments: Vec<Value>, line: usize) -> Outcome<Value> {
        let full = self.full_path(path);
        if self.script.functions.iter().any(|(name, _)| *name == full) {
            return self.call_function(&full, arguments, line);
        }
        let first = match arguments.first() {
            Some(Value::Text(text)) => text.clone(),
            Some(other) if full == "InsertText" => other.text(),
            _ if matches!(full.as_str(), "Key" | "InsertText" | "HAction.Run" | "HAction.GetDefault" | "HAction.Execute") =>
                return error(line, format!("{path}에는 따옴표로 묶은 글자를 넣으세요.")),
            _ => String::new(),
        };
        match full.as_str() {
            "Key" => {
                let times = arguments.get(1).map_or(1.0, Value::number);
                if !(0.0..=MAX_STEPS as f64).contains(&times) {
                    return error(line, "키를 누르는 횟수가 알맞지 않습니다.");
                }
                if parse_key(&first).is_none() {
                    return error(line, format!("알 수 없는 키입니다: {first}"));
                }
                for _ in 0..times as usize {
                    self.push_key(&first, line)?;
                }
                Ok(Value::Nothing)
            }
            "InsertText" => {
                self.insert_text(&first, line)?;
                Ok(Value::Nothing)
            }
            "HAction.Run" => {
                let Some(step) = actions::action(&first) else { return error(line, format!("지원하지 않는 액션입니다: {first}")) };
                self.push(step, line)?;
                Ok(Value::Truth(true))
            }
            "HAction.GetDefault" => match actions::set_of(&first) {
                Some(set) => {
                    self.clear_set(set);
                    Ok(Value::Truth(true))
                }
                None if actions::action(&first).is_some() => Ok(Value::Truth(true)),
                None => error(line, format!("지원하지 않는 액션입니다: {first}")),
            },
            "HAction.Execute" if first == "InsertText" => {
                let text = self.globals.get(INSERT_TEXT).map(Value::text).unwrap_or_default();
                self.insert_text(&text, line)?;
                Ok(Value::Truth(true))
            }
            "HAction.Execute" => {
                let step = match actions::set_of(&first) {
                    Some(set) => actions::execute(&first, self.items(set)).or_else(|reason| error(line, reason))?,
                    // An action without a set is run as it is.
                    None => match actions::action(&first) {
                        Some(step) => step,
                        None => return error(line, format!("지원하지 않는 액션입니다: {first}")),
                    },
                };
                self.push(step, line)?;
                Ok(Value::Truth(true))
            }
            _ if actions::member(&full) == Some(Member::Object) => self.set_item(&full, &arguments, line),
            _ => {
                let on_text = path.rsplit_once('.').and_then(|(_, method)| {
                    text_method(&self.text_before(path, &format!(".{method}"))?, method, &arguments)
                });
                match on_text.or_else(|| function_value(path, &arguments)) {
                    Some(Value::Text(text)) if text.len() > MAX_TEXT => error(line, "매크로가 만드는 글이 너무 깁니다."),
                    Some(value) => Ok(value),
                    None => error(line, format!("지원하지 않는 명령입니다: {path}")),
                }
            }
        }
    }

    fn call_function(&mut self, name: &str, arguments: Vec<Value>, line: usize) -> Outcome<Value> {
        let script = self.script;
        let Some((_, function)) = script.functions.iter().find(|(known, _)| known == name) else {
            return error(line, format!("함수가 없습니다: {name}"));
        };
        if self.scopes.len() >= MAX_CALLS {
            return error(line, "함수가 너무 깊이 서로를 부릅니다.");
        }
        let mut values = arguments.into_iter();
        self.scopes.push(function.parameters.iter().map(|name| (name.clone(), values.next().unwrap_or(Value::Nothing))).collect());
        let outer = std::mem::take(&mut self.with);
        let flow = self.statements(&function.body);
        self.with = outer;
        self.scopes.pop();
        Ok(match flow? {
            Flow::Return(value) => value,
            _ => Value::Nothing,
        })
    }
}

fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Nothing, Value::Nothing) => true,
        (Value::Nothing, _) | (_, Value::Nothing) => false,
        (Value::Text(a), Value::Text(b)) => a == b,
        (a, b) => a.number() == b.number(),
    }
}

fn binary(sign: &str, left: Value, right: Value, line: usize) -> Outcome<Value> {
    let kind = std::mem::discriminant(&left) == std::mem::discriminant(&right);
    Ok(match sign {
        "+" if matches!(left, Value::Text(_)) || matches!(right, Value::Text(_)) => {
            let joined = left.text() + &right.text();
            if joined.len() > MAX_TEXT {
                return error(line, "매크로가 만드는 글이 너무 깁니다.");
            }
            Value::Text(joined)
        }
        "+" => Value::Number(left.number() + right.number()),
        "-" => Value::Number(left.number() - right.number()),
        "*" => Value::Number(left.number() * right.number()),
        "/" => Value::Number(left.number() / right.number()),
        "%" => Value::Number(left.number() % right.number()),
        "==" => Value::Truth(same(&left, &right)),
        "!=" => Value::Truth(!same(&left, &right)),
        "===" => Value::Truth(kind && same(&left, &right)),
        "!==" => Value::Truth(!kind || !same(&left, &right)),
        "<" | ">" | "<=" | ">=" => {
            let order = match (&left, &right) {
                (Value::Text(a), Value::Text(b)) => a.partial_cmp(b),
                (a, b) => a.number().partial_cmp(&b.number()),
            };
            Value::Truth(order.is_some_and(|order| match sign {
                "<" => order.is_lt(),
                ">" => order.is_gt(),
                "<=" => order.is_le(),
                _ => order.is_ge(),
            }))
        }
        // && and || come here only with a left side that does not decide them.
        "&&" | "||" => right,
        _ => return error(line, format!("지원하지 않는 연산입니다: {sign}")),
    })
}

#[cfg(test)]
mod tests {
    use super::{MacroKey, Script, Step, parse_key, render, slot_steps};

    #[test]
    fn recorded_keys_come_back_from_their_script() {
        let keys = vec![
            parse_key("Ctrl+B").unwrap(), parse_key("A").unwrap(), parse_key("A").unwrap(), parse_key("Alt+Shift+-").unwrap(),
            parse_key("Right").unwrap(), MacroKey { vk: 0x60, scan: 0x52, ..MacroKey::default() },
        ];
        let script = render("내 매크로", &keys);
        assert!(script.contains("function OnScriptMacro_내_매크로()") && script.contains("Key(\"A\", 2);"), "{script}");
        assert_eq!(slot_steps(&script).unwrap(), keys.into_iter().map(Step::Key).collect::<Vec<_>>());
    }

    #[test]
    fn hangul_recorded_text_runs_and_unknown_calls_do_not() {
        let source = "function OnScriptMacro_a() {\n HAction.GetDefault(\"InsertText\", HParameterSet.HInsertText.HSet);\n\
            with (HParameterSet.HInsertText) { Text = \"가\\n나\"; }\n HAction.Execute(\"InsertText\", HParameterSet.HInsertText.HSet);\n\
            for (var i = 0; i < 2; i++) HAction.Run(\"MoveLeft\");\n}";
        let steps = slot_steps(source).unwrap();
        assert_eq!(steps[0], Step::Text("가".to_owned()));
        assert_eq!(steps.len(), 5);
        let unknown = slot_steps("function a() { var x = 1; CreateObject(\"WScript.Shell\"); }").unwrap_err();
        assert!(unknown.message.contains("CreateObject"));
        assert!(slot_steps("function a() { while (true) { } }").is_err());
        assert_eq!(Script::read("function a() {} function b(x) {}").unwrap().macros(), ["a"]);
    }

    #[test]
    fn parameter_sets_of_recorded_macros_become_steps() {
        let source = "function OnScriptMacro_b()\n{\n HAction.GetDefault(\"CharShape\", HParameterSet.HCharShape.HSet);\n\
            with (HParameterSet.HCharShape)\n {\n  FaceNameHangul = \"바탕\";\n  Height = PointToHwpUnit(12.0);\n  Bold = 1;\n\
              TextColor = RGBColor(255, 0, 0);\n }\n HAction.Execute(\"CharShape\", HParameterSet.HCharShape.HSet);\n\
            HParameterSet.HParaShape.HSet.SetItem(\"AlignType\", HAlign(\"Center\"));\n HAction.Execute(\"ParagraphShape\", HParameterSet.HParaShape.HSet);\n\
            HAction.Run(\"MoveDown\"); HAction.Execute(\"TableMergeCell\");\n}";
        let steps = slot_steps(source).unwrap();
        let item = |key: &str, value: &str| (key.to_owned(), value.to_owned());
        assert_eq!(steps[0], Step::CharacterShape(vec![
            item("Bold", "1"), item("FaceNameHangul", "바탕"), item("Height", "1200"), item("TextColor", "255"),
        ]));
        assert_eq!(steps[1], Step::ParagraphShape(vec![item("AlignType", "3")]));
        assert_eq!(steps.len(), 4);
        // Items of one GetDefault do not stay for the next, and nobody can read the document or a file.
        let again = "function a() { HParameterSet.HCharShape.Bold = 1; HAction.GetDefault(\"CharShape\", 0); HAction.Execute(\"CharShape\", 0); }";
        assert_eq!(slot_steps(again).unwrap(), [Step::CharacterShape(Vec::new())]);
        assert!(slot_steps("function a() { if (HParameterSet.HCharShape.Bold) HAction.Run(\"MoveUp\"); }").is_err());
        assert!(slot_steps("function a() { HParameterSet.HFileOpenSave.filename = \"C:\\\\a.hwp\"; }").is_err());
        assert!(slot_steps("function a() { HAction.Run(\"FileSave\"); }").is_err());
    }

    #[test]
    fn scripts_count_and_cut_text() {
        let source = "function twice(x) { return x * 2; }\nvar words = \"가나다\";\nfunction a() {\n var out = \"\";\n\
            for (var i = 0; i < words.length; i++) out = words.substr(i, 1) + out;\n\
            InsertText(out + (words.indexOf(\"나\") == 1 ? \"!\" : \"?\") + Math.floor(+\"7.9\" / twice(1)) + words.slice(-1) + words.substring(0, 2));\n}";
        assert_eq!(slot_steps(source).unwrap(), [Step::Text("다나가!3다가나".to_owned())]);
        assert!(slot_steps("function a() { var t = \"가\"; t.eval(); }").is_err());
    }
}
