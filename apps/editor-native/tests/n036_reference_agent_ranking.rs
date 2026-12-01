#![cfg(windows)]
//! N036 — the reference tool's BM25 and hybrid passage ranking, asked for by a scripted model.
//! The sources are synthetic Markdown and HWPX files. Hybrid ranking uses a deterministic
//! stand-in embedding (hashed character bigrams and trigrams, as in `n036_retrieval_comparison`),
//! since the app ships no embedding model; it says nothing about a real model's quality.

use std::{cell::RefCell, collections::VecDeque, path::PathBuf, time::Duration};

use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentFormat, Paragraph, ReplaceCellText, TextPosition, open,
    agent_ports::AgentModelPort,
    model_runtime::{Cancellation, ModelFailure},
    reference_agent::{
        AttachedReferences, AttachedSource, Evidence, EvidenceLocation, ReferenceAction, ReferenceRunEnd,
        ReferenceRunLimits, ReferenceRunOutcome, decode_reference_action, run_reference_question,
    },
    reference_ranking::{PassageEmbedder, RankingMethod},
    temporary_references::{TemporaryReferenceId, TemporaryReferences},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(5);

struct ScriptedModel {
    replies: RefCell<VecDeque<Value>>,
    payloads: RefCell<Vec<String>>,
}

impl ScriptedModel {
    fn new(replies: impl IntoIterator<Item = Value>) -> Self {
        Self { replies: RefCell::new(replies.into_iter().collect()), payloads: RefCell::default() }
    }

    /// The protocol text of one turn, before its JSON data.
    fn protocol(&self, turn: usize) -> String {
        let payloads = self.payloads.borrow();
        payloads[turn].rsplit_once("\n\n").unwrap().0.to_owned()
    }

    /// The JSON data of one turn's payload.
    fn data(&self, turn: usize) -> Value {
        let payloads = self.payloads.borrow();
        serde_json::from_str(payloads[turn].rsplit_once("\n\n").unwrap().1).unwrap()
    }
}

impl AgentModelPort for ScriptedModel {
    fn turn(&self, payload: &str, _: &Cancellation, timeout: Duration) -> Result<String, ModelFailure> {
        assert_eq!(timeout, TIMEOUT);
        self.payloads.borrow_mut().push(payload.to_owned());
        Ok(self.replies.borrow_mut().pop_front().expect("the run asked for a turn the script does not have").to_string())
    }
}

struct Chat {
    directory: PathBuf,
    store: WorkspaceStore,
    _scratch: tempfile::TempDir,
}

fn chat() -> Chat {
    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    std::fs::create_dir(&profile).unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let WorkspaceChange::WorkspaceCreated(_) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 자료 순위" }).unwrap()
    else { panic!("workspace") };
    Chat { directory: scratch.path().to_owned(), store, _scratch: scratch }
}

fn search(mode: &str, source: Option<&str>, query: &str) -> Value {
    match source {
        Some(source) => json!({ "action": "search", "mode": mode, "source": source, "query": query }),
        None => json!({ "action": "search", "mode": mode, "query": query }),
    }
}

fn answer(text: &str, citations: &[usize]) -> Value {
    json!({ "action": "answer", "answer": text, "citations": citations })
}

fn run(
    port: &mut AttachedReferences<'_>, model: &ScriptedModel, question: &str, shown: &RefCell<Vec<Vec<Evidence>>>,
) -> ReferenceRunOutcome {
    run_reference_question(port, model, question, ReferenceRunLimits::DEFAULT, |evidence| {
        shown.borrow_mut().push(evidence.to_vec());
        true
    }, &Cancellation::default(), TIMEOUT)
}

/// Two editions of one notice: the current one and a labelled superseded one.
const EDITIONS: [(&str, &str, &str); 2] = [
    ("현행.md", "발행일: 2026-11-01 | 버전: 2", "본관 승강기 교체 공사 완료 예정일은 2026-12-08이다."),
    ("구본.md", "발행일: 2026-11-01 | 버전: 1 | 상태: 구본", "본관 승강기 교체 공사 완료 예정일은 2026-12-01이다."),
];
const QUESTION: &str = "본관 승강기 교체 공사 완료 예정일";

fn editions(chat: &mut Chat) -> (TemporaryReferences, [TemporaryReferenceId; 2]) {
    let mut references = TemporaryReferences::new(&mut chat.store).unwrap();
    let mut ids = Vec::new();
    for (name, metadata, body) in EDITIONS {
        let path = chat.directory.join(name);
        std::fs::write(&path, format!("{metadata}\n{body}")).unwrap();
        ids.push(references.attach(&mut chat.store, &path).unwrap());
    }
    (references, [ids[0], ids[1]])
}

/// The body line of an edition, below its labelled metadata line.
fn line(source: usize) -> Evidence {
    Evidence {
        source, location: EvidenceLocation::Body { section: 0, paragraph: 1 },
        bytes: 0..EDITIONS[source].2.len(), excerpt: EDITIONS[source].2.to_owned(),
    }
}

/// Runs `replies` over both editions, with `embedder` when given.
fn over_editions(
    replies: Vec<Value>, embedder: Option<&dyn PassageEmbedder>,
) -> (ReferenceRunOutcome, ScriptedModel, Vec<Vec<Evidence>>) {
    let mut chat = chat();
    let (references, ids) = editions(&mut chat);
    let model = ScriptedModel::new(replies);
    let shown = RefCell::new(Vec::new());
    let outcome = {
        let port = AttachedReferences::new(&mut chat.store, Some(&references));
        let mut port = match embedder {
            Some(embedder) => port.with_embedder(embedder),
            None => port,
        };
        port.attach(EDITIONS[0].0, AttachedSource::Native(ids[0])).unwrap();
        port.attach(EDITIONS[1].0, AttachedSource::Native(ids[1])).unwrap();
        run(&mut port, &model, QUESTION, &shown)
    };
    (outcome, model, shown.into_inner())
}

#[test]
fn n036_agent_bm25_search_cites_the_current_edition_and_is_offered_without_hybrid() {
    let (outcome, model, shown) = over_editions(vec![
        search("bm25", None, "승강기 교체 완료 예정일"),
        answer("12월 8일입니다.", &[1]),
    ], None);
    assert_eq!(outcome.end, ReferenceRunEnd::Answered { answer: "12월 8일입니다.".into(), citations: vec![line(0)] });
    assert_eq!((outcome.model_turns, outcome.searches), (2, 1));
    // The labelled edition lines are not passages, and the superseded edition is not offered.
    assert_eq!(shown, [vec![line(0)]], "the user saw exactly what was sent");
    assert_eq!(outcome.sent, [line(0)]);
    // BM25 is offered; hybrid ranking needs an embedding model the app does not ship.
    assert!(model.protocol(0).contains(r#""mode":"bm25""#), "{}", model.protocol(0));
    assert!(!model.protocol(0).contains(r#""mode":"hybrid""#));
    assert_eq!(model.data(1)["observation"], json!({ "kind": "found", "evidence": [1] }));
    assert_eq!(model.data(1)["evidence"][0]["excerpt"], EDITIONS[0].2);
    // Nothing of the old edition reaches the model.
    assert!(model.payloads.borrow().iter().all(|payload| !payload.contains("2026-12-01")));
}

#[test]
fn n036_agent_bm25_search_without_a_shared_word_finds_nothing_and_ends_without_an_answer() {
    let (outcome, model, shown) = over_editions(vec![
        search("bm25", None, "수장고 소방 점검"),
        json!({ "action": "no_answer" }),
    ], None);
    assert_eq!(outcome.end, ReferenceRunEnd::NoAnswer);
    assert_eq!((outcome.model_turns, outcome.searches, outcome.sent.len(), shown.len()), (2, 1, 0, 0));
    assert_eq!(model.data(1)["observation"], json!({ "kind": "not_found" }));
    assert!(model.payloads.borrow().iter().all(|payload| !payload.contains("2026-12-08") && !payload.contains("2026-12-01")));
}

#[test]
fn n036_agent_bm25_offers_the_superseded_edition_only_when_the_query_asks_for_an_earlier_one() {
    // A current question never offers the old edition (the first test). One that names an
    // earlier edition ranks both, and the model may cite the old one.
    let (outcome, model, shown) = over_editions(vec![
        search("bm25", None, "본관 승강기 교체 공사 이전 완료 예정일"),
        answer("이전 예정일은 12월 1일입니다.", &[2]),
    ], None);
    assert_eq!(shown, [vec![line(0), line(1)]]);
    assert_eq!(outcome.end, ReferenceRunEnd::Answered { answer: "이전 예정일은 12월 1일입니다.".into(), citations: vec![line(1)] });
    assert_eq!(model.data(1)["evidence"][1]["source"], EDITIONS[1].0);
}

#[test]
fn n036_agent_bm25_cites_a_table_cell_by_its_row_and_column() {
    const CELL: &str = "보일러 교체 3,200만 원";
    let mut chat = chat();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let body = editor.paste_body(blank, at, at, "\n보일러 교체 예산 내역은 아래와 같다.").unwrap().version;
    let mut version = editor.insert_table(body, at, 2, 2).unwrap();
    let table = editor.tables(version, Paragraph { section: 0, index: 0 }).unwrap()[0];
    for (row, column, replacement) in [(0, 0, "항목"), (0, 1, "금액"), (1, 0, "보일러"), (1, 1, CELL)] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: CellParagraph { table, row, column, paragraph: 0 }, bytes: 0..0 },
            replacement,
        }).unwrap().version;
    }
    let path = chat.directory.join("예산.hwpx");
    std::fs::write(&path, editor.encode_document(version, DocumentFormat::Hwpx).unwrap()).unwrap();
    let mut references = TemporaryReferences::new(&mut chat.store).unwrap();
    let id = references.attach(&mut chat.store, &path).unwrap();

    let model = ScriptedModel::new([
        search("bm25", Some("예산.hwpx"), CELL),
        answer("보일러 교체 금액은 3,200만 원입니다.", &[1]),
    ]);
    let shown = RefCell::new(Vec::new());
    let outcome = {
        let mut port = AttachedReferences::new(&mut chat.store, Some(&references));
        port.attach("예산.hwpx", AttachedSource::Native(id)).unwrap();
        run(&mut port, &model, "보일러 교체 예산 내역", &shown)
    };
    // The cell with every query word ranks first and is cited by its coordinates.
    let shown = shown.into_inner();
    let first = &shown[0][0];
    assert_eq!((first.source, first.excerpt.as_str(), first.bytes.clone()), (0, CELL, 0..CELL.len()), "{shown:?}");
    assert!(matches!(first.location, EvidenceLocation::Cell { section: 0, anchor_paragraph: 0, row: 1, column: 1, paragraph: 0, .. }),
        "{:?}", first.location);
    let ReferenceRunEnd::Answered { citations, .. } = &outcome.end else { panic!("{outcome:?}") };
    assert_eq!(citations, std::slice::from_ref(first));
    let location = &model.data(1)["evidence"][0]["location"];
    assert_eq!((location["kind"].as_str(), location["row"].as_u64(), location["column"].as_u64()), (Some("cell"), Some(1), Some(1)));
}

/// The deterministic stand-in embedding of `n036_retrieval_comparison`: signed hashed character
/// bigrams and trigrams of the alphanumeric characters. Not a trained model.
struct StandIn;

impl StandIn {
    const DIMENSIONS: usize = 512;

    fn vector(text: &str) -> Vec<f32> {
        let characters: Vec<char> = text.chars().filter(|character| character.is_alphanumeric()).flat_map(char::to_lowercase).collect();
        let mut vector = vec![0.0_f32; Self::DIMENSIONS];
        for size in [2_usize, 3] {
            for window in characters.windows(size) {
                let mut hash = 0xcbf2_9ce4_8422_2325_u64;
                for character in window {
                    for byte in (*character as u32).to_le_bytes() {
                        hash ^= u64::from(byte);
                        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
                    }
                }
                vector[(hash % Self::DIMENSIONS as u64) as usize] += if hash >> 63 == 0 { 1.0 } else { -1.0 };
            }
        }
        vector
    }
}

impl PassageEmbedder for StandIn {
    fn embed(&self, texts: &[&str]) -> Option<Vec<Vec<f32>>> {
        Some(texts.iter().map(|text| Self::vector(text)).collect())
    }

    fn floor(&self) -> f32 {
        0.30
    }
}

#[test]
fn n036_agent_hybrid_ranking_is_offered_only_with_an_embedding_model() {
    // With a model, hybrid ranking fuses it with BM25 and cites the current edition.
    let (outcome, model, shown) = over_editions(vec![
        search("hybrid", None, "승강기 교체 완료 예정일"),
        answer("12월 8일입니다.", &[1]),
    ], Some(&StandIn));
    assert!(model.protocol(0).contains(r#""mode":"bm25""#) && model.protocol(0).contains(r#""mode":"hybrid""#));
    assert_eq!(shown, [vec![line(0)]]);
    assert_eq!(outcome.end, ReferenceRunEnd::Answered { answer: "12월 8일입니다.".into(), citations: vec![line(0)] });

    // Without one, a hybrid search is refused in the observation and nothing is shown.
    let (outcome, model, shown) = over_editions(vec![
        search("hybrid", None, "승강기 교체 완료 예정일"),
        json!({ "action": "no_answer" }),
    ], None);
    assert_eq!(model.data(1)["observation"], json!({ "kind": "refused", "reason": "ranking_unsupported" }));
    assert_eq!((outcome.end, outcome.searches, shown.len()), (ReferenceRunEnd::NoAnswer, 1, 0));
}

#[test]
fn n036_agent_wire_decodes_bm25_and_hybrid_searches_and_refuses_other_modes() {
    assert_eq!(decode_reference_action(r#"{"action":"search","mode":"bm25","query":"승강기"}"#),
        Some(ReferenceAction::Ranked { query: "승강기".into(), source: None, method: RankingMethod::Bm25 }));
    assert_eq!(decode_reference_action(r#"{"action":"search","mode":"hybrid","source":"현행.md","query":"승강기"}"#),
        Some(ReferenceAction::Ranked { query: "승강기".into(), source: Some("현행.md".into()), method: RankingMethod::Hybrid }));
    // A strict provider sends every field, with null for the ones the action does not use.
    let strict = json!({ "action": "search", "mode": "bm25", "source": null, "query": "승강기", "answer": null, "citations": null });
    assert_eq!(decode_reference_action(&strict.to_string()),
        Some(ReferenceAction::Ranked { query: "승강기".into(), source: None, method: RankingMethod::Bm25 }));
    assert_eq!(decode_reference_action(r#"{"action":"search","mode":"question","query":"승강기"}"#),
        Some(ReferenceAction::Search { query: "승강기".into(), source: None, question: true }));
    for refused in [
        r#"{"action":"search","mode":"embedding","query":"승강기"}"#,
        r#"{"action":"search","mode":"BM25","query":"승강기"}"#,
        r#"{"action":"search","mode":"bm25"}"#,
        r#"{"action":"search","mode":"bm25","query":"승강기","citations":[1]}"#,
        r#"{"action":"answer","mode":"bm25","answer":"답","citations":[1]}"#,
    ] {
        assert_eq!(decode_reference_action(refused), None, "{refused}");
    }
}
