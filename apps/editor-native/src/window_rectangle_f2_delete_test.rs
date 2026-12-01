use super::*;
use crate::render::rectangle_story_probe::canvas_caret_bounds;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_DELETE, VK_F2, VK_S};

#[test]
fn g091_f2_backspace_and_delete_remove_one_emoji_in_both_formats() {
    on_caption_desktop("g091_f2_backspace_and_delete_remove_one_emoji_in_both_formats", || {
        for (format, ext, fixture) in text_box_fixtures() {
            for (label, action, boundary, target) in [
                ("Backspace", VK_BACK, 0, 3),
                ("Delete", VK_DELETE, 4, 1),
            ] {
                let scratch = tempfile::tempdir().unwrap();
                let source = scratch.path().join(format!("source.{ext}"));
                std::fs::write(&source, fixture).unwrap();
                let window = Window::create().unwrap();
                let (hwnd, state) = (window.hwnd, &window.state);
                state.enable_document_tabs(hwnd).unwrap();
                unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
                state.open_document_path(hwnd, source.clone());
                let owner = select_text_box_for_view(&window);
                let before = state.preview.borrow().document_version();
                let key = |key: u16| shortcut(state, hwnd, key, false, false);
                let draw = |at| {
                    window.draw_initial_frame().unwrap();
                    assert_eq!(state.rectangle_caret_acp.get(), at, "{ext}/{label}: caret ACP");
                    assert!(state.rectangle_caret_painted.get());
                    assert!(canvas_caret_bounds().is_some());
                };

                key(VK_F2.0);
                draw(0);
                if boundary == 4 {
                    for _ in 0..3 { key(VK_RIGHT.0); }
                    draw(4);
                }
                key(action.0);
                assert_eq!(state.preview.borrow().document_version(), before, "{ext}/{label}: text edge is a no-op");
                assert_eq!(state.rectangle_caret_acp.get(), boundary);
                let toward_emoji = if boundary == 0 { VK_RIGHT } else { VK_LEFT };
                for _ in 0..2 { key(toward_emoji.0); }
                assert_eq!(state.rectangle_caret_acp.get(), target);
                assert!(!state.rectangle_caret_painted.get());
                key(action.0);
                assert_eq!(state.preview.borrow().document_version(), before, "{ext}/{label}: caret requires a fresh paint");
                draw(target);

                unsafe {
                    SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(action.0.into())), Some(LPARAM(PREVIOUS_KEY_STATE | 1)));
                }
                assert_eq!(state.preview.borrow().document_version(), before, "{ext}/{label}: held key may not commit");
                let original_file = scratch.path().join(format!("original.{ext}"));
                std::fs::rename(&source, &original_file).unwrap();
                std::fs::write(&source, fixture).unwrap();
                key(action.0);
                {
                    let mut preview = state.preview.borrow_mut();
                    assert_eq!(preview.document_version(), before, "{ext}/{label}: replaced source advanced the revision");
                    assert_eq!(preview.selected_text_box_for_edit().unwrap().original, "가😀다");
                    assert!(!preview.has_unsaved_changes());
                    assert_eq!(preview.test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
                }
                assert_eq!(std::fs::read(&source).unwrap(), fixture);
                std::fs::remove_file(&source).unwrap();
                std::fs::rename(&original_file, &source).unwrap();
                draw(target);
                // Since cc4ffdee2 a second key would delete again at the updated caret, so this
                // removes exactly the emoji.
                key(action.0);
                {
                    let preview = state.preview.borrow();
                    assert_eq!(preview.document_version().revision, before.revision + 1);
                    assert_eq!(preview.selected_text_box_for_edit().unwrap().original, "가다");
                }
                key(VK_ESCAPE.0);
                assert!(state.rectangle_caret.get().is_none());
                let copy = scratch.path().join(format!("edited.{ext}"));
                state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                let mut inspector = jueony_editor_native::open();
                let original = inspector.open_document(fixture).unwrap();
                let saved = inspector.open_file(copy).unwrap();
                assert_eq!(state.preview.borrow().preferred_format(), format);
                assert_eq!(inspector.body_object_text(saved, owner, BodyObjectStory::TextBox, 0), Ok("가다"));
                assert_eq!(inspector.paragraph(saved, owner.anchor), inspector.paragraph(original, owner.anchor));
                command(hwnd, MenuCommand::Undo);
                assert_eq!(select_text_box_for_view(&window), owner);
                assert_eq!(state.preview.borrow().selected_text_box_for_edit().unwrap().original, "가😀다");
                assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
                assert!(state.preview.borrow().has_unsaved_changes());
                assert_eq!(select_text_box_for_view(&window), owner);
                key(VK_F2.0);
                draw(0);
                assert!(state.rectangle_caret.get().is_some());
                assert!(state.story_writes_suspended.get());
                if action == VK_BACK {
                    shortcut(state, hwnd, VK_S.0, true, false);
                } else {
                    command(hwnd, MenuCommand::Save);
                }
                assert!(state.rectangle_caret.get().is_none(), "{ext}/{label}: Save left the F2 mode active");
                assert!(!state.story_writes_suspended.get());
                assert!(!state.preview.borrow().has_unsaved_changes(), "{ext}/{label}: Save did not persist the undo");
                let saved = inspector.open_file(scratch.path().join(format!("edited.{ext}"))).unwrap();
                assert_eq!(inspector.body_object_text(saved, owner, BodyObjectStory::TextBox, 0), Ok("가😀다"));
                assert_eq!(std::fs::read(source).unwrap(), fixture);
                println!("{ext}/{label}: removed one emoji at the drawn F2 caret and restored it with one Undo");
                drop(window);
                clear_quit();
            }
        }
    });
}
