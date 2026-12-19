//! Links on objects, and what lies under the pointer for its hand shape.
//!
//! Hangul 2024 (12-19) gives a picture or drawing object a hyperlink when one is chosen and
//! 입력-하이퍼링크 runs: the link command (`?갈피2;0;0;0;`, as a link on text stores it) goes on
//! the object, HWPX as `<hp:pic href="…">` or `<hp:rect href="…">` and HWP as the object's
//! CTRL_DATA parameter set (`0x021b` holding set `0x026f` holding string item `0x0265`). On a
//! chosen group every object in it takes the link and the group itself none. Ctrl+click on the
//! object follows it (a plain click chooses the object), measured in a Hangul window opened from
//! the command line; its help says so too.

use ::rhwp::model::control::{Control, FieldType};
use ::rhwp::model::hyperlink::LinkCommand;
use ::rhwp::model::shape::ShapeObject;

use super::EngineDocument;
use crate::{AppliedEdit, BodyObjectAddress, BodyParagraph, EditDocumentError, TextPosition};

/// The link command stored in an object's CTRL_DATA bytes, if any.
pub(crate) fn ctrl_data_link(data: &[u8]) -> Option<String> {
    ::rhwp::model::hyperlink::object_link_from_ctrl_data(data)
}

/// A link on an object: where it leads (the command's target), its 대상 종류 and 여는 방법.
pub(crate) type ObjectLink = (String, u32, u32);

/// The link command a shape carries itself: a picture's `href`, another object's.
fn own_link(shape: &ShapeObject) -> Option<&str> {
    let link = match shape {
        ShapeObject::Picture(picture) => picture.href.as_deref(),
        _ => shape.shape_attr().href.as_deref(),
    };
    link.filter(|command| !command.trim().is_empty())
}

/// A shape's link: its own, or for a group without one the command every object in it shares.
fn shape_link(shape: &ShapeObject) -> Option<String> {
    if let Some(link) = own_link(shape) {
        return Some(link.to_owned());
    }
    let ShapeObject::Group(group) = shape else { return None };
    let mut links = group.children.iter().map(shape_link);
    let first = links.next()??;
    links.all(|link| link.as_deref() == Some(first.as_str())).then_some(first)
}

/// Puts `command` on a shape, or on every object of a group (the group itself keeps none).
fn set_shape_link(shape: &mut ShapeObject, command: Option<&str>) {
    match shape {
        ShapeObject::Picture(picture) => picture.href = command.map(str::to_owned),
        ShapeObject::Group(group) => {
            group.shape_attr.href = None;
            for child in &mut group.children {
                set_shape_link(child, command);
            }
        }
        _ => shape.shape_attr_mut().href = command.map(str::to_owned),
    }
}

impl EngineDocument {
    /// The link command on a body picture or drawing object, or on direct child `child` of a
    /// body group; a CTRL_DATA link when the object has none of its own.
    pub(crate) fn body_object_link_command(&self, address: BodyObjectAddress, child: Option<usize>) -> Option<String> {
        let path = address.path();
        let paragraph = super::page_objects::path_paragraph(&self.core, &path)?;
        let own = match (paragraph.controls.get(path.control)?, child) {
            (Control::Picture(picture), None) => picture.href.clone().filter(|href| !href.trim().is_empty()),
            (Control::Shape(shape), None) => shape_link(shape),
            (Control::Shape(shape), Some(child)) => {
                let ShapeObject::Group(group) = shape.as_ref() else { return None };
                return shape_link(group.children.get(child)?);
            }
            _ => return None,
        };
        own.or_else(|| paragraph.ctrl_data_records.get(path.control)?.as_deref().and_then(ctrl_data_link))
    }

    /// The hyperlink a body picture or drawing object carries; none without one.
    pub(crate) fn body_object_link(&self, address: BodyObjectAddress) -> Option<ObjectLink> {
        let link = LinkCommand::parse(&self.body_object_link_command(address, None)?)?;
        Some((link.target, link.target_type, link.open))
    }

    /// 하이퍼링크 on a chosen body picture or drawing object: `command` goes on it (on a group,
    /// on every object in it), `None` takes the link away. A CTRL_DATA that held a link goes, so
    /// an HWP save writes the new one.
    pub(super) fn set_object_link(
        &mut self, (at, control): (BodyParagraph, usize), command: Option<&str>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let command = command.map(str::trim).filter(|command| !command.is_empty());
        let address = BodyObjectAddress { anchor: at, control };
        let before = self.body_object_link_command(address, None);
        if before.is_some() && before.as_deref() == command {
            return Ok(AppliedEdit { changed: false, affected_from: at, insertion_end: None });
        }
        self.atomic_edit(|core| {
            let path = address.path();
            let control = path.control;
            // The section is written from the model rather than its stored bytes.
            let paragraph = core.inner_paragraph_mut_native(path.section, path.paragraph, &super::inner_address::steps_of(&path))
                .ok_or(EditDocumentError::ParagraphNotFound)?;
            match paragraph.controls.get_mut(control) {
                Some(Control::Picture(picture)) => picture.href = command.map(str::to_owned),
                Some(Control::Shape(shape)) => set_shape_link(shape, command),
                _ => return Err(EditDocumentError::UnsupportedContent),
            }
            if let Some(slot) = paragraph.ctrl_data_records.get_mut(control) {
                let linked = slot.as_deref().is_some_and(|data| ctrl_data_link(data).is_some());
                if linked || command.is_some() {
                    *slot = None;
                }
            }
            Ok(())
        })?;
        let changed = self.body_object_link_command(address, None) != before;
        Ok(AppliedEdit { changed, affected_from: at, insertion_end: None })
    }

    /// Whether a link sits at body text position `at`: a 하이퍼링크's text or a 하이퍼링크로 연결
    /// 상호 참조, without reading where it leads (for the pointer's hand shape).
    pub(crate) fn link_at(&self, at: TextPosition) -> bool {
        if self.body_hyperlinks(at.paragraph).iter().any(|(bytes, _)| bytes.contains(&at.byte)) {
            return true;
        }
        let Some(paragraph) = super::body_paragraph(&self.core, at.paragraph) else { return false };
        let byte = |scalar: usize| paragraph.text.char_indices().map(|(at, _)| at).chain(std::iter::once(paragraph.text.len())).nth(scalar);
        paragraph.field_ranges.iter().any(|range| {
            let Some(Control::Field(field)) = paragraph.controls.get(range.control_idx) else { return false };
            field.field_type == FieldType::CrossRef
                && super::modify_data::reference_linked(&field.command)
                && byte(range.start_char_idx).zip(byte(range.end_char_idx)).is_some_and(|(start, end)| (start..end).contains(&at.byte))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DocumentFormat, NewDocument, PageLength};

    /// Hangul 2024 (12-19) put `?갈피2;0;0;0;` on a chosen rectangle, and `?갈피2;0;0;1;` on a
    /// chosen group (two rectangles and a picture), saved as HWPX and HWP.
    const RECT_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-object-link-rect.hwpx");
    const RECT_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-object-link-rect.hwp");
    const GROUP_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-object-link-group.hwpx");
    const GROUP_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-object-link-group.hwp");

    /// The first body drawing object of a document.
    fn first_shape(document: &crate::Document) -> BodyObjectAddress {
        for (section_index, section) in document.inner.core.document().sections.iter().enumerate() {
            for (paragraph_index, paragraph) in section.paragraphs.iter().enumerate() {
                if let Some(control) = paragraph.controls.iter().position(|control| matches!(control, Control::Shape(_))) {
                    return BodyObjectAddress { anchor: BodyParagraph { section: section_index, paragraph: paragraph_index }, control };
                }
            }
        }
        panic!("no drawing object")
    }

    #[test]
    fn hangul_s_links_on_a_rectangle_and_a_group_are_read_from_both_formats() {
        for bytes in [RECT_HWPX, RECT_HWP] {
            let document = crate::open_document(bytes).unwrap();
            let rect = first_shape(&document);
            assert_eq!(document.body_object_link_command(rect, None).as_deref(), Some("?갈피2;0;0;0;"));
            assert_eq!(document.body_object_link(rect), Some(("?갈피2".to_owned(), 0, 0)));
            assert_eq!(document.body_object_link_command(rect, Some(0)), None);
        }
        for bytes in [GROUP_HWPX, GROUP_HWP] {
            let document = crate::open_document(bytes).unwrap();
            let group = first_shape(&document);
            // Each object in the group carries it; the group itself shows the one they share.
            for child in 0..3 {
                assert_eq!(document.body_object_link_command(group, Some(child)).as_deref(), Some("?갈피2;0;0;1;"), "{child}");
            }
            assert_eq!(document.body_object_link_command(group, Some(3)), None);
            assert_eq!(document.body_object_link(group), Some(("?갈피2".to_owned(), 0, 1)));
            // HWP keeps them under each object, not as the group's own CTRL_DATA.
            let paragraph = super::super::body_paragraph(&document.inner.core, group.anchor).unwrap();
            assert_eq!(paragraph.ctrl_data_records.get(group.control).cloned().flatten(), None);
        }
    }

    #[test]
    fn a_link_put_on_a_rectangle_or_a_group_saves_as_hangul_saves_it() {
        // A rectangle: HWPX `href`, HWP Hangul's CTRL_DATA.
        let mut document = crate::open_document(RECT_HWP).unwrap();
        let rect = first_shape(&document);
        let object = (rect.anchor, rect.control);
        let changed = document.apply(crate::DocumentEdit::SetObjectLink { object, command: Some("http\\://example.com/a;1;0;2;") }).unwrap();
        assert!(changed.changed);
        assert_eq!(document.body_object_link(rect), Some(("http://example.com/a".to_owned(), 0, 2)));
        for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_object_link_command(rect, None).as_deref(), Some("http\\://example.com/a;1;0;2;"), "{format:?}");
        }
        let hwp = crate::open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let paragraph = super::super::body_paragraph(&hwp.inner.core, rect.anchor).unwrap();
        assert_eq!(paragraph.ctrl_data_records[rect.control].as_deref(), Some(::rhwp::model::hyperlink::object_link_ctrl_data("http\\://example.com/a;1;0;2;").as_slice()));
        // The same link again is no change; 링크 지우기 takes it away in both formats.
        assert!(!document.apply(crate::DocumentEdit::SetObjectLink { object, command: Some("http\\://example.com/a;1;0;2;") }).unwrap().changed);
        assert!(document.apply(crate::DocumentEdit::SetObjectLink { object, command: None }).unwrap().changed);
        for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_object_link_command(rect, None), None, "{format:?}");
        }
        // A group: every object in it takes the link, in HWPX as Hangul wrote it.
        let mut document = crate::open_document(GROUP_HWPX).unwrap();
        let group = first_shape(&document);
        document.apply(crate::DocumentEdit::SetObjectLink { object: (group.anchor, group.control), command: Some("?갈피2;0;0;0;") }).unwrap();
        for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            for child in 0..3 {
                assert_eq!(reopened.body_object_link_command(group, Some(child)).as_deref(), Some("?갈피2;0;0;0;"), "{format:?} {child}");
            }
        }
        // Text is no object.
        let text = BodyObjectAddress { anchor: group.anchor, control: 99 };
        assert!(document.apply(crate::DocumentEdit::SetObjectLink { object: (text.anchor, text.control), command: Some("?a;0;0;0;") }).is_err());
    }

    const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

    /// The CTRL_DATA Hangul 2024 wrote for a picture's link in HWP (12-19).
    fn hangul_ctrl_data(command: &str) -> Vec<u8> {
        let units: Vec<u16> = command.encode_utf16().collect();
        let mut words = vec![0x021b, 1, 0, 0x026f, 0x8000, 0x026f, 1, 0, 0x0265, 0x0001, units.len() as u16];
        words.extend(units);
        words.into_iter().flat_map(u16::to_le_bytes).collect()
    }

    fn png() -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[200, 30, 40, 255, 10, 120, 220, 255]).unwrap();
        writer.finish().unwrap();
        bytes
    }

    #[test]
    fn an_objects_ctrl_data_gives_its_link() {
        assert_eq!(ctrl_data_link(&hangul_ctrl_data("?갈피2;0;0;0;")).as_deref(), Some("?갈피2;0;0;0;"));
        // A set without the link item, a cut string and another set say nothing.
        let other: Vec<u8> = [0x021b_u16, 1, 0, 0x4000, 0x0001, 4, b'_' as u16, b't' as u16, b'o' as u16, b'p' as u16]
            .into_iter().flat_map(u16::to_le_bytes).collect();
        assert_eq!(ctrl_data_link(&other), None);
        let data = hangul_ctrl_data("?갈피2;0;0;0;");
        assert_eq!(ctrl_data_link(&data[..data.len() - 2]), None);
        assert_eq!(ctrl_data_link(&[0x1b, 0x03, 1, 0]), None);
        assert_eq!(ctrl_data_link(&[]), None);
    }

    #[test]
    fn a_picture_link_is_read_from_its_href_or_its_ctrl_data_and_kept_in_hwpx() {
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        document.inner.core.insert_text_native(0, 0, 0, "그림").unwrap();
        let end = TextPosition { paragraph: BODY, byte: "그림".len() };
        let picture = document.insert_inline_png(end, PageLength(720), PageLength(360), &png()).unwrap();
        let address = BodyObjectAddress { anchor: picture.anchor, control: picture.control };
        assert_eq!(document.body_object_link(address), None);
        let set_href = |document: &mut crate::Document, href: Option<&str>| {
            let paragraph = &mut document.inner.core.document_mut().sections[0].paragraphs[picture.anchor.paragraph];
            let Control::Picture(picture) = &mut paragraph.controls[picture.control] else { panic!("not a picture") };
            picture.href = href.map(str::to_owned);
        };
        set_href(&mut document, Some("?갈피2;0;0;2;"));
        assert_eq!(document.body_object_link(address), Some(("?갈피2".to_owned(), 0, 2)));
        let reopened = crate::open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert_eq!(reopened.body_object_link(address), Some(("?갈피2".to_owned(), 0, 2)));
        // HWP keeps it in the picture's CTRL_DATA.
        set_href(&mut document, None);
        let paragraph = &mut document.inner.core.document_mut().sections[0].paragraphs[picture.anchor.paragraph];
        paragraph.ctrl_data_records.resize(paragraph.controls.len(), None);
        paragraph.ctrl_data_records[picture.control] = Some(hangul_ctrl_data("http\\://example.com/a;1;0;0;"));
        assert_eq!(document.body_object_link(address), Some(("http://example.com/a".to_owned(), 0, 0)));
        // Text is no object.
        assert_eq!(document.body_object_link(BodyObjectAddress { anchor: BODY, control: 99 }), None);
    }

    #[test]
    fn the_pointer_finds_link_text_but_not_the_text_beside_it() {
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        document.apply(crate::DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: BODY, bytes: 0..0 }, replacement: "앞 링크 뒤" }).unwrap();
        let link = "앞 ".len().."앞 링크".len();
        document.apply(crate::DocumentEdit::InsertHyperlink { range: crate::TextRange { paragraph: BODY, bytes: link.clone() }, uri: "https://example.com/" }).unwrap();
        assert!(document.link_under(TextPosition { paragraph: BODY, byte: link.start }));
        assert!(document.link_under(TextPosition { paragraph: BODY, byte: link.end - 1 }));
        assert!(!document.link_under(TextPosition { paragraph: BODY, byte: 0 }));
        assert!(!document.link_under(TextPosition { paragraph: BODY, byte: link.end }));
    }
}
