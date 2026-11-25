use jueony_editor_native::{DocumentVersion, Jueony};

use super::agent_cell_width::{Selection, sizes};
use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

pub(crate) struct CellAlignmentReview {
    owner: SplitPrimaryTarget,
}

impl CellAlignmentReview {
    pub(crate) fn prepare(editor: &Jueony, selection: Selection) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let original_sizes = sizes(editor, selection)?;
        if editor.cell_centered(version, cell).map_err(document_error)? {
            return Err(AgentEditError::InvalidRange);
        }
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        preflight_document(editor, version, format, |copy, version| {
            let changed = copy.center_cell_paragraph(version, cell).map_err(document_error)?;
            if !copy.cell_centered(changed, cell).map_err(document_error)?
                || sizes(copy, Selection { version: changed, ..selection })? != original_sizes
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(changed)
        }, |copy, changed, path| {
            copy.save_new_file(changed, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, version, reopened, saved| {
            verify_copy(before, version, reopened, saved)?;
            if before.cell_centered(version, cell).map_err(document_error)?
                != reopened.cell_centered(saved, cell).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        let describe = |value| format!("{}행 {}열 · 셀 문단 전체 · {}", cell.row + 1, cell.column + 1, value);
        Ok((Self { owner }, AgentReviewText {
            before: describe("가운데 정렬 아님"), after: describe("가운데 정렬"), changed: 1,
        }))
    }

    pub(crate) fn verify(&self, editor: &Jueony, selection: Selection) -> Result<(), AgentEditError> {
        self.owner.verify(editor, selection.version, selection.page, Some(selection.cell), selection.format)
    }

    pub(crate) fn apply_after_confirmation(
        self, confirmed: bool, editor: &mut Jueony, selection: Selection,
    ) -> Result<DocumentVersion, AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        if !confirmed {
            return Ok(version);
        }
        self.owner.verify(editor, version, page, Some(cell), format)?;
        editor.center_cell_paragraph(version, cell).map_err(document_error)
    }
}

#[cfg(all(test, windows))]
#[test]
fn a033_cell_alignment_rejects_late_lock_and_source_replacement() {
    use jueony_editor_native::{
        CellParagraph, CellTextRange, DocumentError, DocumentFormat, PageLength, Paragraph, ReplaceCellText, TextPosition, open,
        workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore},
    };
    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    let root = scratch.path().join("work");
    std::fs::create_dir(&profile).unwrap();
    std::fs::create_dir(&root).unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "A033 test" }).unwrap() else { panic!() };
    store.set_work_root(workspace, Some(&root)).unwrap();
    let work_root = store.state().workspace(workspace).unwrap().work_root().unwrap();
    let policy = WorkspaceMutations::for_workspace(work_root, &profile, workspace).unwrap();
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let table = seed.insert_table_with_width(blank, at, 2, 2, PageLength(24000)).unwrap();
    let cell = CellParagraph { table: table.table, row: 0, column: 0, paragraph: 0 };
    let version = seed.replace_cell_text(ReplaceCellText {
        version: table.version, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "한🙂",
    }).unwrap().version;
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let file = format!("locked.{extension}");
        let path = root.join(&file);
        let bytes = seed.encode_document(version, format).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let mut editor = open();
        let current = editor.open_file(path.clone()).unwrap();
        editor.bind_workspace_edit_policy(current, Some(profile.clone()), path.clone());
        let selection = Selection { version: current, page: 0, cell, format };
        let relative = FolderRelativePath::parse(std::path::Path::new(&file)).unwrap();

        let (review, _) = CellAlignmentReview::prepare(&editor, selection).unwrap();
        policy.protect_file(&relative, true).unwrap();
        assert!(review.apply_after_confirmation(true, &mut editor, selection).is_err());
        policy.protect_file(&relative, false).unwrap();
        assert_eq!(editor.cell_centered(current, cell), Ok(false));
        assert_eq!(editor.undo(current), Err(DocumentError::HistoryUnavailable));

        let (review, _) = CellAlignmentReview::prepare(&editor, selection).unwrap();
        std::fs::rename(&path, root.join(format!("old.{extension}"))).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(review.apply_after_confirmation(true, &mut editor, selection), Err(AgentEditError::SourceChanged));
        assert_eq!(editor.cell_centered(current, cell), Ok(false));
        assert_eq!(editor.undo(current), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
}
