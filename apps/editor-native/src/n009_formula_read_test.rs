use super::*;
use crate::{CellTextRange, TableFormulaFill, TablePrecision};
use std::io::{Cursor, Read, Write};

fn protect_cell(input: &[u8], index: usize) -> Vec<u8> {
    rewrite_section(input, |mut xml| {
        let tc = xml.match_indices("<hp:tc ").nth(index).unwrap().0;
        let end = tc + xml[tc..].find('>').unwrap();
        let attrs = xml[tc..end].replace("protect=\"0\"", "protect=\"1\"");
        assert_ne!(attrs, xml[tc..end]);
        xml.replace_range(tc..end, &attrs);
        xml
    })
}

fn rewrite_section(input: &[u8], rewrite: impl Fn(String) -> String) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        output.start_file(entry.name(), zip::write::SimpleFileOptions::default()
            .compression_method(entry.compression())).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Contents/section0.xml" {
            bytes = rewrite(String::from_utf8(bytes).unwrap()).into_bytes();
        }
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn n009_formula_read_compares_cells_and_rejects_unsupported_targets() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let anchor = Paragraph { section: 0, index: 0 };
    let initial = editor.insert_table(blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 3).unwrap();
    let table = editor.tables(initial, anchor).unwrap()[0];
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    let mut version = initial;
    for (row, column, replacement) in [(0, 0, "2"), (1, 0, "3"), (0, 1, "9"), (1, 1, "5")] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell(row, column), bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    let plain_bytes = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let protected_bytes = protect_cell(&plain_bytes, 0);
    let protected = editor.open_document(&protected_bytes).unwrap();
    let version = editor.open_document(&plain_bytes).unwrap();
    let formula_source = editor.open_document(&plain_bytes).unwrap();
    let formula = editor.fill_table_formulas(formula_source, TableFormulaFill {
        first: cell(0, 1), through: (0, 1), template: "=SUM(A1:A2)",
        precision: TablePrecision::Integer, group_thousands: false,
    }).unwrap();
    let blocked_bytes = protect_cell(&editor.encode_document(formula, DocumentFormat::Hwpx).unwrap(), 2);
    let blocked = editor.open_document(&blocked_bytes).unwrap();
    let reversed_bytes = rewrite_section(&editor.encode_document(formula, DocumentFormat::Hwpx).unwrap(), |xml| {
        assert!(xml.contains("=SUM(A1:A2)"));
        xml.replace("=SUM(A1:A2)", "=SUM(A2:A1)")
    });
    let reversed = editor.open_document(&reversed_bytes).unwrap();
    let nested = editor.open_document(include_bytes!("../tests/fixtures/g132-nested-span.hwpx")).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let reopen = |editor: &mut Jueony, version| {
            let bytes = editor.encode_document(version, format).unwrap();
            editor.open_document(&bytes).unwrap()
        };
        let current = reopen(&mut editor, version);
        let before = editor.encode_document(current, format).unwrap();
        let request = TableFormulaFill {
            first: cell(0, 1), through: (1, 1), template: "=SUM($A$1:$A$2)",
            precision: TablePrecision::Integer, group_thousands: false,
        };
        assert_eq!(editor.compare_table_formula_plan(current, request).unwrap(), vec![
            TableFormulaComparison { target: cell(0, 1), expression: "=SUM(A1:A2)".into(), stored: "9".into(), calculated: "5".into() },
            TableFormulaComparison { target: cell(1, 1), expression: "=SUM(A1:A2)".into(), stored: "5".into(), calculated: "5".into() },
        ]);
        let compare = |editor: &Jueony, version, target| editor.sum_preview_matches_stored(
            version, target, "=SUM(A1:A2)", TablePrecision::Integer, false, "5",
        );
        assert_eq!(compare(&editor, current, cell(0, 1)), Some(false));
        assert_eq!(compare(&editor, current, cell(1, 1)), Some(true));
        assert_eq!(editor.compare_table_formula_plan(current, TableFormulaFill {
            first: cell(1, 1), through: (0, 1), ..request
        }), Err(DocumentError::InvalidRange));
        assert!(editor.compare_table_formula_plan(current, TableFormulaFill { through: (2, 1), ..request }).is_err());
        assert!(editor.compare_table_formula_plan(current, TableFormulaFill { template: "=SUM(A1:A3)", ..request }).is_err());
        assert!(editor.encode_document(current, format).unwrap() == before);
        assert_eq!(editor.undo(current), Err(DocumentError::HistoryUnavailable));
        let stored = reopen(&mut editor, formula);
        let before = editor.encode_document(stored, format).unwrap();
        assert_eq!(editor.adjacent_stored_sum(stored, cell(0, 2)).as_deref(), Some("=SUM(A1:A2)"));
        assert_eq!(editor.adjacent_stored_sum(stored, cell(0, 0)), None);
        assert_eq!(editor.adjacent_stored_sum(stored, cell(2, 2)), None);
        assert_eq!(editor.adjacent_stored_sum(stored, cell(0, 3)), None);
        assert_eq!(editor.preview_table_calculation(stored, cell(0, 2), "=SUM(A1:A2)", TablePrecision::Integer, false).unwrap(), "5");
        assert!(editor.encode_document(stored, format).unwrap() == before);
        assert_eq!(editor.undo(stored), Err(DocumentError::HistoryUnavailable));
        let refresh_target = cell(0, 1);
        if format == DocumentFormat::Hwp {
            assert!(matches!(editor.preview_stored_sum_refresh(stored, refresh_target),
                Err(DocumentError::Unsupported)));
            assert!(editor.encode_document(stored, format).unwrap() == before);
        } else {
            let stale = editor.preview_stored_sum_refresh(stored, refresh_target).unwrap();
            let edited = editor.replace_cell_text(ReplaceCellText {
                version: stored, range: CellTextRange { paragraph: cell(1, 0), bytes: 0..1 },
                replacement: "30",
            }).unwrap().version;
            assert_eq!(editor.apply_stored_sum_refresh(edited, stale), Err(DocumentError::StaleVersion));
            let approval = editor.preview_stored_sum_refresh(edited, refresh_target).unwrap();
            let debug = format!("{approval:?}");
            assert!(!debug.contains("StoredSumRefresh") && !debug.contains("command:"),
                "public approval exposed the engine refresh record: {debug}");
            let field_id = approval.field_id();
            assert_eq!((approval.expression(), approval.stored(), approval.calculated()), ("=SUM(A1:A2)", "5", "32"));
            let refreshed = editor.apply_stored_sum_refresh(edited, approval).unwrap();
            assert_eq!(refreshed.revision, edited.revision + 1);
            let undone = editor.undo(refreshed).unwrap();
            assert_eq!(editor.preview_stored_sum_refresh(undone, refresh_target).unwrap().stored(), "5");
            assert_eq!(editor.cell_paragraph(undone, cell(1, 0)).unwrap(), "30");
            let redone = editor.redo(undone).unwrap();
            assert_eq!(editor.redo(redone), Err(DocumentError::HistoryUnavailable));
            let saved = reopen(&mut editor, redone);
            let preview = editor.preview_stored_sum_refresh(saved, refresh_target).unwrap();
            assert_eq!((preview.field_id(), preview.expression(), preview.stored(), preview.calculated()),
                (field_id, "=SUM(A1:A2)", "32", "32"));
            assert_eq!(editor.apply_stored_sum_refresh(saved, preview), Ok(saved));
            assert_eq!(editor.undo(saved), Err(DocumentError::HistoryUnavailable));
        }
        for (name, fixture) in [("protected destination", blocked), ("reverse expression", reversed)] {
            let source = editor.encode_document(fixture, DocumentFormat::Hwpx).unwrap();
            match editor.encode_document(fixture, format) {
                Ok(bytes) => {
                    let current = editor.open_document(&bytes).unwrap();
                    let before = editor.encode_document(current, format).unwrap();
                    assert_eq!(editor.adjacent_stored_sum(current, cell(0, 2)), None);
                    assert!(editor.encode_document(current, format).unwrap() == before);
                }
                Err(DocumentError::ContentLoss) if format == DocumentFormat::Hwp => {
                    assert_eq!(editor.adjacent_stored_sum(fixture, cell(0, 2)), None);
                    assert!(editor.encode_document(fixture, DocumentFormat::Hwpx).unwrap() == source);
                    println!("{name}: lossy conversion refused before HWP readback");
                }
                other => panic!("{format:?} {name}: unexpected fixture conversion {other:?}"),
            }
        }
        let locked = reopen(&mut editor, protected);
        assert_eq!(editor.sum_preview_matches_stored(
            locked, cell(0, 0), "=SUM(B1:B2)", TablePrecision::Integer, false, "14",
        ), None);
        assert_eq!(editor.compare_table_formula_plan(locked, TableFormulaFill {
            first: cell(0, 0), through: (0, 0), template: "=B1", ..request
        }), Err(DocumentError::Unsupported));
        let nested = reopen(&mut editor, nested);
        let nested_table = (0..8).find_map(|index| editor.tables(nested, Paragraph { section: 0, index })
            .ok()?.first().copied()).unwrap();
        assert_eq!(editor.adjacent_stored_sum(nested, CellParagraph { table: nested_table, ..cell(0, 2) }), None);
        assert_eq!(compare(&editor, nested, CellParagraph { table: nested_table, ..cell(0, 0) }), None);
        assert_eq!(editor.compare_table_formula_plan(nested, TableFormulaFill {
            first: CellParagraph { table: nested_table, ..cell(0, 0) }, through: (0, 0),
            template: "=1", ..request
        }), Err(DocumentError::Unsupported));
        println!("{format:?}: resolved SUM, stored values, unchanged bytes and protected/nested/reverse rejection");
    }
}

fn assert_saved_sums(editor: &Jueony, version: DocumentVersion) {
    let bytes = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    archive.by_name("Contents/section0.xml").unwrap().read_to_string(&mut xml).unwrap();
    for (column, expression) in [(1, "=SUM(A1:A2)"), (2, "=SUM(B1:B1)")] {
        let cell_xml = xml.split("<hp:tc ").nth(column + 1).unwrap()
            .split("</hp:tc>").next().unwrap();
        let (_, command) = cell_xml.split_once(expression).unwrap();
        assert!(command.starts_with("??"));
        assert!(command.contains(";;3"), "{expression}: {command}");
    }
}

fn sum_chain(editor: &mut Jueony, rows: u16) -> (DocumentVersion, TableAddress) {
    let blank = editor.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let start = TextPosition { paragraph, byte: 0 };
    let body = editor.paste_body(blank, start, start, "본문").unwrap();
    let mut version = editor.insert_table(body.version, body.caret, rows, 3).unwrap();
    let table = editor.tables(version, Paragraph { index: 1, ..paragraph }).unwrap()[0];
    if rows > 2 {
        version = editor.set_table_pagination(version, table, crate::TablePagination {
            page_break: crate::TablePageBreak::Row, header_rows: 2, repeat_header: true,
        }).unwrap();
    }
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    for (row, replacement) in [(0, "1"), (1, "2")] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell(row, 0), bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    for (column, template) in [(1, "=SUM(A1:A2)"), (2, "=SUM(B1:B1)")] {
        version = editor.fill_table_formulas(version, TableFormulaFill {
            first: cell(0, column), through: (0, column), template,
            precision: TablePrecision::Integer, group_thousands: false,
        }).unwrap();
    }
    (version, table)
}

#[test]
fn n009_formula_read_refuses_a_dependent_saved_sum_without_committing() {
    let mut editor = open();
    let (seed, table) = sum_chain(&mut editor, 2);
    let original = editor.encode_document(seed, DocumentFormat::Hwpx).unwrap();
    let version = editor.open_document(&original).unwrap();
    assert_saved_sums(&editor, version);
    let target = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
    let approval = editor.preview_stored_sum_refresh(version, target).unwrap();
    assert_eq!(approval.calculated(), "3");
    let input = CellParagraph { row: 1, column: 0, ..target };
    let edited = editor.replace_cell_text(ReplaceCellText {
        version, range: CellTextRange { paragraph: input, bytes: 0..1 }, replacement: "20",
    }).unwrap().version;
    // The same edit remains approvable if the neighboring field has no dependency
    // on the selected field. Keep its field ID and cached value in the control.
    let control_bytes = rewrite_section(&original, |xml| {
        assert!(xml.contains("=SUM(B1:B1)??"));
        xml.replace("=SUM(B1:B1)", "=SUM(A1:A1)")
    });
    let control = editor.open_document(&control_bytes).unwrap();
    let control = editor.replace_cell_text(ReplaceCellText {
        version: control, range: CellTextRange { paragraph: input, bytes: 0..1 }, replacement: "20",
    }).unwrap().version;
    let allowed = editor.preview_stored_sum_refresh(control, target).unwrap();
    assert_eq!((allowed.stored(), allowed.calculated()), ("3", "21"));

    let layout = editor.page_layout(edited, 0..1).unwrap();
    assert_eq!(layout.total_pages, 1);
    assert_eq!(editor.preview_table_calculation(
        edited, CellParagraph { row: 1, ..target }, "=SUM(A1:A2)", TablePrecision::Integer, false,
    ).unwrap(), "21");
    let bytes = editor.encode_document(edited, DocumentFormat::Hwpx).unwrap();
    assert!(matches!(editor.preview_stored_sum_refresh(edited, target), Err(DocumentError::Unsupported)));
    assert_eq!(editor.apply_stored_sum_refresh(edited, approval), Err(DocumentError::StaleVersion));
    assert!(editor.encode_document(edited, DocumentFormat::Hwpx).unwrap() == bytes);
    assert_eq!(editor.page_layout(edited, 0..1).unwrap(), layout);
    assert_saved_sums(&editor, edited);

    let files = tempfile::tempdir().unwrap();
    let copy = files.path().join("dependent-copy.hwpx");
    editor.save_new_file(edited, copy.clone()).unwrap();
    let saved = editor.open_file(copy).unwrap();
    assert_saved_sums(&editor, saved);
    assert_eq!(editor.cell_paragraph(saved, input).unwrap(), "20");
    assert_eq!(editor.page_layout(saved, 0..1).unwrap(), layout);
    assert_eq!(editor.undo(saved), Err(DocumentError::HistoryUnavailable));
    let undone = editor.undo(edited).unwrap();
    assert_eq!(editor.cell_paragraph(undone, input).unwrap(), "2");
    assert_saved_sums(&editor, undone);
    assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
}

#[test]
fn n009_formula_read_refuses_refresh_on_a_split_table() {
    let mut editor = open();
    let (version, table) = sum_chain(&mut editor, 12);
    let version = editor.open_document(&editor.encode_document(version, DocumentFormat::Hwpx).unwrap()).unwrap();
    let unsplit_target = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
    assert_eq!(editor.page_layout(version, 0..1).unwrap().total_pages, 1);
    assert!(editor.preview_stored_sum_refresh(version, unsplit_target).is_ok());
    let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let padding = "본문\n".repeat(35);
    let padded = editor.paste_body(version, start, start, &padding).unwrap().version;
    let bytes = editor.encode_document(padded, DocumentFormat::Hwpx).unwrap();
    let version = editor.open_document(&bytes).unwrap();
    let anchor = Paragraph { index: table.anchor.index + 35, ..table.anchor };
    let table = editor.tables(version, anchor).unwrap()[0];
    let layout = editor.page_layout(version, 0..2).unwrap();
    assert_eq!(layout.total_pages, 2);
    assert!(layout.pages.iter().all(|page| page.table_cells.iter().any(|cell| cell.table == table)));
    assert!(layout.pages[0].table_cells.iter().any(|cell| cell.table == table && cell.row == 2));
    assert!(layout.pages[1].table_cells.iter().any(|cell| cell.table == table && cell.row == 11));
    assert_saved_sums(&editor, version);

    let original = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let target = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
    assert!(matches!(editor.preview_stored_sum_refresh(version, target), Err(DocumentError::Unsupported)));
    assert!(editor.encode_document(version, DocumentFormat::Hwpx).unwrap() == original);
    assert_eq!(editor.page_layout(version, 0..2).unwrap(), layout);
    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

    let files = tempfile::tempdir().unwrap();
    let copy = files.path().join("split-copy.hwpx");
    editor.save_new_file(version, copy.clone()).unwrap();
    let saved = editor.open_file(copy).unwrap();
    assert_eq!(editor.page_layout(saved, 0..2).unwrap(), layout);
    assert_saved_sums(&editor, saved);
    assert_eq!(editor.undo(saved), Err(DocumentError::HistoryUnavailable));
}

#[cfg(windows)]
fn stale_single_digit_sum(editor: &mut Jueony) -> (DocumentVersion, TableAddress) {
    let blank = editor.create_document().unwrap();
    let anchor = Paragraph { section: 0, index: 0 };
    let mut version = editor.insert_table(blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 3).unwrap();
    let table = editor.tables(version, anchor).unwrap()[0];
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    for (row, column, replacement) in [(0, 0, "1"), (1, 0, "2"), (0, 2, "이웃")] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell(row, column), bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    let target = cell(0, 1);
    version = editor.fill_table_formulas(version, TableFormulaFill {
        first: target, through: (0, 1), template: "=SUM(A1:A2)",
        precision: TablePrecision::Integer, group_thousands: false,
    }).unwrap();
    version = editor.replace_cell_text(ReplaceCellText {
        version, range: CellTextRange { paragraph: cell(1, 0), bytes: 0..1 }, replacement: "8",
    }).unwrap().version;
    (version, table)
}

#[cfg(windows)]
#[test]
fn n009_hwp_same_width_refuses_refresh_with_or_without_a_current_file_binding() {
    let mut editor = open();
    let (version, table) = stale_single_digit_sum(&mut editor);
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    let target = cell(0, 1);
    let bytes = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.hwp");
    std::fs::write(&path, &bytes).unwrap();
    let bound = editor.open_file(path.clone()).unwrap();
    let shadow = editor.open_document(&bytes).unwrap();
    assert!(editor.view_source(bound).is_ok());
    assert!(matches!(editor.view_source(shadow), Err(crate::FileError::NoFileBinding)));

    let check = |editor: &mut Jueony, version| {
        let before = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
        let layout = editor.page_layout(version, 0..1).unwrap();
        assert_eq!(layout.total_pages, 1);
        assert_eq!(editor.stored_formula_parts(version, target), Some(("=SUM(A1:A2)", "%.0f", "3")));
        assert_eq!(editor.preview_table_calculation(
            version, cell(1, 2), "=SUM(A1:A2)", TablePrecision::Integer, false,
        ).unwrap(), "9");
        assert_eq!(editor.cell_paragraph(version, cell(0, 2)), Ok("이웃"));
        assert!(matches!(editor.preview_stored_sum_refresh(version, target), Err(DocumentError::Unsupported)));
        assert_eq!(editor.encode_document(version, DocumentFormat::Hwp).unwrap(), before);
        assert_eq!(editor.page_layout(version, 0..1).unwrap(), layout);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
    };
    check(&mut editor, bound);
    check(&mut editor, shadow);

    let displaced = dir.path().join("displaced.hwp");
    std::fs::rename(&path, &displaced).unwrap();
    std::fs::copy(&displaced, &path).unwrap();
    assert!(matches!(editor.view_source(bound), Err(crate::FileError::ExternalChange)));
    check(&mut editor, bound);
    assert_eq!(std::fs::read(path).unwrap(), bytes);
    assert_eq!(std::fs::read(displaced).unwrap(), bytes);
}

#[cfg(windows)]
#[test]
fn n009_hwpx_stored_sum_approval_rejects_same_byte_source_replacement() {
    let mut editor = open();
    let (seed, table) = stale_single_digit_sum(&mut editor);
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    let target = cell(0, 1);
    let bytes = editor.encode_document(seed, DocumentFormat::Hwpx).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.hwpx");
    std::fs::write(&path, &bytes).unwrap();
    let version = editor.open_file(path.clone()).unwrap();
    let before = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let approval = editor.preview_stored_sum_refresh(version, target).unwrap();
    let field_id = approval.field_id();
    assert_eq!((approval.expression(), approval.stored(), approval.calculated()), ("=SUM(A1:A2)", "3", "9"));

    let displaced = dir.path().join("displaced.hwpx");
    std::fs::rename(&path, &displaced).unwrap();
    std::fs::copy(&displaced, &path).unwrap();
    assert!(matches!(editor.view_source(version), Err(crate::FileError::ExternalChange)));
    assert_eq!(editor.apply_stored_sum_refresh(version, approval), Err(DocumentError::StaleVersion));
    assert!(matches!(editor.preview_stored_sum_refresh(version, target), Err(DocumentError::StaleVersion)));
    assert_eq!(editor.encode_document(version, DocumentFormat::Hwpx).unwrap(), before);
    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

    let reopened = editor.open_file(path.clone()).unwrap();
    let approval = editor.preview_stored_sum_refresh(reopened, target).unwrap();
    let late_displaced = dir.path().join("late-displaced.hwpx");
    let applied = editor.apply_stored_sum_refresh_inner(reopened, approval, || {
        let replacement = (|| -> std::io::Result<()> {
            std::fs::rename(&path, &late_displaced)?;
            std::fs::copy(&late_displaced, &path)?;
            Ok(())
        })();
        assert!(replacement.is_err(), "same-byte replacement succeeded during approved edit");
        assert!(!late_displaced.exists());
    }).unwrap();
    assert_eq!(applied.revision, reopened.revision + 1);
    std::fs::rename(&path, &late_displaced).unwrap();
    std::fs::copy(&late_displaced, &path).unwrap();
    let copy = dir.path().join("refreshed.hwpx");
    editor.save_new_file(applied, copy.clone()).unwrap();
    let saved = editor.open_file(copy).unwrap();
    let refreshed = editor.preview_stored_sum_refresh(saved, target).unwrap();
    assert_eq!(refreshed.field_id(), field_id);
    assert_eq!(editor.stored_formula_parts(saved, target), Some(("=SUM(A1:A2)", "%.0f", "9")));
    for (row, column, text) in [(0, 0, "1"), (1, 0, "8"), (0, 2, "이웃")] {
        assert_eq!(editor.cell_paragraph(saved, cell(row, column)), Ok(text));
    }
    assert_eq!(std::fs::read(path).unwrap(), bytes);
    assert_eq!(std::fs::read(displaced).unwrap(), bytes);
    assert_eq!(std::fs::read(late_displaced).unwrap(), bytes);
}

#[cfg(windows)]
#[test]
#[ignore = "requires the disposable fixture and seal emitted by the wrapper proof"]
fn n009_bound_hwp_sum_checks_raw_proof_and_same_byte_replacement() {
    use crate::file_storage::FileBinding;
    use crate::workspaces::LinkedFileIdentity;
    use sha2::{Digest, Sha256};
    use std::fs;

    let proof = std::env::var_os("JUEONY_N009_BOUND_SUM_PROOF").expect("disposable proof directory");
    let proof = std::path::Path::new(&proof);
    let source = fs::read(proof.join("source.hwp")).unwrap();
    let candidate = fs::read(proof.join("candidate.hwp")).unwrap();
    let seal: serde_json::Value = serde_json::from_slice(&fs::read(proof.join("cfb-proof.json")).unwrap()).unwrap();
    let verify_seal = |label: &str, bytes: &[u8]| {
        let expected: [u8; 32] = serde_json::from_value(seal[label].clone()).unwrap();
        let actual: [u8; 32] = Sha256::digest(bytes).into();
        assert_eq!(actual, expected, "{label}");
    };
    assert_eq!(seal["source_field"], "=SUM(A1:A2)??%.0f;;3");
    assert_eq!(seal["candidate_field"], "=SUM(A1:A2)??%.0f;;9");
    verify_seal("candidate_sha256", &candidate);

    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("bound-source.hwp");
    fs::write(&path, &source).unwrap();
    let identity = |file: &std::path::Path| LinkedFileIdentity::read(&fs::File::open(file).unwrap()).unwrap();
    let original_id = identity(&path);
    let (binding, opened) = FileBinding::open_existing(path.clone()).unwrap();
    let mut editor = open();
    let version = editor.open_file(path.clone()).unwrap();
    let (receipt, bound) = binding.verified_history_source(version).unwrap();
    assert_eq!((receipt.version, receipt.format, receipt.path), (version, DocumentFormat::Hwp, path.clone()));
    assert_eq!(bound, opened);
    assert_eq!(bound, source);
    verify_seal("source_sha256", &bound);
    let noop = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
    println!("verified source vs no-op full CFB bytes: {}", bound == noop);

    let table = editor.tables(version, Paragraph { section: 0, index: 0 }).unwrap()[0];
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    let target = cell(0, 1);
    let planned = editor.open_document(&candidate).unwrap();
    for (document, value) in [(version, "3"), (planned, "9")] {
        assert_eq!(editor.stored_formula_parts(document, target), Some(("=SUM(A1:A2)", "%.0f", value)));
        assert_eq!(editor.cell_paragraph(document, cell(1, 0)), Ok("8"));
        assert_eq!(editor.cell_paragraph(document, cell(0, 2)), Ok("이웃🙂"));
        assert!(matches!(editor.preview_stored_sum_refresh(document, target), Err(DocumentError::Unsupported)));
    }
    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

    let displaced = folder.path().join("displaced.hwp");
    fs::rename(&path, &displaced).unwrap();
    fs::copy(&displaced, &path).unwrap();
    assert!(identity(&displaced) == original_id);
    assert!(identity(&path) != original_id);
    assert_eq!(fs::read(&path).unwrap(), bound);
    assert_eq!(binding.verify_source(), Err(crate::FileError::ExternalChange));
    assert!(binding.verified_history_source(version).is_err());
    assert!(matches!(editor.view_source(version), Err(crate::FileError::ExternalChange)));
    assert_eq!(fs::read(displaced).unwrap(), bound);
    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
    assert!(noop == bound, "the no-op writer changed the full source CFB bytes");
    verify_seal("source_sha256", &noop);
}
