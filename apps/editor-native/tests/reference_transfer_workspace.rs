#![cfg(windows)]

use jueony_editor_native::{
    Paragraph, ReplaceText, TextRange, model_runtime::ModelSelection, open,
    reference_index::ReferenceIndex,
    reference_transfer::{ReferenceTransferError, ReferenceTransferReview},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};

#[test]
fn a_foreign_citation_rejects_the_entire_review_even_with_identical_visible_evidence() {
    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let mut create_workspace = |name: &str| {
        let WorkspaceChange::WorkspaceCreated(workspace) = store
            .apply(WorkspaceCommand::CreateWorkspace { name: name.into() })
            .unwrap() else { panic!("expected a new workspace") };
        workspace
    };
    let active = create_workspace("검토 업무");
    let other = create_workspace("다른 업무");
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let document = editor.replace_text(ReplaceText {
        version: blank,
        range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
        replacement: "합성 근거 47,500원",
    }).unwrap();

    let mut current = ReferenceIndex::new(active).unwrap();
    let mut foreign = ReferenceIndex::new(other).unwrap();
    let current_source = current.attach(active, "동명 자료".into(), &editor, document).unwrap();
    let foreign_source = foreign.attach(other, "동명 자료".into(), &editor, document).unwrap();
    let local = current.find(active, &[current_source], "47,500원").unwrap().citations.remove(0);
    let outside = foreign.find(other, &[foreign_source], "47,500원").unwrap().citations.remove(0);
    assert_eq!(current.read(active, &local), foreign.read(other, &outside));

    let model = ModelSelection::gemini("gemini-synthetic".into()).unwrap();
    for mixed in [[local.clone(), outside.clone()], [outside, local.clone()]] {
        assert_eq!(
            ReferenceTransferReview::capture(&current, active, &model, &mixed).unwrap_err(),
            ReferenceTransferError::WrongWorkspace,
        );
    }

    let approved = ReferenceTransferReview::capture(&current, active, &model, &[local])
        .unwrap().approve();
    let data = approved.into_data(&current, Some(active), &model).unwrap();
    assert_eq!(data.entries().len(), 1);
}
