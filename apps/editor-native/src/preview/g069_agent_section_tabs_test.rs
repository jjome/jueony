//! G069 (NR-17): a section's default tab spacing changed by an approved agent proposal is saved
//! with the corrected HWPX values (`tabStopVal` in HWPUNIT, `tabStop` twice that, no line cache
//! beside an unresolved tab) and reopens in both formats. The proposal goes through the model job
//! over an injected port, the local review, the approval with its rechecks and one undoable
//! apply, and meets the same protected workspace source and recovery drafts as a manual edit.

use std::{cell::RefCell, fs, io::{Cursor, Read}, path::Path};

use super::agent_port_harness_test::{ScriptedPort, TAB, approve_section_tabs, propose_section_tabs};
use super::*;
use crate::agent_edit_controller::ReviewApplication;
use crate::model_session::ModelSession;
use jueony_editor_native::workspaces::{
    FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore,
};
use sha2::{Digest, Sha256};

/// Two sections, the first with an unresolved tab, as the G069 storage test uses.
const FIXTURE: &[u8] = include_bytes!("../../tests/fixtures/section-default-tabs.hwpx");
const SLOT: &str = r#"{"slot":0}"#;
const GOAL: PageLength = PageLength(6500);

/// Checks each section's saved default tab and that no unresolved tab keeps a line cache.
/// Returns how many unresolved tabs were found and the SHA-256 of each section XML.
fn hwpx_tabs(bytes: &[u8], expected: &[u32]) -> (usize, Vec<[u8; 32]>) {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut unresolved = 0;
    let mut sections = Vec::new();
    for (index, spacing) in expected.iter().enumerate() {
        let mut xml = String::new();
        archive.by_name(&format!("Contents/section{index}.xml")).unwrap().read_to_string(&mut xml).unwrap();
        let section = roxmltree::Document::parse(&xml).unwrap();
        let definition = section.descendants().find(|node| node.has_tag_name("secPr")).unwrap();
        assert_eq!(definition.attribute("tabStopVal").unwrap().parse::<u32>().unwrap(), *spacing);
        assert_eq!(definition.attribute("tabStop").unwrap().parse::<u32>().unwrap(), 2 * spacing);
        assert_eq!(definition.attribute("tabStopUnit"), Some("HWPUNIT"));
        for tab in section.descendants().filter(|node| node.has_tag_name("tab")
            && node.attribute("width") == Some("0") && node.attribute("leader") == Some("0")
            && node.attribute("type") == Some("1"))
        {
            let paragraph = tab.ancestors().find(|node| node.has_tag_name("p")).unwrap();
            assert!(!paragraph.descendants().any(|node| node.has_tag_name("linesegarray")));
            unresolved += 1;
        }
        sections.push(Sha256::digest(xml.as_bytes()).into());
    }
    (unresolved, sections)
}

#[test]
fn g069_agent_section_tabs_save_corrected_values_through_a_protected_workspace_source_in_both_formats() {
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("work");
        fs::create_dir(&root).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "탭" }).unwrap() else { panic!("workspace") };
        store.set_work_root(workspace, Some(&root)).unwrap();
        let path = root.join(format!("tabs.{extension}"));
        let input = {
            let mut seed = jueony_editor_native::open();
            let fixture = seed.open_document(FIXTURE).unwrap();
            seed.encode_document(fixture, format).unwrap()
        };
        fs::write(&path, &input).unwrap();
        let relative = FolderRelativePath::parse(Path::new(path.file_name().unwrap())).unwrap();
        let protect = |store: &WorkspaceStore, protected: bool| {
            let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
            WorkspaceMutations::for_workspace(root, scratch.path(), workspace).unwrap()
                .protect_file(&relative, protected).unwrap();
        };

        let mut preview = Preview::new().unwrap();
        preview.open_file(path.clone()).unwrap();
        let opened = preview.version;
        preview.editor.bind_workspace_edit_policy(opened, Some(scratch.path().to_owned()), path.clone());
        let (_, section, before) = preview.current_section_tabs().unwrap();
        assert_eq!(section, 0);
        assert_ne!(before, GOAL);
        let neighbor = preview.editor.section_default_tab_spacing(opened, 1).unwrap();
        let port = ScriptedPort::replying(&[SLOT, SLOT]);
        let session = ModelSession::default();

        // A protected source refuses the approved change exactly as it refuses the manual one.
        protect(&store, true);
        assert_eq!(preview.editor.set_section_default_tab_spacing(opened, section, GOAL),
            Err(DocumentError::ProtectedDocument));
        let target = propose_section_tabs(&port, preview.capture_agent_section_tabs(TAB, GOAL).unwrap()).unwrap();
        let preview = RefCell::new(preview);
        assert!(matches!(approve_section_tabs(&session, &preview, target), ReviewApplication::Notice(_)));
        {
            let preview = preview.borrow();
            assert_eq!(preview.version, opened);
            assert_eq!(preview.editor.section_default_tab_spacing(opened, section), Ok(before));
            assert_eq!(preview.editor.history_availability(opened), (false, false));
        }
        assert_eq!(fs::read(&path).unwrap(), input);
        protect(&store, false);

        // A draft taken before the change keeps the old spacing; one taken after has the new one.
        let earlier = preview.borrow().recovery_snapshot(opened).unwrap();
        let target = propose_section_tabs(&port, preview.borrow().capture_agent_section_tabs(TAB, GOAL).unwrap()).unwrap();
        assert!(matches!(approve_section_tabs(&session, &preview, target), ReviewApplication::Changed));
        let mut preview = preview.into_inner();
        let applied = preview.version;
        assert_eq!(applied.revision, opened.revision + 1);
        assert_eq!(preview.editor.section_default_tab_spacing(applied, section), Ok(GOAL));
        assert_eq!(preview.editor.section_default_tab_spacing(applied, 1), Ok(neighbor));
        assert_eq!(preview.editor.history_availability(applied), (true, false));
        let later = preview.recovery_snapshot(applied).unwrap();
        for (snapshot, spacing) in [(&earlier, before), (&later, GOAL)] {
            let mut restored = Preview::new().unwrap();
            restored.restore_untitled(snapshot).unwrap();
            assert_eq!(restored.editor.section_default_tab_spacing(restored.version, section), Ok(spacing));
        }
        assert_eq!(fs::read(&path).unwrap(), input, "recovery never saves the source");

        // The bound save writes the corrected values; a new editor reopens and saves them again.
        let layout = preview.editor.page_layout(applied, 0..2).unwrap();
        preview.save_file().unwrap();
        let saved = fs::read(&path).unwrap();
        let first = (format == DocumentFormat::Hwpx).then(|| {
            let (unresolved, sections) = hwpx_tabs(&saved, &[GOAL.0, neighbor.0]);
            assert!(unresolved > 0, "the fixture keeps its unresolved tab");
            sections
        });
        let mut reopened = jueony_editor_native::open();
        let version = reopened.open_file(path.clone()).unwrap();
        assert_eq!(reopened.section_default_tab_spacing(version, section), Ok(GOAL));
        assert_eq!(reopened.section_default_tab_spacing(version, 1), Ok(neighbor));
        assert_eq!(reopened.page_layout(version, 0..2).unwrap(), layout);
        reopened.save_document(version).unwrap();
        if let Some(first) = first {
            assert_eq!(hwpx_tabs(&fs::read(&path).unwrap(), &[GOAL.0, neighbor.0]).1, first);
        }
        drop(reopened);

        // Opening the saved file again starts a new document with the new spacing and no history.
        preview.open_file(path.clone()).unwrap();
        let undo_target = preview.version;
        assert_eq!(preview.editor.section_default_tab_spacing(undo_target, section), Ok(GOAL));
        assert_eq!(preview.editor.history_availability(undo_target), (false, false));
        println!("{format:?}: agent tab spacing saved SHA-256 {:x}", Sha256::digest(&saved));
    }
}

#[test]
fn g069_agent_section_tabs_undo_restores_the_saved_old_values_in_both_formats() {
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join(format!("tabs.{extension}"));
        let input = {
            let mut seed = jueony_editor_native::open();
            let fixture = seed.open_document(FIXTURE).unwrap();
            seed.encode_document(fixture, format).unwrap()
        };
        fs::write(&path, &input).unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(path.clone()).unwrap();
        let opened = preview.version;
        let (_, section, before) = preview.current_section_tabs().unwrap();
        let neighbor = preview.editor.section_default_tab_spacing(opened, 1).unwrap();
        let original_layout = preview.editor.page_layout(opened, 0..2).unwrap();
        let port = ScriptedPort::replying(&[SLOT]);
        let target = propose_section_tabs(&port, preview.capture_agent_section_tabs(TAB, GOAL).unwrap()).unwrap();
        let preview = RefCell::new(preview);
        assert!(matches!(approve_section_tabs(&ModelSession::default(), &preview, target), ReviewApplication::Changed));
        let mut preview = preview.into_inner();
        preview.save_file().unwrap();

        preview.restore_history(false);
        let undone = preview.version;
        assert_eq!(preview.editor.section_default_tab_spacing(undone, section), Ok(before));
        assert_eq!(preview.editor.page_layout(undone, 0..2).unwrap(), original_layout);
        assert_eq!(preview.editor.history_availability(undone), (false, true));
        preview.save_file().unwrap();
        let saved = fs::read(&path).unwrap();
        if format == DocumentFormat::Hwpx {
            hwpx_tabs(&saved, &[before.0, neighbor.0]);
        }
        let mut reopened = jueony_editor_native::open();
        let version = reopened.open_file(path).unwrap();
        assert_eq!(reopened.section_default_tab_spacing(version, section), Ok(before));
        assert_eq!(reopened.page_layout(version, 0..2).unwrap(), original_layout);
    }
}
