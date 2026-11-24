use super::*;
use jueony_editor_native::{PageLength, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMenu, GetMenuItemCount, GetMenuItemID, GetSubMenu, SendMessageW,
};

#[test]
fn hidden_win32_equal_columns_menu_round_trips_both_formats() {
    #[cfg(feature = "native-isolated-desktop-tests")]
    on_test_desktop("SectionColumns", |_| exercise_equal_columns_menu());
    #[cfg(not(feature = "native-isolated-desktop-tests"))]
    exercise_equal_columns_menu();
}

fn exercise_equal_columns_menu() {
    let scratch = tempfile::tempdir().unwrap();
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let file_menu = unsafe { GetSubMenu(GetMenu(hwnd), 0) };
    let ids = (0..unsafe { GetMenuItemCount(Some(file_menu)) })
        .map(|position| unsafe { GetMenuItemID(file_menu, position) })
        .collect::<Vec<_>>();
    let menu_id = MenuCommand::SectionTwoColumns as u32;
    let one_column_id = MenuCommand::SectionOneColumn as u32;
    assert_eq!(menu_id, 1511);
    assert_eq!(MenuCommand::ParagraphSpacingAfter as u32, 1512);
    assert_eq!(MenuCommand::EditObjectCaption as u32, 1513);
    assert_eq!(one_column_id, 1514);
    assert!(ids.windows(2).any(|pair| pair == [menu_id, one_column_id]));
    assert_eq!(MenuCommand::MergeBodySection as u32, 1508);
    assert_eq!(MenuCommand::ParagraphStyle as u32, 1509);
    let invoke = |id| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(id as usize)), Some(LPARAM(0))) };

    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    let text = "본문 조판 ".repeat(400);
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 },
        replacement: &format!("{text}다음 구역"),
    }).unwrap();
    fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph: first, byte: text.len() }).unwrap();
    let paper = fixture.section_page_setup(1).unwrap();
    fixture.set_section_page_setup(1, rhwp_wrap::SectionPageSetup {
        orientation: rhwp_wrap::PageOrientation::Landscape, ..paper
    }).unwrap();

    for (format, suffix) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
        let bytes = fixture.encode(format).unwrap();
        let path = scratch.path().join(format!("columns.{suffix}"));
        std::fs::write(&path, &bytes).unwrap();
        let (base, _, old_setup) = {
            let mut preview = window.state.preview.borrow_mut();
            preview.open_file(path.clone()).unwrap();
            window.state.sync_active_tsf(&mut preview);
            preview.current_page_setup().unwrap()
        };
        let mut editor = open();
        let original = editor.open_document(&bytes).unwrap();
        let old_page_count = window.state.preview.borrow().page_count().unwrap();
        let old_layout = editor.page_layout(original, 0..old_page_count).unwrap();
        let neighbor_setup = editor.section_page_setup(original, 1).unwrap();
        let caret = window.state.preview.borrow().body_insertion().unwrap().1;
        invoke(one_column_id);
        assert_eq!(window.state.preview.borrow().body_insertion().unwrap(), (base, caret));
        window.state.file_prompt.set(true);
        invoke(menu_id);
        window.state.file_prompt.set(false);
        assert_eq!(window.state.preview.borrow().body_insertion().unwrap(), (base, caret));
        invoke(menu_id);
        let (edited, count, reopened) = {
            let preview = window.state.preview.borrow();
            let (edited, section, setup) = preview.current_page_setup().unwrap();
            assert_eq!((section, setup), (0, old_setup));
            assert_eq!(edited.revision, base.revision + 1);
            assert_eq!(preview.body_insertion().unwrap().1, caret);
            let reopened = preview.recovery_snapshot(edited).unwrap().restore(&mut editor).unwrap();
            (edited, preview.page_count().unwrap(), reopened)
        };
        assert_eq!(editor.section_columns(reopened, 0), Ok((2, PageLength(1200))));
        assert_eq!(editor.section_columns(reopened, 1), Ok((1, PageLength(0))));
        assert_eq!(editor.section_page_setup(reopened, 1).unwrap(), neighbor_setup);
        let two_columns = editor.page_layout(reopened, 0..count).unwrap();
        let first_page = &two_columns.pages[0];
        assert!(first_page.text.iter().any(|run| run.bounds.x > first_page.size.width / 2.0));
        let mut neighbor = old_layout.pages.last().unwrap().clone();
        neighbor.index = count - 1;
        assert_eq!(two_columns.pages.last(), Some(&neighbor));
        invoke(menu_id);
        assert!(window.state.preview.borrow().is_current_version(edited));
        for (command, expected, pages) in [
            (MenuCommand::Undo, &old_layout, old_page_count),
            (MenuCommand::Redo, &two_columns, count),
        ] {
            invoke(command as u32);
            let preview = window.state.preview.borrow();
            let (current, _, _) = preview.current_page_setup().unwrap();
            let restored = preview.recovery_snapshot(current).unwrap().restore(&mut editor).unwrap();
            assert_eq!(&editor.page_layout(restored, 0..pages).unwrap(), expected);
        }
        let before_reset = window.state.preview.borrow().current_page_setup().unwrap().0;
        invoke(one_column_id);
        let (reset, reset_layout, reset_pages) = {
            let preview = window.state.preview.borrow();
            let (reset, section, setup) = preview.current_page_setup().unwrap();
            assert_eq!((section, setup), (0, old_setup));
            assert_eq!(reset.revision, before_reset.revision + 1);
            assert_eq!(preview.body_insertion().unwrap().1, caret);
            let reopened = preview.recovery_snapshot(reset).unwrap().restore(&mut editor).unwrap();
            assert_eq!(editor.section_columns(reopened, 0), Ok((1, PageLength(0))));
            assert_eq!(editor.section_page_setup(reopened, 1).unwrap(), neighbor_setup);
            let reset_pages = preview.page_count().unwrap();
            let layout = editor.page_layout(reopened, 0..reset_pages).unwrap();
            neighbor.index = reset_pages - 1;
            assert_eq!(layout.pages.last(), Some(&neighbor));
            let body = &layout.pages[..layout.pages.len() - 1];
            let left = body[0].text[0].bounds.x;
            assert!(body.iter().flat_map(|page| &page.text).all(|run| (run.bounds.x - left).abs() < 0.01));
            assert_eq!(body.iter().flat_map(|page| &page.text).map(|run| run.text.as_str()).collect::<String>(), text);
            (reset, layout, reset_pages)
        };
        invoke(one_column_id);
        assert!(window.state.preview.borrow().is_current_version(reset));
        for (command, expected, columns, pages) in [
            (MenuCommand::Undo, &two_columns, (2, PageLength(1200)), count),
            (MenuCommand::Redo, &reset_layout, (1, PageLength(0)), reset_pages),
        ] {
            invoke(command as u32);
            let preview = window.state.preview.borrow();
            let (version, _, _) = preview.current_page_setup().unwrap();
            let reopened = preview.recovery_snapshot(version).unwrap().restore(&mut editor).unwrap();
            assert_eq!(editor.section_columns(reopened, 0), Ok(columns));
            assert_eq!(&editor.page_layout(reopened, 0..pages).unwrap(), expected);
        }
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
}
