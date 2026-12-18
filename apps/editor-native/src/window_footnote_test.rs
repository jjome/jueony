use super::*;
use jueony_editor_native::{DocumentSourceLocation, Paragraph};
use windows::Win32::UI::WindowsAndMessaging::{
    GetDlgItem, GetWindow, GetWindowTextW, GW_ENABLEDPOPUP, GW_OWNER, IDCANCEL, IDOK,
    SendMessageW, SetDlgItemTextW, SW_SHOWNOACTIVATE,
};

#[path = "window_inherited_two_paragraph_test.rs"]
mod inherited_two_paragraph_test;
#[path = "window_cell_footnote_view_test.rs"]
mod cell_footnote_view_test;
#[path = "window_text_box_footnote_view_test.rs"]
mod text_box_footnote_view_test;

thread_local! {
    static DECISION: Cell<Option<bool>> = const { Cell::new(None) };
    static OBSERVED: RefCell<Option<String>> = const { RefCell::new(None) };
}

#[test]
fn nr14_footnote_edit_rejects_hidden_body_caret_after_page_browse() {
    use jueony_editor_native::open;

    super::window_tabs_test::on_worker_desktop(
        "nr14_footnote_edit_rejects_hidden_body_caret_after_page_browse",
        || {
            let window = Window::create().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let kind = BodyNoteKind::Footnote;
            for (ext, bytes) in [
                ("hwp", include_bytes!("../tests/fixtures/win32-endnote-navigation.hwp").as_slice()),
                ("hwpx", include_bytes!("../tests/fixtures/win32-endnote-navigation.hwpx").as_slice()),
            ] {
                let mut reader = open();
                let source = reader.open_document(bytes).unwrap();
                let note = |section| reader.body_notes(source, Paragraph { section, index: 0 }).unwrap()
                    .into_iter().find(|owner| owner.kind == kind).unwrap();
                let (first, second) = (note(0), note(1));
                let first_return = reader.body_note_return_position(source, first).unwrap();
                let second_return = reader.body_note_return_position(source, second).unwrap();
                let second_page = reader.caret_rect(source, second_return).unwrap().page_index;
                let second_text = reader.body_note_text(source, second).unwrap().to_owned();
                let path = scratch.path().join(format!("source.{ext}"));
                std::fs::write(&path, bytes).unwrap();
                let mut preview = window.state.preview.borrow_mut();
                preview.open_file(path.clone()).unwrap();
                preview.return_from_story(first_return);
                let (version, captured, original) = preview.body_note_for_edit(kind).unwrap().unwrap();
                assert_eq!(captured, first);
                assert!(preview.browse_page(PageDirection::Next).unwrap());
                assert!(preview.body_note_for_edit(kind).unwrap().is_none());
                assert_eq!(preview.apply_body_note_text(version, first, &original, "숨은 각주 변경"), Err(DocumentError::InvalidRange));
                assert!(preview.is_current_version(version));
                assert_eq!(preview.test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));

                while preview.page().unwrap().index < second_page {
                    assert!(preview.browse_page(PageDirection::Next).unwrap());
                }
                preview.return_from_story(second_return);
                assert_eq!(preview.body_note_for_edit(kind).unwrap().unwrap().1, second);
                assert_eq!(preview.apply_body_note_text(version, first, &original, "이전 대상 변경"), Err(DocumentError::InvalidRange));
                assert_eq!(preview.body_insertion().unwrap().1, second_return);
                assert!(preview.is_current_version(version));
                assert_eq!(preview.test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
                let copy = scratch.path().join(format!("copy.{ext}"));
                preview.save_new_file(copy.clone()).unwrap();
                let saved = reader.open_file(copy).unwrap();
                assert_eq!(reader.body_note_text(saved, first), Ok(original.as_str()));
                assert_eq!(reader.body_note_text(saved, second), Ok(second_text.as_str()));
                assert_eq!(std::fs::read(path).unwrap(), bytes);
                println!("{ext}: hidden caret refused, both owners preserved after reopen, no Undo");
            }
        },
    );
}

#[test]
fn native_add_footnote_preserves_source_and_history_in_both_formats() {
    use jueony_editor_native::{DocumentFormat, ReplaceText, TextRange};

    super::window_tabs_test::on_worker_desktop(
        "native_add_footnote_preserves_source_and_history_in_both_formats",
        || {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let anchor = Paragraph { section: 0, index: 0 };
            let original = editor.create_document().unwrap();
            let empty = editor.create_document().unwrap();
            let body = "가😀나다";
            let original = editor.replace_text(ReplaceText {
                version: original,
                range: TextRange { paragraph: anchor, bytes: 0..0 },
                replacement: body,
            }).unwrap();
            let command = |command: MenuCommand| unsafe {
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None)
            };
            for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
                for (source, body, byte) in [(original, body, "가😀".len()), (empty, "", 0)] {
                    let at = TextPosition { paragraph: anchor, byte };
                    let bytes = editor.encode_document(source, format).unwrap();
                    let path = scratch.path().join(format!("insert-{byte}.{extension}"));
                    std::fs::write(&path, &bytes).unwrap();
                    state.open_document_path(hwnd, path.clone());
                    unsafe {
                        let _ = SetActiveWindow(hwnd);
                        let _ = SetFocus(Some(hwnd));
                    }
                    for _ in body[..at.byte].chars() {
                        window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, false);
                    }
                    let before = state.preview.borrow().text_snapshot().unwrap().version;
                    command(MenuCommand::AddFootnote);
                    let added = {
                        let preview = state.preview.borrow();
                        let snapshot = preview.text_snapshot().unwrap();
                        assert_eq!((snapshot.caret, snapshot.anchor), (at.byte, None));
                        snapshot.version
                    };
                    assert_eq!(added.revision, before.revision + 1);
                    assert_eq!(unsafe { GetFocus() }, hwnd);
                    let (_, address, _) = state.preview.borrow().body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap();
                    if body.is_empty() {
                        DECISION.set(Some(false));
                        assert_ne!(unsafe { SetTimer(Some(hwnd), 0x351, 25, Some(drive_modal)) }, 0);
                        command(MenuCommand::EditFootnote);
                        unsafe { let _ = KillTimer(Some(hwnd), 0x351); }
                        assert_eq!(DECISION.take(), None);
                        assert!(OBSERVED.take().unwrap().trim().is_empty());
                        assert_eq!(unsafe { GetFocus() }, hwnd);
                    }
                    command(MenuCommand::AddFootnote);
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().version, added);
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);

                    state.preview.borrow_mut().save_file().unwrap();
                    let saved = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
                    assert_eq!(editor.body_notes(saved, anchor).unwrap(), [address]);
                    assert_eq!(editor.body_note_return_position(saved, address).unwrap(), at);
                    assert_eq!(editor.paragraph(saved, anchor).unwrap(), body);

                    command(MenuCommand::Undo);
                    assert!(state.preview.borrow().body_note_for_edit(BodyNoteKind::Footnote).unwrap().is_none());
                    state.preview.borrow_mut().save_file().unwrap();
                    let undone = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
                    assert!(editor.body_notes(undone, anchor).unwrap().is_empty());
                    assert_eq!(editor.paragraph(undone, anchor).unwrap(), body);
                    command(MenuCommand::Redo);
                    assert_eq!(state.preview.borrow().body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap().1, address);
                    state.preview.borrow_mut().save_file().unwrap();
                }
            }
        },
    );
}

#[test]
fn native_add_footnote_goes_into_cells_and_refuses_chosen_text_boxes_in_both_formats() {
    use jueony_editor_native::{DocumentFormat, DocumentError};

    window_tabs_test::on_worker_desktop("native_add_footnote_goes_into_cells_and_refuses_chosen_text_boxes_in_both_formats", || {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        let command = |menu: MenuCommand| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None) };
        for (extension, format, bytes) in [
            ("hwp", DocumentFormat::Hwp, include_bytes!("../tests/fixtures/object-stories.hwp").as_slice()),
            ("hwpx", DocumentFormat::Hwpx, include_bytes!("../tests/fixtures/object-stories.hwpx").as_slice()),
        ] {
            let path = scratch.path().join(format!("objects.{extension}"));
            std::fs::write(&path, bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            let (cell, container) = {
                let preview = state.preview.borrow();
                let (_, page) = preview.page_with_version().unwrap();
                (page.table_cells[0], page.text_boxes[0])
            };
            let mut editor = jueony_editor_native::open();
            let source = editor.open_document(bytes).unwrap();
            let before = editor.encode_document(source, format).unwrap();
            for anchor in [cell.table.anchor, container.owner.anchor] {
                assert_eq!(editor.add_body_note(source, TextPosition { paragraph: anchor, byte: 0 }, BodyNoteKind::Footnote),
                    Err(DocumentError::Unsupported));
                assert_eq!(editor.encode_document(source, format).unwrap(), before);
                assert_eq!(editor.undo(source), Err(DocumentError::HistoryUnavailable));
            }
            for (is_cell, bounds) in [(true, cell.bounds), (false, container.bounds)] {
                {
                    let mut preview = state.preview.borrow_mut();
                    assert!(preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).is_some());
                    if is_cell {
                        let DocumentSourceLocation::Cell(location) = preview.text_snapshot().unwrap().paragraph else {
                            panic!("expected an active cell address");
                        };
                        assert_eq!((location.table, location.row, location.column), (cell.table, cell.row, cell.column));
                    } else {
                        assert!(preview.selected_text_box_for_edit().is_ok());
                    }
                }
                let start = state.preview.borrow().document_version();
                let encode = || {
                    let preview = state.preview.borrow();
                    preview.reference_editor().encode_document(preview.document_version(), format).unwrap()
                };
                let start_bytes = encode();
                // A footnote put in the cell opens its box, as Hangul takes the caret into it (12-18).
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x3a5, 40, Some(cancel_owned_modal)) }, 0);
                command(MenuCommand::AddFootnote);
                unsafe { let _ = KillTimer(Some(hwnd), 0x3a5); }
                let added = {
                    let preview = state.preview.borrow();
                    if is_cell {
                        let DocumentSourceLocation::Cell(location) = preview.text_snapshot().unwrap().paragraph else {
                            panic!("the footnote's box lost the active cell");
                        };
                        assert_eq!((location.table, location.row, location.column), (cell.table, cell.row, cell.column));
                        // Hangul 2024 puts a footnote in a table cell (12-17); cancelling its box keeps it.
                        let (_, kind, at, _) = preview.cell_note_for_edit().expect("the cell takes the footnote");
                        assert_eq!(kind, BodyNoteKind::Footnote);
                        assert_ne!(preview.document_version(), start);
                        Some(at.paragraph)
                    } else {
                        assert!(preview.selected_text_box_for_edit().is_ok());
                        assert!(preview.is_current_version(start), "a chosen text box takes no footnote");
                        None
                    }
                };
                command(MenuCommand::Undo);
                if let Some(paragraph) = added {
                    // One Undo takes the cell's footnote away again.
                    let preview = state.preview.borrow();
                    assert_eq!(preview.reference_editor().cell_notes(preview.document_version(), paragraph), Ok(Vec::new()));
                    drop(preview);
                    assert_eq!(encode(), start_bytes);
                } else {
                    assert!(state.preview.borrow().is_current_version(start));
                }
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                assert_eq!(unsafe { GetFocus() }, hwnd);
            }
        }
    });
}

/// Cancels the modal box `owner` opened (the note box a cell footnote opens).
unsafe extern "system" fn cancel_owned_modal(owner: HWND, _: u32, timer: usize, _: u32) {
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) {
        return;
    }
    unsafe { let _ = KillTimer(Some(owner), timer); }
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None); }
}

#[test]
fn native_body_footnote_modal_restores_owner_and_caret_in_both_formats() {
    super::window_tabs_test::on_worker_desktop(
        "native_body_footnote_modal_restores_owner_and_caret_in_both_formats",
        || {
            let window = Window::create().unwrap();
            unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
            let hwp = include_bytes!("../tests/fixtures/win32-body-footnote.hwp");
            let hwpx = include_bytes!("../tests/fixtures/win32-body-footnote.hwpx");
            verify_note(&window, "hwp", hwp, BodyNoteKind::Footnote);
            verify_note(&window, "hwpx", hwpx, BodyNoteKind::Footnote);
        },
    );
}

#[test]
fn n019_endnote_edit_menu_follows_visible_owner_tab_and_protection() {
    use crate::profile_directory::{ProfileArea, ProfileDirectory};
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};
    use super::window_tabs_test::edit_menu_enabled;

    super::window_tabs_test::on_current_worker_desktop(|| {
        let scratch = tempfile::tempdir().unwrap();
        let work_root = scratch.path().join("work");
        std::fs::create_dir(&work_root).unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&directory).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "N019 합성 업무" }).unwrap();
        let workspace = store.state().active_workspace().unwrap();
        store.set_work_root(workspace, Some(&work_root)).unwrap();
        let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
        let policy = WorkspaceMutations::for_workspace(root, &directory, workspace).unwrap();
        for (ext, bytes) in [
            ("hwp", include_bytes!("../tests/fixtures/win32-endnote-navigation.hwp").as_slice()),
            ("hwpx", include_bytes!("../tests/fixtures/win32-endnote-navigation.hwpx").as_slice()),
        ] {
            let path = work_root.join(format!("endnote.{ext}"));
            std::fs::write(&path, bytes).unwrap();
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.load_view_profile(profile.clone());
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            state.open_document_path(hwnd, path.clone());
            let enabled = || edit_menu_enabled(hwnd, MenuCommand::EditEndnote);
            let view_enabled = || edit_menu_enabled(hwnd, MenuCommand::ViewBodyEndnote);
            let mut reader = jueony_editor_native::open();
            let source = reader.open_document(bytes).unwrap();
            let owner = reader.body_notes(source, Paragraph { section: 0, index: 0 }).unwrap()
                .into_iter().find(|owner| owner.kind == BodyNoteKind::Endnote).unwrap();
            let marker = reader.body_note_return_position(source, owner).unwrap();
            state.preview.borrow_mut().return_from_story(marker);
            let version = state.preview.borrow().text_snapshot().unwrap().version;
            assert!(enabled(), "{ext}: visible editable owner");
            assert!(view_enabled(), "{ext}: visible readable owner");
            assert!(state.preview.borrow_mut().browse_page(PageDirection::Next).unwrap());
            assert!(!enabled(), "{ext}: hidden marker");
            assert!(!view_enabled(), "{ext}: hidden marker");
            assert!(state.preview.borrow_mut().browse_page(PageDirection::Previous).unwrap());
            assert!(enabled(), "{ext}: returned to editable owner");
            assert!(view_enabled(), "{ext}: returned to readable owner");

            let note_tab = state.active_document_tab().unwrap();
            assert!(state.create_document_tab(hwnd, None));
            assert!(!enabled(), "{ext}: unrelated blank tab");
            assert!(!view_enabled(), "{ext}: unrelated blank tab");
            state.cycle_document_tab(hwnd, true);
            assert_eq!(state.active_document_tab(), Some(note_tab));
            assert!(enabled());

            policy.protect_directory(&FolderRelativePath::root(), true).unwrap();
            assert!(!enabled(), "{ext}: protected owner");
            assert!(view_enabled(), "{ext}: protected owner remains readable");
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::EditEndnote as usize)), None); }
            assert!(state.preview.borrow().notice().unwrap().contains("보호된 문서"));
            assert!(state.preview.borrow().is_current_version(version));
            policy.protect_directory(&FolderRelativePath::root(), false).unwrap();
            assert!(enabled());
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    });
}

#[test]
fn native_body_endnote_modal_restores_owner_and_caret_in_both_formats() {
    super::window_tabs_test::on_worker_desktop(
        "native_body_endnote_modal_restores_owner_and_caret_in_both_formats",
        exercise_native_body_endnote_modal_restores_owner_and_caret_in_both_formats,
    );
}

fn exercise_native_body_endnote_modal_restores_owner_and_caret_in_both_formats() {
    let window = Window::create().unwrap();
    unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
    let hwp = include_bytes!("../tests/fixtures/win32-body-endnote.hwp");
    let hwpx = include_bytes!("../tests/fixtures/win32-body-endnote.hwpx");
    verify_note(&window, "hwp", hwp, BodyNoteKind::Endnote);
    verify_note(&window, "hwpx", hwpx, BodyNoteKind::Endnote);
}

#[test]
fn native_endnote_navigation_moves_body_caret_across_pages_in_both_formats() {
    super::window_tabs_test::on_worker_desktop(
        "native_endnote_navigation_moves_body_caret_across_pages_in_both_formats",
        exercise_native_endnote_navigation_moves_body_caret_across_pages_in_both_formats,
    );
}

#[test]
fn native_footnote_navigation_moves_body_caret_across_pages_in_both_formats() {
    super::window_tabs_test::on_worker_desktop(
        "native_footnote_navigation_moves_body_caret_across_pages_in_both_formats",
        || exercise_note_navigation(BodyNoteKind::Footnote),
    );
}

fn exercise_native_endnote_navigation_moves_body_caret_across_pages_in_both_formats() {
    exercise_note_navigation(BodyNoteKind::Endnote);
}

fn exercise_note_navigation(kind: BodyNoteKind) {
    let (previous, next, other_kind) = match kind {
        BodyNoteKind::Footnote => (MenuCommand::PreviousFootnote, MenuCommand::NextFootnote, BodyNoteKind::Endnote),
        BodyNoteKind::Endnote => (MenuCommand::PreviousEndnote, MenuCommand::NextEndnote, BodyNoteKind::Footnote),
    };
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
    let scratch = tempfile::tempdir().unwrap();
    let hwp = include_bytes!("../tests/fixtures/win32-endnote-navigation.hwp");
    let hwpx = include_bytes!("../tests/fixtures/win32-endnote-navigation.hwpx");
    let command = |command: MenuCommand| unsafe {
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None)
    };
    for (extension, bytes) in [("hwp", hwp.as_slice()), ("hwpx", hwpx.as_slice())] {
        let path = scratch.path().join(format!("navigation.{extension}"));
        std::fs::write(&path, bytes).unwrap();
        state.open_document_path(hwnd, path.clone());
        unsafe {
            let _ = SetActiveWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
        }
        let mut editor = jueony_editor_native::open();
        let source = editor.open_document(bytes).unwrap();
        let target = |section| {
            let anchor = Paragraph { section, index: 0 };
            let owners = editor.body_notes(source, anchor).unwrap();
            assert!(owners.iter().any(|owner| owner.kind == other_kind));
            let owner = owners.into_iter().find(|owner| owner.kind == kind).unwrap();
            let position = editor.body_note_return_position(source, owner).unwrap();
            let page = editor.caret_rect(source, position).unwrap().page_index;
            (owner, position, page)
        };
        let first = target(0);
        let second = target(1);
        assert!(first.2 < second.2);
        let version = state.preview.borrow().text_snapshot().unwrap().version;
        command(next);
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().caret, 0);
        let initial_text = editor.paragraph(source, first.1.paragraph).unwrap();
        for _ in initial_text[..first.1.byte].chars() {
            window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, false);
        }
        for (menu, (owner, position, page)) in [
            (previous, first),
            (next, second),
            (next, second),
            (previous, first),
            (MenuCommand::Undo, first),
        ] {
            command(menu);
            assert_eq!(unsafe { GetFocus() }, hwnd);
            let preview = state.preview.borrow();
            let snapshot = preview.text_snapshot().unwrap();
            assert_eq!(snapshot.paragraph, DocumentSourceLocation::Body(position.paragraph));
            assert_eq!((snapshot.caret, snapshot.anchor, snapshot.version), (position.byte, None, version));
            assert_eq!(preview.page().unwrap().index, page);
            assert_eq!(preview.body_note_for_edit(kind).unwrap().unwrap().1, owner);
            assert!(!preview.has_unsaved_changes());
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
        command(next);
        let note_tab = state.active_document_tab().unwrap();
        command(MenuCommand::NewTab);
        let blank_tab = state.active_document_tab().unwrap();
        assert_ne!(blank_tab, note_tab);
        command(next);
        assert!(state.preview.borrow().file_path().is_none());
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().caret, 0);
        window_tabs_test::shortcut(state, hwnd, VK_TAB.0, true, true);
        assert_eq!(state.active_document_tab(), Some(note_tab));
        assert_eq!(unsafe { GetFocus() }, hwnd);
        {
            let preview = state.preview.borrow();
            let snapshot = preview.text_snapshot().unwrap();
            assert_eq!(preview.file_path(), Some(path.as_path()));
            assert_eq!(snapshot.paragraph, DocumentSourceLocation::Body(second.1.paragraph));
            assert_eq!((snapshot.caret, snapshot.version), (second.1.byte, version));
            assert_eq!(preview.page().unwrap().index, second.2);
            assert_eq!(preview.body_note_for_edit(kind).unwrap().unwrap().1, second.0);
        }
        window_tabs_test::shortcut(state, hwnd, VK_TAB.0, true, false);
        assert_eq!(state.active_document_tab(), Some(blank_tab));
        command(MenuCommand::CloseTab);
        assert_eq!(state.active_document_tab(), Some(note_tab));
    }
}

fn verify_note(window: &Window, extension: &str, bytes: &[u8], kind: BodyNoteKind) {
    let (edit, marker_prefix, expected_text, wrong_kind) = match kind {
        BodyNoteKind::Footnote => (MenuCommand::EditFootnote, "가😀", "각주😀끝", BodyNoteKind::Endnote),
        BodyNoteKind::Endnote => (MenuCommand::EditEndnote, "가😀나", "미주😀끝", BodyNoteKind::Footnote),
    };
    let hwnd = window.hwnd;
    let state = &window.state;
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join(format!("footnote.{extension}"));
    std::fs::write(&path, bytes).unwrap();
    state.open_document_path(hwnd, path.clone());
    unsafe {
        let _ = SetActiveWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
    let command = |command: MenuCommand| unsafe {
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None)
    };
    assert!(state.preview.borrow().body_note_for_edit(kind).unwrap().is_none());
    for _ in marker_prefix.chars() {
        window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, false);
    }
    let (version, owner, original) = state.preview.borrow().body_note_for_edit(kind).unwrap().unwrap();
    assert!(state.preview.borrow().body_note_for_edit(wrong_kind).unwrap().is_none());
    let position = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: marker_prefix.len() };
    assert_eq!(owner.anchor, position.paragraph);
    assert_eq!(owner.kind, kind);
    assert_eq!(original.trim_start(), expected_text);
    let replaced = original.replace('😀', "한🙂");

    for apply in [false, true] {
        DECISION.set(Some(apply));
        assert_ne!(unsafe { SetTimer(Some(hwnd), 0x351, 25, Some(drive_modal)) }, 0);
        command(edit);
        unsafe { let _ = KillTimer(Some(hwnd), 0x351); }
        assert_eq!(DECISION.take(), None);
        assert_eq!(OBSERVED.take().as_deref(), Some(original.as_str()));
        assert_eq!(unsafe { GetFocus() }, hwnd);
        let preview = state.preview.borrow();
        let snapshot = preview.text_snapshot().unwrap();
        assert_eq!(snapshot.paragraph, DocumentSourceLocation::Body(position.paragraph));
        assert_eq!((snapshot.caret, snapshot.anchor), (position.byte, None));
        assert_eq!(snapshot.version.revision, version.revision + u64::from(apply));
        let (_, current_owner, text) = preview.body_note_for_edit(kind).unwrap().unwrap();
        assert_eq!(current_owner, owner);
        assert_eq!(text, if apply { &replaced } else { &original }.as_str());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }

    state.preview.borrow_mut().save_file().unwrap();
    let mut editor = jueony_editor_native::open();
    let source = editor.open_document(bytes).unwrap();
    let owners = editor.body_notes(source, owner.anchor).unwrap();
    assert_eq!(owners.len(), 2);
    assert!(owners.contains(&owner));
    let sibling_owner = owners.iter().copied().find(|&address| address != owner).unwrap();
    let sibling = editor.body_note_text(source, sibling_owner).unwrap().to_owned();
    let saved = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(editor.body_notes(saved, owner.anchor).unwrap(), owners);
    assert_eq!(editor.body_note_text(saved, owner).unwrap(), replaced);
    assert_eq!(editor.body_note_text(saved, sibling_owner).unwrap(), sibling);
    assert_eq!(editor.body_note_return_position(saved, owner).unwrap(), position);
    assert_eq!(editor.paragraph(saved, owner.anchor).unwrap(), "가😀나다");

    command(MenuCommand::Undo);
    assert_eq!(unsafe { GetFocus() }, hwnd);
    state.preview.borrow_mut().save_file().unwrap();
    let restored = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(editor.body_note_text(restored, owner).unwrap(), original);
    assert_eq!(editor.body_note_text(restored, sibling_owner).unwrap(), sibling);
}

unsafe extern "system" fn drive_modal(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(apply) = DECISION.get() else { return };
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) {
        return;
    }
    let Ok(field) = (unsafe { GetDlgItem(Some(dialog), 610) }) else { return };
    let mut text = [0u16; 64];
    let len = unsafe { GetWindowTextW(field, &mut text) } as usize;
    let original = String::from_utf16_lossy(&text[..len]);
    let edited: Vec<_> = original.replace('😀', "한🙂").encode_utf16().chain([0]).collect();
    OBSERVED.set(Some(original));
    DECISION.set(None);
    let command = if apply { IDOK } else { IDCANCEL };
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        if apply {
            let _ = SetDlgItemTextW(dialog, 610, PCWSTR(edited.as_ptr()));
        }
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None);
    }
}

#[test]
fn n021_endnote_end_and_shift_home_edit_in_both_formats() {
    window_tabs_test::on_worker_desktop("n021_endnote_end_and_shift_home_edit_in_both_formats", || {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        for (ext, bytes) in [
            ("hwp", include_bytes!("../tests/fixtures/win32-body-endnote.hwp").as_slice()),
            ("hwpx", include_bytes!("../tests/fixtures/win32-body-endnote.hwpx").as_slice()),
        ] {
            let path = scratch.path().join(format!("original.{ext}"));
            std::fs::write(&path, bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            for _ in "가😀나".chars() {
                window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, false);
            }
            let tab = state.active_document_tab();
            let (version, address, original) = state.preview.borrow().body_note_for_edit(BodyNoteKind::Endnote).unwrap().unwrap();
            let source = editor.open_document(bytes).unwrap();
            let anchors = editor.body_notes(source, address.anchor).unwrap();
            let sibling = anchors.iter().copied().find(|&other| other != address).unwrap();
            let sibling_text = editor.body_note_text(source, sibling).unwrap().to_owned();
            let body = editor.paragraph(source, address.anchor).unwrap().to_owned();
            let position = editor.body_note_return_position(source, address).unwrap();
            let end = original.encode_utf16().count();
            let split = original.find('😀').unwrap() + '😀'.len_utf8();
            let prefix_units = original[..split].encode_utf16().count();
            assert!(prefix_units < end);
            let first = original.chars().next().unwrap();
            let expected = format!("{first}새{}", &original[split..]);
            for (start, shift_home, input, accept, changed, selection) in [
                (0, false, None, true, false, (end, end)),
                (prefix_units, true, None, false, false, (prefix_units, 0)),
                (prefix_units, true, Some((None, '새')), true, false, (prefix_units, 0)),
                (prefix_units, true, Some((Some(first), '새')), true, true, (prefix_units, 0)),
            ] {
                NOTE_KEY_TRIAL.set(Some((shift_home, input)));
                NOTE_HOME_FOCUSED.set(false);
                assert_eq!(exercise_story_modal_selection(&window, MenuCommand::EditEndnote, Some((start, start)), accept), selection);
                assert!(NOTE_HOME_FOCUSED.get());
                assert_eq!(unsafe { GetFocus() }, hwnd);
                assert_eq!(state.active_document_tab(), tab);
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                assert_eq!(snapshot.paragraph, DocumentSourceLocation::Body(position.paragraph));
                assert_eq!((snapshot.caret, snapshot.anchor), (position.byte, None));
                let (current, owner, text) = preview.body_note_for_edit(BodyNoteKind::Endnote).unwrap().unwrap();
                assert_eq!(current.revision, version.revision + u64::from(changed));
                assert_eq!(owner, address);
                assert_eq!(text, if changed { &expected } else { &original }.as_str());
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            }
            let output = scratch.path().join(format!("edited.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            assert_eq!(editor.body_note_text(saved, address).unwrap(), expected);
            assert_eq!(editor.body_note_text(saved, sibling).unwrap(), sibling_text);
            assert_eq!(editor.paragraph(saved, address.anchor).unwrap(), body);
            assert_eq!(editor.body_note_return_position(saved, address).unwrap(), position);
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
            let (undone, owner, text) = state.preview.borrow().body_note_for_edit(BodyNoteKind::Endnote).unwrap().unwrap();
            assert_eq!((owner, text), (address, original));
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().version, undone);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            println!("{ext}: End ACP {end}; Shift+Home {prefix_units} → 0; WM_CHAR, same-format reopen and one Undo");
        }
    });
}

const FOOTNOTE_RESTART_ROOT: &str = "JUEONY_G032_SYNTHETIC_ROOT";
const FOOTNOTE_RESTART_TEST: &str = "window::window_footnote_test::footnote_view_restart_probe";

thread_local! {
    static STORY_SELECTION_APPLY: Cell<bool> = const { Cell::new(false) };
    static TRACKED_REPLACEMENT: RefCell<Option<String>> = const { RefCell::new(None) };
    static NOTE_EXACT_REVERSE: Cell<bool> = const { Cell::new(false) };
    static STORY_PARAGRAPH_LINES: Cell<Option<u8>> = const { Cell::new(None) };
    static SWITCH_TAB_DURING_NOTE_VIEW: Cell<bool> = const { Cell::new(false) };
    static NOTE_RANGE_INPUT: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
    static NOTE_KEY_TRIAL: Cell<Option<(bool, Option<(Option<char>, char)>)>> = const { Cell::new(None) };
    static NOTE_HOME: Cell<bool> = const { Cell::new(false) };
    static NOTE_HOME_FOCUSED: Cell<bool> = const { Cell::new(false) };
    static NOTE_RANGE_OBSERVED: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
}

unsafe extern "system" fn drive_note_selection(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::Controls::{EM_GETSEL, EM_POSFROMCHAR, EM_SETSEL};
    use windows::Win32::UI::WindowsAndMessaging::GetCaretPos;
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return; }
    // The separate story box, or the box laid over a one-line header's band on the page (12-06).
    let Ok(field) = (unsafe { GetDlgItem(Some(dialog), 610) })
        .or_else(|_| unsafe { GetDlgItem(Some(dialog), crate::inplace_editor::EDIT.into()) }) else { return };
    unsafe { let _ = KillTimer(Some(owner), timer); }
    if let Some(text) = TRACKED_REPLACEMENT.take() {
        use windows::Win32::UI::WindowsAndMessaging::SetWindowTextW;
        let wide: Vec<_> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(field, PCWSTR(wide.as_ptr())) };
    }
    if let Some((anchor, focus)) = NOTE_RANGE_INPUT.take() {
        unsafe {
            let _ = SetFocus(Some(field));
            if anchor > focus && NOTE_EXACT_REVERSE.replace(false) {
                crate::story_dialog::restore_reverse_directed_selection(field, anchor, focus);
            } else if anchor > focus {
                use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState, VK_SHIFT};
                SendMessageW(field, EM_SETSEL, Some(WPARAM(anchor)), Some(LPARAM(anchor as isize)));
                let mut saved = [0; 256];
                if GetKeyboardState(&mut saved).is_ok() {
                    let mut shift = saved;
                    shift[VK_SHIFT.0 as usize] = 0x80;
                    if SetKeyboardState(&shift).is_ok() {
                        for _ in 0..2 {
                            SendMessageW(field, WM_KEYDOWN, Some(WPARAM(VK_LEFT.0.into())), Some(LPARAM(1)));
                        }
                        let _ = SetKeyboardState(&saved);
                    }
                }
            } else {
                SendMessageW(field, EM_SETSEL, Some(WPARAM(anchor)), Some(LPARAM(focus as isize)));
            }
        }
    }
    if NOTE_HOME.take() {
        use windows::Win32::UI::Input::KeyboardAndMouse::VK_HOME;
        NOTE_HOME_FOCUSED.set(unsafe { GetFocus() } == field);
        unsafe { SendMessageW(field, WM_KEYDOWN, Some(WPARAM(VK_HOME.0.into())), Some(LPARAM(1))); }
    }
    let key_trial = NOTE_KEY_TRIAL.take();
    if let Some((shift_home, _)) = key_trial {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState, VK_END, VK_HOME, VK_SHIFT};
        NOTE_HOME_FOCUSED.set(unsafe { GetFocus() } == field);
        let mut saved = [0; 256];
        if unsafe { GetKeyboardState(&mut saved) }.is_ok() {
            let mut modifiers = saved;
            modifiers[VK_SHIFT.0 as usize] = if shift_home { 0x80 } else { 0 };
            if unsafe { SetKeyboardState(&modifiers) }.is_ok() {
                let key = if shift_home { VK_HOME } else { VK_END };
                unsafe {
                    SendMessageW(field, WM_KEYDOWN, Some(WPARAM(key.0.into())), Some(LPARAM(1)));
                    let _ = SetKeyboardState(&saved);
                }
            }
        }
    }
    let mut start = 0u32;
    let mut end = 0u32;
    unsafe {
        SendMessageW(field, EM_GETSEL, Some(WPARAM((&mut start as *mut u32) as usize)),
            Some(LPARAM((&mut end as *mut u32) as isize)));
    }
    let mut caret = POINT::default();
    let start_x = unsafe { SendMessageW(field, EM_POSFROMCHAR, Some(WPARAM(start as usize)), None) }.0 as i16;
    let has_caret = unsafe { GetCaretPos(&mut caret) }.is_ok();
    if let Some(position) = STORY_CARET_RECT_EXPECTED.take() {
        use windows::Win32::UI::WindowsAndMessaging::{GUITHREADINFO, GetGUIThreadInfo, GetWindowThreadProcessId};
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default()
        };
        let coordinates = unsafe { SendMessageW(field, EM_POSFROMCHAR, Some(WPARAM(position)), None) }.0;
        let thread = unsafe { GetWindowThreadProcessId(field, None) };
        let valid = coordinates != -1 && thread != 0 && unsafe { GetGUIThreadInfo(thread, &mut info) }.is_ok()
            && info.hwndCaret == field && info.rcCaret.right > info.rcCaret.left
            && info.rcCaret.bottom > info.rcCaret.top
            && (info.rcCaret.left - i32::from(coordinates as i16)).abs() <= 1
            && (info.rcCaret.top - i32::from((coordinates >> 16) as i16)).abs() <= 1;
        STORY_CARET_RECT_MATCHED.set(valid);
    }
    let reverse = start != end && has_caret && i32::from(start_x) == caret.x;
    let directed = if let Some(lines) = STORY_PARAGRAPH_LINES.get() {
        let style = unsafe { GetWindowLongPtrW(field, windows::Win32::UI::WindowsAndMessaging::GWL_STYLE) };
        let read_only = windows::Win32::UI::WindowsAndMessaging::ES_READONLY as isize;
        if style & read_only == read_only {
            crate::story_dialog::paragraph_selection_direction(field, start as usize, end as usize, lines)
        } else {
            None
        }
    } else {
        Some(if reverse { (end as usize, start as usize) } else { (start as usize, end as usize) })
    };
    NOTE_RANGE_OBSERVED.set(directed);
    if let Some((true, Some((prefix, replacement)))) = key_trial {
        use windows::Win32::UI::WindowsAndMessaging::WM_CHAR;
        for character in prefix.into_iter().chain([replacement]) {
            unsafe { SendMessageW(field, WM_CHAR, Some(WPARAM(character as usize)), Some(LPARAM(1))); }
        }
    }
    let decision = if STORY_SELECTION_APPLY.replace(false) { IDOK } else { IDCANCEL };
    if SWITCH_TAB_DURING_NOTE_VIEW.replace(false) {
        let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
        if let Some(state) = state {
            state.change_tab_during_test_prompt(owner);
        }
    }
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(decision.0 as usize)), None); }
}

fn footnote_view_enter(window: &Window) {
    let state = &window.state;
    let hwnd = window.hwnd;
    unsafe {
        let _ = SetActiveWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
    if state.preview.borrow().body_note_for_edit(BodyNoteKind::Footnote).unwrap().is_none() {
        for _ in 0..2 {
            window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, false);
        }
    }
    assert!(state.preview.borrow().body_note_for_edit(BodyNoteKind::Footnote).unwrap().is_some());
}

fn exercise_note_selection(window: &Window, input: Option<(usize, usize)>) -> (usize, usize) {
    exercise_story_modal_selection(window, MenuCommand::EditFootnote, input, false)
}

pub(super) fn exercise_story_modal_selection(
    window: &Window, command: MenuCommand, input: Option<(usize, usize)>, accept: bool,
) -> (usize, usize) {
    drive_story_modal_selection(window, input, accept, || {
        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None) };
    })
}

pub(super) fn drive_edited_story_selection(
    window: &Window, replacement: &str, range: (usize, usize), open: impl FnOnce(),
) -> (usize, usize) {
    TRACKED_REPLACEMENT.replace(Some(replacement.to_owned()));
    let observed = drive_story_modal_selection(window, Some(range), true, open);
    assert!(TRACKED_REPLACEMENT.take().is_none());
    observed
}

pub(super) fn drive_story_modal_selection(
    window: &Window, input: Option<(usize, usize)>, accept: bool, open: impl FnOnce(),
) -> (usize, usize) {
    STORY_SELECTION_APPLY.set(accept);
    let hwnd = window.hwnd;
    NOTE_RANGE_INPUT.set(input);
    NOTE_RANGE_OBSERVED.set(None);
    assert_ne!(unsafe { SetTimer(Some(hwnd), 0x352, 40, Some(drive_note_selection)) }, 0);
    open();
    let _ = unsafe { KillTimer(Some(hwnd), 0x352) };
    NOTE_RANGE_OBSERVED.take().unwrap()
}

thread_local! {
    static STORY_CARET_RECT_EXPECTED: Cell<Option<usize>> = const { Cell::new(None) };
    static STORY_CARET_RECT_MATCHED: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn check_restored_story_caret_rect(window: &Window, position: usize, open: impl FnOnce()) {
    STORY_CARET_RECT_EXPECTED.set(Some(position));
    STORY_CARET_RECT_MATCHED.set(false);
    assert_eq!(drive_story_modal_selection(window, None, false, open), (position, position));
    assert!(STORY_CARET_RECT_MATCHED.take(), "the restored EDIT caret must have a matching Win32 rectangle");
}

#[test]
fn footnote_view_win32_preserves_directed_selection_and_caret_after_restart() {
    window_tabs_test::on_worker_desktop("footnote_view_win32_preserves_directed_selection_and_caret_after_restart", || {
        use jueony_editor_native::{DocumentFormat, ReplaceText, TextRange};
        use jueony_editor_native::note_editing::ReplaceBodyNoteText;
        use jueony_editor_native::workspaces::WorkspaceCommand;

        let root = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(root.path(), ProfileArea::ViewPreferences).unwrap();
        let workspaces = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        WorkspaceStore::open(&workspaces).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "각주 보기 검사" }).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        state.enable_document_tabs(window.hwnd).unwrap();
        state.load_view_profile(profile);
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let body = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "가😀나다",
        }).unwrap();
        let marker = TextPosition { paragraph, byte: "가😀".len() };
        let note = editor.add_body_note(body, marker, BodyNoteKind::Footnote).unwrap();
        let end = editor.body_note_text(note.version, note.address).unwrap().len();
        let edit = editor.replace_body_note_text(ReplaceBodyNoteText {
            version: note.version, address: note.address, bytes: end..end, replacement: "각😀끝",
        }).unwrap();
        for (extension, format, range) in [
            ("hwp", DocumentFormat::Hwp, (5, 2)),
            ("hwpx", DocumentFormat::Hwpx, (5, 5)),
        ] {
            let path = root.path().join(format!("note.{extension}"));
            let bytes = editor.encode_document(edit.version, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            if extension == "hwp" {
                state.open_document_path(window.hwnd, path.clone());
            } else {
                assert!(state.create_document_tab(window.hwnd, Some(path.clone())));
            }
            footnote_view_enter(&window);
            let before = state.preview.borrow().text_snapshot().unwrap().version;
            let active = state.active_document_tab();
            for confirm in [false, true] {
                assert_eq!(exercise_story_modal_selection(&window, MenuCommand::EditFootnote, Some((5, 5)), true), (5, 5));
                NOTE_HOME.set(true);
                NOTE_HOME_FOCUSED.set(false);
                assert_eq!(
                    exercise_story_modal_selection(&window, MenuCommand::EditFootnote, Some((5, 5)), confirm),
                    (0, 0),
                );
                assert!(NOTE_HOME_FOCUSED.get());
                assert_eq!(unsafe { GetFocus() }, window.hwnd);
                assert_eq!(state.active_document_tab(), active);
                let after = state.preview.borrow().text_snapshot()
                    .map(|snapshot| (snapshot.version, snapshot.caret, snapshot.anchor)).unwrap();
                assert_eq!(after, (before, marker.byte, None));
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                assert_eq!(exercise_note_selection(&window, None), (0, 0));
            }
            println!("{extension}: footnote EDIT Home moved ACP 5 to 0; cancel/confirm preserved the body and original");
            assert_eq!(exercise_note_selection(&window, Some(range)), range);
            let preview = state.preview.borrow();
            let after = preview.text_snapshot().unwrap();
            assert_eq!((after.version, after.caret, after.anchor), (before, marker.byte, None));
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
        window_tabs_test::shortcut(state, window.hwnd, VK_TAB.0, true, true);
        assert_eq!(exercise_note_selection(&window, None), (5, 2));
        unsafe { SendMessageW(window.hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(window.hwnd)).as_bool() });
        drop(window);

        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", FOOTNOTE_RESTART_TEST, "--nocapture"])
            .env(FOOTNOTE_RESTART_ROOT, root.path())
            .output().unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        assert!(result.status.success() && stdout.contains("1 passed"),
            "{stdout} {}", String::from_utf8_lossy(&result.stderr));
    });
}

#[test]
fn footnote_view_restart_probe() {
    if std::env::var_os(FOOTNOTE_RESTART_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(FOOTNOTE_RESTART_TEST, || {
        let root = PathBuf::from(std::env::var_os(FOOTNOTE_RESTART_ROOT).unwrap());
        let profile = ProfileDirectory::from_local_app_data(&root, ProfileArea::ViewPreferences).unwrap();
        let window = Window::create().unwrap();
        window.state.load_view_profile(profile);
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
        for (extension, range) in [("hwp", (5, 2)), ("hwpx", (5, 5))] {
            let path = root.join(format!("note.{extension}"));
            window.state.open_document_path(window.hwnd, path);
            footnote_view_enter(&window);
            assert_eq!(exercise_note_selection(&window, None), range);
        }
    });
}

const ENDNOTE_RESTART_ROOT: &str = "JUEONY_N016_SYNTHETIC_ROOT";

const G099_SAVED_HEADER_ROOT: &str = "JUEONY_G099_SAVED_HEADER_ROOT";
const G099_SAVED_HEADER_PREFIX: &str = "jueony-g099-saved-header-";
const G099_SAVED_HEADER_PROBE: &str = "window::window_footnote_test::g099_saved_header_restart_probe";

#[test]
fn g099_direct_header_selection_restarts_after_document_save_in_both_formats() {
    window_tabs_test::on_worker_desktop(
        "g099_direct_header_selection_restarts_after_document_save_in_both_formats",
        || {
            let root = tempfile::Builder::new().prefix(G099_SAVED_HEADER_PREFIX).tempdir().unwrap();
            exercise_g099_saved_header(root.path(), false);
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", G099_SAVED_HEADER_PROBE, "--nocapture"])
                .env(G099_SAVED_HEADER_ROOT, root.path())
                .output().unwrap();
            let stdout = String::from_utf8_lossy(&child.stdout);
            let stderr = String::from_utf8_lossy(&child.stderr);
            assert!(child.status.success() && stdout.contains("1 passed")
                && stderr.contains("hwp: stale header selection rejected")
                && stderr.contains("hwpx: stale header selection rejected")
                && stderr.contains("hwp: saved header selection restored")
                && stderr.contains("hwpx: saved header selection restored"), "{stdout} {stderr}");
        },
    );
}

#[test]
fn g099_saved_header_restart_probe() {
    if std::env::var_os(G099_SAVED_HEADER_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(G099_SAVED_HEADER_PROBE, || {
        let root = PathBuf::from(std::env::var_os(G099_SAVED_HEADER_ROOT).unwrap()).canonicalize().unwrap();
        assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
        assert!(root.file_name().unwrap().to_string_lossy().starts_with(G099_SAVED_HEADER_PREFIX));
        exercise_g099_saved_header(&root, true);
    });
}

fn exercise_g099_saved_header(root: &std::path::Path, restarted: bool) {
    use jueony_editor_native::{DocumentFormat, open, workspaces::WorkspaceCommand};

    const SAVED_HEADER: &str = "나😀라";
    let kind = HeaderFooterKind::Header;
    let menu = MenuCommand::EditHeader;
    let range = (3, 1);
    let body_return = FOOTNOTE_SECOND;
    let body_start = TextPosition { byte: 0, ..body_return };

    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    if !restarted {
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "저장한 머리말 선택" }).unwrap();
    }
    let window = Window::create().unwrap();
    let (state, hwnd) = (&window.state, window.hwnd);
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile.clone());
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }

    let mut reader = open();
    let mut restore = Vec::new();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let original_path = root.join(format!("original.{ext}"));
        let path = root.join(format!("saved.{ext}"));
        if !restarted {
            let original = g099_story_fixture(format);
            std::fs::write(&original_path, &original).unwrap();
            std::fs::write(&path, &original).unwrap();
        }
        let original = std::fs::read(&original_path).unwrap();
        let original_version = reader.open_document(&original).unwrap();
        let original_owner = reader.page_header_footer(original_version, 0, kind).unwrap().unwrap();
        assert_eq!(reader.header_footer_text(original_version, original_owner).unwrap(), G099_TEXT);

        let open_copy = || {
            state.open_document_path(hwnd, path.clone());
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
        };
        let header = || state.preview.borrow().header_footer_for_edit(kind).unwrap().unwrap();
        let close_tab = || unsafe {
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::CloseTab as usize)), None);
        };
        open_copy();
        if !restarted {
            let (_, owner, text) = header();
            assert_eq!((owner, text.as_str()), (original_owner, G099_TEXT));
            assert_eq!(exercise_story_modal_selection(&window, menu, Some((1, 3)), true), (1, 3));
            let _ = state.restored_story_selection(original_owner).expect("selection for original bytes");

            let observed = drive_edited_story_selection(&window, SAVED_HEADER, (0, 0), || {
                unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None); }
            });
            assert_eq!(observed, (0, 0));
            assert!(state.preview.borrow().has_unsaved_changes());
            assert_eq!(std::fs::read(&path).unwrap(), original);
            assert!(state.save_file(hwnd, false));
            assert!(state.restored_story_selection(original_owner).is_none());
        }

        let saved = std::fs::read(&path).unwrap();
        assert_ne!(saved, original);
        let saved_version = reader.open_document(&saved).unwrap();
        let saved_owner = reader.page_header_footer(saved_version, 0, kind).unwrap().unwrap();
        assert_eq!(saved_owner, original_owner);
        assert_eq!(reader.header_footer_text(saved_version, saved_owner).unwrap(), SAVED_HEADER);
        assert_eq!(reader.header_footer_bold(saved_version, saved_owner), Ok(false));
        for paragraph in [Paragraph { index: 0, ..body_return.paragraph }, body_return.paragraph] {
            assert_eq!(reader.paragraph(saved_version, paragraph), reader.paragraph(original_version, paragraph));
        }
        let (_, owner, text) = header();
        assert_eq!((owner, text.as_str()), (saved_owner, SAVED_HEADER));
        assert!(!state.preview.borrow().has_unsaved_changes());

        if restarted {
            state.preview.borrow_mut().return_from_story(body_start);
            assert_eq!(exercise_story_modal_selection(&window, menu, None, false), range);
        } else {
            state.preview.borrow_mut().return_from_story(body_return);
            NOTE_EXACT_REVERSE.set(true);
            assert_eq!(exercise_story_modal_selection(&window, menu, Some(range), true), range);
            assert!(!NOTE_EXACT_REVERSE.replace(false));
        }
        let selection = state.restored_story_selection(saved_owner).expect("selection for saved bytes");
        assert_eq!((selection.owner, selection.anchor, selection.focus, selection.body_return),
            (saved_owner, "나😀".len(), "나".len(), body_return));
        assert_eq!(state.preview.borrow().body_insertion().unwrap().1, body_return);
        assert_eq!(std::fs::read(&path).unwrap(), saved);
        close_tab();

        if restarted {
            let bold_version = reader.bold_header_footer(saved_version, saved_owner).unwrap();
            let changed = reader.encode_document(bold_version, format).unwrap();
            assert_ne!(changed, saved);
            std::fs::write(&path, &changed).unwrap();
            let reopened = reader.open_document(&std::fs::read(&path).unwrap()).unwrap();
            let reopened_owner = reader.page_header_footer(reopened, 0, kind).unwrap().unwrap();
            assert_eq!(reopened_owner, saved_owner);
            assert_eq!(reader.header_footer_text(reopened, reopened_owner).unwrap(), SAVED_HEADER);
            assert_eq!(reader.header_footer_bold(reopened, reopened_owner), Ok(true));
            open_copy();
            let (_, owner, text) = header();
            assert_eq!((owner, text.as_str()), (saved_owner, SAVED_HEADER));
            state.preview.borrow_mut().return_from_story(body_start);
            assert!(state.restored_story_selection(saved_owner).is_none());
            assert_eq!(exercise_story_modal_selection(&window, menu, None, false), (0, 0));
            assert_eq!(state.preview.borrow().body_insertion().unwrap().1, body_start);
            assert_eq!(std::fs::read(&path).unwrap(), changed);
            close_tab();
            eprintln!("{ext}: stale header selection rejected");
            restore.push((path.clone(), saved, selection));
        }
        assert_eq!(std::fs::read(&original_path).unwrap(), original);
    }
    if restarted {
        // Tear down the first window without posting WM_QUIT on this test thread.
        drop(window);
        assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
        let fresh = Window::create().unwrap();
        let (state, hwnd) = (&fresh.state, fresh.hwnd);
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        for (path, saved, selection) in restore {
            std::fs::write(&path, &saved).unwrap();
            state.open_document_path(hwnd, path.clone());
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            let (_, owner, text) = state.preview.borrow().header_footer_for_edit(kind).unwrap().unwrap();
            assert_eq!((owner, text.as_str()), (selection.owner, SAVED_HEADER));
            state.preview.borrow_mut().return_from_story(body_start);
            assert_eq!(state.restored_story_selection(owner), Some(selection));
            assert_eq!(exercise_story_modal_selection(&fresh, menu, None, false), range);
            assert_eq!(state.preview.borrow().body_insertion().unwrap().1, body_return);
            assert!(!state.preview.borrow().has_unsaved_changes());
            assert_eq!(std::fs::read(&path).unwrap(), saved);
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::CloseTab as usize)), None); }
            eprintln!("{}: saved header selection restored", path.extension().unwrap().to_string_lossy());
        }
        unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    } else {
        unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    }
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}

const G099_TWO_PARAGRAPH_ROOT: &str = "JUEONY_G099_TWO_PARAGRAPH_ROOT";
const G099_TWO_PARAGRAPH_PREFIX: &str = "jueony-g099-two-paragraph-";
const G099_TWO_PARAGRAPH_PROBE: &str =
    "window::window_footnote_test::g099_two_paragraph_header_footer_restart_probe";

#[test]
#[ignore = "run with both synthetic G099 fixtures exported by the wrapper exact"]
fn g099_direct_two_paragraph_header_footer_view_restarts_in_both_formats() {
    window_tabs_test::on_ignored_worker_desktop(
        "g099_direct_two_paragraph_header_footer_view_restarts_in_both_formats",
        || {
            let fixtures = PathBuf::from(std::env::var_os("JUEONY_G099_TWO_PARAGRAPH_FIXTURES")
                .expect("directory exported by g099_direct_two_paragraph_header_footer_fixture_for_win32"));
            let root = tempfile::Builder::new().prefix(G099_TWO_PARAGRAPH_PREFIX).tempdir().unwrap();
            let originals = ["hwp", "hwpx"].map(|ext| {
                let name = format!("direct-two-stories.{ext}");
                let bytes = std::fs::read(fixtures.join(&name)).unwrap();
                let path = root.path().join(name);
                std::fs::write(&path, &bytes).unwrap();
                (path, bytes)
            });
            exercise_g099_two_paragraph_header_footer(root.path(), false);
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", G099_TWO_PARAGRAPH_PROBE, "--nocapture"])
                .env(G099_TWO_PARAGRAPH_ROOT, root.path())
                .output().unwrap();
            let stdout = String::from_utf8_lossy(&child.stdout);
            let stderr = String::from_utf8_lossy(&child.stderr);
            assert!(child.status.success() && stdout.contains("1 passed")
                && stderr.contains("hwp: both direct two-paragraph roles restored")
                && stderr.contains("hwpx: both direct two-paragraph roles restored"), "{stdout} {stderr}");
            for (path, bytes) in originals {
                assert_eq!(std::fs::read(path).unwrap(), bytes);
            }
        },
    );
}

#[test]
fn g099_two_paragraph_header_footer_restart_probe() {
    if std::env::var_os(G099_TWO_PARAGRAPH_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(G099_TWO_PARAGRAPH_PROBE, || {
        let root = PathBuf::from(std::env::var_os(G099_TWO_PARAGRAPH_ROOT).unwrap()).canonicalize().unwrap();
        assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
        assert!(root.file_name().unwrap().to_string_lossy().starts_with(G099_TWO_PARAGRAPH_PREFIX));
        exercise_g099_two_paragraph_header_footer(&root, true);
    });
}

fn exercise_g099_two_paragraph_header_footer(root: &std::path::Path, restarted: bool) {
    use jueony_editor_native::workspaces::WorkspaceCommand;

    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    if !restarted {
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "직속 두 문단 보기" }).unwrap();
    }
    let window = Window::create().unwrap();
    let (state, hwnd) = (&window.state, window.hwnd);
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
    for ext in ["hwp", "hwpx"] {
        let path = root.join(format!("direct-two-stories.{ext}"));
        let bytes = std::fs::read(&path).unwrap();
        let open = || {
            state.open_document_path(hwnd, path.clone());
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
        };
        let close = || unsafe {
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::CloseTab as usize)), None);
        };
        open();
        let snapshot = || {
            let preview = state.preview.borrow();
            let (version, page) = preview.page_with_version().unwrap();
            assert_eq!(page.index, 0);
            assert!(!preview.has_unsaved_changes());
            (version, page.clone(), preview.body_insertion().unwrap().1)
        };
        let baseline = snapshot();
        let header = MenuCommand::EditHeader;
        let footer = MenuCommand::EditFooter;
        let show = |menu, input, confirm| {
            STORY_PARAGRAPH_LINES.set(Some(2));
            NOTE_EXACT_REVERSE.set(input == Some((9, 1)));
            let range = exercise_story_modal_selection(&window, menu, input, confirm);
            STORY_PARAGRAPH_LINES.set(None);
            assert!(!NOTE_EXACT_REVERSE.replace(false));
            assert_eq!(unsafe { GetFocus() }, hwnd);
            assert_eq!(snapshot(), baseline);
            range
        };
        for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
            let (_, page, address, text, _) = state.preview.borrow().two_paragraph_header_footer(kind).unwrap();
            assert_eq!((page, address.kind, text.as_str()), (0, kind, "가🙂다\r\n라😀끝"));
        }
        if restarted {
            assert_eq!(show(header, None, false), (9, 1));
            assert_eq!(show(footer, None, false), (1, 3));
        } else {
            assert_eq!(show(header, Some((9, 1)), true), (9, 1));
            assert_eq!(show(footer, None, false), (0, 0), "equal-text footer must not read the header's record");
            assert_eq!(show(footer, Some((1, 3)), true), (1, 3));
            assert_eq!(show(header, Some((0, 1)), false), (0, 1));
        }
        unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
        assert_eq!(snapshot(), baseline);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        close();
        if restarted {
            // Keep the old file alive so a new file containing identical bytes
            // cannot receive its physical source generation.
            let held = path.with_extension(format!("{ext}.original"));
            std::fs::rename(&path, &held).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            open();
            for menu in [header, footer] {
                STORY_PARAGRAPH_LINES.set(Some(2));
                assert_eq!(exercise_story_modal_selection(&window, menu, None, false), (0, 0));
                STORY_PARAGRAPH_LINES.set(None);
            }
            close();
            let replaced = path.with_extension(format!("{ext}.replacement"));
            std::fs::rename(&path, replaced).unwrap();
            std::fs::rename(held, &path).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            eprintln!("{ext}: both direct two-paragraph roles restored");
        }
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}

const G099_INHERITED_ROOT: &str = "JUEONY_G099_INHERITED_HEADER_ROOT";
const G099_INHERITED_PREFIX: &str = "jueony-g099-inherited-header-";
const G099_INHERITED_PROBE: &str = "window::window_footnote_test::g099_inherited_header_restart_probe";

#[test]
fn g099_inherited_header_restores_only_on_saved_page_in_both_formats() {
    window_tabs_test::on_worker_desktop(
        "g099_inherited_header_restores_only_on_saved_page_in_both_formats",
        || {
            let root = tempfile::Builder::new().prefix(G099_INHERITED_PREFIX).tempdir().unwrap();
            exercise_g099_inherited_header(root.path(), false);
            let originals = ["hwp", "hwpx"].map(|ext| {
                let path = root.path().join(format!("inherited.{ext}"));
                let bytes = std::fs::read(&path).unwrap();
                (path, bytes)
            });
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", G099_INHERITED_PROBE, "--nocapture"])
                .env(G099_INHERITED_ROOT, root.path())
                .output().unwrap();
            let stdout = String::from_utf8_lossy(&child.stdout);
            let stderr = String::from_utf8_lossy(&child.stderr);
            assert!(child.status.success() && stdout.contains("1 passed")
                && stderr.contains("hwp: direct rejected, inherited restored")
                && stderr.contains("hwpx: direct rejected, inherited restored"), "{stdout} {stderr}");
            for (path, bytes) in originals {
                assert_eq!(std::fs::read(path).unwrap(), bytes);
            }
        },
    );
}

#[test]
fn g099_inherited_header_restart_probe() {
    if std::env::var_os(G099_INHERITED_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(G099_INHERITED_PROBE, || {
        let root = PathBuf::from(std::env::var_os(G099_INHERITED_ROOT).unwrap()).canonicalize().unwrap();
        assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
        assert!(root.file_name().unwrap().to_string_lossy().starts_with(G099_INHERITED_PREFIX));
        exercise_g099_inherited_header(&root, true);
    });
}

fn exercise_g099_inherited_header(root: &std::path::Path, restarted: bool) {
    use jueony_editor_native::{DocumentFormat, open, workspaces::WorkspaceCommand};

    let kind = HeaderFooterKind::Header;
    let direct = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let inherited_start = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
    let body_return = TextPosition { byte: "둘".len(), ..inherited_start };
    let range = (3, 1);
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    let mut inspector = open();
    if !restarted {
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "상속 머리말 선택" }).unwrap();
        let fixture = include_bytes!("../tests/fixtures/inherited-story.hwpx");
        let version = inspector.open_document(fixture).unwrap();
        let hwp = inspector.encode_document(version, DocumentFormat::Hwp).unwrap();
        std::fs::write(root.join("inherited.hwp"), hwp).unwrap();
        std::fs::write(root.join("inherited.hwpx"), fixture).unwrap();
    }
    let window = Window::create().unwrap();
    let (state, hwnd) = (&window.state, window.hwnd);
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }

    for ext in ["hwp", "hwpx"] {
        let path = root.join(format!("inherited.{ext}"));
        let bytes = std::fs::read(&path).unwrap();
        let version = inspector.open_document(&bytes).unwrap();
        let owner = inspector.page_header_footer(version, 0, kind).unwrap().expect("direct header");
        assert_eq!(owner.anchor.section, 0);
        assert!(inspector.header_footers(version, 0).unwrap().contains(&owner));
        assert!(inspector.header_footers(version, 1).unwrap().is_empty());
        assert_eq!(inspector.page_header_footer(version, 1, kind).unwrap(), Some(owner));
        assert_eq!(inspector.header_footer_text(version, owner).unwrap(), G099_TEXT);
        assert_eq!(inspector.paragraph(version, inherited_start.paragraph), Ok("둘째 구역 본문"));
        // The direct declaration lives in this paragraph. Its controls are
        // outside the body geometry port; opening its header is page-scoped.
        assert_eq!(owner.anchor, direct.paragraph, "{ext}: direct header owner");
        assert!(matches!(inspector.caret_rect(version, direct), Err(DocumentError::Unsupported)),
            "{ext}: page 0 direct host ({direct:?}) body geometry guard");
        for position in [inherited_start, body_return] {
            let rect = inspector.caret_rect(version, position).unwrap_or_else(|error| {
                panic!("{ext}: page 1 body caret at {position:?}: {error:?}")
            });
            assert_eq!(rect.page_index, 1, "{ext}: inherited body caret at {position:?}");
        }

        state.open_document_path(hwnd, path.clone());
        unsafe {
            let _ = SetActiveWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
        }
        let before = state.preview.borrow().page_with_version().unwrap().0;
        let show_page = |page| {
            let displayed = state.preview.borrow().page().unwrap().index;
            if displayed != page {
                let direction = if displayed < page { PageDirection::Next } else { PageDirection::Previous };
                state.navigate_document_page(hwnd, direction);
            }
            let preview = state.preview.borrow();
            let displayed = preview.page().unwrap();
            assert_eq!(displayed.index, page, "{ext}: displayed page");
            let painted_text: String = displayed.text.iter().map(|run| run.text.as_str()).collect();
            assert!(painted_text.contains(G099_TEXT), "{ext}: page {page} header projection");
            let (current, address, text) = preview.header_footer_for_edit(kind).unwrap().unwrap();
            assert_eq!((current, address, text.as_str()), (before, owner, G099_TEXT));
        };
        let command = MenuCommand::EditHeader;
        if restarted {
            show_page(0);
            state.preview.borrow_mut().return_from_story(direct);
            assert_eq!(state.preview.borrow().body_insertion().unwrap(), (before, direct));
            assert!(state.restored_story_selection(owner).is_none());
            assert_eq!(exercise_story_modal_selection(&window, command, None, false), (0, 0));
            assert_eq!(state.preview.borrow().body_insertion().unwrap(), (before, direct));
            show_page(1);
            state.preview.borrow_mut().return_from_story(inherited_start);
            assert_eq!(state.preview.borrow().body_insertion().unwrap(), (before, inherited_start));
        } else {
            show_page(1);
            super::window_inherited_story_test::click_story_body(
                &window, &inspector, version, body_return.paragraph.section, body_return.byte,
            );
            assert_eq!(state.preview.borrow().body_insertion().unwrap(), (before, body_return));
            assert!(state.restored_story_selection(owner).is_none());
            NOTE_EXACT_REVERSE.set(true);
            assert_eq!(exercise_story_modal_selection(&window, command, Some(range), true), range);
            assert!(!NOTE_EXACT_REVERSE.replace(false));
        }
        let saved = state.restored_story_selection(owner).expect("selection for inherited page");
        assert_eq!((saved.page, saved.owner, saved.anchor, saved.focus, saved.body_return),
            (1, owner, "가😀".len(), "가".len(), body_return));
        if restarted {
            assert_eq!(exercise_story_modal_selection(&window, command, None, false), range);
        }
        let preview = state.preview.borrow();
        assert_eq!(preview.body_insertion().unwrap(), (before, body_return));
        assert_eq!(preview.page().unwrap().index, 1);
        assert!(!preview.has_unsaved_changes());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        drop(preview);
        unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::CloseTab as usize)), None); }
        if restarted {
            eprintln!("{ext}: direct rejected, inherited restored");
        }
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}

const G099_ROOT: &str = "JUEONY_G099_STORY_BOUNDARY_ROOT";
const G099_PREFIX: &str = "jueony-g099-story-";
const G099_PROBE: &str = "window::window_footnote_test::g099_story_boundary_restart_probe";
const G099_TEXT: &str = "가😀다";

#[test]
fn g099_story_boundary_rejects_same_text_foreign_workspace_and_formatting_change() {
    window_tabs_test::on_worker_desktop(
        "g099_story_boundary_rejects_same_text_foreign_workspace_and_formatting_change",
        || {
            let scratch = tempfile::Builder::new().prefix(G099_PREFIX).tempdir().unwrap();
            exercise_g099_story_boundary(scratch.path(), false);
            let result = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", G099_PROBE, "--nocapture"])
                .env(G099_ROOT, scratch.path()).output().unwrap();
            let stdout = String::from_utf8_lossy(&result.stdout);
            let stderr = String::from_utf8_lossy(&result.stderr);
            assert!(result.status.success() && stdout.contains("1 passed"), "{stdout} {stderr}");
            eprint!("{stderr}");
        },
    );
}

#[test]
fn g099_story_boundary_restart_probe() {
    if std::env::var_os(G099_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(G099_PROBE, || {
        let root = PathBuf::from(std::env::var_os(G099_ROOT).unwrap()).canonicalize().unwrap();
        assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
        assert!(root.file_name().unwrap().to_string_lossy().starts_with(G099_PREFIX));
        exercise_g099_story_boundary(&root, true);
    });
}

fn g099_story_fixture(format: jueony_editor_native::DocumentFormat) -> Vec<u8> {
    use jueony_editor_native::{HeaderFooterPages, ReplaceHeaderFooterText, ReplaceText, TextRange};
    use jueony_editor_native::note_editing::ReplaceBodyNoteText;
    let mut editor = jueony_editor_native::open();
    let paragraph = Paragraph { section: 0, index: 0 };
    let blank = editor.create_document().unwrap();
    let version = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "가😀나다",
    }).unwrap();
    let split = editor.split_paragraph(version, TextPosition { paragraph, byte: 0 }).unwrap();
    let mut version = split.version;
    for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
        let story = editor.create_header_footer(version, 0, kind, HeaderFooterPages::All).unwrap();
        version = editor.replace_header_footer_text(ReplaceHeaderFooterText {
            version: story.version, address: story.address, bytes: 0..0, replacement: G099_TEXT,
        }).unwrap();
    }
    let at = TextPosition { paragraph: Paragraph { index: 1, ..paragraph }, byte: "가😀".len() };
    let note = editor.add_body_note(version, at, BodyNoteKind::Footnote).unwrap();
    let len = editor.body_note_text(note.version, note.address).unwrap().len();
    let note = editor.replace_body_note_text(ReplaceBodyNoteText {
        version: note.version, address: note.address, bytes: len..len, replacement: G099_TEXT,
    }).unwrap();
    editor.encode_document(note.version, format).unwrap()
}

fn exercise_g099_story_boundary(root: &std::path::Path, restarted: bool) {
    use jueony_editor_native::{DocumentFormat, open};
    use jueony_editor_native::workspaces::WorkspaceCommand;
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
    if !restarted {
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 스토리 업무" }).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "선택 소유 업무" }).unwrap();
    }
    let owner = workspaces.state().active_workspace().unwrap();
    let foreign = workspaces.state().workspaces().iter().find(|workspace| workspace.id() != owner).unwrap().id();
    let mut editor = open();
    let window = Window::create().unwrap();
    let state = &window.state;
    let hwnd = window.hwnd;
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let path = root.join(format!("story.{ext}"));
        if !restarted { std::fs::write(&path, g099_story_fixture(format)).unwrap(); }
        let bytes = std::fs::read(&path).unwrap();
        let open = || {
            state.open_document_path(hwnd, path.clone());
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            state.preview.borrow_mut().return_from_story(FOOTNOTE_SECOND);
            assert!(state.preview.borrow().body_note_for_edit(BodyNoteKind::Footnote).unwrap().is_some());
        };
        let check = |header, footnote| {
            for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
                assert_eq!(state.preview.borrow().header_footer_for_edit(kind).unwrap().unwrap().2, G099_TEXT);
            }
            assert!(state.preview.borrow().body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap().2.ends_with(G099_TEXT));
            assert_eq!(exercise_story_modal_selection(&window, MenuCommand::EditHeader, None, false), header);
            assert_eq!(exercise_story_modal_selection(&window, MenuCommand::EditFooter, None, false), (0, 0));
            assert_eq!(exercise_note_selection(&window, None), footnote);
        };
        open();
        eprintln!("{format:?}: fixture opened, restarted={restarted}");
        if restarted {
            check((3, 0), (2, 5));
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: foreign }).unwrap();
            open();
            check((0, 0), (0, 0));
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: owner }).unwrap();
            open();
            check((3, 0), (2, 5));
            let version = editor.open_document(&bytes).unwrap();
            let header = editor.page_header_footer(version, 0, HeaderFooterKind::Header).unwrap().unwrap();
            let formatted = editor.bold_header_footer(version, header).unwrap();
            assert_ne!(formatted, version);
            assert_eq!(editor.header_footer_text(formatted, header).unwrap(), G099_TEXT);
            let changed = editor.encode_document(formatted, format).unwrap();
            assert_ne!(changed, bytes);
            std::fs::write(&path, &changed).unwrap();
            open();
            check((0, 0), (0, 0));
            assert_eq!(std::fs::read(&path).unwrap(), changed);
            eprintln!("{format:?}: header and footnote ranges restored separately; identical footer text, foreign workspace, and external bold-only replacement did not reuse them");
        } else {
            assert_eq!(exercise_story_modal_selection(&window, MenuCommand::EditHeader, Some((3, 0)), true), (3, 0));
            assert_eq!(exercise_note_selection(&window, Some((2, 5))), (2, 5));
            check((3, 0), (2, 5));
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
        assert!(!state.preview.borrow().has_unsaved_changes());
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}
const G099_MIXED_ROOT: &str = "JUEONY_G099_MIXED_FOOTNOTE_ROOT";
const G099_MIXED_PROBE: &str = "window::window_footnote_test::g099_mixed_footnote_replacement_probe";

#[test]
fn g099_mixed_footnote_reverse_selection_rejects_same_name_replacement() {
    window_tabs_test::on_worker_desktop(
        "g099_mixed_footnote_reverse_selection_rejects_same_name_replacement", || {
            let root = tempfile::Builder::new().prefix("jueony-g099-mixed-").tempdir().unwrap();
            exercise_g099_mixed_footnote(root.path(), false);
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", G099_MIXED_PROBE, "--nocapture"])
                .env(G099_MIXED_ROOT, root.path()).output().unwrap();
            let stdout = String::from_utf8_lossy(&child.stdout);
            let stderr = String::from_utf8_lossy(&child.stderr);
            assert!(child.status.success() && stdout.contains("1 passed")
                && stderr.contains("Hwp: replacement rejected")
                && stderr.contains("Hwpx: replacement rejected"), "{stdout} {stderr}");
        },
    );
}

#[test]
fn g099_mixed_footnote_replacement_probe() {
    if std::env::var_os(G099_MIXED_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(G099_MIXED_PROBE, || {
        let root = std::env::var_os(G099_MIXED_ROOT).expect("synthetic probe root");
        let root = PathBuf::from(root).canonicalize().unwrap();
        assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
        assert!(root.file_name().unwrap().to_string_lossy().starts_with("jueony-g099-mixed-"));
        exercise_g099_mixed_footnote(&root, true);
    });
}

fn g099_mixed_footnote_fixture(moved: bool) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};

    let seed = include_bytes!("../tests/fixtures/win32-body-footnote.hwpx");
    let mut source = zip::ZipArchive::new(Cursor::new(seed)).unwrap();
    let mut target = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        if entry.name() != "Contents/section0.xml" {
            target.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let notes: Vec<_> = tree.descendants().filter(|node| node.has_tag_name("footNote"))
            .map(|note| note.parent_element().unwrap().range()).collect();
        let [first, second] = notes.as_slice() else { panic!("expected two root footnotes") };
        let mixed = xml[first.clone()].replace("<hp:t> 각주😀끝</hp:t>",
            "<hp:t> 각주</hp:t></hp:run><hp:run charPrIDRef=\"1\"><hp:t>😀끝</hp:t>");
        assert_ne!(mixed, &xml[first.clone()]);
        xml.replace_range(second.clone(), "");
        if moved {
            let suffix = "</hp:ctrl><hp:t>나다</hp:t>";
            let end = first.end + "<hp:t>나다</hp:t>".len();
            assert!(xml[first.start..end].ends_with(suffix));
            xml.replace_range(first.start..end, &format!("<hp:t>나</hp:t>{mixed}<hp:t>다</hp:t>"));
        } else {
            xml.replace_range(first.clone(), &mixed);
        }
        target.start_file(entry.name(), zip::write::SimpleFileOptions::default()).unwrap();
        target.write_all(xml.as_bytes()).unwrap();
    }
    target.finish().unwrap().into_inner()
}

fn exercise_g099_mixed_footnote(root: &std::path::Path, restarted: bool) {
    use jueony_editor_native::{DocumentFormat, open, workspaces::WorkspaceCommand};

    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    if !restarted {
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "혼합 각주 보기" }).unwrap();
    }
    let window = Window::create().unwrap();
    let (state, hwnd) = (&window.state, window.hwnd);
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
    let body = Paragraph { section: 0, index: 0 };
    let mut reader = open();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let path = root.join(format!("original.{ext}"));
        let replacement = root.join(format!("replacement.{ext}"));
        if !restarted {
            for (path, moved) in [(&path, false), (&replacement, true)] {
                let version = reader.open_document(&g099_mixed_footnote_fixture(moved)).unwrap();
                std::fs::write(path, reader.encode_document(version, format).unwrap()).unwrap();
            }
        }
        let bytes = std::fs::read(&path).unwrap();
        let moved_bytes = std::fs::read(&replacement).unwrap();
        assert_ne!(bytes, moved_bytes);
        let source = reader.open_document(&bytes).unwrap();
        let moved = reader.open_document(&moved_bytes).unwrap();
        let [owner] = reader.body_notes(source, body).unwrap().try_into().unwrap();
        let [new_owner] = reader.body_notes(moved, body).unwrap().try_into().unwrap();
        let position = reader.body_note_return_position(source, owner).unwrap();
        let new_position = reader.body_note_return_position(moved, new_owner).unwrap();
        assert_eq!((position.byte, new_position.byte), ("가😀".len(), "가😀나".len()));
        assert_eq!(reader.paragraph(source, body), reader.paragraph(moved, body));
        let text = reader.body_note_text(source, owner).unwrap();
        assert_eq!(reader.body_note_text(moved, new_owner), Ok(text));
        let emoji = text.find('😀').unwrap();
        let range = (text[..emoji + '😀'.len_utf8()].encode_utf16().count(), text[..emoji].encode_utf16().count());

        let inspect = |position, expected_owner, initial: Option<(usize, usize)>, accept| {
            state.open_document_path(hwnd, path.clone());
            unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
            state.preview.borrow_mut().return_from_story(position);
            let (before, address, actual) = state.preview.borrow().body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap();
            assert_eq!((address, actual.as_str()), (expected_owner, text));
            NOTE_EXACT_REVERSE.set(initial.is_some());
            let observed = exercise_story_modal_selection(&window, MenuCommand::EditFootnote, initial, accept);
            assert!(!NOTE_EXACT_REVERSE.replace(false));
            let preview = state.preview.borrow();
            assert_eq!(preview.text_snapshot().unwrap().version, before);
            assert_eq!(preview.body_insertion().unwrap().1, position);
            assert!(!preview.has_unsaved_changes());
            observed
        };
        assert_eq!(inspect(position, owner, (!restarted).then_some(range), !restarted), range);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::CloseTab as usize)), None); }
        if restarted {
            std::fs::write(&path, &moved_bytes).unwrap();
            assert_eq!(inspect(new_position, new_owner, None, false), (0, 0));
            assert_eq!(std::fs::read(&path).unwrap(), moved_bytes);
            assert_eq!(std::fs::read(&replacement).unwrap(), moved_bytes);
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::CloseTab as usize)), None); }
            eprintln!("{format:?}: replacement rejected");
        }
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}

const ENDNOTE_RESTART_TEST: &str = "window::window_footnote_test::endnote_view_restart_probe";
const ENDNOTE_FIRST: TextPosition = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 7 };
const FOOTNOTE_SECOND: TextPosition = TextPosition { paragraph: Paragraph { section: 0, index: 1 }, byte: 7 };

#[test]
fn endnote_view_win32_preserves_and_isolates_note_selection_after_restart() {
    window_tabs_test::on_worker_desktop("endnote_view_win32_preserves_and_isolates_note_selection_after_restart", || {
        use jueony_editor_native::{DocumentFormat, ReplaceText, TextRange};
        use jueony_editor_native::note_editing::ReplaceBodyNoteText;
        use jueony_editor_native::workspaces::WorkspaceCommand;

        let root = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(root.path(), ProfileArea::ViewPreferences).unwrap();
        let workspaces = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut workspace = WorkspaceStore::open(&workspaces).unwrap();
        workspace.apply(WorkspaceCommand::CreateWorkspace { name: "미주 검사 업무" }).unwrap();
        drop(workspace);
        let window = Window::create().unwrap();
        window.state.load_view_profile(profile);
        window.state.enable_document_tabs(window.hwnd).unwrap();
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let body = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: ENDNOTE_FIRST.paragraph, bytes: 0..0 },
            replacement: "가😀나다라😀마바",
        }).unwrap();
        let split = editor.split_paragraph(body, TextPosition { paragraph: ENDNOTE_FIRST.paragraph, byte: "가😀나다".len() }).unwrap();
        let neighbor = Paragraph { section: 0, index: 2 };
        let split = editor.split_paragraph(split.version, TextPosition {
            paragraph: FOOTNOTE_SECOND.paragraph, byte: "라😀마".len(),
        }).unwrap();
        let mut version = split.version;
        for (at, kind, text) in [(ENDNOTE_FIRST, BodyNoteKind::Endnote, "미😀끝"), (FOOTNOTE_SECOND, BodyNoteKind::Footnote, "각😀끝")] {
            let note = editor.add_body_note(version, at, kind).unwrap();
            let end = editor.body_note_text(note.version, note.address).unwrap().len();
            version = editor.replace_body_note_text(ReplaceBodyNoteText {
                version: note.version, address: note.address, bytes: end..end, replacement: text,
            }).unwrap().version;
        }
        let mut originals = Vec::new();
        for (extension, format, range) in [("hwp", DocumentFormat::Hwp, (5, 2)), ("hwpx", DocumentFormat::Hwpx, (5, 5))] {
            let path = root.path().join(format!("notes.{extension}"));
            let bytes = editor.encode_document(version, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            std::fs::write(root.path().join(format!("copy.{extension}")), &bytes).unwrap();
            window.state.open_document_path(window.hwnd, path.clone());
            assert_eq!(visit_saved_note(&window, BodyNoteKind::Footnote, Some((3, 3))), (3, 3));
            assert_eq!(visit_saved_note(&window, BodyNoteKind::Endnote, Some(range)), range);
            assert_eq!(visit_saved_note(&window, BodyNoteKind::Footnote, None), (3, 3));
            originals.push((path, bytes));
        }
        let neighbors = [ENDNOTE_FIRST.paragraph, FOOTNOTE_SECOND.paragraph]
            .map(|paragraph| editor.paragraph(version, paragraph).unwrap().to_owned());
        let changed = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: neighbor, bytes: 0.."바".len() },
            replacement: "새🧪",
        }).unwrap();
        let split = editor.split_paragraph(changed, TextPosition { paragraph: neighbor, byte: "새🧪".len() }).unwrap();
        let table_anchor = split.caret;
        let changed = editor.insert_table(split.version, table_anchor, 2, 2).unwrap();
        for (extension, format, range) in [("hwp", DocumentFormat::Hwp, (5, 2)), ("hwpx", DocumentFormat::Hwpx, (5, 5))] {
            let path = root.path().join(format!("changed.{extension}"));
            std::fs::copy(root.path().join(format!("notes.{extension}")), &path).unwrap();
            window.state.open_document_path(window.hwnd, path.clone());
            assert_eq!(visit_saved_note(&window, BodyNoteKind::Endnote, Some(range)), range);
            assert_eq!(visit_saved_note(&window, BodyNoteKind::Footnote, Some((3, 3))), (3, 3));
            assert_eq!(visit_saved_note(&window, BodyNoteKind::Endnote, None), range);
            assert_eq!(visit_saved_note(&window, BodyNoteKind::Footnote, None), (3, 3));
            let bytes = editor.encode_document(changed, format).unwrap();
            let mut reopened = jueony_editor_native::open();
            let parsed = reopened.open_document(&bytes).unwrap();
            assert_eq!(reopened.paragraph(parsed, neighbor).unwrap(), "새🧪");
            assert_eq!(reopened.tables(parsed, table_anchor.paragraph).unwrap().len(), 1);
            for (paragraph, expected) in [ENDNOTE_FIRST.paragraph, FOOTNOTE_SECOND.paragraph].into_iter().zip(&neighbors) {
                assert_eq!(reopened.paragraph(parsed, paragraph).unwrap(), expected);
            }
            std::fs::write(&path, &bytes).unwrap();
            for (position, kind, original) in [
                (ENDNOTE_FIRST, BodyNoteKind::Endnote, "미😀끝"),
                (FOOTNOTE_SECOND, BodyNoteKind::Footnote, "각😀끝"),
            ] {
                let state = &window.state;
                state.preview.borrow_mut().return_from_story(position);
                let (version, owner, text) = state.preview.borrow().body_note_for_edit(kind).unwrap().unwrap();
                assert!(text.ends_with(original));
                assert!(state.open_body_note_view(version, owner).is_none());
            }
            originals.push((path, bytes));
        }
        unsafe { SendMessageW(window.hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(window.hwnd)).as_bool() });
        drop(window);
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", ENDNOTE_RESTART_TEST, "--nocapture"])
            .env(ENDNOTE_RESTART_ROOT, root.path())
            .output().unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        assert!(result.status.success() && stdout.contains("1 passed"),
            "{stdout} {}", String::from_utf8_lossy(&result.stderr));
        for (path, bytes) in originals {
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    });
}

fn visit_saved_note(window: &Window, kind: BodyNoteKind, range: Option<(usize, usize)>) -> (usize, usize) {
    let (at, menu, other) = match kind {
        BodyNoteKind::Endnote => (ENDNOTE_FIRST, MenuCommand::EditEndnote, BodyNoteKind::Footnote),
        BodyNoteKind::Footnote => (FOOTNOTE_SECOND, MenuCommand::EditFootnote, BodyNoteKind::Endnote),
    };
    let state = &window.state;
    let hwnd = window.hwnd;
    unsafe {
        let _ = SetActiveWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
    state.preview.borrow_mut().return_from_story(at);
    let before = state.preview.borrow().body_insertion().unwrap();
    assert_eq!(before.1, at);
    let (_, address, _) = state.preview.borrow().body_note_for_edit(kind).unwrap().unwrap();
    assert_eq!((address.anchor, address.kind, address.paragraph), (at.paragraph, kind, 0));
    assert!(state.preview.borrow().body_note_for_edit(other).unwrap().is_none());
    let observed = exercise_story_modal_selection(window, menu, range, false);
    assert_eq!(unsafe { GetFocus() }, hwnd);
    assert_eq!(state.preview.borrow().body_insertion().unwrap(), before);
    assert_eq!(state.preview.borrow().body_note_for_edit(kind).unwrap().unwrap().1, address);
    observed
}

#[test]
fn endnote_view_restart_probe() {
    if std::env::var_os(ENDNOTE_RESTART_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(ENDNOTE_RESTART_TEST, || {
        use jueony_editor_native::workspaces::WorkspaceCommand;
        let root = PathBuf::from(std::env::var_os(ENDNOTE_RESTART_ROOT).unwrap());
        let profile = ProfileDirectory::from_local_app_data(&root, ProfileArea::ViewPreferences).unwrap();
        let workspaces = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let window = Window::create().unwrap();
        window.state.load_view_profile(profile);
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
        for (extension, range) in [("hwp", (5, 2)), ("hwpx", (5, 5))] {
            window.state.open_document_path(window.hwnd, root.join(format!("notes.{extension}")));
            assert_eq!(visit_saved_note(&window, BodyNoteKind::Endnote, None), range);
            assert_eq!(visit_saved_note(&window, BodyNoteKind::Footnote, None), (3, 3));
            let changed = root.join(format!("changed.{extension}"));
            let bytes = std::fs::read(&changed).unwrap();
            window.state.open_document_path(window.hwnd, changed.clone());
            assert_eq!(visit_saved_note(&window, BodyNoteKind::Endnote, None), (0, 0));
            assert_eq!(visit_saved_note(&window, BodyNoteKind::Footnote, None), (0, 0));
            assert_eq!(std::fs::read(changed).unwrap(), bytes);
            window.state.open_document_path(window.hwnd, root.join(format!("copy.{extension}")));
            assert_ne!(visit_saved_note(&window, BodyNoteKind::Endnote, None), range);
        }
        WorkspaceStore::open(&workspaces).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        for (extension, range, field) in [
            ("hwp", (5, 2), include_bytes!("../tests/fixtures/win32-input-field.hwp").as_slice()),
            ("hwpx", (5, 5), include_bytes!("../tests/fixtures/win32-input-field.hwpx").as_slice()),
        ] {
            window.state.open_document_path(window.hwnd, root.join(format!("notes.{extension}")));
            assert_ne!(visit_saved_note(&window, BodyNoteKind::Endnote, None), range);
            assert_ne!(visit_saved_note(&window, BodyNoteKind::Footnote, None), (3, 3));
            let path = root.join(format!("field.{extension}"));
            std::fs::write(&path, field).unwrap();
            window.state.open_document_path(window.hwnd, path.clone());
            window.state.preview.borrow_mut().return_from_story(ENDNOTE_FIRST);
            let (before, input) = window.state.preview.borrow().input_field_at_caret().unwrap().unwrap();
            let range = exercise_story_modal_selection(&window, MenuCommand::EditBodyInputField, None, false);
            assert!(range.0 <= 2 && range.1 <= 2);
            assert_eq!(window.state.preview.borrow().input_field_at_caret().unwrap(), Some((before, input)));
            assert_eq!(std::fs::read(path).unwrap(), field);
        }
        unsafe { SendMessageW(window.hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(window.hwnd)).as_bool() });
    });
}

#[derive(Debug)]
struct TwoParagraphFootnoteHwnd {
    text: String,
    after_key: String,
    multiline: bool,
    read_only: bool,
    primary_button: Option<String>,
}

thread_local! {
    static TWO_PARAGRAPH_FOOTNOTE_HWND: RefCell<Option<TwoParagraphFootnoteHwnd>> = const { RefCell::new(None) };
}

unsafe extern "system" fn inspect_two_paragraph_footnote_hwnd(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::{ES_MULTILINE, ES_READONLY, GWL_STYLE, WM_CHAR};

    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) {
        return;
    }
    unsafe { let _ = KillTimer(Some(owner), timer); }
    if let Ok(edit) = unsafe { GetDlgItem(Some(dialog), 610) } {
        let read = |field| {
            let mut buffer = [0; 96];
            let len = unsafe { GetWindowTextW(field, &mut buffer) };
            String::from_utf16_lossy(&buffer[..len.max(0) as usize])
        };
        let style = unsafe { GetWindowLongPtrW(edit, GWL_STYLE) };
        let text = read(edit);
        // Only try an actual input key in the read-only dialog. The legacy
        // single-line control is observed and cancelled without editing.
        let read_only = style & ES_READONLY as isize != 0;
        if read_only {
            unsafe { SendMessageW(edit, WM_CHAR, Some(WPARAM('X' as usize)), Some(LPARAM(1))); }
        }
        TWO_PARAGRAPH_FOOTNOTE_HWND.set(Some(TwoParagraphFootnoteHwnd {
            text,
            after_key: read(edit),
            multiline: style & ES_MULTILINE as isize != 0,
            read_only,
            primary_button: unsafe { GetDlgItem(Some(dialog), IDOK.0) }.ok().map(read),
        }));
    }
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None); }
}

#[test]
#[ignore = "run with both G099 synthetic wrapper fixture formats"]
fn g099_root_two_paragraph_footnote_read_only_hwnd_both_formats() {
    window_tabs_test::on_ignored_worker_desktop("g099_root_two_paragraph_footnote_read_only_hwnd_both_formats", || {
        let fixtures = PathBuf::from(std::env::var_os("JUEONY_G099_TWO_PARAGRAPH_FOOTNOTE_FIXTURES")
            .expect("fixture directory exported by the two wrapper exact tests"));
        let root = tempfile::Builder::new().prefix("jueony-g099-footnote-read-").tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(root.path(), ProfileArea::ViewPreferences).unwrap();
        let window = Window::create().unwrap();
        let (state, hwnd) = (&window.state, window.hwnd);
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }

        for ext in ["hwp", "hwpx"] {
            for tag in ["two", "three", "unsupported"] {
                let name = format!("root-{tag}-paragraph-note.{ext}");
                let source_path = if tag == "unsupported" { fixtures.join("root-three-paragraph-note.hwpx") } else { fixtures.join(&name) };
                let sealed = std::fs::read(&source_path).unwrap();
                let mut reader = jueony_editor_native::open();
                let bytes = if tag == "unsupported" {
                    use jueony_editor_native::DocumentFormat::{Hwp, Hwpx};
                    let input = three_paragraph_note_with_another_suffix(&sealed);
                    let document = reader.open_document(&input).unwrap();
                    reader.encode_document(document, if ext == "hwp" { Hwp } else { Hwpx }).unwrap()
                } else {
                    sealed.clone()
                };
                let path = root.path().join(&name);
                std::fs::write(&path, &bytes).unwrap();
                let source = reader.open_document(&bytes).unwrap();
                let body = Paragraph { section: 0, index: 0 };
                let notes = reader.body_notes(source, body).unwrap();
                assert_eq!(notes.len(), if tag == "two" { 2 } else { 3 });
                let [first, second, ..] = notes.as_slice() else { panic!("synthetic root note") };
                assert_eq!(first.control, second.control);
                let marker = reader.body_note_return_position(source, *first).unwrap();
                assert_eq!(marker.byte, "본문".len());
                assert_eq!(reader.body_note_text(source, *first), Ok("  가🙂다"));
                assert_eq!(reader.body_note_text(source, *second), Ok("라😀끝"));

                state.open_document_path(hwnd, path.clone());
                unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
                state.preview.borrow_mut().return_from_story(marker);
                let snapshot = || {
                    let preview = state.preview.borrow();
                    let caret = preview.body_insertion().unwrap();
                    let (_, page) = preview.page_with_version().unwrap();
                    assert!(!preview.has_unsaved_changes());
                    (state.active_document_tab().unwrap(), caret, page.clone())
                };
                let before = snapshot();
                assert_eq!(before.1.1, marker);
                assert_eq!(before.2.index, 0);
                let (_, captured, initial) = state.preview.borrow().body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap();
                assert_eq!((captured, initial.as_str()), (*first, "  가🙂다"));

                TWO_PARAGRAPH_FOOTNOTE_HWND.set(None);
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x396, 40, Some(inspect_two_paragraph_footnote_hwnd)) }, 0);
                unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::EditFootnote as usize)), None); }
                unsafe { let _ = KillTimer(Some(hwnd), 0x396); }
                let dialog = TWO_PARAGRAPH_FOOTNOTE_HWND.take().expect("owned native note dialog");
                if tag == "unsupported" {
                    assert_eq!(reader.three_paragraph_footnote_view(source, 0, *first), Err(DocumentError::Unsupported));
                    assert!(!dialog.multiline && !dialog.read_only && dialog.primary_button.as_deref() == Some("적용"), "{ext}: existing first-paragraph command: {dialog:?}");
                    assert_eq!(dialog.text, "  가🙂다");
                } else {
                    assert!(dialog.multiline && dialog.read_only && dialog.primary_button.as_deref() == Some("확인"), "{ext}: {dialog:?}");
                    assert_eq!(dialog.text, if tag == "two" { "  가🙂다\r\n라😀끝" } else { "  가🙂다\r\n라😀끝\r\n지원 범위 밖" });
                }
                assert_eq!(dialog.after_key, dialog.text);
                assert_eq!(unsafe { GetFocus() }, hwnd);
                assert_eq!(snapshot(), before);
                assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                assert_eq!(std::fs::read(&source_path).unwrap(), sealed);
                unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::CloseTab as usize)), None); }
                eprintln!("{ext}: {tag} paragraph note inspected and cancelled");
            }
        }
        unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

const PAIRED_FOOTNOTE_RESTART_ROOT: &str = "JUEONY_G099_PAIRED_FOOTNOTE_RESTART_ROOT";
const PAIRED_FOOTNOTE_RESTART_PREFIX: &str = "g099-paired-footnote-";
const PAIRED_FOOTNOTE_TEST: &str = "window::window_footnote_test::g099_paired_root_footnotes_keep_selections_bound_to_each_owner";
const PAIRED_FOOTNOTE_CASES: [(&str, (usize, usize)); 2] = [("first", (11, 3)), ("second", (3, 12))];

#[test]
#[ignore = "run with both sealed paired G099 footnote fixtures"]
fn g099_paired_root_footnotes_keep_selections_bound_to_each_owner() {
    window_tabs_test::on_ignored_worker_desktop(PAIRED_FOOTNOTE_TEST, || {
        use sha2::{Digest, Sha256};

        if let Some(root) = std::env::var_os(PAIRED_FOOTNOTE_RESTART_ROOT) {
            let root = PathBuf::from(root).canonicalize().unwrap();
            assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
            assert!(root.file_name().unwrap().to_string_lossy().starts_with(PAIRED_FOOTNOTE_RESTART_PREFIX));
            exercise_paired_footnote_selection(&root, true);
            return;
        }
        let fixtures = PathBuf::from(std::env::var_os("JUEONY_G099_PAIRED_FOOTNOTE_FIXTURES").unwrap());
        let root = tempfile::Builder::new().prefix(PAIRED_FOOTNOTE_RESTART_PREFIX).tempdir().unwrap();
        let originals = ["hwp", "hwpx"].map(|ext| {
            let sealed = fixtures.join(format!("paired-root-two-paragraph-footnotes.{ext}"));
            let bytes = std::fs::read(&sealed).unwrap();
            let copies = PAIRED_FOOTNOTE_CASES.map(|(label, _)| {
                let path = root.path().join(format!("{label}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                path
            });
            println!("{ext}: sealed paired source SHA-256 {:x}", Sha256::digest(&bytes));
            (sealed, copies, bytes)
        });
        exercise_paired_footnote_selection(root.path(), false);
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", PAIRED_FOOTNOTE_TEST, "--ignored", "--nocapture", "--test-threads=1"])
            .env(PAIRED_FOOTNOTE_RESTART_ROOT, root.path()).output().unwrap();
        let stdout = String::from_utf8_lossy(&child.stdout);
        assert!(child.status.success() && stdout.contains("1 passed"),
            "{stdout} {}", String::from_utf8_lossy(&child.stderr));
        print!("{stdout}");
        for (sealed, copies, bytes) in originals {
            assert_eq!(std::fs::read(sealed).unwrap(), bytes);
            for path in copies {
                assert_eq!(std::fs::read(path).unwrap(), bytes);
            }
        }
    });
}

fn exercise_paired_footnote_selection(root: &std::path::Path, restarted: bool) {
    use jueony_editor_native::workspaces::WorkspaceCommand;

    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    if !restarted {
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "같은 쪽 각주" }).unwrap();
    }
    let window = Window::create().unwrap();
    let (state, hwnd) = (&window.state, window.hwnd);
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
    for ext in ["hwp", "hwpx"] {
        for (saved_owner, (label, range)) in PAIRED_FOOTNOTE_CASES.into_iter().enumerate() {
            let path = root.join(format!("{label}.{ext}"));
            let bytes = std::fs::read(&path).unwrap();
            let mut reader = jueony_editor_native::open();
            let source = reader.open_document(&bytes).unwrap();
            let notes = reader.body_notes(source, Paragraph { section: 0, index: 0 }).unwrap();
            let [first, _, second, _] = notes.as_slice() else { panic!("two two-paragraph footnotes") };
            let owners = [*first, *second];
            let markers = owners.map(|note| reader.body_note_return_position(source, note).unwrap());
            assert_ne!(markers[0], markers[1]);
            state.open_document_path(hwnd, path.clone());
            unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
            let snapshot = || {
                let preview = state.preview.borrow();
                let (version, page) = preview.page_with_version().unwrap();
                assert_eq!(page.index, 0);
                assert!(!preview.has_unsaved_changes());
                (version, state.active_document_tab(), preview.body_insertion().unwrap(), page.clone())
            };
            let select = |index: usize| {
                state.preview.borrow_mut().return_from_story(markers[index]);
                let (_, owner, _) = state.preview.borrow().body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap();
                assert_eq!(owner, owners[index]);
            };
            let show = |input: Option<(usize, usize)>, apply| {
                let before = snapshot();
                STORY_PARAGRAPH_LINES.set(Some(2));
                NOTE_EXACT_REVERSE.set(input.is_some_and(|(anchor, focus)| anchor > focus));
                let selected = exercise_story_modal_selection(&window, MenuCommand::EditFootnote, input, apply);
                STORY_PARAGRAPH_LINES.set(None);
                assert!(!NOTE_EXACT_REVERSE.replace(false));
                assert_eq!(unsafe { GetFocus() }, hwnd);
                assert_eq!(snapshot(), before);
                selected
            };
            let other = 1 - saved_owner;
            select(other);
            assert_eq!(show(None, false), (0, 0));
            if !restarted {
                let before = snapshot();
                TWO_PARAGRAPH_FOOTNOTE_HWND.set(None);
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x396, 40, Some(inspect_two_paragraph_footnote_hwnd)) }, 0);
                unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::EditFootnote as usize)), None); }
                unsafe { let _ = KillTimer(Some(hwnd), 0x396); }
                let dialog = TWO_PARAGRAPH_FOOTNOTE_HWND.take().expect("exact sibling note dialog");
                assert!(dialog.multiline && dialog.read_only);
                assert_eq!(dialog.text, ["  가🙂다\r\n라😀끝", "  다른🚀 각주\r\n끝🧪둘"][other]);
                assert_eq!(dialog.after_key, dialog.text);
                assert_eq!(snapshot(), before);
            }
            select(saved_owner);
            assert_eq!(show((!restarted).then_some(range), !restarted), range);
            select(other);
            assert_eq!(show(None, false), (0, 0));
            select(saved_owner);
            assert_eq!(show(None, false), range);
            assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::CloseTab as usize)), None); }
            println!("{label}.{ext}: {} {range:?} only for its paired footnote owner", if restarted { "restored" } else { "saved" });
        }
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}

#[test]
#[ignore = "run with both G099 synthetic wrapper fixture formats"]
#[cfg(feature = "model-loopback-tests")]
fn n019_footnote_menu_distinguishes_edit_and_read_only_in_both_formats() {
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations};

    window_tabs_test::on_ignored_worker_desktop(
        "n019_footnote_menu_distinguishes_edit_and_read_only_in_both_formats",
        || {
            let fixtures = PathBuf::from(std::env::var_os("JUEONY_G099_TWO_PARAGRAPH_FOOTNOTE_FIXTURES")
                .expect("fixture directory exported by the two G099 wrapper exact tests"));
            let scratch = tempfile::tempdir().unwrap();
            let work = scratch.path().join("work");
            std::fs::create_dir(&work).unwrap();
            let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
            let policies = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            let mut store = WorkspaceStore::open(&policies).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 각주 메뉴" }).unwrap();
            let workspace = store.state().active_workspace().unwrap();
            store.set_work_root(workspace, Some(&work)).unwrap();
            let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
            let policy = WorkspaceMutations::for_workspace(root, &policies, workspace).unwrap();
            let window = Window::create().unwrap();
            let (state, hwnd) = (&window.state, window.hwnd);
            state.enable_document_tabs(hwnd).unwrap();
            state.load_view_profile(profile);
            unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
            let menu = MenuCommand::EditFootnote;
            let enabled = || window_tabs_test::edit_menu_enabled(hwnd, menu);
            let command = || unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None); };

            for (ext, single) in [
                ("hwp", include_bytes!("../tests/fixtures/win32-body-footnote.hwp").as_slice()),
                ("hwpx", include_bytes!("../tests/fixtures/win32-body-footnote.hwpx").as_slice()),
            ] {
                let sealed = fixtures.join(format!("root-two-paragraph-note.{ext}"));
                let two = std::fs::read(&sealed).unwrap();
                let sealed_three = fixtures.join(format!("root-three-paragraph-note.{ext}"));
                let three = std::fs::read(&sealed_three).unwrap();
                for (tag, read_only, bytes) in [
                    ("single", false, single), ("two", true, two.as_slice()), ("three", true, three.as_slice()),
                ] {
                    let path = work.join(format!("{tag}.{ext}"));
                    std::fs::write(&path, bytes).unwrap();
                    assert!(state.create_document_tab(hwnd, Some(path.clone())));
                    unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
                    let mut reader = jueony_editor_native::open();
                    let source = reader.open_document(bytes).unwrap();
                    let paragraph = Paragraph { section: 0, index: 0 };
                    let address = reader.body_notes(source, paragraph).unwrap().into_iter()
                        .find(|note| note.kind == BodyNoteKind::Footnote).unwrap();
                    let marker = reader.body_note_return_position(source, address).unwrap();
                    assert!(marker.byte > 0);
                    state.preview.borrow_mut().return_from_story(TextPosition { byte: 0, ..marker });
                    assert!(!enabled(), "{ext}: no marker at the body caret");
                    state.preview.borrow_mut().return_from_story(marker);
                    let version = state.preview.borrow().document_version();
                    assert_eq!(state.preview.borrow().read_only_footnote_dialog_text(version, address).is_some(), read_only);
                    assert!(enabled(), "{ext}: visible supported footnote");

                    state.file_prompt.set(true);
                    assert!(!enabled(), "{ext}: file modal");
                    state.file_prompt.set(false);
                    state.attach_tsf(hwnd);
                    assert!(state.tsf.borrow().as_ref().unwrap().set_test_composition(true));
                    assert!(!enabled(), "{ext}: composing");
                    let _ = state.tsf.borrow().as_ref().unwrap().set_test_composition(false);
                    let tab = state.active_document_tab();
                    assert!(state.create_document_tab(hwnd, None));
                    assert!(!enabled(), "{ext}: unrelated active tab");
                    state.cycle_document_tab(hwnd, true);
                    assert_eq!(state.active_document_tab(), tab);
                    state.preview.borrow_mut().return_from_story(marker);
                    assert!(enabled());

                    policy.protect_directory(&FolderRelativePath::root(), true).unwrap();
                    assert!(!state.active_document_allows_cell_edit());
                    assert_eq!(enabled(), read_only, "{ext}: protected footnote");
                    if read_only {
                        TWO_PARAGRAPH_FOOTNOTE_HWND.set(None);
                        assert_ne!(unsafe { SetTimer(Some(hwnd), 0x396, 40, Some(inspect_two_paragraph_footnote_hwnd)) }, 0);
                        command();
                        unsafe { let _ = KillTimer(Some(hwnd), 0x396); }
                        let dialog = TWO_PARAGRAPH_FOOTNOTE_HWND.take().expect("protected native read-only dialog");
                        assert!(dialog.multiline && dialog.read_only);
                        if tag == "three" {
                            assert_eq!(dialog.text, "  가🙂다\r\n라😀끝\r\n지원 범위 밖");
                        }
                    } else {
                        command();
                        assert!(state.preview.borrow().notice().unwrap().contains("보호된 문서"));
                    }
                    policy.protect_directory(&FolderRelativePath::root(), false).unwrap();
                    assert!(enabled());
                    assert_eq!(state.preview.borrow().document_version(), version);
                    assert!(!state.preview.borrow().has_unsaved_changes());
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
                    assert_eq!(std::fs::read(path).unwrap(), bytes);
                }
                assert_eq!(std::fs::read(sealed).unwrap(), two);
                assert_eq!(std::fs::read(sealed_three).unwrap(), three);
                eprintln!("{ext}: menu distinguishes protected edit from read-only viewing");
            }
        },
    );
}

fn three_paragraph_note_with_another_suffix(bytes: &[u8]) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};

    let mut input = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut copy = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        if entry.name() != "Contents/section0.xml" {
            copy.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let [note] = tree.descendants().filter(|node| node.has_tag_name("footNote")).collect::<Vec<_>>().try_into().unwrap();
        let range = note.range();
        let original = &xml[range.clone()];
        assert_eq!(original.matches("suffixChar=\")\"").count(), 1);
        let adjusted = original.replace("suffixChar=\")\"", "suffixChar=\"]\"")
            .replace("suffixChar=\"41\"", "suffixChar=\"93\"");
        xml.replace_range(range, &adjusted);
        copy.start_file(entry.name(), zip::write::SimpleFileOptions::default()).unwrap();
        copy.write_all(xml.as_bytes()).unwrap();
    }
    copy.finish().unwrap().into_inner()
}

const TWO_PARAGRAPH_FOOTNOTE_RESTART_ROOT: &str = "JUEONY_G099_TWO_PARAGRAPH_FOOTNOTE_RESTART_ROOT";
const TWO_PARAGRAPH_FOOTNOTE_RESTART_PREFIX: &str = "jueony-g099-footnote-restart-";
const TWO_PARAGRAPH_FOOTNOTE_RESTART_PROBE: &str =
    "window::window_footnote_test::g099_root_two_paragraph_footnote_selection_restart_probe";

const THREE_PARAGRAPH_FOOTNOTE_RESTART_ROOT: &str = "JUEONY_G099_THREE_PARAGRAPH_FOOTNOTE_RESTART_ROOT";
const THREE_PARAGRAPH_FOOTNOTE_RESTART_PREFIX: &str = "jueony-g099-three-footnote-restart-";
const THREE_PARAGRAPH_FOOTNOTE_RESTART_PROBE: &str =
    "window::window_footnote_test::g099_root_three_paragraph_footnote_selection_restart_probe";

const FOUR_PARAGRAPH_FOOTNOTE_RESTART_ROOT: &str = "JUEONY_G099_FOUR_PARAGRAPH_FOOTNOTE_RESTART_ROOT";
const FOUR_PARAGRAPH_FOOTNOTE_RESTART_PREFIX: &str = "jueony-g099-four-footnote-restart-";
const FOUR_PARAGRAPH_FOOTNOTE_RESTART_PROBE: &str =
    "window::window_footnote_test::g099_root_four_paragraph_footnote_selection_restart_probe";

#[test]
#[ignore = "run with the two synthetic G099 footnote fixture formats"]
fn g099_root_two_paragraph_footnote_selection_restarts_in_both_formats() {
    window_tabs_test::on_ignored_worker_desktop(
        "g099_root_two_paragraph_footnote_selection_restarts_in_both_formats", || {
            run_g099_footnote_selection_restart(
                2, TWO_PARAGRAPH_FOOTNOTE_RESTART_ROOT,
                TWO_PARAGRAPH_FOOTNOTE_RESTART_PREFIX, TWO_PARAGRAPH_FOOTNOTE_RESTART_PROBE,
            );
        },
    );
}

#[test]
#[ignore = "run with both sealed three-paragraph G099 fixtures"]
fn g099_root_three_paragraph_footnote_selection_restarts_in_both_formats() {
    window_tabs_test::on_ignored_worker_desktop(
        "g099_root_three_paragraph_footnote_selection_restarts_in_both_formats", || {
            run_g099_footnote_selection_restart(
                3, THREE_PARAGRAPH_FOOTNOTE_RESTART_ROOT,
                THREE_PARAGRAPH_FOOTNOTE_RESTART_PREFIX, THREE_PARAGRAPH_FOOTNOTE_RESTART_PROBE,
            );
        },
    );
}

#[test]
#[ignore = "run with both sealed four-paragraph G099 fixtures"]
fn g099_root_four_paragraph_footnote_selection_restarts_in_both_formats() {
    window_tabs_test::on_ignored_worker_desktop(
        "g099_root_four_paragraph_footnote_selection_restarts_in_both_formats", || {
            run_g099_footnote_selection_restart(
                4, FOUR_PARAGRAPH_FOOTNOTE_RESTART_ROOT,
                FOUR_PARAGRAPH_FOOTNOTE_RESTART_PREFIX, FOUR_PARAGRAPH_FOOTNOTE_RESTART_PROBE,
            );
        },
    );
}

const EXTENDED_FOOTNOTE_ROOT: &str = "JUEONY_G099_EXTENDED_FOOTNOTE_RESTART_ROOT";
const EXTENDED_FOOTNOTE_PREFIX: &str = "g099-extended-footnote-";
const EXTENDED_FOOTNOTE_PROBE: &str = "window::window_footnote_test::g099_extended_footnote_restart_probe";

#[test]
#[ignore = "run with both sealed five-paragraph G099 fixtures"]
fn g099_extended_footnote_selection_restarts_in_both_formats() {
    window_tabs_test::on_ignored_worker_desktop("g099_extended_footnote_selection_restarts_in_both_formats", || {
        run_g099_footnote_selection_restart(5, EXTENDED_FOOTNOTE_ROOT, EXTENDED_FOOTNOTE_PREFIX, EXTENDED_FOOTNOTE_PROBE);
    });
}

#[test]
fn g099_extended_footnote_restart_probe() {
    if std::env::var_os(EXTENDED_FOOTNOTE_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(EXTENDED_FOOTNOTE_PROBE, || {
        run_g099_footnote_restart_child(5, EXTENDED_FOOTNOTE_ROOT, EXTENDED_FOOTNOTE_PREFIX);
    });
}

fn run_g099_footnote_selection_restart(lines: u8, child_root: &str, prefix: &str, probe: &str) {
    let variable = if lines == 5 { "JUEONY_G099_EXTENDED_FOOTNOTE_FIXTURES" }
        else if lines == 4 { "JUEONY_G099_FOUR_PARAGRAPH_FOOTNOTE_FIXTURES" }
        else { "JUEONY_G099_TWO_PARAGRAPH_FOOTNOTE_FIXTURES" };
    let fixtures = PathBuf::from(std::env::var_os(variable).unwrap());
    let root = tempfile::Builder::new().prefix(prefix).tempdir().unwrap();
    let (tag, _) = g099_footnote_restart_case(lines);
    let originals = ["hwp", "hwpx"].map(|ext| {
        let name = format!("root-{tag}-paragraph-note.{ext}");
        let source = fixtures.join(&name);
        let bytes = std::fs::read(&source).unwrap();
        let path = root.path().join(name);
        std::fs::write(&path, &bytes).unwrap();
        (path, source, bytes)
    });
    exercise_g099_footnote_selection_restart(root.path(), false, lines);
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", probe, "--nocapture"]).env(child_root, root.path()).output().unwrap();
    let stdout = String::from_utf8_lossy(&child.stdout);
    let stderr = String::from_utf8_lossy(&child.stderr);
    assert!(child.status.success() && stdout.contains("1 passed")
        && stderr.contains(&format!("hwp: restored; stale tab and replacement refused ({lines} paragraphs)"))
        && stderr.contains(&format!("hwpx: restored; stale tab and replacement refused ({lines} paragraphs)")), "{stdout} {stderr}");
    for (path, source, bytes) in originals {
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        assert_eq!(std::fs::read(source).unwrap(), bytes);
    }
}

#[test]
fn g099_root_two_paragraph_footnote_selection_restart_probe() {
    if std::env::var_os(TWO_PARAGRAPH_FOOTNOTE_RESTART_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(TWO_PARAGRAPH_FOOTNOTE_RESTART_PROBE, || {
        run_g099_footnote_restart_child(2, TWO_PARAGRAPH_FOOTNOTE_RESTART_ROOT, TWO_PARAGRAPH_FOOTNOTE_RESTART_PREFIX);
    });
}

#[test]
fn g099_root_three_paragraph_footnote_selection_restart_probe() {
    if std::env::var_os(THREE_PARAGRAPH_FOOTNOTE_RESTART_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(THREE_PARAGRAPH_FOOTNOTE_RESTART_PROBE, || {
        run_g099_footnote_restart_child(3, THREE_PARAGRAPH_FOOTNOTE_RESTART_ROOT, THREE_PARAGRAPH_FOOTNOTE_RESTART_PREFIX);
    });
}

#[test]
fn g099_root_four_paragraph_footnote_selection_restart_probe() {
    if std::env::var_os(FOUR_PARAGRAPH_FOOTNOTE_RESTART_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(FOUR_PARAGRAPH_FOOTNOTE_RESTART_PROBE, || {
        run_g099_footnote_restart_child(4, FOUR_PARAGRAPH_FOOTNOTE_RESTART_ROOT, FOUR_PARAGRAPH_FOOTNOTE_RESTART_PREFIX);
    });
}

fn run_g099_footnote_restart_child(lines: u8, variable: &str, prefix: &str) {
    let root = PathBuf::from(std::env::var_os(variable).unwrap()).canonicalize().unwrap();
    assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
    assert!(root.file_name().unwrap().to_string_lossy().starts_with(prefix));
    exercise_g099_footnote_selection_restart(&root, true, lines);
}

fn g099_footnote_restart_case(lines: u8) -> (&'static str, (usize, usize)) {
    match lines {
        2 => ("two", (11, 3)),
        3 => ("three", (16, 3)),
        4 => ("four", (24, 3)),
        5 => ("five", (35, 3)),
        _ => panic!("unsupported synthetic note paragraph count"),
    }
}

fn exercise_g099_footnote_selection_restart(root: &std::path::Path, restarted: bool, lines: u8) {
    use jueony_editor_native::workspaces::WorkspaceCommand;

    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    if !restarted {
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "각주 두 문단 선택" }).unwrap();
    }
    let window = Window::create().unwrap();
    let (state, hwnd) = (&window.state, window.hwnd);
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
    let close_tab = || unsafe {
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::CloseTab as usize)), None);
    };
    // The four-paragraph selection crosses all three separators and each astral scalar.
    let (tag, original_range) = g099_footnote_restart_case(lines);
    for ext in ["hwp", "hwpx"] {
        let path = root.join(format!("root-{tag}-paragraph-note.{ext}"));
        let bytes = std::fs::read(&path).unwrap();
        let mut reader = jueony_editor_native::open();
        let source = reader.open_document(&bytes).unwrap();
        let notes = reader.body_notes(source, Paragraph { section: 0, index: 0 }).unwrap();
        assert_eq!(notes.len(), usize::from(lines));
        let [first, second, ..] = notes.as_slice() else { panic!("original root note paragraphs") };
        assert_eq!(reader.body_note_text(source, *first), Ok("  가🙂다"));
        assert_eq!(reader.body_note_text(source, *second), Ok("라😀끝"));
        if lines == 3 {
            assert_eq!(reader.body_note_text(source, notes[2]), Ok("지원 범위 밖"));
        } else if lines == 4 {
            assert_eq!(reader.body_note_text(source, notes[2]), Ok("셋째 문단"));
            assert_eq!(reader.body_note_text(source, notes[3]), Ok("마🙂지막 줄"));
            assert_eq!(reader.four_paragraph_footnote_view(source, 0, *first).as_deref(),
                Ok("  가🙂다\r\n라😀끝\r\n셋째 문단\r\n마🙂지막 줄"));
        }
        let marker = reader.body_note_return_position(source, *first).unwrap();
        let open = || {
            state.open_document_path(hwnd, path.clone());
            unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
            state.preview.borrow_mut().return_from_story(marker);
        };
        let snapshot = || {
            let preview = state.preview.borrow();
            let (_, page) = preview.page_with_version().unwrap();
            assert_eq!(page.index, 0);
            assert!(!preview.has_unsaved_changes());
            (state.active_document_tab().unwrap(), preview.body_insertion().unwrap(), page.clone())
        };
        let show = |input, accept, switch_tab| {
            STORY_PARAGRAPH_LINES.set(Some(lines));
            NOTE_EXACT_REVERSE.set(input == Some(original_range));
            SWITCH_TAB_DURING_NOTE_VIEW.set(switch_tab);
            let range = exercise_story_modal_selection(&window, MenuCommand::EditFootnote, input, accept);
            STORY_PARAGRAPH_LINES.set(None);
            assert!(!NOTE_EXACT_REVERSE.replace(false));
            assert!(!SWITCH_TAB_DURING_NOTE_VIEW.replace(false));
            range
        };

        open();
        let original = snapshot();
        assert_eq!(original.1.1, marker);
        if !restarted {
            assert_eq!(show(None, false, false), (0, 0));
            assert_eq!(show(Some(original_range), true, false), original_range);
            assert_eq!(show(Some((0, 2)), false, false), (0, 2));
        } else {
            assert_eq!(show(None, false, false), original_range);
            let other = root.join(format!("other-tab.{ext}"));
            std::fs::write(&other, &bytes).unwrap();
            assert!(state.create_document_tab(hwnd, Some(other.clone())));
            let other_tab = state.active_document_tab().unwrap();
            assert_ne!(other_tab, original.0);
            state.change_tab_during_test_prompt(hwnd);
            assert_eq!(state.active_document_tab(), Some(original.0));
            state.preview.borrow_mut().return_from_story(marker);
            assert_eq!(show(Some((0, 2)), true, true), (0, 2));
            assert_eq!(state.active_document_tab(), Some(other_tab));
            close_tab();
            assert_eq!(state.active_document_tab(), Some(original.0));
            state.preview.borrow_mut().return_from_story(marker);
            assert_eq!(show(None, false, false), original_range);
            assert_eq!(std::fs::read(other).unwrap(), bytes);
        }
        assert_eq!(snapshot(), original);
        assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        close_tab();

        if restarted {
            let held = path.with_extension(format!("{ext}.saved-identity"));
            std::fs::rename(&path, &held).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            open();
            let replacement = snapshot();
            assert_eq!(show(None, false, false), (0, 0));
            assert_eq!(snapshot(), replacement);
            close_tab();
            let replaced = path.with_extension(format!("{ext}.same-bytes-replacement"));
            std::fs::rename(&path, replaced).unwrap();
            std::fs::rename(&held, &path).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            eprintln!("{ext}: restored; stale tab and replacement refused ({lines} paragraphs)");
        }
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}
