use jueony_editor_native::{
    CellParagraph, DocumentError, DocumentFormat, Paragraph, TextPosition,
    field_editing::CellInputFieldAddress, open,
};
use std::io::{Cursor, Read, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

fn fixture() -> Vec<u8> {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let anchor = Paragraph { section: 0, index: 0 };
    let text = editor.replace_text(jueony_editor_native::ReplaceText {
        version: blank,
        range: jueony_editor_native::TextRange { paragraph: anchor, bytes: 0..0 },
        replacement: "본문",
    }).unwrap();
    let split = editor.split_paragraph(text, TextPosition { paragraph: anchor, byte: "본문".len() }).unwrap();
    let version = editor.insert_table(split.version, split.caret, 1, 2).unwrap();
    let bytes = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let mut input = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        output.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        if entry.name() != "Contents/section0.xml" {
            std::io::copy(&mut entry, &mut output).unwrap();
            continue;
        }
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let cells: Vec<_> = tree.descendants().filter(|node| node.has_tag_name("tc"))
            .map(|cell| cell.descendants().find(|node| node.has_tag_name("run")).unwrap().range())
            .collect();
        assert_eq!(cells.len(), 2);
        for (column, span) in cells.into_iter().enumerate().rev() {
            let id = column + 10;
            xml.replace_range(span, &format!(
                r#"<hp:run charPrIDRef="0"><hp:t>앞</hp:t><hp:ctrl><hp:fieldBegin id="{id}" type="CLICK_HERE" name="시험{id}" editable="1" dirty="1"><hp:parameters cnt="1" name=""><hp:stringParam name="Command">Clickhere:set:44:Direction:wstring:2:입력 HelpState:wstring:0:  </hp:stringParam></hp:parameters></hp:fieldBegin></hp:ctrl><hp:t>가😀나</hp:t><hp:ctrl><hp:fieldEnd beginIDRef="{id}"/></hp:ctrl><hp:t>뒤</hp:t></hp:run>"#
            ));
        }
        output.write_all(xml.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn root_cell_input_field_read_survives_same_format_reopen() {
    let mut editor = open();
    let source = editor.open_document(&fixture()).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let first_bytes = editor.encode_document(source, format).unwrap();
        let mut reader = open();
        let first = reader.open_document(&first_bytes).unwrap();
        let anchor = Paragraph { section: 0, index: 0 };
        let table = reader.tables(first, Paragraph { index: 1, ..anchor }).unwrap()[0];
        let addresses = [0, 1].map(|column| CellInputFieldAddress {
            paragraph: CellParagraph { table, row: 0, column, paragraph: 0 },
            control: 0,
            field_id: u32::from(column) + 10,
        });
        for address in addresses {
            let field = reader.cell_input_field(first, address).unwrap();
            assert_eq!((field.address, field.bytes, field.value), (address, 3..13, "가😀나"));
            let neighbor = CellParagraph { column: 1 - address.paragraph.column, ..address.paragraph };
            assert!(reader.cell_input_field(first, CellInputFieldAddress { paragraph: neighbor, ..address }).is_err());
            assert!(reader.cell_input_field(first, CellInputFieldAddress { field_id: 0, ..address }).is_err());
        }
        let saved = reader.encode_document(first, format).unwrap();
        let reopened = reader.open_document(&saved).unwrap();
        assert_ne!(first.document, reopened.document);
        for address in addresses {
            let field = reader.cell_input_field(reopened, address).unwrap();
            assert_eq!((field.address, field.bytes, field.value), (address, 3..13, "가😀나"));
        }
        let changed = reader.replace_text(jueony_editor_native::ReplaceText {
            version: reopened,
            range: jueony_editor_native::TextRange { paragraph: anchor, bytes: 0..0 },
            replacement: "수정",
        }).unwrap();
        assert_ne!(changed, reopened);
        assert!(matches!(reader.cell_input_field(reopened, addresses[0]), Err(DocumentError::StaleVersion)));
    }
}
