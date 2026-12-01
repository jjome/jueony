use super::super::{
    FileCommand, Window, WindowState, window_tabs_test::on_worker_desktop,
};
use crate::profile_directory::{MACRO_TEST_PROFILE, ProfileArea, ProfileDirectory};
use jueony_editor_native::{
    CellParagraph, CellTextPosition, DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange,
    document_history::{VersionId, WorkspaceHistory},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceId, WorkspaceStore},
};
use std::{cell::RefCell, collections::VecDeque, fs, path::PathBuf, time::{Duration, Instant}};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::WindowsAndMessaging::{
        BM_CLICK, GW_ENABLEDPOPUP, GWLP_USERDATA, GetDlgItem, GetDlgItemTextW, GetWindow,
        GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK, IsWindowVisible, KillTimer,
        LB_GETCOUNT, LB_GETTEXT, LB_SETCURSEL, PostQuitMessage, SW_SHOWNOACTIVATE,
        SendDlgItemMessageW, SendMessageW, SetDlgItemTextW, SetTimer, ShowWindow, WM_COMMAND,
    },
};

enum Step {
    First(Option<String>),
    Second(Option<String>, Option<Switch>),
    Result(String, String),
    SwapResult(String, String),
    Label(String, Option<&'static str>),
    LabelFirstSave(String, DocumentFormat),
    Name(Option<&'static str>, Option<Switch>),
    Current(String),
    BudgetCurrent(String, isize),
    CurrentResult(&'static str),
    BudgetResult,
    ListNotice(&'static str),
    ToggleNamed(isize, &'static str),
}

#[cfg(feature = "model-loopback-tests")]
#[test]
fn approval_submission_history_jumps_to_exact_budget_cell_in_both_formats() {
    on_worker_desktop("approval_submission_history_jumps_to_exact_budget_cell_in_both_formats",
        || exercise_approval_submission_budget_cell(BudgetEdit::Paste));
}

#[cfg(feature = "model-loopback-tests")]
#[test]
fn agent_approved_budget_cell_reopens_named_history_and_jumps_in_both_formats() {
    on_worker_desktop("agent_approved_budget_cell_reopens_named_history_and_jumps_in_both_formats",
        || exercise_approval_submission_budget_cell(BudgetEdit::Agent));
}

#[cfg(feature = "model-loopback-tests")]
#[test]
fn agent_approved_named_history_keeps_cell_owner_when_body_text_matches() {
    on_worker_desktop("agent_approved_named_history_keeps_cell_owner_when_body_text_matches",
        || exercise_approval_submission_budget_cell(BudgetEdit::AgentSharedBody));
}

#[cfg(feature = "model-loopback-tests")]
#[test]
#[ignore = "requires inactive Win32 desktop and localhost WinHTTP"]
fn excel_approved_budget_cell_reopens_named_history_and_jumps_in_both_formats() {
    use super::super::{window_model_agent_test::with_citation_desktop, window_tabs_test::on_test_desktop};
    on_test_desktop("CitationRewrite", |_| with_citation_desktop(|| {
        exercise_approval_submission_budget_cell(BudgetEdit::Excel);
    }));
}

#[cfg(feature = "model-loopback-tests")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum BudgetEdit { Paste, Agent, AgentSharedBody, Excel }

#[cfg(feature = "model-loopback-tests")]
fn exercise_approval_submission_budget_cell(edit: BudgetEdit) {
    use crate::clipboard::{ClipboardCommand, ClipboardError, TextClipboard};
    use super::super::window_model_agent_test::{budget_cell_agent_fixture, budget_cell_agent_review, budget_cell_workbook};
    use jueony_editor_native::{CellTextRange, DocumentSourceLocation, ReplaceCellText};
    use sha2::{Digest, Sha256};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
    use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetWindowPos};

    const OLD: &str = "12,000,000원";
    const NEW: &str = "14,500,000원";
    const LABEL: &str = "결재 제출본";
    let agent = edit != BudgetEdit::Paste;
    let excel = edit == BudgetEdit::Excel;
    let shared_body = edit == BudgetEdit::AgentSharedBody;
    let initial_body = if shared_body { OLD.strip_prefix('1').unwrap() } else { "예산" };
    let initial_keystroke = if shared_body { b'1' } else { b'X' };
    let saved_body = if shared_body { OLD } else { "X예산" };
    struct AmountClipboard;
    impl TextClipboard for AmountClipboard {
        fn read(&mut self) -> Result<Option<String>, ClipboardError> { Ok(Some(NEW.into())) }
        fn write(&mut self, _: &str) -> Result<(), ClipboardError> { unreachable!("paste fixture") }
    }

    {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_path_buf()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
        let workspace_dir = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&workspace_dir).unwrap();
        let mut create = |name| {
            let WorkspaceChange::WorkspaceCreated(workspace) = store
                .apply(WorkspaceCommand::CreateWorkspace { name }).unwrap()
            else { panic!("expected workspace") };
            workspace
        };
        let workspace = create("장비비 결재 검수");
        let other = create("다른 업무");
        let root = scratch.path().join("work");
        fs::create_dir(&root).unwrap();
        store.set_work_root(workspace, Some(&root)).unwrap();
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let workbook = excel.then(|| {
            let linked = scratch.path().join("linked");
            fs::create_dir(&linked).unwrap();
            let path = linked.join("proof.xlsx");
            let bytes = budget_cell_workbook();
            fs::write(&path, &bytes).unwrap();
            store.attach_folder(workspace, &linked).unwrap();
            (path, bytes)
        });

        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.load_view_profile(profile);
        if agent {
            use jueony_editor_native::model_runtime::{ModelSelection, OPENAI_BOOKMARK_MODEL};

            // An active workspace chat supplies the preferred model independently of the session key.
            let thread = store.state().workspace(workspace).unwrap().active_thread();
            let selection = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap();
            store.set_chat_model(workspace, thread, store.state().revision(), Some(selection)).unwrap();
            budget_cell_agent_fixture(state, &workspace_dir, &scratch.path().join("policy.json"), excel);
        }
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        unsafe { SetWindowPos(hwnd, None, 0, 0, 1400, 900, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER) }.unwrap();
        state.toggle_workspace_pane(hwnd);
        let button = unsafe { GetDlgItem(Some(hwnd), 1706) }.unwrap();
        assert!(unsafe { IsWindowVisible(button) }.as_bool());
        let run = |steps| {
            DRIVE.replace(Some(Drive { steps, deadline: Instant::now() + Duration::from_secs(12), verified: true }));
            let timer = unsafe { SetTimer(Some(hwnd), 0x433, 20, Some(drive)) };
            assert_ne!(timer, 0);
            unsafe { SendMessageW(button, BM_CLICK, None, None) };
            unsafe { KillTimer(Some(hwnd), timer) }.unwrap();
            let completed = DRIVE.take().unwrap();
            assert!(completed.verified && completed.steps.is_empty(), "{:?}", state.preview.borrow().notice());
            assert!(!state.file_prompt.get());
        };

        let paragraph = Paragraph { section: 0, index: 0 };
        let mut editor = jueony_editor_native::open();
        let hash = |bytes: &[u8]| <[u8; 32]>::from(Sha256::digest(bytes));
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = root.join("equipment-budget").with_extension(extension);
            let blank = editor.create_document().unwrap();
            let body = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: initial_body,
            }).unwrap();
            let split = editor.split_paragraph(body, TextPosition { paragraph, byte: initial_body.len() }).unwrap();
            let table_version = editor.insert_table(split.version, split.caret, 2, 2).unwrap();
            let table = editor.tables(table_version, split.caret.paragraph).unwrap()[0];
            let cell = CellParagraph { table, row: 1, column: 1, paragraph: 0 };
            let label_cell = CellParagraph { column: 0, ..cell };
            let seeded = editor.replace_cell_text(ReplaceCellText {
                version: table_version, range: CellTextRange { paragraph: label_cell, bytes: 0..0 }, replacement: "장비비",
            }).unwrap().version;
            let seeded = editor.replace_cell_text(ReplaceCellText {
                version: seeded, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: OLD,
            }).unwrap().version;
            fs::write(&path, editor.encode_document(seeded, format).unwrap()).unwrap();
            assert!(state.create_document_tab(hwnd, Some(path.clone())));
            let tab = state.active_document_tab();
            assert!(state.preview.borrow_mut().committed_unit(u16::from(initial_keystroke)));
            if shared_body {
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, saved_body);
            }
            state.run_file_command(hwnd, FileCommand::Save);
            let before = fs::read(&path).unwrap();
            let document = state.preview.borrow().workspace_history_document_id(&mut store, workspace).unwrap().unwrap();
            let history = WorkspaceHistory::open_existing(&mut store, workspace).unwrap().unwrap();
            let first = history.versions(&document, format).unwrap();
            let [submitted] = first.as_slice() else { panic!("expected one history version") };
            assert_eq!(hash(&history.read_version(&document, format, &submitted.id).unwrap().unwrap()), hash(&before));

            // The label is attached to the original save before editing the amount.
            run([Step::LabelFirstSave(submitted.name.clone(), format), Step::Name(Some(LABEL), None), Step::First(None)].into());
            assert_eq!(history.version_by_label(&document, format, LABEL).unwrap().as_ref(), Some(submitted));
            let select_amount = |stage| {
                if agent {
                    eprintln!("{extension}: {stage}");
                    let _ = unsafe { SetFocus(Some(hwnd)) };
                    assert_eq!(unsafe { GetFocus() }, hwnd, "{extension} {stage}: editor focus");
                }
                let mut preview = state.preview.borrow_mut();
                let expected = (DocumentSourceLocation::Cell(cell), OLD, OLD.len(), Some(0));
                let already_selected = agent && preview.tsf_text_snapshot().is_ok_and(|selected| {
                    (selected.paragraph, selected.text, selected.caret, selected.anchor) == expected
                });
                if !already_selected {
                    preview.select_simple_cell_text_for_test(CellTextPosition { paragraph: cell, byte: OLD.len() }, 0);
                }
                state.sync_active_tsf(&mut preview);
                if agent {
                    let selected = preview.tsf_text_snapshot().unwrap();
                    assert_eq!((selected.paragraph, selected.text, selected.caret, selected.anchor),
                        expected, "{extension} {stage}: selected cell before opening model menu");
                }
            };
            let unchanged = state.preview.borrow().document_version();
            if matches!(edit, BudgetEdit::Agent | BudgetEdit::AgentSharedBody) {
                select_amount("decline local apply");
                budget_cell_agent_review(state, hwnd, OLD, NEW, false, || {}, false);
                assert_eq!(state.preview.borrow().document_version(), unchanged);
                assert_eq!(history.versions(&document, format).unwrap(), first);
                assert_eq!(fs::read(&path).unwrap(), before);
                select_amount("switch workspace after local approval");
                budget_cell_agent_review(state, hwnd, OLD, NEW, true, || {
                    store.refresh().unwrap();
                    store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
                }, false);
                assert_eq!(state.preview.borrow().document_version(), unchanged);
                assert_eq!(history.versions(&document, format).unwrap(), first);
                assert_eq!(fs::read(&path).unwrap(), before);
                store.refresh().unwrap();
                store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            }
            if agent {
                select_amount("approve and apply in original workspace");
                budget_cell_agent_review(state, hwnd, OLD, NEW, true, || {}, excel);
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, NEW);
                let events = history.versions(&document, format).unwrap();
                assert_eq!(events.len(), 2);
                let event = events.iter().find(|version| version.id != submitted.id).unwrap();
                let before_edit = history.read_before_version(&document, format, &event.id).unwrap().unwrap();
                let after_edit = history.read_version(&document, format, &event.id).unwrap().unwrap();
                let before_edit = editor.open_document(&before_edit).unwrap();
                assert_eq!(editor.cell_paragraph(before_edit, cell).unwrap(), OLD);
                if shared_body { assert_eq!(editor.paragraph(before_edit, paragraph).unwrap(), saved_body); }
                let after_edit = editor.open_document(&after_edit).unwrap();
                assert_eq!(editor.cell_paragraph(after_edit, cell).unwrap(), NEW);
                if shared_body { assert_eq!(editor.paragraph(after_edit, paragraph).unwrap(), saved_body); }
                assert_eq!(fs::read(&path).unwrap(), before);
            } else {
                select_amount("paste");
                let mut preview = state.preview.borrow_mut();
                preview.clipboard(ClipboardCommand::Paste, &mut AmountClipboard);
                assert_eq!(preview.text_snapshot().unwrap().text, NEW);
                state.sync_active_tsf(&mut preview);
            }
            if agent { eprintln!("{extension}: save approved cell edit"); }
            state.run_file_command(hwnd, FileCommand::Save);
            let after = fs::read(&path).unwrap();
            let before_sha = hash(&before);
            let after_sha = hash(&after);
            assert_ne!(before_sha, after_sha);
            let reopened = editor.open_document(&after).unwrap();
            let expected = editor.cell_caret_rect(reopened, CellTextPosition { paragraph: cell, byte: 0 }).unwrap();
            assert_eq!(expected.page_index, 0);
            assert_eq!(cell.table.anchor.section, 0);
            assert_eq!(editor.cell_paragraph(reopened, label_cell).unwrap(), "장비비");
            assert_eq!(editor.cell_paragraph(reopened, cell).unwrap(), NEW);
            if shared_body { assert_eq!(editor.paragraph(reopened, paragraph).unwrap(), saved_body); }
            let archived = editor.open_document(&before).unwrap();
            assert_eq!(editor.cell_paragraph(archived, cell).unwrap(), OLD);
            let versions = history.versions(&document, format).unwrap();
            assert_eq!(versions.len(), if agent { 3 } else { 2 });
            assert_eq!(hash(&history.read_version(&document, format, &submitted.id).unwrap().unwrap()), before_sha);
            let current = versions.iter().find(|version| version.id != submitted.id
                && history.read_before_version(&document, format, &version.id).unwrap().is_none()).unwrap();
            assert_eq!(hash(&history.read_version(&document, format, &current.id).unwrap().unwrap()), after_sha);

            let move_to_body = || {
                let rect = editor.caret_rect(reopened, TextPosition { paragraph, byte: 0 }).unwrap();
                let mut preview = state.preview.borrow_mut();
                let _ = preview.begin_text_drag(rect.x, rect.y + rect.height / 2.0);
                assert_eq!(preview.text_snapshot().unwrap().paragraph, DocumentSourceLocation::Body(paragraph));
                if shared_body { assert_eq!(preview.text_snapshot().unwrap().text, saved_body); }
            };
            move_to_body();
            let revision = state.preview.borrow().document_version();
            if agent { eprintln!("{extension}: compare with named submission and jump to cell"); }
            run([Step::BudgetCurrent(LABEL.into(), versions.len() as isize), Step::BudgetResult].into());
            let summary = unsafe { GetDlgItem(Some(hwnd), 1730) }.unwrap();
            let mut units = [0; 1024];
            let length = unsafe { GetWindowTextW(summary, &mut units) } as usize;
            let summary = String::from_utf16_lossy(&units[..length]);
            assert!(summary.contains("비교 저장본 · 결재 제출본") && summary.matches("2행 2열").count() == 2
                && summary.contains(OLD) && summary.contains(NEW), "{summary}");
            let jump = unsafe { GetDlgItem(Some(hwnd), 1732) }.unwrap();
            assert!(unsafe { IsWindowVisible(jump) }.as_bool());
            unsafe { SendMessageW(jump, BM_CLICK, None, None) };
            {
                let preview = state.preview.borrow();
                let focused = preview.text_snapshot().unwrap();
                assert_eq!((focused.version, focused.paragraph, focused.caret, focused.text),
                    (revision, DocumentSourceLocation::Cell(cell), 0, NEW));
                assert!(preview.cell_has_focus());
                assert_eq!(preview.active_caret_at(0).unwrap(), expected);
                assert_eq!(preview.page().unwrap().index, 0);
            }
            if !excel {
                if agent { eprintln!("{extension}: reject old jump after workspace switch"); }
                move_to_body();
                store.refresh().unwrap();
                store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
                unsafe { SendMessageW(jump, BM_CLICK, None, None) };
                assert!(unsafe { GetDlgItem(Some(hwnd), 1732) }.is_err());
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().paragraph, DocumentSourceLocation::Body(paragraph));
                assert_eq!(state.active_document_tab(), tab);
                assert_eq!(state.preview.borrow().document_version(), revision);
                store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            }

            if agent { eprintln!("{extension}: verify Undo/Redo and saved history"); }
            let mut preview = state.preview.borrow_mut();
            assert!(!preview.has_unsaved_changes());
            preview.restore_history(false);
            let cell_text = |preview: &crate::preview::Preview| {
                preview.reference_editor().cell_paragraph(preview.document_version(), cell).unwrap().to_owned()
            };
            assert_eq!(cell_text(&preview), OLD);
            preview.restore_history(true);
            assert_eq!(cell_text(&preview), NEW);
            if shared_body {
                assert_eq!(preview.reference_editor().paragraph(preview.document_version(), paragraph).unwrap(), saved_body);
            }
            assert_eq!(hash(&fs::read(path).unwrap()), after_sha);
            assert_eq!(hash(&history.read_version(&document, format, &submitted.id).unwrap().unwrap()), before_sha);
            assert_eq!(hash(&history.read_version(&document, format, &current.id).unwrap().unwrap()), after_sha);
            if let Some((path, original)) = &workbook {
                assert_eq!(&fs::read(path).unwrap(), original);
            }
            println!("{extension} section=1 page=1 row=2 column=2 submitted={:x} current={:x}",
                Sha256::digest(&before), Sha256::digest(&after));
        }
        MACRO_TEST_PROFILE.take();
    }
}

enum Switch {
    Workspace(PathBuf, WorkspaceId),
    Tab,
    LabelRace(PathBuf, WorkspaceId, String, DocumentFormat, VersionId),
}

struct Drive {
    steps: VecDeque<Step>,
    deadline: Instant,
    verified: bool,
}

thread_local! { static DRIVE: RefCell<Option<Drive>> = const { RefCell::new(None) }; }

#[test]
fn n029_named_history_jumps_past_saved_only_paragraph_and_rejects_stale_targets() {
    use jueony_editor_native::DocumentSourceLocation;
    use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetWindowPos};

    on_worker_desktop("n029_named_history_jumps_past_saved_only_paragraph_and_rejects_stale_targets", || {
        const LABEL: &str = "결재 제출본";
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_path_buf()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
        let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&directory).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(
            WorkspaceCommand::CreateWorkspace { name: "문단 비교 업무" },
        ).unwrap() else { panic!("workspace") };
        let root = scratch.path().join("work");
        fs::create_dir(&root).unwrap();
        store.set_work_root(workspace, Some(&root)).unwrap();
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        state.load_view_profile(profile);
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        unsafe { SetWindowPos(hwnd, None, 0, 0, 1400, 900, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER) }.unwrap();
        state.toggle_workspace_pane(hwnd);
        let history_button = unsafe { GetDlgItem(Some(hwnd), 1706) }.unwrap();
        assert!(unsafe { IsWindowVisible(history_button) }.as_bool());
        let snapshot = || {
            let preview = state.preview.borrow();
            let text = preview.text_snapshot().unwrap();
            (state.active_document_tab(), text.version, text.paragraph, text.caret, text.text.to_owned())
        };
        let compare = |count| {
            DRIVE.replace(Some(Drive {
                steps: [Step::BudgetCurrent(LABEL.into(), count), Step::CurrentResult(LABEL)].into(),
                deadline: Instant::now() + Duration::from_secs(12), verified: true,
            }));
            let timer = unsafe { SetTimer(Some(hwnd), 0x433, 20, Some(drive)) };
            assert_ne!(timer, 0);
            unsafe { SendMessageW(history_button, BM_CLICK, None, None) };
            unsafe { KillTimer(Some(hwnd), timer) }.unwrap();
            let completed = DRIVE.take().unwrap();
            assert!(completed.verified && completed.steps.is_empty(), "{:?}", state.preview.borrow().notice());
            let summary = unsafe { GetDlgItem(Some(hwnd), 1730) }.unwrap();
            let mut units = [0; 1024];
            let count = unsafe { GetWindowTextW(summary, &mut units) } as usize;
            let summary = String::from_utf16_lossy(&units[..count]);
            assert!(summary.contains("비교 저장본 · 결재 제출본"));
            assert!(summary.contains("기준 1구역 2문단 · 현재 예산") && summary.contains("비교 1구역 3문단 · 제출 예산"), "{summary}");
            let jump = unsafe { GetDlgItem(Some(hwnd), 1731) }.unwrap();
            assert!(unsafe { IsWindowVisible(jump) }.as_bool());
            jump
        };
        let stale_click = |jump: HWND| {
            // Deliver the old notification even if changing tabs already destroyed the button.
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(1731)), Some(LPARAM(jump.0 as isize))) };
        };
        let first = Paragraph { section: 0, index: 0 };
        let target = Paragraph { index: 1, ..first };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = root.join(format!("budget.{ext}"));
            let mut editor = jueony_editor_native::open();
            let lines = ["저장본 전용 문단", "공통 문단", "제출 예산"];
            let mut version = editor.create_document().unwrap();
            for (index, text) in lines.into_iter().enumerate() {
                let paragraph = Paragraph { index, ..first };
                if index > 0 {
                    version = editor.split_paragraph(version, TextPosition {
                        paragraph: Paragraph { index: index - 1, ..first }, byte: lines[index - 1].len(),
                    }).unwrap().version;
                }
                version = editor.replace_text(ReplaceText {
                    version, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
                }).unwrap();
            }
            let archived = version;
            let (_, event) = editor.save_document_with_automatic_history(
                archived, Some(path.clone()), &mut store, workspace,
            ).unwrap();
            let event = event.unwrap();
            let document = editor.workspace_history_document_id(archived, &mut store, workspace)
                .unwrap().expect("submitted file binding has a registered document ID");
            let history = WorkspaceHistory::open_existing(&mut store, workspace).unwrap().unwrap();
            let versions = history.versions(&document, format).unwrap();
            let [submitted] = versions.as_slice() else {
                panic!("{ext}: document {document} should contain only save event {event}, found {versions:?}");
            };
            assert_eq!(submitted.name, event);
            history.label_version(&document, format, &submitted.id, LABEL).unwrap();
            let archived_bytes = history.read_version(&document, format, &submitted.id).unwrap().unwrap();

            let cleared = editor.replace_text(ReplaceText {
                version: archived, range: TextRange { paragraph: first, bytes: 0..lines[0].len() }, replacement: "",
            }).unwrap();
            let joined = editor.join_paragraphs(cleared, first).unwrap().version;
            let revised = editor.replace_text(ReplaceText {
                version: joined, range: TextRange { paragraph: target, bytes: 0..lines[2].len() }, replacement: "현재 예산",
            }).unwrap();
            let (_, current_event) = editor.save_document_with_automatic_history(revised, None, &mut store, workspace).unwrap();
            assert_ne!(current_event.unwrap(), event);
            assert_eq!(editor.workspace_history_document_id(revised, &mut store, workspace).unwrap().as_deref(),
                Some(document.as_str()));
            let source = fs::read(&path).unwrap();
            let count = history.versions(&document, format).unwrap().len() as isize;
            assert!(state.create_document_tab(hwnd, Some(path.clone())));
            window.draw_initial_frame().unwrap();
            let initial = snapshot();
            assert_eq!(initial.2, DocumentSourceLocation::Body(first));
            let jump = compare(count);
            unsafe { SendMessageW(jump, BM_CLICK, None, None) };
            assert_eq!(snapshot(), (initial.0, initial.1, DocumentSourceLocation::Body(target), 0, "현재 예산".into()));

            assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
            let edited = snapshot();
            assert_ne!(edited.1, initial.1);
            stale_click(jump);
            assert_eq!(snapshot(), edited);
            assert!(unsafe { GetDlgItem(Some(hwnd), 1731) }.is_err());
            state.preview.borrow_mut().restore_history(false);
            assert_eq!(snapshot().4, "현재 예산");

            let jump = compare(count);
            assert!(state.create_document_tab(hwnd, None));
            let other = snapshot();
            assert_ne!(other.0, initial.0);
            stale_click(jump);
            assert_eq!(snapshot(), other);
            assert!(unsafe { GetDlgItem(Some(hwnd), 1731) }.is_err());
            assert_eq!(fs::read(path).unwrap(), source);
            assert_eq!(history.read_version(&document, format, &submitted.id).unwrap().unwrap(), archived_bytes);
        }
    });
}

unsafe extern "system" fn drive(owner: HWND, _: u32, _: usize, _: u32) {
    let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP).ok() }.filter(|popup| *popup != owner);
    let item = DRIVE.with_borrow_mut(|slot| {
        let drive = slot.as_mut()?;
        let step = drive.steps.front()?;
        if let Some(popup) = popup {
            let mut title = [0; 128];
            let count = unsafe { GetWindowTextW(popup, &mut title) } as usize;
            let expected = match step {
                Step::First(_) => "현재 문서의 버전 이력",
                Step::Second(..) => "비교 저장본 선택",
                Step::Result(..) | Step::SwapResult(..) => "두 저장본 비교",
                Step::Label(..) | Step::LabelFirstSave(..) | Step::Current(_) | Step::BudgetCurrent(..) | Step::ListNotice(_) | Step::ToggleNamed(..) => "현재 문서의 버전 이력",
                Step::Name(..) => "저장 버전에 이름 붙이기",
                Step::CurrentResult(_) | Step::BudgetResult => "문서 본문·일반 표 비교",
            };
            if String::from_utf16_lossy(&title[..count]) == expected {
                return drive.steps.pop_front().map(|step| (popup, step));
            }
        }
        if Instant::now() >= drive.deadline {
            unsafe { PostQuitMessage(1) };
        }
        None
    });
    let Some((popup, step)) = item else { return };
    let text = |id| {
        let mut units = [0; 1024];
        let count = unsafe { GetDlgItemTextW(popup, id, &mut units) } as usize;
        String::from_utf16_lossy(&units[..count])
    };
    let select = |name: &str, expected_count: isize| {
        let list = |msg, word, param| unsafe { SendDlgItemMessageW(popup, 100, msg, word, param) }.0;
        let count = list(LB_GETCOUNT, WPARAM(0), LPARAM(0));
        count == expected_count && (0..count as usize).any(|row| {
            let mut units = [0u16; 256];
            let length = list(LB_GETTEXT, WPARAM(row), LPARAM(units.as_mut_ptr() as isize));
            length >= 0 && String::from_utf16_lossy(&units[..length as usize]).ends_with(&format!("    {name}"))
                && list(LB_SETCURSEL, WPARAM(row), LPARAM(0)) == row as isize
        })
    };
    let change = |action| match action {
        None => true,
        Some(Switch::Workspace(path, workspace)) => WorkspaceStore::open(&path).is_ok_and(|mut store| {
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).is_ok()
        }),
        Some(Switch::Tab) => {
            let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
            if let Some(state) = state { state.change_tab_during_test_prompt(owner); }
            state.is_some()
        }
        Some(Switch::LabelRace(path, workspace, document, format, id)) => WorkspaceStore::open(&path).ok()
            .and_then(|mut store| WorkspaceHistory::open_existing(&mut store, workspace).ok().flatten())
            .is_some_and(|history| history.label_version(&document, format, &id, "동시 이름").is_ok()),
    };
    let (command, verified) = match step {
        Step::First(Some(name)) => (102, select(&name, 2)),
        Step::Second(Some(name), action) => (IDOK.0 as usize, change(action) && select(&name, 1)),
        Step::Label(name, status) => (103, status.is_none_or(|status| text(101).contains(status)) && select(&name, 2)),
        Step::LabelFirstSave(name, format) => {
            let verified = select(&name, 1);
            if !verified {
                let rows = unsafe { SendDlgItemMessageW(popup, 100, LB_GETCOUNT, WPARAM(0), LPARAM(0)) }.0;
                eprintln!("{format:?}: 현재 문서의 버전 이력 / 최초 저장본 이름 선택 / expected_rows=1 actual_rows={rows} name={name:?}");
            }
            (103, verified)
        }
        Step::Name(Some(name), action) => {
            let units: Vec<_> = name.encode_utf16().chain([0]).collect();
            let entered = unsafe { SetDlgItemTextW(popup, 105, windows::core::PCWSTR(units.as_ptr())) }.is_ok();
            (IDOK.0 as usize, entered && change(action))
        }
        Step::Name(None, _) => (IDCANCEL.0 as usize, true),
        Step::Current(name) => (IDOK.0 as usize, select(&name, 2)),
        Step::BudgetCurrent(name, count) => (IDOK.0 as usize, select(&name, count)),
        Step::CurrentResult(name) => (IDCANCEL.0 as usize, text(109).starts_with(name)),
        Step::BudgetResult => {
            let current = text(108);
            let saved = text(109);
            (IDCANCEL.0 as usize, current.contains("2행 2열") && current.contains("14,500,000원")
                && saved.starts_with("결재 제출본") && saved.contains("2행 2열") && saved.contains("12,000,000원"))
        }
        Step::ToggleNamed(count, label) => {
            let actual_count = unsafe { SendDlgItemMessageW(popup, 100, LB_GETCOUNT, WPARAM(0), LPARAM(0)) }.0;
            (106, actual_count == count && text(106) == label)
        }
        Step::ListNotice(notice) => (IDCANCEL.0 as usize, text(101).contains(notice)),
        Step::SwapResult(before, after) => (IDOK.0 as usize,
            text(108).starts_with(&before) && text(109).starts_with(&after)
                && text(IDOK.0) == "기준·비교 바꾸기"),
        Step::Result(before, after) => {
            let baseline = text(108);
            let candidate = text(109);
            (IDCANCEL.0 as usize, text(111).contains("기준 저장본") && text(112).contains("비교 저장본")
                && baseline.starts_with(&before) && candidate.starts_with(&after)
                && baseline.contains("2행 1열") && candidate.contains("2행 1열")
                && baseline.contains("빈 셀 텍스트") && candidate.contains("1,450만 원")
                && unsafe { GetDlgItem(Some(popup), 110) }.is_err()
                && text(IDOK.0) == "기준·비교 바꾸기")
        }
        Step::First(None) | Step::Second(None, _) => (IDCANCEL.0 as usize, true),
    };
    DRIVE.with_borrow_mut(|slot| {
        if let Some(drive) = slot { drive.verified &= verified; }
    });
    let command = if verified { command } else { IDCANCEL.0 as usize };
    unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(command)), None) };
}

#[test]
fn history_pane_compares_two_saved_versions_in_both_formats() {
    on_worker_desktop("history_pane_compares_two_saved_versions_in_both_formats", || {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_path_buf()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
        let workspace_dir = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&workspace_dir).unwrap();
        let mut workspace = |name| match store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
            WorkspaceChange::WorkspaceCreated(id) => id,
            change => panic!("{change:?}"),
        };
        let active = workspace("이력 비교");
        let neighbor = workspace("별도 업무");
        let root = scratch.path().join("work");
        fs::create_dir(&root).unwrap();
        store.set_work_root(active, Some(&root)).unwrap();
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: active }).unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.load_view_profile(profile);
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        state.toggle_workspace_pane(hwnd);
        let button = unsafe { GetDlgItem(Some(hwnd), 1706) }.unwrap();
        assert!(unsafe { IsWindowVisible(button) }.as_bool());
        let run = |steps| {
            DRIVE.replace(Some(Drive { steps, deadline: Instant::now() + Duration::from_secs(12), verified: true }));
            let timer = unsafe { SetTimer(Some(hwnd), 0x433, 20, Some(drive)) };
            assert_ne!(timer, 0);
            unsafe { SendMessageW(button, BM_CLICK, None, None) };
            unsafe { KillTimer(Some(hwnd), timer) }.unwrap();
            let result = DRIVE.take().unwrap();
            assert!(result.verified && result.steps.is_empty(), "{:?}", state.preview.borrow().notice());
            assert!(!state.file_prompt.get());
        };

        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = root.join("budget").with_extension(extension);
            let blank = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "예산",
            }).unwrap();
            let split = editor.split_paragraph(version, TextPosition { paragraph, byte: "예산".len() }).unwrap();
            let version = editor.insert_table(split.version, split.caret, 2, 2).unwrap();
            let table = editor.tables(version, split.caret.paragraph).unwrap()[0];
            let cell = CellParagraph { table, row: 1, column: 0, paragraph: 0 };
            fs::write(&path, editor.encode_document(version, format).unwrap()).unwrap();
            assert!(state.create_document_tab(hwnd, Some(path.clone())));
            let tab = state.active_document_tab();
            assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
            state.run_file_command(hwnd, FileCommand::Save);
            let saved_before = fs::read(&path).unwrap();
            let reopened = editor.open_document(&saved_before).unwrap();
            let caret = editor.cell_caret_rect(reopened, CellTextPosition { paragraph: cell, byte: 0 }).unwrap();
            let body = editor.caret_rect(reopened, TextPosition { paragraph, byte: 0 }).unwrap();
            {
                let mut preview = state.preview.borrow_mut();
                let _ = preview.begin_text_drag(caret.x, caret.y + caret.height / 2.0);
                for unit in "1,450만 원".encode_utf16() { assert!(preview.committed_unit(unit)); }
                let _ = preview.begin_text_drag(body.x, body.y + body.height / 2.0);
            }
            state.run_file_command(hwnd, FileCommand::Save);
            let saved_after = fs::read(&path).unwrap();
            let document = state.preview.borrow().workspace_history_document_id(&mut store, active).unwrap().unwrap();
            let history = WorkspaceHistory::open_existing(&mut store, active).unwrap().unwrap();
            let versions = history.versions(&document, format).unwrap();
            assert_eq!(versions.len(), 2);
            let name = |bytes| versions.iter().find(|row| history.read_version(&document, format, &row.id)
                .unwrap().as_deref() == Some(bytes)).unwrap().name.clone();
            let before = name(saved_before.as_slice());
            let after = name(saved_after.as_slice());
            let snapshot = || {
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                (snapshot.version, snapshot.paragraph, snapshot.caret)
            };
            let original = snapshot();
            run([Step::First(None)].into());
            assert_eq!(snapshot(), original);
            run([Step::First(Some(before.clone())), Step::Second(None, None)].into());
            assert_eq!(snapshot(), original);
            run([Step::First(Some(before.clone())), Step::Second(Some(after.clone()), None),
                Step::SwapResult(before.clone(), after.clone()), Step::SwapResult(after.clone(), before.clone()),
                Step::Result(before.clone(), after.clone())].into());
            assert_eq!(snapshot(), original);
            let summary = unsafe { GetDlgItem(Some(hwnd), 1730) }.unwrap();
            let mut summary_text = [0; 1024];
            let size = unsafe { GetWindowTextW(summary, &mut summary_text) } as usize;
            let summary_text = String::from_utf16_lossy(&summary_text[..size]);
            assert!(summary_text.contains(&format!("기준 저장본 · {before}")));
            assert!(summary_text.contains(&format!("비교 저장본 · {after}")));
            assert_eq!(summary_text.matches("2행 1열").count(), 2);
            assert!(unsafe { GetDlgItem(Some(hwnd), 1731) }.is_err());
            assert!(unsafe { GetDlgItem(Some(hwnd), 1732) }.is_err());
            let label = "결재 제출본";
            run([Step::Label(before.clone(), None), Step::Name(None, None), Step::First(None)].into());
            assert!(history.labeled_versions(&document, format).unwrap().is_empty());
            run([Step::ToggleNamed(2, "이름 있는 저장본만"), Step::ToggleNamed(0, "전체 저장본 보기"),
                Step::First(None)].into());
            run([Step::Label(before.clone(), None),
                Step::Name(Some(label), Some(Switch::Workspace(workspace_dir.clone(), neighbor)))].into());
            assert!(history.labeled_versions(&document, format).unwrap().is_empty());
            assert!(state.preview.borrow().notice().unwrap_or_default().contains("변경"));
            store.refresh().unwrap();
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: active }).unwrap();
            run([Step::Label(before.clone(), None), Step::Name(Some(label), None),
                Step::Label(after.clone(), Some("이름을 붙였습니다")), Step::Name(Some(label), None),
                Step::Label(label.into(), Some("이미 사용하는 이름")), Step::Name(None, None),
                Step::First(Some(label.into())), Step::Second(Some(after.clone()), None),
                Step::Result(label.into(), after.clone())].into());
            assert_eq!(snapshot(), original);
            let labeled = history.labeled_versions(&document, format).unwrap();
            assert_eq!(labeled.len(), 1);
            assert_eq!(labeled[0].label, label);
            assert_eq!(labeled[0].version, *versions.iter().find(|row| row.name == before).unwrap());
            run([Step::Label(label.into(), None), Step::Name(Some(label), None),
                Step::First(None)].into());
            assert_eq!(history.labeled_versions(&document, format).unwrap().len(), 1);
            run([Step::Current(label.into()), Step::CurrentResult(label)].into());
            run([Step::ToggleNamed(2, "이름 있는 저장본만"), Step::BudgetCurrent(label.into(), 1),
                Step::CurrentResult(label)].into());
            assert_eq!(snapshot(), original);
            run([Step::First(Some(label.into())), Step::Second(Some(after.clone()),
                Some(Switch::Workspace(workspace_dir.clone(), neighbor)))].into());
            assert!(state.preview.borrow().notice().unwrap_or_default().contains("변경"));
            assert_eq!(snapshot(), original);
            store.refresh().unwrap();
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: active }).unwrap();
            {
                let mut preview = state.preview.borrow_mut();
                preview.restore_history(false);
                let undone = preview.document_version();
                assert_ne!(undone, original.0);
                preview.restore_history(true);
                assert_ne!(preview.document_version(), undone);
            }
            run([Step::First(Some(label.into())), Step::Second(Some(after.clone()), Some(Switch::Tab))].into());
            assert_ne!(state.active_document_tab(), tab);
            assert!(unsafe { GetDlgItem(Some(hwnd), 1730) }.is_err());
            assert!(state.preview.borrow().notice().unwrap_or_default().contains("변경"));
            state.cycle_document_tab(hwnd, true);
            assert_eq!(state.active_document_tab(), tab);
            let older = versions.iter().find(|row| row.name == before).unwrap();
            run([Step::Label(after.clone(), None), Step::Name(Some("동시 이름"), Some(Switch::LabelRace(
                workspace_dir.clone(), active, document.clone(), format, older.id.clone(),
            ))), Step::ListNotice("이미 사용하는 이름")].into());
            assert_eq!(&history.version_by_label(&document, format, "동시 이름").unwrap().unwrap(), older);
            run([Step::Label(after, None), Step::Name(Some("탭 변경"), Some(Switch::Tab))].into());
            assert_ne!(state.active_document_tab(), tab);
            assert!(state.preview.borrow().notice().unwrap_or_default().contains("변경"));
            assert!(history.version_by_label(&document, format, "탭 변경").unwrap().is_none());
            assert_eq!(fs::read(&path).unwrap(), saved_after);
            assert_eq!(history.versions(&document, format).unwrap(), versions);
        }
    });
}
