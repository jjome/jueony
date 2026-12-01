#![cfg(windows)]
//! G044: the native editor rechecks table and cell protection before each table edit.
//!
//! A read-only source file, a sealed read-only snapshot, a protected workspace, a stale, foreign
//! or closed version, forged coordinates, a protected cell, a locked table and a size-protected
//! table are refused. A refusal keeps the encoded bytes, the cell addresses and bounds, the merged
//! cells, the row bounds, the page count, every cell text, the Undo history and the source file.
//! Edits beside a protected cell still apply, so each refusal comes from the protection.

use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentError, DocumentFormat, DocumentVersion, FileError, Jueony,
    MergedTableEdit, PageLayout, PageLength, Paragraph, ReplaceCellText, TableAddress, TableColumnSide,
    TableDimensions, TableSpanEdit, TextPosition, open,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[path = "support/cell_subdivision_fixture.rs"]
mod row_fixture;
#[path = "support/merged_grid_fixture.rs"]
mod merged_grid_fixture;

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
/// The 2×2 table of the A036 narrow fixture is in the second body paragraph.
const NARROW_HOST: Paragraph = Paragraph { section: 0, index: 1 };
const NARROW: &[u8] = include_bytes!("fixtures/narrow-table.hwpx");
const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
/// Cell (0, 0) is the one the variants protect. The others are its row, column and diagonal neighbors.
const TEXTS: [(u16, u16, &str); 4] = [(0, 0, "보호🙂"), (0, 1, "같은 행"), (1, 0, "같은 열"), (1, 1, "이웃")];

fn cell(table: TableAddress, row: u16, column: u16) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

/// Replaces the text of the diagonal neighbor (1, 1), which shares no row or column with (0, 0).
fn rename_neighbor(version: DocumentVersion, table: TableAddress) -> ReplaceCellText<'static> {
    ReplaceCellText {
        version,
        range: CellTextRange { paragraph: cell(table, 1, 1), bytes: 0.."이웃".len() },
        replacement: "새 이웃",
    }
}

/// Inserts text at the start of cell (0, 0), the cell the variants protect.
fn intrude(version: DocumentVersion, table: TableAddress) -> ReplaceCellText<'static> {
    ReplaceCellText {
        version,
        range: CellTextRange { paragraph: cell(table, 0, 0), bytes: 0..0 },
        replacement: "침범",
    }
}

/// G123's 2×2 table with an exact first cell and text in all four cells, saved as HWPX.
fn cell_fixture(editor: &mut Jueony) -> Vec<u8> {
    let blank = editor.create_document().unwrap();
    let created = editor.insert_table_with_width(
        blank, TextPosition { paragraph: BODY, byte: 0 }, 2, 2, PageLength(24003),
    ).unwrap();
    let table = created.table;
    let mut version = editor.set_table_cell_size(
        created.version, cell(table, 0, 0), (PageLength(11338), PageLength(2552)),
    ).unwrap();
    for (row, column, replacement) in TEXTS {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell(table, row, column), bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    editor.encode_document(version, DocumentFormat::Hwpx).unwrap()
}

/// N007's 3×3 table: row 0 is one title cell across the three columns and the rows store exact heights.
fn merged_title_fixture(editor: &mut Jueony) -> Vec<u8> {
    let blank = editor.create_document().unwrap();
    let created = editor.insert_table_with_width(
        blank, TextPosition { paragraph: BODY, byte: 0 }, 3, 3, PageLength(27_000),
    ).unwrap();
    let table = created.table;
    let mut version = created.version;
    let texts: [(u16, u16, &str); 7] = [
        (0, 0, "제목🙂"), (1, 0, "가"), (1, 1, "나"), (1, 2, "다"), (2, 0, "라"), (2, 1, "마"), (2, 2, "바"),
    ];
    for (row, column, replacement) in texts {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell(table, row, column), bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    let merged = editor.edit_table_span(version, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 2) }).unwrap();
    let package = editor.encode_document(merged, DocumentFormat::Hwpx).unwrap();
    merged_grid_fixture::exact_row_heights(&package, &[2400, 2600, 2800])
}

/// Sets the size protection of the first table in an HWPX package.
fn size_protect_table(bytes: &[u8]) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
    let mut input = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    let mut rewritten = false;
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        output.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        if entry.name() == "Contents/section0.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let tree = roxmltree::Document::parse(&xml).unwrap();
            let table = tree.descendants().find(|node| node.tag_name().name() == "tbl").unwrap();
            let size = table.children().find(|node| node.tag_name().name() == "sz").unwrap();
            let protect = size.attribute_node("protect").unwrap().range_value();
            assert_eq!(&xml[protect.clone()], "0");
            xml.replace_range(protect, "1");
            output.write_all(xml.as_bytes()).unwrap();
            rewritten = true;
        } else {
            std::io::copy(&mut entry, &mut output).unwrap();
        }
    }
    assert!(rewritten, "size protection fixture: Contents/section0.xml");
    output.finish().unwrap().into_inner()
}

/// The cell fixture with its first cell protected, the whole table locked, or the table size protected.
fn protection_variants(plain: &[u8]) -> [(&'static str, Vec<u8>); 3] {
    [
        ("protected cell", row_fixture::protect_first_cell(plain)),
        ("locked table", row_fixture::set_first_grid_flag(plain, "tbl", "lock")),
        ("size-protected table", size_protect_table(plain)),
    ]
}

/// Opens HWPX bytes and saves them in `format` through the editor.
fn encoded(editor: &mut Jueony, hwpx: &[u8], format: DocumentFormat) -> Vec<u8> {
    let version = editor.open_document(hwpx).unwrap();
    editor.encode_document(version, format).unwrap()
}

fn cell_texts(
    editor: &Jueony, version: DocumentVersion, table: TableAddress, (rows, columns): (u16, u16),
) -> Vec<Result<String, DocumentError>> {
    let mut texts = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            texts.push(editor.cell_paragraph(version, cell(table, row, column)).map(str::to_owned));
        }
    }
    texts
}

fn merged_owners(layout: &PageLayout, table: TableAddress) -> Vec<(u16, u16)> {
    layout.pages[0].merged_cells.iter()
        .filter(|region| region.table == table)
        .map(|region| (region.row, region.column))
        .collect()
}

/// What a refused request must leave alone.
struct Kept {
    format: DocumentFormat,
    table: TableAddress,
    size: (u16, u16),
    bytes: Vec<u8>,
    layout: PageLayout,
    texts: Vec<Result<String, DocumentError>>,
}

impl Kept {
    fn take(editor: &Jueony, version: DocumentVersion, format: DocumentFormat, table: TableAddress, size: (u16, u16)) -> Self {
        Self {
            format,
            table,
            size,
            bytes: editor.encode_document(version, format).unwrap(),
            layout: editor.page_layout(version, 0..1).unwrap(),
            texts: cell_texts(editor, version, table, size),
        }
    }

    /// The encoded bytes, the cell addresses with their row bounds, the merged cells, the page
    /// count, the rest of the first page and every cell text are as they were.
    fn assert_unchanged(&self, editor: &Jueony, version: DocumentVersion, what: &str) {
        assert!(editor.encode_document(version, self.format).unwrap() == self.bytes, "{what}: the encoded document changed");
        let layout = editor.page_layout(version, 0..1).unwrap();
        assert_eq!(layout.total_pages, self.layout.total_pages, "{what}: the page count changed");
        assert_eq!(layout.pages[0].table_cells, self.layout.pages[0].table_cells, "{what}: a cell address or row bound changed");
        assert_eq!(layout.pages[0].merged_cells, self.layout.pages[0].merged_cells, "{what}: a merged cell changed");
        assert_eq!(layout, self.layout, "{what}: the page changed");
        assert_eq!(cell_texts(editor, version, self.table, self.size), self.texts, "{what}: a cell text changed");
    }
}

/// Sets the Windows read-only attribute and clears it again on drop.
struct ReadOnly(PathBuf);

impl ReadOnly {
    fn set(path: &Path) -> Self {
        let mut permissions = fs::metadata(path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(path, permissions).unwrap();
        Self(path.to_owned())
    }
}

impl Drop for ReadOnly {
    fn drop(&mut self) {
        if let Ok(metadata) = fs::metadata(&self.0) {
            let mut permissions = metadata.permissions();
            permissions.set_readonly(false);
            let _ = fs::set_permissions(&self.0, permissions);
        }
    }
}

/// The library may refuse the edit or apply it in memory. Either way the read-only source keeps its
/// bytes, and an in-memory edit cannot be saved over it.
fn assert_source_not_written(
    editor: &mut Jueony, attempt: Result<DocumentVersion, DocumentError>, path: &Path, input: &[u8], what: &str,
) {
    match attempt {
        Err(DocumentError::ProtectedDocument) => {}
        Ok(changed) => assert_eq!(editor.save_document(changed), Err(FileError::PermissionDenied), "{what}: save"),
        Err(other) => panic!("{what}: unexpected refusal {other:?}"),
    }
    assert!(fs::read(path).unwrap() == input, "{what}: the read-only source changed");
}

#[test]
fn g044_read_only_source_refuses_column_strip_and_merged_grid_edits_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let merged = merged_title_fixture(&mut editor);
    for (format, ext) in FORMATS {
        // A036 column insertion and the strip deletion of the narrow table.
        let input = if format == DocumentFormat::Hwpx { NARROW.to_vec() } else { encoded(&mut editor, NARROW, format) };
        let path = scratch.path().join(format!("narrow.{ext}"));
        fs::write(&path, &input).unwrap();
        let version = editor.open_file(path.clone()).unwrap();
        let table = editor.tables(version, NARROW_HOST).unwrap()[0];
        let kept = Kept::take(&editor, version, format, table, (2, 2));
        assert_eq!(kept.layout.total_pages, 1);
        let what = format!("{format:?} read-only narrow table");
        let guard = ReadOnly::set(&path);
        for side in [TableColumnSide::Left, TableColumnSide::Right] {
            assert_eq!(editor.insert_table_column(version, table, 0, side), Err(DocumentError::ProtectedDocument),
                "{what}: column {side:?}");
        }
        for by_row in [true, false] {
            assert_eq!(editor.delete_table_strip(version, cell(table, 1, 1), by_row), Err(DocumentError::ProtectedDocument),
                "{what}: strip by_row={by_row}");
        }
        kept.assert_unchanged(&editor, version, &what);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{what}: undo");
        assert!(fs::metadata(&path).unwrap().permissions().readonly(), "{what}: attribute");
        assert!(fs::read(&path).unwrap() == input, "{what}: the source changed");
        drop(guard);

        // The same bytes in another file at the same path are not the bound source.
        let moved = scratch.path().join(format!("narrow-original.{ext}"));
        fs::rename(&path, &moved).unwrap();
        fs::write(&path, &input).unwrap();
        assert_eq!(editor.insert_table_column(version, table, 0, TableColumnSide::Right), Err(DocumentError::StaleVersion),
            "{what}: replaced file");
        kept.assert_unchanged(&editor, version, &format!("{what}, replaced file"));
        fs::remove_file(&path).unwrap();
        fs::rename(&moved, &path).unwrap();

        // With the attribute cleared and the original file back, the same version takes the column.
        let receipt = editor.insert_table_column(version, table, 0, TableColumnSide::Right).unwrap();
        assert_eq!(receipt.version.revision, version.revision + 1, "{what}");
        assert_eq!((receipt.inserted_column, receipt.dimensions), (1, TableDimensions { rows: 2, columns: 3 }), "{what}");
        assert!(fs::read(&path).unwrap() == input, "{what}: an unsaved edit reached the source");

        // N007 merged grid edits.
        let input = encoded(&mut editor, &merged, format);
        let path = scratch.path().join(format!("merged.{ext}"));
        fs::write(&path, &input).unwrap();
        let version = editor.open_file(path.clone()).unwrap();
        let table = editor.tables(version, BODY).unwrap()[0];
        let kept = Kept::take(&editor, version, format, table, (3, 3));
        assert_eq!(merged_owners(&kept.layout, table), [(0, 0)]);
        let what = format!("{format:?} read-only merged table");
        let guard = ReadOnly::set(&path);
        for edit in [MergedTableEdit::InsertRow { index: 2 }, MergedTableEdit::DeleteRow { row: 2, empty_only: false }] {
            assert_eq!(editor.edit_merged_table_grid(version, table, edit), Err(DocumentError::ProtectedDocument),
                "{what}: {edit:?}");
        }
        kept.assert_unchanged(&editor, version, &what);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{what}: undo");
        assert!(fs::read(&path).unwrap() == input, "{what}: the source changed");
        drop(guard);
        let (inserted, size) = editor.edit_merged_table_grid(version, table, MergedTableEdit::InsertRow { index: 2 }).unwrap();
        assert_eq!(size, TableDimensions { rows: 4, columns: 3 }, "{what}");
        assert_eq!(inserted.revision, version.revision + 1, "{what}");
        assert_eq!(merged_owners(&editor.page_layout(inserted, 0..1).unwrap(), table), [(0, 0)], "{what}");
        assert!(fs::read(&path).unwrap() == input, "{what}: an unsaved edit reached the source");
    }
}

#[test]
fn g044_read_only_source_is_never_written_by_cell_text_row_size_or_bold_edits_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let plain = cell_fixture(&mut editor);
    for (format, ext) in FORMATS {
        let input = encoded(&mut editor, &plain, format);
        let path = scratch.path().join(format!("cells.{ext}"));
        fs::write(&path, &input).unwrap();
        let opened: Vec<DocumentVersion> = (0..4).map(|_| editor.open_file(path.clone()).unwrap()).collect();
        let table = editor.tables(opened[0], BODY).unwrap()[0];
        let neighbor = cell(table, 1, 1);
        let (width, height) = editor.table_cell_size(opened[0], neighbor).unwrap();
        let guard = ReadOnly::set(&path);
        let what = |edit: &str| format!("{format:?} read-only source, {edit}");
        let attempt = editor.replace_cell_text(rename_neighbor(opened[0], table)).map(|receipt| receipt.version);
        assert_source_not_written(&mut editor, attempt, &path, &input, &what("cell text"));
        let attempt = editor.insert_simple_table_row(opened[1], table, 1).map(|receipt| receipt.version);
        assert_source_not_written(&mut editor, attempt, &path, &input, &what("row insert"));
        let attempt = editor.set_table_cell_size(opened[2], neighbor, (width, PageLength(height.0 + 600)));
        assert_source_not_written(&mut editor, attempt, &path, &input, &what("cell size"));
        let attempt = editor.set_cell_bold(opened[3], cell(table, 0, 1), true);
        assert_source_not_written(&mut editor, attempt, &path, &input, &what("bold"));
        assert!(fs::metadata(&path).unwrap().permissions().readonly());
        drop(guard);
        assert!(fs::read(&path).unwrap() == input, "{format:?}: the source changed");
    }
}

#[test]
fn g044_sealed_read_only_snapshot_refuses_every_table_edit_in_both_formats() {
    let mut editor = open();
    let plain = cell_fixture(&mut editor);
    for (format, _) in FORMATS {
        let bytes = encoded(&mut editor, &plain, format);
        let sealed = editor.open_read_only_document(&bytes).unwrap();
        assert_eq!(editor.document_content_read_only(sealed), Ok(true));
        let table = editor.tables(sealed, BODY).unwrap()[0];
        let neighbor = cell(table, 1, 1);
        let (width, height) = editor.table_cell_size(sealed, neighbor).unwrap();
        let taller = (width, PageLength(height.0 + 600));
        let kept = Kept::take(&editor, sealed, format, table, (2, 2));
        let what = format!("{format:?} sealed snapshot");
        assert_eq!(editor.replace_cell_text(rename_neighbor(sealed, table)), Err(DocumentError::ProtectedDocument),
            "{what}: cell text");
        assert_eq!(editor.set_cell_bold(sealed, cell(table, 0, 1), true), Err(DocumentError::ProtectedDocument),
            "{what}: bold");
        assert_eq!(editor.insert_simple_table_row(sealed, table, 1), Err(DocumentError::ProtectedDocument),
            "{what}: simple row");
        assert_eq!(editor.insert_table_row(sealed, table, 1), Err(DocumentError::ProtectedDocument), "{what}: row");
        assert_eq!(editor.insert_table_column(sealed, table, 1, TableColumnSide::Right), Err(DocumentError::ProtectedDocument),
            "{what}: column");
        assert_eq!(editor.delete_table_strip(sealed, neighbor, true), Err(DocumentError::ProtectedDocument),
            "{what}: strip");
        assert_eq!(editor.set_table_cell_size(sealed, neighbor, taller), Err(DocumentError::ProtectedDocument),
            "{what}: cell size");
        assert_eq!(
            editor.edit_table_span(sealed, table, TableSpanEdit::Merge { start: (1, 0), end: (1, 1) }),
            Err(DocumentError::ProtectedDocument), "{what}: merge",
        );
        kept.assert_unchanged(&editor, sealed, &what);
        assert_eq!(editor.undo(sealed), Err(DocumentError::HistoryUnavailable), "{what}: undo");

        // The same bytes opened for editing take the neighbor edits, so the refusal is the seal's.
        let editable = editor.open_document(&bytes).unwrap();
        assert_eq!(editor.document_content_read_only(editable), Ok(false));
        let text = editor.replace_cell_text(rename_neighbor(editable, table)).unwrap().version;
        let sized = editor.set_table_cell_size(text, neighbor, taller).unwrap();
        assert_eq!(sized.revision, editable.revision + 2, "{what}: control");
        assert_eq!(editor.table_cell_size(sized, neighbor), Ok(taller), "{what}: control");
        assert_eq!(editor.cell_paragraph(sized, neighbor), Ok("새 이웃"), "{what}: control");
    }
}

#[test]
fn g044_protected_workspace_refuses_table_edits_until_released_in_both_formats() {
    use jueony_editor_native::workspaces::{
        FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore,
    };
    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    let folder = scratch.path().join("work");
    for path in [&profile, &folder] { fs::create_dir(path).unwrap(); }
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let WorkspaceChange::WorkspaceCreated(id) = store.apply(WorkspaceCommand::CreateWorkspace { name: "표 업무" }).unwrap()
        else { panic!("expected the table workspace") };
    store.set_work_root(id, Some(&folder)).unwrap();
    let root = store.state().workspace(id).unwrap().work_root().unwrap();
    let locks = WorkspaceMutations::for_workspace(root, &profile, id).unwrap();
    let whole = FolderRelativePath::root();
    let mut author = open();
    let plain = cell_fixture(&mut author);
    for (format, ext) in FORMATS {
        let input = encoded(&mut author, &plain, format);
        let source = folder.join(format!("표.{ext}"));
        fs::write(&source, &input).unwrap();
        let mut editor = open();
        let version = editor.open_file(source.clone()).unwrap();
        editor.bind_workspace_edit_policy(version, Some(profile.clone()), source.clone());
        let table = editor.tables(version, BODY).unwrap()[0];
        let neighbor = cell(table, 1, 1);
        let (width, height) = editor.table_cell_size(version, neighbor).unwrap();
        let kept = Kept::take(&editor, version, format, table, (2, 2));
        let what = format!("{format:?} protected workspace");
        locks.protect_directory(&whole, true).unwrap();
        assert_eq!(editor.replace_cell_text(rename_neighbor(version, table)), Err(DocumentError::ProtectedDocument),
            "{what}: cell text");
        assert_eq!(editor.set_cell_bold(version, cell(table, 0, 1), true), Err(DocumentError::ProtectedDocument),
            "{what}: bold");
        assert_eq!(editor.insert_simple_table_row(version, table, 1), Err(DocumentError::ProtectedDocument),
            "{what}: row");
        assert_eq!(editor.insert_table_column(version, table, 1, TableColumnSide::Right), Err(DocumentError::ProtectedDocument),
            "{what}: column");
        assert_eq!(editor.delete_table_strip(version, neighbor, true), Err(DocumentError::ProtectedDocument),
            "{what}: strip");
        assert_eq!(
            editor.set_table_cell_size(version, neighbor, (width, PageLength(height.0 + 600))),
            Err(DocumentError::ProtectedDocument), "{what}: cell size",
        );
        kept.assert_unchanged(&editor, version, &what);
        assert!(fs::read(&source).unwrap() == input, "{what}: the source changed");
        locks.protect_directory(&whole, false).unwrap();

        let edited = editor.replace_cell_text(rename_neighbor(version, table)).unwrap().version;
        let row = editor.insert_simple_table_row(edited, table, 1).unwrap();
        assert_eq!(row.version.revision, version.revision + 2, "{what}: released");
        assert_eq!(row.dimensions, TableDimensions { rows: 3, columns: 2 }, "{what}: released");
        assert!(fs::read(&source).unwrap() == input, "{what}: an unsaved edit reached the source");
    }
}

#[test]
fn g044_protected_cell_locked_and_size_protected_tables_refuse_grid_edits_in_both_formats() {
    let mut editor = open();
    let plain = cell_fixture(&mut editor);
    let variants = protection_variants(&plain);
    for (format, _) in FORMATS {
        let plain_bytes = encoded(&mut editor, &plain, format);
        let control = editor.open_document(&plain_bytes).unwrap();
        let table = editor.tables(control, BODY).unwrap()[0];
        let (left, top) = editor.table_cell_size(control, cell(table, 0, 0)).unwrap();
        let (right, lower) = editor.table_cell_size(control, cell(table, 1, 1)).unwrap();
        // The column of cell (0, 0), its row, and the row it does not share.
        let resizes = [
            (cell(table, 1, 0), (PageLength(left.0 + 600), lower)),
            (cell(table, 0, 1), (right, PageLength(top.0 + 600))),
            (cell(table, 1, 1), (right, PageLength(lower.0 + 600))),
        ];
        let merge = TableSpanEdit::Merge { start: (1, 0), end: (1, 1) };
        for (kind, variant) in &variants {
            let bytes = encoded(&mut editor, variant, format);
            let version = editor.open_document(&bytes).unwrap();
            assert_eq!(editor.tables(version, BODY).unwrap(), [table]);
            let kept = Kept::take(&editor, version, format, table, (2, 2));
            assert_eq!(kept.layout.total_pages, 1);
            assert_eq!(kept.layout.pages[0].table_cells.len(), 4);
            assert!(kept.layout.pages[0].merged_cells.is_empty());
            let what = format!("{format:?} {kind}");
            assert_eq!(editor.insert_simple_table_row(version, table, 1), Err(DocumentError::Unsupported), "{what}: simple row");
            assert_eq!(editor.insert_table_row(version, table, 1), Err(DocumentError::Unsupported), "{what}: row");
            for side in [TableColumnSide::Left, TableColumnSide::Right] {
                assert_eq!(editor.insert_table_column(version, table, 1, side), Err(DocumentError::Unsupported),
                    "{what}: column {side:?}");
            }
            for by_row in [true, false] {
                assert!(!editor.can_delete_table_strip(version, cell(table, 1, 1), by_row), "{what}: strip offer by_row={by_row}");
                assert!(editor.delete_table_strip(version, cell(table, 1, 1), by_row).is_err(), "{what}: strip by_row={by_row}");
            }
            assert!(!editor.can_edit_table_span(version, table, merge), "{what}: merge offer");
            assert_eq!(editor.edit_table_span(version, table, merge), Err(DocumentError::Unsupported), "{what}: merge");
            assert_eq!(editor.table_cell_size(version, cell(table, 1, 1)), Err(DocumentError::Unsupported), "{what}: size read");
            for (target, size) in resizes {
                assert_eq!(editor.set_table_cell_size(version, target, size), Err(DocumentError::Unsupported),
                    "{what}: resize {target:?}");
            }
            assert_eq!(editor.set_cell_bold(version, cell(table, 0, 0), true), Err(DocumentError::Unsupported), "{what}: bold");
            if *kind == "protected cell" {
                assert_eq!(editor.replace_cell_text(intrude(version, table)), Err(DocumentError::Unsupported), "{what}: text");
            }
            kept.assert_unchanged(&editor, version, &what);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{what}: undo");

            // A same-format save keeps the protection.
            let saved = editor.encode_document(version, format).unwrap();
            let reopened = editor.open_document(&saved).unwrap();
            assert_eq!(editor.insert_simple_table_row(reopened, table, 1), Err(DocumentError::Unsupported),
                "{what}: reopened row");
            assert_eq!(editor.set_cell_bold(reopened, cell(table, 0, 0), true), Err(DocumentError::Unsupported),
                "{what}: reopened bold");
        }

        // Without protection the same table takes the row, the size and the bold.
        let what = format!("{format:?} unprotected control");
        let row = editor.insert_simple_table_row(control, table, 1).unwrap();
        assert_eq!((row.inserted_row, row.dimensions), (1, TableDimensions { rows: 3, columns: 2 }), "{what}: row");
        let fresh = editor.open_document(&plain_bytes).unwrap();
        let (target, size) = resizes[2];
        let resized = editor.set_table_cell_size(fresh, target, size).unwrap();
        assert_eq!(editor.table_cell_size(resized, target), Ok(size), "{what}: size");
        let fresh = editor.open_document(&plain_bytes).unwrap();
        assert_eq!(editor.set_cell_bold(fresh, cell(table, 0, 0), true).unwrap().revision, fresh.revision + 1, "{what}: bold");
    }
}

#[test]
fn g044_protected_title_keeps_its_merged_grid_when_rows_beside_it_are_refused_in_both_formats() {
    let mut editor = open();
    let plain = merged_title_fixture(&mut editor);
    let protected = row_fixture::protect_first_cell(&plain);
    for (format, _) in FORMATS {
        let bytes = encoded(&mut editor, &protected, format);
        let version = editor.open_document(&bytes).unwrap();
        let table = editor.tables(version, BODY).unwrap()[0];
        let kept = Kept::take(&editor, version, format, table, (3, 3));
        assert_eq!(kept.layout.total_pages, 1);
        // The page projection does not offer a protected merged cell (collect_table_cells skips
        // it), so the merged title shows as no region while its six neighbors stay single cells.
        assert!(merged_owners(&kept.layout, table).is_empty(), "{format:?}: a protected merged cell is not offered");
        assert_eq!(kept.layout.pages[0].table_cells.iter().filter(|region| region.table == table).count(), 6);
        let what = format!("{format:?} protected title");
        for edit in [
            MergedTableEdit::InsertRow { index: 1 },
            MergedTableEdit::InsertRow { index: 2 },
            MergedTableEdit::DeleteRow { row: 2, empty_only: false },
            MergedTableEdit::DeleteRow { row: 1, empty_only: true },
        ] {
            assert_eq!(editor.edit_merged_table_grid(version, table, edit), Err(DocumentError::Unsupported),
                "{what}: {edit:?}");
        }
        assert!(editor.edit_merged_table_grid(version, table, MergedTableEdit::InsertColumn { index: 1 }).is_err(),
            "{what}: column");
        let split = TableSpanEdit::Split { cell: (0, 0) };
        assert!(!editor.can_edit_table_span(version, table, split), "{what}: split offer");
        assert_eq!(editor.edit_table_span(version, table, split), Err(DocumentError::Unsupported), "{what}: split");
        assert_eq!(editor.insert_simple_table_row(version, table, 2), Err(DocumentError::Unsupported), "{what}: simple row");
        kept.assert_unchanged(&editor, version, &what);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{what}: undo");

        // Without protection the title spans the table after the same row insertion.
        let bytes = encoded(&mut editor, &plain, format);
        let control = editor.open_document(&bytes).unwrap();
        let (inserted, size) = editor.edit_merged_table_grid(control, table, MergedTableEdit::InsertRow { index: 2 }).unwrap();
        assert_eq!(size, TableDimensions { rows: 4, columns: 3 }, "{what}: control");
        assert_eq!(inserted.revision, control.revision + 1, "{what}: control");
        let layout = editor.page_layout(inserted, 0..1).unwrap();
        assert_eq!(layout.total_pages, 1, "{what}: control");
        assert_eq!(merged_owners(&layout, table), [(0, 0)], "{what}: control");
        assert_eq!(editor.cell_paragraph(inserted, cell(table, 3, 0)), Ok("라"), "{what}: control");
    }
}

#[test]
fn g044_edits_beside_a_protected_cell_apply_and_keep_the_protected_cell_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let plain = cell_fixture(&mut editor);
    let protected = row_fixture::protect_first_cell(&plain);
    for (format, ext) in FORMATS {
        let bytes = encoded(&mut editor, &protected, format);
        let version = editor.open_document(&bytes).unwrap();
        let table = editor.tables(version, BODY).unwrap()[0];
        let guarded = cell(table, 0, 0);
        let original = editor.encode_document(version, format).unwrap();
        let before = editor.page_layout(version, 0..1).unwrap();
        let what = format!("{format:?} beside a protected cell");
        assert_eq!(editor.replace_cell_text(intrude(version, table)), Err(DocumentError::Unsupported), "{what}: protected text");
        assert_eq!(editor.set_cell_bold(version, guarded, true), Err(DocumentError::Unsupported), "{what}: protected bold");

        // The diagonal neighbor takes new text and the row neighbor takes bold.
        let text = editor.replace_cell_text(rename_neighbor(version, table)).unwrap();
        assert_eq!(text.version.revision, version.revision + 1, "{what}: text");
        assert_eq!(text.caret.byte, "새 이웃".len(), "{what}: caret");
        let bold = editor.set_cell_bold(text.version, cell(table, 0, 1), true).unwrap();
        assert_eq!(bold.revision, text.version.revision + 1, "{what}: bold");
        assert_eq!(editor.cell_bold(bold, cell(table, 0, 1)), Ok(true), "{what}: bold");
        assert_eq!(editor.cell_paragraph(bold, guarded), Ok("보호🙂"), "{what}: protected text kept");
        assert_eq!(editor.cell_paragraph(bold, cell(table, 1, 0)), Ok("같은 열"), "{what}: column neighbor kept");
        assert_eq!(editor.replace_cell_text(intrude(bold, table)), Err(DocumentError::Unsupported), "{what}: still protected");
        assert_eq!(editor.insert_simple_table_row(bold, table, 1), Err(DocumentError::Unsupported), "{what}: still protected row");
        let after = editor.page_layout(bold, 0..1).unwrap();
        assert_eq!(after.total_pages, before.total_pages, "{what}: page count");
        assert_eq!(after.pages[0].tables, before.pages[0].tables, "{what}: table frame");
        assert_eq!(after.pages[0].table_cells, before.pages[0].table_cells, "{what}: cell addresses and row bounds");
        assert!(after.pages[0].merged_cells.is_empty(), "{what}: merged cells");

        // A same-format copy keeps both neighbor edits and the protection.
        let copy = scratch.path().join(format!("beside.{ext}"));
        editor.save_new_file(bold, copy.clone()).unwrap();
        let mut reader = open();
        let saved = reader.open_file(copy).unwrap();
        assert_eq!(reader.cell_paragraph(saved, cell(table, 1, 1)), Ok("새 이웃"), "{what}: reopened text");
        assert_eq!(reader.cell_paragraph(saved, guarded), Ok("보호🙂"), "{what}: reopened protected text");
        assert_eq!(reader.cell_bold(saved, cell(table, 0, 1)), Ok(true), "{what}: reopened bold");
        assert_eq!(reader.set_cell_bold(saved, guarded, true), Err(DocumentError::Unsupported), "{what}: reopened protection");
        assert_eq!(reader.replace_cell_text(intrude(saved, table)), Err(DocumentError::Unsupported), "{what}: reopened protection");
        let reopened = reader.page_layout(saved, 0..1).unwrap();
        assert_eq!(reopened.total_pages, before.total_pages, "{what}: reopened page count");
        assert_eq!(reopened.pages[0].table_cells, before.pages[0].table_cells, "{what}: reopened grid");

        // Two Undo steps restore the input and no third step exists.
        let undone = editor.undo(bold).unwrap();
        let undone = editor.undo(undone).unwrap();
        assert!(editor.encode_document(undone, format).unwrap() == original, "{what}: undo");
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable), "{what}: undo end");
    }
}

#[test]
fn g044_stale_foreign_closed_and_forged_requests_are_refused_without_changes_in_both_formats() {
    let mut editor = open();
    let protected = row_fixture::protect_first_cell(&cell_fixture(&mut editor));
    let size = (PageLength(12_000), PageLength(3_000));
    for (format, _) in FORMATS {
        let bytes = encoded(&mut editor, &protected, format);
        // Two tabs hold the same bytes and the same table address.
        let first = editor.open_document(&bytes).unwrap();
        let second = editor.open_document(&bytes).unwrap();
        assert_ne!(first.document, second.document);
        assert_eq!(first.revision, second.revision);
        let table = editor.tables(first, BODY).unwrap()[0];
        assert_eq!(editor.tables(second, BODY).unwrap(), [table]);
        let neighbor = cell(table, 1, 1);
        let edited = editor.replace_cell_text(rename_neighbor(first, table)).unwrap().version;
        let current = Kept::take(&editor, edited, format, table, (2, 2));
        let other = Kept::take(&editor, second, format, table, (2, 2));
        let what = format!("{format:?}");

        // The superseded version edits nothing, not even a retry on the protected cell.
        assert_eq!(editor.replace_cell_text(rename_neighbor(first, table)), Err(DocumentError::StaleVersion), "{what}: stale text");
        assert_eq!(editor.replace_cell_text(intrude(first, table)), Err(DocumentError::StaleVersion), "{what}: stale protected text");
        assert_eq!(editor.set_cell_bold(first, cell(table, 0, 1), true), Err(DocumentError::StaleVersion), "{what}: stale bold");
        assert_eq!(editor.insert_simple_table_row(first, table, 1), Err(DocumentError::StaleVersion), "{what}: stale row");
        assert_eq!(editor.insert_table_column(first, table, 1, TableColumnSide::Right), Err(DocumentError::StaleVersion),
            "{what}: stale column");
        assert_eq!(editor.delete_table_strip(first, neighbor, true), Err(DocumentError::StaleVersion), "{what}: stale strip");
        assert_eq!(editor.set_table_cell_size(first, neighbor, size), Err(DocumentError::StaleVersion), "{what}: stale size");
        assert_eq!(editor.undo(first), Err(DocumentError::StaleVersion), "{what}: stale undo");
        current.assert_unchanged(&editor, edited, &format!("{what} stale"));

        // A version naming the other tab with this tab's revision does not reach the other tab.
        let forged = DocumentVersion { document: second.document, ..edited };
        assert_ne!(forged, second);
        assert_eq!(editor.replace_cell_text(rename_neighbor(forged, table)), Err(DocumentError::StaleVersion),
            "{what}: foreign text");
        assert_eq!(editor.set_cell_bold(forged, cell(table, 0, 1), true), Err(DocumentError::StaleVersion), "{what}: foreign bold");
        assert_eq!(editor.insert_simple_table_row(forged, table, 1), Err(DocumentError::StaleVersion), "{what}: foreign row");
        assert_eq!(editor.insert_table_column(forged, table, 1, TableColumnSide::Right), Err(DocumentError::StaleVersion),
            "{what}: foreign column");
        other.assert_unchanged(&editor, second, &format!("{what} foreign, other tab"));
        current.assert_unchanged(&editor, edited, &format!("{what} foreign"));

        // Coordinates outside the table name no cell.
        for target in [cell(table, 2, 0), cell(table, 0, 2), CellParagraph { paragraph: 1, ..neighbor }] {
            let request = ReplaceCellText {
                version: edited, range: CellTextRange { paragraph: target, bytes: 0..0 }, replacement: "위조",
            };
            assert!(editor.replace_cell_text(request).is_err(), "{what}: text at {target:?}");
            assert!(editor.set_cell_bold(edited, target, true).is_err(), "{what}: bold at {target:?}");
        }
        let missing = TableAddress { control: table.control + 1, ..table };
        assert_eq!(editor.insert_simple_table_row(edited, missing, 1), Err(DocumentError::InvalidRange), "{what}: missing table");
        assert_eq!(editor.insert_table_column(edited, missing, 0, TableColumnSide::Right), Err(DocumentError::InvalidRange),
            "{what}: missing table column");
        current.assert_unchanged(&editor, edited, &format!("{what} forged"));

        // The current version still refuses the protected cell.
        assert_eq!(editor.replace_cell_text(intrude(edited, table)), Err(DocumentError::Unsupported), "{what}: protected cell");

        // The other tab edits itself only through its own version.
        let own = editor.replace_cell_text(rename_neighbor(second, table)).unwrap().version;
        assert_eq!(own.document, second.document);
        current.assert_unchanged(&editor, edited, &format!("{what} other tab"));

        // A closed tab's version names no document.
        editor.close_document(own).unwrap();
        assert_eq!(editor.replace_cell_text(rename_neighbor(own, table)), Err(DocumentError::DocumentNotFound), "{what}: closed");
        assert_eq!(editor.insert_simple_table_row(own, table, 1), Err(DocumentError::DocumentNotFound), "{what}: closed row");
        assert_eq!(editor.set_table_cell_size(own, neighbor, size), Err(DocumentError::DocumentNotFound), "{what}: closed size");
        current.assert_unchanged(&editor, edited, &format!("{what} closed"));

        // The current version still undoes its one edit.
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.cell_paragraph(undone, neighbor), Ok("이웃"), "{what}: undo");
    }
}
