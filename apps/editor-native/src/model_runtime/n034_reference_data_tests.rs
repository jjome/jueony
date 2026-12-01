//! N034: a table number is cited from its exact cell, and the cell or sheet coordinates reach the
//! model request unchanged. A changed or refreshed source refuses the old citation.
use std::fs;

use serde_json::{Value, json};

use super::*;
use crate::{
    CellParagraph, CellTextRange, DocumentFormat, Paragraph, ReplaceCellText, ReplaceText, TableAddress,
    TextPosition, TextRange, open,
    reference_index::{ReferenceError, ReferenceIndex},
    reference_transfer::{ReferenceTransferError, ReferenceTransferReview},
    temporary_references::{ExcelReference, TemporaryReferenceError},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceId, WorkspaceStore},
};

#[path = "../../tests/support/excel_fixture.rs"]
mod workbook_fixture;

/// Row, column and text of each cell. Only 1행 1열 holds the whole value 47,500.
const CELLS: [(u16, u16, &str); 6] = [
    (0, 0, "품목"), (0, 1, "단가"),
    (1, 0, "냉각기"), (1, 1, "47,500원"),
    (2, 0, "예비 147,500원"), (2, 1, "47,500.50원"),
];

fn workspace(store: &mut WorkspaceStore) -> WorkspaceId {
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 표 숫자" }).unwrap()
    else { panic!("workspace") };
    workspace
}

fn table_document(format: DocumentFormat) -> (Vec<u8>, TableAddress) {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let body = Paragraph { section: 0, index: 0 };
    let body_text = "2026 설비 단가";
    let mut version = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: body_text,
    }).unwrap();
    version = editor.insert_table(version, TextPosition { paragraph: body, byte: body_text.len() }, 3, 2).unwrap();
    let table = editor.tables(version, Paragraph { section: 0, index: 1 }).unwrap()[0];
    for (row, column, text) in CELLS {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: CellParagraph { table, row, column, paragraph: 0 }, bytes: 0..0 },
            replacement: text,
        }).unwrap().version;
    }
    (editor.encode_document(version, format).unwrap(), table)
}

#[test]
fn n034_table_number_is_cited_only_from_its_exact_cell_with_wire_coordinates() {
    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let workspace = workspace(&mut store);
    let model = ModelSelection::gemini("gemini-n034".into()).unwrap();
    let number = "47,500";
    for (label, format) in [("단가.hwp", DocumentFormat::Hwp), ("단가.hwpx", DocumentFormat::Hwpx)] {
        let (bytes, table) = table_document(format);
        let mut editor = open();
        let document = editor.open_document(&bytes).unwrap();
        let mut index = ReferenceIndex::new(workspace).unwrap();
        let id = index.attach(workspace, label.to_owned(), &editor, document).unwrap();

        let found = index.find(workspace, &[id], number).unwrap().citations;
        let [citation] = found.as_slice() else { panic!("{label}: {} citations", found.len()) };
        let cell = CellParagraph { table, row: 1, column: 1, paragraph: 0 };
        assert_eq!(citation.location(), DocumentSourceLocation::Cell(cell), "{label}");
        assert_eq!(citation.bytes(), 0..number.len(), "{label}");
        assert_eq!(index.read(workspace, citation).unwrap(), (label, number));
        // No answer: digits inside a longer value, or a value that is not there.
        for absent in ["7,500", "47,501", "-47,500"] {
            assert!(index.find(workspace, &[id], absent).unwrap().citations.is_empty(), "{label}: {absent}");
        }

        let review = ReferenceTransferReview::capture(&index, workspace, &model, std::slice::from_ref(citation)).unwrap();
        let data = ModelReferenceData::from_approved(review.approve().into_data(&index, Some(workspace), &model).unwrap());
        let encoded: Value = serde_json::from_str(&data.encode(&model).unwrap()).unwrap();
        assert_eq!(encoded, json!({"type": "jueony_reference_data", "citations": [{
            "label": label,
            "location": {"kind": "cell", "section": 0, "anchor_paragraph": table.anchor.index,
                "table_control": table.control, "row": 1, "column": 1, "paragraph": 0},
            "bytes": {"start": 0, "end": number.len()}, "excerpt": number,
        }]}), "{label}");

        // A refreshed source refuses the old cell citation at review and at transfer.
        let approval = ReferenceTransferReview::capture(&index, workspace, &model, std::slice::from_ref(citation))
            .unwrap().approve();
        index.refresh(workspace, id, &editor, document).unwrap();
        assert!(matches!(index.read(workspace, citation), Err(ReferenceError::StaleCitation)), "{label}");
        assert!(matches!(ReferenceTransferReview::capture(&index, workspace, &model, std::slice::from_ref(citation)),
            Err(ReferenceTransferError::StaleCitation)), "{label}");
        assert!(matches!(approval.into_data(&index, Some(workspace), &model),
            Err(ReferenceTransferError::StaleCitation)), "{label}");
        let current = index.find(workspace, &[id], number).unwrap().citations.remove(0);
        assert_eq!(current.location(), DocumentSourceLocation::Cell(cell), "{label}");
        assert_ne!(&current, citation);
    }
}

#[test]
fn n034_excel_same_amount_keeps_the_selected_sheet_and_cell_and_refuses_a_changed_workbook() {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("금액.xlsx");
    // 현행 B1 and 이전 B1 both hold 36000; the hidden sheets hold it too.
    fs::write(&path, workbook_fixture::fixture("worksheets/current.xml", "이전", "36000")).unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    workspace(&mut store);
    let book = ExcelReference::attach(&mut store, &path).unwrap();
    let (hits, more) = book.find(&mut store, "36000").unwrap();
    assert!(!more);
    assert_eq!(hits.iter().map(|hit| (hit.sheet(), hit.cell(), hit.bytes())).collect::<Vec<_>>(),
        [("이전", "B1", 0..5), ("현행", "B1", 0..5)]);
    assert!(book.find(&mut store, "36001").unwrap().0.is_empty());
    let selected = &hits[0];
    assert_ne!(&book.cite_cell(&mut store, "현행", "B1").unwrap().unwrap(), selected);

    let model = ModelSelection::gemini("gemini-n034".into()).unwrap();
    let approved = book.capture_review(&mut store, &model, selected).unwrap().approve();
    let payload = book.consume_approval(&mut store, &model, approved).unwrap().encode(&model).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&payload).unwrap(), json!({
        "type": "jueony_reference_data", "citations": [{
            "label": "금액.xlsx", "location": {"kind": "excel_cell", "sheet": "이전", "cell": "B1"},
            "bytes": {"start": 0, "end": 5}, "excerpt": "36000",
        }]
    }));

    let stale = book.capture_review(&mut store, &model, selected).unwrap().approve();
    fs::write(&path, workbook_fixture::fixture("worksheets/current.xml", "이전", "36500")).unwrap();
    assert!(matches!(book.read_citation(&mut store, selected), Err(TemporaryReferenceError::SourceChanged)));
    assert!(matches!(book.consume_approval(&mut store, &model, stale), Err(TemporaryReferenceError::SourceChanged)));
}
