//! XML 서식: ties a [`Schema`] to the document's 누름틀, whose 필드 이름 names the value each one
//! holds, and turns the bound fields into XML, XML into field edits, and both into a list of what
//! is wrong. Repeated values are told apart by document order: a field whose value is already
//! there starts the next repetition of the innermost 필드 that may come again.

use std::fmt::Write as _;

use jueony_editor_native::document_reading::{XmlFieldSpec, XmlFormEdit, XmlFormField, XmlFormPart, XmlFormStreams};

use crate::xml_schema::{Node, Path, Schema, check_value, escape, normal, parse};

/// The form a document carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct XmlForm {
    pub(crate) name: String,
    pub(crate) schema: Schema,
}

/// CRC-32 as gzip has it.
fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0_u32, |crc, byte| (0..8).fold(crc ^ u32::from(*byte), |crc, _| (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg())))
}

/// A length-prefixed UTF-16 string, as Hangul's XMLTemplate streams hold it.
fn wide(text: &str) -> Vec<u8> {
    let units: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut out = (units.len() as u32).to_le_bytes().to_vec();
    out.extend(units);
    out
}

fn narrow(data: &[u8]) -> Option<String> {
    let (length, rest) = data.split_first_chunk::<4>()?;
    let length = usize::try_from(u32::from_le_bytes(*length)).ok()?;
    let text = rest.get(..length)?;
    let units: Vec<u16> = text.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
    String::from_utf16(&units).ok()
}

/// Raw deflate, then the CRC-32 and the length of what it holds.
fn pack(data: &[u8]) -> Vec<u8> {
    let mut out = miniz_oxide::deflate::compress_to_vec(data, 6);
    out.extend(crc32(data).to_le_bytes());
    out.extend((data.len() as u32).to_le_bytes());
    out
}

fn unpack(data: &[u8]) -> Option<Vec<u8>> {
    let packed = data.get(..data.len().checked_sub(8)?)?;
    miniz_oxide::inflate::decompress_to_vec_with_limit(packed, 32 * 1024 * 1024).ok()
}

impl XmlForm {
    pub(crate) fn from_streams(streams: &XmlFormStreams) -> Option<Self> {
        let schema = Schema::from_xsd(&narrow(&unpack(&streams.schema)?)?).ok()?;
        let name = narrow(&streams.name).map(|name| name.trim_end_matches('\0').to_owned()).filter(|name| !name.trim().is_empty());
        Some(Self { name: name.unwrap_or_else(|| schema.root.name.clone()), schema })
    }

    pub(crate) fn to_streams(&self) -> XmlFormStreams {
        XmlFormStreams { schema: pack(&wide(&self.schema.to_xsd())), mapping: pack(&wide(&self.schema.to_mapping())), name: wide(&self.name) }
    }

    pub(crate) fn template(&self) -> XmlFormEdit {
        XmlFormEdit::SetTemplate(Some(self.to_streams()))
    }

    /// What a field bound to `path` is called, shows while empty and tells in its 메모.
    pub(crate) fn spec(&self, path: &[usize], key: u32) -> Option<XmlFieldSpec> {
        let node = self.schema.node(path)?;
        let guide = match node.facets.choices.as_slice() {
            [] => format!("{} 입력", node.title()),
            choices => choices.iter().take(6).cloned().collect::<Vec<_>>().join(" / "),
        };
        Some(XmlFieldSpec {
            key,
            name: self.schema.field_name(path),
            guide: guide.replace(['\r', '\n', '\t'], " "),
            memo: format!("XML {}: {}", node.name, node.kind_text()),
            value: String::new(),
        })
    }

    /// The renames that keep every bound field on its value after the tree changed from `before`.
    /// `moved` gives the new path of an old one; `None` unbinds it and the field keeps its name.
    pub(crate) fn renames(&self, before: &Schema, fields: &[XmlFormField], moved: impl Fn(&Path) -> Option<Path>) -> Vec<XmlFormEdit> {
        fields.iter().filter_map(|field| {
            let path = moved(&before.resolve(&field.name)?)?;
            let spec = self.spec(&path, field.key)?;
            (spec.name != field.name || spec.memo != field.memo)
                .then(|| XmlFormEdit::SetSpec { key: field.key, name: spec.name, guide: spec.guide, memo: spec.memo })
        }).collect()
    }
}

/// One element of the form's document: its place in the schema, the fields that hold its text,
/// and the elements in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) index: usize,
    /// The fields showing the value; the first one is the value itself.
    pub(crate) keys: Vec<u32>,
    pub(crate) text: String,
    pub(crate) children: Vec<Item>,
}

impl Item {
    fn empty(&self) -> bool {
        self.text.trim().is_empty() && self.children.iter().all(Item::empty)
    }

    /// Every field in the item, in document order of its parts.
    pub(crate) fn all_keys(&self) -> Vec<u32> {
        let mut keys = self.keys.clone();
        for child in &self.children {
            keys.extend(child.all_keys());
        }
        keys
    }

    fn of(&self, index: usize) -> impl Iterator<Item = &Item> {
        self.children.iter().filter(move |child| child.index == index)
    }
}

/// The document element the fields make up.
pub(crate) fn items(schema: &Schema, fields: &[XmlFormField]) -> Item {
    let mut root = Item::default();
    for field in fields {
        let Some(path) = schema.resolve(&field.name) else { continue };
        // Whether the value is already there, following the last repetition of every element.
        let mut place = Some(&root);
        for index in &path {
            place = place.and_then(|item| item.children.iter().rev().find(|child| child.index == *index));
        }
        let mut fresh = None;
        if place.is_some_and(|item| !item.keys.is_empty()) {
            fresh = (1..=path.len()).rev().find(|depth| schema.node(&path[..*depth]).is_some_and(Node::repeats));
        }
        let mut item = &mut root;
        for (depth, index) in path.iter().enumerate() {
            if fresh == Some(depth + 1) || item.children.iter().all(|child| child.index != *index) {
                item.children.push(Item { index: *index, ..Default::default() });
            }
            let Some(last) = item.children.iter().rposition(|child| child.index == *index) else { break };
            item = &mut item.children[last];
        }
        // The same single value shown in more than one place.
        if item.keys.is_empty() || item.text.trim().is_empty() {
            item.text.clone_from(&field.value);
        }
        item.keys.push(field.key);
    }
    root
}

/// The instance of the group `path` (or of a repeated value) that holds field `key`.
pub(crate) fn instance_of<'a>(schema: &Schema, root: &'a Item, key: u32, path: Option<&[usize]>) -> Option<(Path, &'a Item)> {
    let mut at = Vec::new();
    let mut item = root;
    let mut found = None;
    loop {
        let matches = match path {
            Some(path) => at.as_slice() == path,
            None => !at.is_empty() && schema.node(&at).is_some_and(Node::repeats),
        };
        if matches {
            found = Some((at.clone(), item));
        }
        let Some(next) = item.children.iter().find(|child| child.all_keys().contains(&key)) else { break };
        at.push(next.index);
        item = next;
    }
    found.filter(|(_, item)| item.all_keys().contains(&key))
}

/// Every instance of the element at `path`, in order.
pub(crate) fn instances<'a>(root: &'a Item, path: &[usize]) -> Vec<&'a Item> {
    path.iter().fold(vec![root], |items, index| items.into_iter().flat_map(|item| item.of(*index)).collect())
}

/// The bound values as an XML document.
pub(crate) fn to_xml(schema: &Schema, root: &Item) -> String {
    fn write(schema: &Schema, node: &Node, item: Option<&Item>, depth: usize, out: &mut String) {
        let blank = Item::default();
        let item = item.unwrap_or(&blank);
        let indent = "  ".repeat(depth);
        let prefix = if !schema.namespace.is_empty() && !schema.qualified && depth == 0 { "ns:" } else { "" };
        let name = format!("{prefix}{}", node.name);
        let _ = write!(out, "{indent}<{name}");
        if depth == 0 && !schema.namespace.is_empty() {
            let declared = if schema.qualified { "xmlns" } else { "xmlns:ns" };
            let _ = write!(out, " {declared}=\"{}\"", escape(&schema.namespace));
        }
        let mut body = String::new();
        for (index, child) in node.children.iter().enumerate() {
            if let Some(attribute) = child.name.strip_prefix('@') {
                let value = item.of(index).next().map_or("", |item| item.text.as_str());
                let value = child.value.map_or(value, |kind| normal(kind, value));
                if !value.is_empty() || child.min > 0 {
                    let value = escape(value).replace('\n', "&#10;").replace('\t', "&#9;");
                    let _ = write!(out, " {attribute}=\"{value}\"");
                }
                continue;
            }
            let filled: Vec<&Item> = item.of(index).filter(|item| !item.empty()).collect();
            for item in &filled {
                write(schema, child, Some(*item), depth + 1, &mut body);
            }
            // What must be there is written empty.
            for _ in filled.len()..child.min as usize {
                write(schema, child, None, depth + 1, &mut body);
            }
        }
        let text = escape(node.value.map_or("", |kind| normal(kind, &item.text)));
        if body.is_empty() && text.is_empty() {
            out.push_str("/>\n");
        } else if body.is_empty() {
            let _ = writeln!(out, ">{text}</{name}>");
        } else {
            let _ = writeln!(out, ">{text}\n{body}{indent}</{name}>");
        }
    }
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    write(schema, &schema.root, Some(root), 0, &mut out);
    out
}

/// The edits that fill a form, and how many values of the XML have no field.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Filling {
    pub(crate) edits: Vec<XmlFormEdit>,
    pub(crate) unplaced: usize,
}

struct Filler {
    edits: Vec<XmlFormEdit>,
    next: u32,
    unplaced: usize,
}

/// The item with the keys `map` gives, its values empty.
fn renewed(item: &Item, map: &[(u32, u32)]) -> Item {
    Item {
        index: item.index,
        keys: item.keys.iter().map(|key| map.iter().find(|(old, _)| old == key).map_or(*key, |(_, new)| *new)).collect(),
        text: String::new(),
        children: item.children.iter().map(|child| renewed(child, map)).collect(),
    }
}

impl Filler {
    fn fill(&mut self, node: &Node, item: &Item, source: Option<roxmltree::Node<'_, '_>>) {
        if node.value.is_some() {
            let text = source.map(|source| source.children().filter(|child| child.is_text()).filter_map(|child| child.text()).collect::<String>()).unwrap_or_default();
            let text = node.value.map_or(text.as_str(), |kind| normal(kind, &text));
            // Layout around the text of a several-line value is not part of it.
            let text = if text.contains('\n') { text.trim() } else { text };
            self.set(item, text);
        }
        for (index, child) in node.children.iter().enumerate() {
            let found: Vec<&Item> = item.of(index).collect();
            if let Some(attribute) = child.name.strip_prefix('@') {
                let value = source.and_then(|source| source.attributes().find(|given| given.name() == attribute)).map(|given| given.value().to_owned());
                match found.first() {
                    Some(item) => self.set(item, value.as_deref().unwrap_or_default()),
                    None => self.unplaced += usize::from(value.is_some_and(|value| !value.is_empty())),
                }
                continue;
            }
            let given: Vec<roxmltree::Node<'_, '_>> = source.map(|source| {
                source.children().filter(|inner| inner.is_element() && inner.tag_name().name() == child.name).collect()
            }).unwrap_or_default();
            let Some(last) = found.last() else {
                self.unplaced += given.iter().map(|node| values_in(*node)).sum::<usize>();
                continue;
            };
            let mut places: Vec<Item> = found.iter().map(|item| (*item).clone()).collect();
            if child.repeats() {
                let keys = last.all_keys();
                if given.len() > places.len() && !keys.is_empty() {
                    let copies: Vec<Vec<u32>> = (places.len()..given.len()).map(|_| keys.iter().map(|_| {
                        self.next += 1;
                        self.next
                    }).collect()).collect();
                    for copy in &copies {
                        let map: Vec<(u32, u32)> = keys.iter().copied().zip(copy.iter().copied()).collect();
                        places.push(renewed(last, &map));
                    }
                    self.edits.push(XmlFormEdit::Duplicate { keys, copies });
                }
                while places.len() > given.len().max(1) {
                    let Some(extra) = places.pop() else { break };
                    self.edits.push(XmlFormEdit::DeleteUnit { keys: extra.all_keys() });
                }
            } else {
                self.unplaced += given.iter().skip(1).map(|node| values_in(*node)).sum::<usize>();
            }
            for (place, item) in places.iter().enumerate() {
                self.fill(child, item, given.get(place).copied());
            }
        }
    }

    fn set(&mut self, item: &Item, value: &str) {
        self.unplaced += usize::from(item.keys.is_empty() && !value.is_empty());
        self.edits.extend(item.keys.iter().map(|key| XmlFormEdit::SetValue { key: *key, value: value.to_owned() }));
    }
}

/// How many values, texts and attributes, an XML element holds.
fn values_in(node: roxmltree::Node<'_, '_>) -> usize {
    node.descendants().filter(|node| node.is_element()).map(|node| {
        let text = !node.children().any(|child| child.is_element()) && node.text().is_some_and(|text| !text.trim().is_empty());
        usize::from(text) + node.attributes().count()
    }).sum()
}

/// A key no field of the document has.
pub(crate) fn free_key(fields: &[XmlFormField]) -> u32 {
    // The engine numbers its own new fields just above the highest one, so leave it room.
    fields.iter().map(|field| field.key).max().unwrap_or(0).saturating_add(1000)
}

/// Fills the bound fields from an XML document, adding and taking out repetitions to match it.
pub(crate) fn fill(schema: &Schema, fields: &[XmlFormField], xml: &str) -> Result<Filling, String> {
    let document = parse(xml)?;
    let top = document.root_element();
    if top.tag_name().name() != schema.root.name {
        return Err(format!("서식의 최상위 요소는 {}인데 XML의 최상위 요소는 {}입니다.", schema.root.name, top.tag_name().name()));
    }
    let root = items(schema, fields);
    let mut filler = Filler { edits: Vec::new(), next: free_key(fields), unplaced: 0 };
    filler.fill(&schema.root, &root, Some(top));
    Ok(Filling { edits: filler.edits, unplaced: filler.unplaced })
}

/// One line of 유효성 검사's results.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Issue {
    pub(crate) place: String,
    pub(crate) problem: String,
    /// The field to go to.
    pub(crate) key: Option<u32>,
}

/// Checks the bound values against the schema.
pub(crate) fn validate(schema: &Schema, root: &Item) -> Vec<Issue> {
    fn first_key(item: &Item) -> Option<u32> {
        item.all_keys().first().copied()
    }
    fn check(node: &Node, item: &Item, place: &str, issues: &mut Vec<Issue>) {
        if let Some(kind) = node.value.filter(|kind| !normal(*kind, &item.text).is_empty()) {
            let key = item.keys.first().copied();
            issues.extend(check_value(kind, &node.facets, &item.text).into_iter().map(|problem| Issue { place: place.to_owned(), problem, key }));
        }
        let mut choices: Vec<(u32, bool, usize, Option<u32>, Vec<&str>)> = Vec::new();
        for (index, child) in node.children.iter().enumerate() {
            let found: Vec<&Item> = item.of(index).collect();
            let filled: Vec<(usize, &Item)> = found.iter().copied().enumerate().filter(|(_, item)| !item.empty()).collect();
            let inner = format!("{place}/{}", child.name);
            let least = child.min as usize;
            if filled.len() < least {
                // Go to the first one left empty.
                let blank = found.iter().find(|item| item.empty()).or(found.last());
                let problem = match (found.is_empty(), least) {
                    (true, _) => "꼭 있어야 하는 값인데 연결한 필드가 없습니다.".to_owned(),
                    (false, 1) => "꼭 있어야 하는 값이 비었습니다.".to_owned(),
                    _ => format!("{least}번 이상 있어야 하는데 {}번 있습니다.", filled.len()),
                };
                issues.push(Issue { place: inner.clone(), problem, key: blank.and_then(|item| first_key(item)).or_else(|| first_key(item)) });
            }
            if let Some(most) = child.max.filter(|most| filled.len() > *most as usize) {
                let key = filled.get(most as usize).and_then(|(_, item)| first_key(item));
                issues.push(Issue { place: inner.clone(), problem: format!("{most}번까지만 있을 수 있는데 {}번 있습니다.", filled.len()), key });
            }
            if let Some((id, required)) = child.choice {
                let key = filled.first().map(|(_, item)| *item).or(found.first().copied()).and_then(first_key);
                let there = usize::from(!filled.is_empty());
                match choices.iter_mut().find(|choice| choice.0 == id) {
                    Some(choice) => {
                        choice.2 += there;
                        choice.3 = if there > 0 { key.or(choice.3) } else { choice.3.or(key) };
                        choice.4.push(&child.name);
                    }
                    None => choices.push((id, required, there, key, vec![child.name.as_str()])),
                }
            }
            for (number, item) in filled {
                let inner = if child.repeats() { format!("{inner}[{}]", number + 1) } else { inner.clone() };
                check(child, item, &inner, issues);
            }
        }
        for (_, required, there, key, names) in choices {
            let names = names.join(", ");
            if there > 1 {
                issues.push(Issue { place: place.to_owned(), problem: format!("{names} 가운데 하나만 있을 수 있습니다."), key });
            } else if there == 0 && required {
                issues.push(Issue { place: place.to_owned(), problem: format!("{names} 가운데 하나가 있어야 합니다."), key });
            }
        }
    }
    let mut issues = Vec::new();
    if let Some(kind) = schema.root.value.filter(|_| schema.root.children.is_empty() && root.text.trim().is_empty()) {
        let key = root.keys.first().copied();
        issues.extend(check_value(kind, &schema.root.facets, "").into_iter().map(|problem| Issue { place: schema.root.name.clone(), problem, key }));
    }
    check(&schema.root, root, &schema.root.name, &mut issues);
    issues
}

/// The whole form as document parts: a line for every value, a heading over every group, and a
/// table with one row for a group that repeats.
pub(crate) fn form_parts(form: &XmlForm, mut key: u32) -> Vec<XmlFormPart> {
    fn next(key: &mut u32) -> u32 {
        *key += 1;
        *key
    }
    /// The values in `node`, if none of its groups repeats.
    fn flat(node: &Node, path: &Path, out: &mut Vec<(Path, String)>) -> bool {
        if node.value.is_some() {
            out.push((path.clone(), node.title().to_owned()));
        }
        node.children.iter().enumerate().all(|(index, child)| {
            let mut inner = path.clone();
            inner.push(index);
            !child.repeats() && flat(child, &inner, out)
        })
    }
    fn visit(form: &XmlForm, node: &Node, path: &Path, key: &mut u32, out: &mut Vec<XmlFormPart>) {
        if node.value.is_some() {
            if let Some(field) = form.spec(path, next(key)) {
                out.push(XmlFormPart::Line { label: format!("{}: ", node.title()), field });
            }
            for index in 0..node.children.len() {
                let mut inner = path.clone();
                inner.push(index);
                visit(form, &node.children[index], &inner, key, out);
            }
            return;
        }
        out.push(XmlFormPart::Heading(node.title().to_owned()));
        let mut columns = Vec::new();
        if node.repeats() && !path.is_empty() && flat(node, path, &mut columns) && (1..=12).contains(&columns.len()) {
            let columns = columns.into_iter().filter_map(|(path, label)| Some((label, form.spec(&path, next(key))?))).collect();
            out.push(XmlFormPart::Table { columns });
            return;
        }
        for (index, child) in node.children.iter().enumerate() {
            let mut inner = path.clone();
            inner.push(index);
            visit(form, child, &inner, key, out);
        }
    }
    let mut out = Vec::new();
    visit(form, &form.schema.root, &Vec::new(), &mut key, &mut out);
    out
}

/// Puts siblings `members` of the group at `parent` into a new group `name` where the first of
/// them stood. Returns the new schema and the new path of every old one.
pub(crate) fn group_members(schema: &Schema, parent: &Path, members: &[usize], name: &str, repeats: bool) -> Option<(Schema, impl Fn(&Path) -> Option<Path> + use<>)> {
    let mut members = members.to_vec();
    members.sort_unstable();
    members.dedup();
    let mut changed = schema.clone();
    let node = changed.node_mut(parent)?;
    let first = *members.first()?;
    // Attributes stay with the element they belong to.
    if members.iter().any(|index| node.children.get(*index).is_none_or(|child| child.name.starts_with('@'))) {
        return None;
    }
    let mut inside = Vec::new();
    for index in members.iter().rev() {
        let mut child = node.children.remove(*index);
        child.choice = None;
        inside.insert(0, child);
    }
    let mut group = Node::group(name, inside);
    group.max = if repeats { None } else { Some(1) };
    if node.children.iter().any(|child| child.name == name) {
        return None;
    }
    node.children.insert(first, group);
    let parent = parent.clone();
    Some((changed, move |path: &Path| {
        let Some((index, rest)) = path.strip_prefix(parent.as_slice()).and_then(|rest| rest.split_first()) else { return Some(path.clone()) };
        let mut moved = parent.clone();
        match members.iter().position(|member| member == index) {
            Some(place) => moved.extend([first, place]),
            None => {
                let before = members.iter().filter(|member| *member < index).count();
                moved.push(if before == 0 { *index } else { index - before + 1 });
            }
        }
        moved.extend(rest);
        Some(moved)
    }))
}

/// Puts what the group at `path` holds in its place. Its attributes go with it.
pub(crate) fn ungroup(schema: &Schema, path: &Path) -> Option<(Schema, impl Fn(&Path) -> Option<Path> + use<>)> {
    let (own, parent) = path.split_last()?;
    let (own, parent) = (*own, parent.to_vec());
    let mut changed = schema.clone();
    let node = changed.node_mut(&parent)?;
    if !node.children.get(own)?.is_group() {
        return None;
    }
    let group = node.children.remove(own);
    let attributes = group.children.iter().take_while(|child| child.name.starts_with('@')).count();
    let inside: Vec<Node> = group.children.into_iter().skip(attributes).collect();
    if inside.iter().any(|child| node.children.iter().any(|other| other.name == child.name)) {
        return None;
    }
    let count = inside.len();
    for (index, mut child) in inside.into_iter().enumerate() {
        // Values of a group that came again may now come again themselves.
        if group.max != Some(1) {
            child.max = None;
        }
        child.min = child.min.min(group.min);
        node.children.insert(own + index, child);
    }
    Some((changed, move |path: &Path| {
        let Some((index, rest)) = path.strip_prefix(parent.as_slice()).and_then(|rest| rest.split_first()) else { return Some(path.clone()) };
        let mut moved = parent.clone();
        if *index == own {
            let (inner, rest) = rest.split_first()?;
            moved.push(own + inner.checked_sub(attributes)?);
            moved.extend(rest);
        } else {
            moved.push(if *index > own { index + count - 1 } else { *index });
            moved.extend(rest);
        }
        Some(moved)
    }))
}

/// Adds `node` at the end of the group at `parent` (an attribute before its elements). Returns
/// the new schema, the new value's path and the new path of every old one.
pub(crate) fn add_node(schema: &Schema, parent: &Path, node: Node) -> Option<(Schema, Path, impl Fn(&Path) -> Option<Path> + use<>)> {
    let mut changed = schema.clone();
    let group = changed.node_mut(parent)?;
    if group.children.iter().any(|child| child.name == node.name) {
        return None;
    }
    let at = if node.name.starts_with('@') { group.children.iter().take_while(|child| child.name.starts_with('@')).count() } else { group.children.len() };
    if !node.name.starts_with('@') && group.children.iter().all(|child| child.name.starts_with('@')) {
        // An element that held text holds elements from now on.
        group.value = None;
    }
    group.children.insert(at, node);
    let mut path = parent.clone();
    path.push(at);
    let parent = parent.clone();
    Some((changed, path, move |path: &Path| {
        let mut moved = path.clone();
        if path.starts_with(&parent) && path.get(parent.len()).is_some_and(|index| *index >= at) {
            moved[parent.len()] += 1;
        }
        Some(moved)
    }))
}

/// Takes the node at `path` out of the schema.
pub(crate) fn remove_node(schema: &Schema, path: &Path) -> Option<(Schema, impl Fn(&Path) -> Option<Path> + use<>)> {
    let (own, parent) = path.split_last()?;
    let (own, parent) = (*own, parent.to_vec());
    let mut changed = schema.clone();
    let node = changed.node_mut(&parent)?;
    node.children.get(own)?;
    node.children.remove(own);
    Some((changed, move |path: &Path| {
        let mut moved = path.clone();
        if path.starts_with(&parent) {
            match path.get(parent.len()).copied() {
                Some(index) if index == own => return None,
                Some(index) if index > own => moved[parent.len()] -= 1,
                _ => {}
            }
        }
        Some(moved)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml_schema::ValueType;
    use jueony_editor_native::document_reading::XmlFieldPlace;

    fn form() -> XmlForm {
        let mut line = Node::group("품목", vec![Node::leaf("이름", ValueType::Text), Node::leaf("수량", ValueType::Integer)]);
        line.max = None;
        let root = Node::group("주문", vec![Node::leaf("고객", ValueType::Text), line]);
        XmlForm { name: "주문서".to_owned(), schema: Schema { namespace: String::new(), qualified: false, root, notes: Vec::new() } }
    }

    fn fields(values: &[(&str, &str)]) -> Vec<XmlFormField> {
        values.iter().enumerate().map(|(index, (name, value))| XmlFormField {
            key: index as u32 + 1, name: (*name).to_owned(), guide: String::new(), memo: String::new(), value: (*value).to_owned(),
            place: XmlFieldPlace::Inside(jueony_editor_native::Paragraph { section: 0, index }),
        }).collect()
    }

    #[test]
    fn the_form_survives_its_streams() {
        assert_eq!(XmlForm::from_streams(&form().to_streams()), Some(form()));
    }

    #[test]
    fn repeated_rows_become_repeated_elements_and_back() {
        let schema = form().schema;
        let fields = fields(&[("고객", "홍"), ("이름", "연필"), ("수량", "2"), ("이름", "공책"), ("수량", "x")]);
        let root = items(&schema, &fields);
        assert_eq!(instances(&root, &[1]).len(), 2);
        let xml = to_xml(&schema, &root);
        assert!(xml.contains("<이름>공책</이름>"));
        let issues = validate(&schema, &root);
        assert_eq!(issues.iter().map(|issue| issue.key).collect::<Vec<_>>(), [Some(5)]);
        let longer = xml.replace("</주문>", "<품목><이름>자</이름><수량>1</수량></품목></주문>");
        let filling = fill(&schema, &fields, &longer).unwrap();
        assert_eq!(filling.unplaced, 0);
        assert!(filling.edits.iter().any(|edit| matches!(edit, XmlFormEdit::Duplicate { keys, copies } if *keys == [4, 5] && copies.len() == 1)));
    }
}
