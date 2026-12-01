//! G035 agent: an AI edit still pending when an unsaved workspace draft is
//! restored into its tab is refused, and an AI edit already applied returns
//! from its draft with the document's unsaved state but without its undo
//! history, in HWP and HWPX. The edit is the local agent review of an empty
//! header, which goes through the same staged review, approval and single
//! apply as the provider proposals.

use super::*;
use jueony_editor_native::{DraftRecoveryMetadata, DraftSnapshot};

const AT: TextPosition = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
const FORMATS: [(rhwp_wrap::DocumentFormat, DocumentFormat, &str); 2] = [
    (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
    (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
];

/// Two sections without headers, so the second can take a new direct header.
fn two_sections(format: rhwp_wrap::DocumentFormat) -> Vec<u8> {
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument};
    let mut seed = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let start = BodyParagraph { section: 0, paragraph: 0 };
    seed.apply(DocumentEdit::ReplaceText {
        range: rhwp_wrap::TextRange { paragraph: start, bytes: 0..0 }, replacement: "FirstSecond",
    }).unwrap();
    seed.insert_section_break(rhwp_wrap::TextPosition { paragraph: start, byte: 5 }).unwrap();
    seed.encode(format).unwrap()
}

fn open_second_section(state: &WindowState, owner: HWND, path: &std::path::Path) {
    state.open_document_path(owner, path.to_path_buf());
    unsafe {
        let _ = SetActiveWindow(owner);
        let _ = SetFocus(Some(owner));
    }
    state.navigate_document_page(owner, PageDirection::Next);
    let mut preview = state.preview.borrow_mut();
    preview.return_from_story(AT);
    state.sync_active_tsf(&mut preview);
}

/// Approves the local empty-header review and returns its queued apply.
fn approve_header_creation(owner: HWND) -> MSG {
    REVIEW_ACTION.set(Some((true, Instant::now() + Duration::from_secs(5))));
    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
    assert_ne!(timer, 0);
    menu(owner, MenuCommand::AgentCreateHeader);
    unsafe { let _ = KillTimer(Some(owner), timer); }
    crate::window::window_tabs_test::fail_on_modal_hook_failure();
    assert!(REVIEW_ACTION.take().is_none(), "the local review opened and was approved");
    let mut queued = MSG::default();
    assert!(unsafe { PeekMessageW(&mut queued, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool());
    queued
}

fn saved_copy(state: &WindowState, path: std::path::PathBuf) -> (jueony_editor_native::Jueony, DocumentVersion) {
    state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
    let mut reader = jueony_editor_native::open();
    let saved = reader.open_file(path).unwrap();
    (reader, saved)
}

/// G035 agent: an approved AI edit queued before a restored draft replaces
/// the tab's document is refused when it arrives; the restored draft keeps
/// its own unsaved edit and stays unbound, and the original file is untouched.
#[test]
fn g035_agent_pending_apply_is_refused_after_a_restored_draft_replaces_the_tab() {
    window_tabs_test::on_worker_desktop("g035_agent_pending_apply_is_refused_after_a_restored_draft_replaces_the_tab", || {
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        let (state, owner) = (&window.state, window.hwnd);
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "G035 agent pending apply steps".to_owned());
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        for (engine_format, format, ext) in FORMATS {
            let bytes = two_sections(engine_format);
            let path = scratch.path().join(format!("pending.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            // The unsaved workspace draft: the same document with an unsaved body edit.
            let draft = {
                let mut reader = jueony_editor_native::open();
                let opened = reader.open_document(&bytes).unwrap();
                let edited = reader.replace_text(ReplaceText {
                    version: opened, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                    replacement: "복구 ",
                }).unwrap();
                DraftSnapshot::capture(&reader, edited, format).unwrap().with_metadata(DraftRecoveryMetadata {
                    workspace_id: None, display_name: "복구 초안".into(), dirty: true, captured_at_ms: 35,
                })
            };

            open_second_section(state, owner, &path);
            let queued = approve_header_creation(owner);
            {
                let mut preview = state.preview.borrow_mut();
                preview.restore_untitled(&draft).unwrap();
                state.sync_active_tsf(&mut preview);
            }
            let restored = state.preview.borrow().document_version();
            unsafe { DispatchMessageW(&queued); }
            assert!(state.preview.borrow().is_current_version(restored), "{ext}: the stale apply changed nothing");
            assert!(state.preview.borrow().has_unsaved_changes(), "{ext}: the restored draft stays unsaved");
            assert!(state.preview.borrow().file_path().is_none(), "{ext}: the draft is restored unbound");
            assert!(!state.model_session.has_request());

            let (reader, saved) = saved_copy(state, scratch.path().join(format!("restored.{ext}")));
            assert!(reader.paragraph(saved, Paragraph { section: 0, index: 0 }).unwrap().starts_with("복구 "), "{ext}");
            for page in [0, 1] {
                for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
                    assert_eq!(reader.direct_page_header_footer(saved, page, kind).unwrap(), None, "{ext}: no header was created");
                }
            }
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
    });
}

/// G035 agent: an applied AI edit is captured in the unsaved draft and
/// returns from it in a new window as an unbound, unsaved document with the
/// created header, while the edit is no longer undoable there.
#[test]
fn g035_agent_applied_edit_returns_from_its_draft_unsaved_and_without_history() {
    window_tabs_test::on_worker_desktop("g035_agent_applied_edit_returns_from_its_draft_unsaved_and_without_history", || {
        let scratch = tempfile::tempdir().unwrap();
        for (engine_format, _, ext) in FORMATS {
            let bytes = two_sections(engine_format);
            let path = scratch.path().join(format!("applied.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            // The window that applies the edit and leaves its unsaved draft.
            let draft = {
                let window = Window::create().unwrap();
                let (state, owner) = (&window.state, window.hwnd);
                let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "G035 agent applied edit steps".to_owned());
                state.enable_document_tabs(owner).unwrap();
                unsafe { let _ = ShowWindow(owner, SW_SHOW); }
                open_second_section(state, owner, &path);
                let queued = approve_header_creation(owner);
                unsafe { DispatchMessageW(&queued); }
                assert_eq!(state.preview.borrow().header_footer_for_edit(HeaderFooterKind::Header).unwrap().map(|(_, _, text)| text),
                    Some(String::new()), "{ext}: the approved edit applied once");
                let draft = {
                    let preview = state.preview.borrow();
                    preview.recovery_snapshot(preview.document_version()).unwrap()
                };
                assert!(draft.metadata().is_some_and(|metadata| metadata.dirty), "{ext}: the draft records unsaved changes");
                // Saved as a copy so dropping the window asks nothing.
                let _ = saved_copy(state, scratch.path().join(format!("applied-copy.{ext}")));
                draft
            };

            // Only one editor window class can be registered at a time, so the
            // restart is a new window after the first is gone.
            let restarted = Window::create().unwrap();
            let (restored_state, restored_owner) = (&restarted.state, restarted.hwnd);
            let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(
                restored_owner, || "G035 agent restored draft steps".to_owned(),
            );
            restored_state.enable_document_tabs(restored_owner).unwrap();
            {
                let mut preview = restored_state.preview.borrow_mut();
                preview.restore_untitled(&draft).unwrap();
                restored_state.sync_active_tsf(&mut preview);
            }
            assert!(restored_state.preview.borrow().has_unsaved_changes(), "{ext}: the restored draft is unsaved");
            assert!(restored_state.preview.borrow().file_path().is_none(), "{ext}: the restored draft is unbound");
            let version = restored_state.preview.borrow().document_version();
            menu(restored_owner, MenuCommand::Undo);
            assert!(restored_state.preview.borrow().is_current_version(version), "{ext}: history is not restored");

            let (reader, saved) = saved_copy(restored_state, scratch.path().join(format!("restored.{ext}")));
            let created = reader.direct_page_header_footer(saved, 1, HeaderFooterKind::Header).unwrap().unwrap();
            assert_eq!(created.anchor.section, 1);
            assert_eq!(reader.header_footer_text(saved, created), Ok(""));
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            // Dropping the window tears it down without posting a quit to this thread.
            drop(_watchdog);
            drop(restarted);
        }
    });
}
