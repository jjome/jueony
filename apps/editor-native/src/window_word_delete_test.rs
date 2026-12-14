use super::*;
use jueony_editor_native::{
    CellParagraph, DocumentFormat, DocumentSourceLocation, DocumentVersion,
    Jueony, Paragraph, TableAddress, TextPosition, open,
};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, SW_SHOWNOACTIVATE};

fn save(window: &Window, editor: &mut Jueony, path: &std::path::Path) -> DocumentVersion {
    unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Save as usize)), None) };
    editor.open_document(&std::fs::read(path).unwrap()).unwrap()
}

fn key(window: &Window, key: u16, control: bool) {
    window_tabs_test::shortcut(&window.state, window.hwnd, key, control, false);
}

#[test]
fn native_g110_cross_section_edges_are_read_only_hwp() {
    on_test_desktop("ReadOnlySectionEdgesHwp", |_| check_read_only_section_edges(DocumentFormat::Hwp, "hwp"));
}

#[test]
fn native_g110_cross_section_edges_are_read_only_hwpx() {
    on_test_desktop("ReadOnlySectionEdgesHwpx", |_| check_read_only_section_edges(DocumentFormat::Hwpx, "hwpx"));
}

fn check_read_only_section_edges(format: DocumentFormat, ext: &str) {
    use crate::clipboard::{ClipboardError, TextClipboard};

    #[derive(Default)]
    struct CopyBuffer(String);
    impl TextClipboard for CopyBuffer {
        fn read(&mut self) -> std::result::Result<Option<String>, ClipboardError> { Ok(Some("교체".to_owned())) }
        fn write(&mut self, text: &str) -> std::result::Result<(), ClipboardError> {
            self.0 = text.to_owned();
            Ok(())
        }
    }

    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    window.state.enable_document_tabs(hwnd).unwrap();
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let at = |section, byte| TextPosition { paragraph: Paragraph { section, index: 0 }, byte };
    let blank = editor.create_document().unwrap();
    let base = editor.paste_body(blank, at(0, 0), at(0, 0), "한A🙂중간끝").unwrap().version;
    let second = editor.insert_section_break(base, at(0, "한A🙂".len())).unwrap().version;
    let third = editor.insert_section_break(second, at(1, "중간".len())).unwrap().version;
    let version = editor.replace_text(jueony_editor_native::ReplaceText {
        version: third,
        range: jueony_editor_native::TextRange { paragraph: at(1, 0).paragraph, bytes: 0.."중간".len() },
        replacement: "",
    }).unwrap();
    let press = |key, control, shift| window_tabs_test::shortcut(&window.state, hwnd, key, control, shift);

    let bytes = editor.encode_document(version, format).unwrap();
    let path = scratch.path().join(format!("section-edges.{ext}"));
    std::fs::write(&path, &bytes).unwrap();
    window.state.open_document_path(hwnd, path.clone());
    let _ = unsafe { SetFocus(Some(hwnd)) };
    window.draw_initial_frame().unwrap();
    let revision = window.state.preview.borrow().text_snapshot().unwrap().version;
    press(VK_END.0, true, true);
    {
        let mut preview = window.state.preview.borrow_mut();
        assert!(preview.has_read_only_body_span(), "{ext}");
        assert_eq!(preview.page().unwrap().index, 2);
        assert_eq!(preview.tsf_text_snapshot().unwrap().caret, "끝".len());
        assert_eq!(preview.body_span_fragments().iter().map(|part| part.utf16.end - part.utf16.start).sum::<u32>(), 1);
        let mut buffer = CopyBuffer::default();
        preview.clipboard(ClipboardCommand::Copy, &mut buffer);
        assert_eq!(buffer.0, "한A🙂\r\n\r\n끝");
        preview.clipboard(ClipboardCommand::Cut, &mut buffer);
        preview.clipboard(ClipboardCommand::Paste, &mut buffer);
        assert_eq!(buffer.0, "한A🙂\r\n\r\n끝");
    }
    press(VK_DELETE.0, false, false);
    press(VK_B.0, true, false);
    press(windows::Win32::UI::Input::KeyboardAndMouse::VK_F6.0, true, false);
    press(windows::Win32::UI::Input::KeyboardAndMouse::VK_F7.0, true, false);
    unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Paste as usize)), None) };
    assert!(window.state.preview.borrow().has_read_only_body_span());
    assert_eq!(window.state.preview.borrow().tsf_text_snapshot().unwrap().version, revision);
    press(VK_RIGHT.0, false, false);
    assert!(!window.state.preview.borrow().has_read_only_body_span());
    press(VK_HOME.0, true, true);
    {
        let preview = window.state.preview.borrow();
        assert!(preview.has_read_only_body_span());
        assert_eq!(preview.page().unwrap().index, 0);
        assert_eq!(preview.tsf_text_snapshot().unwrap().version, revision);
        assert_eq!(preview.body_span_fragments().iter().map(|part| part.utf16.end - part.utf16.start).sum::<u32>(), 4);
    }
    let mut witness = open();
    let model = witness.open_document(&bytes).unwrap();
    click(&window, witness.caret_rect(model, at(0, 0)).unwrap());
    assert!(!window.state.preview.borrow().has_read_only_body_span());
    press(VK_END.0, true, true);
    unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::PreviousPage as usize)), None) };
    assert!(!window.state.preview.borrow().has_read_only_body_span());
    assert_eq!(window.state.preview.borrow().page().unwrap().index, 1);
    press(VK_HOME.0, true, true);
    assert!(window.state.preview.borrow().has_read_only_body_span());
    let assert_start = |read_only| {
        let preview = window.state.preview.borrow();
        let snapshot = preview.tsf_text_snapshot().unwrap();
        assert_eq!(preview.has_read_only_body_span(), read_only, "{ext}");
        assert_eq!(preview.page().unwrap().index, 0, "{ext}");
        assert_eq!(snapshot.paragraph, DocumentSourceLocation::Body(at(0, 0).paragraph), "{ext}");
        assert_eq!((snapshot.caret, snapshot.version), (0, revision), "{ext}");
    };
    assert_start(true);
    let composition = window.state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
    assert!(composition.start().unwrap());
    window.state.tsf_update(hwnd);
    assert_start(false);
    composition.end().unwrap();
    window.state.tsf_update(hwnd);
    assert_start(false);
    press(VK_HOME.0, true, true);
    assert_start(false);
    press(VK_END.0, true, true);
    {
        let preview = window.state.preview.borrow();
        let snapshot = preview.tsf_text_snapshot().unwrap();
        assert!(preview.has_read_only_body_span(), "{ext}");
        assert_eq!(preview.page().unwrap().index, 2, "{ext}");
        assert_eq!(snapshot.paragraph, DocumentSourceLocation::Body(at(2, 0).paragraph), "{ext}");
        assert_eq!((snapshot.caret, snapshot.version), ("끝".len(), revision), "{ext}");
    }
    let original_tab = window.state.active_document_tab().unwrap();
    let other_path = scratch.path().join(format!("other.{ext}"));
    std::fs::write(&other_path, &bytes).unwrap();
    assert!(window.state.create_document_tab(hwnd, Some(other_path)));
    assert_ne!(window.state.active_document_tab(), Some(original_tab));
    for _ in 0..3 {
        if window.state.active_document_tab() == Some(original_tab) {
            break;
        }
        window.state.cycle_document_tab(hwnd, true);
    }
    assert_eq!(window.state.active_document_tab(), Some(original_tab));
    assert!(!window.state.preview.borrow().has_read_only_body_span());
    assert_eq!(std::fs::read(path).unwrap(), bytes);
}
#[test]
fn native_b032_select_all_body_uses_menu_and_keyboard_in_both_formats() {
    use crate::clipboard::{ClipboardError, TextClipboard};
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_A;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_CHILD, WS_TABSTOP, WS_VISIBLE,
    };

    #[derive(Default)]
    struct CopiedText(String);
    impl TextClipboard for CopiedText {
        fn read(&mut self) -> std::result::Result<Option<String>, ClipboardError> { Ok(None) }
        fn write(&mut self, text: &str) -> std::result::Result<(), ClipboardError> {
            self.0 = text.to_owned();
            Ok(())
        }
    }

    on_test_desktop("BodySelectAll", |_| {
        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let at = |index, byte| TextPosition { paragraph: Paragraph { section: 0, index }, byte };
        let blank = editor.create_document().unwrap();
        let plain = editor.paste_body(blank, at(0, 0), at(0, 0), "앞🙂\n가운데\n뒤한").unwrap().version;
        let inline = editor.create_document().unwrap();
        let inline = editor.paste_body(inline, at(0, 0), at(0, 0), "앞🙂뒤한").unwrap().version;
        let multi = editor.insert_section_break(inline, at(0, "앞🙂".len())).unwrap().version;
        let mixed = editor.create_document().unwrap();
        let mixed = editor.paste_body(mixed, at(0, 0), at(0, 0), "앞🙂\n가운데\n뒤한").unwrap().version;
        let mixed = editor.insert_table(mixed, at(1, "가운데".len()), 2, 2).unwrap();

        let command = |menu: MenuCommand| unsafe {
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None);
        };
        let current = || {
            let preview = state.preview.borrow();
            let snapshot = preview.tsf_text_snapshot().unwrap();
            (snapshot.version, snapshot.paragraph, snapshot.caret, snapshot.anchor, preview.page().unwrap().index,
                preview.has_body_span(), preview.has_read_only_body_span())
        };
        let copy = || {
            let mut text = CopiedText::default();
            state.preview.borrow_mut().clipboard(ClipboardCommand::Copy, &mut text);
            text.0
        };

        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for (label, model, expected) in [
                ("body", plain, Some(("앞🙂\r\n가운데\r\n뒤한", 0, 2, 0))),
                ("sections", multi, Some(("앞🙂\r\n뒤한", 1, 0, 1))),
                ("table", mixed, None),
            ] {
                let path = scratch.path().join(format!("{label}.{extension}"));
                let original = editor.encode_document(model, format).unwrap();
                std::fs::write(&path, &original).unwrap();
                state.open_document_path(hwnd, path.clone());
                let _ = unsafe { SetFocus(Some(hwnd)) };
                window.draw_initial_frame().unwrap();
                assert_eq!(unsafe { GetFocus() }, hwnd);

                window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, true);
                let before = current();
                assert_eq!(copy(), "앞", "{extension}/{label}: existing selection");
                if label == "body" {
                    let child = unsafe {
                        let instance = HINSTANCE(GetModuleHandleW(None).unwrap().0);
                        CreateWindowExW(WINDOW_EX_STYLE::default(), w!("EDIT"), w!("별도 입력"),
                            WS_CHILD | WS_VISIBLE | WS_TABSTOP, 8, 8, 200, 25,
                            Some(hwnd), None, Some(instance), None)
                    }.unwrap();
                    let _ = unsafe { SetFocus(Some(child)) };
                    assert_eq!(unsafe { GetFocus() }, child);
                    key(&window, VK_A.0, true);
                    command(MenuCommand::SelectAllBody);
                    assert_eq!(current(), before, "{extension}: child focus must keep canvas selection");
                    unsafe { DestroyWindow(child) }.unwrap();
                    let _ = unsafe { SetFocus(Some(hwnd)) };
                }
                key(&window, VK_A.0, true);
                match expected {
                    Some((text, section, index, page)) => {
                        let selected = current();
                        assert_eq!(selected, (before.0, DocumentSourceLocation::Body(Paragraph { section, index }),
                            "뒤한".len(), None, page, true, section != 0), "{extension}/{label}: full keyboard range");
                        assert_eq!(copy(), text);
                        key(&window, VK_LEFT.0, false);
                        assert!(!current().5, "{extension}/{label}: collapse before using the Edit menu");
                        assert!(window_tabs_test::edit_menu_enabled(hwnd, MenuCommand::SelectAllBody));
                        command(MenuCommand::SelectAllBody);
                        assert_eq!(current(), selected, "{extension}/{label}: full range from the Edit menu");
                        assert_eq!(copy(), text);
                        key(&window, VK_A.0, true);
                        assert_eq!(current(), selected, "{extension}/{label}: Ctrl+A is stable when repeated");
                        if section != 0 {
                            key(&window, VK_DELETE.0, false);
                            assert_eq!(current(), selected, "{extension}: cross-section selection remains read only");
                        }
                    }
                    None => {
                        assert_eq!(current(), before, "{extension}: table in the body must preserve the previous selection");
                        command(MenuCommand::SelectAllBody);
                        assert_eq!(current(), before, "{extension}: menu has the same structural guard");
                        assert_eq!(copy(), "앞");
                    }
                }
                assert_eq!(std::fs::read(path).unwrap(), original);
            }
        }
    });
}

fn click(window: &Window, rect: BodyCaretRect) {
    let hwnd = window.hwnd;
    let state = &window.state;
    let (width, height) = state.document_viewport(hwnd).unwrap();
    let page = state.view.get().page(width, height, state.preview.borrow().sheet());
    let scale = f64::from(dpi(hwnd)) / 96.0;
    let x = ((f64::from(page.left) + rect.x * f64::from(page.zoom)) * scale).round() as u16
        + state.document_client_left(hwnd) as u16;
    let y = ((f64::from(page.top) + (rect.y + rect.height / 2.0) * f64::from(page.zoom)) * scale)
        .round() as u16 + state.tab_height.get() as u16;
    let point = LPARAM(((y as isize) << 16) | x as isize);
    unsafe {
        SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
        SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
    }
}

#[test]
fn native_nested_cut_confirms_exact_leaf_and_preserves_sources_in_both_formats() {
    use crate::clipboard::{ClipboardError, SYNTHETIC_TEXT_CUT};
    use jueony_editor_native::view_preferences::{CellCoordinate, CellTablePath, CellViewLocation, NestedTableOwner};

    on_test_desktop("NestedConfirmedCut", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let version = editor.open_document(include_bytes!("../tests/fixtures/cell-word-delete.hwpx")).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let source = editor.encode_document(version, format).unwrap();
            let path = scratch.path().join(format!("nested-cut.{ext}"));
            std::fs::write(&path, &source).unwrap();
            let original = editor.open_document(&source).unwrap();
            let canonical = editor.encode_document(original, format).unwrap();
            let address = editor.find_nested_cell_text(original, "한📝한").unwrap().matches[0].address().clone();
            let next = {
                let mut next = address.clone();
                next.path.last_mut().unwrap().paragraph += 1;
                next
            };
            assert_eq!(editor.nested_cell_text(original, &next), Ok("다음"));
            let mut parent = address.clone();
            parent.path.pop();
            assert!(editor.nested_text_cut_bold_runs(original, &parent, 3..7).is_err());
            assert!(editor.nested_text_cut_bold_runs(original, &address, 4..7).is_err());
            let mut wrong_column = address.clone();
            wrong_column.path.last_mut().unwrap().column = u16::MAX;
            assert!(editor.nested_text_cut_bold_runs(original, &wrong_column, 3..7).is_err());

            let root = TableAddress { anchor: address.anchor, control: address.path[0].control };
            let owners: Vec<_> = address.path.windows(2).map(|steps| NestedTableOwner {
                cell: CellCoordinate { row: steps[0].row, column: steps[0].column },
                paragraph: steps[0].paragraph as u32, control: steps[1].control as u32,
            }).collect();
            let tree = CellTablePath::new(root, &owners).unwrap();
            let leaf = address.path.last().unwrap();
            let cell = CellCoordinate { row: leaf.row, column: leaf.column };
            let caret = |version, byte| editor.cell_view_resolver(version).unwrap().caret(&tree,
                CellViewLocation::Caret { cell, paragraph: leaf.paragraph as u32, byte }).unwrap();
            state.open_document_path(hwnd, path.clone());
            window.draw_initial_frame().unwrap();
            click(&window, caret(original, 7));
            let selected = || state.preview.borrow().cell_view_overlay().0.unwrap();
            for (key, byte) in [(VK_HOME.0, 0), (VK_END.0, "한📝한".len() as u32)] {
                window_tabs_test::shortcut(state, hwnd, key, true, true);
                assert_eq!(selected(), caret(original, byte));
                assert!(!state.preview.borrow().has_body_span());
                assert!(!state.preview.borrow().cell_view_overlay().1.is_empty());
                assert_eq!(std::fs::read(&path).unwrap(), source);
            }
            click(&window, caret(original, 7));
            window_tabs_test::shortcut(state, hwnd, VK_LEFT.0, false, true);
            let snapshot = || {
                let preview = state.preview.borrow();
                let (caret, bounds) = preview.cell_view_overlay();
                (preview.text_snapshot().unwrap().version, caret, bounds.to_vec())
            };
            let before = snapshot();
            assert!(!before.2.is_empty(), "{ext}");
            for failure in [ClipboardError::Busy, ClipboardError::TransferFailed] {
                SYNTHETIC_TEXT_CUT.set(Some(Err(failure)));
                key(&window, VK_X.0, true);
                assert!(SYNTHETIC_TEXT_CUT.take().is_none(), "{ext}: selected text should reach publisher");
                assert_eq!(snapshot(), before);
            }
            key(&window, VK_Z.0, true);
            assert_eq!(snapshot(), before);
            SYNTHETIC_TEXT_CUT.set(Some(Ok(())));
            key(&window, VK_X.0, true);
            assert!(SYNTHETIC_TEXT_CUT.take().is_none());
            let after = snapshot();
            assert_eq!(after.0.revision, before.0.revision + 1);
            assert!(after.1.is_some() && after.2.is_empty());
            let output = scratch.path().join(format!("nested-cut-out.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_document(&std::fs::read(output).unwrap()).unwrap();
            assert_eq!(editor.nested_cell_text(reopened, &address), Ok("한한"));
            assert_eq!(editor.nested_cell_text(reopened, &next), Ok("다음"));
            key(&window, VK_Z.0, true);
            let undo = scratch.path().join(format!("nested-cut-undo.{ext}"));
            state.preview.borrow_mut().save_new_file(undo.clone()).unwrap();
            assert_eq!(std::fs::read(undo).unwrap(), canonical);
            window_tabs_test::shortcut(&window.state, window.hwnd, VK_Z.0, true, true);
            assert!(state.preview.borrow().dirty_version().is_some());
            assert_eq!(std::fs::read(path).unwrap(), source);
            println!("{ext}: nested owner, reverse selection, confirmed cut, untouched neighbor and byte-exact Undo");
        }
    });
}

#[test]
fn native_f3_up_down_extends_only_proven_body_lines_in_both_formats() {
    on_test_desktop("BlockVisualLine", exercise_f3_visual_lines);
}

/// G115: the F3 visual line boundary in both formats, through the shared exercise.
#[test]
fn g115_f3_up_down_extends_only_proven_body_lines_in_both_formats() {
    on_test_desktop("G115VisualLine", exercise_f3_visual_lines);
}

/// G115: Unicode word deletion in the body, direct cells and nested cells in both formats,
/// through the shared exercise.
#[test]
fn g115_word_delete_keeps_exact_body_and_cell_boundaries_in_both_formats() {
    on_test_desktop("G115WordDelete", exercise_word_delete);
}

/// G115: F3 with Up and Down extends only to proven adjacent body lines, forward and reversed.
fn exercise_f3_visual_lines(_: usize) {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(hwnd, || "G115 F3 visual line steps".to_owned());
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let body = Paragraph { section: 0, index: 0 };
        let at = |byte| TextPosition { paragraph: body, byte };
        let original = "한🙂글 여러 줄 선택을 확인합니다. ".repeat(16);
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let version = editor.paste_body(blank, at(0), at(0),
            &format!("{original}{}", "\n다른 문단".repeat(96))).unwrap().version;

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(version, format).unwrap();
            let model = editor.open_document(&bytes).unwrap();
            let path = scratch.path().join(format!("visual-line.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            let _ = unsafe { SetFocus(Some(hwnd)) };
            window.draw_initial_frame().unwrap();
            let positions: Vec<_> = original.char_indices().map(|(byte, _)| {
                (byte, editor.caret_rect(model, at(byte)).unwrap())
            }).collect();
            let first_y = positions[0].1.y;
            let second = positions.iter().position(|(_, rect)| rect.page_index == 0 && rect.y > first_y).unwrap();
            let middle = positions[second + 10];
            click(&window, middle.1);
            let current = || {
                let preview = state.preview.borrow();
                let snap = preview.paragraph_snapshot().unwrap();
                (snap.caret, snap.anchor, snap.version, preview.page().unwrap().index)
            };
            // As in Hangul, the first F3 starts the block and the second takes the word.
            key(&window, VK_F3.0, false);
            key(&window, VK_F3.0, false);
            let selected = current();
            let origin = editor.caret_rect(model, at(selected.0)).unwrap();
            assert!(origin.y > first_y);
            let first = positions.iter().find(|(_, rect)| rect.y == first_y).unwrap().1;
            let expected = editor.hit_test_body(model, 0, origin.x, first.y + first.height / 2.0).unwrap().unwrap();
            assert_eq!(expected.paragraph, body);
            assert!(expected.byte < selected.1.unwrap());

            let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
            assert!(service.start().unwrap());
            unsafe { SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(VK_UP.0.into())), Some(LPARAM(1))) };
            assert_eq!(current(), selected);
            service.end().unwrap();
            state.tsf_update(hwnd);
            assert_eq!(current(), selected);

            state.paint_error.set(Some(windows::Win32::Foundation::E_FAIL));
            key(&window, VK_UP.0, false);
            assert_eq!(current(), selected);
            state.paint_error.set(None);

            key(&window, VK_UP.0, false);
            let reverse = current();
            assert_eq!(reverse, (expected.byte, selected.1, selected.2, 0), "{ext}");
            key(&window, VK_UP.0, false);
            assert_eq!(current(), reverse, "{ext}: first screen line");
            let reverse_rect = editor.caret_rect(model, at(reverse.0)).unwrap();
            let lower = positions[second].1;
            let expected_down = editor.hit_test_body(model, 0, reverse_rect.x, lower.y + lower.height / 2.0)
                .unwrap().unwrap();
            key(&window, VK_DOWN.0, false);
            assert_eq!(current(), (expected_down.byte, reverse.1, reverse.2, 0), "{ext}");
            key(&window, VK_UP.0, false);
            let deleting = current();
            assert!(deleting.0 < deleting.1.unwrap());

            assert!(state.preview.borrow_mut().browse_page(PageDirection::Next).unwrap());
            let other_page = current();
            assert_eq!(other_page.3, 1);
            key(&window, VK_DOWN.0, false);
            assert_eq!(current(), other_page, "{ext}: caret on an undisplayed page");
            assert!(state.preview.borrow_mut().browse_page(PageDirection::Previous).unwrap());
            assert_eq!(current(), deleting);
            key(&window, VK_Z.0, true);
            assert_eq!(current(), deleting);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);

            let mut wanted = editor.paragraph(model, body).unwrap().to_owned();
            wanted.replace_range(deleting.0..deleting.1.unwrap(), "");
            key(&window, VK_DELETE.0, false);
            let edited = scratch.path().join(format!("visual-line-edited.{ext}"));
            state.preview.borrow_mut().save_new_file(edited.clone()).unwrap();
            let reopened = editor.open_document(&std::fs::read(edited).unwrap()).unwrap();
            assert_eq!(editor.paragraph(reopened, body), Ok(wanted.as_str()));
            key(&window, VK_Z.0, true);
            let undone = scratch.path().join(format!("visual-line-undo.{ext}"));
            state.preview.borrow_mut().save_new_file(undone.clone()).unwrap();
            let reopened = editor.open_document(&std::fs::read(undone).unwrap()).unwrap();
            assert_eq!(editor.paragraph(reopened, body), editor.paragraph(model, body));
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            println!("{ext}: F3 Up/Down visual lines and reverse anchor, TSF and page guards, one deletion Undo");
        }
}

#[test]
fn native_f3_and_ctrl_delete_respect_body_section_boundaries() {
    on_test_desktop("BlockSection", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let left = Paragraph { section: 0, index: 0 };
        let right = Paragraph { section: 1, index: 0 };
        let source = "😀word tail. Next";
        let blank = editor.create_document().unwrap();
        let text = editor.replace_text(jueony_editor_native::ReplaceText {
            version: blank, range: jueony_editor_native::TextRange { paragraph: left, bytes: 0..0 },
            replacement: &format!("{source}둘째"),
        }).unwrap();
        let plain = editor.insert_section_break(text, TextPosition { paragraph: left, byte: source.len() }).unwrap().version;

        let formats = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
        let plain_bytes = formats.map(|(format, _)| editor.encode_document(plain, format).unwrap());
        let complex_model = editor.set_section_columns(plain, 1, 2, jueony_editor_native::PageLength(1700)).unwrap();
        for ((format, ext), plain_bytes) in formats.into_iter().zip(plain_bytes) {
            for complex in [false, true] {
                let path = scratch.path().join(format!("section-{complex}.{ext}"));
                let bytes = if complex { editor.encode_document(complex_model, format).unwrap() } else { plain_bytes.clone() };
                std::fs::write(&path, &bytes).unwrap();
                let reopened = editor.open_document(&bytes).unwrap();
                window.state.open_document_path(hwnd, path.clone());
                let _ = unsafe { SetFocus(Some(hwnd)) };
                window.draw_initial_frame().unwrap();
                click(&window, editor.caret_rect(reopened, TextPosition { paragraph: left, byte: "😀w".len() }).unwrap());
                let current = || {
                    let preview = window.state.preview.borrow();
                    let snap = preview.paragraph_snapshot().unwrap();
                    (snap.caret, snap.anchor, snap.version)
                };
                let (_, _, version) = current();
                // Hangul's F3: block start, then the word, then the whole paragraph.
                key(&window, VK_F3.0, false);
                let (caret, anchor, _) = current();
                assert_eq!(caret, "😀w".len());
                assert!(anchor.is_none_or(|anchor| anchor == caret), "the first F3 selects nothing");
                key(&window, VK_F3.0, false);
                assert_eq!(current(), ("😀word".len(), Some("😀".len()), version));
                key(&window, VK_RIGHT.0, false);
                assert_eq!(current(), ("😀word ".len(), Some("😀".len()), version));
                key(&window, VK_F3.0, false);
                assert_eq!(current(), (source.len(), Some(0), version));
                key(&window, VK_ESCAPE.0, false);
                assert_eq!(current().1, None);
                click(&window, editor.caret_rect(reopened, TextPosition { paragraph: left, byte: source.len() }).unwrap());
                assert_eq!(current().0, source.len(), "{ext} {complex}");
                key(&window, VK_F3.0, false);
                key(&window, VK_DELETE.0, true);
                assert_eq!(current().2, version, "{ext} {complex}");
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                key(&window, VK_DELETE.0, true);
                if complex {
                    assert_eq!(current().2, version, "{ext}");
                    key(&window, VK_Z.0, true);
                    assert_eq!(current().2, version, "{ext}");
                    let unchanged = save(&window, &mut editor, &path);
                    assert_eq!(editor.section_columns(unchanged, 1).unwrap().0, 2);
                    assert_eq!(editor.paragraph(unchanged, right), Ok("둘째"));
                } else {
                    let merged = save(&window, &mut editor, &path);
                    assert_eq!(editor.paragraph(merged, left).unwrap(), format!("{source}둘째"));
                    assert!(editor.section_page_setup(merged, 1).is_err());
                    key(&window, VK_Z.0, true);
                    let restored = save(&window, &mut editor, &path);
                    assert_eq!(editor.paragraph(restored, left), Ok(source));
                    assert_eq!(editor.paragraph(restored, right), Ok("둘째"));
                }
            }
            println!("{ext}: F3 block/word/paragraph/arrow anchor, empty no-op, simple section join and complex section refusal");
        }
    });
}

#[test]
fn native_word_delete_preserves_exact_body_and_cell_boundaries() {
    on_test_desktop("WordDelete", exercise_word_delete);
}

/// G115: Ctrl+Backspace and Ctrl+Delete remove whole Unicode-scalar words past fifty
/// characters in the body, direct cells and nested cells, and an empty block deletes nothing.
fn exercise_word_delete(_: usize) {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(hwnd, || "G115 word delete steps".to_owned());
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let body = Paragraph { section: 0, index: 0 };
        let long = "long".repeat(20);
        let original = format!("한🙂{long} 12 {long} 뒤");
        let blank = editor.create_document().unwrap();
        let body_version = editor.replace_text(jueony_editor_native::ReplaceText {
            version: blank, range: jueony_editor_native::TextRange { paragraph: body, bytes: 0..0 },
            replacement: &original,
        }).unwrap();

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("body.{ext}"));
            std::fs::write(&path, editor.encode_document(body_version, format).unwrap()).unwrap();
            window.state.open_document_path(hwnd, path.clone());
            let _ = unsafe { SetFocus(Some(hwnd)) };
            window.draw_initial_frame().unwrap();
            let current = || window.state.preview.borrow().paragraph_snapshot().unwrap().version;
            let before = current();
            key(&window, VK_BACK.0, true);
            key(&window, VK_Z.0, true);
            assert_eq!(current(), before, "{ext}");
            key(&window, VK_RIGHT.0, false);
            key(&window, VK_RIGHT.0, false);
            key(&window, VK_DELETE.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.paragraph(reopened, body).unwrap(), format!("한🙂12 {long} 뒤"), "{ext}");
            key(&window, VK_Z.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.paragraph(reopened, body).unwrap(), original, "{ext}");
            let position = TextPosition { paragraph: body, byte: original.len() - "뒤".len() };
            click(&window, editor.caret_rect(reopened, position).unwrap());
            key(&window, VK_BACK.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.paragraph(reopened, body).unwrap(), format!("한🙂{long} 12 뒤"), "{ext}");
            key(&window, VK_Z.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.paragraph(reopened, body).unwrap(), original, "{ext}");

            let path = scratch.path().join(format!("cells.{ext}"));
            let cells = editor.open_document(include_bytes!("../tests/fixtures/cell-word-delete.hwpx")).unwrap();
            let bytes = editor.encode_document(cells, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let model = editor.open_document(&bytes).unwrap();
            let direct = editor.source_locations(model).unwrap().find_map(|location| match location {
                DocumentSourceLocation::Cell(cell) if editor.cell_paragraph(model, cell) == Ok("직접🙂") => Some(cell),
                _ => None,
            }).unwrap();
            let nested = editor.find_nested_cell_text(model, "한📝한").unwrap().matches[0].address().clone();
            let first = nested.path[0];
            let root = TableAddress { anchor: nested.anchor, control: first.control };
            let owners: Vec<_> = nested.path.windows(2).map(|steps| jueony_editor_native::view_preferences::NestedTableOwner {
                cell: jueony_editor_native::view_preferences::CellCoordinate { row: steps[0].row, column: steps[0].column },
                paragraph: steps[0].paragraph as u32, control: steps[1].control as u32,
            }).collect();
            let tree = jueony_editor_native::view_preferences::CellTablePath::new(root, &owners).unwrap();
            let leaf = *nested.path.last().unwrap();
            let leaf_cell = jueony_editor_native::view_preferences::CellCoordinate { row: leaf.row, column: leaf.column };
            let nested_rect = |editor: &Jueony, version, paragraph, byte: usize| {
                editor.cell_view_resolver(version).unwrap().caret(&tree,
                    jueony_editor_native::view_preferences::CellViewLocation::Caret { cell: leaf_cell, paragraph, byte: byte as u32 })
                    .unwrap()
            };
            let next = CellParagraph { paragraph: direct.paragraph + 1, ..direct };
            assert_eq!(editor.cell_paragraph(model, next), Ok("다음"));
            let direct_tree = jueony_editor_native::view_preferences::CellTablePath::new(direct.table, &[]).unwrap();
            let direct_rect = |editor: &Jueony, paragraph: usize, byte: usize| {
                editor.cell_view_resolver(model).unwrap().caret(&direct_tree,
                    jueony_editor_native::view_preferences::CellViewLocation::Caret {
                        cell: jueony_editor_native::view_preferences::CellCoordinate { row: direct.row, column: direct.column },
                        paragraph: paragraph as u32, byte: byte as u32,
                    }).unwrap()
            };
            window.state.open_document_path(hwnd, path.clone());
            click(&window, direct_rect(&editor, next.paragraph, "다음".len()));
            assert!(window.state.preview.borrow().cell_view_active(), "{ext}");
            let before = window.state.preview.borrow().text_snapshot().unwrap().version;
            key(&window, VK_DELETE.0, true);
            key(&window, VK_Z.0, true);
            assert_eq!(window.state.preview.borrow().text_snapshot().unwrap().version, before, "{ext}");
            click(&window, direct_rect(&editor, direct.paragraph, "직접🙂".len()));
            key(&window, VK_DELETE.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.cell_paragraph(reopened, direct), Ok("직접🙂다음"), "{ext}");
            assert!(editor.cell_paragraph(reopened, next).is_err(), "{ext}");
            key(&window, VK_Z.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.cell_paragraph(reopened, next), Ok("다음"), "{ext}");

            let mut nested_next = nested.clone();
            nested_next.path.last_mut().unwrap().paragraph += 1;
            assert_eq!(editor.nested_cell_text(reopened, &nested_next), Ok("다음"), "{ext}");
            let saved = std::fs::read(&path).unwrap();
            assert_eq!(editor.delete_cell_word(reopened, &nested, Some(4..5), false), Err(jueony_editor_native::DocumentError::InvalidRange));
            let expected = editor.open_document(&saved).unwrap();
            assert_eq!(editor.encode_document(reopened, format).unwrap(), editor.encode_document(expected, format).unwrap());
            click(&window, nested_rect(&editor, reopened, leaf.paragraph as u32 + 1, "다음".len()));
            assert!(window.state.preview.borrow().cell_view_active(), "{ext}");
            let overlay = window.state.preview.borrow().cell_view_overlay().0;
            key(&window, VK_F3.0, false);
            assert_eq!(window.state.preview.borrow().cell_view_overlay().0, overlay, "{ext}");
            key(&window, VK_DELETE.0, true);
            assert!(window.state.preview.borrow().dirty_version().is_none(), "{ext}");
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.nested_cell_text(reopened, &nested_next), Ok("다음"), "{ext}");
            let preserved_input = std::fs::read(&path).unwrap();
            for shortcut in [VK_DELETE.0, VK_BACK.0] {
                click(&window, nested_rect(&editor, reopened, leaf.paragraph as u32, "한📝".len()));
                window_tabs_test::shortcut(&window.state, hwnd, VK_LEFT.0, false, true);
                assert!(!window.state.preview.borrow().cell_view_overlay().1.is_empty(), "{ext}");
                key(&window, shortcut, true);
                let copy = scratch.path().join(format!("reverse-{shortcut}.{ext}"));
                window.state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                let edited = editor.open_document(&std::fs::read(copy).unwrap()).unwrap();
                assert_eq!(editor.nested_cell_text(edited, &nested), Ok("한한"), "{ext}");
                assert_eq!(editor.nested_cell_text(edited, &nested_next), Ok("다음"), "{ext}");
                assert_eq!(editor.cell_paragraph(edited, next), Ok("다음"), "{ext}");
                key(&window, VK_Z.0, true);
                let undo = scratch.path().join(format!("reverse-undo-{shortcut}.{ext}"));
                window.state.preview.borrow_mut().save_new_file(undo.clone()).unwrap();
                assert_eq!(std::fs::read(undo).unwrap(), editor.encode_document(reopened, format).unwrap());
                assert_eq!(std::fs::read(&path).unwrap(), preserved_input);
            }
            window.state.open_document_path(hwnd, path.clone());
            window.draw_initial_frame().unwrap();
            click(&window, nested_rect(&editor, reopened, leaf.paragraph as u32, "한📝".len()));
            key(&window, VK_BACK.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.nested_cell_text(reopened, &nested), Ok("한한"), "{ext}");
            key(&window, VK_Z.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.nested_cell_text(reopened, &nested), Ok("한📝한"), "{ext}");
            click(&window, nested_rect(&editor, reopened, leaf.paragraph as u32, "한📝한".len()));
            key(&window, VK_DELETE.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.nested_cell_text(reopened, &nested), Ok("한📝한다음"), "{ext}");
            assert!(editor.nested_cell_text(reopened, &nested_next).is_err(), "{ext}");
            key(&window, VK_Z.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.nested_cell_text(reopened, &nested), Ok("한📝한"), "{ext}");
            assert_eq!(editor.nested_cell_text(reopened, &nested_next), Ok("다음"), "{ext}");
            assert_eq!(editor.cell_paragraph(reopened, next), Ok("다음"), "{ext}");
            println!("{ext}: Unicode runs, document/cell end no-op, direct/nested same-cell paragraph join and save/reopen Undo");
        }
}

#[test]
fn native_ctrl_delete_does_not_inherit_a026_table_merge() {
    on_test_desktop("SectionTableShortcut", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut editor = open();
            let at = |section, index, byte| TextPosition { paragraph: Paragraph { section, index }, byte };
            let source = editor.create_document().unwrap();
            let source = editor.paste_body(source, at(0, 0, 0), at(0, 0, 0), "왼쪽오른쪽이웃").unwrap().version;
            let boundary = at(0, 0, "왼쪽".len());
            let source = editor.insert_section_break(source, boundary).unwrap().version;
            let source = editor.insert_section_break(source, at(1, 0, "오른쪽".len())).unwrap().version;
            let source = editor.split_paragraph(source, at(1, 0, "오른쪽".len())).unwrap().version;
            let created = editor.insert_table_with_width(source, at(1, 1, 0), 2, 2, jueony_editor_native::PageLength(18_000)).unwrap();
            let bytes = editor.encode_document(created.version, format).unwrap();
            let model = editor.open_document(&bytes).unwrap();
            let canonical = editor.encode_document(model, format).unwrap();
            let independent = editor.open_document(&bytes).unwrap();
            assert!(editor.merge_section_boundary(independent, 1).is_ok(), "{ext}: A026 engine path");
            let input = scratch.path().join(format!("section-table.{ext}"));
            std::fs::write(&input, &bytes).unwrap();
            window.state.open_document_path(hwnd, input.clone());
            let _ = unsafe { SetFocus(Some(hwnd)) };
            window.draw_initial_frame().unwrap();
            click(&window, editor.caret_rect(model, boundary).unwrap());
            let snapshot = || {
                let preview = window.state.preview.borrow();
                let status = preview.paragraph_snapshot().unwrap();
                (status.version, status.caret, status.anchor)
            };
            let before = snapshot();
            assert_eq!(before.1, boundary.byte);
            key(&window, VK_DELETE.0, true);
            assert_eq!(snapshot(), before, "{ext}: shortcut must not merge");
            key(&window, VK_Z.0, true);
            assert_eq!(snapshot(), before, "{ext}");
            let copy = scratch.path().join(format!("section-table-copy.{ext}"));
            window.state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let readback = std::fs::read(copy).unwrap();
            let reopened = editor.open_document(&readback).unwrap();
            assert_eq!(editor.tables(reopened, created.table.anchor).unwrap(), vec![created.table]);
            assert_eq!(readback, canonical);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
    });
}

#[test]
fn native_g110_shift_line_edges_preserve_body_selection_and_sources() {
    use crate::profile_directory::{ProfileArea, ProfileDirectory};
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};
    use windows::Win32::UI::WindowsAndMessaging::WM_SYSKEYDOWN;

    on_test_desktop("ShiftBodyLineEdges", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let work_root = scratch.path().join("work");
        std::fs::create_dir(&work_root).unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&directory).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "N021 합성 업무" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        workspaces.set_work_root(workspace, Some(&work_root)).unwrap();
        let root = workspaces.state().workspace(workspace).unwrap().work_root().unwrap();
        let policy = WorkspaceMutations::for_workspace(root, &directory, workspace).unwrap();
        state.load_view_profile(profile);
        let first = Paragraph { section: 0, index: 0 };
        let second = Paragraph { section: 0, index: 1 };
        let at = |paragraph, byte| TextPosition { paragraph, byte };
        let text = "한🙂글 끝";
        let pivot = "한🙂".len();
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let typed = editor.paste_body(blank, at(first, 0), at(first, 0), &format!("{text}\n{text}"))
            .unwrap().version;
        let break_edit = editor.insert_page_break(typed, at(second, 0)).unwrap();
        let version = break_edit.version;
        let last = break_edit.caret.paragraph;
        let original = editor.paragraph(version, last).unwrap();
        assert_eq!(original, text);

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(version, format).unwrap();
            let path = work_root.join(format!("line-edges.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            let mut witness = open();
            let model = witness.open_file(path.clone()).unwrap();
            state.open_document_path(hwnd, path.clone());
            let _ = unsafe { SetFocus(Some(hwnd)) };
            window.draw_initial_frame().unwrap();
            let press = |key| window_tabs_test::shortcut(state, hwnd, key, false, true);
            let plain = |key| window_tabs_test::shortcut(state, hwnd, key, false, false);
            let alt_paragraph_edge = |key: u16, repeat: bool| {
                window.dispatch_message(&MSG {
                    hwnd, message: WM_SYSKEYDOWN, wParam: WPARAM(usize::from(key)),
                    lParam: LPARAM(1 | (1 << 29) | if repeat { PREVIOUS_KEY_STATE } else { 0 }),
                    ..MSG::default()
                });
            };
            let current = || {
                let preview = state.preview.borrow();
                let snap = preview.text_snapshot().unwrap();
                (snap.paragraph, snap.caret, snap.anchor, snap.version, preview.page().unwrap().index)
            };

            for (page, paragraph) in [(0, first), (1, last)] {
                if page == 1 {
                    assert!(state.preview.borrow_mut().browse_page(PageDirection::Next).unwrap());
                }
                let rect = witness.caret_rect(model, at(paragraph, pivot)).unwrap();
                assert_eq!(rect.page_index, page);
                click(&window, rect);
                let before = current();
                assert_eq!(before, (DocumentSourceLocation::Body(paragraph), pivot, None, before.3, page));

                policy.protect_directory(&FolderRelativePath::root(), true).unwrap();
                assert!(!state.active_document_allows_cell_edit());
                plain(VK_HOME.0);
                assert_eq!(current(), (before.0, 0, None, before.3, page));
                plain(VK_END.0);
                assert_eq!(current(), (before.0, text.len(), None, before.3, page));
                alt_paragraph_edge(VK_HOME.0, false);
                assert_eq!(current(), (before.0, 0, None, before.3, page));
                alt_paragraph_edge(VK_END.0, false);
                assert_eq!(current(), (before.0, text.len(), None, before.3, page));
                policy.protect_directory(&FolderRelativePath::root(), false).unwrap();
                click(&window, rect);
                press(VK_HOME.0);
                assert_eq!(current(), (before.0, 0, Some(pivot), before.3, page), "{ext} page {page}");
                press(VK_END.0);
                assert_eq!(current(), (before.0, text.len(), Some(pivot), before.3, page), "{ext} page {page}");
                press(VK_HOME.0);
                let selected = current();
                assert_eq!(selected, (before.0, 0, Some(pivot), before.3, page));

                state.file_prompt.set(true);
                press(VK_END.0);
                alt_paragraph_edge(VK_END.0, false);
                state.file_prompt.set(false);
                assert_eq!(current(), selected);
                state.paint_error.set(Some(windows::Win32::Foundation::E_FAIL));
                press(VK_END.0);
                alt_paragraph_edge(VK_END.0, false);
                state.paint_error.set(None);
                assert_eq!(current(), selected);

                let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
                assert!(service.start().unwrap());
                plain(VK_END.0);
                press(VK_END.0);
                alt_paragraph_edge(VK_END.0, false);
                assert_eq!(current(), selected);
                service.end().unwrap();
                state.tsf_update(hwnd);
                key(&window, VK_Z.0, true);
                assert_eq!(current(), selected);
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                println!("{ext} page {page}: directed Unicode range, display owner, TSF, modal, paint, Undo and source");
            }

            let edge = |key| window_tabs_test::shortcut(state, hwnd, key, true, true);
            let rect = witness.caret_rect(model, at(last, pivot)).unwrap();
            click(&window, rect);
            let revision = current().3;
            edge(VK_HOME.0);
            assert_eq!(current(), (DocumentSourceLocation::Body(first), 0, None, revision, 0), "{ext}");
            assert!(state.preview.borrow().has_body_span());
            state.file_prompt.set(true);
            edge(VK_END.0);
            state.file_prompt.set(false);
            assert_eq!(current(), (DocumentSourceLocation::Body(first), 0, None, revision, 0), "{ext}");
            edge(VK_END.0);
            assert_eq!(current(), (DocumentSourceLocation::Body(last), text.len(), Some(pivot), revision, 1), "{ext}");
            edge(VK_END.0);
            assert_eq!(current(), (DocumentSourceLocation::Body(last), text.len(), Some(pivot), revision, 1), "{ext}");
            assert_eq!(std::fs::read(&path).unwrap(), bytes);

            let wrapped_text = "한🙂글자동줄바꿈경계".repeat(320);
            let wrapped_blank = witness.create_document().unwrap();
            let wrapped_doc = witness.paste_body(wrapped_blank, at(first, 0), at(first, 0),
                &format!("{wrapped_text}{}", "\n다른 문단".repeat(100))).unwrap().version;
            let wrapped_path = scratch.path().join(format!("auto-wrap.{ext}"));
            let wrapped_bytes = witness.encode_document(wrapped_doc, format).unwrap();
            std::fs::write(&wrapped_path, &wrapped_bytes).unwrap();
            let model = witness.open_file(wrapped_path.clone()).unwrap();
            state.open_document_path(hwnd, wrapped_path.clone());
            window.draw_initial_frame().unwrap();
            let page_count = witness.page_layout(model, 0..1).unwrap().total_pages;
            assert!(page_count > 1);
            let mut line_starts = Vec::new();
            for (byte, _) in wrapped_text.char_indices() {
                let rect = witness.caret_rect(model, at(first, byte)).unwrap();
                if line_starts.last().is_none_or(|&(_, y)| rect.y != y) {
                    line_starts.push((byte, rect.y));
                    if line_starts.len() == 3 { break; }
                }
            }
            let caret_row = line_starts[1].0 + wrapped_text[line_starts[1].0..].chars().next().unwrap().len_utf8();
            let line = witness.caret_rect(model, at(first, caret_row)).unwrap();
            let y = line.y + line.height / 2.0;
            let page_width = state.preview.borrow().page().unwrap().size.width;
            let start_hit = witness.hit_test_body(model, 0, 1.0, y).unwrap().unwrap();
            let end_hit = witness.hit_test_body(model, 0, page_width - 1.0, y).unwrap().unwrap();
            assert_eq!(start_hit.paragraph, first);
            assert_eq!(end_hit.paragraph, first);
            let (start, end) = (start_hit.byte, end_hit.byte);
            assert!(start < caret_row && caret_row < end && end < wrapped_text.len() && wrapped_text[start..end].contains('🙂'));
            let near_start = start + wrapped_text[start..].chars().next().unwrap().len_utf8();
            let near_end = wrapped_text[..end].char_indices().next_back().unwrap().0;
            click(&window, witness.caret_rect(model, at(first, near_start)).unwrap());
            let before = current();
            plain(VK_END.0);
            assert_eq!(current(), (before.0, end, None, before.3, 0));
            assert!(state.preview.borrow().test_has_wrapped_line_end());
            plain(VK_END.0);
            assert_eq!(current(), (before.0, end, None, before.3, 0));
            plain(VK_HOME.0);
            assert_eq!(current(), (before.0, start, None, before.3, 0));
            assert!(!state.preview.borrow().test_has_wrapped_line_end());
            for (label, key, pivot, edge) in [
                ("Home", VK_HOME.0, near_end, start),
                ("End", VK_END.0, near_start, end),
            ] {
                let mut times = [0; 12];
                for elapsed in &mut times {
                    click(&window, witness.caret_rect(model, at(first, pivot)).unwrap());
                    let before = current();
                    assert_eq!(before, (DocumentSourceLocation::Body(first), pivot, None, before.3, 0));
                    let started = std::time::Instant::now();
                    press(key);
                    *elapsed = started.elapsed().as_micros();
                    assert_eq!(current(), (before.0, edge, Some(pivot), before.3, 0),
                        "{ext}: wrapped line {start}..{end}, key={key}");
                }
                times.sort_unstable();
                println!("{ext}: wrapped bytes {start}..{end}, {} scalars, {page_count} pages, Shift+{label} median/max {}/{} us",
                    wrapped_text.chars().count(), times[6], times[11]);
            }
            Preview::test_trace_wrapped_line_end(true);
            click(&window, witness.caret_rect(model, at(first, near_start)).unwrap());
            press(VK_END.0);
            let selected = current();
            state.preview.borrow().test_log_wrapped_line_end("before-repaint");
            window.draw_initial_frame().unwrap();
            {
                let preview = state.preview.borrow();
                preview.test_log_wrapped_line_end("after-repaint");
                assert!(preview.test_has_wrapped_line_end());
                let visual = preview.displayed_caret_at(end, true).unwrap();
                let interior = witness.caret_rect(model, at(first, near_end)).unwrap();
                assert_eq!(visual.page_index, 0);
                assert!((visual.y - interior.y).abs() < 0.11 && visual.x > interior.x,
                    "{ext}: trailing caret {visual:?}, last glyph {interior:?}");
                assert_eq!(preview.displayed_caret_at(end, false), preview.active_caret_at(end));
            }
            press(VK_END.0);
            assert_eq!(current(), selected, "{ext}: repeated End stays at the visual edge");
            press(VK_HOME.0);
            assert_eq!(current(), (selected.0, start, selected.2, selected.3, 0), "{ext}: Home returns to the same line");
            assert!(!state.preview.borrow().test_has_wrapped_line_end());
            key(&window, VK_Z.0, true);
            assert_eq!(current().3, selected.3, "{ext}: selection must not create an undo step");
            assert_eq!(std::fs::read(&wrapped_path).unwrap(), wrapped_bytes);

            let expected_end = witness.caret_rect(model, at(first, wrapped_text.len())).unwrap();
            assert!(expected_end.page_index > 0, "the wrapped paragraph must span native pages");
            let prior_view = state.view.get();
            state.change_view(hwnd, |view, _, _, _| view.actual_size());
            let mode = state.view.get().preference();
            let original = current();
            alt_paragraph_edge(VK_END.0, true);
            assert_eq!(current(), original, "a held Alt+End must not move the caret");
            alt_paragraph_edge(VK_END.0, false);
            assert_eq!(current(), (DocumentSourceLocation::Body(first), wrapped_text.len(), None, original.3, expected_end.page_index));
            assert!(!state.preview.borrow().test_has_wrapped_line_end());
            assert!(state.view.get().preference() == mode);
            {
                let (width, height) = state.document_viewport(hwnd).unwrap();
                let page = state.view.get().page(width, height, state.preview.borrow().sheet());
                let x = page.left + expected_end.x as f32 * page.zoom;
                let y = page.top + (expected_end.y + expected_end.height / 2.0) as f32 * page.zoom;
                assert!((0.0..width).contains(&x) && (0.0..height - STATUS_HEIGHT).contains(&y), "the endpoint must be visible at the current zoom");
            }
            alt_paragraph_edge(VK_HOME.0, false);
            assert_eq!(current(), (DocumentSourceLocation::Body(first), 0, None, original.3, 0));
            assert!(state.view.get().preference() == mode);
            state.change_view(hwnd, |view, _, _, _| *view = prior_view);
            key(&window, VK_Z.0, true);
            assert_eq!(current().3, original.3);
            assert_eq!(std::fs::read(&wrapped_path).unwrap(), wrapped_bytes);

            let arm_end = || {
                click(&window, witness.caret_rect(model, at(first, near_start)).unwrap());
                press(VK_END.0);
                assert!(state.preview.borrow().test_has_wrapped_line_end());
            };
            arm_end();
            click(&window, witness.caret_rect(model, at(first, near_start)).unwrap());
            assert!(!state.preview.borrow().test_has_wrapped_line_end(), "{ext}: pointer invalidates affinity");

            arm_end();
            let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
            assert!(service.start().unwrap());
            state.tsf_update(hwnd);
            assert!(!state.preview.borrow().test_has_wrapped_line_end(), "{ext}: TSF invalidates affinity");
            service.end().unwrap();
            state.tsf_update(hwnd);

            arm_end();
            let source_tab = state.active_document_tab();
            assert!(!state.tsf_is_composing());
            assert!(state.preview.borrow().has_ctrl_t_body_selection());
            // Ctrl+T belongs to the directed body selection at this point.
            // Use the actual New Tab menu command to preserve that selection.
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::NewTab as usize)), None); }
            assert_ne!(state.active_document_tab(), source_tab);
            // Both formats share this HWND, so earlier fixtures also have tabs.
            for _ in 0..16 {
                if state.active_document_tab() == source_tab { break; }
                window_tabs_test::shortcut(state, hwnd, VK_TAB.0, true, true);
            }
            assert_eq!(state.active_document_tab(), source_tab);
            assert!(!state.preview.borrow().test_has_wrapped_line_end(), "{ext}: tab switch invalidates affinity");

            arm_end();
            assert!(state.preview.borrow_mut().committed_unit(u16::from(b'x')));
            assert!(!state.preview.borrow().test_has_wrapped_line_end(), "{ext}: edit invalidates affinity");
            Preview::test_trace_wrapped_line_end(false);
            key(&window, VK_Z.0, true);
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, wrapped_text);
            assert_eq!(std::fs::read(&wrapped_path).unwrap(), wrapped_bytes);
            println!("{ext}: rendered trailing caret, repeat End and same-line Home, pointer/TSF/tab/edit invalidation");

            let blank = witness.create_document().unwrap();
            let story = witness.insert_table(blank, at(first, 0), 2, 2).unwrap();
            let table_file = scratch.path().join(format!("table-focus.{ext}"));
            std::fs::write(&table_file, witness.encode_document(story, format).unwrap()).unwrap();
            state.open_document_path(hwnd, table_file);
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            let cell = current();
            assert!(matches!(cell.0, DocumentSourceLocation::Cell(_)));
            press(VK_HOME.0);
            press(VK_END.0);
            assert_eq!(current(), cell, "{ext}: cell owner preserved");
        }
    });
}

#[test]
fn native_g110_delete_reverse_unicode_selection_preserves_source_and_one_undo() {
    check_g110_selection_delete::<false>();
}

#[test]
fn native_g110_ctrl_t_deletes_only_focused_body_selection() {
    check_g110_selection_delete::<true>();
}

fn check_g110_selection_delete<const CTRL_T: bool>() {
    on_test_desktop("G110DeleteSelection", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        if CTRL_T { state.enable_document_tabs(hwnd).unwrap(); }
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let at = |byte| TextPosition { paragraph, byte };
        let blank = editor.create_document().unwrap();
        let original = "앞한🙂A뒤";
        let model = editor.paste_body(blank, at(0), at(0), original).unwrap().version;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let source = scratch.path().join(format!("source.{ext}"));
            let bytes = editor.encode_document(model, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            state.open_document_path(hwnd, source.clone());
            let _ = unsafe { SetFocus(Some(hwnd)) };
            window.draw_initial_frame().unwrap();
            for _ in 0..4 { key(&window, VK_RIGHT.0, false); }
            for _ in 0..3 { window_tabs_test::shortcut(state, hwnd, VK_LEFT.0, false, true); }
            let current = || {
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                (snapshot.text.to_owned(), snapshot.caret, snapshot.anchor, snapshot.version)
            };
            let selected = current();
            assert_eq!((selected.1, selected.2), ("앞".len(), Some("앞한🙂A".len())));
            if CTRL_T {
                let tab = state.active_document_tab();
                unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::NewTab as usize)), None); }
                assert_ne!(state.active_document_tab(), tab, "explicit New Tab menu bypasses selection deletion");
                unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::CloseTab as usize)), None); }
                assert_eq!(state.active_document_tab(), tab);
                assert_eq!(current(), selected);
                state.file_prompt.set(true);
                key(&window, VK_T.0, true);
                state.file_prompt.set(false);
                assert_eq!(current(), selected);
                assert_eq!(state.active_document_tab(), tab);
                key(&window, VK_T.0, true);
                assert_eq!(state.active_document_tab(), tab);
            } else {
                key(&window, VK_DELETE.0, false);
            }
            let deleted = current();
            assert_eq!((deleted.0.as_str(), deleted.1, deleted.2), ("앞뒤", "앞".len(), None));
            assert_eq!(deleted.3.revision, selected.3.revision + 1);
            let copy = scratch.path().join(format!("deleted.{ext}"));
            state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let reopened = editor.open_document(&std::fs::read(copy).unwrap()).unwrap();
            assert_eq!(editor.paragraph(reopened, paragraph), Ok("앞뒤"));
            key(&window, VK_Z.0, true);
            assert_eq!(current().0, original);
            key(&window, VK_Z.0, true);
            assert_eq!(current().0, original);
            window_tabs_test::shortcut(&window.state, window.hwnd, VK_Z.0, true, true);
            assert_eq!(current().0, "앞뒤");
            assert_eq!(std::fs::read(source).unwrap(), bytes);
            if CTRL_T {
                let original_tab = state.active_document_tab();
                key(&window, VK_T.0, true);
                assert_ne!(state.active_document_tab(), original_tab, "collapsed caret still opens a tab");
                assert!(state.preview.borrow().file_path().is_none());
                unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::CloseTab as usize)), None); }
                assert_eq!(state.active_document_tab(), original_tab);
            }
        }
    });
}
