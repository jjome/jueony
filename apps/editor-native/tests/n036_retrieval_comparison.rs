//! N036 (NR-22): BM25, embedding and hybrid search compared with the product's question search.
//!
//! All four methods run on the same synthetic corpus and questions (`fixtures/rag-evaluation`):
//! - `question`: the product's `TemporaryReferences::find_question` over the attached primary copies;
//! - `bm25`: the passage BM25 of `support/rag_bm25.rs` over the same primary copies;
//! - `embedding`: a deterministic local stand-in over the same BM25 passages. It is a signed hashed
//!   character bigram and trigram vector, not a trained model, so its quality numbers say nothing
//!   about a real embedding model;
//! - `hybrid`: reciprocal rank fusion over the passages both BM25 and the stand-in returned, as in
//!   `scripts/evaluate-native-rag-hybrid.py`.
//!
//! The comparison records, per method and question, the rank of the first expected document, whether
//! a question without an answer returned nothing, and whether version questions put the expected edition
//! first. `JUEONY_N036_RECORD` names a new file that receives the record.
#![cfg(windows)]

#[allow(dead_code)]
#[path = "support/rag_bm25.rs"]
mod bm25;

use jueony_editor_native::{
    temporary_references::TemporaryReferences,
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, io::Write, path::{Path, PathBuf}, time::Instant};

const MANIFEST: &str = include_str!("../../../fixtures/rag-evaluation/manifest.json");
const CASES: &str = include_str!("../../../fixtures/rag-evaluation/evaluation-cases.json");
const METHODS: [&str; 4] = ["question", "bm25", "embedding", "hybrid"];
/// Vector size of the stand-in embedding.
const DIMENSIONS: usize = 512;
/// Cosine floor of the stand-in. It is not comparable with the 0.80 floor used for E5.
const STAND_IN_FLOOR: f32 = 0.30;
const RRF_K: f64 = 60.0;
const LIMIT: usize = 64;

fn text(value: &Value) -> &str {
    value.as_str().expect("fixture string")
}

fn scope(document: &Value, workspace: &str) -> bool {
    document["scope"] == "shared" || document["workspaceId"] == workspace
}

fn fnv1a(window: &[char]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for character in window {
        for byte in (*character as u32).to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// The deterministic stand-in embedding: signed hashed character bigrams and trigrams of the
/// alphanumeric characters, L2-normalized. Text without two such characters maps to the zero vector.
fn embed(text: &str) -> Vec<f32> {
    let characters: Vec<char> = text.chars().filter(|character| character.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    let mut vector = vec![0.0_f32; DIMENSIONS];
    for size in [2_usize, 3] {
        for window in characters.windows(size) {
            let hash = fnv1a(window);
            let slot = (hash % DIMENSIONS as u64) as usize;
            vector[slot] += if hash >> 63 == 0 { 1.0 } else { -1.0 };
        }
    }
    let norm = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    if norm > 0.0 {
        for value in &mut vector {
            *value /= norm;
        }
    }
    vector
}

fn cosine(left: &[f32], right: &[f32]) -> f32 {
    left.iter().zip(right).map(|(a, b)| a * b).sum()
}

/// Passages at or above the stand-in floor, best first, ties by passage order.
fn dense_ranking(query: &[f32], passages: &[Vec<f32>]) -> Vec<(usize, f32)> {
    let mut scored: Vec<(usize, f32)> = passages
        .iter()
        .enumerate()
        .map(|(index, vector)| (index, cosine(query, vector)))
        .filter(|(_, score)| *score >= STAND_IN_FLOOR)
        .collect();
    scored.sort_by(|(left_index, left), (right_index, right)| right.total_cmp(left).then_with(|| left_index.cmp(right_index)));
    scored.truncate(LIMIT);
    scored
}

/// Reciprocal rank fusion over the passages both rankings returned, best first, ties by passage order.
fn fuse(dense: &[usize], lexical: &[usize]) -> Vec<usize> {
    let lexical_ranks: BTreeMap<usize, usize> = lexical.iter().enumerate().map(|(rank, &id)| (id, rank + 1)).collect();
    let mut scored: Vec<(f64, usize)> = dense
        .iter()
        .enumerate()
        .filter_map(|(rank, id)| {
            lexical_ranks.get(id).map(|&lexical_rank| (1.0 / (RRF_K + (rank + 1) as f64) + 1.0 / (RRF_K + lexical_rank as f64), *id))
        })
        .collect();
    scored.sort_by(|(left, left_id), (right, right_id)| right.total_cmp(left).then_with(|| left_id.cmp(right_id)));
    scored.into_iter().map(|(_, id)| id).collect()
}

/// The result of one method on one question.
struct CaseScore {
    answerable: bool,
    hit_rank: Option<usize>,
    complete: bool,
    empty: bool,
    /// `Some(true)` for a version question about the current edition, `Some(false)` for an older one.
    edition: Option<bool>,
    top1_doc: Option<String>,
    rows: usize,
}

impl CaseScore {
    fn top1(&self) -> bool {
        self.hit_rank == Some(1)
    }

    fn to_json(&self) -> Value {
        json!({
            "answerable": self.answerable,
            "hitRank": self.hit_rank,
            "top1": self.top1(),
            "completeEvidence": self.complete,
            "empty": self.empty,
            "falsePositive": !self.answerable && !self.empty,
            "edition": match self.edition { Some(true) => "latest", Some(false) => "historical", None => "none" },
            "top1Doc": self.top1_doc,
            "rows": self.rows,
        })
    }
}

/// `rows` are `(document id, excerpt)` in rank order.
fn score_case(rows: &[(String, String)], expected_docs: &[&str], evidence: &[&str], edition: Option<bool>) -> CaseScore {
    let is_expected = |doc: &str| expected_docs.iter().any(|expected| *expected == doc);
    let answerable = !expected_docs.is_empty();
    let hit_rank = rows.iter().position(|(doc, _)| is_expected(doc.as_str())).map(|index| index + 1);
    let complete = answerable
        && evidence.iter().all(|token| rows.iter().any(|(doc, excerpt)| is_expected(doc.as_str()) && excerpt.contains(token)));
    CaseScore {
        answerable,
        hit_rank,
        complete,
        empty: rows.is_empty(),
        edition,
        top1_doc: rows.first().map(|(doc, _)| doc.clone()),
        rows: rows.len(),
    }
}

#[derive(Default)]
struct Summary {
    questions: usize,
    answerable: usize,
    top1: usize,
    hit: usize,
    reciprocal_rank: f64,
    complete: usize,
    answerable_empty: usize,
    unanswerable: usize,
    false_positive: usize,
    latest_questions: usize,
    latest_top1: usize,
    historical_questions: usize,
    historical_top1: usize,
    query_us: u128,
}

impl Summary {
    fn add(&mut self, score: &CaseScore, micros: u128) {
        self.questions += 1;
        self.query_us += micros;
        if score.answerable {
            self.answerable += 1;
            self.top1 += usize::from(score.top1());
            self.hit += usize::from(score.hit_rank.is_some());
            self.reciprocal_rank += score.hit_rank.map_or(0.0, |rank| 1.0 / rank as f64);
            self.complete += usize::from(score.complete);
            self.answerable_empty += usize::from(score.empty);
        } else {
            self.unanswerable += 1;
            self.false_positive += usize::from(!score.empty);
        }
        match score.edition {
            Some(true) => {
                self.latest_questions += 1;
                self.latest_top1 += usize::from(score.top1());
            }
            Some(false) => {
                self.historical_questions += 1;
                self.historical_top1 += usize::from(score.top1());
            }
            None => {}
        }
    }

    fn mean_reciprocal_rank(&self) -> f64 {
        if self.answerable == 0 { 0.0 } else { self.reciprocal_rank / self.answerable as f64 }
    }

    fn to_json(&self) -> Value {
        json!({
            "questions": self.questions,
            "answerable": self.answerable,
            "top1ExpectedDoc": self.top1,
            "anyExpectedDoc": self.hit,
            "meanReciprocalRank": self.mean_reciprocal_rank(),
            "completeEvidence": self.complete,
            "answerableEmpty": self.answerable_empty,
            "unanswerable": self.unanswerable,
            "noAnswerFalsePositives": self.false_positive,
            "noAnswerCorrect": self.unanswerable - self.false_positive,
            "latestQuestions": self.latest_questions,
            "latestTop1": self.latest_top1,
            "historicalQuestions": self.historical_questions,
            "historicalTop1": self.historical_top1,
            "queryMicroseconds": self.query_us,
        })
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// What only a trained embedding model can answer. The stand-in keeps the harness and metrics honest.
const REAL_MODEL_REQUIRED: [&str; 4] = [
    "Search quality of a trained multilingual sentence embedding (the earlier local E5 run): hit rank, no-answer false positives and edition preference. The hashed n-gram stand-in measures lexical overlap only.",
    "A calibrated cosine floor for that model on held-out questions. The stand-in floor 0.30 and the E5 floor 0.80 are not comparable.",
    "Model load, index build and query latency and memory of the real model under ONNX Runtime on the CPU. The stand-in timings cover only this harness.",
    "Offline institution assets for the model: model and tokenizer SHA-256, licence and the closed-network package before adoption.",
];

fn compare() -> Value {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let evaluation: Value = serde_json::from_str(CASES).unwrap();
    let documents = manifest["documents"].as_array().unwrap();
    let cases = evaluation["cases"].as_array().unwrap();
    assert_eq!((documents.len(), cases.len()), (16, 22));
    assert_eq!(manifest["synthetic"], true);

    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rag-evaluation");
    let scratch = tempfile::tempdir().unwrap();
    let mut paths = BTreeMap::<&str, PathBuf>::new();
    for document in documents {
        for file in document["files"].as_array().unwrap() {
            let relative = text(&file["path"]);
            let source = fs::read(corpus.join(relative)).unwrap();
            assert_eq!(sha256_hex(&source), text(&file["sha256"]), "{relative}");
            let path = scratch.path().join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, source).unwrap();
            assert!(paths.insert(relative, path).is_none(), "{relative}");
        }
    }
    assert_eq!(paths.len(), 21);

    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let mut summaries: BTreeMap<&str, Summary> = METHODS.iter().map(|method| (*method, Summary::default())).collect();
    let mut records = Vec::new();
    for workspace in ["workspace-service", "workspace-other"] {
        let WorkspaceChange::WorkspaceCreated(_) = store.apply(WorkspaceCommand::CreateWorkspace { name: workspace }).unwrap() else {
            panic!("workspace was not created")
        };
        let mut references = TemporaryReferences::new(&mut store).unwrap();
        let mut files = BTreeMap::new();
        let mut labels = BTreeMap::new();
        for document in documents.iter().filter(|document| scope(document, workspace)) {
            let id = text(&document["id"]);
            for file in document["files"].as_array().unwrap() {
                let relative = text(&file["path"]);
                let path = &paths[relative];
                let label = path.file_name().unwrap().to_str().unwrap();
                assert!(labels.insert(label, id).is_none(), "{label}");
                let attached = references.attach(&mut store, path).unwrap_or_else(|error| panic!("{relative}: {error:?}"));
                assert!(files.insert(relative, attached).is_none());
            }
        }

        // One passage index per temporary-attachment setting, shared by BM25, the stand-in and the hybrid.
        let indexes: Vec<(bool, bm25::Index<'_>, Vec<Vec<f32>>)> = [false, true]
            .into_iter()
            .map(|temporary| {
                let picked: Vec<(&str, &Path)> = documents
                    .iter()
                    .filter(|doc| scope(doc, workspace) && (doc["scope"] != "temporary" || temporary))
                    .map(|doc| (text(&doc["id"]), paths[text(&doc["primaryFile"])].as_path()))
                    .collect();
                let index = bm25::Index::build(picked);
                let vectors: Vec<Vec<f32>> = index.passages().map(|(_, passage)| embed(passage)).collect();
                (temporary, index, vectors)
            })
            .collect();

        for case in cases.iter().filter(|case| case["workspace"].as_str().unwrap_or("workspace-service") == workspace) {
            let id = text(&case["id"]);
            let query = text(&case["query"]);
            let expected_docs: Vec<&str> = case["expectedDocs"].as_array().unwrap().iter().map(text).collect();
            let evidence: Vec<&str> = case["expectedEvidence"].as_array().unwrap().iter().map(text).collect();
            let temporary = case["temporary"] == true;
            let allowed = |doc: &&Value| scope(doc, workspace) && (doc["scope"] != "temporary" || temporary);
            let edition = (case["category"] == "version").then(|| {
                documents.iter().any(|doc| expected_docs.contains(&text(&doc["id"])) && doc["status"] == "current")
            });

            let selected: Vec<_> = documents.iter().filter(allowed).map(|doc| files[text(&doc["primaryFile"])]).collect();
            let start = Instant::now();
            let hits = references.find_question(&mut store, &selected, query).unwrap();
            let question_rows: Vec<(String, String)> = hits
                .citations
                .iter()
                .map(|citation| {
                    let (label, excerpt) = references.read_citation(&mut store, citation).unwrap();
                    (labels[label].to_owned(), excerpt.to_owned())
                })
                .collect();
            let question_us = start.elapsed().as_micros();

            let (_, index, vectors) = indexes.iter().find(|(flag, _, _)| *flag == temporary).unwrap();
            let passages: Vec<(&str, &str)> = index.passages().collect();
            let rows_of = |ids: &[usize]| -> Vec<(String, String)> {
                ids.iter().map(|&passage| (passages[passage].0.to_owned(), passages[passage].1.to_owned())).collect()
            };
            let start = Instant::now();
            let (lexical, _) = index.find_ids(query);
            let bm25_us = start.elapsed().as_micros();
            let start = Instant::now();
            let dense_scored = dense_ranking(&embed(query), vectors);
            let dense: Vec<usize> = dense_scored.iter().map(|(passage, _)| *passage).collect();
            let embedding_us = start.elapsed().as_micros();
            let start = Instant::now();
            let hybrid = fuse(&dense, &lexical);
            let hybrid_us = start.elapsed().as_micros() + bm25_us + embedding_us;
            assert!(dense_scored.iter().all(|(_, score)| *score >= STAND_IN_FLOOR));
            assert!(hybrid.iter().all(|passage| lexical.contains(passage) && dense.contains(passage)), "{id}");

            let mut by_method = Map::new();
            let results = [
                ("question", question_rows, question_us),
                ("bm25", rows_of(&lexical), bm25_us),
                ("embedding", rows_of(&dense), embedding_us),
                ("hybrid", rows_of(&hybrid), hybrid_us),
            ];
            for (method, rows, micros) in results {
                assert!(
                    rows.iter().all(|(doc, _)| documents.iter().filter(allowed).any(|candidate| candidate["id"] == doc.as_str())),
                    "{method} returned a document outside the scope of {id}",
                );
                let score = score_case(&rows, &expected_docs, &evidence, edition);
                summaries.get_mut(method).unwrap().add(&score, micros);
                by_method.insert(method.to_owned(), score.to_json());
            }
            records.push(json!({
                "id": id,
                "scope": workspace,
                "temporary": temporary,
                "category": case["category"].clone(),
                "expectedDocs": expected_docs,
                "methods": Value::Object(by_method),
            }));
        }
    }

    let methods: Map<String, Value> = summaries.iter().map(|(method, summary)| ((*method).to_owned(), summary.to_json())).collect();
    json!({
        "schema": 1,
        "kind": "n036-retrieval-comparison",
        "corpus": {
            "manifestSha256": sha256_hex(MANIFEST.as_bytes()),
            "casesSha256": sha256_hex(CASES.as_bytes()),
            "logicalDocuments": documents.len(),
            "physicalFiles": paths.len(),
            "questions": cases.len(),
            "synthetic": true,
        },
        "embedding": {
            "kind": "stand-in",
            "model": null,
            "description": "signed hashed character bigrams and trigrams, L2-normalized; not a trained model",
            "dimensions": DIMENSIONS,
            "cosineFloor": STAND_IN_FLOOR,
            "limit": LIMIT,
        },
        "hybrid": { "fusion": "reciprocal rank fusion over passages both BM25 and the embedding returned", "rrfK": RRF_K },
        "methods": methods,
        "cases": records,
        "realModelRequired": REAL_MODEL_REQUIRED,
    })
}

#[test]
fn n036_stand_in_embedding_is_deterministic_normalized_and_graded_by_overlap() {
    let query = embed("냉각수 수질 점검은 언제인가요?");
    assert_eq!(query, embed("냉각수 수질 점검은 언제인가요?"));
    assert_eq!(query.len(), DIMENSIONS);
    let norm = query.iter().map(|value| value * value).sum::<f32>().sqrt();
    assert!((norm - 1.0).abs() < 1e-4, "{norm}");
    let related = cosine(&query, &embed("냉각수 수질 점검은 수요일에 실시한다."));
    let unrelated = cosine(&query, &embed("예비 필터의 보관 온도는 15도다."));
    assert!(related > unrelated, "related {related} unrelated {unrelated}");
    assert!((cosine(&query, &query) - 1.0).abs() < 1e-4);
    assert!(embed("가").iter().all(|value| *value == 0.0), "one character has no bigram");
    assert_eq!(cosine(&embed(""), &query), 0.0);
    assert_eq!(embed("Cooling WATER"), embed("cooling water"), "case and spacing do not change the vector");
}

#[test]
fn n036_hybrid_fuses_only_passages_both_rankings_returned() {
    // 3: 1/61 + 1/62 = 0.03252; 2: 1/63 + 1/61 = 0.03227; 1 and 4 appear in one ranking only.
    assert_eq!(fuse(&[3, 1, 2], &[2, 3, 4]), vec![3, 2]);
    assert_eq!(fuse(&[5, 6], &[6, 5]), vec![5, 6], "equal fused scores keep passage order");
    assert!(fuse(&[1, 2], &[3, 4]).is_empty());
    assert!(fuse(&[], &[1]).is_empty());
    let floor_ranked = dense_ranking(&embed("보관 기간"), &[embed("보관 기간은 5년이다."), embed("가"), embed("보관 기간")]);
    assert_eq!(floor_ranked.first().map(|(passage, _)| *passage), Some(2), "the identical passage ranks first");
    assert!(floor_ranked.iter().all(|(passage, _)| *passage != 1), "the zero vector stays below the floor");
}

#[test]
fn n036_scores_record_hit_rank_no_answer_and_edition() {
    let rows = |docs: &[&str]| -> Vec<(String, String)> {
        docs.iter().map(|doc| ((*doc).to_owned(), format!("{doc} 보관 기간은 5년"))).collect()
    };
    let second = score_case(&rows(&["old", "current"]), &["current"], &["5년"], Some(true));
    assert_eq!((second.hit_rank, second.top1(), second.complete), (Some(2), false, true));
    let first = score_case(&rows(&["old", "current"]), &["old"], &["3년"], Some(false));
    assert_eq!((first.hit_rank, first.top1(), first.complete), (Some(1), true, false));
    let missed = score_case(&rows(&["other"]), &["current"], &["5년"], None);
    assert_eq!((missed.hit_rank, missed.empty), (None, false));
    let quiet = score_case(&[], &[], &[], None);
    let noisy = score_case(&rows(&["other"]), &[], &[], None);
    assert_eq!(quiet.to_json()["falsePositive"], false);
    assert_eq!(noisy.to_json()["falsePositive"], true);

    let mut summary = Summary::default();
    for (score, micros) in [(&second, 3), (&first, 4), (&missed, 5), (&quiet, 6), (&noisy, 7)] {
        summary.add(score, micros);
    }
    let totals = summary.to_json();
    assert_eq!(totals["questions"], 5);
    assert_eq!(totals["answerable"], 3);
    assert_eq!(totals["top1ExpectedDoc"], 1);
    assert_eq!(totals["anyExpectedDoc"], 2);
    assert!((summary.mean_reciprocal_rank() - 0.5).abs() < 1e-9, "(1/2 + 1 + 0) / 3");
    assert_eq!((totals["unanswerable"].clone(), totals["noAnswerFalsePositives"].clone(), totals["noAnswerCorrect"].clone()), (json!(2), json!(1), json!(1)));
    assert_eq!((totals["latestQuestions"].clone(), totals["latestTop1"].clone()), (json!(1), json!(0)));
    assert_eq!((totals["historicalQuestions"].clone(), totals["historicalTop1"].clone()), (json!(1), json!(1)));
    assert_eq!(totals["queryMicroseconds"], 25);
}

#[test]
fn n036_methods_compare_on_the_shared_synthetic_corpus() {
    let record = compare();
    let pretty = serde_json::to_string_pretty(&record).unwrap();
    if let Some(path) = std::env::var_os("JUEONY_N036_RECORD") {
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(PathBuf::from(path)).unwrap();
        file.write_all(pretty.as_bytes()).unwrap();
    }
    for method in METHODS {
        let summary = &record["methods"][method];
        assert_eq!(summary["questions"], 22, "{method}");
        assert_eq!(summary["answerable"], 18, "{method}");
        assert_eq!(summary["unanswerable"], 4, "{method}");
        assert_eq!(summary["latestQuestions"], record["methods"]["question"]["latestQuestions"], "{method}");
    }
    assert_eq!(record["cases"].as_array().unwrap().len(), 22);
    // The product baseline stays as the existing corpus test requires.
    let question = &record["methods"]["question"];
    assert!(question["top1ExpectedDoc"].as_u64().unwrap() >= 13, "{question}");
    assert!(question["latestTop1"].as_u64().unwrap() >= 3, "{question}");
    assert_eq!(question["historicalTop1"], 3, "{question}");
    assert_eq!(question["noAnswerFalsePositives"], 0, "{question}");
    assert_eq!(record["embedding"]["kind"], "stand-in");
    assert_eq!(record["realModelRequired"].as_array().unwrap().len(), REAL_MODEL_REQUIRED.len());
    for method in METHODS {
        let summary = &record["methods"][method];
        println!(
            "N036 {method}: top1 {}/{} MRR {:.3} no-answer false positives {}/{} latest {}/{} historical {}/{} query {} us",
            summary["top1ExpectedDoc"], summary["answerable"], summary["meanReciprocalRank"].as_f64().unwrap_or_default(),
            summary["noAnswerFalsePositives"], summary["unanswerable"], summary["latestTop1"], summary["latestQuestions"],
            summary["historicalTop1"], summary["historicalQuestions"], summary["queryMicroseconds"],
        );
    }
}
