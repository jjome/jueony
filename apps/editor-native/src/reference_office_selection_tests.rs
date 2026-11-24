use super::*;
use jueony_editor_native::{model_runtime::ModelSelection, workspaces::{WorkspaceChange, WorkspaceCommand}};

#[path = "../tests/support/word_fixture.rs"]
mod word_fixture;
#[path = "../tests/support/office_ranking_corpus.rs"]
mod corpus;

#[test]
fn office_batch_rejects_duplicate_sources_and_duplicate_approved_citations() {
    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    std::fs::write(linked.join("sample.docx"), word_fixture::package(word_fixture::XML)).unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "중복 검증" }).unwrap()
    else { panic!("workspace") };
    let folder = store.attach_folder(workspace, &linked).unwrap();
    let revision = store.state().revision();
    let path = FolderRelativePath::parse(Path::new("sample.docx")).unwrap();
    assert!(matches!(Sources::attach(&mut store, folder, vec![path.clone(), path.clone()], None, revision),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::DuplicateCitation))));
    let sources = Sources::attach(&mut store, folder, vec![path], None, revision).unwrap();
    let (results, _) = sources.find(&mut store, "예산 & 😀").unwrap();
    let (_, SearchCitation::Office(hit)) = &results[1] else { panic!("office hit") };
    store.apply(WorkspaceCommand::CreateWorkspace { name: "타 업무" }).unwrap();
    assert!(matches!(sources.preview(&mut store, hit), Err(TemporaryReferenceError::WrongChat)));
    assert!(matches!(sources.find(&mut store, "예산"), Err(TemporaryReferenceError::WrongChat)));
    store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
    let SelectedReference::Word { reference, citation } = sources.selected(hit.clone()).unwrap() else { panic!("word") };
    let model = ModelSelection::gemini("gemini-synthetic".into()).unwrap();
    assert!(matches!(reference.capture_review(&mut store, &model, &[citation.clone(), citation]),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::DuplicateCitation))));
}

#[test]
#[ignore = "requires trusted local pdftotext"]
fn office_ranked_corpus_checks_exact_ranges_and_rejects_old_batch_hits() {
    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    std::fs::write(linked.join("a.xlsx"), corpus::workbook()).unwrap();
    std::fs::write(linked.join("b.pdf"), corpus::pdf()).unwrap();
    let word = linked.join("c.docx");
    std::fs::write(&word, corpus::document()).unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "순위 검증" }).unwrap()
    else { panic!("workspace") };
    let folder = store.attach_folder(workspace, &linked).unwrap();
    let revision = store.state().revision();
    let paths = ["c.docx", "a.xlsx", "b.pdf"].map(|path| FolderRelativePath::parse(Path::new(path)).unwrap());
    let tool = std::env::var_os("JUEONY_PDFTOTEXT").unwrap();
    let extractor = PopplerPdfExtractor::new(Path::new(&tool)).unwrap();
    let batch = Sources::attach(&mut store, folder, paths.to_vec(), Some(&extractor), revision).unwrap();
    let (results, more) = batch.find(&mut store, corpus::QUERY).unwrap();
    assert!(!more);
    assert_eq!(results.iter().map(|(row, _)| row.as_str()).collect::<Vec<_>>(), corpus::ROWS);
    for ((_, citation), &(start, end)) in results.iter().zip(corpus::RANGES) {
        let SearchCitation::Office(hit) = citation else { panic!("office citation") };
        let range = match &hit.hit {
            Hit::Pdf(hit) => hit.pdf().unwrap().bytes(),
            Hit::Word(hit) => hit.bytes(),
            Hit::Excel(hit) => hit.bytes(),
        };
        assert_eq!(range, start..end);
        assert_eq!(batch.preview(&mut store, hit).unwrap(), corpus::QUERY);
        let mut wrong_source = hit.clone();
        wrong_source.source = (hit.source + 1) % 3;
        assert!(matches!(batch.preview(&mut store, &wrong_source),
            Err(TemporaryReferenceError::Index(ReferenceError::StaleCitation))));
    }
    let (_, SearchCitation::Office(old)) = &results[6] else { panic!("word citation") };
    std::fs::write(&word, corpus::replaced_document()).unwrap();
    assert!(matches!(batch.preview(&mut store, old), Err(TemporaryReferenceError::SourceChanged)));
    let mut fresh = Sources::attach(&mut store, folder, paths.to_vec(), Some(&extractor), revision).unwrap();
    assert!(matches!(fresh.preview(&mut store, old), Err(TemporaryReferenceError::Index(ReferenceError::StaleCitation))));
    assert_eq!(fresh.find(&mut store, corpus::QUERY).unwrap().0.len(), corpus::ROWS.len());

    for (changed, name, bytes) in [
        (0, "a.xlsx", corpus::replaced_workbook()),
        (1, "b.pdf", corpus::replaced_pdf()),
        (2, "c.docx", corpus::document()),
    ] {
        let (before, _) = fresh.find(&mut store, corpus::QUERY).unwrap();
        std::fs::write(linked.join(name), &bytes).unwrap();
        let (after, more) = fresh.search(&mut store, corpus::QUERY, folder, Some(&extractor), revision).unwrap();
        assert!(!more);
        assert_eq!(after.iter().map(|(row, _)| row.as_str()).collect::<Vec<_>>(), corpus::ROWS);
        for ((_, prior), (_, current)) in before.iter().zip(&after) {
            let (SearchCitation::Office(prior), SearchCitation::Office(current)) = (prior, current)
                else { panic!("expected Office citations") };
            assert_eq!(prior.source, current.source);
            if prior.source == changed {
                assert!(prior.hit != current.hit);
                assert!(matches!(fresh.preview(&mut store, prior),
                    Err(TemporaryReferenceError::Index(ReferenceError::StaleCitation))));
            } else {
                assert!(prior.hit == current.hit);
                assert_eq!(fresh.preview(&mut store, prior).unwrap(), corpus::QUERY);
            }
        }
        assert_eq!(std::fs::read(linked.join(name)).unwrap(), bytes);
    }
}
