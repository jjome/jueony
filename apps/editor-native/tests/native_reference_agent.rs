#![cfg(windows)]
//! G084·N033·G126 — the model asks attached references for evidence through the local tool port.
//! Models are scripted; the sources are synthetic HWPX, Markdown, Word and Excel files.

use std::{cell::RefCell, collections::VecDeque, path::PathBuf, rc::Rc, time::Duration};

use jueony_editor_native::{
    DocumentFormat, Paragraph, TextPosition, open,
    agent_ports::AgentModelPort,
    model_runtime::{Cancellation, ModelFailure},
    reference_agent::{
        AttachedReferences, AttachedSource, Evidence, EvidenceLocation, ReferenceAction, ReferenceRun, ReferenceRunEnd,
        ReferenceRunOutcome, ReferenceRunLimits, ReferenceSearchPort, ReferenceStep, ReferenceToolError,
        decode_reference_action, reference_tool_parameters, run_reference_question,
    },
    temporary_references::{ExcelReference, TemporaryReferences, WordReference},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use serde_json::{Value, json};

#[path = "support/excel_fixture.rs"]
mod excel_fixture;
#[path = "support/word_fixture.rs"]
mod word_fixture;

const TIMEOUT: Duration = Duration::from_secs(5);

struct ScriptedModel {
    replies: RefCell<VecDeque<Value>>,
    payloads: RefCell<Vec<String>>,
    /// Bytes written over a file just before the given turn, as an outside change.
    rewrite: RefCell<Option<(usize, PathBuf, Vec<u8>)>>,
}

impl ScriptedModel {
    fn new(replies: impl IntoIterator<Item = Value>) -> Self {
        Self { replies: RefCell::new(replies.into_iter().collect()), payloads: RefCell::default(), rewrite: RefCell::new(None) }
    }

    fn turns(&self) -> usize {
        self.payloads.borrow().len()
    }

    /// The JSON data of one turn's payload.
    fn data(&self, turn: usize) -> Value {
        let payloads = self.payloads.borrow();
        let (_, data) = payloads[turn].rsplit_once("\n\n").unwrap();
        serde_json::from_str(data).unwrap()
    }
}

impl AgentModelPort for ScriptedModel {
    fn turn(&self, payload: &str, _: &Cancellation, timeout: Duration) -> Result<String, ModelFailure> {
        assert_eq!(timeout, TIMEOUT);
        if self.rewrite.borrow().as_ref().is_some_and(|(turn, _, _)| *turn == self.turns()) {
            let (_, path, bytes) = self.rewrite.take().unwrap();
            std::fs::write(path, bytes).unwrap();
        }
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
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 자료 질문" }).unwrap()
    else { panic!("workspace") };
    Chat { directory: scratch.path().to_owned(), store, _scratch: scratch }
}

fn hwpx(text: &str) -> Vec<u8> {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let version = editor.paste_body(blank, at, at, text).unwrap().version;
    editor.encode_document(version, DocumentFormat::Hwpx).unwrap()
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

fn run<P: ReferenceSearchPort>(
    port: &mut P, model: &ScriptedModel, question: &str, approve: bool, shown: &RefCell<Vec<Vec<Evidence>>>,
) -> ReferenceRunOutcome {
    run_reference_question(port, model, question, ReferenceRunLimits::DEFAULT, |evidence| {
        shown.borrow_mut().push(evidence.to_vec());
        approve
    }, &Cancellation::default(), TIMEOUT)
}

#[test]
fn g084_agent_literal_search_reads_only_the_named_attachment_and_cites_it() {
    let mut chat = chat();
    let budget = chat.directory.join("예산.hwpx");
    let plan = chat.directory.join("계획.hwpx");
    std::fs::write(&budget, hwpx("보일러 교체 예산 3,200만 원")).unwrap();
    std::fs::write(&plan, hwpx("보일러 교체 예산 PRIVATE 9,900만 원")).unwrap();
    let mut references = TemporaryReferences::new(&mut chat.store).unwrap();
    let budget_id = references.attach(&mut chat.store, &budget).unwrap();
    let plan_id = references.attach(&mut chat.store, &plan).unwrap();

    let query = "교체 예산 3,200만 원";
    let model = ScriptedModel::new([
        search("literal", Some("없는.hwpx"), query),
        search("literal", None, query),
        search("literal", Some("예산.hwpx"), query),
        answer("보일러 교체 예산은 3,200만 원입니다.", &[1]),
    ]);
    let shown = RefCell::new(Vec::new());
    let outcome = {
        let mut port = AttachedReferences::new(&mut chat.store, Some(&references));
        port.attach("예산.hwpx", AttachedSource::Native(budget_id)).unwrap();
        port.attach("계획.hwpx", AttachedSource::Native(plan_id)).unwrap();
        assert_eq!(port.attach("예산.hwpx", AttachedSource::Native(plan_id)), Err(ReferenceToolError::InvalidSource));
        run(&mut port, &model, "보일러 교체 예산", true, &shown)
    };

    let evidence = Evidence {
        source: 0, location: EvidenceLocation::Body { section: 0, paragraph: 0 },
        bytes: "보일러 ".len().."보일러 ".len() + query.len(), excerpt: query.to_owned(),
    };
    assert_eq!(outcome.end, ReferenceRunEnd::Answered {
        answer: "보일러 교체 예산은 3,200만 원입니다.".into(), citations: vec![evidence.clone()],
    });
    assert_eq!((outcome.model_turns, outcome.searches), (4, 3));
    assert_eq!(*shown.borrow(), [vec![evidence.clone()]], "the user saw exactly what was sent");
    assert_eq!(outcome.sent, [evidence]);

    // Unknown names and a literal search without a name are refused in the observation.
    assert_eq!(model.data(0)["sources"], json!([{ "index": 0, "name": "예산.hwpx" }, { "index": 1, "name": "계획.hwpx" }]));
    assert_eq!(model.data(1)["observation"], json!({ "kind": "refused", "reason": "unknown_source" }));
    assert_eq!(model.data(2)["observation"], json!({ "kind": "refused", "reason": "source_required" }));
    assert_eq!(model.data(3)["observation"], json!({ "kind": "found", "evidence": [1] }));
    assert_eq!(model.data(3)["evidence"], json!([{
        "id": 1, "source": "예산.hwpx", "location": { "kind": "body", "section": 0, "paragraph": 0 }, "excerpt": query,
    }]));
    // Nothing of the other attachment, and no path, reaches the model.
    for payload in model.payloads.borrow().iter() {
        assert!(!payload.contains("PRIVATE") && !payload.contains("9,900"));
        assert!(!payload.contains(&*chat.directory.to_string_lossy()));
    }
}

#[test]
fn g084_agent_refuses_an_answer_whose_source_changed_after_the_search() {
    let mut chat = chat();
    let rules = chat.directory.join("기준.hwpx");
    std::fs::write(&rules, hwpx("승강기 점검 주기 6개월")).unwrap();
    let mut references = TemporaryReferences::new(&mut chat.store).unwrap();
    let id = references.attach(&mut chat.store, &rules).unwrap();
    let model = ScriptedModel::new([search("literal", Some("기준.hwpx"), "점검 주기 6개월"), answer("6개월입니다.", &[1])]);
    // The file is replaced while the model writes its answer.
    model.rewrite.replace(Some((1, rules.clone(), hwpx("승강기 점검 주기 3개월"))));
    let shown = RefCell::new(Vec::new());
    let outcome = {
        let mut port = AttachedReferences::new(&mut chat.store, Some(&references));
        port.attach("기준.hwpx", AttachedSource::Native(id)).unwrap();
        run(&mut port, &model, "승강기 점검 주기", true, &shown)
    };
    assert_eq!((outcome.end, outcome.model_turns, shown.borrow().len()), (ReferenceRunEnd::SourceChanged, 2, 1));
}

#[test]
fn g084_agent_wire_accepts_one_exact_action_and_refuses_everything_else() {
    assert_eq!(decode_reference_action(r#"{"action":"search","mode":"literal","source":"예산.hwpx","query":"3,200"}"#),
        Some(ReferenceAction::Search { query: "3,200".into(), source: Some("예산.hwpx".into()), question: false }));
    assert_eq!(decode_reference_action(r#" {"action":"search","mode":"question","query":"예산"} "#),
        Some(ReferenceAction::Search { query: "예산".into(), source: None, question: true }));
    assert_eq!(decode_reference_action(r#"{"action":"answer","answer":" 답 ","citations":[2,1]}"#),
        Some(ReferenceAction::Answer { answer: "답".into(), citations: vec![2, 1] }));
    assert_eq!(decode_reference_action(r#"{"action":"no_answer"}"#), Some(ReferenceAction::NoAnswer));
    for refused in [
        r#"{"action":"search","query":"예산"}"#,
        r#"{"action":"search","mode":"fuzzy","query":"예산"}"#,
        r#"{"action":"search","mode":"literal","query":"예산","citations":[1]}"#,
        r#"{"action":"answer","answer":"답"}"#,
        r#"{"action":"answer","answer":"답","citations":[1],"source":"예산.hwpx"}"#,
        r#"{"action":"no_answer","answer":"없음"}"#,
        r#"{"action":"read","path":"C:\\secret.hwpx"}"#,
        r#"{"action":"search","mode":"literal","query":"예산","path":"C:\\a"}"#,
        "검색해 주세요",
    ] {
        assert_eq!(decode_reference_action(refused), None, "{refused}");
    }
    assert_eq!(decode_reference_action(&format!(r#"{{"action":"no_answer","pad":"{}"}}"#, "가".repeat(6_000))), None);
}

fn editions(chat: &mut Chat) -> (TemporaryReferences, [jueony_editor_native::temporary_references::TemporaryReferenceId; 2]) {
    let mut references = TemporaryReferences::new(&mut chat.store).unwrap();
    let mut ids = Vec::new();
    for (name, metadata, body) in EDITIONS {
        let path = chat.directory.join(name);
        std::fs::write(&path, format!("{metadata}\n{body}")).unwrap();
        ids.push(references.attach(&mut chat.store, &path).unwrap());
    }
    (references, [ids[0], ids[1]])
}

const EDITIONS: [(&str, &str, &str); 2] = [
    ("현행.md", "발행일: 2026-11-01 | 버전: 2", "본관 승강기 교체 공사 완료 예정일은 2026-12-08이다."),
    ("구본.md", "발행일: 2026-11-01 | 버전: 1 | 상태: 구본", "본관 승강기 교체 공사 완료 예정일은 2026-12-01이다."),
];

#[test]
fn n033_agent_no_answer_is_decided_locally_before_any_model_turn() {
    let mut chat = chat();
    let (references, ids) = editions(&mut chat);
    let model = ScriptedModel::new(Vec::<Value>::new());
    let shown = RefCell::new(Vec::new());
    let outcome = {
        let mut port = AttachedReferences::new(&mut chat.store, Some(&references));
        port.attach(EDITIONS[0].0, AttachedSource::Native(ids[0])).unwrap();
        port.attach(EDITIONS[1].0, AttachedSource::Native(ids[1])).unwrap();
        run(&mut port, &model, "수장고 소방 공사 최신 완료 예정일", true, &shown)
    };
    assert_eq!(outcome.end, ReferenceRunEnd::NoAnswer);
    assert_eq!((outcome.model_turns, model.turns(), shown.borrow().len()), (0, 0, 0), "nothing left the computer");

    // Word and Excel sources cannot be ranked, so the model is asked and may say there is no answer.
    let path = chat.directory.join("예산.docx");
    std::fs::write(&path, word_fixture::package(word_fixture::XML)).unwrap();
    let word = WordReference::attach(&mut chat.store, &path).unwrap();
    let model = ScriptedModel::new([json!({ "action": "no_answer" })]);
    let mut port = AttachedReferences::new(&mut chat.store, None);
    port.attach("예산.docx", AttachedSource::Word(&word)).unwrap();
    let outcome = run(&mut port, &model, "수장고 소방 공사 최신 완료 예정일", true, &shown);
    assert_eq!((outcome.end, outcome.model_turns), (ReferenceRunEnd::NoAnswer, 1));
}

#[test]
fn n033_agent_question_search_cites_the_current_edition_and_refuses_uncited_answers() {
    let mut chat = chat();
    let (references, ids) = editions(&mut chat);
    let question = "본관 승강기 교체 공사 완료 예정일";
    // The body line of an edition, below its labelled metadata line.
    let line = |source| Evidence {
        source, location: EvidenceLocation::Body { section: 0, paragraph: 1 },
        bytes: 0..EDITIONS[source].2.len(), excerpt: EDITIONS[source].2.to_owned(),
    };
    for (replies, current_only, expected) in [
        (vec![search("question", None, question), answer("12월 8일입니다.", &[1])], true,
            ReferenceRunEnd::Answered { answer: "12월 8일입니다.".into(), citations: vec![line(0)] }),
        // An answer without a citation, or with evidence that was never approved, is refused.
        (vec![search("question", None, question), answer("12월 8일입니다.", &[])], true, ReferenceRunEnd::Uncited),
        (vec![search("question", None, question), answer("12월 8일입니다.", &[1, 3])], true, ReferenceRunEnd::Uncited),
        (vec![answer("12월 8일입니다.", &[1])], true, ReferenceRunEnd::Uncited),
        // The old edition is offered first only when the question asks for it.
        (vec![search("question", None, "본관 승강기 교체 공사 이전 완료 예정일"), answer("이전 예정일은 12월 1일입니다.", &[1])],
            false, ReferenceRunEnd::Answered { answer: "이전 예정일은 12월 1일입니다.".into(), citations: vec![line(1)] }),
    ] {
        let model = ScriptedModel::new(replies);
        let shown = RefCell::new(Vec::new());
        let outcome = {
            let mut port = AttachedReferences::new(&mut chat.store, Some(&references));
            port.attach(EDITIONS[0].0, AttachedSource::Native(ids[0])).unwrap();
            port.attach(EDITIONS[1].0, AttachedSource::Native(ids[1])).unwrap();
            run(&mut port, &model, question, true, &shown)
        };
        assert_eq!(outcome.end, expected);
        if current_only && outcome.searches == 1 {
            // A current-edition question never offers the superseded edition.
            assert!(shown.borrow()[0].iter().all(|evidence| evidence.source == 0), "{:?}", shown.borrow());
        }
    }
}

#[test]
fn g126_agent_word_and_excel_evidence_is_cited_by_paragraph_and_cell() {
    const BUDGET: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
<w:p><w:r><w:t>2026 시설 예산</w:t></w:r></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>항목</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>합계 12,480원</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
</w:body></w:document>"#;
    let mut chat = chat();
    let docx = chat.directory.join("예산.docx");
    let xlsx = chat.directory.join("단가.xlsx");
    std::fs::write(&docx, word_fixture::package(BUDGET)).unwrap();
    std::fs::write(&xlsx, excel_fixture::fixture("worksheets/current.xml", "이전", "12480")).unwrap();
    let word = WordReference::attach(&mut chat.store, &docx).unwrap();
    let book = ExcelReference::attach(&mut chat.store, &xlsx).unwrap();
    let model = ScriptedModel::new([
        search("question", None, "합계 금액"),
        search("literal", Some("예산.docx"), "12,480"),
        search("literal", Some("단가.xlsx"), "12480"),
        answer("두 자료 모두 12,480원입니다.", &[1, 2]),
    ]);
    let shown = RefCell::new(Vec::new());
    let outcome = {
        let mut port = AttachedReferences::new(&mut chat.store, None);
        port.attach("예산.docx", AttachedSource::Word(&word)).unwrap();
        port.attach("단가.xlsx", AttachedSource::Excel(&book)).unwrap();
        run(&mut port, &model, "합계 금액은 얼마인가요?", true, &shown)
    };
    let word_evidence = Evidence {
        source: 0, location: EvidenceLocation::WordParagraph { paragraph: 3 },
        bytes: "합계 ".len().."합계 ".len() + "12,480".len(), excerpt: "12,480".into(),
    };
    let excel_evidence = Evidence {
        source: 1, location: EvidenceLocation::ExcelCell { sheet: "현행".into(), cell: "B1".into() },
        bytes: 0..5, excerpt: "12480".into(),
    };
    assert_eq!(outcome.end, ReferenceRunEnd::Answered {
        answer: "두 자료 모두 12,480원입니다.".into(), citations: vec![word_evidence.clone(), excel_evidence.clone()],
    });
    assert_eq!(*shown.borrow(), [vec![word_evidence], vec![excel_evidence]]);
    assert_eq!(model.data(1)["observation"], json!({ "kind": "refused", "reason": "question_unsupported" }));
    assert_eq!(model.data(3)["evidence"], json!([
        { "id": 1, "source": "예산.docx", "location": { "kind": "word_paragraph", "paragraph": 3 }, "excerpt": "12,480" },
        { "id": 2, "source": "단가.xlsx", "location": { "kind": "excel_cell", "sheet": "현행", "cell": "B1" }, "excerpt": "12480" },
    ]));

    // The user may decline: the run ends and the excerpt is never sent.
    let model = ScriptedModel::new([search("literal", Some("예산.docx"), "12,480"), answer("12,480원", &[1])]);
    let shown = RefCell::new(Vec::new());
    let mut port = AttachedReferences::new(&mut chat.store, None);
    port.attach("예산.docx", AttachedSource::Word(&word)).unwrap();
    let outcome = run(&mut port, &model, "합계 금액은 얼마인가요?", false, &shown);
    assert_eq!((outcome.end, outcome.model_turns, outcome.sent.len(), shown.borrow().len()), (ReferenceRunEnd::Declined, 1, 0, 1));
    assert!(model.payloads.borrow().iter().all(|payload| !payload.contains("12,480")));
}


/// A PDF source behind an injected port: page 3 of one report. The test may change the page.
struct PdfPort {
    page: Rc<RefCell<String>>,
}

impl ReferenceSearchPort for PdfPort {
    type Citation = usize;

    fn sources(&self) -> Vec<String> {
        vec!["보고서.pdf".into()]
    }

    fn find(&mut self, source: usize, query: &str) -> Result<Vec<usize>, ReferenceToolError> {
        assert_eq!(source, 0);
        Ok(self.page.borrow().match_indices(query).map(|(start, _)| start).collect())
    }

    fn ask(&mut self, _: &[usize], _: &str) -> Result<Option<Vec<usize>>, ReferenceToolError> {
        Ok(None)
    }

    fn read(&mut self, start: &usize) -> Result<Evidence, ReferenceToolError> {
        let page = self.page.borrow();
        let bytes = *start..*start + "2026-12-18".len();
        let excerpt = page.get(bytes.clone()).ok_or(ReferenceToolError::SourceChanged)?.to_owned();
        Ok(Evidence { source: 0, location: EvidenceLocation::PdfPage { page: 3 }, bytes, excerpt })
    }
}

#[test]
fn g126_agent_pdf_page_evidence_is_cited_by_page_and_rechecked_through_an_injected_port() {
    let script = || ScriptedModel::new([search("literal", Some("보고서.pdf"), "2026-12-18"), answer("12월 18일입니다.", &[1])]);
    let page = Rc::new(RefCell::new("Completion 2026-12-18".to_owned()));
    let mut port = PdfPort { page: page.clone() };
    let model = script();
    let shown = RefCell::new(Vec::new());
    let outcome = run(&mut port, &model, "완료일", true, &shown);
    let evidence = Evidence {
        source: 0, location: EvidenceLocation::PdfPage { page: 3 }, bytes: 11..21, excerpt: "2026-12-18".into(),
    };
    assert_eq!(outcome.end, ReferenceRunEnd::Answered { answer: "12월 18일입니다.".into(), citations: vec![evidence] });
    assert_eq!(model.data(1)["evidence"][0]["location"], json!({ "kind": "pdf_page", "page": 3 }));

    // The page changes after the user approved the excerpt: the answer is not cited.
    let model = script();
    let outcome = run_reference_question(&mut port, &model, "완료일", ReferenceRunLimits::DEFAULT, |_| {
        page.replace("Completion 2026-12-19".to_owned());
        true
    }, &Cancellation::default(), TIMEOUT);
    assert_eq!((outcome.end, outcome.model_turns), (ReferenceRunEnd::SourceChanged, 2));
}

#[test]
fn g084_agent_strict_tool_replies_decode_with_every_field_present() {
    let schema = reference_tool_parameters();
    assert_eq!(schema["required"], json!(["action", "mode", "source", "query", "answer", "citations"]));
    assert_eq!(schema["additionalProperties"], json!(false));
    // A strict provider sends every field, with null for the ones the action does not use.
    let strict = |fields: Value| {
        let mut full = json!({ "action": null, "mode": null, "source": null, "query": null, "answer": null, "citations": null });
        for (field, value) in fields.as_object().unwrap() {
            full[field] = value.clone();
        }
        full.to_string()
    };
    assert_eq!(decode_reference_action(&strict(json!({ "action": "search", "mode": "literal", "source": "예산.hwpx", "query": "3,200" }))),
        Some(ReferenceAction::Search { query: "3,200".into(), source: Some("예산.hwpx".into()), question: false }));
    assert_eq!(decode_reference_action(&strict(json!({ "action": "answer", "answer": "답", "citations": [1] }))),
        Some(ReferenceAction::Answer { answer: "답".into(), citations: vec![1] }));
    assert_eq!(decode_reference_action(&strict(json!({ "action": "no_answer" }))), Some(ReferenceAction::NoAnswer));
}

#[test]
fn n033_agent_step_run_holds_the_next_turn_until_the_review_is_decided() {
    let mut port = PdfPort { page: Rc::new(RefCell::new("Completion 2026-12-18".to_owned())) };
    let mut run = ReferenceRun::start(&mut port, "완료일", ReferenceRunLimits::DEFAULT).unwrap();
    let first = run.next_turn().unwrap();
    assert!(first.contains("보고서.pdf") && !first.contains("2026-12-18"));
    let search = json!({ "action": "search", "mode": "literal", "source": "보고서.pdf", "query": "2026-12-18" }).to_string();
    let ReferenceStep::Review(shown) = run.receive(&mut port, Ok(search.as_str())) else { panic!("a review") };
    assert_eq!(shown.iter().map(|evidence| evidence.excerpt.as_str()).collect::<Vec<_>>(), ["2026-12-18"]);
    // Nothing found is sent while the user decides.
    assert!(run.sent().is_empty());
    assert_eq!(run.reviewed(true), ReferenceStep::Continue);
    assert_eq!(run.sent(), shown.as_slice());
    let second = run.next_turn().unwrap();
    assert!(second.contains("2026-12-18"));
    assert_eq!(run.model_turns(), 2);
    let answer = json!({ "action": "answer", "answer": "12월 18일입니다.", "citations": [1] }).to_string();
    let ReferenceStep::Finished(outcome) = run.receive(&mut port, Ok(answer.as_str())) else { panic!("an end") };
    assert!(matches!(outcome.end, ReferenceRunEnd::Answered { .. }), "{outcome:?}");
    assert!(run.next_turn().is_err(), "a finished run sends nothing more");
}
