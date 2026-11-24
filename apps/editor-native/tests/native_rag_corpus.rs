#![cfg(windows)]

use std::{collections::BTreeMap, fs, path::Path};

use jueony_editor_native::{
    DocumentSourceLocation,
    temporary_references::{TemporaryReferenceError, TemporaryReferenceId, TemporaryReferences},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const MANIFEST: &str = include_str!("../../../fixtures/rag-evaluation/manifest.json");
const CASES: &str = include_str!("../../../fixtures/rag-evaluation/evaluation-cases.json");

fn text(value: &Value) -> &str {
    value.as_str().expect("fixture string")
}

fn scope(document: &Value, workspace: &str) -> bool {
    document["scope"] == "shared" || document["workspaceId"] == workspace
}

#[derive(Default)]
struct Totals {
    answerable: usize,
    top1_expected_doc: usize,
    any_expected_doc: usize,
    complete_evidence: usize,
    answerable_empty: usize,
    unanswerable_empty: usize,
    unanswerable_returned: usize,
}

#[test]
fn native_rag_corpus_baseline() {
    evaluate(false);
}

#[test]
fn native_rag_corpus_question_search() {
    evaluate(true);
}

fn evaluate(question_search: bool) {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let evaluation: Value = serde_json::from_str(CASES).unwrap();
    let documents = manifest["documents"].as_array().unwrap();
    let cases = evaluation["cases"].as_array().unwrap();
    assert_eq!((documents.len(), cases.len()), (16, 22));
    assert_eq!(manifest["synthetic"], true);

    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rag-evaluation");
    let scratch = tempfile::tempdir().unwrap();
    let mut paths = BTreeMap::new();
    for document in documents {
        for file in document["files"].as_array().unwrap() {
            let relative = text(&file["path"]);
            let source = fs::read(corpus.join(relative)).unwrap();
            assert_eq!(format!("{:x}", Sha256::digest(&source)), text(&file["sha256"]), "{relative}");
            let path = scratch.path().join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, source).unwrap();
            assert!(paths.insert(relative, path).is_none(), "{relative}");
        }
    }
    assert_eq!(paths.len(), 21);
    println!("{}", json!({
        "physical_files": paths.len(), "logical_documents": documents.len(), "questions": cases.len(),
        "manifest_sha256": format!("{:x}", Sha256::digest(MANIFEST)),
        "questions_sha256": format!("{:x}", Sha256::digest(CASES)),
    }));

    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let mut totals = Totals::default();
    let mut previous_session: Option<(TemporaryReferences, TemporaryReferenceId)> = None;
    for workspace in ["workspace-service", "workspace-other"] {
        let WorkspaceChange::WorkspaceCreated(workspace_id) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: workspace }).unwrap()
        else { panic!("workspace was not created") };
        if let Some((previous, selected)) = previous_session.take() {
            assert!(matches!(previous.find(&mut store, &[selected], "2026"), Err(TemporaryReferenceError::WrongChat)));
            assert!(matches!(previous.find_question(&mut store, &[selected], "2026 기록"), Err(TemporaryReferenceError::WrongChat)));
        }
        let original = store.state().workspace(workspace_id).unwrap().active_thread();
        let mut references = TemporaryReferences::new(&mut store).unwrap();
        let mut files = BTreeMap::<&str, TemporaryReferenceId>::new();
        let mut labels = BTreeMap::new();

        for document in documents.iter().filter(|document| scope(document, workspace)) {
            let id = text(&document["id"]);
            for file in document["files"].as_array().unwrap() {
                let relative = text(&file["path"]);
                let path = &paths[relative];
                let label = path.file_name().unwrap().to_str().unwrap();
                assert!(labels.insert(label, id).is_none(), "{label}");
                let attached = references.attach(&mut store, path)
                    .unwrap_or_else(|error| panic!("{relative}: {error:?}"));
                assert!(files.insert(relative, attached).is_none());
            }
        }

        // The same workspace's other chat cannot use the attached sources.
        let scoped = files[text(&documents[0]["primaryFile"])];
        store.apply(WorkspaceCommand::CreateThread { workspace: workspace_id, title: "Isolation probe" }).unwrap();
        assert!(matches!(references.find(&mut store, &[scoped], "2026"), Err(TemporaryReferenceError::WrongChat)));
        assert!(matches!(references.find_question(&mut store, &[scoped], "2026 기록"), Err(TemporaryReferenceError::WrongChat)));
        // Resume the original session before running the evaluation.
        store.apply(WorkspaceCommand::SwitchThread { workspace: workspace_id, thread: original }).unwrap();

        let workspace_files: Vec<_> = documents.iter().filter(|doc|
            scope(doc, workspace) && doc["scope"] != "temporary")
            .map(|doc| files[text(&doc["primaryFile"])]).collect();
        let foreign_amount = references.find(&mut store, &workspace_files, "72,000,000").unwrap();
        assert_eq!(foreign_amount.citations.is_empty(), workspace == "workspace-service");
        let editions = references.find(&mut store, &workspace_files, "보관 기간").unwrap();
        let edition_order: Vec<_> = editions.citations.iter().map(|citation| {
            let (label, _) = references.read_citation(&mut store, citation).unwrap();
            labels[label]
        }).collect();
        assert!(edition_order.contains(&"shared-record-rule-2025"));
        assert!(edition_order.contains(&"shared-record-rule-2026"));
        println!("{}", json!({"workspace_control": workspace, "foreign_amount_hits": foreign_amount.citations.len(),
            "overlap_query": "보관 기간", "edition_order": edition_order}));

        for case in cases.iter().filter(|case| case["workspace"].as_str().unwrap_or("workspace-service") == workspace) {
            let id = text(&case["id"]);
            let query = text(&case["query"]);
            let expected_docs = case["expectedDocs"].as_array().unwrap();
            let evidence = case["expectedEvidence"].as_array().unwrap();
            let temporary = case["temporary"] == true;
            let allowed = |document: &&Value| scope(document, workspace)
                && (document["scope"] != "temporary" || temporary);

            // Primary copies in manifest order preserve the existing exact-search tie order.
            let selected: Vec<_> = documents.iter().filter(allowed)
                .map(|doc| files[text(&doc["primaryFile"])]).collect();
            let hits = if question_search { references.find_question(&mut store, &selected, query) }
                else { references.find(&mut store, &selected, query) }.unwrap();
            let rows: Vec<_> = hits.citations.iter().map(|citation| {
                let (label, excerpt) = references.read_citation(&mut store, citation).unwrap();
                let doc = labels[label];
                assert!(documents.iter().filter(allowed).any(|document| document["id"] == doc));
                (doc, excerpt)
            }).collect();
            let expected = |doc: &str| expected_docs.iter().any(|v| v == doc);
            let answerable = !expected_docs.is_empty();
            let empty = rows.is_empty();
            let top1 = rows.first().is_some_and(|(doc, _)| expected(doc));
            let hit = rows.iter().any(|(doc, _)| expected(doc));
            let complete = answerable && evidence.iter().all(|token|
                rows.iter().any(|(doc, excerpt)| expected(doc) && excerpt.contains(text(token))));
            let mut controls = Vec::new();
            for token in evidence {
                let token = text(token);
                for document in documents.iter().filter(|doc| expected(text(&doc["id"]))) {
                    for file in document["files"].as_array().unwrap() {
                        let relative = text(&file["path"]);
                        let exact = references.find(&mut store, &[files[relative]], token).unwrap();
                        assert!(!exact.citations.is_empty(), "{id}: {relative}: {token}");
                        for citation in exact.citations {
                            assert_eq!(references.read_citation(&mut store, &citation).unwrap().1, token);
                            let cell = matches!(citation.location(), DocumentSourceLocation::Cell(_));
                            if id == "current-equipment" {
                                let DocumentSourceLocation::Cell(address) = citation.location()
                                else { panic!("equipment amount must cite a cell") };
                                let fact = document["facts"].as_array().unwrap().iter()
                                    .find(|fact| fact["key"] == "equipmentBudgetWon").unwrap();
                                let expected = &fact["position"];
                                assert_eq!(
                                    json!([address.table.anchor.section, address.table.anchor.index,
                                        address.table.control, address.row, address.column, address.paragraph]),
                                    json!([expected["section"], expected["paragraph"], expected["control"],
                                        expected["row"], expected["column"], expected["cellParagraph"]]),
                                    "{relative}: equipment cell",
                                );
                            }
                            controls.push(json!({
                                "file": relative, "term": token, "cell": cell,
                                "location": format!("{:?}", citation.location()),
                            }));
                        }
                    }
                }
            }

            totals.answerable += usize::from(answerable);
            totals.top1_expected_doc += usize::from(top1);
            totals.any_expected_doc += usize::from(hit);
            totals.complete_evidence += usize::from(complete);
            totals.answerable_empty += usize::from(answerable && empty);
            totals.unanswerable_empty += usize::from(!answerable && empty);
            totals.unanswerable_returned += usize::from(!answerable && !empty);
            println!("{}", json!({
                "id": id, "category": case["category"], "scope": workspace, "temporary": temporary,
                "top1_doc": rows.first().map(|(doc, _)| doc), "first_is_expected": top1,
                "expected_doc_returned": hit, "complete_evidence": complete, "hit_count": rows.len(),
                "truncated": hits.has_more, "literal_controls": controls,
            }));
        }
        previous_session = Some((references, scoped));
    }
    assert_eq!(totals.answerable, 18);
    assert_eq!(totals.unanswerable_empty + totals.unanswerable_returned, 4);
    println!("{}", json!({
        "question_search": question_search, "answerable": totals.answerable, "top1_expected_doc": totals.top1_expected_doc, "any_expected_doc": totals.any_expected_doc,
        "complete_evidence": totals.complete_evidence, "answerable_empty": totals.answerable_empty,
        "unanswerable_empty": totals.unanswerable_empty, "unanswerable_returned": totals.unanswerable_returned,
    }));
}


#[test]
fn question_search_ranks_labelled_editions_and_rechecks_the_source() {
    use jueony_editor_native::model_runtime::ModelSelection;

    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(_) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 판본 대조" }).unwrap()
    else { panic!("workspace was not created") };
    let mut references = TemporaryReferences::new(&mut store).unwrap();
    let old_path = scratch.path().join("old.txt");
    let new_path = scratch.path().join("new.md");
    let excluded_path = scratch.path().join("excluded.txt");
    let excerpt = "점검 주기는 이틀입니다.";
    fs::write(&old_path, format!("발행일: 2025-01-02 | 상태: superseded\n{excerpt}")).unwrap();
    fs::write(&new_path, format!("개정일: 2026-01-02 | 상태: current\n{excerpt}")).unwrap();
    fs::write(&excluded_path, "개정일: 2035-01-02\n점검 주기 변경 사항").unwrap();
    let old = references.attach(&mut store, &old_path).unwrap();
    let new = references.attach(&mut store, &new_path).unwrap();
    references.attach(&mut store, &excluded_path).unwrap();

    let literal = references.find(&mut store, &[old, new], "점검 주기").unwrap();
    assert_eq!(references.read_citation(&mut store, &literal.citations[0]).unwrap(), ("old.txt", "점검 주기"));
    for (question, expected) in [("현재 점검 주기는?", "new.md"), ("이전 점검 주기는?", "old.txt")] {
        let ranked = references.find_question(&mut store, &[old, new], question).unwrap();
        assert_eq!(ranked.citations.len(), 2);
        assert_eq!(references.read_citation(&mut store, &ranked.citations[0]).unwrap(), (expected, excerpt));
    }
    let insufficient = references.find_question(&mut store, &[old, new], "점검 장소는?").unwrap();
    assert!(insufficient.citations.is_empty());

    let ranked = references.find_question(&mut store, &[new], "점검 주기").unwrap();
    let model = ModelSelection::gemini("synthetic".into()).unwrap();
    let review = references.capture_review(&mut store, &model, &ranked.citations).unwrap();
    assert_eq!(review.review().entries().next().unwrap().excerpt, excerpt);
    let approved = review.approve();
    fs::write(&new_path, "점검 주기는 나흘입니다.").unwrap();
    assert!(matches!(references.find_question(&mut store, &[new], "점검 주기"), Err(TemporaryReferenceError::SourceChanged)));
    assert!(matches!(references.consume_approval(&mut store, &model, approved), Err(TemporaryReferenceError::SourceChanged)));
}


#[test]
fn question_search_independent_variants() {
    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 시설 지침" }).unwrap();
    let mut references = TemporaryReferences::new(&mut store).unwrap();
    let sources = [
        ("spring.md", "발행일: 2025. 2. 9. | 개정 번호: 4\n냉각수 수질 점검은 월요일에 실시한다."),
        ("autumn.md", "개정일: 2026년 8월 3일 | 개정 번호: 5\n냉각수 수질 점검은 수요일에 실시한다."),
        ("alarms.txt", "비상 경보 점검 후 경보 장치를 재가동한다.\n정비 기록은 기술실로 보낸다."),
        ("stock.txt", "예비 필터의 보관 온도는 15도다.\n정비 기록은 기술실로 보낸다."),
    ];
    let mut selected = Vec::new();
    for (label, contents) in sources {
        let path = scratch.path().join(label);
        fs::write(&path, contents).unwrap();
        selected.push(references.attach(&mut store, &path).unwrap());
    }
    let cases = [
        ("현행 냉각수 수질 점검은 언제인가요?", Some(("autumn.md", "수요일"))),
        ("이전 냉각수 수질 점검은 언제인가요?", Some(("spring.md", "월요일"))),
        ("예비 필터의 보관 온도는 얼마인가요?", Some(("stock.txt", "15도"))),
        ("비상 경보 장치를 재가동하는 절차", Some(("alarms.txt", "재가동"))),
        ("예비 필터의 제조사 고객센터 전화번호", None),
        ("냉각수 수질과 경보 장치의 공통 교체 이력", None),
    ];
    let mut correct = 0;
    let mut false_positives = 0;
    for (query, expected) in cases {
        let result = references.find_question(&mut store, &selected, query).unwrap();
        let first = result.citations.first().map(|citation| references.read_citation(&mut store, citation).unwrap());
        let hit = match expected {
            Some((label, word)) => first.is_some_and(|(actual, excerpt)| actual == label && excerpt.contains(word)),
            None => first.is_none(),
        };
        correct += usize::from(hit);
        false_positives += usize::from(expected.is_none() && first.is_some());
        println!("{}", json!({"holdout": query, "top1": first.map(|(label, _)| label), "correct": hit}));
    }
    println!("{}", json!({"holdout_correct": correct, "holdout_false_positives": false_positives, "total": cases.len()}));
    assert_eq!(correct, cases.len());

    // Revisions are a fallback when dates are absent or tied.
    let mut revisions = Vec::new();
    for (name, header) in [("v2.md", "Revision: 2"), ("v3.md", "버전: v3")] {
        let path = scratch.path().join(name);
        fs::write(&path, format!("{header}\n전동기 윤활 점검은 정기적으로 실시한다.")).unwrap();
        revisions.push(references.attach(&mut store, &path).unwrap());
    }
    let result = references.find_question(&mut store, &revisions, "최신 전동기 윤활 점검").unwrap();
    assert_eq!(references.read_citation(&mut store, &result.citations[0]).unwrap().0, "v3.md");
    let exact = references.find(&mut store, &revisions, "전동기 윤활 점검").unwrap();
    assert_eq!(references.read_citation(&mut store, &exact.citations[0]).unwrap(), ("v2.md", "전동기 윤활 점검"));
}
