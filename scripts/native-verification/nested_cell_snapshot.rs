use jueony_editor_native::{
    open, DocumentFormat, Paragraph,
    view_preferences::{
        CellCoordinate, CellTablePath, CellViewLocation, CellViewResolver, NestedTableOwner,
        StoredCellSelection, ViewPreferences, ViewPreferencesError, ViewPreferencesStore,
    },
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use std::{fs, path::PathBuf};

fn main() {
    let mut args = std::env::args_os().skip(1);
    let fixture = PathBuf::from(args.next().expect("Expected a HWPX fixture"));
    let root = PathBuf::from(args.next().expect("Expected a new output directory"));
    let require_end_caret = match args.next() {
        None => false,
        Some(flag) if flag == "--require-end-caret" && args.next().is_none() => true,
        _ => panic!("Usage: nested_cell_snapshot <hwpx-fixture> <new-root> [--require-end-caret]"),
    };
    fs::create_dir(&root).unwrap();
    let root = root.canonicalize().unwrap();
    let hwpx = fs::read(&fixture).unwrap();
    let mut editor = open();
    let model = editor.open_document(&hwpx).unwrap();
    let hwp = editor.encode_document(model, DocumentFormat::Hwp).unwrap();
    editor.close_document(model).unwrap();
    let mut workspaces = WorkspaceStore::open(&root).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
        WorkspaceCommand::CreateWorkspace { name: "검수 합성 업무" },
    ).unwrap() else { panic!("Expected a new synthetic workspace") };
    let focus = CellCoordinate { row: 0, column: 0 };
    let anchor = CellCoordinate { row: 1, column: 1 };
    let owners = [
        NestedTableOwner { cell: CellCoordinate { row: 0, column: 1 }, paragraph: 0, control: 0 },
        NestedTableOwner { cell: CellCoordinate { row: 1, column: 0 }, paragraph: 0, control: 0 },
    ];
    let mut missing_end_carets = Vec::new();
    for (name, bytes) in [("nested.hwp", hwp.as_slice()), ("nested.hwpx", hwpx.as_slice())] {
        let file = root.join(name);
        fs::write(&file, bytes).unwrap();
        let version = editor.open_file(file.clone()).unwrap();
        let table = (0..8).find_map(|index| {
            editor.tables(version, Paragraph { section: 0, index }).ok()?.into_iter().next()
        }).expect("Expected the synthetic root table");
        let path = CellTablePath::new(table, &owners).unwrap();
        let store = ViewPreferencesStore::open_document(&root, workspace, &file).unwrap();
        let fingerprint = store.cell_document_fingerprint(bytes).unwrap();
        let (location, end) = {
            let resolver = editor.cell_view_resolver(version).unwrap();
            let text = resolver.cell_paragraph(&path, focus, 0).unwrap();
            assert_eq!(text, "중첩 셀🙂");
            let location = CellViewLocation::Caret { cell: focus, paragraph: 0, byte: "중".len() as u32 };
            let end = CellViewLocation::Caret { cell: focus, paragraph: 0, byte: text.len() as u32 };
            let invalid = CellViewLocation::Caret { cell: focus, paragraph: 0, byte: text.len() as u32 - 1 };
            assert!(matches!(StoredCellSelection::capture(fingerprint, path.clone(), invalid, &resolver),
                Err(ViewPreferencesError::InvalidCellPath)));
            let snapshot = StoredCellSelection::capture(fingerprint, path.clone(), location, &resolver).unwrap();
            store.save_document_cell_state(&store.load().unwrap(), ViewPreferences::FitPage, None, snapshot).unwrap();
            (location, end)
        };
        editor.close_document(version).unwrap();
        let reopened = editor.open_file(file.clone()).unwrap();
        let resolver = editor.cell_view_resolver(reopened).unwrap();
        let store = ViewPreferencesStore::open_document(&root, workspace, &file).unwrap();
        let loaded = store.load().unwrap();
        let selection = loaded.cell_selection().unwrap();
        assert_eq!(selection.restore(fingerprint, &resolver).unwrap(), (&path, location));
        let caret = resolver.caret(&path, location).expect("Expected a visible nested caret");
        assert_eq!(caret.page_index, 0);
        assert!(caret.x.is_finite() && caret.y.is_finite() && caret.height > 0.0);
        let end_snapshot = StoredCellSelection::capture(fingerprint, path.clone(), end, &resolver).unwrap();
        store.save_document_cell_state(&loaded, ViewPreferences::FitPage, None, end_snapshot).unwrap();
        editor.close_document(reopened).unwrap();
        let reopened = editor.open_file(file.clone()).unwrap();
        let resolver = editor.cell_view_resolver(reopened).unwrap();
        let store = ViewPreferencesStore::open_document(&root, workspace, &file).unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(loaded.cell_selection().unwrap().restore(fingerprint, &resolver).unwrap(), (&path, end));
        let end_geometry = resolver.caret(&path, end);
        println!("{name}: final emoji boundary geometry available={}", end_geometry.is_some());
        if let Some(rect) = end_geometry {
            assert_eq!(rect.page_index, 0);
            assert!(rect.x.is_finite() && rect.y.is_finite() && rect.height.is_finite() && rect.height > 0.0);
            println!("{name}: interior ({:.3}, {:.3}), end ({:.3}, {:.3}), height={:.3} DIP",
                caret.x, caret.y, rect.x, rect.y, rect.height);
            assert!(rect.y > caret.y || (rect.y == caret.y && rect.x > caret.x));
        } else {
            missing_end_carets.push(name);
        }
        let block = CellViewLocation::Block { anchor, focus };
        let snapshot = StoredCellSelection::capture(fingerprint, path.clone(), block, &resolver).unwrap();
        store.save_document_cell_state(&loaded, ViewPreferences::FitPage, None, snapshot).unwrap();
        editor.close_document(reopened).unwrap();
        let reopened = editor.open_file(file.clone()).unwrap();
        let resolver = editor.cell_view_resolver(reopened).unwrap();
        let store = ViewPreferencesStore::open_document(&root, workspace, &file).unwrap();
        let loaded = store.load().unwrap();
        let selection = loaded.cell_selection().unwrap();
        assert_eq!(selection.restore(fingerprint, &resolver).unwrap(), (&path, block));
        let (page, cells) = resolver.block(&path, anchor, focus).expect("Expected the nested F5 block");
        assert_eq!((page, cells.len()), (0, 4));
        assert!(cells.iter().all(|cell| cell.width > 0.0 && cell.height > 0.0));
        assert!(matches!(selection.restore(store.cell_document_fingerprint(b"changed").unwrap(), &resolver),
            Err(ViewPreferencesError::DocumentChanged)));
        assert_eq!(fs::read(&file).unwrap(), bytes);
        println!("{name}: two owners, second-open caret page 1, reversed F5 endpoints, four visible cells, source preserved");
    }
    assert_eq!(fs::read(fixture).unwrap(), hwpx);
    assert!(!require_end_caret || missing_end_carets.is_empty(),
        "Missing geometry after the final emoji in {}", missing_end_carets.join(", "));
}
