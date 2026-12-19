//! XML 서식's element tree, read from an XML Schema or from a sample XML document and kept in the
//! document as a schema again.
//!
//! The XML Schema subset read: global and local `element` (`name`, `type`, `ref`, `minOccurs`,
//! `maxOccurs`), `complexType` with `sequence`, `all`, `choice` and `group`, `simpleContent` and
//! `complexContent` extension and restriction, `attribute` and `attributeGroup` (`use`), and
//! `simpleType` restriction with `enumeration`, `pattern`, `length`, `minLength`, `maxLength`,
//! `minInclusive`, `maxInclusive`, `minExclusive`, `maxExclusive`, `totalDigits` and
//! `fractionDigits`. `import`, `include`, `any`, `list`, `union`, keys and assertions are left
//! out and told in [`Schema::notes`]. Nothing outside the file is ever loaded, and a file with a
//! DOCTYPE (and so any entity) is refused.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;

use roxmltree::{Document, Node as Xml};

const XS: &str = "http://www.w3.org/2001/XMLSchema";
const DEEPEST: usize = 16;
const MOST_NODES: usize = 2000;
pub(crate) const MOST_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ValueType {
    Text,
    Integer,
    Decimal,
    Double,
    Boolean,
    Date,
    Time,
    DateTime,
    Year,
    YearMonth,
    Uri,
}

impl ValueType {
    pub(crate) const ALL: [Self; 11] = [
        Self::Text, Self::Integer, Self::Decimal, Self::Double, Self::Boolean, Self::Date, Self::Time, Self::DateTime, Self::Year,
        Self::YearMonth, Self::Uri,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Text => "문자열",
            Self::Integer => "정수",
            Self::Decimal => "소수",
            Self::Double => "실수",
            Self::Boolean => "참/거짓",
            Self::Date => "날짜",
            Self::Time => "시각",
            Self::DateTime => "날짜와 시각",
            Self::Year => "연도",
            Self::YearMonth => "연월",
            Self::Uri => "주소(URI)",
        }
    }

    fn xs(self) -> &'static str {
        match self {
            Self::Text => "string",
            Self::Integer => "integer",
            Self::Decimal => "decimal",
            Self::Double => "double",
            Self::Boolean => "boolean",
            Self::Date => "date",
            Self::Time => "time",
            Self::DateTime => "dateTime",
            Self::Year => "gYear",
            Self::YearMonth => "gYearMonth",
            Self::Uri => "anyURI",
        }
    }

    /// The type and limits an XML Schema built-in type stands for.
    fn built_in(name: &str) -> (Self, Facets) {
        let range = |least: Option<&str>, most: Option<&str>| {
            (Self::Integer, Facets { least: least.map(|value| (value.to_owned(), true)), most: most.map(|value| (value.to_owned(), true)), ..Default::default() })
        };
        match name {
            "integer" => (Self::Integer, Facets::default()),
            "nonNegativeInteger" => range(Some("0"), None),
            "positiveInteger" => range(Some("1"), None),
            "nonPositiveInteger" => range(None, Some("0")),
            "negativeInteger" => range(None, Some("-1")),
            "long" => range(Some("-9223372036854775808"), Some("9223372036854775807")),
            "int" => range(Some("-2147483648"), Some("2147483647")),
            "short" => range(Some("-32768"), Some("32767")),
            "byte" => range(Some("-128"), Some("127")),
            "unsignedLong" => range(Some("0"), Some("18446744073709551615")),
            "unsignedInt" => range(Some("0"), Some("4294967295")),
            "unsignedShort" => range(Some("0"), Some("65535")),
            "unsignedByte" => range(Some("0"), Some("255")),
            "decimal" => (Self::Decimal, Facets::default()),
            "double" | "float" => (Self::Double, Facets::default()),
            "boolean" => (Self::Boolean, Facets::default()),
            "date" => (Self::Date, Facets::default()),
            "time" => (Self::Time, Facets::default()),
            "dateTime" => (Self::DateTime, Facets::default()),
            "gYear" => (Self::Year, Facets::default()),
            "gYearMonth" => (Self::YearMonth, Facets::default()),
            "anyURI" => (Self::Uri, Facets::default()),
            _ => (Self::Text, Facets::default()),
        }
    }
}

/// The limits on a value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Facets {
    pub(crate) choices: Vec<String>,
    pub(crate) patterns: Vec<String>,
    pub(crate) min_length: Option<usize>,
    pub(crate) max_length: Option<usize>,
    /// The bound, and whether the bound itself is allowed.
    pub(crate) least: Option<(String, bool)>,
    pub(crate) most: Option<(String, bool)>,
    pub(crate) total_digits: Option<usize>,
    pub(crate) fraction_digits: Option<usize>,
}

/// An element, or an attribute when its name starts with `@`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Node {
    pub(crate) name: String,
    /// The schema's documentation, shown as the field's label.
    pub(crate) label: String,
    pub(crate) min: u32,
    /// `None` is unbounded.
    pub(crate) max: Option<u32>,
    /// The type of its own text; `None` for an element that only holds elements.
    pub(crate) value: Option<ValueType>,
    pub(crate) facets: Facets,
    pub(crate) children: Vec<Node>,
    /// The `choice` among its parent's children it belongs to, and whether one must be there.
    pub(crate) choice: Option<(u32, bool)>,
}

impl Node {
    pub(crate) fn leaf(name: &str, value: ValueType) -> Self {
        Self {
            name: name.to_owned(), label: String::new(), min: 1, max: Some(1), value: Some(value), facets: Facets::default(),
            children: Vec::new(), choice: None,
        }
    }

    pub(crate) fn group(name: &str, children: Vec<Node>) -> Self {
        Self { value: None, children, ..Self::leaf(name, ValueType::Text) }
    }

    pub(crate) fn repeats(&self) -> bool {
        self.max != Some(1)
    }

    /// Whether the node holds elements, so it is a 필드 그룹.
    pub(crate) fn is_group(&self) -> bool {
        self.value.is_none() || self.children.iter().any(|child| !child.name.starts_with('@'))
    }

    pub(crate) fn title(&self) -> &str {
        if self.label.is_empty() { self.name.trim_start_matches('@') } else { &self.label }
    }

    /// `정수, 필수, 여러 번` and the like.
    pub(crate) fn kind_text(&self) -> String {
        let mut parts = vec![self.value.map_or("그룹", ValueType::label)];
        if !self.facets.choices.is_empty() {
            parts.push("목록");
        }
        parts.push(if self.min > 0 { "필수" } else { "선택" });
        if self.repeats() {
            parts.push("여러 번");
        }
        parts.join(", ")
    }
}

/// The child indexes that lead from the root to a node.
pub(crate) type Path = Vec<usize>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Schema {
    pub(crate) namespace: String,
    /// Whether the elements below the root are in the namespace too.
    pub(crate) qualified: bool,
    pub(crate) root: Node,
    /// What of the schema is not checked.
    pub(crate) notes: Vec<String>,
}

pub(crate) fn valid_name(name: &str) -> bool {
    let mut letters = name.chars();
    letters.next().is_some_and(|first| first.is_alphabetic() || first == '_')
        && letters.all(|letter| letter.is_alphanumeric() || matches!(letter, '_' | '-' | '.'))
        && name.chars().count() <= 64
}

/// The text of an XML file in UTF-8 or UTF-16.
pub(crate) fn decode(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MOST_BYTES {
        return Err("XML 파일이 너무 큽니다.".to_owned());
    }
    let wide = |little: bool| {
        let units: Vec<u16> = bytes[2..].chunks_exact(2)
            .map(|pair| if little { u16::from_le_bytes([pair[0], pair[1]]) } else { u16::from_be_bytes([pair[0], pair[1]]) }).collect();
        String::from_utf16(&units).map_err(|_| "XML 파일의 글자를 읽을 수 없습니다.".to_owned())
    };
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return wide(true);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return wide(false);
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Ok(text.to_owned());
    }
    // An EUC-KR declaration.
    crate::text_import::decode(bytes, 0).map(|(text, _)| text).ok_or_else(|| "XML 파일의 글자를 읽을 수 없습니다.".to_owned())
}

/// Parses XML with no DOCTYPE, so no entity is ever declared or loaded.
pub(crate) fn parse(text: &str) -> Result<Document<'_>, String> {
    Document::parse(text).map_err(|error| match error {
        roxmltree::Error::DtdDetected => "DOCTYPE이 있는 XML은 안전을 위해 열지 않습니다.".to_owned(),
        other => format!("XML 문법이 맞지 않습니다. ({other})"),
    })
}

/// Whether `text` is an XML Schema rather than a sample document.
pub(crate) fn is_schema(text: &str) -> bool {
    parse(text).is_ok_and(|document| document.root_element().has_tag_name((XS, "schema")))
}

struct Loader<'a, 'input> {
    elements: HashMap<&'a str, Xml<'a, 'input>>,
    types: HashMap<&'a str, Xml<'a, 'input>>,
    groups: HashMap<&'a str, Xml<'a, 'input>>,
    attributes: HashMap<&'a str, Xml<'a, 'input>>,
    attribute_groups: HashMap<&'a str, Xml<'a, 'input>>,
    notes: BTreeSet<String>,
    count: usize,
    choices: u32,
}

fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn parts<'a, 'input: 'a>(node: Xml<'a, 'input>) -> impl Iterator<Item = Xml<'a, 'input>> {
    node.children().filter(|child| child.is_element() && child.tag_name().namespace() == Some(XS))
}

fn documentation(node: Xml<'_, '_>) -> String {
    let text = parts(node).find(|child| child.tag_name().name() == "annotation")
        .and_then(|note| parts(note).find(|child| child.tag_name().name() == "documentation"))
        .and_then(|text| text.text()).unwrap_or_default();
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect()
}

fn occurs(node: Xml<'_, '_>) -> (u32, Option<u32>) {
    let min = node.attribute("minOccurs").and_then(|count| count.parse().ok()).unwrap_or(1);
    let max = match node.attribute("maxOccurs") {
        Some("unbounded") => None,
        Some(count) => Some(count.parse().unwrap_or(1)),
        None => Some(1),
    };
    (min, max)
}

impl<'a, 'input> Loader<'a, 'input> {
    fn note(&mut self, text: &str) {
        self.notes.insert(text.to_owned());
    }

    /// Gives `out` the type `name` names where `node` stands.
    fn named_type(&mut self, node: Xml<'a, 'input>, name: &str, out: &mut Node, depth: usize) -> Result<(), String> {
        let prefix = name.split_once(':').map(|(prefix, _)| prefix);
        if node.lookup_namespace_uri(prefix) == Some(XS) {
            let (value, facets) = ValueType::built_in(local(name));
            (out.value, out.facets) = (Some(value), facets);
            return Ok(());
        }
        match self.types.get(local(name)).copied() {
            Some(found) => self.type_body(found, out, depth + 1),
            None => {
                self.note(&format!("{} 종류를 찾지 못해 문자열로 다룹니다.", local(name)));
                out.value = Some(ValueType::Text);
                Ok(())
            }
        }
    }

    /// A `simpleType` or `complexType`.
    fn type_body(&mut self, node: Xml<'a, 'input>, out: &mut Node, depth: usize) -> Result<(), String> {
        if depth > DEEPEST {
            self.note("자기를 다시 품는 종류는 정한 깊이까지만 폅니다.");
            return Ok(());
        }
        if node.tag_name().name() == "simpleType" {
            return self.simple(node, out, depth);
        }
        for part in parts(node) {
            match part.tag_name().name() {
                "simpleContent" | "complexContent" => {
                    for inner in parts(part) {
                        if matches!(inner.tag_name().name(), "extension" | "restriction") {
                            if let Some(base) = inner.attribute("base") {
                                let restricts = inner.tag_name().name() == "restriction" && part.tag_name().name() == "complexContent";
                                if !restricts {
                                    self.named_type(inner, base, out, depth)?;
                                }
                            }
                            if part.tag_name().name() == "simpleContent" {
                                self.facets(inner, &mut out.facets);
                            }
                            self.content(inner, out, depth)?;
                        }
                    }
                }
                _ => {}
            }
        }
        if node.attribute("mixed") == Some("true") {
            self.note("글과 요소가 섞인 내용은 요소만 다룹니다.");
        }
        self.content(node, out, depth)
    }

    /// The particles and attributes directly in a type or an extension.
    fn content(&mut self, node: Xml<'a, 'input>, out: &mut Node, depth: usize) -> Result<(), String> {
        for part in parts(node) {
            match part.tag_name().name() {
                "sequence" | "all" | "choice" | "group" => self.particle(part, (1, Some(1)), None, out, depth)?,
                "attribute" => self.attribute(part, out, depth)?,
                "attributeGroup" => {
                    let found = part.attribute("ref").and_then(|name| self.attribute_groups.get(local(name)).copied());
                    if let Some(found) = found.filter(|_| depth < DEEPEST) {
                        self.content(found, out, depth + 1)?;
                    }
                }
                "anyAttribute" => self.note("정하지 않은 속성(anyAttribute)은 검사하지 않습니다."),
                _ => {}
            }
        }
        Ok(())
    }

    fn particle(
        &mut self, node: Xml<'a, 'input>, around: (u32, Option<u32>), choice: Option<(u32, bool)>, out: &mut Node, depth: usize,
    ) -> Result<(), String> {
        if depth > DEEPEST {
            return Ok(());
        }
        let (min, max) = occurs(node);
        let min = min.min(around.0);
        let max = if max == Some(1) { around.1 } else { max };
        let choice = if node.tag_name().name() == "choice" {
            self.choices += 1;
            Some((self.choices, min > 0))
        } else {
            choice
        };
        if node.tag_name().name() == "group" {
            if let Some(found) = node.attribute("ref").and_then(|name| self.groups.get(local(name)).copied()) {
                for part in parts(found).filter(|part| matches!(part.tag_name().name(), "sequence" | "all" | "choice")) {
                    self.particle(part, (min, max), choice, out, depth + 1)?;
                }
            }
            return Ok(());
        }
        for part in parts(node) {
            match part.tag_name().name() {
                "element" => {
                    let mut child = self.element(part, depth + 1)?;
                    child.min = if choice.is_some() { 0 } else { child.min.min(min) };
                    if max != Some(1) {
                        child.max = max;
                    }
                    child.choice = choice;
                    // The same element named twice in a sequence is one that comes again.
                    if let Some(same) = out.children.iter_mut().find(|same| same.name == child.name) {
                        same.max = None;
                    } else if child.max != Some(0) {
                        out.children.push(child);
                    }
                }
                "sequence" | "choice" | "group" | "all" => self.particle(part, (if choice.is_some() { 0 } else { min }, max), choice, out, depth + 1)?,
                "any" => self.note("정하지 않은 요소(any)는 검사하지 않습니다."),
                _ => {}
            }
        }
        Ok(())
    }

    fn attribute(&mut self, node: Xml<'a, 'input>, out: &mut Node, depth: usize) -> Result<(), String> {
        let declared = node.attribute("ref").and_then(|name| self.attributes.get(local(name)).copied()).unwrap_or(node);
        let Some(name) = declared.attribute("name").or_else(|| node.attribute("ref").map(local)) else { return Ok(()) };
        if node.attribute("use") == Some("prohibited") {
            return Ok(());
        }
        let mut found = Node::leaf(&format!("@{name}"), ValueType::Text);
        found.label = documentation(declared);
        found.min = u32::from(node.attribute("use") == Some("required"));
        if let Some(kind) = declared.attribute("type") {
            self.named_type(declared, kind, &mut found, depth)?;
        } else if let Some(kind) = parts(declared).find(|part| part.tag_name().name() == "simpleType") {
            self.simple(kind, &mut found, depth)?;
        }
        if !out.children.iter().any(|same| same.name == found.name) {
            let at = out.children.iter().take_while(|child| child.name.starts_with('@')).count();
            out.children.insert(at, found);
        }
        Ok(())
    }

    fn simple(&mut self, node: Xml<'a, 'input>, out: &mut Node, depth: usize) -> Result<(), String> {
        out.value = Some(ValueType::Text);
        if depth > DEEPEST {
            return Ok(());
        }
        for part in parts(node) {
            match part.tag_name().name() {
                "restriction" => {
                    if let Some(base) = part.attribute("base") {
                        self.named_type(part, base, out, depth)?;
                    } else if let Some(inner) = parts(part).find(|inner| inner.tag_name().name() == "simpleType") {
                        self.simple(inner, out, depth + 1)?;
                    }
                    self.facets(part, &mut out.facets);
                }
                "list" | "union" => self.note("목록(list)과 합집합(union) 종류는 문자열로 다룹니다."),
                _ => {}
            }
        }
        Ok(())
    }

    fn facets(&mut self, node: Xml<'a, 'input>, out: &mut Facets) {
        let mut choices = Vec::new();
        let mut patterns = Vec::new();
        for part in parts(node) {
            let Some(value) = part.attribute("value") else { continue };
            let count = value.trim().parse::<usize>().ok();
            match part.tag_name().name() {
                "enumeration" => choices.push(value.to_owned()),
                "pattern" => patterns.push(value.to_owned()),
                "length" => (out.min_length, out.max_length) = (count, count),
                "minLength" => out.min_length = count,
                "maxLength" => out.max_length = count,
                "minInclusive" => out.least = Some((value.to_owned(), true)),
                "maxInclusive" => out.most = Some((value.to_owned(), true)),
                "minExclusive" => out.least = Some((value.to_owned(), false)),
                "maxExclusive" => out.most = Some((value.to_owned(), false)),
                "totalDigits" => out.total_digits = count,
                "fractionDigits" => out.fraction_digits = count,
                _ => {}
            }
        }
        if !choices.is_empty() {
            out.choices = choices;
        }
        // Patterns of one restriction are alternatives.
        if !patterns.is_empty() {
            out.patterns.push(if patterns.len() == 1 { patterns.remove(0) } else { patterns.iter().map(|one| format!("({one})")).collect::<Vec<_>>().join("|") });
        }
    }

    fn element(&mut self, node: Xml<'a, 'input>, depth: usize) -> Result<Node, String> {
        self.count += 1;
        if self.count > MOST_NODES {
            return Err("요소가 너무 많은 스키마입니다.".to_owned());
        }
        let declared = node.attribute("ref").and_then(|name| self.elements.get(local(name)).copied()).unwrap_or(node);
        let name = declared.attribute("name").or_else(|| node.attribute("ref").map(local)).ok_or("이름 없는 요소가 있습니다.")?;
        let mut out = Node::group(name, Vec::new());
        out.label = documentation(declared);
        (out.min, out.max) = occurs(node);
        if depth > DEEPEST {
            self.note("자기를 다시 품는 요소는 정한 깊이까지만 폅니다.");
        } else if let Some(kind) = declared.attribute("type") {
            self.named_type(declared, kind, &mut out, depth)?;
        } else if let Some(kind) = parts(declared).find(|part| matches!(part.tag_name().name(), "simpleType" | "complexType")) {
            self.type_body(kind, &mut out, depth)?;
        }
        if out.value.is_none() && out.children.iter().all(|child| child.name.starts_with('@')) {
            out.value = Some(ValueType::Text);
        }
        Ok(out)
    }
}

/// Guesses the type of every value in `values`.
fn guess(values: &[&str]) -> ValueType {
    let all = |kind: ValueType| values.iter().all(|value| check_type(kind, value).is_ok());
    let plain_number = |value: &&str| {
        let digits = value.trim_start_matches(['-', '+']);
        // 010 is a code, not a number.
        digits == "0" || !digits.starts_with('0') || digits.starts_with("0.")
    };
    if values.iter().all(|value| value.is_empty()) {
        return ValueType::Text;
    }
    if values.iter().all(plain_number) {
        for kind in [ValueType::Integer, ValueType::Decimal] {
            if all(kind) {
                return kind;
            }
        }
    }
    if values.iter().all(|value| matches!(*value, "true" | "false")) {
        return ValueType::Boolean;
    }
    [ValueType::Date, ValueType::DateTime, ValueType::Time].into_iter().find(|kind| all(*kind)).unwrap_or(ValueType::Text)
}

/// One node for every element at the same place of the sample.
fn from_elements(found: &[Xml<'_, '_>], depth: usize, count: &mut usize) -> Result<Node, String> {
    *count += 1;
    if depth > DEEPEST || *count > MOST_NODES {
        return Err("요소가 너무 많거나 깊은 XML입니다.".to_owned());
    }
    let mut out = Node::group(found[0].tag_name().name(), Vec::new());
    let mut attributes: Vec<String> = Vec::new();
    for attribute in found.iter().flat_map(|node| node.attributes()) {
        if attribute.namespace().is_none() && !attributes.iter().any(|name| name == attribute.name()) {
            attributes.push(attribute.name().to_owned());
        }
    }
    for name in attributes {
        let values: Vec<&str> = found.iter().filter_map(|node| node.attribute(name.as_str())).collect();
        let mut child = Node::leaf(&format!("@{name}"), guess(&values));
        child.min = u32::from(values.len() == found.len());
        out.children.push(child);
    }
    let mut names: Vec<&str> = Vec::new();
    for child in found.iter().flat_map(|node| node.children()).filter(Xml::is_element) {
        if !names.contains(&child.tag_name().name()) {
            names.push(child.tag_name().name());
        }
    }
    if names.is_empty() {
        let values: Vec<&str> = found.iter().map(|node| node.text().unwrap_or_default().trim()).collect();
        out.value = Some(guess(&values));
    }
    for name in names {
        let sets: Vec<Vec<Xml<'_, '_>>> = found.iter()
            .map(|node| node.children().filter(|child| child.is_element() && child.tag_name().name() == name).collect()).collect();
        let all: Vec<Xml<'_, '_>> = sets.iter().flatten().copied().collect();
        let mut child = from_elements(&all, depth + 1, count)?;
        child.min = u32::from(sets.iter().all(|set| !set.is_empty()));
        child.max = if sets.iter().any(|set| set.len() > 1) { None } else { Some(1) };
        out.children.push(child);
    }
    Ok(out)
}

impl Schema {
    /// Reads an XML Schema.
    pub(crate) fn from_xsd(text: &str) -> Result<Self, String> {
        let document = parse(text)?;
        let top = document.root_element();
        if !top.has_tag_name((XS, "schema")) {
            return Err("XML 스키마(xs:schema)가 아닙니다.".to_owned());
        }
        let mut loader = Loader {
            elements: HashMap::new(), types: HashMap::new(), groups: HashMap::new(), attributes: HashMap::new(), attribute_groups: HashMap::new(),
            notes: BTreeSet::new(), count: 0, choices: 0,
        };
        let mut first = Vec::new();
        for part in parts(top) {
            let name = part.attribute("name");
            match (part.tag_name().name(), name) {
                ("element", Some(name)) => {
                    loader.elements.insert(name, part);
                    first.push(part);
                }
                ("simpleType" | "complexType", Some(name)) => {
                    loader.types.insert(name, part);
                }
                ("group", Some(name)) => {
                    loader.groups.insert(name, part);
                }
                ("attribute", Some(name)) => {
                    loader.attributes.insert(name, part);
                }
                ("attributeGroup", Some(name)) => {
                    loader.attribute_groups.insert(name, part);
                }
                ("import" | "include" | "redefine", _) => loader.note("다른 스키마 파일(import, include)은 불러오지 않습니다."),
                _ => {}
            }
        }
        // The document element is the first one no other element refers to.
        let referred: BTreeSet<&str> = top.descendants().filter(|node| node.has_tag_name((XS, "element")))
            .filter_map(|node| node.attribute("ref")).map(local).collect();
        let root = first.iter().find(|node| node.attribute("name").is_some_and(|name| !referred.contains(name))).or(first.first()).copied()
            .ok_or("스키마에 요소가 없습니다.")?;
        let mut root = loader.element(root, 0)?;
        (root.min, root.max) = (1, Some(1));
        Ok(Self {
            namespace: top.attribute("targetNamespace").unwrap_or_default().to_owned(),
            qualified: top.attribute("elementFormDefault") == Some("qualified"),
            root,
            notes: loader.notes.into_iter().collect(),
        })
    }

    /// Works a schema out from a sample document.
    pub(crate) fn from_sample(text: &str) -> Result<Self, String> {
        let document = parse(text)?;
        let top = document.root_element();
        let root = from_elements(&[top], 0, &mut 0)?;
        let namespace = top.tag_name().namespace().unwrap_or_default().to_owned();
        let qualified = top.descendants().filter(Xml::is_element).all(|node| node.tag_name().namespace().unwrap_or_default() == namespace);
        Ok(Self { namespace, qualified, root, notes: Vec::new() })
    }

    pub(crate) fn node(&self, path: &[usize]) -> Option<&Node> {
        path.iter().try_fold(&self.root, |node, index| node.children.get(*index))
    }

    pub(crate) fn node_mut(&mut self, path: &[usize]) -> Option<&mut Node> {
        path.iter().try_fold(&mut self.root, |node, index| node.children.get_mut(*index))
    }

    /// Every node with its path, parents first.
    pub(crate) fn nodes(&self) -> Vec<(Path, &Node)> {
        fn visit<'a>(node: &'a Node, path: &mut Path, out: &mut Vec<(Path, &'a Node)>) {
            out.push((path.clone(), node));
            for (index, child) in node.children.iter().enumerate() {
                path.push(index);
                visit(child, path, out);
                path.pop();
            }
        }
        let mut out = Vec::new();
        visit(&self.root, &mut Vec::new(), &mut out);
        out
    }

    /// The names from the root to a node.
    fn names(&self, path: &[usize]) -> Vec<&str> {
        let mut node = &self.root;
        let mut names = vec![node.name.as_str()];
        for index in path {
            let Some(child) = node.children.get(*index) else { break };
            names.push(&child.name);
            node = child;
        }
        names
    }

    /// The 필드 이름 of a value: its name alone as Hangul writes it, or with as many of its
    /// parents' names as tell it from the others.
    pub(crate) fn field_name(&self, path: &[usize]) -> String {
        let own = self.names(path);
        let others: Vec<Vec<&str>> = self.nodes().into_iter().filter(|(other, node)| node.value.is_some() && other.as_slice() != path)
            .map(|(other, _)| self.names(&other)).collect();
        (1..=own.len()).find(|count| others.iter().all(|other| !other.ends_with(&own[own.len() - count..])))
            .map_or_else(|| format!("/{}", own.join("/")), |count| own[own.len() - count..].join("/"))
    }

    /// The value a 필드 이름 names.
    pub(crate) fn resolve(&self, name: &str) -> Option<Path> {
        let parts: Vec<&str> = name.trim().split('/').collect();
        let (whole, parts) = if parts.first() == Some(&"") { (true, &parts[1..]) } else { (false, parts.as_slice()) };
        if parts.is_empty() || parts.contains(&"") {
            return None;
        }
        let mut found = self.nodes().into_iter().filter(|(_, node)| node.value.is_some()).map(|(path, _)| path).filter(|path| {
            let names = self.names(path);
            if whole { names == parts } else { names.ends_with(parts) }
        });
        let first = found.next()?;
        // An exact path wins over longer ones that end the same.
        match found.next() {
            None => Some(first),
            Some(_) => self.nodes().into_iter().map(|(path, _)| path).find(|path| self.names(path) == parts),
        }
    }

    /// The schema as XML Schema text.
    pub(crate) fn to_xsd(&self) -> String {
        let mut named = Vec::new();
        let mut body = String::new();
        write_element(&self.root, true, &mut body, &mut named);
        let namespace = escape(&self.namespace);
        let mut out = format!("<?xml version=\"1.0\" encoding=\"UTF-16\"?>\n<xs:schema xmlns:xs=\"{XS}\"");
        if !namespace.is_empty() {
            let _ = write!(out, " targetNamespace=\"{namespace}\"");
        }
        if self.qualified {
            out.push_str(" elementFormDefault=\"qualified\"");
        }
        // Simple types kept apart for elements with both limits and attributes; in no namespace's
        // prefix, so they are found by their own names.
        if !namespace.is_empty() {
            let _ = write!(out, " xmlns=\"{namespace}\"");
        }
        let _ = writeln!(out, ">\n{body}{}</xs:schema>", named.concat());
        out
    }

    /// The element mapping Hangul keeps beside the schema: every element's name and its place in
    /// [`Self::to_xsd`].
    pub(crate) fn to_mapping(&self) -> String {
        fn visit(node: &Node, place: &str, out: &mut String) {
            let _ = write!(out, "<XMLELEMENT Name=\"{}\" SchemaXPath=\"{}\"", escape(&node.name), escape(place));
            let elements: Vec<&Node> = node.children.iter().filter(|child| !child.name.starts_with('@')).collect();
            if elements.is_empty() {
                out.push_str("/>");
                return;
            }
            out.push('>');
            let inner = format!("{place}/xs:complexType[position()=1]/xs:sequence[position()=1]");
            let (mut plain, mut choices, mut in_choice) = (0, 0, 0);
            let mut last = None;
            for child in elements {
                let place = match child.choice {
                    None => {
                        plain += 1;
                        format!("{inner}/xs:element[position()={plain}]")
                    }
                    Some((id, _)) => {
                        if last != Some(id) {
                            choices += 1;
                            in_choice = 0;
                        }
                        in_choice += 1;
                        format!("{inner}/xs:choice[position()={choices}]/xs:element[position()={in_choice}]")
                    }
                };
                last = child.choice.map(|(id, _)| id);
                visit(child, &place, out);
            }
            out.push_str("</XMLELEMENT>");
        }
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-16\"?>\n");
        visit(&self.root, "/xs:schema/xs:element[position()=1]", &mut out);
        out
    }
}

pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ if letter.is_control() && !matches!(letter, '\n' | '\t') => {}
            _ => out.push(letter),
        }
    }
    out
}

fn write_restriction(value: ValueType, facets: &Facets) -> String {
    let mut out = format!("<xs:restriction base=\"xs:{}\">", value.xs());
    let mut facet = |name: &str, value: &str| {
        let _ = write!(out, "<xs:{name} value=\"{}\"/>", escape(value));
    };
    for choice in &facets.choices {
        facet("enumeration", choice);
    }
    // Patterns that must all hold become one restriction inside another; a single one is written
    // as it is. More than one only comes from a schema that restricts a restricted type.
    if let Some(pattern) = facets.patterns.last() {
        facet("pattern", pattern);
    }
    for (name, count) in [
        ("minLength", facets.min_length), ("maxLength", facets.max_length), ("totalDigits", facets.total_digits),
        ("fractionDigits", facets.fraction_digits),
    ] {
        if let Some(count) = count {
            facet(name, &count.to_string());
        }
    }
    if let Some((bound, with)) = &facets.least {
        facet(if *with { "minInclusive" } else { "minExclusive" }, bound);
    }
    if let Some((bound, with)) = &facets.most {
        facet(if *with { "maxInclusive" } else { "maxExclusive" }, bound);
    }
    out.push_str("</xs:restriction>");
    // The other patterns go around it, each in a type of its own.
    for pattern in facets.patterns.iter().rev().skip(1) {
        out = format!("<xs:restriction><xs:simpleType>{out}</xs:simpleType><xs:pattern value=\"{}\"/></xs:restriction>", escape(pattern));
    }
    out
}

fn write_label(node: &Node) -> String {
    if node.label.is_empty() {
        return String::new();
    }
    format!("<xs:annotation><xs:documentation>{}</xs:documentation></xs:annotation>", escape(&node.label))
}

/// An element or attribute declaration. `named` collects the simple types that need a name.
fn write_element(node: &Node, top: bool, out: &mut String, named: &mut Vec<String>) {
    let attribute = node.name.strip_prefix('@');
    let tag = if attribute.is_some() { "attribute" } else { "element" };
    let _ = write!(out, "<xs:{tag} name=\"{}\"", escape(attribute.unwrap_or(&node.name)));
    if attribute.is_some() {
        if node.min > 0 {
            out.push_str(" use=\"required\"");
        }
    } else if !top {
        // Members of a choice are read back as optional through the choice itself.
        if node.min != 1 && node.choice.is_none() {
            let _ = write!(out, " minOccurs=\"{}\"", node.min);
        }
        match node.max {
            Some(1) => {}
            Some(max) => {
                let _ = write!(out, " maxOccurs=\"{max}\"");
            }
            None => out.push_str(" maxOccurs=\"unbounded\""),
        }
    }
    let label = write_label(node);
    let plain = node.facets == Facets::default();
    let (attributes, elements): (Vec<&Node>, Vec<&Node>) = node.children.iter().partition(|child| child.name.starts_with('@'));
    if let Some(value) = node.value.filter(|_| elements.is_empty()) {
        if attributes.is_empty() && plain {
            let _ = write!(out, " type=\"xs:{}\"", value.xs());
            if label.is_empty() {
                out.push_str("/>\n");
            } else {
                let _ = writeln!(out, ">{label}</xs:{tag}>");
            }
            return;
        }
        let _ = write!(out, ">{label}");
        if attributes.is_empty() {
            let _ = write!(out, "<xs:simpleType>{}</xs:simpleType>", write_restriction(value, &node.facets));
        } else {
            let base = if plain {
                format!("xs:{}", value.xs())
            } else {
                let name = format!("Value{}", named.len() + 1);
                let body = format!("<xs:simpleType name=\"{name}\">{}</xs:simpleType>\n", write_restriction(value, &node.facets));
                named.push(body);
                name
            };
            let _ = write!(out, "<xs:complexType><xs:simpleContent><xs:extension base=\"{base}\">");
            for child in attributes {
                write_element(child, false, out, named);
            }
            out.push_str("</xs:extension></xs:simpleContent></xs:complexType>");
        }
        let _ = writeln!(out, "</xs:{tag}>");
        return;
    }
    let _ = writeln!(out, ">{label}<xs:complexType><xs:sequence>");
    let mut open = None;
    for child in elements {
        let id = child.choice.map(|(id, _)| id);
        if open != id {
            if open.is_some() {
                out.push_str("</xs:choice>\n");
            }
            if let Some((_, required)) = child.choice {
                out.push_str(if required { "<xs:choice>\n" } else { "<xs:choice minOccurs=\"0\">\n" });
            }
            open = id;
        }
        write_element(child, false, out, named);
    }
    if open.is_some() {
        out.push_str("</xs:choice>\n");
    }
    out.push_str("</xs:sequence>");
    for child in attributes {
        write_element(child, false, out, named);
    }
    let _ = writeln!(out, "</xs:complexType></xs:{tag}>");
}

/// A number's sign, whole part and fraction without needless zeros.
fn decimal(text: &str) -> Option<(bool, &str, &str)> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    if (whole.is_empty() && fraction.is_empty()) || !whole.bytes().chain(fraction.bytes()).all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let (whole, fraction) = (whole.trim_start_matches('0'), fraction.trim_end_matches('0'));
    Some((negative && !(whole.is_empty() && fraction.is_empty()), whole, fraction))
}

fn compare_decimal(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    let ((a_negative, a_whole, a_fraction), (b_negative, b_whole, b_fraction)) = (decimal(a)?, decimal(b)?);
    let size = a_whole.len().cmp(&b_whole.len()).then_with(|| a_whole.cmp(b_whole)).then_with(|| a_fraction.cmp(b_fraction));
    Some(match (a_negative, b_negative) {
        (false, false) => size,
        (true, true) => size.reverse(),
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
    })
}

/// The value without its time zone, if that is well formed.
fn without_zone(text: &str) -> Option<&str> {
    if let Some(rest) = text.strip_suffix('Z') {
        return Some(rest);
    }
    let at = text.len().checked_sub(6).filter(|at| text.is_char_boundary(*at));
    match at.map(|at| text.split_at(at)) {
        Some((rest, zone)) if matches!(zone.as_bytes(), [b'+' | b'-', a, b, b':', c, d] if [a, b, c, d].iter().all(|digit| digit.is_ascii_digit())) && rest.len() >= 4 => Some(rest),
        _ => Some(text),
    }
}

fn date(text: &str) -> bool {
    let numbers: Vec<&str> = text.split('-').collect();
    let [year, month, day] = numbers.as_slice() else { return false };
    let number = |text: &str, length: usize| {
        (text.len() >= length && (length == 4 || text.len() == length) && text.bytes().all(|digit| digit.is_ascii_digit())).then(|| text.parse::<u32>().ok()).flatten()
    };
    let (Some(year), Some(month), Some(day)) = (number(year, 4), number(month, 2), number(day, 2)) else { return false };
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return false,
    };
    (1..=days).contains(&day)
}

fn time(text: &str) -> bool {
    let numbers: Vec<&str> = text.split(':').collect();
    let [hour, minute, second] = numbers.as_slice() else { return false };
    let (second, fraction) = second.split_once('.').unwrap_or((*second, "0"));
    let below = |text: &str, limit: u32| text.len() == 2 && text.bytes().all(|digit| digit.is_ascii_digit()) && text.parse::<u32>().is_ok_and(|value| value < limit);
    below(hour, 24) && below(minute, 60) && below(second, 60) && !fraction.is_empty() && fraction.bytes().all(|digit| digit.is_ascii_digit())
}

fn check_type(kind: ValueType, value: &str) -> Result<(), &'static str> {
    let right = match kind {
        ValueType::Text => true,
        ValueType::Integer => !value.contains('.') && decimal(value).is_some(),
        ValueType::Decimal => decimal(value).is_some(),
        ValueType::Double => matches!(value, "INF" | "-INF" | "NaN") || (value.parse::<f64>().is_ok() && !value.contains(|letter: char| letter.is_alphabetic() && !matches!(letter, 'e' | 'E'))),
        ValueType::Boolean => matches!(value, "true" | "false" | "1" | "0"),
        ValueType::Date => without_zone(value).is_some_and(date),
        ValueType::Time => without_zone(value).is_some_and(time),
        ValueType::DateTime => without_zone(value).and_then(|value| value.split_once('T')).is_some_and(|(day, hour)| date(day) && time(hour)),
        ValueType::Year => without_zone(value).is_some_and(|value| value.len() == 4 && value.bytes().all(|digit| digit.is_ascii_digit())),
        ValueType::YearMonth => without_zone(value).is_some_and(|value| date(&format!("{value}-01"))),
        ValueType::Uri => !value.contains([' ', '<', '>', '"']),
    };
    right.then_some(()).ok_or(match kind {
        ValueType::Text => "글자가 아닙니다.",
        ValueType::Integer => "정수가 아닙니다.",
        ValueType::Decimal | ValueType::Double => "수가 아닙니다.",
        ValueType::Boolean => "참/거짓 값(true, false)이 아닙니다.",
        ValueType::Date => "날짜(2026-12-31 꼴)가 아닙니다.",
        ValueType::Time => "시각(13:20:00 꼴)이 아닙니다.",
        ValueType::DateTime => "날짜와 시각(2026-12-31T13:20:00 꼴)이 아닙니다.",
        ValueType::Year => "연도(네 자리 수)가 아닙니다.",
        ValueType::YearMonth => "연월(2026-12 꼴)이 아닙니다.",
        ValueType::Uri => "주소로 쓸 수 없는 글자가 있습니다.",
    })
}

/// A value as it is checked and written: types other than text ignore spaces around them.
pub(crate) fn normal(kind: ValueType, value: &str) -> &str {
    if kind == ValueType::Text { value } else { value.trim() }
}

/// What is wrong with a value that is not empty.
pub(crate) fn check_value(kind: ValueType, facets: &Facets, value: &str) -> Vec<String> {
    use std::cmp::Ordering;
    let value = normal(kind, value);
    if let Err(problem) = check_type(kind, value) {
        return vec![problem.to_owned()];
    }
    let mut problems = Vec::new();
    if !facets.choices.is_empty() && !facets.choices.iter().any(|choice| choice == value) {
        let mut shown = facets.choices.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
        if facets.choices.len() > 8 {
            shown.push_str(" …");
        }
        problems.push(format!("정한 값이 아닙니다. ({shown})"));
    }
    for pattern in &facets.patterns {
        match crate::xml_pattern::matches(pattern, value) {
            Some(true) => {}
            Some(false) => problems.push(format!("정한 꼴({pattern})과 다릅니다.")),
            None => problems.push(format!("스키마의 정규식({pattern})을 읽을 수 없어 검사하지 못했습니다.")),
        }
    }
    let length = value.chars().count();
    if let Some(least) = facets.min_length.filter(|least| length < *least) {
        problems.push(format!("{least}글자 이상이어야 합니다. (지금 {length}글자)"));
    }
    if let Some(most) = facets.max_length.filter(|most| length > *most) {
        problems.push(format!("{most}글자를 넘을 수 없습니다. (지금 {length}글자)"));
    }
    let compare = |bound: &str| match kind {
        ValueType::Integer | ValueType::Decimal => compare_decimal(value, bound.trim()),
        ValueType::Double => value.parse::<f64>().ok()?.partial_cmp(&bound.trim().parse::<f64>().ok()?),
        ValueType::Date | ValueType::Time | ValueType::DateTime | ValueType::Year | ValueType::YearMonth => {
            Some(without_zone(value)?.cmp(without_zone(bound.trim())?))
        }
        _ => None,
    };
    if let Some((bound, with)) = &facets.least {
        match compare(bound) {
            Some(Ordering::Less) => problems.push(format!("{bound}보다 작습니다.")),
            Some(Ordering::Equal) if !with => problems.push(format!("{bound}보다 커야 합니다.")),
            _ => {}
        }
    }
    if let Some((bound, with)) = &facets.most {
        match compare(bound) {
            Some(Ordering::Greater) => problems.push(format!("{bound}보다 큽니다.")),
            Some(Ordering::Equal) if !with => problems.push(format!("{bound}보다 작아야 합니다.")),
            _ => {}
        }
    }
    if let Some((_, whole, fraction)) = decimal(value).filter(|_| matches!(kind, ValueType::Integer | ValueType::Decimal)) {
        if facets.total_digits.is_some_and(|most| whole.len() + fraction.len() > most) {
            problems.push("자릿수가 너무 많습니다.".to_owned());
        }
        if facets.fraction_digits.is_some_and(|most| fraction.len() > most) {
            problems.push("소수점 아래 자릿수가 너무 많습니다.".to_owned());
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORDER: &str = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
        <xs:element name="주문"><xs:complexType><xs:sequence>
            <xs:element name="이름" type="xs:string"/>
            <xs:element name="품목" maxOccurs="unbounded"><xs:complexType><xs:sequence>
                <xs:element name="이름" type="xs:string"/>
                <xs:element name="수량" type="xs:positiveInteger"/>
            </xs:sequence><xs:attribute name="번호" use="required"/></xs:complexType></xs:element>
        </xs:sequence></xs:complexType></xs:element></xs:schema>"#;

    #[test]
    fn a_schema_is_written_and_read_back_the_same() {
        let schema = Schema::from_xsd(ORDER).unwrap();
        assert_eq!(Schema::from_xsd(&schema.to_xsd()).unwrap(), schema);
        assert_eq!(schema.field_name(&[1, 2]), "수량");
        assert_eq!(schema.resolve("품목/이름"), Some(vec![1, 1]));
        assert_eq!(schema.resolve(&schema.field_name(&[0])), Some(vec![0]));
    }

    #[test]
    fn values_are_checked_by_type_and_limit() {
        let (kind, facets) = ValueType::built_in("positiveInteger");
        assert!(check_value(kind, &facets, "12").is_empty());
        assert_eq!(check_value(kind, &facets, "0").len(), 1);
        assert!(!check_value(ValueType::Date, &Facets::default(), "2026-02-29").is_empty());
        assert!(parse("<!DOCTYPE a SYSTEM \"x\"><a/>").is_err());
    }
}
