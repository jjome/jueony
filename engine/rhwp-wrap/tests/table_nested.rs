use rhwp::{model::control::Control, DocumentCore};
use rhwp_wrap::{
    open_document, BodyParagraph, CellParagraph, DocumentFormat, NestedTableAddress,
    PageRange, TableAddress, TableStructureError,
};

const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
const INPUT: &str = r#"<table style="width:480px"><tr><td style="width:360px">바깥본문
<table style="width:240px">
  <tr><td style="width:80px">왼쪽</td><td style="width:160px"><b>오른쪽</b></td></tr>
  <tr><td style="width:80px">폭기준</td><td style="width:160px">나머지</td></tr>
</table></td><td style="width:120px">이웃셀</td></tr></table><p>다음본문</p>"#;

fn locate(bytes: &[u8]) -> NestedTableAddress {
    let core = DocumentCore::from_bytes(bytes).unwrap();
    for (paragraph, host) in core.document().sections[0].paragraphs.iter().enumerate() {
        for (control, outer) in host.controls.iter().enumerate() {
            let Control::Table(outer) = outer else { continue; };
            let table = TableAddress { anchor: BodyParagraph { section: 0, paragraph }, control };
            let cell = &outer.cells[0];
            for (paragraph, line) in cell.paragraphs.iter().enumerate() {
                if let Some(control) = line.controls.iter().position(|control| matches!(control, Control::Table(_))) {
                    let parent = CellParagraph { table, row: cell.row, column: cell.col, paragraph };
                    return NestedTableAddress { parent, control };
                }
            }
        }
    }
    panic!("fixture has no nested table");
}

fn assert_nested(bytes: &[u8], merged: bool) {
    let core = DocumentCore::from_bytes(bytes).unwrap();
    let address = locate(bytes);
    let parent = address.parent;
    let host = &core.document().sections[0].paragraphs[parent.table.anchor.paragraph];
    let Control::Table(outer) = &host.controls[parent.table.control] else { panic!("outer table missing"); };
    let Control::Table(inner) = &outer.cells[0].paragraphs[parent.paragraph].controls[address.control]
    else { panic!("inner table missing"); };
    let left = &inner.cells[inner.cell_index_at(0, 0).unwrap()];
    let right = &inner.cells[inner.cell_index_at(0, 1).unwrap()];
    let witness = &inner.cells[inner.cell_index_at(1, 0).unwrap()];
    let other = &inner.cells[inner.cell_index_at(1, 1).unwrap()];
    assert_eq!(witness.paragraphs[0].text, "폭기준");
    assert_eq!(other.paragraphs[0].text, "나머지");
    assert!(witness.width < other.width, "fixture must have unequal track widths");
    assert_eq!(left.paragraphs[0].text, "왼쪽");
    assert_eq!(left.paragraphs[1].text, "오른쪽");
    assert_eq!(left.col_span, if merged { 2 } else { 1 });
    if merged {
        assert_eq!(left.width, witness.width + other.width);
    } else {
        assert_eq!((left.width, right.width), (witness.width, other.width));
        assert!(right.paragraphs[0].text.is_empty());
    }
    assert!(outer.cells[0].paragraphs.iter().any(|paragraph| paragraph.text.contains("바깥본문")));
    assert_eq!(outer.cells[1].paragraphs[0].text, "이웃셀");
    let doc = open_document(bytes).unwrap();
    let layout = doc.layout(PageRange(0..1)).unwrap();
    assert!(layout.pages[0].text.iter().any(|run| run.text == "다음본문"));
}

#[test]
fn nested_horizontal_merge_and_split_preserve_unequal_tracks_and_outer_content() {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    core.paste_html_native(0, 0, 0, INPUT).unwrap();
    let source = core.export_hwpx_native().unwrap();
    let mut document = open_document(&source).unwrap();
    let address = locate(&source);
    assert_eq!(document.nested_tables_in_cell(address.parent).unwrap(), [address]);
    document.merge_nested_table_cells(address, 0, 0, 1).unwrap();
    for format in FORMATS {
        let merged = document.encode(format).unwrap();
        assert_nested(&merged, true);
        let address = locate(&merged);
        let mut reopened = open_document(&merged).unwrap();
        let before = FORMATS.map(|format| reopened.encode(format).unwrap());
        assert_eq!(reopened.split_nested_table_cell(address, 0, 1), Err(TableStructureError::UnsupportedContent));
        assert_eq!(FORMATS.map(|format| reopened.encode(format).unwrap()), before);
        // The split plan itself is valid in both formats.
        assert!(reopened.can_edit_nested_table_span(address, 0, 0, None), "{format:?}: split plan");
        match (format, reopened.split_nested_table_cell(address, 0, 0)) {
            (_, Ok(())) => assert_nested(&reopened.encode(format).unwrap(), false),
            // Since the HWP drift guard (411cbf817), a reopened HWP span edit is applied only when
            // its same-format save reopens to the live layout. Host-row spacing is preserved only for
            // a one-row inline outer table in the section's first paragraph (a198f7661). This pasted
            // fixture was not built to that shape, so the edit may roll back. It must then leave no change.
            (DocumentFormat::Hwp, Err(TableStructureError::UpdateFailed)) => {
                assert_eq!(FORMATS.map(|format| reopened.encode(format).unwrap()), before,
                    "HWP: a rolled-back split must not change the document");
                eprintln!("HWP: split rolled back by the same-format reopen layout check");
            }
            (format, Err(error)) => panic!("{format:?}: nested split failed: {error:?}"),
        }
    }
}
