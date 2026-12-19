use super::*;
use jueony_editor_native::{Paragraph, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMenuItemCount, GetMenuItemID, GetSubMenu, SendMessageW,
};

#[test]
fn hidden_win32_section_break_menu_preserves_page_breaks_and_undo_in_both_formats() {
    #[cfg(feature = "native-isolated-desktop-tests")]
    on_test_desktop("SectionBreak", |_| exercise_section_break_menu());
    #[cfg(not(feature = "native-isolated-desktop-tests"))]
    exercise_section_break_menu();
}

fn exercise_section_break_menu() {
    let scratch = tempfile::tempdir().unwrap();
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let menu = unsafe { GetSubMenu(crate::document_menu::document_menu(hwnd), 1) };
    let ids = (0..unsafe { GetMenuItemCount(Some(menu)) })
        .map(|position| unsafe { GetMenuItemID(menu, position) })
        .collect::<Vec<_>>();
    let menu_id = MenuCommand::InsertSectionBreak as u32;
    assert!(ids.contains(&menu_id));
    assert!(ids.contains(&(MenuCommand::InsertPageBreak as u32)));
    assert_ne!(menu_id, MenuCommand::InsertPageBreak as u32);
    let invoke = |id| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(id as usize)), Some(LPARAM(0))) };
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let start = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: start, bytes: 0..0 },
        replacement: "앞🙂뒤",
    }).unwrap();
    let page = fixture.insert_page_break(rhwp_wrap::TextPosition { paragraph: start, byte: "앞🙂뒤".len() })
        .unwrap().insertion_end.unwrap().paragraph;
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: page, bytes: 0..0 },
        replacement: "기존 쪽이웃 구역",
    }).unwrap();
    fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph: page, byte: "기존 쪽".len() }).unwrap();
    let neighbor = fixture.section_page_setup(1).unwrap();
    fixture.set_section_page_setup(1, rhwp_wrap::SectionPageSetup {
        orientation: rhwp_wrap::PageOrientation::Landscape, ..neighbor
    }).unwrap();

    for (format, suffix) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
        let bytes = fixture.encode(format).unwrap();
        let input = scratch.path().join(format!("input.{suffix}"));
        std::fs::write(&input, &bytes).unwrap();
        let (version, paper) = {
            let mut preview = window.state.preview.borrow_mut();
            preview.open_file(input.clone()).unwrap();
            window.state.sync_active_tsf(&mut preview);
            let (version, _, paper) = preview.current_page_setup().unwrap();
            (version, paper)
        };
        let mut editor = open();
        let original = editor.open_document(&bytes).unwrap();
        let old_layout = editor.page_layout(original, 0..3).unwrap();
        // At the very start too, as in Hangul (12-20); undone, the document is as it was.
        invoke(menu_id);
        assert_eq!(window.state.preview.borrow().current_page_setup().unwrap().0.revision, version.revision + 1);
        invoke(MenuCommand::Undo as u32);
        let version = {
            let mut preview = window.state.preview.borrow_mut();
            let undone = preview.current_page_setup().unwrap().0;
            let undone = preview.recovery_snapshot(undone).unwrap().restore(&mut editor).unwrap();
            assert_eq!(editor.page_layout(undone, 0..3).unwrap(), old_layout);
            preview.open_file(input.clone()).unwrap();
            window.state.sync_active_tsf(&mut preview);
            preview.current_page_setup().unwrap().0
        };
        {
            let mut preview = window.state.preview.borrow_mut();
            preview.move_horizontal(Direction::Right, false);
            preview.move_horizontal(Direction::Right, false);
            assert_eq!(preview.body_insertion().unwrap().1.byte, "앞🙂".len());
            window.state.sync_active_tsf(&mut preview);
        }
        invoke(menu_id);
        let edited = {
            let preview = window.state.preview.borrow();
            let (edited, section, setup) = preview.current_page_setup().unwrap();
            assert_eq!(edited.revision, version.revision + 1);
            assert_eq!((section, setup), (1, paper));
            assert_eq!(preview.body_insertion().unwrap().1, TextPosition {
                paragraph: Paragraph { section: 1, index: 0 }, byte: 0,
            });
            assert_eq!(preview.page().unwrap().index, 1);
            assert_eq!(preview.page_count().unwrap(), 4);
            preview.recovery_snapshot(edited).unwrap().restore(&mut editor).unwrap()
        };
        let changed = editor.page_layout(edited, 0..4).unwrap();
        for (old, new) in [(1, 2), (2, 3)] {
            let mut expected = old_layout.pages[old].clone();
            expected.index = new as u32;
            assert_eq!(changed.pages[new], expected);
        }
        assert_eq!(editor.section_page_setup(edited, 2), editor.section_page_setup(original, 1));
        invoke(MenuCommand::Undo as u32);
        {
            let preview = window.state.preview.borrow();
            assert_eq!(preview.page_count().unwrap(), 3);
            let (version, _, _) = preview.current_page_setup().unwrap();
            let undone = preview.recovery_snapshot(version).unwrap().restore(&mut editor).unwrap();
            assert_eq!(editor.page_layout(undone, 0..3).unwrap(), old_layout);
        }
        invoke(MenuCommand::Redo as u32);
        assert_eq!(window.state.preview.borrow().page_count().unwrap(), 4);
        let output = scratch.path().join(format!("split.{suffix}"));
        window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
        let reopened = editor.open_document(&std::fs::read(output).unwrap()).unwrap();
        assert_eq!(editor.page_layout(reopened, 0..4).unwrap(), changed);
        assert_eq!(editor.section_page_setup(reopened, 2), editor.section_page_setup(original, 1));
        assert_eq!(std::fs::read(input).unwrap(), bytes);
    }
}
