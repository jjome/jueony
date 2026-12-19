//! 하이퍼링크's 한글 문서 tree: the places a link can lead to in a Hangul document, and where a
//! link to one of them goes.
//!
//! Hangul 2024 (12-15, a private automation instance driving the dialog) lists under the
//! document: 책갈피 (문서의 처음 and each bookmark), 개요 (each outline paragraph as its number and
//! text, `1.첫 개요`, nested by level), 표, 그림 and 수식 (`표 1`, `그림 1`, `수식 1` in document
//! order). A link to a bookmark stores its name (`?책1;0;0;0;`); a link to the others stores `#`
//! and the paragraph's ID (HWP PARA_HEADER instanceId, HWPX `<hp:p id>`) or the object's
//! instance ID (`<hp:tbl id>`, `<hp:pic id>`, `<hp:equation id>`), with 대상 종류 1 개요, 2 표,
//! 3 그림, 4 수식: `?#199778315;0;1;0;`, `?#1273521928;0;2;0;`. Following such a link
//! (HyperlinkJump) put the caret at the start of the outline paragraph, or just before the
//! table, picture or equation in its paragraph.
//!
//! A paragraph Jueony made has no ID yet. The tree offers it with a new one, which the link
//! gives the paragraph when it goes in ([`claim_link_target`]); another file is only read, so
//! its places without an ID cannot be linked.

use ::rhwp::model::control::{Control, FieldType};
use ::rhwp::model::hyperlink::LinkCommand;
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::style::HeadType;
use ::rhwp::DocumentCore;

use super::EngineDocument;
use crate::{BodyParagraph, EditDocumentError, TextPosition};

/// 하이퍼링크's 대상 종류 for each branch of the tree.
pub const LINK_TO_BOOKMARK: u32 = 0;
pub const LINK_TO_OUTLINE: u32 = 1;
pub const LINK_TO_TABLE: u32 = 2;
pub const LINK_TO_PICTURE: u32 = 3;
pub const LINK_TO_EQUATION: u32 = 4;

/// One place in the tree.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinkPlace {
    /// What the tree shows: a bookmark's name, `1.첫 개요`, `표 1`.
    pub label: String,
    /// The outline level from 0 (개요 only), for nesting.
    pub level: u8,
    /// What the link stores after `?`: the bookmark's name or `#` and the ID. None when the
    /// place has no ID and cannot be given one (another file).
    pub target: Option<String>,
    pub position: TextPosition,
}

/// The tree's branches, each in document order.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LinkPlaces {
    pub bookmarks: Vec<LinkPlace>,
    pub outlines: Vec<LinkPlace>,
    pub tables: Vec<LinkPlace>,
    pub pictures: Vec<LinkPlace>,
    pub equations: Vec<LinkPlace>,
}

impl LinkPlaces {
    /// The branch for 대상 종류 `target_type`.
    pub fn of_type(&self, target_type: u32) -> &[LinkPlace] {
        match target_type {
            LINK_TO_BOOKMARK => &self.bookmarks,
            LINK_TO_OUTLINE => &self.outlines,
            LINK_TO_TABLE => &self.tables,
            LINK_TO_PICTURE => &self.pictures,
            LINK_TO_EQUATION => &self.equations,
            _ => &[],
        }
    }
}

/// A paragraph's ID. Hangul writes 0 on paragraphs that have none and sets the top bit on one
/// that stopped being an outline paragraph; it gives such an outline paragraph a new ID when it
/// opens the file (12-18), so neither can be linked to.
fn paragraph_id(paragraph: &Paragraph) -> Option<u32> {
    let bytes: [u8; 4] = paragraph.raw_header_extra.get(6..10)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes)).filter(|id| usable(*id))
}

fn usable(id: u32) -> bool {
    id != 0 && id < 0x8000_0000
}

/// The byte where scalar `scalar` of the paragraph's text starts.
fn byte_at(paragraph: &Paragraph, scalar: usize) -> Option<usize> {
    paragraph.text.char_indices().map(|(at, _)| at).chain(std::iter::once(paragraph.text.len())).nth(scalar)
}

/// The instance ID and 대상 종류 of a table, picture or equation.
fn object_id(control: &Control) -> Option<(u32, u32)> {
    match control {
        Control::Table(table) => Some((LINK_TO_TABLE, table.common.instance_id)),
        Control::Picture(picture) => Some((LINK_TO_PICTURE, picture.common.instance_id)),
        Control::Equation(equation) => Some((LINK_TO_EQUATION, equation.common.instance_id)),
        _ => None,
    }
}

fn is_outline(core: &DocumentCore, paragraph: &Paragraph) -> bool {
    core.document().doc_info.para_shapes.get(usize::from(paragraph.para_shape_id))
        .is_some_and(|shape| shape.head_type == HeadType::Outline)
}

/// The body's outline paragraphs that have no ID, each with the ID a link to it gives it: the
/// first unused number from 0x4A55_0001, in document order, skipping every paragraph and object
/// ID in the body.
fn new_outline_ids(core: &DocumentCore) -> Vec<(BodyParagraph, u32)> {
    let sections = &core.document().sections;
    let mut used = std::collections::BTreeSet::new();
    for paragraph in sections.iter().flat_map(|section| section.paragraphs.iter()) {
        used.extend(paragraph_id(paragraph));
        used.extend(paragraph.controls.iter().filter_map(object_id).map(|(_, id)| id));
    }
    let mut next = 0x4A55_0001_u32;
    let mut fresh = Vec::new();
    for (section, body) in sections.iter().enumerate() {
        for (index, paragraph) in body.paragraphs.iter().enumerate() {
            if paragraph_id(paragraph).is_some() || !is_outline(core, paragraph) {
                continue;
            }
            while used.contains(&next) || !usable(next) {
                next = next.wrapping_add(1);
            }
            used.insert(next);
            fresh.push((BodyParagraph { section, paragraph: index }, next));
        }
    }
    fresh
}

/// The body outline paragraphs as the renderer numbers them: (paragraph, level from 0, number,
/// text). Outline paragraphs in table cells are left out.
pub(super) fn outline_entries(core: &DocumentCore) -> Vec<(BodyParagraph, u8, String, String)> {
    let Ok(json) = core.get_outline_navigation_native() else { return Vec::new() };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&json) else { return Vec::new() };
    let Some(items) = value.get("outline").and_then(|outline| outline.as_array()) else { return Vec::new() };
    items.iter().filter(|item| item.get("cellIndex").is_none()).filter_map(|item| {
        let number = |key: &str| item.get(key).and_then(serde_json::Value::as_u64);
        let text = |key: &str| item.get(key).and_then(serde_json::Value::as_str).unwrap_or_default().to_owned();
        let at = BodyParagraph { section: usize::try_from(number("section")?).ok()?, paragraph: usize::try_from(number("paragraph")?).ok()? };
        let level = u8::try_from(number("level")?.saturating_sub(1)).ok()?;
        Some((at, level, text("number"), text("title")))
    }).collect()
}

fn body(core: &DocumentCore, at: BodyParagraph) -> Option<&Paragraph> {
    core.document().sections.get(at.section)?.paragraphs.get(at.paragraph)
}

impl EngineDocument {
    /// 하이퍼링크's 한글 문서 tree for this document. `editable`: the document the link goes in,
    /// whose outline paragraphs without an ID are offered with the ID the link will give them.
    pub(crate) fn link_places(&self, editable: bool) -> LinkPlaces {
        let core = &self.core;
        let mut places = LinkPlaces::default();
        let mut counts = [0_usize; 5];
        for (section, body) in core.document().sections.iter().enumerate() {
            for (index, paragraph) in body.paragraphs.iter().enumerate() {
                let anchor = BodyParagraph { section, paragraph: index };
                let positions = paragraph.control_text_positions();
                for (control, element) in paragraph.controls.iter().enumerate() {
                    let Some(byte) = positions.get(control).and_then(|scalar| byte_at(paragraph, *scalar)) else { continue };
                    let position = TextPosition { paragraph: anchor, byte };
                    if let Control::Bookmark(bookmark) = element {
                        places.bookmarks.push(LinkPlace {
                            label: bookmark.name.clone(), level: 0, target: Some(bookmark.name.clone()), position,
                        });
                        continue;
                    }
                    let Some((kind, id)) = object_id(element) else { continue };
                    let slot = kind as usize;
                    counts[slot] += 1;
                    let name = ["", "", "표", "그림", "수식"][slot];
                    let place = LinkPlace {
                        label: format!("{name} {}", counts[slot]), level: 0, target: usable(id).then(|| format!("#{id}")), position,
                    };
                    match kind {
                        LINK_TO_TABLE => places.tables.push(place),
                        LINK_TO_PICTURE => places.pictures.push(place),
                        _ => places.equations.push(place),
                    }
                }
            }
        }
        let fresh = if editable { new_outline_ids(core) } else { Vec::new() };
        for (at, level, number, title) in outline_entries(core) {
            let Some(paragraph) = body(core, at) else { continue };
            let id = paragraph_id(paragraph).or_else(|| fresh.iter().find(|(owner, _)| *owner == at).map(|(_, id)| *id));
            places.outlines.push(LinkPlace {
                label: format!("{number}{title}"), level, target: id.map(|id| format!("#{id}")),
                position: TextPosition { paragraph: at, byte: 0 },
            });
        }
        places
    }

    /// Where a link of 대상 종류 `target_type` to `mark` (a bookmark's name, or `#` and an ID)
    /// leads in this document: the bookmark, the start of the paragraph with that ID, or the
    /// table, picture or equation with that ID.
    pub(crate) fn link_place_position(&self, target_type: u32, mark: &str) -> Option<TextPosition> {
        let id: Option<u32> = mark.strip_prefix('#').and_then(|id| id.parse().ok()).filter(|id| usable(*id));
        if target_type != LINK_TO_BOOKMARK && id.is_none() {
            return None;
        }
        for (section, body) in self.core.document().sections.iter().enumerate() {
            for (index, paragraph) in body.paragraphs.iter().enumerate() {
                let anchor = BodyParagraph { section, paragraph: index };
                if target_type == LINK_TO_OUTLINE {
                    if paragraph_id(paragraph) == id {
                        return Some(TextPosition { paragraph: anchor, byte: 0 });
                    }
                    continue;
                }
                let control = paragraph.controls.iter().position(|control| match (control, id) {
                    (Control::Bookmark(bookmark), _) => target_type == LINK_TO_BOOKMARK && bookmark.name == mark,
                    (_, Some(id)) => object_id(control) == Some((target_type, id)),
                    _ => false,
                });
                if let Some(control) = control {
                    let scalar = *paragraph.control_text_positions().get(control)?;
                    return Some(TextPosition { paragraph: anchor, byte: byte_at(paragraph, scalar)? });
                }
            }
        }
        None
    }

    /// The 대상 종류 of each link in a body paragraph, with its byte range.
    pub(crate) fn body_hyperlink_target_types(&self, target: BodyParagraph) -> Vec<(std::ops::Range<usize>, u32)> {
        self.body_hyperlink_numbers(target, |link| link.target_type)
    }

    /// The 여는 방법 of each link in a body paragraph (the command's fourth part: 0 현재 탭으로,
    /// 1 새 탭으로, 2 새 창으로; HWPX `HWPHYPERLINK_JUMP_…`), with its byte range.
    pub(crate) fn body_hyperlink_opens(&self, target: BodyParagraph) -> Vec<(std::ops::Range<usize>, u32)> {
        self.body_hyperlink_numbers(target, |link| link.open)
    }

    fn body_hyperlink_numbers(&self, target: BodyParagraph, number: impl Fn(&LinkCommand) -> u32) -> Vec<(std::ops::Range<usize>, u32)> {
        let Some(paragraph) = body(&self.core, target) else { return Vec::new() };
        paragraph.field_ranges.iter().filter_map(|range| {
            let Some(Control::Field(field)) = paragraph.controls.get(range.control_idx) else { return None };
            if field.field_type != FieldType::Hyperlink {
                return None;
            }
            let link = LinkCommand::parse(&field.command)?;
            Some((byte_at(paragraph, range.start_char_idx)?..byte_at(paragraph, range.end_char_idx)?, number(&link)))
        }).collect()
    }
}

/// A new link to an outline paragraph of this document that has no ID yet gives the paragraph
/// the ID [`EngineDocument::link_places`] offered for it.
pub(super) fn claim_link_target(core: &mut DocumentCore, command: &str) -> Result<(), EditDocumentError> {
    let Some(link) = LinkCommand::parse(command) else { return Ok(()) };
    if link.category != 0 || link.target_type != LINK_TO_OUTLINE {
        return Ok(());
    }
    let Some(id) = link.target.strip_prefix("?#").and_then(|id| id.parse::<u32>().ok()) else { return Ok(()) };
    let taken = core.document().sections.iter().flat_map(|section| section.paragraphs.iter())
        .any(|paragraph| paragraph_id(paragraph) == Some(id));
    if taken {
        return Ok(());
    }
    let Some((at, _)) = new_outline_ids(core).into_iter().find(|(_, fresh)| *fresh == id) else { return Ok(()) };
    let paragraph = core.document_mut().sections.get_mut(at.section)
        .and_then(|section| section.paragraphs.get_mut(at.paragraph))
        .ok_or(EditDocumentError::EditFailed)?;
    if paragraph.raw_header_extra.len() < 10 {
        paragraph.raw_header_extra.resize(10, 0);
    }
    paragraph.raw_header_extra[6..10].copy_from_slice(&id.to_le_bytes());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{LINK_TO_BOOKMARK, LINK_TO_EQUATION, LINK_TO_OUTLINE, LINK_TO_PICTURE, LINK_TO_TABLE};
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange};

    /// Hangul 2024 saved these after linking to each kind of place (12-15): 책갈피 책1, outline
    /// paragraphs 1 and 2, tables in paragraphs 4 and 6, an equation and a picture after five
    /// characters of paragraphs 8 and 9, and one link to each in paragraphs 10 to 14.
    const HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-link-places.hwp");
    const HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-link-places.hwpx");

    fn at(paragraph: usize, byte: usize) -> TextPosition {
        TextPosition { paragraph: BodyParagraph { section: 0, paragraph }, byte }
    }

    #[test]
    fn hangul_s_tree_and_its_link_targets_lead_where_hangul_jumped() {
        let five = "수식 앞 ".len();
        for (label, bytes) in [("hwp", HWP), ("hwpx", HWPX)] {
            let document = open_document(bytes).unwrap();
            let places = document.link_places(false);
            let shown = |target_type: u32| places.of_type(target_type).iter()
                .map(|place| (place.label.as_str(), place.level, place.target.as_deref(), place.position)).collect::<Vec<_>>();
            assert_eq!(shown(LINK_TO_BOOKMARK), [("책1", 0, Some("책1"), at(0, "책갈피자리".len()))], "{label}");
            assert_eq!(shown(LINK_TO_OUTLINE), [
                ("1.첫 개요", 0, Some("#199780100"), at(1, 0)), ("가.둘째 개요", 1, Some("#199780102"), at(2, 0)),
            ], "{label}");
            assert_eq!(shown(LINK_TO_TABLE), [
                ("표 1", 0, Some("#1273521928"), at(4, 0)), ("표 2", 0, Some("#1273521929"), at(6, 0)),
            ], "{label}");
            assert_eq!(shown(LINK_TO_EQUATION), [("수식 1", 0, Some("#1273521930"), at(8, five))], "{label}");
            assert_eq!(shown(LINK_TO_PICTURE), [("그림 1", 0, Some("#1273521931"), at(9, "그림 앞 ".len()))], "{label}");
            // Each link Hangul made: its 대상 종류 and where HyperlinkJump put the caret.
            let mut followed = Vec::new();
            for paragraph in 0..30 {
                let paragraph = BodyParagraph { section: 0, paragraph };
                let types = document.body_hyperlink_target_types(paragraph);
                for ((bytes, uri), (same, target_type)) in document.body_hyperlinks(paragraph).into_iter().zip(types) {
                    assert_eq!(bytes, same, "{label}");
                    let mark = uri.strip_prefix('?').unwrap();
                    followed.push((target_type, document.link_place_position(target_type, mark)));
                }
            }
            assert_eq!(followed, [
                (LINK_TO_OUTLINE, Some(at(1, 0))), (LINK_TO_TABLE, Some(at(4, 0))), (LINK_TO_TABLE, Some(at(6, 0))),
                (LINK_TO_PICTURE, Some(at(9, five))), (LINK_TO_EQUATION, Some(at(8, five))),
            ], "{label}");
            assert_eq!(document.link_place_position(LINK_TO_BOOKMARK, "책1"), Some(at(0, "책갈피자리".len())), "{label}");
            for (target_type, mark) in [(LINK_TO_TABLE, "#199780100"), (LINK_TO_OUTLINE, "#1"), (LINK_TO_OUTLINE, "199780100"), (LINK_TO_BOOKMARK, "없음")] {
                assert_eq!(document.link_place_position(target_type, mark), None, "{label} {mark}");
            }
            // Saved again, the paragraph and object IDs the links name stay. The other format is
            // checked where Jueony converts the file.
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let same = (format == DocumentFormat::Hwp) == (label == "hwp");
                let bytes = match document.encode(format) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        assert!(!same, "{label} {format:?}: {error:?}");
                        continue;
                    }
                };
                let reopened = open_document(&bytes).unwrap();
                assert_eq!(reopened.link_places(false), places, "{label} {format:?}");
            }
        }
    }

    /// A paragraph Jueony made (here by Enter) has no ID: the tree offers one, and linking to it
    /// gives the paragraph that ID, kept in both formats. Read as another file, it cannot be
    /// linked.
    #[test]
    fn a_link_to_a_new_outline_paragraph_gives_it_an_id() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "여기 링크" }).unwrap();
        document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: first, byte: "여기 링크".len() } }).unwrap();
        let second = BodyParagraph { section: 0, paragraph: 1 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: second, bytes: 0..0 }, replacement: "머리 개요" }).unwrap();
        document.set_body_paragraph_outline(second, Some(0)).unwrap();
        let unlinked = document.link_places(false).outlines;
        assert_eq!(unlinked.iter().map(|place| (place.label.as_str(), place.target.as_deref(), place.position)).collect::<Vec<_>>(),
            [("1.머리 개요", None, at(1, 0))]);
        let places = document.link_places(true);
        let target = places.outlines[0].target.clone().unwrap();
        assert_eq!(document.link_places(true), places, "the offer stays the same until a link takes it");
        assert_eq!(document.link_place_position(LINK_TO_OUTLINE, &target), None);
        let command = format!("?{target};0;1;0;");
        document.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph: first, bytes: "여기 ".len().."여기 링크".len() }, uri: &command }).unwrap();
        assert_eq!(document.link_place_position(LINK_TO_OUTLINE, &target), Some(at(1, 0)));
        assert_eq!(document.link_places(false).outlines[0].target, Some(target.clone()));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.link_place_position(LINK_TO_OUTLINE, &target), Some(at(1, 0)), "{format:?}");
            assert_eq!(reopened.body_hyperlink_target_types(first), [("여기 ".len().."여기 링크".len(), LINK_TO_OUTLINE)], "{format:?}");
            assert_eq!(reopened.body_hyperlinks(first)[0].1, format!("?{target}"), "{format:?}");
        }
    }

    /// 여는 방법 (the command's fourth part, as Hangul 2024's 하이퍼링크 dialog wrote it, 12-14) is
    /// read from each link to another document, kept in both formats.
    #[test]
    fn each_link_tells_how_its_document_opens() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "가 나 다 라" }).unwrap();
        for (word, command) in [(3, "C\\:\\a\\t.hwp?책1;0;0;2;"), (2, "C\\:\\a\\t.hwp?#199780100;0;1;1;"), (1, "C\\:\\a\\t.hwpx;0;0;0;"), (0, "?책1;0;0;0;")] {
            let start = word * "가 ".len();
            document.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph: first, bytes: start..start + "가".len() }, uri: command }).unwrap();
        }
        let expected: Vec<_> = [0, 0, 1, 2].into_iter().enumerate()
            .map(|(word, open)| (word * "가 ".len()..word * "가 ".len() + "가".len(), open)).collect();
        assert_eq!(document.body_hyperlink_opens(first), expected);
        assert_eq!(document.body_hyperlink_target_types(first).into_iter().map(|(_, kind)| kind).collect::<Vec<_>>(), [0, 0, LINK_TO_OUTLINE, 0]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_hyperlink_opens(first), expected, "{format:?}");
        }
    }

    /// Hangul 2024's dialog stores file paths without marking `\` (12-15); both that and the
    /// marked form read as the same file, and a relative path stays relative.
    #[test]
    fn document_paths_are_read_as_hangul_writes_them() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "가나다라" }).unwrap();
        for (command, target) in [
            ("C\\:\\Users\\a\\other.hwp?#199782630;0;1;2;", "C:\\Users\\a\\other.hwp?#199782630"),
            (".\\sub\\other.hwp?다른책;0;0;0;", ".\\sub\\other.hwp?다른책"),
            ("C\\:\\\\a\\\\t.hwp?책1;0;0;2;", "C:\\a\\t.hwp?책1"),
            ("C\\:\\Users\\a\\made.hwp.hwpx;3;0;0;", "C:\\Users\\a\\made.hwp.hwpx"),
        ] {
            let mut copy = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
            copy.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph, bytes: 0.."가나".len() }, uri: command }).unwrap();
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.body_hyperlinks(paragraph), [(0.."가나".len(), target.to_owned())], "{command} {format:?}");
            }
        }
    }
}
