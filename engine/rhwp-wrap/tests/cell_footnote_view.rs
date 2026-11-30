//! G099: a footnote owned by a paragraph of a direct table cell is read whole
//! from the page it is drawn on, with its cell address and number.

use rhwp::{DocumentCore, model::control::Control, serializer::{serialize_hwp, serialize_hwpx}};
use rhwp_wrap::{
    BodyNoteError, BodyNoteKind, BodyParagraph, CellParagraph, DocumentFormat, NewDocument, PageLength, TextPosition,
    new_document, open_document,
};

const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const NOTE_FIRST: &str = "  가🙂다";
const SECOND: &str = "라😀끝";

/// A two-paragraph footnote control built by the engine for a body paragraph.
fn two_paragraph_footnote(format_seed: &[u8]) -> Control {
    let mut core = DocumentCore::from_bytes(format_seed).unwrap();
    core.insert_text_native(0, 0, 0, "본문 표시 위치").unwrap();
    let made: serde_json::Value = serde_json::from_str(&core.insert_footnote_native(0, 0, 2).unwrap()).unwrap();
    let control = usize::try_from(made["controlIdx"].as_u64().unwrap()).unwrap();
    core.insert_text_in_footnote_native(0, 0, control, 0, 2, "가🙂다").unwrap();
    // The split axis counts the automatic number slot before the first scalar.
    let logical_end = NOTE_FIRST.chars().count() + 1;
    core.split_paragraph_in_footnote_native(0, 0, control, 0, logical_end, None).unwrap();
    core.insert_text_in_footnote_native(0, 0, control, 1, 0, SECOND).unwrap();
    core.document().sections[0].paragraphs[0].controls[control].clone()
}

/// A body table of one row whose cells each own a copy of `note`.
fn table_with_cell_notes(format_seed: &[u8], note: &Control, columns: u16, protect_first: bool) -> (rhwp::model::document::Document, rhwp_wrap::TableAddress) {
    let mut document = open_document(format_seed).unwrap();
    let position = TextPosition { paragraph: BODY, byte: 0 };
    let table = document.insert_table_with_width(position, 1, columns, PageLength(20_000)).unwrap().table;
    let bytes = document.encode(DocumentFormat::Hwp).unwrap();
    let mut model = DocumentCore::from_bytes(&bytes).unwrap().document().clone();
    let Control::Table(table_control) = &mut model.sections[0].paragraphs[0].controls[table.control]
    else { panic!("table fixture") };
    if protect_first {
        table_control.cells[0].set_cell_protect(true);
    }
    for cell in &mut table_control.cells {
        let host = &mut cell.paragraphs[0];
        host.controls.push(note.clone());
        host.ctrl_data_records.push(None);
        host.char_count += 8;
        host.control_mask |= 1 << 0x11;
        host.has_para_text = true;
    }
    (model, table)
}

fn saved(model: &rhwp::model::document::Document, format: DocumentFormat) -> Vec<u8> {
    match format {
        DocumentFormat::Hwp => serialize_hwp(model).unwrap(),
        DocumentFormat::Hwpx => serialize_hwpx(model).unwrap(),
    }
}

#[test]
fn g099_two_paragraph_footnote_in_a_direct_cell_is_read_with_its_cell_in_both_formats() {
    let format_seed = new_document(NewDocument::default()).unwrap().encode(DocumentFormat::Hwp).unwrap();
    let note = two_paragraph_footnote(&format_seed);
    let (model, table) = table_with_cell_notes(&format_seed, &note, 1, false);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let document = open_document(&saved(&model, format)).unwrap();
        let reopened = open_document(&document.encode(format).unwrap()).unwrap();
        let before = reopened.encode(format).unwrap();
        let view = reopened.page_cell_footnote_view(0).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
        assert_eq!(view.cell, CellParagraph { table, row: 0, column: 0, paragraph: 0 });
        assert_eq!(view.control, 0);
        assert_eq!(view.number, 1);
        assert_eq!(view.text, [NOTE_FIRST, SECOND].join("\r\n"));
        assert_eq!(view.style_fingerprints.len(), 2);
        assert_eq!(reopened.page_cell_footnote_view(1), Err(BodyNoteError::UnsupportedContent));
        assert_eq!(reopened.encode(format).unwrap(), before);
    }
}

#[test]
fn g099_cell_footnotes_beside_another_note_in_protected_cells_or_in_the_body_are_refused() {
    let format_seed = new_document(NewDocument::default()).unwrap().encode(DocumentFormat::Hwp).unwrap();
    let note = two_paragraph_footnote(&format_seed);
    let unsupported = Err(BodyNoteError::UnsupportedContent);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        // Two cells with a footnote each put two notes on the page.
        let (pair, _) = table_with_cell_notes(&format_seed, &note, 2, false);
        assert_eq!(open_document(&saved(&pair, format)).unwrap().page_cell_footnote_view(0), unsupported);
        // A protected cell offers no read.
        let (protected, _) = table_with_cell_notes(&format_seed, &note, 1, true);
        assert_eq!(open_document(&saved(&protected, format)).unwrap().page_cell_footnote_view(0), unsupported);
        // A body footnote is not a cell footnote.
        let mut body = open_document(&format_seed).unwrap();
        let mut core = DocumentCore::from_bytes(&body.encode(format).unwrap()).unwrap();
        core.insert_text_native(0, 0, 0, "본문").unwrap();
        let bytes = match format {
            DocumentFormat::Hwp => serialize_hwp(core.document()).unwrap(),
            DocumentFormat::Hwpx => serialize_hwpx(core.document()).unwrap(),
        };
        body = open_document(&bytes).unwrap();
        let note = body.add_body_note(TextPosition { paragraph: BODY, byte: "본".len() }, BodyNoteKind::Footnote).unwrap();
        assert_eq!(note.kind, BodyNoteKind::Footnote);
        assert_eq!(body.page_cell_footnote_view(0), unsupported);
    }
}
