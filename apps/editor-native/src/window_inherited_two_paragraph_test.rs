use super::*;
use jueony_editor_native::{DocumentFormat, workspaces::WorkspaceCommand};
use std::io::{Cursor, Read, Write};

const RESTART_ROOT: &str = "JUEONY_G099_INHERITED_TWO_PARAGRAPH_ROOT";
const PREFIX: &str = "g099-inherited-two-paragraph-";
const TEST: &str = "window::window_footnote_test::inherited_two_paragraph_test::g099_inherited_two_paragraph_header_footer_restore_on_exact_page_in_both_formats";
const STORIES: [(HeaderFooterKind, MenuCommand, &str, (usize, usize)); 2] = [
    (HeaderFooterKind::Header, MenuCommand::EditHeader, "가😀다\r\n머리둘😀끝", (8, 1)),
    (HeaderFooterKind::Footer, MenuCommand::EditFooter, "꼬리 그대로\r\n꼬리둘🙂끝", (1, 10)),
];

#[test]
fn g099_inherited_two_paragraph_header_footer_restore_on_exact_page_in_both_formats() {
    window_tabs_test::on_worker_desktop(TEST, || {
        if let Some(root) = std::env::var_os(RESTART_ROOT) {
            let root = PathBuf::from(root).canonicalize().unwrap();
            assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
            assert!(root.file_name().unwrap().to_string_lossy().starts_with(PREFIX));
            exercise_inherited_two_paragraph_stories(&root, true);
            return;
        }
        let root = tempfile::Builder::new().prefix(PREFIX).tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let model = editor.open_document(&fixture()).unwrap();
        let originals = [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)].map(|(ext, format)| {
            let path = root.path().join(format!("inherited-two-stories.{ext}"));
            let bytes = editor.encode_document(model, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            (path, bytes)
        });
        exercise_inherited_two_paragraph_stories(root.path(), false);
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST, "--nocapture", "--test-threads=1"])
            .env(RESTART_ROOT, root.path()).output().unwrap();
        let stdout = String::from_utf8_lossy(&child.stdout);
        assert!(child.status.success() && stdout.contains("1 passed"), "{stdout} {}", String::from_utf8_lossy(&child.stderr));
        print!("{stdout}");
        for (path, bytes) in originals {
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    });
}

fn exercise_inherited_two_paragraph_stories(root: &std::path::Path, restarted: bool) {
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    if !restarted {
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "상속 머리말·꼬리말 두 문단" }).unwrap();
    }
    let window = Window::create().unwrap();
    let (state, hwnd) = (&window.state, window.hwnd);
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
    let mut reader = jueony_editor_native::open();

    for ext in ["hwp", "hwpx"] {
        let path = root.join(format!("inherited-two-stories.{ext}"));
        let bytes = std::fs::read(&path).unwrap();
        let model = reader.open_document(&bytes).unwrap();
        let owners = STORIES.map(|(kind, _, text, _)| {
            let owner = reader.direct_page_header_footer(model, 0, kind).unwrap().unwrap();
            assert_eq!(owner.anchor.section, 0);
            assert_eq!(reader.direct_page_header_footer(model, 1, kind).unwrap(), None);
            assert_eq!(reader.page_header_footer(model, 1, kind).unwrap(), Some(owner));
            for page in [0, 1] {
                assert_eq!(reader.two_paragraph_header_footer(model, page, owner).unwrap().0, text);
            }
            owner
        });
        assert!(reader.header_footers(model, 1).unwrap().is_empty());
        state.open_document_path(hwnd, path.clone());
        unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }

        let show_page = |page| {
            let current = state.preview.borrow().page().unwrap().index;
            if current != page {
                state.navigate_document_page(hwnd, if current < page { PageDirection::Next } else { PageDirection::Previous });
            }
            let preview = state.preview.borrow();
            let displayed = preview.page().unwrap();
            assert_eq!(displayed.index, page);
            let painted: String = displayed.text.iter().map(|run| run.text.as_str()).collect();
            for ((kind, _, text, _), owner) in STORIES.into_iter().zip(owners) {
                let (_, physical_page, source, actual, _) = preview.two_paragraph_header_footer(kind).unwrap();
                assert_eq!((physical_page, source, actual.as_str()), (page, owner, text));
                for paragraph in text.split("\r\n") {
                    assert_eq!(painted.matches(paragraph).count(), 1, "{ext} page {page}: {painted}");
                }
            }
        };
        let snapshot = || {
            let preview = state.preview.borrow();
            assert!(!preview.has_unsaved_changes());
            (state.active_document_tab(), preview.document_version(), preview.body_insertion().ok(), preview.page().unwrap().clone())
        };
        let show = |menu, input: Option<(usize, usize)>, confirm| {
            let before = snapshot();
            STORY_PARAGRAPH_LINES.set(Some(2));
            NOTE_EXACT_REVERSE.set(input.is_some_and(|(anchor, focus)| anchor > focus));
            let range = exercise_story_modal_selection(&window, menu, input, confirm);
            STORY_PARAGRAPH_LINES.set(None);
            assert!(!NOTE_EXACT_REVERSE.replace(false));
            assert_eq!(unsafe { GetFocus() }, hwnd);
            assert_eq!(snapshot(), before);
            range
        };
        show_page(0);
        for (_, command, _, _) in STORIES {
            assert_eq!(show(command, None, false), (0, 0), "{ext}: declaration page");
        }
        show_page(1);
        let body_byte = "둘".len();
        super::super::window_inherited_story_test::click_story_body(&window, &reader, model, 1, body_byte);
        let body = state.preview.borrow().body_insertion().unwrap().1;
        assert_eq!((body.paragraph.section, body.byte), (1, body_byte));
        for (_, command, _, range) in STORIES {
            if !restarted {
                assert_eq!(show(command, None, false), (0, 0));
                assert_eq!(show(command, Some(range), true), range);
                assert_eq!(show(command, Some((0, 2)), false), (0, 2));
            }
            assert_eq!(show(command, None, false), range, "{ext}: inherited page");
        }
        show_page(0);
        for (_, command, _, _) in STORIES {
            assert_eq!(show(command, None, false), (0, 0), "{ext}: exact page isolation");
        }
        assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::CloseTab as usize)), None); }
        println!("{ext}: {} both stories on the inherited page", if restarted { "restored" } else { "saved" });
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}

fn fixture() -> Vec<u8> {
    let seed = include_bytes!("../tests/fixtures/inherited-story.hwpx");
    let mut original = zip::ZipArchive::new(Cursor::new(seed)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..original.len() {
        let mut entry = original.by_index(index).unwrap();
        if entry.name() != "Contents/section0.xml" {
            output.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let mut insertions = [("header", "머리둘😀끝"), ("footer", "꼬리둘🙂끝")].map(|(tag, text)| {
            let story = tree.descendants().find(|node| node.has_tag_name(tag)).unwrap();
            let sub_list = story.children().find(|node| node.has_tag_name("subList")).unwrap();
            let mut paragraphs = sub_list.children().filter(|node| node.has_tag_name("p"));
            let first = paragraphs.next().expect("existing first paragraph");
            assert!(paragraphs.next().is_none(), "one existing {tag} paragraph");
            (first.range().end, text)
        });
        insertions.sort_unstable_by_key(|(offset, _)| *offset);
        for (offset, text) in insertions.into_iter().rev() {
            let paragraph = format!(r#"<hp:p id="2" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>{text}</hp:t></hp:run></hp:p>"#);
            xml.insert_str(offset, &paragraph);
        }
        output.start_file(entry.name(), zip::write::SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        output.write_all(xml.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}
