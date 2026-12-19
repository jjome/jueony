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

/// A body table of one row whose cells each own a copy of `note`, numbered
/// from 1 in cell order.
fn table_with_cell_notes(format_seed: &[u8], note: &Control, columns: u16, protect_first: bool) -> (rhwp::model::document::Document, rhwp_wrap::TableAddress) {
    let mut document = open_document(format_seed).unwrap();
    let position = TextPosition { paragraph: BODY, byte: 0 };
    let table = document.insert_table_with_width(position, 1, columns, PageLength(20_000)).unwrap().table;
    let bytes = document.encode(DocumentFormat::Hwp).unwrap();
    let mut model = DocumentCore::from_bytes(&bytes).unwrap().document().clone();
    put_cell_notes(&mut model, table, note, protect_first, 1);
    (model, table)
}

/// Puts a copy of `note` in the first paragraph of each cell of `table`,
/// numbered from `first_number` in cell order.
fn put_cell_notes(
    model: &mut rhwp::model::document::Document, table: rhwp_wrap::TableAddress, note: &Control, protect_first: bool,
    first_number: u16,
) {
    let Control::Table(table_control) = &mut model.sections[0].paragraphs[table.anchor.paragraph].controls[table.control]
    else { panic!("table fixture") };
    if protect_first {
        table_control.cells[0].set_cell_protect(true);
    }
    for (index, cell) in table_control.cells.iter_mut().enumerate() {
        let mut numbered = note.clone();
        let Control::Footnote(footnote) = &mut numbered else { panic!("footnote fixture") };
        footnote.number = first_number + u16::try_from(index).unwrap();
        let host = &mut cell.paragraphs[0];
        host.controls.push(numbered);
        host.ctrl_data_records.push(None);
        host.char_count += 8;
        host.control_mask |= 1 << 0x11;
        host.has_para_text = true;
    }
}

/// A body paragraph with a two-paragraph footnote numbered 1, followed by a
/// paragraph holding a one-cell table whose cell owns a copy of `note` numbered 2.
fn body_note_beside_cell_note(format_seed: &[u8], note: &Control) -> (rhwp::model::document::Document, rhwp_wrap::TableAddress) {
    const TEXT: &str = "본문 표시 위치";
    let mut core = DocumentCore::from_bytes(format_seed).unwrap();
    core.insert_text_native(0, 0, 0, TEXT).unwrap();
    core.split_paragraph_native(0, 0, TEXT.chars().count(), None).unwrap();
    let made: serde_json::Value = serde_json::from_str(&core.insert_footnote_native(0, 0, 2).unwrap()).unwrap();
    let control = usize::try_from(made["controlIdx"].as_u64().unwrap()).unwrap();
    core.insert_text_in_footnote_native(0, 0, control, 0, 2, "가🙂다").unwrap();
    core.split_paragraph_in_footnote_native(0, 0, control, 0, NOTE_FIRST.chars().count() + 1, None).unwrap();
    core.insert_text_in_footnote_native(0, 0, control, 1, 0, SECOND).unwrap();
    let mut document = open_document(&serialize_hwp(core.document()).unwrap()).unwrap();
    let position = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 1 }, byte: 0 };
    let table = document.insert_table_with_width(position, 1, 1, PageLength(20_000)).unwrap().table;
    let bytes = document.encode(DocumentFormat::Hwp).unwrap();
    let mut model = DocumentCore::from_bytes(&bytes).unwrap().document().clone();
    put_cell_notes(&mut model, table, note, false, 2);
    (model, table)
}

const CELL_TEXT: &str = "셀 글";

/// Like `table_with_cell_notes`, but each cell keeps a plain paragraph
/// `CELL_TEXT` after the empty paragraph that owns the note. A caret can stand
/// only in that plain paragraph, since a paragraph with a control takes none.
fn table_with_cell_notes_and_text(format_seed: &[u8], note: &Control, columns: u16) -> (rhwp::model::document::Document, rhwp_wrap::TableAddress) {
    let mut document = open_document(format_seed).unwrap();
    let position = TextPosition { paragraph: BODY, byte: 0 };
    let table = document.insert_table_with_width(position, 1, columns, PageLength(20_000)).unwrap().table;
    let mut core = DocumentCore::from_bytes(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
    for cell in 0..usize::from(columns) {
        core.insert_text_in_cell_native(0, table.anchor.paragraph, table.control, cell, 0, 0, CELL_TEXT).unwrap();
        // Splitting at the start leaves an empty paragraph for the note before the text.
        core.split_paragraph_in_cell_native(0, table.anchor.paragraph, table.control, cell, 0, 0, None).unwrap();
    }
    let mut model = core.document().clone();
    put_cell_notes(&mut model, table, note, false, 1);
    (model, table)
}

/// Writes a fixture for the Win32 cell footnote tests when the export folder is named.
fn export_fixture(name: &str, bytes: &[u8]) {
    use std::io::Write;
    let Some(directory) = std::env::var_os("JUEONY_G099_CELL_FOOTNOTE_FIXTURES") else { return };
    let directory = std::path::PathBuf::from(directory);
    assert!(directory.is_absolute() && directory.is_dir());
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(directory.join(name)).unwrap();
    file.write_all(bytes).unwrap();
    file.sync_all().unwrap();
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
        let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        export_fixture(&format!("cell-two-paragraph-note.{extension}"), &before);
    }
}

/// Footnotes of two cells on one page, and a cell footnote beside a body
/// footnote, are read by owner in page order; the sole-note read refuses both.
#[test]
fn g099_cell_footnotes_sharing_a_page_are_read_by_owner_in_both_formats() {
    let format_seed = new_document(NewDocument::default()).unwrap().encode(DocumentFormat::Hwp).unwrap();
    let note = two_paragraph_footnote(&format_seed);
    let text = [NOTE_FIRST, SECOND].join("\r\n");
    let (pair, pair_table) = table_with_cell_notes(&format_seed, &note, 2, false);
    let (mixed, mixed_table) = body_note_beside_cell_note(&format_seed, &note);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        let document = open_document(&saved(&pair, format)).unwrap();
        let before = document.encode(format).unwrap();
        let views = document.page_cell_footnote_views(0).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
        assert_eq!(views.iter().map(|view| (view.cell, view.control, view.number)).collect::<Vec<_>>(), vec![
            (CellParagraph { table: pair_table, row: 0, column: 0, paragraph: 0 }, 0, 1),
            (CellParagraph { table: pair_table, row: 0, column: 1, paragraph: 0 }, 0, 2),
        ]);
        assert!(views.iter().all(|view| view.text == text && view.style_fingerprints.len() == 2));
        assert_eq!(document.page_cell_footnote_view(0), Err(BodyNoteError::UnsupportedContent));
        assert_eq!(document.page_cell_footnote_views(1), Err(BodyNoteError::UnsupportedContent));
        assert_eq!(document.encode(format).unwrap(), before);
        export_fixture(&format!("cell-pair-notes.{extension}"), &before);

        let document = open_document(&saved(&mixed, format)).unwrap();
        let before = document.encode(format).unwrap();
        let [view] = <[_; 1]>::try_from(document.page_cell_footnote_views(0).unwrap()).unwrap();
        assert_eq!((view.cell, view.control, view.number, view.text.as_str()),
            (CellParagraph { table: mixed_table, row: 0, column: 0, paragraph: 0 }, 0, 2, text.as_str()));
        let body = document.body_notes(BODY).unwrap().into_iter()
            .find(|note| note.kind == BodyNoteKind::Footnote && note.paragraph == 0).unwrap();
        assert_eq!(document.two_paragraph_footnote_view(0, body), Ok(Some(text.clone())));
        assert_eq!(document.page_cell_footnote_view(0), Err(BodyNoteError::UnsupportedContent));
        assert_eq!(document.encode(format).unwrap(), before);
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

/// Footnote cells that also hold a plain paragraph keep that paragraph
/// readable for a caret, and their notes are read by owner as before.
#[test]
fn g099_cell_footnotes_beside_plain_cell_paragraphs_in_both_formats() {
    let format_seed = new_document(NewDocument::default()).unwrap().encode(DocumentFormat::Hwp).unwrap();
    let note = two_paragraph_footnote(&format_seed);
    let text = [NOTE_FIRST, SECOND].join("\r\n");
    let (model, table) = table_with_cell_notes_and_text(&format_seed, &note, 2);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        let document = open_document(&saved(&model, format)).unwrap();
        let before = document.encode(format).unwrap();
        let views = document.page_cell_footnote_views(0).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
        assert_eq!(views.iter().map(|view| (view.cell, view.control, view.number)).collect::<Vec<_>>(), vec![
            (CellParagraph { table, row: 0, column: 0, paragraph: 0 }, 0, 1),
            (CellParagraph { table, row: 0, column: 1, paragraph: 0 }, 0, 2),
        ]);
        assert!(views.iter().all(|view| view.text == text));
        for column in [0, 1] {
            let plain = CellParagraph { table, row: 0, column, paragraph: 1 };
            assert_eq!(document.cell_paragraph_text(plain).ok(), Some(CELL_TEXT), "{format:?}");
            // The paragraph holding the note takes the caret too since 12-18 (its mark is no text).
            assert!(document.cell_paragraph_text(CellParagraph { paragraph: 0, ..plain }).is_ok());
        }
        assert_eq!(document.encode(format).unwrap(), before);
        export_fixture(&format!("cell-pair-notes-with-text.{extension}"), &before);
    }
}

/// A one-cell table whose first cell paragraph owns two copies of `note`,
/// numbered 1 and 2, followed by the plain paragraph `CELL_TEXT` for a caret.
fn cell_with_two_notes(format_seed: &[u8], note: &Control) -> (rhwp::model::document::Document, rhwp_wrap::TableAddress) {
    let (mut model, table) = table_with_cell_notes_and_text(format_seed, note, 1);
    let Control::Table(table_control) = &mut model.sections[0].paragraphs[table.anchor.paragraph].controls[table.control]
    else { panic!("table fixture") };
    let mut second = note.clone();
    let Control::Footnote(footnote) = &mut second else { panic!("footnote fixture") };
    footnote.number = 2;
    let host = &mut table_control.cells[0].paragraphs[0];
    host.controls.push(second);
    host.ctrl_data_records.push(None);
    host.char_count += 8;
    host.control_mask |= 1 << 0x11;
    host.has_para_text = true;
    (model, table)
}

/// Two footnotes owned by one cell paragraph are both read, in control order,
/// so a next-note command can reach the second.
#[test]
fn g099_two_footnotes_in_one_cell_paragraph_are_read_in_order_in_both_formats() {
    let format_seed = new_document(NewDocument::default()).unwrap().encode(DocumentFormat::Hwp).unwrap();
    let note = two_paragraph_footnote(&format_seed);
    let text = [NOTE_FIRST, SECOND].join("\r\n");
    let (model, table) = cell_with_two_notes(&format_seed, &note);
    let owner = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        let document = open_document(&saved(&model, format)).unwrap();
        let before = document.encode(format).unwrap();
        let views = document.page_cell_footnote_views(0).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
        assert_eq!(views.iter().map(|view| (view.cell, view.control, view.number)).collect::<Vec<_>>(),
            vec![(owner, 0, 1), (owner, 1, 2)]);
        assert!(views.iter().all(|view| view.text == text));
        assert_eq!(document.cell_paragraph_text(CellParagraph { paragraph: 1, ..owner }).ok(), Some(CELL_TEXT));
        assert_eq!(document.page_cell_footnote_view(0), Err(BodyNoteError::UnsupportedContent));
        assert_eq!(document.encode(format).unwrap(), before);
        export_fixture(&format!("cell-two-notes-one-paragraph.{extension}"), &before);
    }
}
