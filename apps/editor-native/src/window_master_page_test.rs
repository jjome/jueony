use super::*;
use jueony_editor_native::{PageLength, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::UI::WindowsAndMessaging::{GetMenuItemCount, GetMenuItemID, GetSubMenu, SendMessageW};

#[test]
fn master_page_menu_edits_moves_and_removes_one_line_in_both_formats() {
    on_test_desktop("MasterLine", |desktop| {
        windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
        windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        let previous = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
        let result = std::panic::catch_unwind(exercise_master_line);
        assert!(unsafe { SetThreadDesktop(previous) }.as_bool());
        result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    });
}

fn exercise_master_line() {
    let window = Window::create().unwrap();
    let file_menu = unsafe { GetSubMenu(crate::document_menu::document_menu(window.hwnd), 0) };
    assert!((0..unsafe { GetMenuItemCount(Some(file_menu)) }).any(|position| {
        (unsafe { GetMenuItemID(file_menu, position) }) == MenuCommand::SectionMasterLine as u32
    }));
    assert_eq!(MenuCommand::SectionMasterLine as u32, 1518);
    assert_eq!(MenuCommand::ResizePicture as u32, 1516);
    assert_eq!(MenuCommand::SectionColumnsDialog as u32, 1517);
    let scratch = tempfile::tempdir().unwrap();
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 },
        replacement: "본문다음 구역",
    }).unwrap();
    fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph: first, byte: "본문".len() }).unwrap();
    let paper = fixture.section_page_setup(1).unwrap();
    fixture.set_section_page_setup(1, rhwp_wrap::SectionPageSetup {
        orientation: rhwp_wrap::PageOrientation::Landscape, ..paper
    }).unwrap();
    fixture.set_section_master_text(1, Some(&rhwp_wrap::MasterPageText {
        text: "이웃 바탕쪽".into(), x: rhwp_wrap::PageLength(3000), y: rhwp_wrap::PageLength(3500),
        font_size: 1400, color: [19, 53, 101], bold: true,
    })).unwrap();

    let mut editor = open();
    let command = |cmd| unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(cmd as usize)), None) };
    for (format, suffix) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
        let bytes = fixture.encode(format).unwrap();
        let source = scratch.path().join(format!("master-source.{suffix}"));
        std::fs::write(&source, &bytes).unwrap();
        let original = editor.open_file(source.clone()).unwrap();
        let before = editor.page_layout(original, 0..2).unwrap();
        let base = {
            let mut preview = window.state.preview.borrow_mut();
            preview.open_file(source.clone()).unwrap();
            window.state.sync_active_tsf(&mut preview);
            preview.body_insertion().unwrap()
        };
        submit_master_dialog(&window, "", "취소 문구", false);
        assert_eq!(window.state.preview.borrow().body_insertion().unwrap(), base);
        submit_master_dialog(&window, "", "바탕🙂", true);
        let added = window.state.preview.borrow().body_insertion().unwrap();
        assert_eq!(added.0.revision, base.0.revision + 1);
        assert_eq!(added.1, base.1);
        assert!(window.state.preview.borrow().page().unwrap().text.iter().any(|run| run.text == "바탕🙂"));
        let master = |window: &Window| window.state.preview.borrow().page().unwrap().text.iter()
            .find(|run| run.text == "바탕🙂").unwrap().clone();
        let previous = master(&window);
        let try_position = |value, accept| submit_dialog(
            &window, MenuCommand::SectionMasterPosition, "1200", value, accept,
        );
        try_position("2600", false);
        assert_eq!(window.state.preview.borrow().body_insertion().unwrap(), added);
        try_position("999999", true);
        assert_eq!(window.state.preview.borrow().body_insertion().unwrap(), added);
        try_position("2600", true);
        let moved = window.state.preview.borrow().body_insertion().unwrap();
        assert_eq!(moved.0.revision, added.0.revision + 1);
        assert_eq!(moved.1, added.1);
        let after = master(&window);
        assert!(after.bounds.x > previous.bounds.x);
        assert!(after.baseline_y == previous.baseline_y);
        assert_eq!(after.font_size, previous.font_size);
        assert_eq!(after.font_weight, previous.font_weight);
        command(MenuCommand::Undo);
        assert_eq!(master(&window), previous);
        command(MenuCommand::Redo);
        assert_eq!(master(&window), after);
        submit_master_dialog(&window, "바탕🙂", "새 문구", true);
        let output = scratch.path().join(format!("master-updated.{suffix}"));
        window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.section_master_line(reopened, 0).unwrap().as_deref(), Some("새 문구"));
        assert_eq!(editor.section_master_line(reopened, 1), Ok(Some("이웃 바탕쪽".into())));
        assert_eq!(editor.section_master_position(reopened, 1), Ok(PageLength(3000)));
        assert_eq!(editor.section_master_position(reopened, 0), Ok(PageLength(2600)));
        let text = editor.page_layout(reopened, 0..1).unwrap().pages[0].text.iter()
            .find(|run| run.text == "새 문구").unwrap().clone();
        assert_eq!(text.bounds.x, after.bounds.x);
        assert_eq!(text.baseline_y, after.baseline_y);
        assert_eq!(editor.page_layout(reopened, 1..2).unwrap().pages[0], before.pages[1]);
        assert_eq!(editor.section_page_setup(reopened, 1), editor.section_page_setup(original, 1));
        submit_master_dialog(&window, "새 문구", "", true);
        let removed = scratch.path().join(format!("master-removed.{suffix}"));
        window.state.preview.borrow_mut().save_new_file(removed.clone()).unwrap();
        let reopened = editor.open_file(removed).unwrap();
        assert_eq!(editor.section_master_line(reopened, 0), Ok(None));
        assert_eq!(editor.page_layout(reopened, 0..2).unwrap(), before);
        command(MenuCommand::Undo);
        assert_eq!(window.state.preview.borrow().current_master_line().unwrap().1.as_deref(), Some("새 문구"));
        command(MenuCommand::Redo);
        assert_eq!(window.state.preview.borrow().current_master_line().unwrap().1, None);
        assert_eq!(std::fs::read(source).unwrap(), bytes);

        let mut protected = rhwp_wrap::open_document(&bytes).unwrap();
        protected.set_section_master_text(0, Some(&rhwp_wrap::MasterPageText {
            text: "첫 줄\n둘째 줄".into(), x: rhwp_wrap::PageLength(1200), y: rhwp_wrap::PageLength(3000),
            font_size: 1000, color: [0; 3], bold: false,
        })).unwrap();
        let input = protected.encode(format).unwrap();
        let path = scratch.path().join(format!("multiline.{suffix}"));
        std::fs::write(&path, &input).unwrap();
        let before = {
            let mut preview = window.state.preview.borrow_mut();
            preview.open_file(path.clone()).unwrap();
            window.state.sync_active_tsf(&mut preview);
            assert!(preview.current_master_line().is_err());
            assert!(preview.current_master_position().is_err());
            preview.body_insertion().unwrap()
        };
        command(MenuCommand::SectionMasterLine);
        command(MenuCommand::SectionMasterPosition);
        assert_eq!(window.state.preview.borrow().body_insertion().unwrap(), before);
        assert_eq!(std::fs::read(path).unwrap(), input);
    }
}

fn submit_master_dialog(window: &Window, initial: &'static str, input: &'static str, accept: bool) {
    submit_dialog(window, MenuCommand::SectionMasterLine, initial, input, accept);
}

fn submit_dialog(window: &Window, menu: MenuCommand, initial: &'static str, input: &'static str, accept: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_ENABLEDPOPUP, GetWindow, GetDlgItemTextW, IDCANCEL, IDOK, KillTimer, SetDlgItemTextW, SetTimer,
    };
    thread_local! {
        static ENTRY: Cell<Option<(&'static str, &'static str, bool)>> = const { Cell::new(None) };
        static PASSED: Cell<bool> = const { Cell::new(false) };
    }
    unsafe extern "system" fn submit(owner: HWND, _: u32, timer: usize, _: u32) {
        let Some((initial, input, accept)) = ENTRY.get() else { return };
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if dialog == owner { return; }
        let mut original = [0; 32];
        let size = unsafe { GetDlgItemTextW(dialog, 610, &mut original) } as usize;
        let input: Vec<_> = input.encode_utf16().chain([0]).collect();
        let entered = unsafe { SetDlgItemTextW(dialog, 610, PCWSTR(input.as_ptr())) }.is_ok();
        PASSED.set(entered && String::from_utf16_lossy(&original[..size]) == initial);
        ENTRY.set(None);
        let _ = unsafe { KillTimer(Some(owner), timer) };
        let command = if accept { IDOK } else { IDCANCEL };
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None) };
    }
    ENTRY.set(Some((initial, input, accept)));
    PASSED.set(false);
    assert_ne!(unsafe { SetTimer(Some(window.hwnd), 194, 10, Some(submit)) }, 0);
    unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None) };
    let _ = unsafe { KillTimer(Some(window.hwnd), 194) };
    assert!(PASSED.get(), "the registered dialog displayed and accepted its expected fields");
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn master_position_recipe_guards_source_and_approval_in_both_formats() {
    use jueony_editor_native::{DocumentFormat, macro_replay::{DocumentMacro, MasterPositionProposal, ReplayError}};
    use std::collections::BTreeMap;

    on_test_desktop("MasterPositionRecipe", |_| {
        let scratch = tempfile::tempdir().unwrap();
        let macros = MacroStore::open(scratch.path()).unwrap();
        let mut workspaces = WorkspaceStore::open(scratch.path()).unwrap();
        let jueony_editor_native::workspaces::WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
            jueony_editor_native::workspaces::WorkspaceCommand::CreateWorkspace { name: "합성 바탕쪽" },
        ).unwrap() else { panic!("workspace creation") };
        let mut legacy = DocumentMacro::default();
        legacy.add_replacement("old", "new").unwrap();
        macros.save_recording(workspace, "legacy", &legacy).unwrap();
        let initial_store = scratch.path().join(format!("macro-definitions-{}.recordings.json", workspace.get()));
        let legacy_bytes = std::fs::read(&initial_store).unwrap();
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&legacy_bytes).unwrap()["schema"], 1);

        for (format, suffix) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            let seeded = editor.set_section_master_line(blank, 0, Some("바탕🙂")).unwrap();
            let source = scratch.path().join(format!("source.{suffix}"));
            editor.save_new_file(seeded, source.clone()).unwrap();
            let before = std::fs::read(&source).unwrap();
            let current = editor.open_file(source.clone()).unwrap();
            assert!(MasterPositionProposal::preview(&editor, current, 0, PageLength(u32::MAX)).is_err());
            assert!(MasterPositionProposal::preview(&editor, current, 0, PageLength(1200)).is_err());
            let proposal = || MasterPositionProposal::preview(&editor, current, 0, PageLength(2600)).unwrap();
            let review = proposal();
            assert_eq!(review.review().before, PageLength(1200));
            assert_eq!(review.review().after, PageLength(2600));
            drop(review);
            let approved = proposal().approve();
            let stale = proposal().approve();
            let mut recipe = DocumentMacro::default();
            let moved = recipe.record_master_position(&mut editor, current, approved).unwrap();
            assert_eq!(moved.revision, current.revision + 1);
            assert!(stale.apply(&mut editor, moved).is_err());
            macros.save_recording(workspace, suffix, &recipe).unwrap();
            let loaded = macros.load_recording(workspace, suffix).unwrap().unwrap();
            assert_eq!(loaded, recipe);
            assert_eq!(macros.load_recording(workspace, "legacy").unwrap(), Some(legacy.clone()));
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&std::fs::read(&initial_store).unwrap()).unwrap()["schema"], 8);
            let original = editor.open_document(&before).unwrap();
            assert!(matches!(loaded.preview_recorded_master_position(&editor, original, 1), Err(ReplayError::ChangedMasterPosition)));
            let replay = loaded.preview_recorded_master_position(&editor, original, 0).unwrap().approve();
            let replayed = replay.apply(&mut editor, original).unwrap();
            let undone = editor.undo(replayed).unwrap();
            assert_eq!(editor.section_master_position(undone, 0), Ok(PageLength(1200)));
            let redone = editor.redo(undone).unwrap();
            assert_eq!(editor.section_master_position(redone, 0), Ok(PageLength(2600)));

            let output = scratch.path().join(format!("result.{suffix}"));
            std::fs::write(&output, loaded.replay(&before, format, &BTreeMap::new()).unwrap()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.section_master_position(reopened, 0), Ok(PageLength(2600)));
            assert_eq!(editor.section_master_line(reopened, 0).unwrap().as_deref(), Some("바탕🙂"));
            assert_eq!(std::fs::read(source).unwrap(), before);
            let original = editor.open_document(&before).unwrap();
            let shifted = editor.set_section_master_position(original, 0, PageLength(1800)).unwrap();
            assert!(matches!(loaded.preview_recorded_master_position(&editor, shifted, 0), Err(ReplayError::ChangedMasterPosition)));
            let altered = editor.set_section_master_line(shifted, 0, Some("다른 바탕")).unwrap();
            let restored = editor.set_section_master_position(altered, 0, PageLength(1200)).unwrap();
            assert!(matches!(loaded.preview_recorded_master_position(&editor, restored, 0), Err(ReplayError::ChangedMasterPosition)));

            let mut complex = rhwp_wrap::new_document(NewDocument::default()).unwrap();
            complex.set_section_master_text(0, Some(&rhwp_wrap::MasterPageText {
                text: "첫 줄\n둘째 줄".into(), x: rhwp_wrap::PageLength(1200), y: rhwp_wrap::PageLength(3000),
                font_size: 1000, color: [0; 3], bold: false,
            })).unwrap();
            let wrapped = match format {
                DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
                DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
            };
            let compound = editor.open_document(&complex.encode(wrapped).unwrap()).unwrap();
            assert!(loaded.preview_recorded_master_position(&editor, compound, 0).is_err());
        }
    });
}
