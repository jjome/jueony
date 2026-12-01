//! G099: the footnote of a selected body text box opens from its menu item
//! and from the existing footnote command, and a root footnote that goes on
//! to the next page opens as one view of both parts. Both keep their
//! directed selection across a restart, in HWP and HWPX.

use super::*;
use jueony_editor_native::workspaces::WorkspaceCommand;

const FIXTURES: &str = "JUEONY_G099_FOOTNOTE_PAGE_FIXTURES";
const RESTART_ROOT: &str = "JUEONY_G099_FOOTNOTE_PAGE_RESTART_ROOT";
const PREFIX: &str = "g099-footnote-page-";
const PROBE: &str = "window::window_footnote_test::text_box_footnote_view_test::g099_footnote_page_restart_probe";
const TEXT: &str = "  가🙂다\r\n라😀끝";
/// A reverse selection, in EDIT units, from before "끝" back to after "가".
const RANGE: (usize, usize) = (11, 3);
const FILES: [&str; 2] = ["text-box-footnote", "continued-root-footnote"];

#[test]
#[ignore = "run with the page footnote fixtures the wrapper footnote view tests export"]
fn g099_text_box_and_continued_footnotes_restore_after_restart_in_both_formats() {
    window_tabs_test::on_ignored_worker_desktop(
        "g099_text_box_and_continued_footnotes_restore_after_restart_in_both_formats", || {
            let fixtures = PathBuf::from(std::env::var_os(FIXTURES).unwrap());
            let root = tempfile::Builder::new().prefix(PREFIX).tempdir().unwrap();
            // The wrapper exports a continued footnote only when the engine splits one
            // across two pages, which it does for stored HWP5 pagination, not for its
            // synthesized notes. The text box fixtures are always required.
            let continued = ["hwp", "hwpx"].map(|ext| fixtures.join(format!("{}.{ext}", FILES[1])).is_file());
            let originals: Vec<_> = FILES.iter().flat_map(|name| ["hwp", "hwpx"].map(|ext| format!("{name}.{ext}")))
                .filter(|name| !name.starts_with(FILES[1]) || fixtures.join(name).is_file())
                .map(|name| {
                    let source = fixtures.join(&name);
                    let bytes = std::fs::read(&source).unwrap();
                    let path = root.path().join(&name);
                    std::fs::write(&path, &bytes).unwrap();
                    (path, source, bytes)
                })
                .collect();
            exercise_page_footnotes(root.path(), false);
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", PROBE, "--nocapture"]).env(RESTART_ROOT, root.path()).output().unwrap();
            let stdout = String::from_utf8_lossy(&child.stdout);
            let stderr = String::from_utf8_lossy(&child.stderr);
            assert!(child.status.success() && stdout.contains("1 passed")
                && stderr.contains("hwp: text box footnote selection restored")
                && stderr.contains("hwpx: text box footnote selection restored")
                && (!continued[0] || stderr.contains("hwp: continued footnote selection restored"))
                && (!continued[1] || stderr.contains("hwpx: continued footnote selection restored")), "{stdout} {stderr}");
            for (path, source, bytes) in originals {
                assert_eq!(std::fs::read(path).unwrap(), bytes);
                assert_eq!(std::fs::read(source).unwrap(), bytes);
            }
        },
    );
}

#[test]
fn g099_footnote_page_restart_probe() {
    if std::env::var_os(RESTART_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(PROBE, || {
        let root = PathBuf::from(std::env::var_os(RESTART_ROOT).unwrap()).canonicalize().unwrap();
        assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
        assert!(root.file_name().unwrap().to_string_lossy().starts_with(PREFIX));
        exercise_page_footnotes(&root, true);
    });
}

fn exercise_page_footnotes(root: &std::path::Path, restarted: bool) {
    use crate::preview::ReadOnlyFootnoteDialog;

    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    if !restarted {
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "글상자·이어지는 각주 보기" }).unwrap();
    }
    let window = Window::create().unwrap();
    let (state, hwnd) = (&window.state, window.hwnd);
    // Any dialog nothing answers for 20 s is cancelled and fails the test instead of hanging it.
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(hwnd, || "G099 page footnote view steps".to_owned());
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
    let close_tab = || unsafe {
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::CloseTab as usize)), None);
    };
    let open = |path: &std::path::Path| {
        state.open_document_path(hwnd, path.to_owned());
        unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
    };
    let show_by = |command: MenuCommand, lines: u8, input: Option<(usize, usize)>, accept| {
        STORY_PARAGRAPH_LINES.set(Some(lines));
        NOTE_EXACT_REVERSE.set(input.is_some_and(|(anchor, focus)| anchor > focus));
        let range = exercise_story_modal_selection(&window, command, input, accept);
        STORY_PARAGRAPH_LINES.set(None);
        assert!(!NOTE_EXACT_REVERSE.replace(false));
        range
    };

    for ext in ["hwp", "hwpx"] {
        // The only footnote of a body text box, opened while the box is selected.
        let path = root.join(format!("{}.{ext}", FILES[0]));
        let bytes = std::fs::read(&path).unwrap();
        let owner = {
            let mut reader = jueony_editor_native::open();
            let source = reader.open_document(&bytes).unwrap();
            let views = reader.page_text_box_footnote_views(source, 0).unwrap();
            let [view] = views.as_slice() else { panic!("{ext}: one text box footnote") };
            assert_eq!((view.number, view.text.as_str()), (1, TEXT));
            view.owner
        };
        open(&path);
        let displayed = || state.preview.borrow().text_box_footnote_view()
            .map(|(_, page, view)| (page, view.number, view.text, view.owner));
        assert_eq!(displayed(), None, "{ext}: nothing is selected yet");
        assert!(state.preview.borrow_mut().select_text_box_for_test(owner), "{ext}: the text box is on the page");
        assert_eq!(displayed(), Some((0, 1, TEXT.to_owned(), owner)), "{ext}");
        let view = |input, accept| show_by(MenuCommand::ViewTextBoxFootnote, 2, input, accept);
        if !restarted {
            assert_eq!(view(None, false), (0, 0));
            assert_eq!(view(Some(RANGE), true), RANGE);
            assert_eq!(view(Some((0, 2)), false), (0, 2), "a cancelled view keeps the record");
        }
        assert_eq!(view(None, false), RANGE);
        // The existing footnote command opens the same view while the box is selected.
        assert_eq!(show_by(MenuCommand::EditFootnote, 2, None, false), RANGE);
        assert!(!state.preview.borrow().has_unsaved_changes());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        close_tab();
        if restarted {
            eprintln!("{ext}: text box footnote selection restored");
        }

        // A root footnote drawn on two pages opens from its marker as one view.
        let path = root.join(format!("{}.{ext}", FILES[1]));
        if !path.is_file() {
            eprintln!("{ext}: no continued footnote fixture; the engine split none");
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        let (note, marker, text) = {
            let mut reader = jueony_editor_native::open();
            let source = reader.open_document(&bytes).unwrap();
            let paragraph = Paragraph { section: 0, index: 0 };
            let parts: Vec<_> = reader.body_notes(source, paragraph).unwrap().into_iter()
                .filter(|address| address.kind == BodyNoteKind::Footnote).collect();
            let note = parts.iter().copied().find(|address| address.paragraph == 0).unwrap();
            let text = parts.iter().map(|address| reader.body_note_text(source, *address).unwrap().to_owned())
                .collect::<Vec<_>>().join("\r\n");
            // The wrapper exports this fixture only after proving the note is drawn on exactly two pages.
            (note, reader.body_note_return_position(source, note).unwrap(), text)
        };
        let lines = u8::try_from(text.split("\r\n").count()).unwrap();
        open(&path);
        state.preview.borrow_mut().return_from_story(marker);
        let version = state.preview.borrow().document_version();
        let shown = match state.preview.borrow().read_only_footnote_dialog_text(version, note) {
            Some(ReadOnlyFootnoteDialog::Two(shown) | ReadOnlyFootnoteDialog::Three(shown)
                | ReadOnlyFootnoteDialog::Four(shown) | ReadOnlyFootnoteDialog::Extended(shown)) => shown,
            None => panic!("{ext}: the continued footnote has one read-only view"),
        };
        assert_eq!(shown, text, "{ext}: both parts in one view");
        // From the start of the last paragraph, drawn on the next page, to the note's end.
        let last = text.rfind("\r\n").unwrap() + 2;
        let across = (text[..last].encode_utf16().count(), text.encode_utf16().count());
        let edit = |input, accept| show_by(MenuCommand::EditFootnote, lines, input, accept);
        if !restarted {
            assert_eq!(edit(None, false), (0, 0));
            assert_eq!(edit(Some(across), true), across);
        }
        assert_eq!(edit(None, false), across);
        assert!(!state.preview.borrow().has_unsaved_changes());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        close_tab();
        if restarted {
            eprintln!("{ext}: continued footnote selection restored");
        }
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}
