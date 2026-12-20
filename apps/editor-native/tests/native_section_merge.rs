use jueony_editor_native::{DocumentError, DocumentFormat, PageLength, Paragraph, TextPosition, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};

#[test]
fn approved_merge_preserves_original_boundary_in_both_formats() {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let at = |section, paragraph, text: &str| rhwp_wrap::TextPosition {
        paragraph: BodyParagraph { section, paragraph }, byte: text.len(),
    };
    let mut replace = |section, paragraph, text| {
        fixture.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: BodyParagraph { section, paragraph }, bytes: 0..0 },
            replacement: text,
        }).unwrap();
    };
    replace(0, 0, "앞문단앞🙂뒤");
    fixture.insert_page_break(at(0, 0, "앞문단")).unwrap();
    fixture.insert_section_break(at(0, 1, "앞🙂")).unwrap();
    fixture.insert_page_break(at(1, 0, "뒤")).unwrap();
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: BodyParagraph { section: 1, paragraph: 1 }, bytes: 0..0 },
        replacement: "뒷문단보존구역",
    }).unwrap();
    fixture.insert_section_break(at(1, 1, "뒷문단")).unwrap();
    let mut paper = fixture.section_page_setup(2).unwrap();
    paper.paper_width.0 += 100;
    fixture.set_section_page_setup(2, paper).unwrap();

    let scratch = tempfile::tempdir().unwrap();
    for (wire, format, ext) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let mut editor = open();
        let input = scratch.path().join(format!("source.{ext}"));
        let input_bytes = fixture.encode(wire).unwrap();
        std::fs::write(&input, &input_bytes).unwrap();
        let version = editor.open_file(input.clone()).unwrap();
        let original = editor.encode_document(version, format).unwrap();
        let layout = editor.page_layout(version, 0..5).unwrap();
        assert_eq!(layout.total_pages, 5);
        let left = editor.section_page_setup(version, 0).unwrap();
        let neighbor = editor.section_page_setup(version, 2).unwrap();
        assert_ne!(left, neighbor);
        assert!(matches!(editor.preview_section_merge(version, 0), Err(DocumentError::InvalidRange)));

        let cancelled = editor.preview_section_merge(version, 1).unwrap();
        drop(cancelled);
        assert_eq!(editor.encode_document(version, format).unwrap(), original);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        let wrong = editor.preview_section_merge(version, 1).unwrap();
        assert_eq!(editor.apply_section_merge(wrong, version, 2), Err(DocumentError::StaleVersion));
        let foreign = editor.preview_section_merge(version, 1).unwrap();
        assert_eq!(open().apply_section_merge(foreign, version, 1), Err(DocumentError::StaleVersion));

        let start = TextPosition { paragraph: Paragraph { section: 0, index: 1 }, byte: 0 };
        let changed = editor.open_document(&original).unwrap();
        let stale = editor.preview_section_merge(changed, 1).unwrap();
        let revised = editor.paste_body(changed, start, start, "!").unwrap().version;
        let revised_bytes = editor.encode_document(revised, format).unwrap();
        assert_eq!(editor.apply_section_merge(stale, changed, 1), Err(DocumentError::StaleVersion));
        assert_eq!(editor.encode_document(revised, format).unwrap(), revised_bytes);

        let table = editor.open_document(&original).unwrap();
        let table = editor.insert_table(table, start, 1, 1).unwrap();
        let note = editor.open_document(&original).unwrap();
        let note = editor.add_body_note(note, start, jueony_editor_native::note_editing::BodyNoteKind::Footnote).unwrap().version;
        let bookmark = editor.open_document(&original).unwrap();
        let right_start = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
        let bookmark = editor.add_body_bookmark(bookmark, right_start, "보호").unwrap().version;
        let columns = editor.open_document(&original).unwrap();
        let columns = editor.set_section_columns(columns, 0, 2, PageLength(1200)).unwrap();

        // Sections that hold a table, a note, a bookmark or columns join as well.
        for (label, held) in [("table", table), ("note", note), ("bookmark", bookmark), ("columns", columns)] {
            let bytes = editor.encode_document(held, format).unwrap();
            let joined = editor.merge_section_boundary(held, 1).unwrap();
            let wire = editor.encode_document(joined.version, format).unwrap();
            let again = editor.open_document(&wire).unwrap();
            let text = editor.paragraph(again, Paragraph { section: 1, index: 0 });
            assert_eq!(text, Ok("보존구역"), "{format:?} {label}");
            if label == "columns" {
                assert_eq!(editor.section_columns(again, 0), Ok((2, PageLength(1200))), "{format:?}");
            }
            let undone = editor.undo(joined.version).unwrap();
            assert_eq!(editor.encode_document(undone, format).unwrap(), bytes, "{format:?} {label}");
        }

        let review = editor.preview_section_merge(version, 1).unwrap();
        let edit = editor.apply_section_merge(review, version, 1).unwrap();
        assert_eq!(edit.version.revision, version.revision + 1);
        assert_eq!(edit.caret, TextPosition { byte: "앞🙂".len(), ..start });
        let path = scratch.path().join(format!("approved-merge.{ext}"));
        editor.save_new_file(edit.version, path.clone()).unwrap();
        let saved = std::fs::read(&path).unwrap();
        let reopened = editor.open_file(path).unwrap();
        for (section, index, text) in [(0, 0, "앞문단"), (0, 1, "앞🙂뒤"), (0, 2, "뒷문단"), (1, 0, "보존구역")] {
            assert_eq!(editor.paragraph(reopened, Paragraph { section, index }).unwrap(), text);
        }
        assert_eq!(editor.section_page_setup(reopened, 0).unwrap(), left);
        assert_eq!(editor.section_page_setup(reopened, 1).unwrap(), neighbor);
        let after = editor.page_layout(reopened, 0..4).unwrap();
        assert_eq!(after.total_pages, 4);
        assert_eq!(editor.caret_rect(edit.version, edit.caret), editor.caret_rect(reopened, edit.caret));
        assert_eq!(after.pages[0], layout.pages[0]);
        let mut shifted = layout.pages[4].clone();
        shifted.index = 3;
        assert_eq!(after.pages[3], shifted);
        let undone = editor.undo(edit.version).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), original);
        assert_eq!(editor.page_layout(undone, 0..5).unwrap(), layout);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), saved);
        assert_eq!(std::fs::read(input).unwrap(), input_bytes);
        println!("{format:?}: file reopen, right-side protection, caret and Undo/Redo passed");
    }
}


#[test]
fn approved_merge_moves_the_table_below_right_boundary() {
    use jueony_editor_native::{CellParagraph, CellTextRange, ReplaceCellText, TableAddress};

    let scratch = tempfile::tempdir().unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = open();
        let first = Paragraph { section: 0, index: 0 };
        let at = |section, index, byte| TextPosition { paragraph: Paragraph { section, index }, byte };
        let source = editor.create_document().unwrap();
        let source = editor.paste_body(source, at(0, 0, 0), at(0, 0, 0), "왼쪽오른쪽이웃").unwrap().version;
        let source = editor.insert_section_break(source, at(0, 0, "왼쪽".len())).unwrap().version;
        let source = editor.insert_section_break(source, at(1, 0, "오른쪽".len())).unwrap().version;
        let source = editor.split_paragraph(source, at(1, 0, "오른쪽".len())).unwrap().version;
        let created = editor.insert_table_with_width(source, at(1, 1, 0), 2, 2, PageLength(18_000)).unwrap();
        let table = created.table;
        assert_eq!(table, TableAddress { anchor: at(1, 1, 0).paragraph, control: 0 });
        let cells = ["가", "나", "다", "라"];
        let cell_at = |table, index| CellParagraph { table, row: index / 2, column: index % 2, paragraph: 0 };
        let mut source = created.version;
        for (index, text) in cells.into_iter().enumerate() {
            source = editor.replace_cell_text(ReplaceCellText {
                version: source,
                range: CellTextRange { paragraph: cell_at(table, index as u16), bytes: 0..0 },
                replacement: text,
            }).unwrap().version;
        }
        let mut neighbor_paper = editor.section_page_setup(source, 2).unwrap();
        neighbor_paper.paper_width.0 += 100;
        let source = editor.set_section_page_setup(source, 2, neighbor_paper).unwrap();
        let path = scratch.path().join(format!("table-input.{ext}"));
        let input = editor.encode_document(source, format).unwrap();
        std::fs::write(&path, &input).unwrap();
        let source = editor.open_file(path.clone()).unwrap();
        let before = editor.encode_document(source, format).unwrap();
        let left = editor.section_page_setup(source, 0).unwrap();
        let layout = editor.page_layout(source, 0..3).unwrap();
        assert_eq!(layout.pages[1].table_cells.len(), 4);
        let sizes: Vec<_> = (0..4).map(|index| editor.table_cell_size(source, cell_at(table, index)).unwrap()).collect();

        let merged_cells = editor.open_document(&input).unwrap();
        let merged_cells = editor.edit_table_span(merged_cells, table, jueony_editor_native::TableSpanEdit::Merge {
            start: (0, 0), end: (0, 1),
        }).unwrap();
        let row_break = editor.open_document(&input).unwrap();
        let row_break = editor.set_table_page_break(row_break, table, jueony_editor_native::TablePageBreak::Cell).unwrap();
        for held in [merged_cells, row_break] {
            let count = editor.page_layout(held, 1..2).unwrap().pages[0].table_cells.len();
            assert!(count >= 2, "{format:?}");
            let bytes = editor.encode_document(held, format).unwrap();
            let joined = editor.merge_section_boundary(held, 1).unwrap();
            let wire = editor.encode_document(joined.version, format).unwrap();
            let again = editor.open_document(&wire).unwrap();
            assert_eq!(editor.page_layout(again, 0..1).unwrap().pages[0].table_cells.len(), count, "{format:?}");
            let undone = editor.undo(joined.version).unwrap();
            assert_eq!(editor.encode_document(undone, format).unwrap(), bytes);
        }

        let approval = editor.preview_section_merge(source, 1).unwrap_or_else(|e| panic!("{format:?} preflight: {e:?}"));
        let edit = editor.apply_section_merge(approval, source, 1).unwrap_or_else(|e| panic!("{format:?} apply: {e:?}"));
        assert_eq!(edit.caret, at(0, 0, "왼쪽".len()));
        let output = scratch.path().join(format!("table-output.{ext}"));
        editor.save_new_file(edit.version, output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        let moved = TableAddress { anchor: at(0, 1, 0).paragraph, ..table };
        assert_eq!(editor.tables(reopened, moved.anchor).unwrap(), vec![moved]);
        assert_eq!(editor.paragraph(reopened, first), Ok("왼쪽오른쪽"));
        assert_eq!(editor.section_page_setup(reopened, 0), Ok(left));
        assert_eq!(editor.section_page_setup(reopened, 1), Ok(neighbor_paper));
        let after = editor.page_layout(reopened, 0..2).unwrap();
        assert_eq!(after.total_pages, 2);
        let mut neighbor = layout.pages[2].clone();
        neighbor.index = 1;
        assert_eq!(after.pages[1], neighbor);
        assert_eq!(after.pages[0].table_cells.len(), 4);
        for (index, text) in cells.into_iter().enumerate() {
            assert_eq!(editor.cell_paragraph(reopened, cell_at(moved, index as u16)), Ok(text));
            assert_eq!(editor.table_cell_size(reopened, cell_at(moved, index as u16)).unwrap(), sizes[index]);
        }
        let undone = editor.undo(edit.version).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), before);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(path).unwrap(), input);
        println!("{format:?}: table owner, four cells, disk reopen and Undo verified");
    }
}
