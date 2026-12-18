//! Links on objects, and what lies under the pointer for its hand shape.
//!
//! Hangul 2024 (12-19) gives a picture or drawing object a hyperlink when one is chosen and
//! 입력-하이퍼링크 runs: the link command (`?갈피2;0;0;0;`, as a link on text stores it) goes on
//! the object, HWPX as `<hp:pic href="…">` and HWP as the object's CTRL_DATA parameter set
//! (`0x021b` holding set `0x026f` holding string item `0x0265`). Ctrl+click on the object follows
//! it (a plain click chooses the object), measured in a Hangul window opened from the command
//! line; its help says so too.

use ::rhwp::model::control::{Control, FieldType};
use ::rhwp::model::hyperlink::LinkCommand;

use super::EngineDocument;
use crate::{BodyObjectAddress, TextPosition};

/// The parameter set an object's CTRL_DATA keeps its link in, and the link's string item.
const OBJECT_SET: u16 = 0x021b;
const LINK_ITEM: u16 = 0x0265;
const SET_TYPE: u16 = 0x8000;
const STRING_TYPE: u16 = 0x0001;

/// The link command stored in an object's CTRL_DATA bytes, if any.
pub(crate) fn ctrl_data_link(data: &[u8]) -> Option<String> {
    let mut reader = Reader { data, at: 0 };
    if reader.u16()? != OBJECT_SET {
        return None;
    }
    reader.set_items()
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn u16(&mut self) -> Option<u16> {
        let bytes = self.data.get(self.at..self.at + 2)?;
        self.at += 2;
        Some(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// After a set's ID: its item count, a reserved word and the items. The first string item
    /// `LINK_ITEM` found, in this set or a set inside it.
    fn set_items(&mut self) -> Option<String> {
        let count = self.u16()?;
        self.u16()?;
        for _ in 0..count {
            let id = self.u16()?;
            match self.u16()? {
                SET_TYPE => {
                    self.u16()?;
                    if let Some(found) = self.set_items() {
                        return Some(found);
                    }
                }
                STRING_TYPE => {
                    let length = usize::from(self.u16()?);
                    let units = (0..length).map(|_| self.u16()).collect::<Option<Vec<u16>>>()?;
                    if id == LINK_ITEM {
                        return Some(String::from_utf16_lossy(&units));
                    }
                }
                // Other item types have sizes this reader does not know.
                _ => return None,
            }
        }
        None
    }
}

/// A link on an object: where it leads (the command's target), its 대상 종류 and 여는 방법.
pub(crate) type ObjectLink = (String, u32, u32);

impl EngineDocument {
    /// The hyperlink a body picture or drawing object carries; none without one.
    pub(crate) fn body_object_link(&self, address: BodyObjectAddress) -> Option<ObjectLink> {
        let paragraph = super::body_paragraph(&self.core, address.anchor)?;
        let command = match paragraph.controls.get(address.control)? {
            Control::Picture(picture) => picture.href.clone().filter(|href| !href.trim().is_empty()),
            Control::Shape(_) => None,
            _ => return None,
        };
        let command = command.or_else(|| {
            paragraph.ctrl_data_records.get(address.control)?.as_deref().and_then(ctrl_data_link)
        })?;
        let link = LinkCommand::parse(&command)?;
        Some((link.target, link.target_type, link.open))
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
    use crate::{BodyParagraph, DocumentFormat, NewDocument, PageLength};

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
