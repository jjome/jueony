#![cfg(windows)]

use std::{collections::BTreeMap, io::{Cursor, Read}};

use rhwp_wrap::{
    BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange,
    new_document, open_document,
};
use roxmltree::{Document, Node};
use zip::ZipArchive;

const HEADER: &str = "http://www.hancom.co.kr/hwpml/2011/head";
const PARAGRAPH: &str = "http://www.hancom.co.kr/hwpml/2011/paragraph";
const FONT_SLOTS: [&str; 7] = ["hangul", "latin", "hanja", "japanese", "other", "symbol", "user"];
const OTHER: usize = 4;
const FACE: &str = "G113 XML Other Synthetic";

fn read_part(zip: &mut ZipArchive<Cursor<&[u8]>>, path: &str) -> String {
    let mut xml = String::new();
    zip.by_name(path).unwrap().read_to_string(&mut xml).unwrap();
    xml
}

fn font_refs(node: Node<'_, '_>) -> [u16; 7] {
    let refs = node.children().find(|node| node.has_tag_name((HEADER, "fontRef"))).unwrap();
    FONT_SLOTS.map(|slot| refs.attribute(slot).unwrap().parse().unwrap())
}

#[test]
fn g113_hwpx_other_declaration_and_run_are_linked_in_saved_xml() {
    let format = DocumentFormat::Hwpx;
    let mut seed = new_document(NewDocument::default()).unwrap();
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    let prefix = "한A";
    let selected = "📝";
    let suffix = "字끝";
    let text = format!("{prefix}{selected}{suffix}");
    let start = prefix.len();
    let end = start + selected.len();
    seed.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 },
        replacement: &text,
    }).unwrap();
    let mut target = open_document(&seed.encode(format).unwrap()).unwrap();
    let original = target.body_font_ids_at(TextPosition { paragraph, byte: start }).unwrap();
    let names = std::array::from_fn::<_, 7, _>(|slot| {
        target.font_declarations(slot).unwrap().into_iter()
            .find(|(id, _)| *id == original[slot]).unwrap().1
    });
    let mut names = names.each_ref().map(String::as_str);
    names[OTHER] = FACE;
    let mut confirmed = [false; 7];
    confirmed[OTHER] = true;
    assert!(target.add_verified_ttf_to_body_fonts(
        TextRange { paragraph, bytes: start..end }, names, confirmed,
    ).unwrap().changed);

    let saved = target.encode(format).unwrap();
    let mut zip = ZipArchive::new(Cursor::new(saved.as_slice())).unwrap();
    let header_xml = read_part(&mut zip, "Contents/header.xml");
    let section_xml = read_part(&mut zip, "Contents/section0.xml");
    let header = Document::parse(&header_xml).unwrap();
    let section = Document::parse(&section_xml).unwrap();

    let declarations: Vec<_> = header.descendants().filter(|node| {
        node.has_tag_name((HEADER, "font")) && node.attribute("face") == Some(FACE)
    }).collect();
    let [face] = declarations.as_slice() else { panic!("expected one synthetic font declaration") };
    let table = face.parent().unwrap();
    assert!(table.has_tag_name((HEADER, "fontface")));
    assert_eq!(table.attribute("lang"), Some("OTHER"));
    assert_eq!(face.attribute("type"), Some("TTF"));
    assert_eq!(face.attribute("isEmbedded"), Some("0"));
    let id_attr = face.attribute("id").unwrap();
    assert_eq!(table.children().filter(|node| {
        node.has_tag_name((HEADER, "font")) && node.attribute("id") == Some(id_attr)
    }).count(), 1);
    let mut edited = original;
    edited[OTHER] = id_attr.parse().unwrap();
    assert_ne!(edited[OTHER], original[OTHER]);

    let mut shapes = BTreeMap::new();
    for shape in header.descendants().filter(|node| node.has_tag_name((HEADER, "charPr"))) {
        let id = shape.attribute("id").unwrap();
        assert!(shapes.insert(id, font_refs(shape)).is_none(), "duplicate charPr ID {id}");
    }
    let mut actual = Vec::new();
    for para in section.root_element().children().filter(|node| node.has_tag_name((PARAGRAPH, "p"))) {
        for run in para.children().filter(|node| node.has_tag_name((PARAGRAPH, "run"))) {
            let shape = shapes[run.attribute("charPrIDRef").unwrap()];
            for text in run.children().filter(|node| node.has_tag_name((PARAGRAPH, "t"))) {
                for ch in text.text().unwrap_or_default().chars() {
                    actual.push((ch, shape));
                }
            }
        }
    }

    // The selected character identifies the stored run, independent of glyph rendering.
    let expected: Vec<_> = text.char_indices().map(|(byte, ch)| {
        (ch, if (start..end).contains(&byte) { edited } else { original })
    }).collect();
    assert_eq!(actual, expected);
}
