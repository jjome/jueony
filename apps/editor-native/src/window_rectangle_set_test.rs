use super::*;

/// Six eligible direct rectangles on the first page: three at 18000 and three at 26000 HWPUNIT.
/// Synthesized from `direct-body-rectangle-triple.hwpx` by repeating its rectangles one row lower.
const SIX_RECTANGLES: &[u8] = include_bytes!("../tests/fixtures/direct-body-rectangle-six.hwpx");

fn set_highlights(window: &Window) -> Vec<jueony_editor_native::BodyObjectAddress> {
    window.state.preview.borrow().rectangle_set_highlights()
}

#[test]
fn n015_rectangle_set_ctrl_click_tracks_order_without_edit_focus() {
    on_worker_desktop("n015_rectangle_set_ctrl_click_tracks_order_without_edit_focus", || {
        use jueony_editor_native::{DocumentFormat, open};

        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let seed = editor.open_document(SIX_RECTANGLES).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        for (format, name) in [(DocumentFormat::Hwp, "six.hwp"), (DocumentFormat::Hwpx, "six.hwpx")] {
            let path = scratch.path().join(name);
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            let set = state.preview.borrow().page().unwrap().basic_rectangle_set.clone();
            assert_eq!(set.len(), 6, "{format:?}");
            {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                assert!(page.basic_rectangle.is_none() && page.basic_rectangle_pair.is_none()
                    && page.basic_rectangle_triple.is_none(), "{format:?}");
            }
            picture_boundary_click(&window, set[5].bounds, false);
            assert_eq!(set_highlights(&window), [set[5].owner], "{format:?}");
            for index in [0, 3, 1] {
                picture_boundary_click(&window, set[index].bounds, true);
            }
            assert_eq!(set_highlights(&window), [set[5].owner, set[0].owner, set[3].owner, set[1].owner], "{format:?}");
            assert_eq!(state.preview.borrow().rectangle_triple_highlights(), [None; 3]);
            assert_eq!(state.preview.borrow().rectangle_pair_highlights(), [None; 2]);
            assert!(state.visible_selected_rectangle(hwnd, &state.preview.borrow()).is_none());
            assert!(state.preview.borrow().has_rectangle_focus(), "{format:?}");
            // Ctrl+click on a selected rectangle removes only that rectangle.
            picture_boundary_click(&window, set[0].bounds, true);
            assert_eq!(set_highlights(&window), [set[5].owner, set[3].owner, set[1].owner], "{format:?}");
            // A plain click starts a new one-rectangle selection.
            picture_boundary_click(&window, set[2].bounds, false);
            assert_eq!(set_highlights(&window), [set[2].owner], "{format:?}");
            assert!(state.create_document_tab(hwnd, None));
            state.change_tab_during_test_prompt(hwnd);
            assert!(set_highlights(&window).is_empty(), "{format:?}");
            state.close_active_tab(hwnd);
            assert!(!state.preview.borrow().has_unsaved_changes(), "{format:?}");
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    });
}

#[test]
fn n015_rectangle_set_reopens_click_order_in_both_formats() {
    on_worker_desktop("n015_rectangle_set_reopens_click_order_in_both_formats", || {
        use jueony_editor_native::{DocumentFormat, open};
        use jueony_editor_native::workspaces::WorkspaceCommand;

        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "사각형 여섯 개" }).unwrap();
        let mut editor = open();
        let seed = editor.open_document(SIX_RECTANGLES).unwrap();
        let triple = editor.open_document(include_bytes!("../tests/fixtures/direct-body-rectangle-triple.hwpx")).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("six.{extension}"));
            let neighbor = scratch.path().join(format!("neighbor.{extension}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            let replacement = editor.encode_document(triple, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            std::fs::write(&neighbor, &bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            let set = state.preview.borrow().page().unwrap().basic_rectangle_set.clone();
            assert_eq!(set.len(), 6, "{format:?}");
            let order = [4, 0, 5, 2].map(|index: usize| set[index].owner);
            picture_boundary_click(&window, set[4].bounds, false);
            for index in [0, 5, 2] {
                picture_boundary_click(&window, set[index].bounds, true);
            }
            assert_eq!(set_highlights(&window), order, "{format:?}");

            // Reopening the clean file restores the exact click order and the active rectangle.
            state.open_document_path(hwnd, path.clone());
            assert_eq!(set_highlights(&window), order, "{format:?}");
            assert_eq!(state.preview.borrow().rectangle_triple_highlights(), [None; 3]);
            assert!(state.visible_selected_rectangle(hwnd, &state.preview.borrow()).is_none());
            assert!(!state.preview.borrow().has_unsaved_changes(), "{format:?}");

            // Removing one rectangle replaces the saved order.
            picture_boundary_click(&window, set[0].bounds, true);
            state.open_document_path(hwnd, path.clone());
            assert_eq!(set_highlights(&window), [set[4].owner, set[5].owner, set[2].owner], "{format:?}");

            // The same bytes at another path belong to another view record.
            state.open_document_path(hwnd, neighbor.clone());
            assert_eq!(state.preview.borrow().page().unwrap().basic_rectangle_set.len(), 6, "{format:?}");
            assert!(set_highlights(&window).is_empty(), "{format:?}");
            state.open_document_path(hwnd, path.clone());
            assert_eq!(set_highlights(&window), [set[4].owner, set[5].owner, set[2].owner], "{format:?}");

            // A body click clears the record, so the next open restores nothing.
            let body = state.preview.borrow().page().unwrap().text[0].bounds;
            picture_boundary_click(&window, body, false);
            assert!(set_highlights(&window).is_empty(), "{format:?}");
            state.open_document_path(hwnd, path.clone());
            assert!(set_highlights(&window).is_empty(), "{format:?}");

            // Other saved bytes at the same path never receive the earlier order.
            picture_boundary_click(&window, set[1].bounds, false);
            picture_boundary_click(&window, set[3].bounds, true);
            state.open_document_path(hwnd, neighbor.clone());
            std::fs::write(&path, &replacement).unwrap();
            state.open_document_path(hwnd, path.clone());
            {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                assert!(page.basic_rectangle_set.is_empty() && page.basic_rectangle_triple.is_some(), "{format:?}");
                assert!(!preview.has_rectangle_focus(), "{format:?}");
            }
            assert!(set_highlights(&window).is_empty(), "{format:?}");
            assert_eq!(std::fs::read(&path).unwrap(), replacement);
            assert_eq!(std::fs::read(&neighbor).unwrap(), bytes);
        }
        drop(window);
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

fn rectangle_set_records(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_owned()];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if path.file_name().is_some_and(|name| name.to_string_lossy().ends_with(".rectangle-set.json")) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn n015_stale_rectangle_set_does_not_override_a_later_body_caret() {
    on_worker_desktop("n015_stale_rectangle_set_does_not_override_a_later_body_caret", || exercise_stale_rectangle_set(false));
}

/// The later body click lands at byte 0 of the body run, the caret the order itself saved
/// when the active rectangle is anchored there. The failed clearing write must still keep
/// the order from returning.
#[test]
fn n015_stale_rectangle_set_does_not_return_for_a_zero_byte_body_click() {
    on_worker_desktop("n015_stale_rectangle_set_does_not_return_for_a_zero_byte_body_click", || exercise_stale_rectangle_set(true));
}

fn exercise_stale_rectangle_set(head: bool) {
    {
        use jueony_editor_native::{DocumentFormat, open};
        use jueony_editor_native::workspaces::WorkspaceCommand;
        use std::os::windows::fs::OpenOptionsExt;

        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "해제 실패" }).unwrap();
        let mut editor = open();
        let seed = editor.open_document(SIX_RECTANGLES).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("stale.{extension}"));
            let other = scratch.path().join(format!("other.{extension}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            std::fs::write(&other, &bytes).unwrap();
            let before = rectangle_set_records(scratch.path());
            state.open_document_path(hwnd, path.clone());
            let set = state.preview.borrow().page().unwrap().basic_rectangle_set.clone();
            picture_boundary_click(&window, set[3].bounds, false);
            picture_boundary_click(&window, set[1].bounds, true);
            state.open_document_path(hwnd, path.clone());
            assert_eq!(set_highlights(&window), [set[3].owner, set[1].owner], "{format:?}");
            let added: Vec<_> = rectangle_set_records(scratch.path()).into_iter()
                .filter(|record| !before.contains(record)).collect();
            let [record] = added.as_slice() else { panic!("{format:?}: one new record, got {added:?}") };
            let selected = std::fs::read(record).unwrap();

            // Click after the last character of the body run so the caret leaves byte 0, or at
            // the run start so the caret may equal the one the order saved.
            let run = state.preview.borrow().page().unwrap().text[0].bounds;
            let target = if head {
                jueony_editor_native::PageRect { width: 0.5, ..run }
            } else {
                jueony_editor_native::PageRect { x: run.x + run.width * 0.8, width: run.width * 0.2, ..run }
            };
            picture_boundary_click(&window, target, false);
            assert!(set_highlights(&window).is_empty(), "{format:?}");
            // A reader that denies replacement makes the clearing write fail during the transition.
            let lock = std::fs::OpenOptions::new().read(true).share_mode(1).open(record).unwrap();
            state.open_document_path(hwnd, other.clone());
            drop(lock);
            assert_eq!(std::fs::read(record).unwrap(), selected, "{format:?}");

            state.open_document_path(hwnd, path.clone());
            assert!(set_highlights(&window).is_empty(), "{format:?}: stale order replaced the saved caret");
            assert!(!state.preview.borrow().has_rectangle_focus(), "{format:?}");
            // The next transition clears the stale record.
            state.open_document_path(hwnd, other.clone());
            state.open_document_path(hwnd, path.clone());
            assert!(set_highlights(&window).is_empty(), "{format:?}");
            assert_ne!(std::fs::read(record).unwrap(), selected, "{format:?}");
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
        drop(window);
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    }
}

/// Three direct rectangles with a plain paragraph after their anchor paragraph,
/// so an inline PNG can be inserted on the same page without touching them.
fn triple_with_plain_paragraph() -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let fixture = include_bytes!("../tests/fixtures/direct-body-rectangle-triple.hwpx");
    let mut input = zip::ZipArchive::new(Cursor::new(fixture.as_slice())).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        if entry.name() == "Contents/section0.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let end = xml.find("</hp:p>").unwrap() + "</hp:p>".len();
            xml.insert_str(end, r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>그림 자리</hp:t></hp:run></hp:p>"#);
            output.start_file(entry.name(), zip::write::SimpleFileOptions::default()).unwrap();
            output.write_all(xml.as_bytes()).unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

fn mix_png(pixel: [u8; 4]) -> Vec<u8> {
    let mut data = Vec::new();
    let mut encoder = png::Encoder::new(&mut data, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().unwrap().write_image_data(&pixel).unwrap();
    data
}

#[test]
fn n015_rectangles_and_inline_png_keep_one_click_order_across_reopen() {
    on_worker_desktop("n015_rectangles_and_inline_png_keep_one_click_order_across_reopen", || {
        use jueony_editor_native::view_preferences::rectangle_object_mix::{MixedObjectKind, mixed_page_objects};
        use jueony_editor_native::workspaces::WorkspaceCommand;
        use jueony_editor_native::{DocumentFormat, PageLength, Paragraph, TextPosition, open};

        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "사각형과 그림" }).unwrap();
        let mut editor = open();
        let base = editor.open_document(&triple_with_plain_paragraph()).unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 1 }, byte: 0 };
        let seed = editor.insert_inline_png(base, at, PageLength(2400), PageLength(1200), &mix_png([40, 90, 200, 255])).unwrap();
        // Separate documents keep each variant independent of the edited version above.
        let other_base = editor.open_document(&triple_with_plain_paragraph()).unwrap();
        let blank_base = editor.open_document(&triple_with_plain_paragraph()).unwrap();
        let other_picture = editor.insert_inline_png(other_base, at, PageLength(2400), PageLength(1200), &mix_png([200, 40, 40, 255])).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let mixed = |window: &Window| window.state.preview.borrow().rectangle_object_mix_owners();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("mix.{extension}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            let objects = mixed_page_objects(state.preview.borrow().page().unwrap()).unwrap();
            let rectangles: Vec<_> = objects.iter().filter(|object| object.kind == MixedObjectKind::Rectangle).copied().collect();
            let pictures: Vec<_> = objects.iter().filter(|object| object.kind == MixedObjectKind::Picture).copied().collect();
            let [picture] = pictures.as_slice() else { panic!("{format:?}: one inline PNG") };
            let picture = *picture;
            assert_eq!(rectangles.len(), 3, "{format:?}");

            // A Ctrl+click on a picture without a rectangle selection keeps the single-picture path.
            picture_boundary_click(&window, picture.bounds, true);
            assert!(mixed(&window).is_empty(), "{format:?}");
            picture_boundary_click(&window, rectangles[2].bounds, false);
            picture_boundary_click(&window, picture.bounds, true);
            picture_boundary_click(&window, rectangles[0].bounds, true);
            let order = vec![
                (MixedObjectKind::Rectangle, rectangles[2].owner), (MixedObjectKind::Picture, picture.owner),
                (MixedObjectKind::Rectangle, rectangles[0].owner),
            ];
            assert_eq!(mixed(&window), order, "{format:?}");
            assert_eq!(state.preview.borrow().rectangle_triple_highlights(), [None; 3], "{format:?}");
            assert!(state.preview.borrow().has_rectangle_focus(), "{format:?}");
            assert!(state.preview.borrow().picture_selection_bounds().is_none(), "{format:?}");

            state.open_document_path(hwnd, path.clone());
            assert_eq!(mixed(&window), order, "{format:?}: reopened order");
            assert!(!state.preview.borrow().has_unsaved_changes(), "{format:?}");

            // Removing the picture leaves rectangles only, which this record does not keep.
            picture_boundary_click(&window, picture.bounds, true);
            assert_eq!(mixed(&window), [order[0], order[2]], "{format:?}");
            state.open_document_path(hwnd, path.clone());
            assert!(mixed(&window).is_empty(), "{format:?}");

            // The same order over a file whose picture changed is not applied.
            picture_boundary_click(&window, rectangles[2].bounds, false);
            picture_boundary_click(&window, picture.bounds, true);
            assert_eq!(mixed(&window).len(), 2, "{format:?}");
            let blank = scratch.path().join(format!("blank.{extension}"));
            std::fs::write(&blank, editor.encode_document(blank_base, format).unwrap()).unwrap();
            state.open_document_path(hwnd, blank);
            let replaced = editor.encode_document(other_picture, format).unwrap();
            std::fs::write(&path, &replaced).unwrap();
            state.open_document_path(hwnd, path.clone());
            assert!(mixed(&window).is_empty(), "{format:?}");
            assert!(!state.preview.borrow().has_rectangle_focus(), "{format:?}");
            assert_eq!(std::fs::read(&path).unwrap(), replaced);
        }
        drop(window);
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

/// `grouped-textbox.hwpx` with a one-paragraph text box added to its second, plain group child.
fn group_with_two_text_children() -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let fixture = include_bytes!("../tests/fixtures/grouped-textbox.hwpx");
    let mut input = zip::ZipArchive::new(Cursor::new(fixture.as_slice())).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        if entry.name() == "Contents/section0.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let start = xml.find("<hp:drawText").unwrap();
            let end = xml.find("</hp:drawText>").unwrap() + "</hp:drawText>".len();
            let story = xml[start..end].replace("그룹 표시", "둘째 칸");
            let second = xml.find(r#"<hp:rect id="2112246928""#).unwrap();
            // The engine places a group child by its rendering matrix, not by <hp:offset>
            // (pinned renderer/layout/shape_layout.rs, serializer/control.rs). Both children have
            // the identity matrix, so without this the two text runs paint on top of each other
            // and neither click resolves to one child. Move the second child to its offset.
            let identity = r#"<hc:transMatrix e1="1" e2="0" e3="0""#;
            let matrix = second + xml[second..].find(identity).unwrap();
            xml.replace_range(matrix..matrix + identity.len(), r#"<hc:transMatrix e1="1" e2="0" e3="13000""#);
            let at = second + xml[second..].find("<hc:pt0").unwrap();
            xml.insert_str(at, &story);
            output.start_file(entry.name(), zip::write::SimpleFileOptions::default()).unwrap();
            output.write_all(xml.as_bytes()).unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn n015_group_children_keep_ctrl_click_order_across_reopen() {
    on_worker_desktop("n015_group_children_keep_ctrl_click_order_across_reopen", || {
        use jueony_editor_native::workspaces::WorkspaceCommand;
        use jueony_editor_native::{DocumentFormat, open};

        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "그룹 다중 선택" }).unwrap();
        let mut editor = open();
        let seed = editor.open_document(&group_with_two_text_children()).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let children = |window: &Window| window.state.preview.borrow().group_child_order_children();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("group.{extension}"));
            let neighbor = scratch.path().join(format!("neighbor.{extension}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            std::fs::write(&neighbor, &bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            let run = |text: &str| state.preview.borrow().page().unwrap().text.iter()
                .find(|run| run.text.contains(text)).unwrap_or_else(|| panic!("{format:?}: {text}")).bounds;
            let (first, second) = (run("그룹"), run("둘째"));

            picture_boundary_click(&window, second, true);
            picture_boundary_click(&window, first, true);
            assert_eq!(children(&window), [1, 0], "{format:?}");
            assert!(state.preview.borrow().has_rectangle_focus(), "{format:?}: picks are read-only");
            assert!(state.group_text_highlight.borrow().is_none(), "{format:?}");

            state.open_document_path(hwnd, path.clone());
            assert_eq!(children(&window), [1, 0], "{format:?}: reopened order");
            // The same bytes at another path have their own record.
            state.open_document_path(hwnd, neighbor.clone());
            assert!(children(&window).is_empty(), "{format:?}");
            state.open_document_path(hwnd, path.clone());
            assert_eq!(children(&window), [1, 0], "{format:?}");

            // Ctrl+click on a picked child removes it; one child is not kept as an order.
            picture_boundary_click(&window, first, true);
            assert_eq!(children(&window), [1], "{format:?}");
            state.open_document_path(hwnd, path.clone());
            assert!(children(&window).is_empty(), "{format:?}");

            // A plain click leaves the ordered picks for the single-highlight path.
            picture_boundary_click(&window, second, true);
            picture_boundary_click(&window, first, true);
            picture_boundary_click(&window, first, false);
            assert!(children(&window).is_empty(), "{format:?}");
            assert!(!state.preview.borrow().has_unsaved_changes(), "{format:?}");
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
        drop(window);
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}
