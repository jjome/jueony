use super::*;
use crate::clipboard::{ClipboardError, TextClipboard};
use jueony_editor_native::{DocumentFormat, Jueony, Paragraph, TextPosition, open};
use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, SendMessageW, WS_VISIBLE};

#[path = "window_private_clipboard_test.rs"]
pub(super) mod private_clipboard;

pub(super) struct ScriptedClipboard(pub &'static str);

impl TextClipboard for ScriptedClipboard {
    fn read(&mut self) -> std::result::Result<Option<String>, ClipboardError> {
        Ok(Some(self.0.to_owned()))
    }

    fn write(&mut self, _: &str) -> std::result::Result<(), ClipboardError> {
        Err(ClipboardError::TransferFailed)
    }
}

#[test]
fn n019_paste_menu_tracks_active_tab_protection_and_synthetic_clipboard() {
    use crate::clipboard::{PasteFormat, SYNTHETIC_PASTE_FORMAT};
    use crate::profile_directory::{ProfileArea, ProfileDirectory};
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};

    super::window_tabs_test::on_worker_desktop("n019_paste_menu_tracks_active_tab_protection_and_synthetic_clipboard", || {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("work");
        std::fs::create_dir(&root).unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&directory).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "N019 합성 업무" }).unwrap();
        let workspace = store.state().active_workspace().unwrap();
        store.set_work_root(workspace, Some(&root)).unwrap();
        let work_root = store.state().workspace(workspace).unwrap().work_root().unwrap();
        let policy = WorkspaceMutations::for_workspace(work_root, &directory, workspace).unwrap();

        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.load_view_profile(profile);
        state.enable_document_tabs(hwnd).unwrap();
        let mut editor = open();
        let first = root.join("first.hwp");
        let second = root.join("second.hwpx");
        let start = at(0, 0);
        let blank = editor.create_document().unwrap();
        let sample = editor.paste_body(blank, start, start, "합성 본문").unwrap().version;
        let host = editor.split_paragraph(sample, at(0, "합성 본문".len())).unwrap();
        editor.save_new_file(host.version, first.clone()).unwrap();
        let blank = editor.create_document().unwrap();
        editor.save_new_file(blank, second.clone()).unwrap();
        state.open_document_path(hwnd, first.clone());
        let first_tab = state.active_document_tab().unwrap();
        assert!(state.create_document_tab(hwnd, None));
        state.open_document_path(hwnd, second.clone());
        let second_tab = state.active_document_tab().unwrap();
        assert_ne!(first_tab, second_tab);
        let enabled = |formats: &'static [PasteFormat]| {
            SYNTHETIC_PASTE_FORMAT.set(Some(formats));
            super::window_tabs_test::edit_menu_enabled(hwnd, MenuCommand::Paste)
        };

        let relative = FolderRelativePath::parse(Path::new("second.hwpx")).unwrap();
        assert_eq!(state.preview.borrow().file_path(), Some(second.as_path()));
        for formats in [
            &[PasteFormat::Unicode],
            &[PasteFormat::Html],
            &[PasteFormat::Table],
        ] {
            assert!(enabled(formats), "editable HWPX at a body insertion point");
        }

        assert!(!enabled(&[PasteFormat::Rectangle]), "HWPX cannot accept the HWP rectangle format");
        assert!(!enabled(&[PasteFormat::Unicode, PasteFormat::Rectangle]));
        assert!(!enabled(&[]), "empty clipboard");
        assert!(enabled(&[PasteFormat::Unicode]));

        policy.protect_file(&relative, true).unwrap();
        assert!(!enabled(&[PasteFormat::Unicode]));
        state.cycle_document_tab(hwnd, true);
        assert_eq!(state.active_document_tab(), Some(first_tab));
        assert_eq!(state.preview.borrow().file_path(), Some(first.as_path()));
        state.preview.borrow_mut().return_from_story(start);
        assert!(!enabled(&[PasteFormat::Rectangle]), "HWP body host contains text");
        assert!(!enabled(&[PasteFormat::Table]), "table host contains text");
        {
            let mut preview = state.preview.borrow_mut();
            preview.move_horizontal(Direction::Right, true);
            assert_eq!(preview.text_snapshot().unwrap().anchor, Some(0));
            assert!(preview.body_insertion().is_err());
        }
        assert!(!enabled(&[PasteFormat::Rectangle]), "text selection blocks a rectangle");
        assert!(enabled(&[PasteFormat::Unicode]), "text selection accepts Unicode");
        assert!(!enabled(&[PasteFormat::Unicode, PasteFormat::Rectangle]),
            "the preferred rectangle blocks paste even with Unicode available");
        state.preview.borrow_mut().return_from_story(host.caret);
        assert!(enabled(&[PasteFormat::Rectangle]), "saved HWP with an empty body host");
        assert!(enabled(&[PasteFormat::Unicode, PasteFormat::Rectangle]));
        assert!(!enabled(&[]));
        state.cycle_document_tab(hwnd, true);
        assert_eq!(state.active_document_tab(), Some(second_tab));
        assert!(!enabled(&[PasteFormat::Unicode]));
        policy.protect_file(&relative, false).unwrap();
        assert!(enabled(&[PasteFormat::Unicode]));
        SYNTHETIC_PASTE_FORMAT.set(None);
    });
}

struct RejectedClipboard(std::result::Result<Option<String>, ClipboardError>);

impl TextClipboard for RejectedClipboard {
    fn read(&mut self) -> std::result::Result<Option<String>, ClipboardError> {
        self.0.clone()
    }

    fn write(&mut self, _: &str) -> std::result::Result<(), ClipboardError> {
        panic!("paste must not write to the clipboard")
    }
}

#[test]
fn native_cut_requires_both_formats_in_body_and_same_cell() {
    use crate::clipboard::SYNTHETIC_TEXT_CUT;
    use jueony_editor_native::{
        CellTextRange, CharacterFormat, DocumentSourceLocation, FontSlant, FontWeight, FormatBodyText,
        ReplaceCellText, TextRange,
    };

    on_test_desktop("ConfirmedTextCut", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let body = at(0, 0).paragraph;
        let plain = editor.paste_body(blank, at(0, 0), at(0, 0), "한🙂글").unwrap().version;
        let range = || TextRange { paragraph: body, bytes: 3..7 };
        let bold = editor.set_body_character_format(FormatBodyText {
            version: plain, range: range(), format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
        }).unwrap();
        let mut table_editor = open();
        let table = table_editor.open_document(include_bytes!("../tests/fixtures/nested-cell-search.hwpx")).unwrap();
        let cell = table_editor.source_locations(table).unwrap().find_map(|source| match source {
            DocumentSourceLocation::Cell(cell) if cell.column == 2 => Some(cell),
            _ => None,
        }).unwrap();
        let table = table_editor.replace_cell_text(ReplaceCellText {
            version: table, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "한🙂글",
        }).unwrap().version;
        let key = |key, control, shift| window_tabs_test::shortcut(state, hwnd, key, control, shift);

        let formats = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
        let original_body = formats.map(|(format, _)| editor.encode_document(bold, format).unwrap());
        let italic = editor.set_body_character_format(FormatBodyText {
            version: bold, range: range(), format: CharacterFormat { weight: None, slant: Some(FontSlant::Italic) },
        }).unwrap();
        for ((format, ext), body_bytes) in formats.into_iter().zip(original_body) {
            let sources = [
                (DocumentSourceLocation::Body(body), body_bytes),
                (DocumentSourceLocation::Cell(cell), table_editor.encode_document(table, format).unwrap()),
            ];
            for (location, source) in sources {
                let in_cell = matches!(location, DocumentSourceLocation::Cell(_));
                let path = scratch.path().join(format!("cut-{in_cell}.{ext}"));
                std::fs::write(&path, &source).unwrap();
                state.open_document_path(hwnd, path.clone());
                focus(hwnd);
                window.draw_initial_frame().unwrap();
                if in_cell {
                    window_tabs_test::click_table_cell(&window, cell.row, cell.column, false);
                    for _ in 0..4 { key(VK_LEFT.0, false, false); }
                }
                for _ in 0..2 { key(VK_RIGHT.0, false, false); }
                key(VK_LEFT.0, false, true);
                let snapshot = || {
                    let preview = state.preview.borrow();
                    let snap = preview.text_snapshot().unwrap();
                    (snap.paragraph, snap.text.to_owned(), snap.caret, snap.anchor, snap.version)
                };
                let before = snapshot();
                assert_eq!((before.0, before.1.as_str(), before.2, before.3), (location, "한🙂글", 3, Some(7)));
                let mut reopened = open();
                let baseline = reopened.open_document(&source).unwrap();
                let canonical = reopened.encode_document(baseline, format).unwrap();
                assert_eq!(reopened.text_cut_bold_runs(baseline, location, 3..7).unwrap(),
                    if in_cell { vec![] } else { vec![0..4] });
                for failure in [ClipboardError::Busy, ClipboardError::TransferFailed] {
                    SYNTHETIC_TEXT_CUT.set(Some(Err(failure)));
                    key(VK_X.0, true, false);
                    assert!(SYNTHETIC_TEXT_CUT.take().is_none(), "{ext} {location:?} clipboard was not called");
                    assert_eq!(snapshot(), before);
                    assert_eq!(std::fs::read(&path).unwrap(), source);
                }
                key(VK_Z.0, true, false);
                assert_eq!(snapshot(), before);
                SYNTHETIC_TEXT_CUT.set(Some(Ok(())));
                key(VK_X.0, true, false);
                assert!(SYNTHETIC_TEXT_CUT.take().is_none());
                let after = snapshot();
                assert_eq!((after.1.as_str(), after.2, after.3), ("한글", 3, None));
                assert_eq!(after.4.revision, before.4.revision + 1);
                let copy = scratch.path().join(format!("cut-{in_cell}-copy.{ext}"));
                state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                let cut_version = reopened.open_document(&std::fs::read(&copy).unwrap()).unwrap();
                let text = match location {
                    DocumentSourceLocation::Body(body) => reopened.paragraph(cut_version, body),
                    DocumentSourceLocation::Cell(cell) => reopened.cell_paragraph(cut_version, cell),
                };
                assert_eq!(text, Ok("한글"));
                key(VK_Z.0, true, false);
                let undone = scratch.path().join(format!("cut-{in_cell}-undo.{ext}"));
                state.preview.borrow_mut().save_new_file(undone.clone()).unwrap();
                assert_eq!(std::fs::read(undone).unwrap(), canonical);
                key(VK_Z.0, true, true);
                assert_eq!(snapshot().1, "한글");
                assert_eq!(std::fs::read(path).unwrap(), source);
            }
            let path = scratch.path().join(format!("unsupported.{ext}"));
            let source = editor.encode_document(italic, format).unwrap();
            std::fs::write(&path, &source).unwrap();
            state.open_document_path(hwnd, path.clone());
            focus(hwnd);
            key(VK_RIGHT.0, false, false);
            key(VK_RIGHT.0, false, false);
            key(VK_LEFT.0, false, true);
            let before = state.preview.borrow().paragraph_snapshot().unwrap().version;
            SYNTHETIC_TEXT_CUT.set(Some(Ok(())));
            key(VK_X.0, true, false);
            assert_eq!(SYNTHETIC_TEXT_CUT.take(), Some(Ok(())));
            let preview = state.preview.borrow();
            let selected = preview.text_snapshot().unwrap();
            assert_eq!((selected.version, selected.text, selected.caret, selected.anchor), (before, "한🙂글", 3, Some(7)));
            assert_eq!(std::fs::read(path).unwrap(), source);
            drop(preview);
            exercise_plain_body_span_cut(&window, scratch.path(), format, ext);
            println!("{ext}: confirmed body/cell and plain body-span cut, original preserved after failure and unsupported style");
        }
    });
}

fn exercise_plain_body_span_cut(window: &Window, directory: &std::path::Path, format: DocumentFormat, extension: &str) {
    use crate::clipboard::SYNTHETIC_TEXT_CUT;
    use jueony_editor_native::{CharacterFormat, FontWeight, FormatBodyText, TextRange};

    let hwnd = window.hwnd;
    let state = &window.state;
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let original = editor.paste_body(blank, at(0, 0), at(0, 0), "앞🙂\n\n끝뒤").unwrap().version;
    let start = at(0, "앞".len());
    let end = at(2, "끝".len());
    let source = editor.encode_document(original, format).unwrap();
    let path = directory.join(format!("plain-span.{extension}"));
    std::fs::write(&path, &source).unwrap();
    let select = |editor: &Jueony, version| {
        let (left, right) = (editor.caret_rect(version, start).unwrap(), editor.caret_rect(version, end).unwrap());
        let mut preview = state.preview.borrow_mut();
        let drag = preview.begin_text_drag(right.x, right.y + right.height / 2.0).unwrap();
        assert!(preview.extend_text_drag(drag, left.x, left.y + left.height / 2.0));
        assert!(preview.has_body_span());
        state.sync_active_tsf(&mut preview);
    };
    let opened = editor.open_document(&source).unwrap();
    state.open_document_path(hwnd, path.clone());
    focus(hwnd);
    select(&editor, opened);
    let snapshot = || {
        let preview = state.preview.borrow();
        let current = preview.paragraph_snapshot().unwrap();
        (current.version, current.paragraph, current.caret, preview.body_span_fragments().to_vec())
    };
    let baseline = snapshot();
    assert_eq!((baseline.1, baseline.2), (start.paragraph, start.byte));
    let exact = state.preview.borrow().reference_editor().body_span_cut_text(baseline.0, start, end).unwrap();
    assert_eq!(exact, "🙂\r\n\r\n끝");
    assert!(state.preview.borrow().can_cut_selected_body_span());

    let key = |vk| window_tabs_test::shortcut(state, hwnd, vk, true, false);
    for failure in [ClipboardError::Busy, ClipboardError::TransferFailed] {
        SYNTHETIC_TEXT_CUT.set(Some(Err(failure)));
        key(VK_X.0);
        assert!(SYNTHETIC_TEXT_CUT.take().is_none());
        assert_eq!(snapshot(), baseline);
    }
    let checks = std::cell::Cell::new(0);
    SYNTHETIC_TEXT_CUT.set(Some(Ok(())));
    state.preview.borrow_mut().clipboard_with_tab_guard(ClipboardCommand::Cut,
        &mut WindowsClipboard(hwnd), || {
            let previous = checks.replace(checks.get() + 1);
            previous == 0
        });
    assert_eq!(checks.get(), 2);
    assert!(SYNTHETIC_TEXT_CUT.take().is_none());
    assert_eq!(snapshot(), baseline);

    let moved = directory.join(format!("plain-span-old.{extension}"));
    std::fs::rename(&path, &moved).unwrap();
    std::fs::copy(&moved, &path).unwrap();
    SYNTHETIC_TEXT_CUT.set(Some(Ok(())));
    key(VK_X.0);
    assert_eq!(SYNTHETIC_TEXT_CUT.take(), Some(Ok(())));
    assert_eq!(snapshot(), baseline);
    std::fs::remove_file(&path).unwrap();
    std::fs::rename(moved, &path).unwrap();
    key(VK_Z.0);
    assert_eq!(snapshot(), baseline);

    SYNTHETIC_TEXT_CUT.set(Some(Ok(())));
    key(VK_X.0);
    assert!(SYNTHETIC_TEXT_CUT.take().is_none());
    let cut = snapshot();
    assert_eq!(cut.0.revision, baseline.0.revision + 1);
    assert_eq!((cut.1, cut.2), (start.paragraph, start.byte));
    assert!(cut.3.is_empty());
    let cut_path = directory.join(format!("plain-span-cut.{extension}"));
    state.preview.borrow_mut().save_new_file(cut_path.clone()).unwrap();
    let cut_copy = editor.open_file(cut_path).unwrap();
    assert_eq!(editor.paragraph(cut_copy, start.paragraph), Ok("앞뒤"));
    assert!(editor.paragraph(cut_copy, at(1, 0).paragraph).is_err());
    key(VK_Z.0);
    let undone = snapshot();
    let serialized = state.preview.borrow().reference_editor().encode_document(undone.0, format).unwrap();
    assert_eq!(serialized, editor.encode_document(opened, format).unwrap());
    key(VK_Z.0);
    assert_eq!(snapshot(), undone);
    // 다시 실행 is Ctrl+Shift+Z; Ctrl+Y is Hangul's 한 줄 지우기.
    window_tabs_test::shortcut(state, hwnd, VK_Z.0, true, true);
    assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, "앞뒤");
    assert_eq!(std::fs::read(&path).unwrap(), source);

    let rich = editor.set_body_character_format(FormatBodyText {
        version: original, range: TextRange { paragraph: start.paragraph, bytes: start.byte.."앞🙂".len() },
        format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
    }).unwrap();
    let rich = editor.encode_document(rich, format).unwrap();
    let rich_path = directory.join(format!("rich-span.{extension}"));
    std::fs::write(&rich_path, &rich).unwrap();
    let reopened = editor.open_document(&rich).unwrap();
    state.open_document_path(hwnd, rich_path.clone());
    focus(hwnd);
    select(&editor, reopened);
    assert!(!state.preview.borrow().can_cut_selected_body_span());
    let before = snapshot();
    SYNTHETIC_TEXT_CUT.set(Some(Ok(())));
    key(VK_X.0);
    assert_eq!(SYNTHETIC_TEXT_CUT.take(), Some(Ok(())));
    assert_eq!(snapshot(), before);
    assert_eq!(std::fs::read(rich_path).unwrap(), rich);
}

#[test]
fn native_paste_rejection_preserves_reverse_selection_in_body_and_cell() {
    use jueony_editor_native::{CellTextRange, DocumentSourceLocation, ReplaceCellText};

    on_test_desktop("PastePreservation", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let mut table_editor = open();
        let blank = editor.create_document().unwrap();
        let body = at(0, 0).paragraph;
        let version = editor.paste_body(blank, at(0, 0), at(0, 0), "한🙂글").unwrap().version;
        let table = table_editor.open_document(include_bytes!("../tests/fixtures/nested-cell-search.hwpx")).unwrap();
        let cell = table_editor.source_locations(table).unwrap().find_map(|source| match source {
            DocumentSourceLocation::Cell(cell) if cell.column == 2 => Some(cell),
            _ => None,
        }).unwrap();
        let table = table_editor.replace_cell_text(ReplaceCellText {
            version: table, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "한🙂글",
        }).unwrap().version;
        let oversized = "🙂".repeat(512 * 1024);

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original_body = editor.encode_document(version, format).unwrap();
            assert!(editor.paste_body(blank, at(0, 0), at(0, 0), "오래된 대상").is_err());
            assert_eq!(editor.encode_document(version, format).unwrap(), original_body);

            for (location, source) in [
                (DocumentSourceLocation::Body(body), original_body),
                (DocumentSourceLocation::Cell(cell), table_editor.encode_document(table, format).unwrap()),
            ] {
                let in_cell = matches!(location, DocumentSourceLocation::Cell(_));
                let path = scratch.path().join(format!("paste-{in_cell}.{ext}"));
                std::fs::write(&path, &source).unwrap();
                state.open_document_path(hwnd, path.clone());
                focus(hwnd);
                window.draw_initial_frame().unwrap();
                let key = |key, control, shift| window_tabs_test::shortcut(state, hwnd, key, control, shift);
                if in_cell {
                    window_tabs_test::click_table_cell(&window, cell.row, cell.column, false);
                    for _ in 0..4 { key(VK_LEFT.0, false, false); }
                }
                for _ in 0..2 { key(VK_RIGHT.0, false, false); }
                key(VK_LEFT.0, false, true);
                let current = || {
                    let preview = state.preview.borrow();
                    let snap = preview.text_snapshot().unwrap();
                    (snap.paragraph, snap.text.to_owned(), snap.caret, snap.anchor, snap.version)
                };
                let before = current();
                assert_eq!((before.0, before.1.as_str(), before.2, before.3),
                    (location, "한🙂글", 3, Some(7)));

                let reject = |payload| {
                    state.preview.borrow_mut().clipboard(ClipboardCommand::Paste, &mut RejectedClipboard(payload));
                    assert_eq!(current(), before);
                    assert_eq!(std::fs::read(&path).unwrap(), source);
                    state.paint(hwnd);
                    assert_eq!(state.paint_error.get(), None);
                };
                reject(Err(ClipboardError::UnsupportedFormat));
                reject(Err(ClipboardError::Busy));
                reject(Ok(Some("잘못\0된".to_owned())));
                reject(Ok(Some(oversized.clone())));
                reject(Ok(None));
                if in_cell { reject(Ok(Some("한\r\n줄".to_owned()))); }
                key(VK_Z.0, true, false);
                assert_eq!(current(), before);

                state.scripted_paste.set(Some("새🚀"));
                key(VK_V.0, true, false);
                let after = current();
                assert_eq!((after.0, after.1.as_str(), after.2, after.3), (location, "한새🚀글", 10, None));
                assert_eq!(after.4.revision, before.4.revision + 1);
                let save = || {
                    unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Save as usize)), None) };
                    let mut reopened = open();
                    let version = reopened.open_document(&std::fs::read(&path).unwrap()).unwrap();
                    if in_cell { reopened.cell_paragraph(version, cell).unwrap().to_owned() }
                    else { reopened.paragraph(version, body).unwrap().to_owned() }
                };
                assert_eq!(save(), "한새🚀글");
                key(VK_Z.0, true, false);
                assert_eq!(save(), "한🙂글");
                state.paint(hwnd);
                assert_eq!(state.paint_error.get(), None);
                println!("{ext}, cell={in_cell}: rejected paste preserved reverse selection, original bytes and Undo; Unicode replacement and Undo reopened");
            }
        }
    });
}

struct FocusPeer(HWND);

#[test]
fn native_html_clipboard_replaces_one_body_selection_in_both_formats() {
    use crate::clipboard::{SYNTHETIC_HTML, synthetic_html};
    use jueony_editor_native::{DocumentError, FontWeight, TextRange};

    on_test_desktop("HtmlClipboard", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let version = editor.paste_body(blank, at(0, 0), at(0, 0), "한🙂글").unwrap().version;
        let body = at(0, 0).paragraph;
        let range = |start, end| TextRange { paragraph: body, bytes: start..end };
        let runs = [("가", false), ("🚀", true), ("나", false)];
        let send = |bytes| {
            SYNTHETIC_HTML.set(Some(bytes));
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Paste as usize)), None) };
            assert!(SYNTHETIC_HTML.take().is_none());
        };
        let key = |key, control, shift| window_tabs_test::shortcut(state, hwnd, key, control, shift);

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = editor.encode_document(version, format).unwrap();
            assert_eq!(editor.paste_inline_body(blank, range(3, 7), &runs), Err(DocumentError::StaleVersion));
            assert_eq!(editor.paste_inline_body(version, range(4, 7), &runs), Err(DocumentError::InvalidRange));
            assert_eq!(editor.encode_document(version, format).unwrap(), original);
            for reverse in [false, true] {
                let path = scratch.path().join(format!("html-{reverse}.{ext}"));
                std::fs::write(&path, &original).unwrap();
                state.open_document_path(hwnd, path.clone());
                focus(hwnd);
                window.draw_initial_frame().unwrap();
                key(VK_RIGHT.0, false, false);
                if reverse {
                    key(VK_RIGHT.0, false, false);
                    key(VK_LEFT.0, false, true);
                } else {
                    key(VK_RIGHT.0, false, true);
                }
                let snapshot = || {
                    let preview = state.preview.borrow();
                    let text = preview.text_snapshot().unwrap();
                    (text.text.to_owned(), text.caret, text.anchor, text.version)
                };
                let before = snapshot();
                assert_eq!((before.0.as_str(), before.1, before.2),
                    if reverse { ("한🙂글", 3, Some(7)) } else { ("한🙂글", 7, Some(3)) });
                let mut bad_utf8 = synthetic_html("<b>🚀</b>");
                let invalid = bad_utf8.iter().position(|&byte| byte == 0xf0).unwrap();
                bad_utf8[invalid] = 0xff;
                for payload in [
                    synthetic_html("<b>잘린"),
                    bad_utf8,
                    synthetic_html("<table><tr><td>거절</td></tr></table>"),
                    synthetic_html("<img src='https://invalid.example/img'/>"),
                    vec![0; 256 * 1024 + 1],
                ] {
                    send(payload);
                    assert_eq!(snapshot(), before);
                    assert_eq!(std::fs::read(&path).unwrap(), original);
                    state.paint(hwnd);
                    assert_eq!(state.paint_error.get(), None);
                }
                key(VK_Z.0, true, false);
                assert_eq!(snapshot(), before);
                send(synthetic_html("<p>가<strong>&#x1F680;</strong><script src='https://invalid.example/'>bad()</script><img src='https://invalid.example/img'/>&hellip;</p>"));
                let after = snapshot();
                assert_eq!((after.0.as_str(), after.1, after.2), ("한가🚀…글", 13, None));
                assert_eq!(after.3.revision, before.3.revision + 1);
                let mut reopened = open();
                let check_saved = |reopened: &mut Jueony, expected, offsets: &[(usize, FontWeight)]| {
                    assert_saved(&window, reopened, &path, &[expected]);
                    let version = reopened.open_document(&std::fs::read(&path).unwrap()).unwrap();
                    for &(offset, weight) in offsets {
                        assert_eq!(reopened.body_character_format_at(version, at(0, offset)).unwrap().weight, weight);
                    }
                };
                let expected = [(0, FontWeight::Regular), (3, FontWeight::Regular), (6, FontWeight::Bold),
                    (10, FontWeight::Regular), (13, FontWeight::Regular)];
                check_saved(&mut reopened, "한가🚀…글", &expected);
                key(VK_Z.0, true, false);
                check_saved(&mut reopened, "한🙂글", &[(3, FontWeight::Regular)]);
                key(VK_Z.0, true, false);
                assert_eq!(snapshot().0, "한🙂글");
                key(VK_Z.0, true, true);
                check_saved(&mut reopened, "한가🚀…글", &expected);
                println!("{ext}: Paste command, reverse={reverse}, UTF-8 rejection and entity readback with Undo/Redo");
            }
        }
    });
}

#[test]
fn native_html_clipboard_preserves_unsupported_cell_and_body_span() {
    use crate::clipboard::{SYNTHETIC_HTML, synthetic_html};
    use jueony_editor_native::DocumentSourceLocation;

    on_test_desktop("HtmlClipboardTargets", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let body = editor.paste_body(blank, at(0, 0), at(0, 0), "앞🙂\n뒤").unwrap().version;
        let table = editor.open_document(include_bytes!("../tests/fixtures/nested-cell-search.hwpx")).unwrap();
        let cell = editor.source_locations(table).unwrap().find_map(|source| match source {
            DocumentSourceLocation::Cell(cell) if cell.column == 2 => Some(cell),
            _ => None,
        }).unwrap();
        let key = |key, control, shift| window_tabs_test::shortcut(state, hwnd, key, control, shift);
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for (version, in_cell) in [(table, true), (body, false)] {
                let path = scratch.path().join(format!("unsupported-{in_cell}.{ext}"));
                let original = editor.encode_document(version, format).unwrap();
                std::fs::write(&path, &original).unwrap();
                state.open_document_path(hwnd, path.clone());
                focus(hwnd);
                window.draw_initial_frame().unwrap();
                if in_cell {
                    window_tabs_test::click_table_cell(&window, cell.row, cell.column, false);
                } else {
                    for _ in 0..3 { key(VK_RIGHT.0, false, true); }
                }
                let current = || {
                    let preview = state.preview.borrow();
                    let snap = preview.text_snapshot().unwrap();
                    (snap.paragraph, snap.text.to_owned(), snap.caret, snap.anchor, snap.version,
                        preview.body_span_fragments().to_vec())
                };
                let before = current();
                if in_cell {
                    assert_eq!(before.0, DocumentSourceLocation::Cell(cell));
                } else {
                    assert_eq!(before.0, DocumentSourceLocation::Body(at(1, 0).paragraph));
                    assert!(!before.5.is_empty());
                }
                SYNTHETIC_HTML.set(Some(synthetic_html("<b>바뀌면 안 됨</b>")));
                unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Paste as usize)), None) };
                assert!(SYNTHETIC_HTML.take().is_none());
                assert_eq!(current(), before);
                key(VK_Z.0, true, false);
                assert_eq!(current(), before);
                assert_eq!(std::fs::read(&path).unwrap(), original);
            }
        }
    });
}

impl Drop for FocusPeer {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

fn focus(hwnd: HWND) {
    let _ = unsafe { SetFocus(Some(hwnd)) };
    assert_eq!(unsafe { GetFocus() }, hwnd);
}

fn at(index: usize, byte: usize) -> TextPosition {
    TextPosition { paragraph: Paragraph { section: 0, index }, byte }
}

fn assert_saved(window: &Window, editor: &mut Jueony, path: &std::path::Path, expected: &[&str]) {
    unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Save as usize)), None) };
    let version = editor.open_document(&std::fs::read(path).unwrap()).unwrap();
    for (index, text) in expected.iter().enumerate() {
        assert_eq!(editor.paragraph(version, at(index, 0).paragraph), Ok(*text));
    }
    assert!(editor.paragraph(version, at(expected.len(), 0).paragraph).is_err());
}

#[test]
fn native_shift_selection_across_a_paginated_body_and_undo() {
    on_test_desktop("BodySpanPage", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let original = ["앞🙂"; 96];
        let blank = editor.create_document().unwrap();
        let full = editor.paste_body(blank, at(0, 0), at(0, 0), &original.join("\n")).unwrap().version;

        for (name, format) in [("pages.hwp", DocumentFormat::Hwp), ("pages.hwpx", DocumentFormat::Hwpx)] {
            let path = scratch.path().join(name);
            let bytes = editor.encode_document(full, format).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            let next = (1..original.len()).find(|index| {
                editor.caret_rect(reopened, at(*index, 0)).unwrap().page_index == 1
            }).expect("fixture must naturally paginate");
            let start = at(next - 1, "앞".len());
            let hit = editor.caret_rect(reopened, start).unwrap();
            assert_eq!(hit.page_index, 0);
            std::fs::write(&path, bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            state.view.set(View::fit());
            focus(hwnd);
            window.draw_initial_frame().unwrap();
            let (width, height) = state.document_viewport(hwnd).unwrap();
            let page = state.view.get().page(width, height, state.preview.borrow().sheet());
            let scale = f64::from(dpi(hwnd)) / 96.0;
            let x = ((f64::from(page.left) + hit.x * f64::from(page.zoom)) * scale).round() as u16
                + state.document_client_left(hwnd) as u16;
            let y = ((f64::from(page.top) + (hit.y + hit.height / 2.0) * f64::from(page.zoom)) * scale)
                .round() as u16 + state.tab_height.get() as u16;
            let point = LPARAM(((y as isize) << 16) | x as isize);
            unsafe {
                SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
            }
            let selection = || {
                let preview = state.preview.borrow();
                let snapshot = preview.paragraph_snapshot().unwrap();
                let position = TextPosition { paragraph: snapshot.paragraph, byte: snapshot.caret };
                (position, preview.page().unwrap().index, snapshot.version)
            };
            let (_, _, version) = selection();
            assert_eq!(selection(), (start, 0, version), "{name}");
            let shift = |key| window_tabs_test::shortcut(state, hwnd, key, false, true);
            for _ in 0..3 { shift(VK_RIGHT.0); }
            assert_eq!(selection(), (at(next, "앞".len()), 1, version), "{name}");
            state.paint(hwnd);
            assert_eq!(state.paint_error.get(), None, "{name}");
            assert_eq!(state.renderer.borrow().search_highlight_count(), 1, "{name}");
            shift(VK_LEFT.0);
            shift(VK_LEFT.0);
            assert_eq!(selection(), (at(next - 1, "앞🙂".len()), 0, version), "{name}");
            shift(VK_RIGHT.0);
            shift(VK_RIGHT.0);
            window_tabs_test::shortcut(state, hwnd, VK_DELETE.0, false, false);
            assert_saved(&window, &mut editor, &path, &original[..original.len() - 1]);
            window_tabs_test::shortcut(state, hwnd, VK_Z.0, true, false);
            assert_saved(&window, &mut editor, &path, &original);
            println!("{name}: keyboard selection crossed a naturally paginated body, then Delete and Undo survived reopening");
            exercise_stationary_body_drag(&window, &editor, reopened, next, &path);
            println!("{name}: a held Win32 body drag scrolled and crossed the natural page boundary in both directions");
        }
    });
}

fn exercise_stationary_body_drag(
    window: &Window, editor: &Jueony, geometry: DocumentVersion, split: usize, path: &std::path::Path,
) {
    #[derive(Default)]
    struct CapturedText(Option<String>);
    impl TextClipboard for CapturedText {
        fn read(&mut self) -> std::result::Result<Option<String>, ClipboardError> {
            Err(ClipboardError::TransferFailed)
        }

        fn write(&mut self, text: &str) -> std::result::Result<(), ClipboardError> {
            self.0 = Some(text.to_owned());
            Ok(())
        }
    }

    fn mouse_point(x: i32, y: i32) -> LPARAM {
        LPARAM(((y as u16 as isize) << 16) | x as u16 as isize)
    }

    let hwnd = window.hwnd;
    let state = &window.state;
    let source = std::fs::read(path).unwrap();
    let selection = || {
        let preview = state.preview.borrow();
        let snapshot = preview.paragraph_snapshot().unwrap();
        let caret = TextPosition { paragraph: snapshot.paragraph, byte: snapshot.caret };
        (caret, preview.page().unwrap().index, snapshot.version)
    };
    let selected_text = || {
        let mut captured = CapturedText::default();
        state.preview.borrow_mut().clipboard_with_tab_guard(ClipboardCommand::Copy, &mut captured, || true);
        captured.0
    };
    let body_point = |position| {
        let hit = editor.caret_rect(geometry, position).unwrap();
        assert_eq!(hit.page_index, selection().1);
        let (width, height) = state.document_viewport(hwnd).unwrap();
        let projected = state.view.get().page(width, height, state.preview.borrow().sheet());
        let scale = dpi(hwnd) as f64 / 96.0;
        let x = ((f64::from(projected.left) + hit.x * f64::from(projected.zoom)) * scale).round() as i32
            + state.document_client_left(hwnd);
        let y = ((f64::from(projected.top) + (hit.y + hit.height / 2.0) * f64::from(projected.zoom))
            * scale).round() as i32 + state.tab_height.get() as i32;
        (x, y)
    };
    let send = |message, input, point| unsafe {
        SendMessageW(hwnd, message, Some(WPARAM(input)), Some(point))
    };
    let tick = || {
        send(WM_TIMER, BODY_DRAG_EDGE_TIMER, LPARAM(0));
    };
    let edge_point = |x, direction| {
        let (_, height) = state.document_viewport(hwnd).unwrap();
        let y = match direction {
            PageDirection::Previous => 4.0,
            PageDirection::Next => height - STATUS_HEIGHT - 4.0,
        };
        mouse_point(x, (y * dpi(hwnd) as f32 / 96.0).round() as i32 + state.tab_height.get() as i32)
    };

    focus(hwnd);
    state.navigate_document_page(hwnd, PageDirection::Previous);
    assert_eq!(selection().1, 0);
    // Actual-size scroll proves that a stationary pointer scrolls before turning a page.
    let mut actual = View::fit();
    actual.actual_size();
    state.view.set(actual);
    let first = at(0, "앞".len());
    let (x, y) = body_point(first);
    send(WM_LBUTTONDOWN, MK_LBUTTON, mouse_point(x, y));
    assert_eq!(selection().0, first);
    send(WM_MOUSEMOVE, MK_LBUTTON, edge_point(x, PageDirection::Next));
    assert!(state.body_drag_edge.get().is_some(), "bottom edge should arm while captured");
    tick();
    assert_eq!(selection().1, 0, "first tick should scroll within this page");
    assert!(state.view.get() != actual, "stationary pointer must scroll actual-size paper");
    assert!(!state.preview.borrow().body_span_fragments().is_empty());
    send(WM_CANCELMODE, 0, LPARAM(0));
    let cancelled = selection();
    let scroll = state.view.get();
    assert!(state.body_drag_edge.get().is_none());
    assert_ne!(unsafe { GetCapture() }, hwnd);
    tick();
    assert_eq!(selection(), cancelled);
    assert!(state.view.get() == scroll);

    state.view.set(View::fit());
    let previous = at(split - 1, "앞".len());
    let next = at(split, "앞".len());
    let version = selection().2;
    for (anchor, expected, from, to, direction) in [
        (previous, next, 0, 1, PageDirection::Next),
        (next, previous, 1, 0, PageDirection::Previous),
    ] {
        assert_eq!(selection().1, from);
        let (x, y) = body_point(anchor);
        send(WM_LBUTTONDOWN, MK_LBUTTON, mouse_point(x, y));
        assert_eq!(selection(), (anchor, from, version));
        assert_eq!(unsafe { GetCapture() }, hwnd);
        let edge = edge_point(x, direction);
        send(WM_MOUSEMOVE, MK_LBUTTON, edge);
        assert!(state.body_drag_edge.get().is_some());
        assert_eq!(selection().1, from, "fresh mouse move should only arm the edge timer");
        for _ in 0..3 {
            tick();
            if selection().1 == to {
                break;
            }
        }
        assert_eq!(selection(), (expected, to, version), "exact endpoint after {direction:?}");
        assert_eq!(unsafe { GetCapture() }, hwnd, "capture must span the page turn");
        assert_eq!(selected_text().as_deref(), Some("🙂\r\n앞"), "fixed anchor after {direction:?}");
        state.paint(hwnd);
        assert_eq!(state.paint_error.get(), None);
        assert!(!state.preview.borrow().body_span_fragments().is_empty());
        assert!(state.renderer.borrow().search_highlight_count() > 0);

        // Normal pointer movement on the adjacent page must continue the same cross-page selection.
        let extended = match direction {
            PageDirection::Next => at(split + 1, "앞".len()),
            PageDirection::Previous => at(split - 2, "앞".len()),
        };
        let (x, y) = body_point(extended);
        let inside = mouse_point(x, y);
        send(WM_MOUSEMOVE, MK_LBUTTON, inside);
        assert!(state.body_drag_edge.get().is_none());
        assert_eq!(selection(), (extended, to, version));
        assert_eq!(selected_text().as_deref(), Some("🙂\r\n앞🙂\r\n앞"));
        send(WM_LBUTTONUP, 0, inside);
        assert_ne!(unsafe { GetCapture() }, hwnd);
        tick();
        assert_eq!(selection(), (extended, to, version));
    }
    assert_eq!(std::fs::read(path).unwrap(), source, "selection must leave the source untouched");
}

#[test]
fn native_reverse_body_span_paste_and_focus_loss_roundtrip_both_formats() {
    on_test_desktop("BodySpanPasteFocus", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let peer = FocusPeer(unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Paste focus peer"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0, 0, 200, 100, None, None, None, None)
        }.unwrap());

        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let original_text = ["앞🙂", "중간 한글", "끝뒤"];
        let blank = editor.create_document().unwrap();
        let original = editor.paste_body(blank, at(0, 0), at(0, 0), &original_text.join("\n")).unwrap().version;
        let start = at(0, "앞".len());
        let end = at(2, "끝".len());
        let inserted = "새🚀\r\n줄📝\r";
        let pasted_text = ["앞새🚀", "줄📝", "뒤"];

        for (name, format) in [("focus.hwp", DocumentFormat::Hwp), ("focus.hwpx", DocumentFormat::Hwpx)] {
            let path = scratch.path().join(name);
            let bytes = editor.encode_document(original, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            let rects = [start, end, at(1, 0)].map(|position| editor.caret_rect(reopened, position).unwrap());
            state.open_document_path(hwnd, path.clone());
            focus(hwnd);
            window.draw_initial_frame().unwrap();
            let point = |rect: BodyCaretRect| {
                let (width, height) = state.document_viewport(hwnd).unwrap();
                let page = state.view.get().page(width, height, state.preview.borrow().sheet());
                let scale = f64::from(dpi(hwnd)) / 96.0;
                let x = ((f64::from(page.left) + rect.x * f64::from(page.zoom)) * scale).round() as u16
                    + state.document_client_left(hwnd) as u16;
                let y = ((f64::from(page.top) + (rect.y + rect.height / 2.0) * f64::from(page.zoom)) * scale)
                    .round() as u16 + state.tab_height.get() as u16;
                LPARAM(((y as isize) << 16) | x as isize)
            };
            let begin_drag = || unsafe {
                SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point(rects[1])));
                SendMessageW(hwnd, WM_MOUSEMOVE, Some(WPARAM(1)), Some(point(rects[0])));
            };
            let key = |key, ctrl| window_tabs_test::shortcut(state, hwnd, key, ctrl, false);
            let version = || state.preview.borrow().paragraph_snapshot().unwrap().version;
            let assert_caret = |expected: TextPosition| {
                let preview = state.preview.borrow();
                let snapshot = preview.paragraph_snapshot().unwrap();
                assert_eq!((snapshot.paragraph, snapshot.caret), (expected.paragraph, expected.byte), "{name}");
            };
            let fragments = || state.preview.borrow().body_span_fragments().to_vec();

            let original_version = version();
            begin_drag();
            assert!(state.text_drag.get().is_some(), "{name}");
            assert_caret(start);
            let selected = fragments();
            assert_eq!(selected.iter().map(|fragment| fragment.utf16.len()).sum::<usize>(),
                "🙂중간 한글끝".encode_utf16().count(), "{name}");
            focus(peer.0);
            assert!(state.text_drag.get().is_none(), "{name}");
            assert_ne!(unsafe { GetCapture() }, hwnd, "{name}");
            focus(hwnd);
            // A queued mouse move after focus loss must not resume the old drag.
            unsafe { SendMessageW(hwnd, WM_MOUSEMOVE, Some(WPARAM(1)), Some(point(rects[2]))) };
            assert_caret(start);
            assert_eq!(fragments(), selected, "{name}");
            assert_eq!(version(), original_version, "{name}");
            state.paint(hwnd);
            assert_eq!(state.paint_error.get(), None, "{name}");
            assert!(state.renderer.borrow().search_highlight_count() >= 3, "{name}");

            state.scripted_paste.set(Some("불량\0클립보드"));
            key(VK_V.0, true);
            assert_eq!(version(), original_version, "{name}");
            assert_eq!(fragments(), selected, "{name}");

            state.scripted_paste.set(Some(inserted));
            key(VK_V.0, true);
            assert_caret(at(2, 0));
            assert_eq!(version().revision, original_version.revision + 1, "{name}");
            assert_saved(&window, &mut editor, &path, &pasted_text);
            key(VK_Z.0, true);
            assert_saved(&window, &mut editor, &path, &original_text);

            begin_drag();
            unsafe { SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point(rects[0]))) };
            assert_eq!(fragments(), selected, "{name}");
            let before_delete = version();
            key(VK_DELETE.0, false);
            assert_caret(start);
            let deleted = version();
            assert_eq!(deleted.revision, before_delete.revision + 1, "{name}");
            focus(peer.0);
            focus(hwnd);
            assert_eq!(version(), deleted, "{name}");
            assert_caret(start);
            state.paint(hwnd);
            assert_eq!(state.paint_error.get(), None, "{name}");
            assert!(fragments().is_empty(), "{name}");
            key(VK_V.0, true);
            assert_caret(at(2, 0));
            assert_eq!(version().revision, deleted.revision + 1, "{name}");
            assert_saved(&window, &mut editor, &path, &pasted_text);
            key(VK_Z.0, true);
            assert_saved(&window, &mut editor, &path, &["앞뒤"]);
            key(VK_Z.0, true);
            assert_saved(&window, &mut editor, &path, &original_text);

            // Click within the final paragraph and extend the selection using only Shift+Left.
            unsafe {
                SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point(rects[1])));
                SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point(rects[1])));
            }
            assert_caret(end);
            let before_keyboard = version();
            let select_left = || window_tabs_test::shortcut(state, hwnd, VK_LEFT.0, false, true);
            for _ in 0..("🙂중간 한글끝".chars().count() + 2) {
                select_left();
            }
            assert_caret(start);
            assert_eq!(fragments(), selected, "{name}");
            select_left();
            select_left(); // At the document start, a further key must preserve the anchor.
            assert_caret(at(0, 0));
            window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, true);
            assert_caret(start);
            assert_eq!(fragments(), selected, "{name}");
            assert_eq!(version(), before_keyboard, "{name}");

            let wheel = |delta: i16, modifiers: usize| unsafe {
                SendMessageW(hwnd, WM_MOUSEWHEEL, Some(WPARAM((usize::from(delta as u16) << 16) | modifiers)), None);
            };
            let page_top = || {
                let (width, height) = state.document_viewport(hwnd).unwrap();
                state.view.get().page(width, height, state.preview.borrow().sheet()).top
            };
            let prior_view = state.view.get();
            wheel(24_000, MK_CONTROL);
            wheel(24_000, 0);
            let top = page_top();
            wheel(-24_000, 0);
            let bottom = page_top();
            assert!(bottom < top, "{name}");
            wheel(-24_000, 0);
            assert_eq!(page_top(), bottom, "{name}");
            assert_eq!(fragments(), selected, "{name}");
            assert_eq!(version(), before_keyboard, "{name}");
            wheel(24_000, 0);
            assert_eq!(page_top(), top, "{name}");
            state.view.set(prior_view);
            key(VK_DELETE.0, false);
            assert_saved(&window, &mut editor, &path, &["앞뒤"]);
            key(VK_Z.0, true);
            assert_saved(&window, &mut editor, &path, &original_text);
            println!("{name}: Shift+arrow selection spans paragraphs, clamps at document start, and deletes with one Undo");
            println!("{name}: lost capture, retained reverse UTF-16 selection, invalid paste rejected, direct paste and Delete→paste undo separately");
        }
    });
}

#[test]
fn native_final_paragraph_two_line_paste_is_not_a_single_range_recording() {
    use jueony_editor_native::{CharacterFormat, DocumentError, FontWeight, FormatBodyText, ReplaceText, TextRange};
    use jueony_editor_native::{macro_recipe::BodyReplacementRecipe, macro_replay::DocumentMacro};

    on_test_desktop("FinalParagraphPaste", |_| {
        let window = Window::create().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let original = editor.paste_body(blank, at(0, 0), at(0, 0), "이전 문단\n굵은 끝").unwrap().version;
        let position = at(1, "굵은 끝".len());
        let original = editor.set_body_character_format(FormatBodyText {
            version: original, range: TextRange { paragraph: position.paragraph, bytes: 0..position.byte },
            format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
        }).unwrap();
        let inserted = "첫 줄\r\n둘째 줄";
        assert!(BodyReplacementRecipe::new("끝", inserted).is_err());
        for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let source = scratch.path().join(format!("source.{ext}"));
            let bytes = editor.encode_document(original, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let opened = editor.open_file(source.clone()).unwrap();
            let mut recipe = DocumentMacro::default();
            assert!(recipe.record_replace(&mut editor, ReplaceText {
                version: opened, range: TextRange { paragraph: position.paragraph, bytes: position.byte..position.byte },
                replacement: inserted,
            }).is_err());
            assert_eq!(recipe, DocumentMacro::default());
            assert_eq!(editor.paragraph(opened, position.paragraph), Ok("굵은 끝"));
            assert_eq!(editor.undo(opened), Err(DocumentError::HistoryUnavailable));

            // A failed postcondition can discard a private edit without touching the consumer.
            let mut staged = open();
            let private = staged.open_document(&bytes).unwrap();
            let projected = staged.paste_body(private, position, position, inserted).unwrap();
            assert_eq!(staged.paragraph(projected.version, position.paragraph), Ok("굵은 끝첫 줄"));
            assert_eq!(staged.paragraph(projected.version, at(2, 0).paragraph), Ok("둘째 줄"));
            assert_eq!(staged.body_character_format_at(projected.version, at(1, 0)).unwrap(),
                editor.body_character_format_at(opened, at(1, 0)).unwrap());
            let output_bytes = staged.encode_document(projected.version, format).unwrap();
            let reopened_candidate = staged.open_document(&output_bytes).unwrap();
            assert_eq!(staged.paragraph(reopened_candidate, at(2, 0).paragraph), Ok("둘째 줄"));
            let evidence = |editor: &Jueony, version| [1, 2].map(|index| {
                let position = at(index, 0);
                (
                    editor.paragraph(version, position.paragraph).unwrap().to_owned(),
                    editor.stored_paragraph_style_basics(version, position.paragraph).unwrap(),
                    editor.body_character_format_at(version, position).unwrap(),
                )
            });
            let reviewed = evidence(&staged, reopened_candidate);
            let mismatch = staged.set_body_character_format(FormatBodyText {
                version: reopened_candidate,
                range: TextRange { paragraph: position.paragraph, bytes: 0.."굵".len() },
                format: CharacterFormat { weight: Some(FontWeight::Regular), slant: None },
            }).unwrap();
            let altered = staged.encode_document(mismatch, format).unwrap();
            let altered = staged.open_document(&altered).unwrap();
            let actual = evidence(&staged, altered);
            assert_eq!(actual[0].0, reviewed[0].0);
            assert_eq!(actual[1], reviewed[1]);
            assert_ne!(actual[0].2, reviewed[0].2);
            let rejected = scratch.path().join(format!("rejected.{ext}"));
            if actual == reviewed {
                std::fs::write(&rejected, output_bytes).unwrap();
            }
            assert!(!rejected.exists());
            assert_eq!(editor.paragraph(opened, position.paragraph), Ok("굵은 끝"));
            assert_eq!(editor.undo(opened), Err(DocumentError::HistoryUnavailable));
            assert_eq!(std::fs::read(&source).unwrap(), bytes);

            window.state.open_document_path(window.hwnd, source.clone());
            let mut preview = window.state.preview.borrow_mut();
            preview.return_from_story(position);
            let before = preview.paragraph_snapshot().unwrap().version;
            preview.clipboard(ClipboardCommand::Paste, &mut ScriptedClipboard(inserted));
            let pasted = preview.paragraph_snapshot().unwrap().version;
            assert_eq!(pasted.revision, before.revision + 1);
            let output = scratch.path().join(format!("paste.{ext}"));
            preview.save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(evidence(&editor, reopened), reviewed);
            for (index, text) in ["이전 문단", "굵은 끝첫 줄", "둘째 줄"].into_iter().enumerate() {
                assert_eq!(editor.paragraph(reopened, at(index, 0).paragraph), Ok(text));
            }
            assert_eq!(editor.body_character_format_at(reopened, at(1, 0)).unwrap().weight, FontWeight::Bold);
            assert!(editor.paragraph(reopened, at(3, 0).paragraph).is_err());
            preview.restore_history(false);
            let undone = preview.paragraph_snapshot().unwrap().version;
            let restored = scratch.path().join(format!("undone.{ext}"));
            preview.save_new_file(restored.clone()).unwrap();
            let restored = editor.open_file(restored).unwrap();
            assert_eq!(editor.paragraph(restored, position.paragraph), Ok("굵은 끝"));
            assert!(editor.paragraph(restored, at(2, 0).paragraph).is_err());
            preview.restore_history(false);
            assert_eq!(preview.paragraph_snapshot().unwrap().version, undone);
            assert_eq!(std::fs::read(source).unwrap(), bytes);
        }
    });
}
