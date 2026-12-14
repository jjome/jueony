use super::*;
use jueony_editor_native::{
    DocumentFormat, ReplaceText, TextRange,
    note_editing::{BodyNoteKind, ReplaceBodyNoteText},
    view_preferences::{CellCoordinate, CellTablePath, CellViewLocation, CellViewResolver, StoredCellSelection,
        NestedTableOwner, ViewPreferencesError, ViewPreferencesStore},
};
use std::io::{Cursor, Read, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

#[path = "window_cell_input_field_depth_test.rs"]
mod depth_test;

const RESTART_ROOT: &str = "JUEONY_N016_SYNTHETIC_CELL_FIELD_ROOT";
const RESTART_TEST: &str = "window::window_input_field_test::cell_input_field_test::cell_input_field_boundary_probe";
const NOTE: TextPosition = TextPosition { paragraph: Paragraph { section: 0, index: 1 }, byte: 7 };
const TABLE: Paragraph = Paragraph { section: 0, index: 2 };
const VALUE: &str = "가😀나다";
const DEEP_ROOT: &str = "JUEONY_N016_SYNTHETIC_DEEP_FIELD_ROOT";
const DEEP_PROBE: &str = "window::window_input_field_test::cell_input_field_test::deep_input_field_boundary_probe";

fn fixture(cell_value: &str) -> Vec<u8> {
    field_fixture(cell_value, false)
}

fn field_fixture(cell_value: &str, deep: bool) -> Vec<u8> {
    let mut editor = jueony_editor_native::open();
    let first = Paragraph { section: 0, index: 0 };
    let blank = editor.create_document().unwrap();
    let body = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "ROOT_SLOT각😀주",
    }).unwrap();
    let split = editor.split_paragraph(body, TextPosition { paragraph: first, byte: "ROOT_SLOT".len() }).unwrap();
    let split = editor.split_paragraph(split.version, TextPosition { paragraph: NOTE.paragraph, byte: "각😀주".len() }).unwrap();
    let table_version = editor.insert_table(split.version, split.caret, 1, 2).unwrap();
    let kind = if deep { BodyNoteKind::Endnote } else { BodyNoteKind::Footnote };
    let note = editor.add_body_note(table_version, NOTE, kind).unwrap();
    let end = editor.body_note_text(note.version, note.address).unwrap().len();
    let note = editor.replace_body_note_text(ReplaceBodyNoteText {
        version: note.version, address: note.address, bytes: end..end, replacement: "각😀끝",
    }).unwrap();
    let saved = editor.encode_document(note.version, DocumentFormat::Hwpx).unwrap();
    rewrite_section_xml(&saved, |mut xml| {
        let tree = roxmltree::Document::parse(&xml).unwrap();
        if deep {
            let range = tree.descendants().find(|node| node.tag_name().name() == "tbl").unwrap().range();
            xml.replace_range(range, &deep_table(cell_value));
        } else {
            let cells = tree.descendants().filter(|node| node.tag_name().name() == "tc")
                .map(|cell| cell.descendants().find(|node| node.tag_name().name() == "run").unwrap().range())
                .collect::<Vec<_>>();
            assert_eq!(cells.len(), 2);
            for (id, span) in cells.into_iter().enumerate().rev() {
                xml.replace_range(span, &format!("<hp:run charPrIDRef=\"0\">{}</hp:run>", field_xml(id + 10, cell_value)));
            }
        }
        assert_eq!(xml.matches("<hp:t>ROOT_SLOT</hp:t>").count(), 1);
        xml.replace("<hp:t>ROOT_SLOT</hp:t>", &field_xml(12, VALUE))
    })
}

pub(super) fn rewrite_section_xml(bytes: &[u8], rewrite: impl FnOnce(String) -> String) -> Vec<u8> {
    let mut input = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    let mut rewrite = Some(rewrite);
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        output.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        if entry.name() == "Contents/section0.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            output.write_all(rewrite.take().unwrap()(xml).as_bytes()).unwrap();
        } else {
            std::io::copy(&mut entry, &mut output).unwrap();
        }
    }
    assert!(rewrite.is_none());
    output.finish().unwrap().into_inner()
}

fn section_xml(bytes: &[u8]) -> String {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name("Contents/section0.xml").unwrap().read_to_string(&mut xml).unwrap();
    xml
}

fn deep_table(value: &str) -> String {
    let source = section_xml(include_bytes!("../tests/fixtures/nested-cell-state.hwpx"));
    let tree = roxmltree::Document::parse(&source).unwrap();
    let root = tree.descendants().find(|node| node.tag_name().name() == "tbl").unwrap();
    let inner = root.descendants().filter(|node| node.tag_name().name() == "tbl").nth(2).unwrap();
    let run = inner.descendants().find(|node| node.tag_name().name() == "run").unwrap();
    let root_range = root.range();
    let mut table = source[root_range.clone()].to_owned();
    let span = run.range();
    table.replace_range(span.start - root_range.start..span.end - root_range.start,
        &format!("<hp:run charPrIDRef=\"0\">{}</hp:run>", field_xml(10, value)));
    table.insert_str(table.find('>').unwrap() + 1, &caption_xml(11, value));
    table.replace("charPrIDRef=\"7\"", "charPrIDRef=\"0\"")
}

fn caption_xml(id: usize, value: &str) -> String {
    format!(r#"<hp:caption side="BOTTOM" fullSz="0" width="0" gap="0" lastWidth="6000"><hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="TOP" linkListIDRef="0" linkListNextIDRef="0" textWidth="0" textHeight="0" hasTextRef="0" hasNumRef="0"><hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0">{}</hp:run></hp:p></hp:subList></hp:caption>"#, field_xml(id, value))
}

fn field_xml(id: usize, value: &str) -> String {
    format!(r#"<hp:t>가😀</hp:t><hp:ctrl><hp:fieldBegin id="{id}" type="CLICK_HERE" name="시험{id}" editable="1" dirty="1"><hp:parameters cnt="1" name=""><hp:stringParam name="Command">Clickhere:set:44:Direction:wstring:2:입력 HelpState:wstring:0:  </hp:stringParam></hp:parameters></hp:fieldBegin></hp:ctrl><hp:t>{value}</hp:t><hp:ctrl><hp:fieldEnd beginIDRef="{id}"/></hp:ctrl><hp:t>끝</hp:t>"#)
}

#[test]
fn n016_depth_two_sibling_fields_have_distinct_read_only_frame_owners() {
    const ROOT: &str = "JUEONY_N016_SIBLING_FIELD_RESTART_ROOT";
    const TEST: &str = "window::window_input_field_test::cell_input_field_test::n016_depth_two_sibling_fields_have_distinct_read_only_frame_owners";
    window_tabs_test::on_worker_desktop(TEST, || {
        use jueony_editor_native::workspaces::WorkspaceCommand;
        if let Some(root) = std::env::var_os(ROOT) {
            let root = PathBuf::from(root).canonicalize().unwrap();
            assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
            assert!(root.file_name().unwrap().to_string_lossy().starts_with("n016-sibling-fields-"));
            reopen_nested_sibling_fields(&root);
            return;
        }
        let source = section_xml(include_bytes!("../tests/fixtures/nested-cell-state.hwpx"));
        let tree = roxmltree::Document::parse(&source).unwrap();
        let root = tree.descendants().find(|node| node.has_tag_name("tbl")).unwrap();
        let origin = root.range();
        let children: Vec<_> = root.descendants().filter(|node| node.has_tag_name("tbl")).skip(1).collect();
        let [first, second] = children.as_slice() else { panic!("two seed nested tables") };
        assert_eq!(first.ancestors().skip(1).filter(|node| node.has_tag_name("tbl")).count(), 1);
        assert_eq!(second.ancestors().skip(1).filter(|node| node.has_tag_name("tbl")).count(), 2);
        let destination = root.children().filter(|node| node.has_tag_name("tr"))
            .flat_map(|row| row.children().filter(|node| node.has_tag_name("tc")))
            .find(|cell| cell.children().any(|node| node.has_tag_name("cellAddr")
                && node.attribute("rowAddr") == Some("1") && node.attribute("colAddr") == Some("0")))
            .unwrap();
        let destination_run = destination.descendants().find(|node| node.has_tag_name("run")).unwrap();
        assert!(destination_run.children().filter(|node| node.is_element()).all(|node| node.has_tag_name("t")));
        let field_run = |id| {
            let field = field_xml(id, VALUE).replace("<hp:t>가😀</hp:t>", "").replace("<hp:t>끝</hp:t>", "");
            format!("<hp:run charPrIDRef=\"0\">{field}</hp:run>")
        };
        let first_run = first.descendants().find(|node| node.has_tag_name("run")).unwrap().range();
        let second_run = second.descendants().find(|node| node.has_tag_name("run")).unwrap().range();
        let second_range = second.range();
        let mut sibling = source[second_range.clone()].to_owned();
        let row = second.children().find(|node| node.has_tag_name("tr")).unwrap();
        let cells: Vec<_> = row.children().filter(|node| node.has_tag_name("tc")).collect();
        let [owner, covered] = cells.as_slice() else { panic!("two cells in the sibling's first row") };
        let span = owner.children().find(|node| node.has_tag_name("cellSpan")).unwrap();
        let size = owner.children().find(|node| node.has_tag_name("cellSz")).unwrap();
        assert_eq!(span.attribute("colSpan"), Some("1"));
        assert_eq!(size.attribute("width"), Some("9000"));
        assert_eq!(covered.children().find(|node| node.has_tag_name("cellSz")).unwrap().attribute("width"), Some("12500"));
        let mut sibling_edits = [
            (second_run, field_run(31)),
            (span.range(), source[span.range()].replacen("colSpan=\"1\"", "colSpan=\"2\"", 1)),
            (size.range(), source[size.range()].replacen("width=\"9000\"", "width=\"21500\"", 1)),
            (covered.range(), String::new()),
        ];
        sibling_edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
        for (range, replacement) in sibling_edits {
            sibling.replace_range(range.start - second_range.start..range.end - second_range.start, &replacement);
        }
        let insertion = destination_run.range().end - "</hp:run>".len();
        assert!(source[insertion..].starts_with("</hp:run>"));
        let left_cells: Vec<_> = first.children().filter(|node| node.has_tag_name("tr"))
            .map(|row| row.children().find(|node| node.has_tag_name("tc")).unwrap()).collect();
        let [vertical_owner, vertical_covered] = left_cells.as_slice() else { panic!("two first-column cells") };
        assert!(vertical_covered.range().contains(&second_range.start));
        let vertical_span = vertical_owner.children().find(|node| node.has_tag_name("cellSpan")).unwrap();
        let vertical_size = vertical_owner.children().find(|node| node.has_tag_name("cellSz")).unwrap();
        assert_eq!(vertical_span.attribute("rowSpan"), Some("1"));
        assert_eq!(vertical_size.attribute("height"), Some("282"));
        let mut replacements = vec![
            (first_run, field_run(30)),
            (vertical_span.range(), source[vertical_span.range()].replacen("rowSpan=\"1\"", "rowSpan=\"2\"", 1)),
            (vertical_size.range(), source[vertical_size.range()].replacen("height=\"282\"", "height=\"564\"", 1)),
            (vertical_covered.range(), String::new()),
            (insertion..insertion, sibling),
        ];
        // Widen the root's first column and merge both columns of the row
        // that owns the relocated nested table.
        let table_size = root.children().find(|node| node.has_tag_name("sz")).unwrap();
        assert_eq!(table_size.attribute("width"), Some("21500"));
        let size_range = table_size.range();
        let size = source[size_range.clone()].replacen("width=\"21500\"", "width=\"27500\"", 1);
        replacements.push((size_range, size));
        let mut widened = 0;
        for row in root.children().filter(|node| node.has_tag_name("tr")) {
            let cell = row.children().filter(|node| node.has_tag_name("tc")).find(|cell| {
                cell.children().any(|node| node.has_tag_name("cellAddr") && node.attribute("colAddr") == Some("0"))
            }).unwrap();
            let cell_size = cell.children().find(|node| node.has_tag_name("cellSz")).unwrap();
            assert_eq!(cell_size.attribute("width"), Some("9000"));
            let range = cell_size.range();
            let merged = cell == destination;
            if merged {
                let span = cell.children().find(|node| node.has_tag_name("cellSpan")).unwrap();
                assert_eq!(span.attribute("colSpan"), Some("1"));
                replacements.push((span.range(), source[span.range()].replacen("colSpan=\"1\"", "colSpan=\"2\"", 1)));
                let covered = row.children().filter(|item| item.has_tag_name("tc")).find(|item| *item != cell).unwrap();
                replacements.push((covered.range(), String::new()));
            }
            let new_width = if merged { "width=\"27500\"" } else { "width=\"15000\"" };
            let size = source[range.clone()].replacen("width=\"9000\"", new_width, 1);
            replacements.push((range, size));
            widened += 1;
        }
        assert_eq!(widened, 2);
        replacements.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
        let mut table = source[origin.clone()].to_owned();
        for (range, replacement) in replacements {
            table.replace_range(range.start - origin.start..range.end - origin.start, &replacement);
        }
        let table = table.replace("charPrIDRef=\"7\"", "charPrIDRef=\"0\"");
        let fixture = rewrite_section_xml(&fixture(VALUE), |mut xml| {
            let tree = roxmltree::Document::parse(&xml).unwrap();
            let span = tree.descendants().find(|node| node.has_tag_name("tbl")).unwrap().range();
            xml.replace_range(span, &table);
            xml
        });
        let scratch = tempfile::Builder::new().prefix("n016-sibling-fields-").tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "중첩 누름틀" }).unwrap();
        let mut editor = jueony_editor_native::open();
        let seed = editor.open_document(&fixture).unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        let outer_cells = [CellCoordinate { row: 0, column: 1 }, CellCoordinate { row: 1, column: 0 }];
        let leaf = CellCoordinate { row: 0, column: 0 };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(seed, format).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            let root = editor.tables(reopened, TABLE).unwrap()[0];
            let resolver = editor.cell_view_resolver(reopened).unwrap();
            let paths = outer_cells.map(|cell| CellTablePath::new(root, &[NestedTableOwner {
                cell, paragraph: 0, control: 0,
            }]).unwrap());
            assert_ne!(paths[0], paths[1]);
            let [left, right] = paths.each_ref().map(|path| {
                assert!(resolver.contains_cell(path, leaf), "{ext}: parent {:?}, leaf {leaf:?}", path.owners());
                assert!(resolver.cell_paragraph(path, leaf, 0).is_none(), "generic plain-cell projection");
                let (page, rects) = resolver.block(path, leaf, leaf).unwrap();
                let [rect] = rects.as_slice() else { panic!("one shown cell for each exact path") };
                (page, *rect)
            });
            assert_eq!(left.0, right.0, "{ext}: both owners on one page");
            assert!(left.1.x + left.1.width <= right.1.x || right.1.x + right.1.width <= left.1.x
                || left.1.y + left.1.height <= right.1.y || right.1.y + right.1.height <= left.1.y);

            let xml = section_xml(&editor.encode_document(reopened, DocumentFormat::Hwpx).unwrap());
            let tree = roxmltree::Document::parse(&xml).unwrap();
            let native = rhwp_wrap::open_document(&bytes).unwrap();
            let native_root = rhwp_wrap::TableAddress {
                anchor: rhwp_wrap::BodyParagraph { section: root.anchor.section, paragraph: root.anchor.index },
                control: root.control,
            };
            let path = scratch.path().join(format!("depth-two-siblings.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            window.draw_initial_frame().unwrap();
            let preview = state.preview.borrow();
            let (version, page) = preview.page_with_version().unwrap();
            assert_eq!(page.index, left.0);
            let tab = state.active_document_tab();
            for (index, (cell_path, (_, bounds))) in paths.iter().zip([left, right]).enumerate() {
                let id = (30 + index).to_string();
                let field = tree.descendants().find(|node| node.has_tag_name("fieldBegin")
                    && node.attribute("id") == Some(id.as_str())).unwrap();
                assert_eq!(field.ancestors().filter(|node| node.has_tag_name("tbl")).count(), 2);
                let leaf_cell = field.ancestors().find(|node| node.has_tag_name("tc")).unwrap();
                let span = leaf_cell.children().find(|node| node.has_tag_name("cellSpan")).unwrap();
                assert_eq!(span.attribute("colSpan"), Some(if index == 1 { "2" } else { "1" }));
                assert_eq!(span.attribute("rowSpan"), Some(if index == 0 { "2" } else { "1" }));
                let parent = leaf_cell.ancestors().skip(1).find(|node| node.has_tag_name("tc")).unwrap();
                let parent_span = parent.children().find(|node| node.has_tag_name("cellSpan")).unwrap();
                assert_eq!(parent_span.attribute("colSpan"), Some(if index == 1 { "2" } else { "1" }));
                let coordinates: Vec<_> = field.ancestors().filter(|node| node.has_tag_name("tc"))
                    .map(|cell| {
                        let addr = cell.children().find(|node| node.has_tag_name("cellAddr")).unwrap();
                        CellCoordinate {
                            row: addr.attribute("rowAddr").unwrap().parse().unwrap(),
                            column: addr.attribute("colAddr").unwrap().parse().unwrap(),
                        }
                    }).collect();
                assert_eq!(coordinates, [leaf, cell_path.owners()[0].cell]);
                let paragraph = field.ancestors().find(|node| node.has_tag_name("p")).unwrap();
                let end = paragraph.descendants().find(|node| node.has_tag_name("fieldEnd")).unwrap();
                assert_eq!(end.attribute("beginIDRef"), Some(id.as_str()));
                let text: String = paragraph.descendants().filter(|node| node.has_tag_name("t")).filter_map(|node| node.text()).collect();
                assert_eq!(text, VALUE);
                let visible: String = page.text.iter().filter(|run| {
                    let r = run.bounds;
                    r.x >= bounds.x && r.y >= bounds.y
                        && r.x + r.width <= bounds.x + bounds.width && r.y + r.height <= bounds.y + bounds.height
                }).map(|run| run.text.as_str()).collect();
                let owner = cell_path.owners()[0];
                let target = rhwp_wrap::CellViewPosition {
                    root: native_root,
                    owners: vec![rhwp_wrap::NestedTableOwner {
                        row: owner.cell.row, column: owner.cell.column,
                        paragraph: owner.paragraph as usize, control: owner.control as usize,
                    }],
                    row: leaf.row, column: leaf.column, paragraph: 0, byte: 0,
                };
                if visible != VALUE {
                    let (width, height) = state.document_viewport(hwnd).unwrap();
                    let view = state.view.get().page(width, height, preview.sheet());
                    let zoom = f64::from(view.zoom);
                    let left = f64::from(view.left) + bounds.x * zoom;
                    let top = f64::from(view.top) + bounds.y * zoom;
                    let right = left + bounds.width * zoom;
                    let bottom = top + bounds.height * zoom;
                    eprintln!(
                        "{ext}: field {id}, page {}, owner {owner:?}, leaf {leaf:?}, bounds {bounds:?}, +                        client DIP [{left:.2}, {top:.2}, {right:.2}, {bottom:.2}], viewport {width:.2}×{height:.2}, tab px {}",
                        page.index, state.tab_height.get(),
                    );
                    for run in &page.text {
                        let r = run.bounds;
                        let intersects = r.x < bounds.x + bounds.width && bounds.x < r.x + r.width
                            && r.y < bounds.y + bounds.height && bounds.y < r.y + r.height;
                        if intersects || (!run.text.is_empty() && VALUE.contains(run.text.as_str())) {
                            eprintln!("text run {:?}, bounds {r:?}, intersects field cell: {intersects}", run.text);
                        }
                    }
                    let midpoint = native.view_cell_hit(page.index, bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0)
                        .map(|(hit, _)| hit);
                    let carets = [0, 7].map(|byte| {
                        native.view_cell_caret(&rhwp_wrap::CellViewPosition { byte, ..target.clone() })
                            .map(|caret| (caret.page_index, caret.x, caret.y, caret.height))
                    });
                    eprintln!("native cell hit at frame center: {midpoint:?}; owner carets at bytes 0, 7: {carets:?}");
                }
                assert_eq!(visible, VALUE, "{ext}: text inside the unique frame for field {id}");
                // Backward "가😀" ends at byte 7 and starts at byte 0.
                let [anchor, focus] = [7, 0].map(|byte| {
                    assert!(text.is_char_boundary(byte));
                    let position = rhwp_wrap::CellViewPosition { byte, ..target.clone() };
                    let caret = native.view_cell_caret(&position).expect("exact rendered UTF-8 boundary");
                    assert_eq!(caret.page_index, page.index);
                    assert!(caret.x >= bounds.x && caret.x <= bounds.x + bounds.width);
                    assert!(caret.y >= bounds.y && caret.y < bounds.y + bounds.height);
                    assert!(resolver.input_field_hit(page.index, caret.x, caret.y + caret.height / 2.0).is_none(),
                        "the direct lookup has no nested owner path");
                    (position.byte, caret)
                });
                assert_eq!((anchor.0, focus.0, &text[focus.0..anchor.0]), (7, 0, "가😀"));
                assert!(anchor.1.x > focus.1.x);
                let x = (anchor.1.x + focus.1.x) / 2.0;
                let y = focus.1.y + focus.1.height / 2.0;
                let (hit, _) = native.view_cell_hit(page.index, x, y).expect("same-page interior hit");
                assert_eq!((hit.root, hit.owners, hit.row, hit.column, hit.paragraph),
                    (target.root, target.owners.clone(), target.row, target.column, target.paragraph));
                assert!(hit.byte <= anchor.0 && text.is_char_boundary(hit.byte));
                assert!(!text.is_char_boundary(4));
                let (field_path, field, byte, _) = resolver.nested_input_field_hit(page.index, x, y)
                    .expect("visible nested input field");
                assert_eq!(&field_path, cell_path);
                assert_eq!((field.address.field_id, field.value), (30 + index as u32, VALUE));
                assert!(field.value.is_char_boundary(byte));
            }
            assert_eq!(preview.document_version(), version);
            assert_eq!(state.active_document_tab(), tab);
            assert!(!preview.has_unsaved_changes());
            drop(preview);

            let click = |index: usize| {
                click_cell_input_field(&window, &editor, reopened, &paths[index], 0);
                let preview = state.preview.borrow();
                assert_eq!(preview.cell_input_field_path(), Some(&paths[index]));
                let (owner, value) = preview.cell_input_field_view().unwrap();
                assert_eq!((owner.address.field_id, value), (30 + index as u32, VALUE));
                owner
            };
            let read = |range| super::super::window_footnote_test::exercise_story_modal_selection(
                &window, MenuCommand::EditBodyInputField, range, false,
            );
            let merged = click(1);
            assert_eq!(read(Some((3, 0))), (3, 0));
            assert_eq!(state.open_cell_input_field_view(&merged).unwrap().range, Some((7, 0)));
            let other = click(0);
            assert_eq!(state.open_cell_input_field_view(&other).unwrap().range, None);
            assert!(!state.preview.borrow_mut().capture_cell_input_field_view(&merged, VALUE, (7, 0)));
            assert_eq!(state.preview.borrow().document_version(), version);

            state.open_document_path(hwnd, path.clone());
            let merged = click(1);
            assert_eq!(state.open_cell_input_field_view(&merged).unwrap().range, Some((7, 0)));
            let reopened_version = state.preview.borrow().document_version();
            assert_eq!(read(None), (3, 0));
            assert_eq!(state.preview.borrow().document_version(), reopened_version);
            assert!(!state.preview.borrow().has_unsaved_changes());
            assert_eq!(std::fs::read(&path).unwrap(), bytes);

            let vertical = scratch.path().join(format!("depth-two-vertical.{ext}"));
            std::fs::write(&vertical, &bytes).unwrap();
            state.open_document_path(hwnd, vertical.clone());
            let owner = click(0);
            assert_eq!(read(Some((3, 0))), (3, 0));
            assert_eq!(state.open_cell_input_field_view(&owner).unwrap().range, Some((7, 0)));
            assert_eq!(std::fs::read(vertical).unwrap(), bytes);
        }
        unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST, "--nocapture", "--test-threads=1"])
            .env(ROOT, scratch.path()).output().unwrap();
        assert!(result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
            "{} {}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
        print!("{}", String::from_utf8_lossy(&result.stdout));
    });
}

fn reopen_nested_sibling_fields(root: &std::path::Path) {
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
    let mut editor = jueony_editor_native::open();
    for (ext, kind) in [("hwp", "siblings"), ("hwp", "vertical"), ("hwpx", "siblings"), ("hwpx", "vertical")] {
        let path = root.join(format!("depth-two-{kind}.{ext}"));
        let bytes = std::fs::read(&path).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        let table = editor.tables(reopened, TABLE).unwrap()[0];
        state.open_document_path(hwnd, path.clone());
        let initial = state.preview.borrow().document_version();
        let vertical = (CellCoordinate { row: 0, column: 1 }, 30);
        let horizontal = (CellCoordinate { row: 1, column: 0 }, 31);
        let owners = if kind == "vertical" { [horizontal, vertical] } else { [vertical, horizontal] };
        for ((cell, field_id), range) in owners.into_iter().zip([None, Some((7, 0))]) {
            let owner = CellTablePath::new(table, &[NestedTableOwner { cell, paragraph: 0, control: 0 }]).unwrap();
            click_cell_input_field(&window, &editor, reopened, &owner, 0);
            let focus = state.preview.borrow().cell_input_field_view().unwrap().0;
            assert_eq!(focus.address.field_id, field_id);
            assert_eq!(state.open_cell_input_field_view(&focus).unwrap().range, range);
        }
        assert_eq!(super::super::window_footnote_test::exercise_story_modal_selection(
            &window, MenuCommand::EditBodyInputField, None, false,
        ), (3, 0));
        assert_eq!(state.preview.borrow().document_version(), initial);
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        println!("{ext}/{kind}: fresh process restored only the saved merged field selection");
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
}

fn verify_depth_one_fixture(bytes: &[u8], changed: &[u8], store: &ViewPreferencesStore) -> [StoredCellSelection; 2] {
    let mut editor = jueony_editor_native::open();
    let version = editor.open_document(bytes).unwrap();
    let roots = editor.tables(version, TABLE).unwrap();
    assert_eq!(roots.len(), 1);
    let path = CellTablePath::new(roots[0], &[]).unwrap();
    let resolver = editor.cell_view_resolver(version).unwrap();
    let fingerprint = store.cell_document_fingerprint(bytes).unwrap();
    let changed_fingerprint = store.cell_document_fingerprint(changed).unwrap();
    let mut altered = jueony_editor_native::open();
    let altered_version = altered.open_document(changed).unwrap();
    let altered_resolver = altered.cell_view_resolver(altered_version).unwrap();
    let selections = [0, 1].map(|column| {
        let cell = CellCoordinate { row: 0, column };
        assert!(resolver.contains_cell(&path, cell));
        assert!(altered_resolver.contains_cell(&path, cell));
        assert!(resolver.cell_paragraph(&path, cell, 0).is_none());
        let caret = CellViewLocation::Caret { cell, paragraph: 0, byte: 7 };
        assert!(matches!(StoredCellSelection::capture(fingerprint, path.clone(), caret, &resolver),
            Err(ViewPreferencesError::InvalidCellPath)));
        let location = CellViewLocation::Block { anchor: cell, focus: cell };
        let saved = StoredCellSelection::capture(fingerprint, path.clone(), location, &resolver).unwrap();
        assert_eq!(saved.restore(fingerprint, &resolver).unwrap(), (&path, location));
        assert!(matches!(saved.restore(changed_fingerprint, &altered_resolver), Err(ViewPreferencesError::DocumentChanged)));
        saved
    });
    assert_ne!(selections[0], selections[1]);
    let fields = editor.body_fields(version).unwrap();
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].value, VALUE);
    verify_cell_field_xml(&editor.encode_document(version, DocumentFormat::Hwpx).unwrap(), VALUE);
    verify_cell_field_xml(&altered.encode_document(altered_version, DocumentFormat::Hwpx).unwrap(), "나😀가다");
    selections
}

fn verify_cell_field_xml(bytes: &[u8], value: &str) {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name("Contents/section0.xml").unwrap().read_to_string(&mut xml).unwrap();
    let document = roxmltree::Document::parse(&xml).unwrap();
    let cells = document.descendants().filter(|node| node.tag_name().name() == "tc").collect::<Vec<_>>();
    assert_eq!(cells.len(), 2);
    for (column, cell) in cells.into_iter().enumerate() {
        assert_eq!(cell.ancestors().filter(|node| node.tag_name().name() == "tbl").count(), 1);
        let begin = cell.descendants().find(|node| node.tag_name().name() == "fieldBegin").unwrap();
        let end = cell.descendants().find(|node| node.tag_name().name() == "fieldEnd").unwrap();
        let coordinate = cell.children().find(|node| node.tag_name().name() == "cellAddr").unwrap();
        assert_eq!(coordinate.attribute("colAddr").unwrap().parse::<usize>().unwrap(), column);
        assert_eq!(begin.attribute("type"), Some("CLICK_HERE"));
        assert_eq!(begin.attribute("id"), end.attribute("beginIDRef"));
        let text = cell.descendants().filter(|node| node.tag_name().name() == "t")
            .filter_map(|node| node.text()).collect::<String>();
        assert_eq!(text, format!("가😀{value}끝"));
    }
}

fn visit_footnote(window: &Window, range: Option<(usize, usize)>) -> (usize, usize) {
    let state = &window.state;
    state.preview.borrow_mut().return_from_story(NOTE);
    assert!(state.preview.borrow().input_field_at_caret().unwrap().is_none());
    let original = state.preview.borrow().body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap();
    assert!(original.2.ends_with("각😀끝"));
    let selection = super::super::window_footnote_test::exercise_story_modal_selection(window, MenuCommand::EditFootnote, range, false);
    assert_eq!(state.preview.borrow().body_note_for_edit(BodyNoteKind::Footnote).unwrap(), Some(original));
    selection
}

fn exercise_cells(window: &Window, expected: &[StoredCellSelection; 2], fingerprint: jueony_editor_native::view_preferences::CellDocumentFingerprint) {
    let state = &window.state;
    state.preview.borrow_mut().return_from_story(TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 });
    assert!(state.preview.borrow().input_field_at_caret().unwrap().is_none());
    assert!(state.preview.borrow().body_note_for_edit(BodyNoteKind::Footnote).unwrap().is_none());
    for column in 0..2 {
        if column == 0 {
            position_input_field(window);
        } else {
            state.preview.borrow_mut().return_from_story(NOTE);
        }
        window_tabs_test::click_table_cell(window, 0, column, false);
        let version = state.preview.borrow().page_with_version().unwrap().0;
        assert!(state.preview.borrow().cell_view_active());
        assert_eq!(state.preview.borrow().capture_cell_view(fingerprint).as_ref(), Some(&expected[usize::from(column)]));
        assert!(state.preview.borrow().input_field_at_caret().is_err());
        assert!(state.preview.borrow().body_note_for_edit(BodyNoteKind::Footnote).unwrap().is_none());
        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::EditBodyInputField as usize)), None); }
        assert_eq!(state.preview.borrow().notice(), Some("편집할 하나의 본문 누름틀에 캐럿을 놓으세요."));
        assert_eq!(state.preview.borrow().page_with_version().unwrap().0, version);
    }
}

#[test]
fn native_cell_input_field_boundary_survives_restart() {
    window_tabs_test::on_worker_desktop("native_cell_input_field_boundary_survives_restart", || {
        use jueony_editor_native::workspaces::WorkspaceCommand;
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "셀 누름틀 경계" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let views = profile.ensure().unwrap();
        let window = Window::create().unwrap();
        window.state.load_view_profile(profile);
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
        let mut editor = jueony_editor_native::open();
        let hwpx = fixture(VALUE);
        let version = editor.open_document(&hwpx).unwrap();
        let hwp = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
        let altered_hwpx = fixture("나😀가다");
        let version = editor.open_document(&altered_hwpx).unwrap();
        let altered_hwp = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
        let records = [("hwp", hwp, altered_hwp), ("hwpx", hwpx, altered_hwpx)];
        for (extension, bytes, changed) in &records {
            let path = scratch.path().join(format!("fields.{extension}"));
            std::fs::write(&path, bytes).unwrap();
            let store = ViewPreferencesStore::open_document(&views, workspace, &path.canonicalize().unwrap()).unwrap();
            let expected = verify_depth_one_fixture(bytes, changed, &store);
            let fingerprint = store.cell_document_fingerprint(bytes).unwrap();
            window.state.open_document_path(window.hwnd, path);
            assert_eq!(visit_input_field(&window, Some((3, 0))), (3, 0));
            assert_eq!(visit_footnote(&window, Some((3, 3))), (3, 3));
            exercise_cells(&window, &expected, fingerprint);
        }
        unsafe { SendMessageW(window.hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(window.hwnd)).as_bool() });
        drop(window);
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", RESTART_TEST, "--nocapture"])
            .env(RESTART_ROOT, scratch.path()).output().unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        assert!(result.status.success() && stdout.contains("1 passed"),
            "{stdout} {}", String::from_utf8_lossy(&result.stderr));
        for (extension, bytes, _) in records {
            assert_eq!(std::fs::read(scratch.path().join(format!("fields.{extension}"))).unwrap(), bytes);
        }
    });
}

#[test]
fn cell_input_field_boundary_probe() {
    if std::env::var_os(RESTART_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(RESTART_TEST, || {
        let root = PathBuf::from(std::env::var_os(RESTART_ROOT).unwrap());
        let profile = ProfileDirectory::from_local_app_data(&root, ProfileArea::ViewPreferences).unwrap();
        let window = Window::create().unwrap();
        let workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let views = profile.ensure().unwrap();
        window.state.load_view_profile(profile);
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let path = root.join(format!("fields.{extension}"));
            let store = ViewPreferencesStore::open_document(&views, workspace, &path.canonicalize().unwrap()).unwrap();
            let bytes = std::fs::read(&path).unwrap();
            let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
            let snapshot = store.load().unwrap();
            let saved = snapshot.cell_selection().unwrap();
            window.state.open_document_path(window.hwnd, path);
            assert_eq!(window.state.preview.borrow().capture_cell_view(fingerprint).as_ref(), Some(saved));
            assert!(window.state.preview.borrow().input_field_at_caret().is_err());
            let mut editor = jueony_editor_native::open();
            let version = editor.open_document(&bytes).unwrap();
            let table = CellTablePath::new(editor.tables(version, TABLE).unwrap()[0], &[]).unwrap();
            let resolver = editor.cell_view_resolver(version).unwrap();
            let expected = [0, 1].map(|column| {
                let cell = CellCoordinate { row: 0, column };
                StoredCellSelection::capture(fingerprint, table.clone(),
                    CellViewLocation::Block { anchor: cell, focus: cell }, &resolver).unwrap()
            });
            assert_eq!(saved, &expected[1]);
            exercise_cells(&window, &expected, fingerprint);
            assert_eq!(visit_input_field(&window, None), (3, 0));
            assert_eq!(visit_footnote(&window, None), (3, 3));
            let empty = editor.open_document(&fixture("")).unwrap();
            let empty = editor.encode_document(empty, format).unwrap();
            let empty_path = root.join(format!("empty-cell.{extension}"));
            std::fs::write(&empty_path, &empty).unwrap();
            window.state.open_document_path(window.hwnd, empty_path.clone());
            let empty_version = editor.open_document(&empty).unwrap();
            let table = CellTablePath::new(editor.tables(empty_version, TABLE).unwrap()[0], &[]).unwrap();
            let resolver = editor.cell_view_resolver(empty_version).unwrap();
            let cell = CellCoordinate { row: 0, column: 0 };
            assert!(resolver.cell_paragraph(&table, cell, 0).is_none());
            position_input_field(&window);
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            assert!(window.state.preview.borrow().input_field_at_caret().is_err());
            assert_eq!(std::fs::read(empty_path).unwrap(), empty);
        }
        unsafe { SendMessageW(window.hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(window.hwnd)).as_bool() });
    });
}

fn deep_cell_target(
    bytes: &[u8], expected_body: &str, store: &ViewPreferencesStore,
) -> (StoredCellSelection, jueony_editor_native::PageCaretRect, jueony_editor_native::PageRect) {
    let mut editor = jueony_editor_native::open();
    let version = editor.open_document(bytes).unwrap();
    let fields = editor.body_fields(version).unwrap();
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].value, expected_body);
    let root = editor.tables(version, TABLE).unwrap()[0];
    let path = CellTablePath::new(root, &[
        NestedTableOwner { cell: CellCoordinate { row: 0, column: 1 }, paragraph: 0, control: 0 },
        NestedTableOwner { cell: CellCoordinate { row: 1, column: 0 }, paragraph: 0, control: 0 },
    ]).unwrap();
    let cell = CellCoordinate { row: 0, column: 0 };
    let plain = CellCoordinate { row: 0, column: 1 };
    let resolver = editor.cell_view_resolver(version).unwrap();
    assert!(resolver.cell_paragraph(&path, cell, 0).is_none());
    let (page, bounds) = resolver.block(&path, cell, cell).unwrap();
    let [bounds] = bounds.as_slice() else { panic!("single nested cell") };
    let location = CellViewLocation::Caret { cell: plain, paragraph: 0, byte: 3 };
    let caret = resolver.caret(&path, location).unwrap();
    assert_eq!(page, caret.page_index);
    let fingerprint = store.cell_document_fingerprint(bytes).unwrap();
    let xml = section_xml(&editor.encode_document(version, DocumentFormat::Hwpx).unwrap());
    let tree = roxmltree::Document::parse(&xml).unwrap();
    for (tag, table_depth) in [("caption", 1), ("tc", 3)] {
        let field = tree.descendants().find(|field| field.tag_name().name() == "fieldBegin"
            && field.ancestors().filter(|node| node.tag_name().name() == "tbl").count() == table_depth
            && field.ancestors().any(|node| node.tag_name().name() == tag)).unwrap();
        let paragraph = field.ancestors().find(|node| node.tag_name().name() == "p").unwrap();
        let end = paragraph.descendants().find(|node| node.tag_name().name() == "fieldEnd").unwrap();
        assert_eq!(field.attribute("id"), end.attribute("beginIDRef"));
        assert_eq!(paragraph.descendants().filter(|node| node.tag_name().name() == "t")
            .filter_map(|node| node.text()).collect::<String>(), format!("가😀{VALUE}끝"));
    }
    let location = CellViewLocation::Block { anchor: plain, focus: plain };
    (StoredCellSelection::capture(fingerprint, path, location, &resolver).unwrap(), caret, *bounds)
}

fn visit_deep_endnote(window: &Window, range: Option<(usize, usize)>) -> (usize, usize) {
    let preview = &window.state.preview;
    preview.borrow_mut().return_from_story(NOTE);
    let before = preview.borrow().body_note_for_edit(BodyNoteKind::Endnote).unwrap().unwrap();
    assert!(before.2.ends_with("각😀끝"));
    let selected = super::super::window_footnote_test::exercise_story_modal_selection(
        window, MenuCommand::EditEndnote, range, false,
    );
    assert_eq!(preview.borrow().body_note_for_edit(BodyNoteKind::Endnote).unwrap(), Some(before));
    selected
}

fn exercise_deep_boundary(root: &std::path::Path, restarted: bool) {
    use jueony_editor_native::workspaces::WorkspaceCommand;
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
    if !restarted {
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "중첩 누름틀 경계" }).unwrap();
        let hwpx = field_fixture(VALUE, true);
        let mut editor = jueony_editor_native::open();
        let version = editor.open_document(&hwpx).unwrap();
        std::fs::write(root.join("deep.hwp"), editor.encode_document(version, DocumentFormat::Hwp).unwrap()).unwrap();
        std::fs::write(root.join("deep.hwpx"), hwpx).unwrap();
    }
    let workspace = workspaces.state().active_workspace().unwrap();
    let views = profile.ensure().unwrap();
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
    for ext in ["hwp", "hwpx"] {
        let path = root.join(format!("deep.{ext}"));
        let bytes = std::fs::read(&path).unwrap();
        eprintln!("{ext}: verifying depth two fixture, restarted={restarted}");
        let store = ViewPreferencesStore::open_document(&views, workspace, &path.canonicalize().unwrap()).unwrap();
        let (expected_cell, caret, bounds) = deep_cell_target(&bytes, VALUE, &store);
        let fingerprint = store.cell_document_fingerprint(&bytes).unwrap();
        state.open_document_path(hwnd, path.clone());
        let check_cell = || {
            let preview = state.preview.borrow();
            let captured = preview.capture_cell_view(fingerprint).expect("depth two selection");
            assert_eq!(captured, expected_cell);
            assert!(preview.input_field_at_caret().is_err());
            assert!(preview.body_note_for_edit(BodyNoteKind::Endnote).unwrap().is_none());
        };
        if restarted {
            check_cell();
        }
        assert_eq!(visit_input_field(&window, (!restarted).then_some((3, 0))), (3, 0));
        assert_eq!(visit_deep_endnote(&window, (!restarted).then_some((3, 3))), (3, 3));
        position_input_field(&window);
        assert_eq!(state.preview.borrow().page().unwrap().index, caret.page_index);
        let (width, height) = state.document_viewport(hwnd).unwrap();
        let view = state.view.get().page(width, height, state.preview.borrow().sheet());
        let scale = f64::from(dpi(hwnd)) / 96.0;
        let click = |x: f64, y: f64| {
            let x = ((f64::from(view.left) + x * f64::from(view.zoom)) * scale).round() as u16
                + state.document_client_left(hwnd) as u16;
            let y = ((f64::from(view.top) + y * f64::from(view.zoom)) * scale).round() as u16
                + state.tab_height.get() as u16;
            let point = LPARAM(((y as isize) << 16) | x as isize);
            unsafe {
                SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
            }
        };
        click(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
        assert!(!matches!(state.preview.borrow().input_field_at_caret(), Ok(Some(_))));
        let before = state.preview.borrow().page_with_version().unwrap().0;
        unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::EditBodyInputField as usize)), None); }
        assert_eq!(state.preview.borrow().notice(), Some("편집할 하나의 본문 누름틀에 캐럿을 놓으세요."));
        assert_eq!(state.preview.borrow().page_with_version().unwrap().0, before);
        click(caret.x, caret.y + caret.height / 2.0);
        window_tabs_test::shortcut(state, hwnd, windows::Win32::UI::Input::KeyboardAndMouse::VK_F5.0, false, false);
        check_cell();
        if restarted {
            position_input_field(&window);
            let replacement = "나😀가다";
            super::super::window_footnote_test::drive_edited_story_selection(&window, replacement, (3, 0), || {
                unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::EditBodyInputField as usize)), None); }
            });
            let edited = root.join(format!("edited.{ext}"));
            state.preview.borrow_mut().save_new_file(edited.clone()).unwrap();
            deep_cell_target(&std::fs::read(edited).unwrap(), replacement, &store);
            eprintln!("{ext}: depth two block, body input field, and endnote restored; edit preserved nested and caption controls");
        }
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}

#[test]
fn native_deep_input_field_boundary_survives_restart() {
    window_tabs_test::on_worker_desktop("native_deep_input_field_boundary_survives_restart", || {
        let scratch = tempfile::Builder::new().prefix("jueony-n016-deep-").tempdir().unwrap();
        exercise_deep_boundary(scratch.path(), false);
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", DEEP_PROBE, "--nocapture"])
            .env(DEEP_ROOT, scratch.path()).output().unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success() && stdout.contains("1 passed"), "{stdout} {stderr}");
        eprint!("{stderr}");
    });
}

#[test]
fn deep_input_field_boundary_probe() {
    if std::env::var_os(DEEP_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(DEEP_PROBE, || {
        let root = PathBuf::from(std::env::var_os(DEEP_ROOT).unwrap()).canonicalize().unwrap();
        assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
        assert!(root.file_name().unwrap().to_string_lossy().starts_with("jueony-n016-deep-"));
        exercise_deep_boundary(&root, true);
    });
}

const CAPTION_ROOT: &str = "JUEONY_N016_SYNTHETIC_CAPTION_FIELD_ROOT";
const CAPTION_PROBE: &str = "window::window_input_field_test::cell_input_field_test::caption_input_field_boundary_probe";
const CAPTION_PREFIX: &str = "jueony-n016-caption-field-";
const CHANGED_VALUE: &str = "나😀가다";

fn caption_pair_fixture(first_value: &str) -> Vec<u8> {
    rewrite_section_xml(&fixture(VALUE), |mut xml| {
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let table = tree.descendants().find(|node| node.tag_name().name() == "tbl").unwrap();
        let paragraph = table.ancestors().find(|node| node.tag_name().name() == "p").unwrap();
        let span = paragraph.range();
        let mut first = xml[span.clone()].to_owned();
        let open_table = table.range().start - span.start;
        let end_tag = open_table + first[open_table..].find('>').unwrap() + 1;
        let id = table.attribute("id").unwrap();
        let mut second = first.clone();
        second.replace_range(open_table..end_tag, &first[open_table..end_tag]
            .replacen(&format!("id=\"{id}\""), "id=\"41000\"", 1));
        second = second.replace("id=\"10\"", "id=\"40\"").replace("beginIDRef=\"10\"", "beginIDRef=\"40\"")
            .replace("id=\"11\"", "id=\"41\"").replace("beginIDRef=\"11\"", "beginIDRef=\"41\"");
        let caption = |id, text| caption_xml(id, text).replace("<hp:t>가😀</hp:t>", "").replace("<hp:t>끝</hp:t>", "");
        let second_end = open_table + second[open_table..].find('>').unwrap() + 1;
        first.insert_str(end_tag, &caption(20, first_value));
        second.insert_str(second_end, &caption(21, VALUE));
        first.push_str(&second);
        xml.replace_range(span, &first);
        xml
    })
}

fn exercise_caption_boundary(root: &std::path::Path, restarted: bool) {
    use jueony_editor_native::{BodyObjectStory, workspaces::WorkspaceCommand};
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    let mut editor = jueony_editor_native::open();
    if !restarted {
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "표 캡션 누름틀 경계" }).unwrap();
        for (name, value) in [("source", VALUE), ("changed", CHANGED_VALUE)] {
            let hwpx = caption_pair_fixture(value);
            let version = editor.open_document(&hwpx).unwrap();
            std::fs::write(root.join(format!("{name}.hwp")), editor.encode_document(version, DocumentFormat::Hwp).unwrap()).unwrap();
            std::fs::write(root.join(format!("{name}.hwpx")), hwpx).unwrap();
        }
    }
    let window = Window::create().unwrap();
    let state = &window.state;
    let hwnd = window.hwnd;
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
    let command = |command: MenuCommand| unsafe {
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None);
    };
    for ext in ["hwp", "hwpx"] {
        let path = root.join(format!("source.{ext}"));
        let bytes = std::fs::read(&path).unwrap();
        let version = editor.open_document(&bytes).unwrap();
        let owner_at = |index| editor.body_object_owners(version, Paragraph { index, ..TABLE }, BodyObjectStory::Caption).unwrap()[0];
        let owners = [owner_at(TABLE.index), owner_at(TABLE.index + 1)];
        assert_ne!(owners[0], owners[1]);
        for owner in owners {
            assert_eq!(editor.body_object_text(version, owner, BodyObjectStory::Caption, 0), Ok(VALUE));
        }
        assert_eq!(editor.body_fields(version).unwrap()[0].value, VALUE);
        state.open_document_path(hwnd, path.clone());
        assert_eq!(visit_input_field(&window, (!restarted).then_some((3, 0))), (3, 0));
        let select_caption = |owner: jueony_editor_native::BodyObjectAddress| {
            state.preview.borrow_mut().return_from_story(TextPosition { paragraph: owner.anchor, byte: 0 });
            let table = jueony_editor_native::TableAddress { anchor: owner.anchor, control: owner.control };
            window_tabs_test::click_owned_table_cell(&window, table, 0, 0);
            let preview = state.preview.borrow();
            let caption = preview.selected_caption_for_edit().unwrap();
            assert_eq!((caption.owner(), caption.original.as_str()), (owner, VALUE));
            assert!(preview.input_field_at_caret().is_err());
            caption
        };
        let first = select_caption(owners[0]);
        let baseline = state.preview.borrow().page_with_version().unwrap().0;
        command(MenuCommand::EditBodyInputField);
        assert_eq!(state.preview.borrow().notice(), Some("편집할 하나의 본문 누름틀에 캐럿을 놓으세요."));
        let second = select_caption(owners[1]);
        assert_eq!(state.preview.borrow_mut().apply_selected_caption_text(first, CHANGED_VALUE), Err(DocumentError::StaleVersion));
        assert!(state.preview.borrow().selected_caption_for_edit().unwrap() == second);
        super::super::window_footnote_test::drive_edited_story_selection(&window, CHANGED_VALUE, (0, 0), || {
            command(MenuCommand::EditObjectCaption);
        });
        assert_eq!(state.preview.borrow().notice(), Some("개체 캡션의 마지막 문단에 변경을 적용할 수 없습니다."));
        assert!(state.preview.borrow().selected_caption_for_edit().unwrap() == second);
        assert_eq!(unsafe { GetFocus() }, hwnd);
        assert!(state.preview.borrow().is_current_version(baseline));
        position_input_field(&window);
        super::super::window_footnote_test::drive_edited_story_selection(&window, CHANGED_VALUE, (3, 0), || {
            command(MenuCommand::EditBodyInputField);
        });
        position_input_field(&window);
        let (dirty, body) = state.preview.borrow().input_field_at_caret().unwrap().unwrap();
        assert_eq!(body.value, CHANGED_VALUE);
        assert!(state.open_input_field_view(dirty, &body).is_none());
        command(MenuCommand::Undo);
        position_input_field(&window);
        let (_, undone) = state.preview.borrow().input_field_at_caret().unwrap().unwrap();
        assert_eq!(undone.value, VALUE);
        state.open_document_path(hwnd, path.clone());
        assert_eq!(visit_input_field(&window, None), (3, 0));
        for owner in owners {
            select_caption(owner);
        }
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        if restarted {
            let changed = root.join(format!("changed.{ext}"));
            let changed_bytes = std::fs::read(&changed).unwrap();
            let changed_version = editor.open_document(&changed_bytes).unwrap();
            assert_eq!(editor.body_fields(changed_version).unwrap(), editor.body_fields(version).unwrap());
            assert_eq!(editor.body_object_text(changed_version, owners[0], BodyObjectStory::Caption, 0), Ok(CHANGED_VALUE));
            assert_eq!(editor.body_object_text(changed_version, owners[1], BodyObjectStory::Caption, 0), Ok(VALUE));
            std::fs::write(&path, &changed_bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            assert_eq!(visit_input_field(&window, None), (0, 0));
            assert_eq!(std::fs::read(&path).unwrap(), changed_bytes);
            eprintln!("{ext}: distinct caption owners, stale owner and controlled edit refused, body Undo restored value, reopen restored range, caption-only replacement rejected range");
        }
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}

#[test]
fn native_caption_input_field_boundary_survives_restart() {
    window_tabs_test::on_worker_desktop("native_caption_input_field_boundary_survives_restart", || {
        let scratch = tempfile::Builder::new().prefix(CAPTION_PREFIX).tempdir().unwrap();
        exercise_caption_boundary(scratch.path(), false);
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", CAPTION_PROBE, "--nocapture"])
            .env(CAPTION_ROOT, scratch.path()).output().unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success() && stdout.contains("1 passed"), "{stdout} {stderr}");
        eprint!("{stderr}");
    });
}

#[test]
fn caption_input_field_boundary_probe() {
    if std::env::var_os(CAPTION_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(CAPTION_PROBE, || {
        let root = PathBuf::from(std::env::var_os(CAPTION_ROOT).unwrap()).canonicalize().unwrap();
        assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
        assert!(root.file_name().unwrap().to_string_lossy().starts_with(CAPTION_PREFIX));
        exercise_caption_boundary(&root, true);
    });
}

#[test]
fn native_root_cell_input_field_read_dialog_preserves_owner_and_direction() {
    window_tabs_test::on_worker_desktop("native_root_cell_input_field_read_dialog_preserves_owner_and_direction", || {
        let root = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        let mut editor = jueony_editor_native::open();
        let source = editor.open_document(&fixture(VALUE)).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let name = if format == DocumentFormat::Hwp { "read.hwp" } else { "read.hwpx" };
            let file = root.path().join(name);
            let bytes = editor.encode_document(source, format).unwrap();
            let mut layout = jueony_editor_native::open();
            let laid_out = layout.open_document(&bytes).unwrap();
            let path = CellTablePath::new(layout.tables(laid_out, TABLE).unwrap()[0], &[]).unwrap();
            std::fs::write(&file, &bytes).unwrap();
            state.open_document_path(hwnd, file.clone());
            let version = state.preview.borrow().page_with_version().unwrap().0;
            let tab = state.active_document_tab().unwrap();
            let mut previous = None;
            for column in [0, 1] {
                click_cell_input_field(&window, &layout, laid_out, &path, column);
                let (owner, value) = {
                    let preview = state.preview.borrow();
                    let (owner, value) = preview.cell_input_field_view().unwrap();
                    (owner, value.to_owned())
                };
                assert_eq!(owner.address.paragraph.column, column);
                assert_eq!(owner.address.field_id, u32::from(column) + 10);
                assert_eq!(value, VALUE);
                if let Some(previous) = previous.as_ref() {
                    assert!(!state.preview.borrow_mut().capture_cell_input_field_view(previous, VALUE, (7, 0)));
                }
                assert_eq!(super::super::window_footnote_test::exercise_story_modal_selection(
                    &window, MenuCommand::EditBodyInputField, Some((3, 0)), false,
                ), (3, 0));
                let captured = state.preview.borrow().cell_input_field_view().unwrap().0;
                assert_eq!(captured.range, (7, 0));
                assert!(!state.preview.borrow_mut().capture_cell_input_field_view(&owner, VALUE, (4, 0)));
                previous = Some(owner);
            }
            let last = previous.unwrap();
            let other = root.path().join(format!("other-{name}"));
            std::fs::write(&other, &bytes).unwrap();
            assert!(state.create_document_tab(hwnd, Some(other)));
            assert!(!state.preview.borrow_mut().capture_cell_input_field_view(&last, VALUE, (7, 0)));
            for _ in 0..2 {
                if state.active_document_tab() == Some(tab) { break; }
                state.change_tab_during_test_prompt(hwnd);
            }
            assert_eq!(state.active_document_tab(), Some(tab));
            assert!(state.preview.borrow().cell_input_field_view().is_none());
            assert!(!state.preview.borrow_mut().capture_cell_input_field_view(&last, VALUE, (7, 0)));
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0, version);
            assert_eq!(std::fs::read(file).unwrap(), bytes);
        }
        unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    });
}

fn click_cell_input_field(
    window: &Window, editor: &jueony_editor_native::Jueony, version: DocumentVersion,
    path: &CellTablePath, column: u16,
) {
    let state = &window.state;
    let hwnd = window.hwnd;
    let resolver = editor.cell_view_resolver(version).unwrap();
    let cell = CellCoordinate { row: 0, column };
    let frame_counts = || (0..=path.owners().len()).map(|depth| {
        let parent = CellTablePath::new(path.root(), &path.owners()[..depth]).unwrap();
        let coordinate = path.owners().get(depth).map_or(cell, |owner| owner.cell);
        resolver.block(&parent, coordinate, coordinate).map(|(page, frames)| (page, frames.len()))
    }).collect::<Vec<_>>();
    let (page, bounds) = resolver.block(path, cell, cell).unwrap_or_else(|| {
        panic!("no rendered field cell {cell:?} on {path:?}; frame counts along the path {:?}", frame_counts());
    });
    let [bounds] = bounds.as_slice() else {
        panic!("expected one rendered field cell {cell:?} on {path:?}, page {page}; frames {bounds:?}");
    };
    let (width, height) = state.document_viewport(hwnd).unwrap();
    let client = state.document_client_size(hwnd).unwrap();
    let (sheet, page_view) = {
        let preview = state.preview.borrow();
        (preview.sheet(), state.view.get().page(width, height, preview.sheet()))
    };
    let pixels = f64::from(dpi(hwnd)) / 96.0;
    let (left, top) = (f64::from(page_view.left), f64::from(page_view.top));
    let zoom = f64::from(page_view.zoom);
    let origin_x = ((left + bounds.x * zoom) * pixels).ceil() as u16;
    let origin_y = ((top + bounds.y * zoom) * pixels).ceil() as u16 + state.tab_height.get() as u16;
    let point = (1..(bounds.height * zoom * pixels).ceil() as u16).find_map(|dy| {
        (1..100).find_map(|dx| {
            let packed = LPARAM((((origin_y + dy) as isize) << 16) | (origin_x + dx) as isize);
            let (x, y) = ClientPoint::from_mouse_parameter(packed.0)
                .on_page_below((client.width, client.height), dpi(hwnd), state.view.get(), sheet, state.tab_height.get())?;
            let field = if path.owners().is_empty() {
                resolver.input_field_hit(page, x, y)?.0
            } else {
                let (owner, field, _, _) = resolver.nested_input_field_hit(page, x, y)?;
                if &owner != path {
                    return None;
                }
                field
            };
            (field.address.paragraph.column == column).then_some(packed)
        })
    }).unwrap_or_else(|| {
        panic!("no selectable field in {cell:?} on {path:?}, page {page}; frame {bounds:?}; frame counts along the path {:?}",
            frame_counts());
    });
    // The search above reads document-area points; the window counts from the left of the ruler.
    let point = LPARAM(point.0 + state.document_client_left(hwnd) as isize);
    unsafe {
        SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
        SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
    }
}

#[test]
fn native_root_cell_input_field_view_reopens_in_both_formats() {
    const ROOT: &str = "JUEONY_N016_CELL_VIEW_RESTART_ROOT";
    const TEST: &str = "window::window_input_field_test::cell_input_field_test::native_root_cell_input_field_view_reopens_in_both_formats";
    window_tabs_test::on_worker_desktop(TEST, || {
        if let Some(root) = std::env::var_os(ROOT) {
            exercise_cell_field_view_restart(std::path::Path::new(&root), true);
            return;
        }
        let root = tempfile::tempdir().unwrap();
        exercise_cell_field_view_restart(root.path(), false);
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST, "--nocapture", "--test-threads=1"])
            .env(ROOT, root.path()).output().unwrap();
        assert!(child.status.success() && String::from_utf8_lossy(&child.stdout).contains("1 passed"),
            "{} {}", String::from_utf8_lossy(&child.stdout), String::from_utf8_lossy(&child.stderr));
    });
}

fn exercise_cell_field_view_restart(root: &std::path::Path, reopened: bool) {
    use jueony_editor_native::workspaces::WorkspaceCommand;

    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    let workspace_dir = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
    let mut workspaces = WorkspaceStore::open(&workspace_dir).unwrap();
    if !reopened {
        for name in ["원래 업무", "다른 업무"] {
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap();
        }
    }
    let workspace = workspaces.state().workspaces()[0].id();
    let other = workspaces.state().workspaces()[1].id();
    workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
    let views = profile.ensure().unwrap();
    let window = Window::create().unwrap();
    let state = &window.state;
    let hwnd = window.hwnd;
    state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }

    let read = |range| super::super::window_footnote_test::exercise_story_modal_selection(
        &window, MenuCommand::EditBodyInputField, range, false,
    );

    for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        let path = root.join(format!("cell.{ext}"));
        let bytes = if reopened {
            std::fs::read(&path).unwrap()
        } else {
            let mut writer = jueony_editor_native::open();
            let source = writer.open_document(&fixture(VALUE)).unwrap();
            let bytes = writer.encode_document(source, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            bytes
        };
        let mut control = jueony_editor_native::open();
        let saved_model = control.open_document(&bytes).unwrap();
        let owner_path = CellTablePath::new(control.tables(saved_model, TABLE).unwrap()[0], &[]).unwrap();
        state.open_document_path(hwnd, path.clone());
        let store = ViewPreferencesStore::open_document(&views, workspace, &path.canonicalize().unwrap()).unwrap();
        let click = |column| {
            click_cell_input_field(&window, &control, saved_model, &owner_path, column);
            state.preview.borrow().cell_input_field_view().unwrap().0
        };
        if !reopened {
            assert_eq!(super::visit_input_field(&window, Some((3, 0))), (3, 0));
            let owner = click(1);
            assert_eq!(read(Some((3, 0))), (3, 0));
            assert_eq!(state.open_cell_input_field_view(&owner).unwrap().range, Some((7, 0)));
            assert!(store.load_input_field_view().unwrap().value().is_some());
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            continue;
        }

        assert!(state.preview.borrow().cell_view_active());
        assert!(state.preview.borrow().cell_input_field_view().is_none());
        assert!(store.load_input_field_view().unwrap().value().is_some());
        let owner = click(1);
        assert_eq!(read(None), (3, 0));

        let original = state.preview.borrow().verified_view_source().unwrap();
        let parked = root.join(format!("original-entry.{ext}"));
        std::fs::rename(&path, &parked).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        state.open_document_path(hwnd, path.clone());
        let replacement = state.preview.borrow().verified_view_source().unwrap();
        assert_eq!(replacement.content, original.content);
        assert_ne!(replacement.generation, original.generation);
        let replaced = click(1);
        assert!(state.open_cell_input_field_view(&owner).is_none());
        assert_eq!(state.open_cell_input_field_view(&replaced).unwrap().range, None);
        assert_ne!(read(None), (3, 0));
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(std::fs::read(&parked).unwrap(), bytes);

        let copy = root.join(format!("copy.{ext}"));
        std::fs::write(&copy, &bytes).unwrap();
        state.open_document_path(hwnd, copy);
        let copied = click(1);
        assert_eq!(state.open_cell_input_field_view(&copied).unwrap().range, None);
        assert!(state.open_cell_input_field_view(&owner).is_none());
        assert_ne!(read(None), (3, 0));

        workspaces = WorkspaceStore::open(&workspace_dir).unwrap();
        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        state.open_document_path(hwnd, path.clone());
        let unrelated = click(1);
        assert_eq!(state.open_cell_input_field_view(&unrelated).unwrap().range, None);
        assert_ne!(read(None), (3, 0));

        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        state.open_document_path(hwnd, path.clone());
        let neighbor = click(0);
        assert_ne!(read(None), (3, 0));
        let stale = state.open_cell_input_field_view(&neighbor).unwrap();
        let owner = click(1);
        state.persist_cell_input_field_view(stale, &neighbor, (7, 0));
        assert!(state.open_cell_input_field_view(&neighbor).is_none());
        assert_ne!(state.open_cell_input_field_view(&owner).unwrap().range, Some((7, 0)));
        assert_eq!(read(Some((3, 0))), (3, 0));
        assert_eq!(state.open_cell_input_field_view(&owner).unwrap().range, Some((7, 0)));

        let mut writer = jueony_editor_native::open();
        let dirty = writer.open_document(&fixture("나😀가다")).unwrap();
        let changed_bytes = writer.encode_document(dirty, format).unwrap();
        std::fs::write(&path, &changed_bytes).unwrap();
        assert!(state.open_cell_input_field_view(&owner).is_none());
        state.open_document_path(hwnd, path.clone());
        let changed_model = writer.open_document(&changed_bytes).unwrap();
        let changed_path = CellTablePath::new(writer.tables(changed_model, TABLE).unwrap()[0], &[]).unwrap();
        click_cell_input_field(&window, &writer, changed_model, &changed_path, 1);
        let changed = state.preview.borrow().cell_input_field_view().unwrap().0;
        assert_eq!(state.open_cell_input_field_view(&changed).unwrap().range, None);
        assert_ne!(read(None), (3, 0));
        assert_eq!(std::fs::read(&path).unwrap(), changed_bytes);
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
}
