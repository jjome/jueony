use super::*;
use crate::find_dialog::FindDirection;
use jueony_editor_native::{DocumentFormat, FontWeight, PageOrientation, Paragraph, open};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMenuItemCount, GetMenuItemID, GetSubMenu, SendMessageW,
};

#[test]
fn hidden_win32_section_merge_keeps_the_page_break_and_neighbor_in_both_formats() {
    let _window_class = super::TEST_WINDOW_CLASS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = tempfile::tempdir().unwrap();
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let edit_menu = unsafe { GetSubMenu(crate::document_menu::document_menu(hwnd), 1) };
    let ids = (0..unsafe { GetMenuItemCount(Some(edit_menu)) })
        .map(|position| unsafe { GetMenuItemID(edit_menu, position) })
        .collect::<Vec<_>>();
    let id = MenuCommand::MergeBodySection as u32;
    assert!(ids.windows(3).any(|items| items == [
        MenuCommand::InsertPageBreak as u32, MenuCommand::InsertSectionBreak as u32, id,
    ]));
    assert_eq!(MenuCommand::FontHangul as u32, 1501);
    assert_eq!(MenuCommand::FontUser as u32, 1507);
    assert_eq!(id, 1508);
    let invoke = |id| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(id as usize)), Some(LPARAM(0))) };

    let mut editor = open();
    let fixture = editor.open_document(include_bytes!("../tests/fixtures/section-merge-page-break.hwpx")).unwrap();
    let neighbor = editor.section_page_setup(fixture, 2).unwrap();
    let fixture = editor.set_section_page_setup(fixture, 2, SectionPageSetup {
        orientation: PageOrientation::Landscape, ..neighbor
    }).unwrap();
    for (format, suffix) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = editor.encode_document(fixture, format).unwrap();
        let original = editor.open_document(&bytes).unwrap();
        let original_layout = editor.page_layout(original, 0..4).unwrap();
        let first_setup = editor.section_page_setup(original, 0).unwrap();
        let last_setup = editor.section_page_setup(original, 2).unwrap();
        let path = scratch.path().join(format!("merge.{suffix}"));
        std::fs::write(&path, &bytes).unwrap();
        let version = {
            let mut preview = window.state.preview.borrow_mut();
            preview.open_file(path.clone()).unwrap();
            window.state.sync_active_tsf(&mut preview);
            preview.current_page_setup().unwrap().0
        };
        invoke(id);
        assert!(window.state.preview.borrow().is_current_version(version));
        {
            let mut preview = window.state.preview.borrow_mut();
            preview.find_body("오른쪽", FindDirection::Forward).unwrap();
            preview.move_horizontal(Direction::Right, false);
            assert_eq!(preview.body_insertion().unwrap().1.paragraph.section, 1);
            window.state.sync_active_tsf(&mut preview);
        }
        invoke(id);
        let joined = {
            let preview = window.state.preview.borrow();
            let (joined, section, setup) = preview.current_page_setup().unwrap();
            assert_eq!(joined.revision, version.revision + 1);
            assert_eq!((section, setup), (0, first_setup));
            assert_eq!(preview.body_insertion().unwrap().1, TextPosition {
                paragraph: Paragraph { section: 0, index: 1 }, byte: "왼🙂".len(),
            });
            assert_eq!(preview.page().unwrap().index, 1);
            assert_eq!(preview.page_count().unwrap(), 3);
            preview.recovery_snapshot(joined).unwrap().restore(&mut editor).unwrap()
        };
        let joined_layout = editor.page_layout(joined, 0..3).unwrap();
        assert_eq!(joined_layout.pages[0], original_layout.pages[0]);
        let mut last = original_layout.pages[3].clone();
        last.index = 2;
        assert_eq!(joined_layout.pages[2], last);
        assert_eq!(editor.section_page_setup(joined, 1).unwrap(), last_setup);
        assert!(joined_layout.pages[1].text.iter().any(|run| run.text == "오른쪽" && run.font_weight == FontWeight::Bold));
        invoke(MenuCommand::Undo as u32);
        {
            let preview = window.state.preview.borrow();
            let (undone, _, _) = preview.current_page_setup().unwrap();
            let restored = preview.recovery_snapshot(undone).unwrap().restore(&mut editor).unwrap();
            assert_eq!(editor.page_layout(restored, 0..4).unwrap(), original_layout);
        }
        invoke(MenuCommand::Redo as u32);
        assert_eq!(window.state.preview.borrow().page_count().unwrap(), 3);
        {
            let mut preview = window.state.preview.borrow_mut();
            preview.find_body("오른쪽", FindDirection::Forward).unwrap();
            preview.move_horizontal(Direction::Left, false);
            assert_eq!(preview.body_insertion().unwrap().1.byte, "왼🙂".len());
            window.state.sync_active_tsf(&mut preview);
        }
        invoke(MenuCommand::InsertSectionBreak as u32);
        {
            let preview = window.state.preview.borrow();
            let (split, section, setup) = preview.current_page_setup().unwrap();
            assert_eq!((section, setup), (1, first_setup));
            let reopened = preview.recovery_snapshot(split).unwrap().restore(&mut editor).unwrap();
            assert_eq!(editor.page_layout(reopened, 0..4).unwrap(), original_layout);
            assert_eq!(editor.section_page_setup(reopened, 2).unwrap(), last_setup);
        }
        invoke(MenuCommand::Undo as u32);
        assert_eq!(window.state.preview.borrow().page_count().unwrap(), 3);
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
}
