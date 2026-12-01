//! G099: the menu view of a table cell footnote keeps its directed selection
//! for the same cell owner, page, number, text, formats and file across a
//! restart. A page with several cell footnotes opens nothing without a caret
//! in a cell, and with the caret in a footnote cell opens that cell's note.

use super::*;
use jueony_editor_native::workspaces::WorkspaceCommand;

const FIXTURES: &str = "JUEONY_G099_CELL_FOOTNOTE_FIXTURES";
const RESTART_ROOT: &str = "JUEONY_G099_CELL_FOOTNOTE_RESTART_ROOT";
const PREFIX: &str = "g099-cell-footnote-";
const PROBE: &str = "window::window_footnote_test::cell_footnote_view_test::g099_cell_footnote_restart_probe";
const TEXT: &str = "  가🙂다\r\n라😀끝";
/// A reverse selection, in EDIT units, from before "끝" back to after "가".
const RANGE: (usize, usize) = (11, 3);
const FILES: [&str; 4] =
    ["cell-two-paragraph-note", "cell-pair-notes", "cell-pair-notes-with-text", "cell-two-notes-one-paragraph"];

#[test]
#[ignore = "run with the cell footnote fixtures the wrapper test cell_footnote_view exports"]
fn g099_cell_footnote_view_restores_its_selection_after_restart_in_both_formats() {
    window_tabs_test::on_ignored_worker_desktop(
        "g099_cell_footnote_view_restores_its_selection_after_restart_in_both_formats", || {
            let fixtures = PathBuf::from(std::env::var_os(FIXTURES).unwrap());
            let root = tempfile::Builder::new().prefix(PREFIX).tempdir().unwrap();
            let originals: Vec<_> = FILES.iter().flat_map(|name| ["hwp", "hwpx"].map(|ext| format!("{name}.{ext}")))
                .map(|name| {
                    let source = fixtures.join(&name);
                    let bytes = std::fs::read(&source).unwrap();
                    let path = root.path().join(&name);
                    std::fs::write(&path, &bytes).unwrap();
                    (path, source, bytes)
                })
                .collect();
            exercise_cell_footnote_view(root.path(), false);
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", PROBE, "--nocapture"]).env(RESTART_ROOT, root.path()).output().unwrap();
            let stdout = String::from_utf8_lossy(&child.stdout);
            let stderr = String::from_utf8_lossy(&child.stderr);
            assert!(child.status.success() && stdout.contains("1 passed")
                && stderr.contains("hwp: cell footnote selection restored; replacement refused")
                && stderr.contains("hwpx: cell footnote selection restored; replacement refused")
                && stderr.contains("hwp: caret cell footnote selection restored per cell")
                && stderr.contains("hwpx: caret cell footnote selection restored per cell")
                && stderr.contains("hwp: next cell footnote stepped and wrapped")
                && stderr.contains("hwpx: next cell footnote stepped and wrapped"), "{stdout} {stderr}");
            for (path, source, bytes) in originals {
                assert_eq!(std::fs::read(path).unwrap(), bytes);
                assert_eq!(std::fs::read(source).unwrap(), bytes);
            }
        },
    );
}

#[test]
fn g099_cell_footnote_restart_probe() {
    if std::env::var_os(RESTART_ROOT).is_none() { return; }
    window_tabs_test::on_worker_desktop(PROBE, || {
        let root = PathBuf::from(std::env::var_os(RESTART_ROOT).unwrap()).canonicalize().unwrap();
        assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
        assert!(root.file_name().unwrap().to_string_lossy().starts_with(PREFIX));
        exercise_cell_footnote_view(&root, true);
    });
}

fn exercise_cell_footnote_view(root: &std::path::Path, restarted: bool) {
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    if !restarted {
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "표 셀 각주 보기" }).unwrap();
    }
    let window = Window::create().unwrap();
    let (state, hwnd) = (&window.state, window.hwnd);
    // Any dialog nothing answers for 20 s is cancelled and fails the test instead of hanging it.
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(hwnd, || "G099 cell footnote view steps".to_owned());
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
    let show_by = |command: MenuCommand, input: Option<(usize, usize)>, accept| {
        STORY_PARAGRAPH_LINES.set(Some(2));
        NOTE_EXACT_REVERSE.set(input == Some(RANGE));
        let range = exercise_story_modal_selection(&window, command, input, accept);
        STORY_PARAGRAPH_LINES.set(None);
        assert!(!NOTE_EXACT_REVERSE.replace(false));
        range
    };
    let show = |input: Option<(usize, usize)>, accept| show_by(MenuCommand::ViewCellFootnote, input, accept);
    let displayed = || {
        let preview = state.preview.borrow();
        assert!(!preview.has_unsaved_changes());
        preview.cell_footnote_view().map(|(_, page, view)| (page, view.number, view.text, view.cell.row, view.cell.column))
    };

    for ext in ["hwp", "hwpx"] {
        let path = root.join(format!("{}.{ext}", FILES[0]));
        let bytes = std::fs::read(&path).unwrap();
        open(&path);
        assert_eq!(displayed(), Some((0, 1, TEXT.to_owned(), 0, 0)), "{ext}");
        if !restarted {
            assert_eq!(show(None, false), (0, 0));
            assert_eq!(show(Some(RANGE), true), RANGE);
            assert_eq!(show(None, false), RANGE);
            // A cancelled view keeps the earlier record.
            assert_eq!(show(Some((0, 2)), false), (0, 2));
        }
        assert_eq!(show(None, false), RANGE);
        assert_eq!(displayed(), Some((0, 1, TEXT.to_owned(), 0, 0)));
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        close_tab();

        if restarted {
            // The same bytes in another file do not inherit the record.
            let held = path.with_extension(format!("{ext}.saved-identity"));
            std::fs::rename(&path, &held).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            open(&path);
            assert_eq!(show(None, false), (0, 0));
            close_tab();
            let replaced = path.with_extension(format!("{ext}.same-bytes-replacement"));
            std::fs::rename(&path, replaced).unwrap();
            std::fs::rename(&held, &path).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            eprintln!("{ext}: cell footnote selection restored; replacement refused");
        }

        // Two cell footnotes on the page and no caret in a cell: the menu only
        // shows a notice and opens no dialog.
        let pair = root.join(format!("{}.{ext}", FILES[1]));
        let pair_bytes = std::fs::read(&pair).unwrap();
        open(&pair);
        assert_eq!(displayed(), None, "{ext}");
        let tab = state.active_document_tab();
        unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::ViewCellFootnote as usize)), None); }
        assert_eq!(state.active_document_tab(), tab);
        assert_eq!(std::fs::read(&pair).unwrap(), pair_bytes);
        close_tab();

        // Each footnote cell also holds a plain paragraph. With the caret
        // there, placed through the same check a click uses, the view opens
        // that cell's note and keeps one record per cell owner.
        let with_text = root.join(format!("{}.{ext}", FILES[2]));
        let text_bytes = std::fs::read(&with_text).unwrap();
        let views = {
            let mut reader = jueony_editor_native::open();
            let source = reader.open_document(&text_bytes).unwrap();
            reader.page_cell_footnote_views(source, 0).unwrap()
        };
        let [left, right] = views.as_slice() else { panic!("two cell footnotes") };
        let place = |owner: jueony_editor_native::CellParagraph| {
            let plain = jueony_editor_native::CellParagraph { paragraph: 1, ..owner };
            state.preview.borrow_mut()
                .select_simple_cell_text_for_test(jueony_editor_native::CellTextPosition { paragraph: plain, byte: 0 }, 0);
        };
        open(&with_text);
        assert_eq!(displayed(), None, "{ext}: no caret in a cell");
        place(right.cell);
        assert_eq!(displayed(), Some((0, 2, TEXT.to_owned(), 0, 1)), "{ext}");
        if !restarted {
            assert_eq!(show(None, false), (0, 0));
            assert_eq!(show(Some(RANGE), true), RANGE);
        }
        assert_eq!(show(None, false), RANGE);
        place(left.cell);
        assert_eq!(displayed(), Some((0, 1, TEXT.to_owned(), 0, 0)));
        assert_eq!(show(None, false), (0, 0), "{ext}: the left cell's note has its own record");
        place(right.cell);
        assert_eq!(show(None, false), RANGE);
        assert_eq!(std::fs::read(&with_text).unwrap(), text_bytes);
        close_tab();
        if restarted {
            eprintln!("{ext}: caret cell footnote selection restored per cell");
        }

        // Two notes with the same text in one cell paragraph. The view opens the
        // first; Ctrl+G,N's command steps to the second and wraps back. Only the
        // second keeps a range, which tells the two apart.
        let two = root.join(format!("{}.{ext}", FILES[3]));
        let two_bytes = std::fs::read(&two).unwrap();
        let owner = {
            let mut reader = jueony_editor_native::open();
            let source = reader.open_document(&two_bytes).unwrap();
            let views = reader.page_cell_footnote_views(source, 0).unwrap();
            assert_eq!(views.iter().map(|view| (view.control, view.number)).collect::<Vec<_>>(), [(0, 1), (1, 2)]);
            views[0].cell
        };
        open(&two);
        place(owner);
        assert_eq!(displayed(), Some((0, 1, TEXT.to_owned(), 0, 0)), "{ext}");
        let next = |input, accept| show_by(MenuCommand::NextCellFootnote, input, accept);
        assert_eq!(show(None, false), (0, 0));
        if !restarted {
            assert_eq!(next(Some(RANGE), true), RANGE);
        } else {
            assert_eq!(next(None, false), RANGE);
        }
        assert_eq!(next(None, false), (0, 0), "{ext}: wraps to the first note");
        assert_eq!(next(None, false), RANGE, "{ext}: the second note again");
        assert_eq!(std::fs::read(&two).unwrap(), two_bytes);
        close_tab();
        if restarted {
            eprintln!("{ext}: next cell footnote stepped and wrapped");
        }
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}
