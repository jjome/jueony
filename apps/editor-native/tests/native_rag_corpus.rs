#![cfg(windows)]

use std::{collections::BTreeMap, fs, path::Path, time::Instant};

#[path = "support/rag_bm25.rs"]
mod bm25;

use jueony_editor_native::{
    DocumentSourceLocation,
    temporary_references::{TemporaryReferenceError, TemporaryReferenceId, TemporaryReferences},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn export_experiment(row: impl FnOnce() -> Value) {
    if std::env::var_os("JUEONY_N036_EXPORT").is_some() {
        println!("N036 {}", row());
    }
}

fn export_passages(scope: &str, index: &bm25::Index<'_>) {
    if std::env::var_os("JUEONY_N036_EXPORT").is_some() {
        let passages: Vec<_> = index.passages().map(|(doc, text)| json!({"doc":doc, "text":text})).collect();
        export_experiment(|| json!({"scope":scope, "passages":passages}));
    }
}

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
    latest_questions: usize,
    latest_top1: usize,
    historical_questions: usize,
    historical_top1: usize,
}

#[test]
fn native_rag_corpus_baseline() {
    evaluate(Method::Exact);
}

#[test]
fn native_rag_corpus_question_search() {
    evaluate(Method::Ranked);
}

#[test]
fn native_rag_corpus_bm25() {
    evaluate(Method::Bm25);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method { Exact, Ranked, Bm25 }

fn evaluate(method: Method) {
    let mut query_times = Vec::new();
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

        let native_start = Instant::now();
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

        println!("{}", json!({"method":format!("{method:?}"), "scope":workspace,
            "native_attach_us":native_start.elapsed().as_micros(), "native_files":files.len()}));

        let bm25 = if method == Method::Bm25 {
            let build = |temporary| {
                let picked: Vec<_> = documents.iter().filter(|doc| scope(doc, workspace)
                    && (doc["scope"] != "temporary" || temporary))
                    .map(|doc| (text(&doc["id"]), paths[text(&doc["primaryFile"])].as_path())).collect();
                let start = Instant::now();
                let index = bm25::Index::build(picked.iter().copied());
                let build_us = start.elapsed().as_micros();
                let (passages, text_bytes, terms, postings) = index.costs();
                println!("{}", json!({"bm25_index_scope":workspace, "temporary":temporary, "files":picked.len(),
                    "build_us":build_us, "passages":passages, "text_bytes":text_bytes,
                    "terms":terms, "postings":postings}));
                export_passages(&format!("{workspace}/{temporary}"), &index);
                index
            };
            let has_temporary_case = cases.iter().any(|case| case["temporary"] == true
                && case["workspace"].as_str().unwrap_or("workspace-service") == workspace);
            Some((build(false), has_temporary_case.then(|| build(true))))
        } else { None };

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
            let start = Instant::now();
            let (rows, has_more) = match method {
                Method::Bm25 => {
                    let (regular, temporary_index) = bm25.as_ref().unwrap();
                    let index = if temporary { temporary_index.as_ref().unwrap() } else { regular };
                    index.find(query)
                }
                Method::Exact | Method::Ranked => {
                    let hits = if method == Method::Ranked { references.find_question(&mut store, &selected, query) }
                        else { references.find(&mut store, &selected, query) }.unwrap();
                    let rows = hits.citations.iter().map(|citation| {
                        let (label, excerpt) = references.read_citation(&mut store, citation).unwrap();
                        (labels[label], excerpt)
                    }).collect::<Vec<_>>();
                    (rows, hits.has_more)
                }
            };
            query_times.push(start.elapsed().as_micros());
            if let Some((regular, temporary_index)) = &bm25 {
                let index = if temporary { temporary_index.as_ref().unwrap() } else { regular };
                export_experiment(|| json!({"scope":format!("{workspace}/{temporary}"), "id":id,
                    "query":query, "expected_docs":expected_docs, "evidence":evidence,
                    "latest":case["category"] == "version" && documents.iter().any(|doc|
                        expected_docs.contains(&doc["id"]) && doc["status"] == "current"),
                    "bm25":index.find_ids(query).0}));
            }
            assert!(rows.iter().all(|(id, _)| documents.iter().filter(allowed).any(|doc| doc["id"] == *id)));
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

            if case["category"] == "version" {
                let latest = documents.iter().any(|doc| expected(text(&doc["id"])) && doc["status"] == "current");
                if latest {
                    totals.latest_questions += 1;
                    totals.latest_top1 += usize::from(top1);
                } else {
                    totals.historical_questions += 1;
                    totals.historical_top1 += usize::from(top1);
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
                "truncated": has_more, "literal_controls": controls,
            }));
        }
        previous_session = Some((references, scoped));
    }
    query_times.sort_unstable();
    assert_eq!(totals.answerable, 18);
    assert_eq!(totals.unanswerable_empty + totals.unanswerable_returned, 4);
    if method == Method::Ranked {
        assert!(totals.top1_expected_doc >= 13);
        assert!(totals.latest_top1 >= 3);
        assert_eq!(totals.historical_top1, 3);
        assert_eq!(totals.unanswerable_returned, 0);
    }
    println!("{}", json!({
        "method": format!("{method:?}"), "query_median_us":query_times[query_times.len()/2],
        "query_total_us":query_times.iter().sum::<u128>(),
        "latest_questions":totals.latest_questions, "latest_top1":totals.latest_top1,
        "historical_questions":totals.historical_questions, "historical_top1":totals.historical_top1, "answerable": totals.answerable, "top1_expected_doc": totals.top1_expected_doc, "any_expected_doc": totals.any_expected_doc,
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
    for (question, expected, count) in [("현재 점검 주기는?", "new.md", 1), ("이전 점검 주기는?", "old.txt", 2)] {
        let ranked = references.find_question(&mut store, &[old, new], question).unwrap();
        assert_eq!(ranked.citations.len(), count);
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
    let mut holdout_files = Vec::new();
    for (label, contents) in sources {
        let path = scratch.path().join(label);
        fs::write(&path, contents).unwrap();
        selected.push(references.attach(&mut store, &path).unwrap());
        holdout_files.push((label, path));
    }
    let cases = [
        ("현행 냉각수 수질 점검은 언제인가요?", Some(("autumn.md", "수요일"))),
        ("이전 냉각수 수질 점검은 언제인가요?", Some(("spring.md", "월요일"))),
        ("예비 필터의 보관 온도는 얼마인가요?", Some(("stock.txt", "15도"))),
        ("비상 경보 장치를 재가동하는 절차", Some(("alarms.txt", "재가동"))),
        ("예비 필터의 제조사 고객센터 전화번호", None),
        ("냉각수 수질과 경보 장치의 공통 교체 이력", None),
    ];
    let start = Instant::now();
    let holdout_bm25 = bm25::Index::build(holdout_files.iter().map(|(label, path)| (*label, path.as_path())));
    let build_us = start.elapsed().as_micros();
    let (passages, text_bytes, terms, postings) = holdout_bm25.costs();
    println!("{}", json!({"bm25_index_scope":"holdout", "build_us":build_us, "passages":passages,
        "text_bytes":text_bytes, "terms":terms, "postings":postings}));
    export_passages("holdout", &holdout_bm25);
    for method in [Method::Exact, Method::Ranked, Method::Bm25] {
        let mut correct = 0;
        let mut top1 = 0;
        let mut complete = 0;
        let mut latest = false;
        let mut holdout_query_us = 0;
        let mut false_positives = 0;
        for (case, (query, expected)) in cases.into_iter().enumerate() {
            let start = Instant::now();
            let rows = match method {
                Method::Bm25 => holdout_bm25.find(query).0,
                Method::Exact | Method::Ranked => {
                    let result = if method == Method::Ranked { references.find_question(&mut store, &selected, query) }
                        else { references.find(&mut store, &selected, query) }.unwrap();
                    result.citations.iter().map(|citation| references.read_citation(&mut store, citation).unwrap()).collect()
                }
            };
            holdout_query_us += start.elapsed().as_micros();
            if method == Method::Bm25 {
                let (docs, evidence) = expected.map_or_else(|| (Vec::new(), Vec::new()),
                    |(label, word)| (vec![label], vec![word]));
                export_experiment(|| json!({"scope":"holdout", "id":format!("holdout-{case}"), "query":query,
                    "expected_docs":docs, "evidence":evidence, "latest":docs.contains(&"autumn.md"),
                    "bm25":holdout_bm25.find_ids(query).0}));
            }
            let first = rows.first().copied();
            if let Some((label, word)) = expected {
                let found = first.is_some_and(|(actual, _)| actual == label);
                top1 += usize::from(found);
                complete += usize::from(rows.iter().any(|(actual, excerpt)| *actual == label && excerpt.contains(word)));
                if label == "autumn.md" { latest = found; }
            }
            let hit = match expected {
                Some((label, word)) => first.is_some_and(|(actual, excerpt)| actual == label && excerpt.contains(word)),
                None => first.is_none(),
            };
            correct += usize::from(hit);
            false_positives += usize::from(expected.is_none() && first.is_some());
            println!("{}", json!({"method":format!("{method:?}"), "holdout": query, "top1": first.map(|(label, _)| label), "correct": hit}));
        }
        println!("{}", json!({"method":format!("{method:?}"), "holdout_correct": correct, "holdout_false_positives": false_positives,
            "holdout_top1":top1, "holdout_complete":complete, "holdout_latest":latest, "holdout_query_us":holdout_query_us, "total": cases.len()}));
        if method == Method::Ranked { assert_eq!(correct, cases.len()); }
    }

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


#[test]
fn question_search_completion_date_generalization() {
    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 일정 평가" }).unwrap();
    let mut references = TemporaryReferences::new(&mut store).unwrap();
    let fixtures = [
        ("collection-a.md", "개정일: 2027-01-11\n전시관 환기 공사 완료 예정일은 공지할 예정이다.\n문의 접수는 2027-01-20부터 받는다."),
        ("collection-b.txt", "발행일: 2026-11-03 | 상태: superseded\n전시관 환기 공사 완료 예정일은 2027-02-08이다."),
        ("collection-c.md", "개정일: 2027-01-12\n전시관 환기 공사의 완료 예정일은 2027-03-22이다."),
        ("collection-d.txt", "개정일: 2027-02-01\n전시관 조명 교체 완료 예정일은 2027-02-18이다."),
    ];
    let ids: Vec<_> = fixtures.into_iter().map(|(name, contents)| {
        let path = scratch.path().join(name);
        fs::write(&path, contents).unwrap();
        references.attach(&mut store, &path).unwrap()
    }).collect();
    let cases = [
        ("전시관 환기 공사 최신 완료 예정일", &[0, 1, 2, 3][..], Some(("collection-c.md", "2027-03-22"))),
        ("전시관 환기 공사 이전 완료 예정일", &[0, 1, 2, 3][..], Some(("collection-b.txt", "2027-02-08"))),
        ("전시관 조명 교체 완료 예정일은 언제인가요?", &[0, 1, 2, 3][..], Some(("collection-d.txt", "2027-02-18"))),
        ("전시관 환기 공사 최신 완료 예정일", &[0, 3][..], None),
        ("전시관 환기 공사 완료 예정일", &[0][..], None),
    ];
    let mut top1 = 0;
    let mut complete = 0;
    let mut false_positives = 0;
    for (query, chosen, expected) in cases {
        let selected: Vec<_> = chosen.iter().map(|&i| ids[i]).collect();
        let result = references.find_question(&mut store, &selected, query).unwrap();
        let rows: Vec<_> = result.citations.iter().map(|citation|
            references.read_citation(&mut store, citation).unwrap()).collect();
        let first = rows.first().copied();
        if let Some((name, date)) = expected {
            top1 += usize::from(first.is_some_and(|(label, excerpt)| label == name && excerpt.contains(date)));
            complete += usize::from(rows.iter().any(|(label, excerpt)| *label == name && excerpt.contains(date)));
        } else {
            false_positives += usize::from(first.is_some());
        }
        println!("{}", json!({"completion_case":query, "selection":chosen, "first":first, "hits":rows.len()}));
    }
    println!("{}", json!({"completion_top1":top1, "completion_evidence":complete,
        "completion_false_positives":false_positives, "answerable":3, "unanswerable":2}));
    assert_eq!((top1, complete, false_positives), (3, 3, 0));
    let literal = references.find(&mut store, &[ids[0], ids[1], ids[2]], "완료 예정일").unwrap();
    let rows: Vec<_> = literal.citations.iter().map(|citation|
        references.read_citation(&mut store, citation).unwrap()).collect();
    assert_eq!(rows, [("collection-a.md","완료 예정일"), ("collection-b.txt","완료 예정일"),
        ("collection-c.md","완료 예정일")]);
}


#[test]
fn question_search_quantity_evidence_variants() {
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, Paragraph, ReplaceCellText, TextPosition};

    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 운영 수량" }).unwrap();
    let body = scratch.path().join("operations.md");
    fs::write(&body, "행사 안전 지원 인력 1명 수당은 22,000원이다.\n행사 안전 지원 인력 1명 수당 문의 코드 90201").unwrap();

    let mut editor = jueony_editor_native::open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let title = "운영 기준";
    let version = editor.paste_body(blank, at, at, title).unwrap().version;
    let mut version = editor.insert_table(version, TextPosition { byte: title.len(), ..at }, 2, 2).unwrap();
    let anchor = Paragraph { section: 0, index: 1 };
    let table = editor.tables(version, anchor).unwrap()[0];
    for (row, column, text) in [
        (0, 0, "이동 장비 대여 1일 한도"), (0, 1, "8,000원"),
        (1, 0, "이동 장비 대여 1일 한도 검토 코드"), (1, 1, "90201"),
    ] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: CellParagraph { table, row, column, paragraph: 0 }, bytes: 0..0 },
            replacement: text,
        }).unwrap().version;
    }
    let grid = scratch.path().join("schedule.hwpx");
    fs::write(&grid, editor.encode_document(version, DocumentFormat::Hwpx).unwrap()).unwrap();
    let mut refs = TemporaryReferences::new(&mut store).unwrap();
    let ids = [refs.attach(&mut store, &body).unwrap(), refs.attach(&mut store, &grid).unwrap()];
    let cases = [
        ("행사 안전 지원 인력 1명당 수당", Some(("operations.md", "22,000원", false))),
        ("이동 장비 대여 1일당 한도", Some(("schedule.hwpx", "8,000원", true))),
        ("이동 장비 대여 2일당 한도", None),
        ("행사 안전 지원 인력 1명당 연락처 번호", None),
    ];
    let mut top1 = 0;
    let mut evidence = 0;
    let mut false_positives = 0;
    let mut unrelated_code_hits = 0;
    for (query, expected) in cases {
        let result = refs.find_question(&mut store, &ids, query).unwrap();
        let rows: Vec<_> = result.citations.iter().map(|citation| {
            let (label, excerpt) = refs.read_citation(&mut store, citation).unwrap();
            (label, excerpt, matches!(citation.location(), DocumentSourceLocation::Cell(_)))
        }).collect();
        unrelated_code_hits += rows.iter().filter(|row| row.1.contains("90201")).count();
        if let Some((label, amount, cell)) = expected {
            top1 += usize::from(rows.first().is_some_and(|row| row.0 == label));
            evidence += usize::from(rows.iter().any(|row| row.0 == label && row.1.contains(amount) && row.2 == cell));
        } else {
            false_positives += usize::from(!rows.is_empty());
        }
        println!("{}", json!({"quantity_case":query, "rows":rows}));
    }
    let exact = refs.find(&mut store, &[ids[1]], "8,000원").unwrap();
    assert_eq!(exact.citations.len(), 1);
    assert_eq!(refs.read_citation(&mut store, &exact.citations[0]).unwrap(), ("schedule.hwpx", "8,000원"));
    assert!(matches!(exact.citations[0].location(), DocumentSourceLocation::Cell(_)));
    assert!(refs.find(&mut store, &[ids[0]], "8,000원").unwrap().citations.is_empty());
    assert_eq!((top1, evidence, false_positives, unrelated_code_hits), (2, 2, 0, 0));
    println!("{}", json!({"quantity_top1":top1, "quantity_evidence":evidence, "quantity_false_positives":false_positives, "quantity_code_hits":unrelated_code_hits}));
}

#[test]
fn question_search_same_date_editions_and_ancillary_answer_controls() {
    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 개정본 평가" }).unwrap();
    let mut refs = TemporaryReferences::new(&mut store).unwrap();
    let docs = [
        ("policy-v2.md", "발행일: 2026-10-01 | 버전: 2 | 상태: superseded\n수장고 보존 용기 교체 신청 마감일은 2026-10-17이다."),
        ("policy-v3.md", "발행일: 2026-10-01 | 버전: 3\n수장고 보존 용기 교체 신청 마감일은 2026-10-24이다."),
        ("internal-note.txt", "비공식 보조 메모\n온실 배수 점검 신청 마감일은 2026-10-24이다."),
    ];
    let ids: Vec<_> = docs.into_iter().map(|(name, contents)| {
        let path = scratch.path().join(name);
        fs::write(&path, contents).unwrap();
        refs.attach(&mut store, &path).unwrap()
    }).collect();
    let cases = [
        ("latest", "수장고 보존 용기 교체 최신 신청 마감일", &[0, 2, 1][..], Some(("policy-v3.md", "2026-10-24"))),
        ("historical", "수장고 보존 용기 교체 구본 신청 마감일", &[1, 2, 0][..], Some(("policy-v2.md", "2026-10-17"))),
        ("selected-only", "수장고 보존 용기 교체 신청 마감일", &[1][..], Some(("policy-v3.md", "2026-10-24"))),
        ("ancillary-only", "수장고 보존 용기 교체 신청 마감일", &[2][..], None),
        ("missing-clause", "수장고 보존 용기 폐기 비용 상한", &[0, 1, 2][..], None),
    ];
    let mut results = Vec::new();
    for (case, query, chosen, expected) in cases {
        let selected: Vec<_> = chosen.iter().map(|&index| ids[index]).collect();
        let found = refs.find_question(&mut store, &selected, query).unwrap();
        let rows: Vec<_> = found.citations.iter().map(|citation| refs.read_citation(&mut store, citation).unwrap()).collect();
        let first = rows.first().copied();
        let hit = match expected {
            Some((name, excerpt)) => first.is_some_and(|(label, text)| label == name && text.contains(excerpt)),
            None => first.is_none(),
        };
        println!("{}", json!({"edition_control":case, "top1":first, "hits":rows.len(), "correct":hit}));
        results.push(hit);
    }
    let literal = refs.find(&mut store, &[ids[2], ids[1]], "2026-10-24").unwrap();
    let literal: Vec<_> = literal.citations.iter().map(|citation| refs.read_citation(&mut store, citation).unwrap()).collect();
    assert_eq!(literal, [("internal-note.txt", "2026-10-24"), ("policy-v3.md", "2026-10-24")]);
    let false_positives = results[3..].iter().filter(|&&hit| !hit).count();
    println!("{}", json!({"latest_top1":results[0], "historical_top1":results[1],
        "selected_evidence_top1":results[2], "no_answer_false_positives":false_positives, "no_answer_cases":2}));
    assert_eq!(results, [true; 5]);
}

#[test]
fn native_question_no_answer_distinguishes_identical_amounts_and_related_documents() {
    use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition, open,
        temporary_references::ExcelReference, workspaces::FolderRelativePath};
    #[path = "support/excel_fixture.rs"]
    mod excel_fixture;

    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 장비 평가" }).unwrap()
    else { panic!("workspace") };
    let linked = scratch.path().join("linked");
    fs::create_dir(&linked).unwrap();
    let folder = store.attach_folder(workspace, &linked).unwrap();
    let mut refs = TemporaryReferences::new(&mut store).unwrap();
    let docs = [
        ("old.hwp", DocumentFormat::Hwp, "발행일: 2026-10-01 | 버전: 2 | 상태: superseded",
            "수장고 보존 용기 교체 신청 마감일은 2026-10-17이다. 교체비 47000원"),
        ("current.hwpx", DocumentFormat::Hwpx, "발행일: 2026-10-01 | 버전: 3",
            "수장고 보존 용기 교체 신청 마감일은 2026-10-24이다. 교체비 47000원"),
        ("adjacent.hwpx", DocumentFormat::Hwpx, "발행일: 2026-10-01",
            "수장고 보존 용기 폐기 일정은 2026-10-24이다. 운반비 47000원"),
    ];
    let mut editor = open();
    let ids: Vec<_> = docs.into_iter().map(|(name, format, metadata, text)| {
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let version = editor.paste_body(blank, at, at, &format!("{metadata}\n{text}")).unwrap().version;
        let path = linked.join(name);
        fs::write(&path, editor.encode_document(version, format).unwrap()).unwrap();
        refs.attach(&mut store, &path).unwrap()
    }).collect();

    let cases = [
        ("latest", "수장고 보존 용기 교체 최신 신청 마감일", &[0, 2, 1][..], Some(("current.hwpx", "2026-10-24"))),
        ("historical", "수장고 보존 용기 교체 구본 신청 마감일", &[1, 2, 0][..], Some(("old.hwp", "2026-10-17"))),
        ("historical-only-selected", "수장고 보존 용기 교체 구본 신청 마감일", &[0][..], Some(("old.hwp", "2026-10-17"))),
        ("latest-without-current", "수장고 보존 용기 교체 최신 신청 마감일", &[0][..], None),
        ("unqualified-without-current", "수장고 보존 용기 교체 신청 마감일", &[0][..], None),
        ("related-only", "수장고 보존 용기 교체 신청 마감일", &[2][..], None),
        ("unrelated-explicit-amount", "온실 배수 펌프 정비 비용 47000원", &[0, 1, 2][..], None),
        ("missing-qualification", "수장고 보존 용기 폐기 비용 상한", &[0, 1, 2][..], None),
    ];
    let mut top1 = 0;
    let mut false_positives = 0;
    for (case, question, chosen, expected) in cases {
        let selected: Vec<_> = chosen.iter().map(|&index| ids[index]).collect();
        let hits = refs.find_question(&mut store, &selected, question).unwrap().citations;
        let first = hits.first().map(|hit| refs.read_citation(&mut store, hit).unwrap());
        println!("{}", json!({"case":case,"top1":first,"hits":hits.len()}));
        if let Some((label, text)) = expected {
            top1 += usize::from(first.is_some_and(|(actual, excerpt)| actual == label && excerpt.contains(text)));
        } else {
            false_positives += usize::from(first.is_some());
        }
    }

    let workbook = FolderRelativePath::parse(Path::new("rates.xlsx")).unwrap();
    fs::write(linked.join("rates.xlsx"), excel_fixture::fixture_with_text(
        "worksheets/current.xml", "이전", "47000", "근거 외 항목 47000",
    )).unwrap();
    let excel = ExcelReference::attach_linked(&mut store, folder, &workbook).unwrap();
    let hits = excel.find(&mut store, "47000").unwrap().0;
    assert_eq!(hits.iter().map(|hit| (hit.sheet(), hit.cell())).collect::<Vec<_>>(),
        [("현행", "B1"), ("현행", "C1")]);
    assert!(excel.find(&mut store, "온실 배수 펌프 정비 비용").unwrap().0.is_empty());
    let exact = refs.find(&mut store, &[ids[2]], "47000원").unwrap().citations;
    assert_eq!(refs.read_citation(&mut store, &exact[0]).unwrap(), ("adjacent.hwpx", "47000원"));

    store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).unwrap();
    assert!(matches!(refs.find_question(&mut store, &ids, "수장고 보존 용기 교체 최신 신청 마감일"),
        Err(TemporaryReferenceError::WrongChat)));
    assert!(matches!(excel.read_citation(&mut store, &hits[0]), Err(TemporaryReferenceError::WrongChat)));
    let other_dir = scratch.path().join("other");
    fs::create_dir(&other_dir).unwrap();
    let other_path = other_dir.join("current.hwpx");
    fs::copy(linked.join("current.hwpx"), &other_path).unwrap();
    let mut other_refs = TemporaryReferences::new(&mut store).unwrap();
    let other_id = other_refs.attach(&mut store, &other_path).unwrap();
    let other_hits = other_refs.find(&mut store, &[other_id], "47000원").unwrap().citations;
    assert_eq!(other_refs.read_citation(&mut store, &other_hits[0]).unwrap(), ("current.hwpx", "47000원"));
    store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
    assert!(other_refs.read_citation(&mut store, &other_hits[0]).is_err());
    assert!(refs.find(&mut store, &[other_id], "47000원").is_err());
    println!("{}", json!({"top1":top1,"answerable":3,"false_positives":false_positives,"unanswerable":5}));
    assert_eq!((top1, false_positives), (3, 0));
}
