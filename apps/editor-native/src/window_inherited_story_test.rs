use super::*;
use jueony_editor_native::{DocumentFormat, DocumentSourceLocation, FontWeight, Paragraph};
use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, GetWindow, SendMessageW, GW_ENABLEDPOPUP, GW_OWNER};

thread_local! {
    static STORY_ANSWER: Cell<Option<bool>> = const { Cell::new(None) };
}

#[test]
fn center_story_from_direct_and_inherited_pages_roundtrips_both_formats() {
    window_tabs_test::on_worker_desktop("center_story_from_direct_and_inherited_pages_roundtrips_both_formats", || {
        verify_story_format(StoryFormat::Center);
    });
}

#[test]
fn bold_story_from_direct_and_inherited_pages_roundtrips_both_formats() {
    window_tabs_test::on_worker_desktop("bold_story_from_direct_and_inherited_pages_roundtrips_both_formats", || {
        verify_story_format(StoryFormat::Bold);
    });
}

fn verify_story_format(format: StoryFormat) {
    let (header_menu, footer_menu) = match format {
        StoryFormat::Center => (MenuCommand::CenterHeader, MenuCommand::CenterFooter),
        StoryFormat::Bold => (MenuCommand::BoldHeader, MenuCommand::BoldFooter),
    };
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
    let scratch = tempfile::tempdir().unwrap();
    let fixture = include_bytes!("../tests/fixtures/inherited-story.hwpx");
    let mut editor = jueony_editor_native::open();
    let source = editor.open_document(fixture).unwrap();
    let hwp = editor.encode_document(source, DocumentFormat::Hwp).unwrap();
    let command = |command: MenuCommand| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None) };
    for (extension, bytes) in [("hwp", hwp.as_slice()), ("hwpx", fixture.as_slice())] {
        for (kind, menu, page, prefix) in [
            (HeaderFooterKind::Header, header_menu, 0, "가"),
            (HeaderFooterKind::Footer, footer_menu, 1, "꼬리"),
        ] {
            let path = scratch.path().join(format!("{page}.{extension}"));
            std::fs::write(&path, bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            let loaded = editor.open_document(bytes).unwrap();
            if page == 1 {
                let stale = state.preview.borrow().header_footer_for_format(kind).unwrap().unwrap();
                state.navigate_document_page(hwnd, PageDirection::Next);
                if format == StoryFormat::Bold {
                    assert_eq!(state.preview.borrow_mut().bold_header_footer(stale), Err(DocumentError::StaleVersion));
                }
                click_story_body(&window, &editor, loaded, 1, "둘".len());
            }
            let address = editor.page_header_footer(loaded, page, kind).unwrap().unwrap();
            let baseline = editor.header_footers(loaded, 0).unwrap();
            let (before, caret) = state.preview.borrow().body_insertion().unwrap();
            assert_eq!(address.anchor.section, 0);
            assert_eq!(caret.paragraph.section, page as usize);
            assert_eq!(state.preview.borrow().header_footer_for_format(kind).unwrap().unwrap().address, address);
            let glyphs = |page: &DocumentPage| {
                let run = page.text.iter().find(|run| run.text.starts_with(prefix)).unwrap();
                (run.bounds.x, run.font_weight)
            };
            let glyphs_at = |editor: &jueony_editor_native::Jueony, version, page| {
                glyphs(&editor.page_layout(version, page..page + 1).unwrap().pages[0])
            };
            let check_format = |actual: (f64, FontWeight), original: (f64, FontWeight), changed| {
                match (format, changed) {
                    (_, false) => assert_eq!(actual, original),
                    (StoryFormat::Center, true) => assert!(actual.0 > original.0 + 10.0, "{extension} {kind:?}: {actual:?}"),
                    (StoryFormat::Bold, true) => {
                        assert_ne!(original.1, FontWeight::Bold);
                        assert_eq!(actual.1, FontWeight::Bold);
                    }
                }
            };
            let sample_points = (format == StoryFormat::Bold).then(|| story_glyph_points(&window, prefix));
            let regular_pixels = sample_points.as_ref().map(|points| story_glyph_pixels(&window, points));
            for (confirmed, revision) in [(false, 0), (true, 1), (true, 1)] {
                STORY_ANSWER.set(Some(confirmed));
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x356, 25, Some(confirm_story_action)) }, 0);
                command(menu);
                unsafe { let _ = KillTimer(Some(hwnd), 0x356); }
                assert_eq!(STORY_ANSWER.take(), None);
                let preview = state.preview.borrow();
                let (current, actual) = preview.body_insertion().unwrap();
                assert_eq!((current.revision, actual), (before.revision + revision, caret));
                let displayed = preview.page().unwrap();
                assert_eq!(displayed.index, page);
                check_format(glyphs(displayed), glyphs_at(&editor, loaded, page), revision != 0);
                assert_eq!(unsafe { GetFocus() }, hwnd);
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                drop(preview);
                if let (Some(points), Some(regular)) = (&sample_points, &regular_pixels) {
                    let pixels = story_glyph_pixels(&window, points);
                    assert_eq!(pixels.as_slice() == regular.as_slice(), revision == 0, "{extension} {kind:?} glyph pixels");
                }
            }
            for undo in [false, true] {
                if undo { command(MenuCommand::Undo); }
                assert_eq!(unsafe { GetFocus() }, hwnd);
                assert_eq!(state.preview.borrow().body_insertion().unwrap().1, caret);
                if undo {
                    if let (Some(points), Some(regular)) = (&sample_points, &regular_pixels) {
                        assert_eq!(&story_glyph_pixels(&window, points), regular);
                    }
                }
                state.preview.borrow_mut().save_file().unwrap();
                let saved = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
                assert_eq!(editor.header_footers(saved, 0).unwrap(), baseline);
                assert!(editor.header_footers(saved, 1).unwrap().is_empty());
                for index in [0, 1] {
                    assert_eq!(editor.page_header_footer(saved, index, kind).unwrap(), Some(address));
                    check_format(glyphs_at(&editor, saved, index), glyphs_at(&editor, loaded, index), !undo);
                }
                for declaration in &baseline {
                    assert_eq!(editor.header_footer_text(saved, *declaration), editor.header_footer_text(loaded, *declaration));
                }
            }
        }
    }
}

fn story_glyph_points(window: &Window, prefix: &str) -> Vec<(i32, i32)> {
    let state = &window.state;
    let preview = state.preview.borrow();
    let run = preview.page().unwrap().text.iter().find(|run| run.text.starts_with(prefix)).unwrap();
    let (width, height) = state.document_viewport(window.hwnd).unwrap();
    let view = state.view.get().page(width, height, preview.sheet());
    let scale = f64::from(dpi(window.hwnd)) / 96.0;
    let px = |x: f64| ((f64::from(view.left) + x * f64::from(view.zoom)) * scale).round() as i32
        + state.document_client_left(window.hwnd);
    let py = |y: f64| ((f64::from(view.top) + y * f64::from(view.zoom)) * scale).round() as i32
        + state.tab_height.get() as i32;
    let rect = run.bounds;
    let (left, top) = (px(rect.x) - 2, py(rect.y) - 2);
    let (right, bottom) = (px(rect.x + rect.width) + 5, py(rect.y + rect.height) + 4);
    (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))).collect()
}

fn story_glyph_pixels(window: &Window, points: &[(i32, i32)]) -> Vec<u32> {
    window.state.renderer.borrow_mut().sample_window_pixels(points.to_vec());
    window.draw_initial_frame().unwrap();
    let pixels = window.state.renderer.borrow().sampled_window_pixels().to_vec();
    assert_eq!(pixels.len(), points.len());
    assert!(pixels.iter().any(|color| color & 0xffffff < 0x777777));
    pixels
}

#[test]
fn direct_story_delete_preserves_inherited_scope_and_neighbors_in_both_formats() {
    window_tabs_test::on_worker_desktop("direct_story_delete_preserves_inherited_scope_and_neighbors_in_both_formats", || {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        let fixture = include_bytes!("../tests/fixtures/inherited-story.hwpx");
        let mut editor = jueony_editor_native::open();
        let source = editor.open_document(fixture).unwrap();
        let hwp = editor.encode_document(source, DocumentFormat::Hwp).unwrap();
        let command = |command: MenuCommand| unsafe {
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None)
        };
        for (extension, bytes) in [("hwp", hwp.as_slice()), ("hwpx", fixture.as_slice())] {
            for (kind, neighbor, menu, label) in [
                (HeaderFooterKind::Header, HeaderFooterKind::Footer, MenuCommand::DeleteHeader, "header"),
                (HeaderFooterKind::Footer, HeaderFooterKind::Header, MenuCommand::DeleteFooter, "footer"),
            ] {
                let path = scratch.path().join(format!("{label}.{extension}"));
                std::fs::write(&path, bytes).unwrap();
                state.open_document_path(hwnd, path.clone());
                unsafe {
                    let _ = SetActiveWindow(hwnd);
                    let _ = SetFocus(Some(hwnd));
                }
                let loaded = editor.open_document(bytes).unwrap();
                let before = state.preview.borrow().text_snapshot().unwrap().version;
                let target = editor.page_header_footer(loaded, 0, kind).unwrap().unwrap();
                let other = editor.page_header_footer(loaded, 0, neighbor).unwrap().unwrap();
                let other_text = editor.header_footer_text(loaded, other).unwrap().to_owned();
                assert_eq!(editor.page_header_footer(loaded, 1, kind).unwrap(), Some(target));
                state.navigate_document_page(hwnd, PageDirection::Next);
                click_story_body(&window, &editor, loaded, 1, "둘".len());
                STORY_ANSWER.set(Some(false));
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x356, 25, Some(confirm_story_action)) }, 0);
                command(menu);
                unsafe { let _ = KillTimer(Some(hwnd), 0x356); }
                assert_eq!(STORY_ANSWER.take(), Some(false), "inherited story opened a confirmation");
                assert_eq!(state.preview.borrow().header_footer_for_edit(kind).unwrap().unwrap().1, target);
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().version, before);

                state.navigate_document_page(hwnd, PageDirection::Previous);
                let caret = state.preview.borrow().body_insertion().unwrap().1;
                for confirmed in [false, true] {
                    STORY_ANSWER.set(Some(confirmed));
                    assert_ne!(unsafe { SetTimer(Some(hwnd), 0x356, 25, Some(confirm_story_action)) }, 0);
                    command(menu);
                    unsafe { let _ = KillTimer(Some(hwnd), 0x356); }
                    assert_eq!(STORY_ANSWER.take(), None);
                    let preview = state.preview.borrow();
                    let (version, actual_caret) = preview.body_insertion().unwrap();
                    assert_eq!((version.revision, actual_caret), (before.revision + u64::from(confirmed), caret));
                    assert_eq!(preview.page().unwrap().index, 0);
                    assert_eq!(unsafe { GetFocus() }, hwnd);
                    assert_eq!(preview.header_footer_for_edit(kind).unwrap().is_none(), confirmed);
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                }
                for undo in [false, true] {
                    if undo { command(MenuCommand::Undo); }
                    assert_eq!(unsafe { GetFocus() }, hwnd);
                    state.preview.borrow_mut().save_file().unwrap();
                    let reopened = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
                    let declarations = editor.header_footers(reopened, 0).unwrap();
                    assert_eq!(declarations.len(), 1 + usize::from(undo));
                    assert!(editor.header_footers(reopened, 1).unwrap().is_empty());
                    for page in [0, 1] {
                        assert_eq!(editor.page_header_footer(reopened, page, kind).unwrap(), undo.then_some(target));
                        let sibling = editor.page_header_footer(reopened, page, neighbor).unwrap().unwrap();
                        assert_eq!((sibling.anchor, sibling.kind, sibling.pages), (other.anchor, other.kind, other.pages));
                        assert_eq!(editor.header_footer_text(reopened, sibling).unwrap(), other_text);
                    }
                    for section in [0, 1] {
                        let paragraph = Paragraph { section, index: 0 };
                        assert_eq!(editor.paragraph(reopened, paragraph).unwrap(), editor.paragraph(loaded, paragraph).unwrap());
                    }
                }
            }
        }
    });
}

unsafe extern "system" fn confirm_story_action(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(confirmed) = STORY_ANSWER.get() else { return };
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) {
        return;
    }
    let answer = if confirmed { IDYES } else { IDNO };
    if unsafe { GetDlgItem(Some(dialog), answer.0) }.is_err() { return; }
    STORY_ANSWER.set(None);
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(answer.0 as usize)), None);
    }
}

pub(super) fn click_story_body(window: &Window, editor: &jueony_editor_native::Jueony, version: DocumentVersion, section: usize, byte: usize) {
    let state = &window.state;
    let hwnd = window.hwnd;
    let target = editor.caret_rect(version, TextPosition { paragraph: Paragraph { section, index: 0 }, byte }).unwrap();
    assert_eq!(target.page_index, state.preview.borrow().page().unwrap().index);
    let (width, height) = state.document_viewport(hwnd).unwrap();
    let view = state.view.get().page(width, height, state.preview.borrow().sheet());
    let scale = f64::from(dpi(hwnd)) / 96.0;
    let x = ((f64::from(view.left) + (target.x + 1.0) * f64::from(view.zoom)) * scale).round() as u16
        + state.document_client_left(hwnd) as u16;
    let y = ((f64::from(view.top) + (target.y + target.height / 2.0) * f64::from(view.zoom)) * scale).round() as u16
        + state.tab_height.get() as u16;
    let point = LPARAM(((y as isize) << 16) | x as isize);
    unsafe {
        SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
        SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
    }
}

#[test]
fn inherited_story_edits_restore_win32_body_focus_in_both_formats() {
    window_tabs_test::on_worker_desktop("inherited_story_edits_restore_win32_body_focus_in_both_formats", || {
        let window = Window::create().unwrap();
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
        for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
            verify_inherited_story(&window, kind);
        }
    });
}

fn verify_inherited_story(window: &Window, kind: HeaderFooterKind) {
    let (edit_command, original, replacement, neighbor_kind, neighbor_text, apply_sample):
        (_, _, _, _, _, unsafe extern "system" fn(HWND, u32, usize, u32)) = match kind {
        HeaderFooterKind::Header => (MenuCommand::EditHeader, "가😀다", "가새 머리말📝다",
            HeaderFooterKind::Footer, "꼬리 그대로", crate::story_dialog::apply_sample_story),
        HeaderFooterKind::Footer => (MenuCommand::EditFooter, "꼬리 그대로", "꼬리 새📝로",
            HeaderFooterKind::Header, "가😀다", crate::story_dialog::apply_sample_footer),
    };
    let hwnd = window.hwnd;
    let scratch = tempfile::tempdir().unwrap();
    let fixture = include_bytes!("../tests/fixtures/inherited-story.hwpx");
    let mut editor = jueony_editor_native::open();
    let source = editor.open_document(fixture).unwrap();
    let hwp = editor.encode_document(source, DocumentFormat::Hwp).unwrap();
    for (extension, bytes) in [("hwp", hwp.as_slice()), ("hwpx", fixture.as_slice())] {
        let path = scratch.path().join(format!("inherited.{extension}"));
        std::fs::write(&path, bytes).unwrap();
        let state = &window.state;
        state.open_document_path(hwnd, path.clone());
        unsafe {
            let _ = SetActiveWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
        }
        assert_eq!(unsafe { GetFocus() }, hwnd);
        state.navigate_document_page(hwnd, PageDirection::Next);
        let second = Paragraph { section: 1, index: 0 };
        let loaded = editor.open_document(bytes).unwrap();
        click_story_body(window, &editor, loaded, 1, "둘".len());
        let (before, location, caret, anchor) = {
            let preview = state.preview.borrow();
            assert_eq!(preview.page().unwrap().index, 1);
            let (version, address, text) = preview.header_footer_for_edit(kind).unwrap().unwrap();
            assert_eq!(address.anchor.section, 0);
            assert_eq!(text, original);
            let snapshot = preview.text_snapshot().unwrap();
            assert_eq!(snapshot.paragraph, DocumentSourceLocation::Body(second));
            assert!(snapshot.caret > 0);
            (version, snapshot.paragraph, snapshot.caret, snapshot.anchor)
        };
        let command = |command: MenuCommand| unsafe {
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0)))
        };
        let timer = unsafe { SetTimer(Some(hwnd), 0x349, 30, Some(crate::story_dialog::cancel_sample_story)) };
        assert_ne!(timer, 0);
        command(edit_command);
        assert_eq!(unsafe { GetFocus() }, hwnd);
        {
            let preview = state.preview.borrow();
            let snapshot = preview.text_snapshot().unwrap();
            assert_eq!(snapshot.version, before);
            assert_eq!((snapshot.paragraph, snapshot.caret, snapshot.anchor), (location, caret, anchor));
            assert_eq!(preview.header_footer_for_edit(kind).unwrap().unwrap().2, original);
        }
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        let timer = unsafe { SetTimer(Some(hwnd), 0x349, 30, Some(apply_sample)) };
        assert_ne!(timer, 0);
        command(edit_command);
        assert_eq!(unsafe { GetFocus() }, hwnd);
        {
            let preview = state.preview.borrow();
            assert_eq!(preview.page().unwrap().index, 1);
            let snapshot = preview.text_snapshot().unwrap();
            assert_eq!(snapshot.version.revision, before.revision + 1);
            assert_eq!((snapshot.paragraph, snapshot.caret, snapshot.anchor), (location, caret, anchor));
            assert_eq!(snapshot.text, "둘째 구역 본문");
            assert_eq!(preview.header_footer_for_edit(kind).unwrap().unwrap().2, replacement);
        }
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        state.preview.borrow_mut().save_file().unwrap();
        let saved = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
        let address = editor.page_header_footer(saved, 1, kind).unwrap().unwrap();
        assert_eq!(address.anchor.section, 0);
        assert_eq!(editor.page_header_footer(saved, 0, kind).unwrap(), Some(address));
        assert_eq!(editor.header_footer_text(saved, address).unwrap(), replacement);
        assert!(editor.header_footers(saved, 1).unwrap().is_empty());
        let neighbor = editor.page_header_footer(saved, 1, neighbor_kind).unwrap().unwrap();
        assert_eq!(editor.header_footer_text(saved, neighbor).unwrap(), neighbor_text);
        assert_eq!(editor.paragraph(saved, Paragraph { section: 0, index: 0 }).unwrap(), "본문 유지");
        assert_eq!(editor.paragraph(saved, Paragraph { section: 1, index: 0 }).unwrap(), "둘째 구역 본문");
        command(MenuCommand::Undo);
        let preview = state.preview.borrow();
        let (_, _, restored) = preview.header_footer_for_edit(kind).unwrap().unwrap();
        assert_eq!(restored, original);
        assert_eq!(unsafe { GetFocus() }, hwnd);
    }
}
