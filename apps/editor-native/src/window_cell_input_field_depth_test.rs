use super::*;
use super::super::super::window_footnote_test::exercise_story_modal_selection;
use jueony_editor_native::workspaces::WorkspaceCommand;

const ROOT: &str = "JUEONY_N016_DEPTH_MATRIX_RESTART_ROOT";
const PREFIX: &str = "n016-depth-matrix-";
const TEST: &str = "window::window_input_field_test::cell_input_field_test::depth_test::n016_input_field_selections_restore_at_each_supported_depth";
const FORMATS: [(&str, DocumentFormat); 2] = [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)];

#[test]
fn n016_input_field_selections_restore_at_each_supported_depth() {
    window_tabs_test::on_worker_desktop(TEST, || {
        if let Some(root) = std::env::var_os(ROOT) {
            let root = PathBuf::from(root).canonicalize().unwrap();
            assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
            assert!(root.file_name().unwrap().to_string_lossy().starts_with(PREFIX));
            exercise_depth_matrix(&root, true);
            return;
        }

        let root = tempfile::Builder::new().prefix(PREFIX).tempdir().unwrap();
        exercise_depth_matrix(root.path(), false);
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST, "--nocapture", "--test-threads=1"])
            .env(ROOT, root.path())
            .output()
            .unwrap();
        assert!(child.status.success() && String::from_utf8_lossy(&child.stdout).contains("1 passed"),
            "{} {}", String::from_utf8_lossy(&child.stdout), String::from_utf8_lossy(&child.stderr));
        print!("{}", String::from_utf8_lossy(&child.stdout));
    });
}

fn exercise_depth_matrix(root: &std::path::Path, restarted: bool) {
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    if !restarted {
        let workspace_dir = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        WorkspaceStore::open(&workspace_dir).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "누름틀 깊이 검사" }).unwrap();
    }
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
    let seed = (!restarted).then(|| fixture(VALUE));
    let mut editor = jueony_editor_native::open();
    for depth in 1..=8 {
        let source = seed.as_ref().map(|bytes| editor.open_document(&depth_fixture(bytes, depth, false)).unwrap());
        for (ext, format) in FORMATS {
            let encoded = source.map(|version| editor.encode_document(version, format).unwrap());
            for (label, utf16_range, utf8_range) in [
                ("full", (0, VALUE.encode_utf16().count()), (0, VALUE.len())),
                ("reverse", ("가😀".encode_utf16().count(), 0), ("가😀".len(), 0)),
            ] {
                let path = root.join(format!("depth-{depth}-{label}.{ext}"));
                if let Some(bytes) = &encoded {
                    std::fs::write(&path, bytes).unwrap();
                }
                let bytes = std::fs::read(&path).unwrap();
                let column = ((depth + usize::from(label == "reverse")) % 2) as u16;
                exercise_field_document(&window, path, &bytes, depth, column, (utf16_range, utf8_range), restarted);
            }
        }
    }
    if let Some(seed) = seed {
        verify_locked_outer_table(root, &seed);
    }

    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
}

fn exercise_field_document(
    window: &Window, path: PathBuf, bytes: &[u8], depth: usize, selected_column: u16,
    selection: ((usize, usize), (usize, usize)), restarted: bool,
) {
    let (utf16_range, utf8_range) = selection;
    let case = path.file_name().unwrap().to_string_lossy();
    println!("{case}: {}", if restarted { "fresh process" } else { "initial process" });
    let mut control = jueony_editor_native::open();
    let model = control.open_document(bytes).unwrap();
    verify_source(&control.encode_document(model, DocumentFormat::Hwpx).unwrap(), depth, false);
    let owner_path = owner_path(&control, model, depth);
    let state = &window.state;
    state.open_document_path(window.hwnd, path.clone());
    let version = state.preview.borrow().document_version();
    let tab = state.active_document_tab();
    let click = |column| {
        click_cell_input_field(window, &control, model, &owner_path, column);
        let preview = state.preview.borrow();
        assert_eq!(preview.cell_input_field_path(), Some(&owner_path), "{case}");
        let (owner, value) = preview.cell_input_field_view().unwrap();
        let field = preview.selected_cell_input_field(&owner).unwrap();
        assert_eq!((owner.address.paragraph.row, owner.address.paragraph.column,
            owner.address.paragraph.paragraph, owner.address.field_id),
            (0, column, 0, 30 + u32::from(column)), "{case}");
        assert_eq!((value, field.value, field.bytes), (VALUE, VALUE, 0..VALUE.len()), "{case}");
        owner
    };
    let sibling_column = 1 - selected_column;
    let sibling = click(sibling_column);
    assert_eq!(state.open_cell_input_field_view(&sibling).unwrap().range, None, "{case}");
    let owner = click(selected_column);
    assert_eq!(state.open_cell_input_field_view(&owner).unwrap().range, restarted.then_some(utf8_range), "{case}");
    let input = (!restarted).then_some(utf16_range);
    assert_eq!(exercise_story_modal_selection(window, MenuCommand::EditBodyInputField, input, false), utf16_range, "{case}");
    assert_eq!(state.open_cell_input_field_view(&owner).unwrap().range, Some(utf8_range), "{case}");
    assert!(!state.preview.borrow_mut().capture_cell_input_field_view(&sibling, VALUE, utf8_range), "{case}");
    assert!(!state.preview.borrow_mut().capture_cell_input_field_view(&owner, VALUE, (4, 0)), "{case}");
    let sibling = click(sibling_column);
    assert_eq!(state.open_cell_input_field_view(&sibling).unwrap().range, None, "{case}");
    let preview = state.preview.borrow();
    assert_eq!(preview.document_version(), version, "{case}");
    assert_eq!(state.active_document_tab(), tab, "{case}");
    assert!(!preview.has_unsaved_changes(), "{case}");
    assert_eq!(std::fs::read(&path).unwrap(), bytes, "{case}");
}

fn owner_path(editor: &jueony_editor_native::Jueony, version: DocumentVersion, depth: usize) -> CellTablePath {
    let roots = editor.tables(version, TABLE).unwrap();
    let [root] = roots.as_slice() else { panic!("depth {depth}: one root table") };
    let owner = NestedTableOwner { cell: CellCoordinate { row: 0, column: 0 }, paragraph: 0, control: 0 };
    CellTablePath::new(*root, &vec![owner; depth - 1]).unwrap()
}

fn verify_locked_outer_table(root: &std::path::Path, seed: &[u8]) {
    const DEPTH: usize = 3;
    let mut editor = jueony_editor_native::open();
    let locked = editor.open_document(&depth_fixture(seed, DEPTH, true)).unwrap();
    for (ext, format) in FORMATS {
        let locked_path = root.join(format!("depth-{DEPTH}-locked.{ext}"));
        std::fs::write(&locked_path, editor.encode_document(locked, format).unwrap()).unwrap();
        let ready_path = root.join(format!("depth-{DEPTH}-full.{ext}"));
        for (expected_lock, path) in [(false, ready_path), (true, locked_path)] {
            let bytes = std::fs::read(&path).unwrap();
            let model = editor.open_document(&bytes).unwrap();
            verify_source(&editor.encode_document(model, DocumentFormat::Hwpx).unwrap(), DEPTH, expected_lock);
            let owner = owner_path(&editor, model, DEPTH).root();
            let root = rhwp_wrap::TableAddress {
                anchor: rhwp_wrap::BodyParagraph { section: owner.anchor.section, paragraph: owner.anchor.index },
                control: owner.control,
            };
            let leaf = rhwp_wrap::CellViewPosition {
                root,
                owners: vec![rhwp_wrap::NestedTableOwner { row: 0, column: 0, paragraph: 0, control: 0 }; DEPTH - 1],
                row: 0, column: 0, paragraph: 0, byte: 0,
            };
            let document = rhwp_wrap::open_document(&bytes).unwrap();
            let [start, end] = [0, "가".len()].map(|byte| {
                document.view_cell_caret(&rhwp_wrap::CellViewPosition { byte, ..leaf.clone() })
                    .unwrap_or_else(|| panic!("{}: rendered caret at byte {byte} for {leaf:?}", path.display()))
            });
            assert_eq!(start.page_index, end.page_index);
            assert!(start.x < end.x);
            let (page, x, y) = (start.page_index, (start.x + end.x) / 2.0, start.y + start.height / 2.0);
            let (hit, _) = document.view_cell_hit(page, x, y)
                .unwrap_or_else(|| panic!("{}: underlying cell hit at ({x}, {y})", path.display()));
            assert_eq!(hit, rhwp_wrap::CellViewPosition { byte: hit.byte, ..leaf.clone() });
            let address = rhwp_wrap::CellInputFieldAddress {
                paragraph: rhwp_wrap::CellParagraph { table: root, row: 0, column: 0, paragraph: 0 },
                control: 0, field_id: 30,
            };
            let pointer = document.view_nested_cell_input_field(page, x, y);
            let source = document.nested_cell_input_field(address, &leaf.owners);
            if expected_lock {
                assert!(pointer.is_none() && source.is_none(), "{ext}: locked outer table must block both field routes");
            } else {
                let (owners, field, _, _) = pointer.expect("unlocked rendered field");
                assert_eq!(owners, leaf.owners);
                assert_eq!((field.address, field.value), (address, VALUE));
                assert_eq!(source.unwrap(), field);
            }
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
        println!("{ext}: source and click lookup excluded the field behind a locked outer table");
    }
}

fn depth_fixture(seed: &[u8], depth: usize, outer_locked: bool) -> Vec<u8> {
    rewrite_section_xml(seed, |mut xml| {
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let table = tree.descendants().find(|node| node.has_tag_name("tbl")).unwrap();
        let range = table.range();
        let border = table.attribute("borderFillIDRef").unwrap();
        let mut nested = String::new();
        // Visible anchor text prevents the renderer from treating a 1×1 parent as a transparent wrapper.
        // Each parent also reserves room for that anchor's line, the cell inset and the entire child frame.
        for level in (0..depth).rev() {
            let remaining = depth - 1 - level;
            let leaf = remaining == 0;
            let width = 20_000 + 3_000 * remaining;
            let height = 2_200 + 3_800 * remaining;
            let columns = if leaf { 2 } else { 1 };
            let cell_width = width / columns;
            let mut cells = String::new();
            for column in 0..columns {
                let content = if leaf {
                    field_xml(30 + column, VALUE)
                        .replace("<hp:t>가😀</hp:t>", "")
                        .replace("<hp:t>끝</hp:t>", "")
                } else {
                    format!("<hp:t>상위 {level}</hp:t>{nested}")
                };
                cells.push_str(&format!(concat!(
                    r#"<hp:tc name="" header="0" hasMargin="0" protect="0" editable="0" dirty="0" borderFillIDRef="{border}">"#,
                    r#"<hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="TOP" linkListIDRef="0" linkListNextIDRef="0" textWidth="0" textHeight="0" hasTextRef="0" hasNumRef="0">"#,
                    r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0">{content}</hp:run>"#,
                    r#"<hp:linesegarray><hp:lineseg textpos="0" vertpos="0" vertsize="1000" textheight="1000" baseline="850" spacing="600" horzpos="0" horzsize="{inner_width}" flags="393216"/></hp:linesegarray>"#,
                    r#"</hp:p></hp:subList><hp:cellAddr colAddr="{column}" rowAddr="0"/><hp:cellSpan colSpan="1" rowSpan="1"/>"#,
                    r#"<hp:cellSz width="{cell_width}" height="{height}"/><hp:cellMargin left="400" right="400" top="150" bottom="150"/></hp:tc>"#,
                ), border = border, content = content, inner_width = cell_width - 800, column = column,
                    cell_width = cell_width, height = height));
            }
            nested = format!(concat!(
                r#"<hp:tbl id="{id}" zOrder="0" numberingType="NONE" textWrap="TOP_AND_BOTTOM" textFlow="BOTH_SIDES" lock="{lock}" dropcapstyle="None" pageBreak="NONE" repeatHeader="0" rowCnt="1" colCnt="{columns}" cellSpacing="0" borderFillIDRef="{border}" noAdjust="0">"#,
                r#"<hp:sz width="{width}" widthRelTo="ABSOLUTE" height="{height}" heightRelTo="ABSOLUTE" protect="0"/>"#,
                r#"<hp:pos treatAsChar="0" affectLSpacing="0" flowWithText="0" allowOverlap="0" holdAnchorAndSO="0" vertRelTo="PARA" horzRelTo="PARA" vertAlign="TOP" horzAlign="LEFT" vertOffset="0" horzOffset="0"/>"#,
                r#"<hp:outMargin left="0" right="0" top="0" bottom="0"/><hp:inMargin left="400" right="400" top="150" bottom="150"/>"#,
                r#"<hp:tr>{cells}</hp:tr></hp:tbl>"#,
            ), id = 100 + level, columns = columns, border = border, width = width, height = height, cells = cells,
                lock = u8::from(outer_locked && level == 0));
        }
        xml.replace_range(range, &nested);
        xml
    })
}

fn verify_source(bytes: &[u8], depth: usize, outer_locked: bool) {
    let xml = section_xml(bytes);
    let tree = roxmltree::Document::parse(&xml).unwrap();
    let tables: Vec<_> = tree.descendants().filter(|node| node.has_tag_name("tbl")).collect();
    assert_eq!(tables.len(), depth);
    assert_eq!(tables[0].attribute("lock"), Some(if outer_locked { "1" } else { "0" }));
    assert!(tables[1..].iter().all(|table| table.attribute("lock") == Some("0")));
    for (level, table) in tables[..depth - 1].iter().enumerate() {
        let anchor = format!("상위 {level}");
        let text = table.descendants().find(|node| node.has_tag_name("t")).unwrap();
        assert_eq!(text.text(), Some(anchor.as_str()));
    }
    for (id, column) in [("30", "0"), ("31", "1")] {
        let begin = tree.descendants().find(|node| node.has_tag_name("fieldBegin")
            && node.attribute("id") == Some(id)).unwrap();
        assert_eq!(begin.attribute("type"), Some("CLICK_HERE"));
        let coords: Vec<_> = begin.ancestors().filter(|node| node.has_tag_name("tc"))
            .map(|cell| cell.children().find(|node| node.has_tag_name("cellAddr")).unwrap())
            .map(|addr| (addr.attribute("rowAddr").unwrap(), addr.attribute("colAddr").unwrap()))
            .collect();
        assert_eq!(coords.len(), depth);
        assert_eq!(coords[0], ("0", column));
        assert!(coords[1..].iter().all(|coord| *coord == ("0", "0")));
        let paragraph = begin.ancestors().find(|node| node.has_tag_name("p")).unwrap();
        let end = paragraph.descendants().find(|node| node.has_tag_name("fieldEnd")).unwrap();
        assert_eq!(end.attribute("beginIDRef"), Some(id));
        let value: String = paragraph.descendants().filter(|node| node.has_tag_name("t"))
            .filter_map(|node| node.text()).collect();
        assert_eq!(value, VALUE);
    }
}
