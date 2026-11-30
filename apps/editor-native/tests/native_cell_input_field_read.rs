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

#[test]
fn root_cell_input_field_keeps_block_view_boundary_across_processes() {
    use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
    const ROOT: &str = "JUEONY_N016_VIEW_BOUNDARY_TEMP";
    if let Some(root) = std::env::var_os(ROOT) {
        verify_cell_view_boundary(std::path::Path::new(&root), false);
        return;
    }

    let scratch = tempfile::tempdir().unwrap();
    let workspaces_dir = scratch.path().join("workspaces");
    std::fs::create_dir(&workspaces_dir).unwrap();
    std::fs::create_dir(scratch.path().join("views")).unwrap();
    let mut workspaces = WorkspaceStore::open(&workspaces_dir).unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "셀 보기 1" }).unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "셀 보기 2" }).unwrap();

    let mut editor = open();
    let version = editor.open_document(&fixture()).unwrap();
    for (name, format) in [("field.hwp", DocumentFormat::Hwp), ("field.hwpx", DocumentFormat::Hwpx)] {
        let bytes = editor.encode_document(version, format).unwrap();
        std::fs::write(scratch.path().join(name), bytes).unwrap();
    }
    verify_cell_view_boundary(scratch.path(), true);
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "root_cell_input_field_keeps_block_view_boundary_across_processes", "--nocapture"])
        .env(ROOT, scratch.path()).output().unwrap();
    assert!(child.status.success() && String::from_utf8_lossy(&child.stdout).contains("1 passed"),
        "{} {}", String::from_utf8_lossy(&child.stdout), String::from_utf8_lossy(&child.stderr));
}

fn verify_cell_view_boundary(root: &std::path::Path, publish: bool) {
    use jueony_editor_native::{
        CellTextPosition,
        view_preferences::{CellCoordinate, CellTablePath, CellViewLocation, StoredCellSelection,
            ViewPreferencesError, ViewPreferencesStore, input_field_view::CellInputFieldView},
        workspaces::WorkspaceStore,
    };
    let workspaces = WorkspaceStore::open(&root.join("workspaces")).unwrap();
    let workspace = workspaces.state().active_workspace().unwrap();
    let other = workspaces.state().workspaces().iter().find(|entry| entry.id() != workspace).unwrap().id();
    let views = root.join("views");
    for (name, neighbor) in [("field.hwp", "field.hwpx"), ("field.hwpx", "field.hwp")] {
        let path = root.join(name).canonicalize().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let store = ViewPreferencesStore::open_document(&views, workspace, &path).unwrap();
        let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
        let mut editor = open();
        let version = editor.open_document(&bytes).unwrap();
        let table = editor.tables(version, Paragraph { section: 0, index: 1 }).unwrap()[0];
        let paragraph = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
        let field = editor.cell_input_field(version, CellInputFieldAddress {
            paragraph, control: 0, field_id: 11,
        }).unwrap();
        let resolver = editor.cell_view_resolver(version).unwrap();
        assert_eq!(field.value, "가😀나");
        // Both endpoints of a reverse field selection are valid UTF-8 but
        // neither can enter the legacy ordinary cell caret view.
        for byte in [field.bytes.end, field.bytes.start] {
            assert!(matches!(StoredCellSelection::capture_root_caret(
                fingerprint, CellTextPosition { paragraph, byte }, &resolver,
            ), Err(ViewPreferencesError::InvalidCellPath)));
        }
        let cell = CellCoordinate { row: 0, column: 1 };
        let block = CellViewLocation::Block { anchor: cell, focus: cell };
        let table_path = CellTablePath::new(table, &[]).unwrap();
        let field_view = store.load_cell_input_field_view().unwrap();
        let reverse = ("가😀".len(), 0);
        let snapshot = store.load().unwrap();
        if publish {
            let selection = StoredCellSelection::capture(fingerprint, table_path, block, &resolver).unwrap();
            let view = snapshot.value().unwrap_or(jueony_editor_native::view_preferences::ViewPreferences::FitPage);
            store.save_document_cell_state(&snapshot, view, None, selection).unwrap();
            let selection = CellInputFieldView::capture(fingerprint, &field, reverse).unwrap();
            store.save_cell_input_field_view(&field_view, selection).unwrap();
            continue;
        }

        let saved_field = field_view.value().unwrap();
        assert_eq!(saved_field.clone().restore(fingerprint, &field), Some(reverse));
        let neighbor_field = editor.cell_input_field(version, CellInputFieldAddress {
            paragraph: CellParagraph { column: 0, ..paragraph }, control: 0, field_id: 10,
        }).unwrap();
        assert_eq!(neighbor_field.value, field.value);
        assert_eq!(neighbor_field.bytes, field.bytes);
        assert_eq!(saved_field.clone().restore(fingerprint, &neighbor_field), None);
        assert!(CellInputFieldView::capture(fingerprint, &field, (4, 0)).is_none());

        let saved = snapshot.cell_selection().unwrap();
        assert_eq!(saved.restore(fingerprint, &resolver).unwrap(), (&table_path, block));
        let other_path = root.join(neighbor).canonicalize().unwrap();
        for scope in [
            ViewPreferencesStore::open_document(&views, other, &path).unwrap(),
            ViewPreferencesStore::open_document(&views, workspace, &other_path).unwrap(),
        ] {
            let swapped = scope.cell_document_fingerprint(&bytes).unwrap();
            assert_eq!(saved_field.clone().restore(swapped, &field), None);
            assert!(matches!(saved.restore(swapped, &resolver), Err(ViewPreferencesError::DocumentChanged)));
        }
        let changed = store.cell_document_fingerprint(&[]).unwrap();
        assert_eq!(saved_field.restore(changed, &field), None);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(matches!(saved.restore(changed, &resolver), Err(ViewPreferencesError::DocumentChanged)));
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
    }
}

#[test]
fn root_cell_input_field_hit_resolves_exact_layout_owner() {
    use jueony_editor_native::view_preferences::{
        CellCoordinate, CellTablePath, DocumentCellViewResolver, EngineCellViewResolver,
    };

    let mut writer = open();
    let source = writer.open_document(&fixture()).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = writer.encode_document(source, format).unwrap();
        let mut editor = open();
        let version = editor.open_document(&bytes).unwrap();
        let table = editor.tables(version, Paragraph { section: 0, index: 1 }).unwrap()[0];
        let path = CellTablePath::new(table, &[]).unwrap();
        let resolver: DocumentCellViewResolver<'_> = editor.cell_view_resolver(version).unwrap();
        let resolver: &EngineCellViewResolver<'_> = &resolver;
        for column in [0, 1] {
            let cell = CellCoordinate { row: 0, column };
            let (page, regions) = resolver.block(&path, cell, cell).unwrap();
            let [bounds] = regions.as_slice() else { panic!("expected one cell frame") };
            let found = (1..bounds.height.ceil() as u32).find_map(|dy| {
                (1..160.min(bounds.width.ceil() as u32)).find_map(|dx| {
                    let x = bounds.x + f64::from(dx);
                    let y = bounds.y + f64::from(dy);
                    resolver.input_field_hit(page, x, y).filter(|(_, byte)| *byte == 3)
                })
            });
            let (field, byte) = found.unwrap_or_else(|| panic!("missing layout hit for {format:?} cell {column}"));
            let address = CellInputFieldAddress {
                paragraph: CellParagraph { table, row: 0, column, paragraph: 0 },
                control: 0, field_id: u32::from(column) + 10,
            };
            assert_eq!((field.address, field.bytes, field.value, byte), (address, 3..13, "가😀나", 3));
            let neighbor = CellParagraph { column: 1 - column, ..address.paragraph };
            assert!(editor.cell_input_field(version, CellInputFieldAddress { paragraph: neighbor, ..address }).is_err());
            assert!(resolver.input_field_hit(page, bounds.x - 1.0, bounds.y - 1.0).is_none());
            assert!(resolver.input_field_hit(page, bounds.x + bounds.width - 1.0, bounds.y + 1.0).is_none());
        }
        assert!(resolver.input_field_hit(u32::MAX, 0.0, 0.0).is_none());
        let updated = editor.replace_text(jueony_editor_native::ReplaceText {
            version,
            range: jueony_editor_native::TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "수정",
        }).unwrap();
        assert_ne!(updated, version);
        assert!(matches!(editor.cell_view_resolver(version), Err(DocumentError::StaleVersion)));
    }
}
