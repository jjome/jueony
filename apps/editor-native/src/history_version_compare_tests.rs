use super::*;
use crate::{
    CellParagraph, CellTextRange, DocumentSourceLocation, Paragraph, ReplaceCellText, ReplaceText,
    TextPosition, TextRange,
    document_compare::{FlatTableComparison, ParagraphChangeKind},
    workspaces::{WorkspaceChange, WorkspaceCommand},
};
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}};

fn record_fixture(
    store: &WorkspaceStore, workspace: WorkspaceId, document: &str, format: DocumentFormat,
    name: &str, before: &[u8], after: &[u8],
) {
    use jueony_document_history_gix::{Format, History};
    // Fixture writes must finish before taking the full repository snapshot.
    let repository = store.directory().join("DocumentHistory").join(format!("workspace-{}.git", workspace.get()));
    let history = History::open(&repository).unwrap();
    let format = match format {
        DocumentFormat::Hwp => Format::Hwp,
        DocumentFormat::Hwpx => Format::Hwpx,
    };
    history.record_edit(document, format, name, before, after).unwrap();
}

fn repository_files(repository: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn visit(root: &Path, directory: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(directory).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                visit(root, &path, files);
            } else {
                files.insert(path.strip_prefix(root).unwrap().to_owned(), fs::read(&path).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    visit(repository, repository, &mut files);
    files
}

#[test]
fn compares_two_git_versions_in_both_formats_without_editing_live_documents_or_history() {
    let temp = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(temp.path()).unwrap();
    let mut create = |name| match store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
        WorkspaceChange::WorkspaceCreated(id) => id,
        change => panic!("{change:?}"),
    };
    let workspace = create("A");
    let other_workspace = create("B");
    store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
    let history = WorkspaceHistory::open(&mut store, workspace).unwrap();
    let other_history = WorkspaceHistory::open(&mut store, other_workspace).unwrap();
    let repo = store.directory().join("DocumentHistory");
    for (format, other_format, ext) in [
        (DocumentFormat::Hwp, DocumentFormat::Hwpx, "hwp"),
        (DocumentFormat::Hwpx, DocumentFormat::Hwp, "hwpx"),
    ] {
        let mut live = crate::open();
        let body = Paragraph { section: 0, index: 0 };
        let replace_body = |editor: &mut Jueony, version, bytes, replacement| {
            editor.replace_text(ReplaceText { version, range: TextRange { paragraph: body, bytes }, replacement }).unwrap()
        };
        let blank = live.create_document().unwrap();
        let first = replace_body(&mut live, blank, 0..0, "기준 📝");
        let split = live.split_paragraph(first, TextPosition { paragraph: body, byte: "기준 📝".len() }).unwrap();
        let first = live.insert_table(split.version, split.caret, 2, 2).unwrap();
        let table = live.tables(first, split.caret.paragraph).unwrap()[0];
        let cell = CellParagraph { table, row: 1, column: 0, paragraph: 0 };
        let original = live.encode_document(first, format).unwrap();
        let wrong_format = live.encode_document(first, other_format).unwrap();
        let edited = replace_body(&mut live, first, 0.."기준".len(), "비교");
        let edited = live.replace_cell_text(ReplaceCellText {
            version: edited, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "1,450만 원",
        }).unwrap().version;
        let revised = live.encode_document(edited, format).unwrap();
        let current = replace_body(&mut live, edited, 0.."비교".len(), "현재");
        let current_bytes = live.encode_document(current, format).unwrap();
        let file = temp.path().join(format!("current.{ext}"));
        live.save_new_file(current, file.clone()).unwrap();
        let undone = live.undo(current).unwrap();

        record_fixture(&store, workspace, "budget", format, "v1", &original, &original);
        record_fixture(&store, workspace, "budget", format, "v2", &original, &revised);
        record_fixture(&store, workspace, "budget", format, "wrong", &original, &wrong_format);
        record_fixture(&store, workspace, "other-document", format, "v1", &original, &original);
        record_fixture(&store, other_workspace, "budget", format, "v1", &original, &original);
        let rows = history.versions("budget", format).unwrap();
        let id = |name| &rows.iter().find(|row| row.name == name).unwrap().id;
        let wrong_doc = history.versions("other-document", format).unwrap().pop().unwrap();
        let wrong_workspace = other_history.versions("budget", format).unwrap().pop().unwrap();
        let disk_before = repository_files(&repo);
        let compare = |store: &mut WorkspaceStore, before, after| {
            compare_workspace_versions(store, workspace, "budget", format, before, after)
        };
        let result = compare(&mut store, id("v1"), id("v2")).unwrap();
        assert_eq!(result.scope(), (workspace, "budget", format));
        assert_eq!(result.version_id(ComparisonSide::Before), id("v1"));
        assert_eq!(result.version_id(ComparisonSide::After), id("v2"));
        assert_ne!(result.report().before_version(), result.report().after_version());
        assert_eq!(result.report().before_paragraphs()[0].text, "기준 📝");
        assert_eq!(result.report().after_paragraphs()[0].text, "비교 📝");
        let (hunk, _) = result.report().hunks().iter().enumerate()
            .find(|(_, hunk)| hunk.kind == ParagraphChangeKind::Replace).unwrap();
        let Some(FlatTableComparison::Matched { changes, .. }) = result.report().flat_table() else { panic!("budget table") };
        assert_eq!(changes.len(), 1);
        assert_eq!((&*changes[0].before, &*changes[0].after), ("", "1,450만 원"));
        for (side, version) in [(ComparisonSide::Before, result.report().before_version()), (ComparisonSide::After, result.report().after_version())] {
            for (selection, location) in [
                (ComparisonSelection::Body { hunk, paragraph_offset: 0 }, DocumentSourceLocation::Body(body)),
                (ComparisonSelection::FlatTableCell { change: 0 }, DocumentSourceLocation::Cell(cell)),
            ] {
                assert_eq!(result.resolve_destination(side, selection).unwrap(),
                    Some(ComparisonDestination { side, version, location }));
            }
        }
        for id_after in [&wrong_doc.id, &wrong_workspace.id] {
            assert!(matches!(compare(&mut store, id("v1"), id_after),
                Err(HistoryVersionCompareError::VersionUnavailable(ComparisonSide::After))));
        }
        assert!(matches!(compare_workspace_versions(&mut store, workspace, "budget", other_format, id("v1"), id("v2")),
            Err(HistoryVersionCompareError::VersionUnavailable(ComparisonSide::Before))));
        assert!(matches!(compare(&mut store, id("v1"), id("wrong")),
            Err(HistoryVersionCompareError::FormatMismatch(ComparisonSide::After))));
        assert!(matches!(compare(&mut store, id("v1"), id("v1")), Err(HistoryVersionCompareError::SameVersion)));
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other_workspace }).unwrap();
        assert!(matches!(compare(&mut store, id("v1"), id("v2")), Err(HistoryVersionCompareError::WorkspaceChanged)));
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        assert_eq!(repository_files(&repo), disk_before);
        let references = repo.join(format!("workspace-{}.git", workspace.get()))
            .join("refs/documents/627564676574").join(ext);
        let v2 = references.join("7632");
        let saved_ref = fs::read(&v2).unwrap();
        fs::copy(references.join("7631"), &v2).unwrap();
        assert!(matches!(compare(&mut store, id("v1"), id("v2")),
            Err(HistoryVersionCompareError::VersionUnavailable(ComparisonSide::After))));
        fs::write(v2, saved_ref).unwrap();
        assert_eq!(repository_files(&repo), disk_before);
        assert_eq!(fs::read(file).unwrap(), current_bytes);
        assert_eq!(live.encode_document(undone, format).unwrap(), revised);
        let redone = live.redo(undone).unwrap();
        assert_eq!(live.encode_document(redone, format).unwrap(), current_bytes);
        let undone_again = live.undo(redone).unwrap();
        assert_eq!(live.encode_document(undone_again, format).unwrap(), revised);
    }
}
