//! Documents the previous editor had open in a workspace become unsaved
//! recovery drafts of the imported workspace.
//!
//! The previous editor stored each open document as bytes with a browser file
//! handle and no file path, so a draft is the faithful native form: it opens
//! as an unsaved tab and the user chooses where to save it. Tab order is kept
//! as capture time, oldest first, with the active document as the newest.

use std::time::{SystemTime, UNIX_EPOCH};

use jueony_editor_native::{
    DraftRecovery, DraftRecoveryMetadata, DraftSnapshot,
    workspaces::LegacyWorkspaceDocuments,
};

use crate::profile_directory::ProfileDirectory;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct LegacyDraftReceipt {
    pub(crate) published: usize,
    pub(crate) failed: usize,
}

/// Capture times for one workspace: tab order ascending, active document last.
pub(crate) fn capture_times(count: usize, active: Option<usize>, now_ms: u64) -> Vec<u64> {
    let start = now_ms.saturating_sub(count as u64 + 1);
    (0..count).map(|index| {
        if Some(index) == active { now_ms } else { start + index as u64 }
    }).collect()
}

pub(crate) fn publish_legacy_drafts(
    profile: &ProfileDirectory, imported: &[LegacyWorkspaceDocuments],
) -> LegacyDraftReceipt {
    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX));
    let mut receipt = LegacyDraftReceipt::default();
    for workspace in imported {
        let recovery = profile.for_recovery_workspace(workspace.workspace.get()).ensure().ok()
            .and_then(|directory| DraftRecovery::open(&directory).ok());
        let Some(recovery) = recovery else {
            receipt.failed += workspace.documents.len();
            continue;
        };
        let times = capture_times(workspace.documents.len(), workspace.active, now_ms);
        for (document, captured_at_ms) in workspace.documents.iter().zip(times) {
            let mut editor = jueony_editor_native::open();
            let snapshot = editor.open_document(&document.bytes).ok()
                .and_then(|version| DraftSnapshot::capture(&editor, version, document.format).ok())
                .map(|snapshot| snapshot.with_metadata(DraftRecoveryMetadata {
                    workspace_id: Some(workspace.workspace.get()),
                    display_name: document.name.clone(),
                    dirty: true,
                    captured_at_ms,
                }));
            match snapshot.map(|snapshot| recovery.publish(None, &snapshot)) {
                Some(Ok(_)) => receipt.published += 1,
                _ => receipt.failed += 1,
            }
        }
    }
    receipt
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_directory::ProfileArea;
    use jueony_editor_native::workspaces::{LegacyTabDocument, WorkspaceCommand, WorkspaceStore};
    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};

    #[test]
    fn r14_capture_times_keep_tab_order_and_make_the_active_document_newest() {
        assert_eq!(capture_times(3, Some(1), 1_000), [996, 1_000, 998]);
        assert_eq!(capture_times(2, None, 1_000), [997, 998]);
        assert_eq!(capture_times(0, None, 5), Vec::<u64>::new());
        assert_eq!(capture_times(2, Some(0), 1), [1, 1]);
    }

    #[test]
    fn r14_legacy_documents_become_drafts_of_their_imported_workspace_only() {
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::Recovery).unwrap();
        let mut store = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "가져온 업무" }).unwrap();
        let imported = store.state().active_workspace().unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        let other = store.state().active_workspace().unwrap();

        let mut writer = jueony_editor_native::open();
        let blank = writer.create_document().unwrap();
        let version = writer.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "이전 편집기 문서",
        }).unwrap();
        let documents = [DocumentFormat::Hwp, DocumentFormat::Hwpx].map(|format| LegacyTabDocument {
            name: format!("문서.{}", if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" }),
            format, bytes: writer.encode_document(version, format).unwrap(), dirty: false,
        });
        let receipt = publish_legacy_drafts(&profile, &[LegacyWorkspaceDocuments {
            workspace: imported, documents: documents.to_vec(), active: Some(1),
        }]);
        assert_eq!(receipt, LegacyDraftReceipt { published: 2, failed: 0 });

        let directory = profile.for_recovery_workspace(imported.get()).existing().unwrap().unwrap();
        let recovery = DraftRecovery::open(&directory).unwrap();
        let mut drafts: Vec<_> = recovery.drafts().unwrap().iter()
            .map(|id| recovery.read(id).unwrap().unwrap()).collect();
        drafts.sort_by_key(|draft| draft.metadata().unwrap().captured_at_ms);
        let names: Vec<_> = drafts.iter().map(|draft| draft.metadata().unwrap().display_name.clone()).collect();
        assert_eq!(names, ["문서.hwp", "문서.hwpx"]);
        assert!(drafts.iter().all(|draft| draft.metadata().unwrap().workspace_id == Some(imported.get())));
        assert_eq!(drafts.iter().map(DraftSnapshot::format).collect::<Vec<_>>(), [DocumentFormat::Hwp, DocumentFormat::Hwpx]);
        for draft in &drafts {
            let mut reader = jueony_editor_native::open();
            let restored = draft.restore(&mut reader).unwrap();
            assert_eq!(reader.paragraph(restored, Paragraph { section: 0, index: 0 }).unwrap(), "이전 편집기 문서");
        }
        assert!(profile.for_recovery_workspace(other.get()).existing().unwrap().is_none());

        // Bytes that do not open as a document are counted, not published.
        let broken = LegacyTabDocument { name: "깨진.hwpx".into(), format: DocumentFormat::Hwpx, bytes: b"PK\x03\x04broken".to_vec(), dirty: true };
        let receipt = publish_legacy_drafts(&profile, &[LegacyWorkspaceDocuments { workspace: other, documents: vec![broken], active: None }]);
        assert_eq!(receipt, LegacyDraftReceipt { published: 0, failed: 1 });
    }
}
