#![cfg(windows)]
//! N040 Agent: the model fills the `{{항목}}` markers of an open synthetic institution form in the
//! body, a direct table with a merged cell or a two-paragraph cell, and the direct header and
//! footers. The reply is staged on a reopened copy, approved once and committed as one Undo
//! step. The opt-in public corpus case separately exercises registration and an unchanged
//! workspace copy of two official documents, including manual entry in a real application cell.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener},
    num::NonZeroU16,
    path::Path,
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

use jueony_editor_native::{
    CellParagraph, DocumentError, DocumentFormat, DocumentVersion, HeaderFooterKind, HeaderFooterPages, Jueony, Paragraph,
    ReplaceHeaderFooterText, ReplaceText, TextPosition, TextRange, open,
    agent_ports::{ApprovedModel, LoopbackTurnPort, StrictTurnPort},
    business_form::agent::{FORM_TOOL, FormAgentError, FormAgentTarget, FormFacts, FormPlace},
    model_runtime::{
        ApiKey, Cancellation, GenerationRequest, ModelFailure, ModelReferenceData, ModelSelection, NetworkConsent,
        StrictTool, StrictToolPort,
    },
};
use serde_json::{Value, json};

const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
const FACTS: &str = "부서: 합성 협력과\r\n안내: 다음 주 월요일 회의";
const DEPARTMENT: &str = "합성 협력과";
const NOTICE: &str = "다음 주 월요일 회의";
const TIMEOUT: Duration = Duration::from_secs(7);
const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const ANCHOR: Paragraph = Paragraph { section: 0, index: 1 };

/// A strict tool port injected in place of a provider: it records each call and replies from a script.
#[derive(Default)]
struct ScriptedStrictPort {
    calls: Mutex<Vec<(String, String, Value)>>,
    replies: Mutex<Vec<Result<String, ModelFailure>>>,
}

impl StrictToolPort for ScriptedStrictPort {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
        _: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        assert!(references.is_none());
        assert!(request.consent.is_some_and(|consent| consent.permits(request.selection)));
        assert!(!cancellation.is_cancelled() && timeout == TIMEOUT);
        self.calls.lock().unwrap().push((request.prompt.to_owned(), tool.name.to_owned(), tool.parameters));
        self.replies.lock().unwrap().remove(0)
    }

    /// The script stands in for a tool-capable model, whichever model the test approved.
    fn supports_strict_tool(&self, _selection: &ModelSelection) -> bool {
        true
    }
}

fn strict_port(target: &FormAgentTarget, replies: Vec<Result<String, ModelFailure>>)
    -> (StrictTurnPort<Arc<ScriptedStrictPort>>, Arc<ScriptedStrictPort>)
{
    let model = ModelSelection::openai("synthetic-form-model".into()).unwrap();
    let key = Some(Arc::new(ApiKey::new("synthetic-key".into()).unwrap()));
    let approved = Arc::new(ApprovedModel::new(model.clone(), NetworkConsent::from_user_approval(&model), key).unwrap());
    let provider = Arc::new(ScriptedStrictPort { replies: Mutex::new(replies), ..Default::default() });
    (StrictTurnPort::new(Arc::clone(&provider), approved, target.tool()), provider)
}

fn reply() -> String {
    json!({ "부서": DEPARTMENT, "안내": NOTICE }).to_string()
}

fn filled(text: &str) -> String {
    text.replace("{{부서}}", DEPARTMENT).replace("{{본문:안내}}", NOTICE)
}

fn wrap_format(format: DocumentFormat) -> rhwp_wrap::DocumentFormat {
    match format {
        DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
        DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
    }
}

/// A plain body form: two short markers of one field and one narrative marker.
fn body_form(format: DocumentFormat) -> Vec<u8> {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let start = TextPosition { paragraph: BODY, byte: 0 };
    let text = "수신 {{부서}}\n제목 합성 회의 안내\n안내 {{본문:안내}} · 담당 {{부서}}";
    let version = editor.paste_body(blank, start, start, text).unwrap().version;
    editor.encode_document(version, format).unwrap()
}

fn body_texts(editor: &Jueony, version: DocumentVersion) -> Vec<String> {
    (0..3).map(|index| editor.paragraph(version, Paragraph { index, ..BODY }).unwrap().to_owned()).collect()
}

/// A body marker and a 2×2 table whose first row is one merged cell holding two markers.
fn merged_table_form(format: DocumentFormat) -> Vec<u8> {
    use rhwp_wrap::{BodyParagraph, CellParagraph as WrapCell, CellTextRange as WrapCellRange, DocumentEdit, NewDocument,
        TextPosition as WrapPosition, TextRange as WrapRange};
    let body = BodyParagraph { section: 0, paragraph: 0 };
    let text = "본문 {{부서}}";
    let mut document = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText { range: WrapRange { paragraph: body, bytes: 0..0 }, replacement: text }).unwrap();
    document.apply(DocumentEdit::InsertTable { at: WrapPosition { paragraph: body, byte: text.len() }, rows: 2, columns: 2 }).unwrap();
    let table = document.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 1 }).unwrap()[0];
    for (row, column, value) in [(0, 0, "담당 {{부서}} · {{본문:안내}}"), (1, 0, "회신 {{부서}}"), (1, 1, "표 원문 보존")] {
        let paragraph = WrapCell { table, row, column, paragraph: 0 };
        document.replace_cell_text(WrapCellRange { paragraph, bytes: 0..0 }, value).unwrap();
    }
    document.merge_table_cells(table, (0, 0), (0, 1)).unwrap();
    document.encode(wrap_format(format)).unwrap()
}

fn merged_table_texts(editor: &Jueony, version: DocumentVersion) -> Vec<String> {
    let table = editor.tables(version, ANCHOR).unwrap()[0];
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    vec![
        editor.paragraph(version, BODY).unwrap().to_owned(),
        editor.merged_primary_paragraph(version, cell(0, 0)).unwrap().to_owned(),
        editor.cell_paragraph(version, cell(1, 0)).unwrap().to_owned(),
        editor.cell_paragraph(version, cell(1, 1)).unwrap().to_owned(),
    ]
}

/// A body marker and a 2×2 table whose second cell has two paragraphs: kept text, then one
/// narrative marker. The second paragraph is written into the HWPX package, then re-encoded.
fn two_paragraph_form(format: DocumentFormat) -> Vec<u8> {
    use rhwp_wrap::{BodyParagraph, CellParagraph as WrapCell, CellTextRange as WrapCellRange, DocumentEdit, NewDocument,
        TextPosition as WrapPosition, TextRange as WrapRange};
    use std::io::Cursor;
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
    let body = BodyParagraph { section: 0, paragraph: 0 };
    let text = "수신 {{부서}}";
    let marker = "검토 {{본문:안내}}";
    let mut document = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText { range: WrapRange { paragraph: body, bytes: 0..0 }, replacement: text }).unwrap();
    document.apply(DocumentEdit::InsertTable { at: WrapPosition { paragraph: body, byte: text.len() }, rows: 2, columns: 2 }).unwrap();
    let table = document.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 1 }).unwrap()[0];
    for (row, column, value) in [(0, 0, "담당 {{부서}}"), (0, 1, marker), (1, 0, "회신 {{부서}}"), (1, 1, "확인란 보존")] {
        let paragraph = WrapCell { table, row, column, paragraph: 0 };
        document.replace_cell_text(WrapCellRange { paragraph, bytes: 0..0 }, value).unwrap();
    }
    let seed = document.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(seed)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    let mut updated = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        output.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        if entry.name() != "Contents/section0.xml" {
            std::io::copy(&mut entry, &mut output).unwrap();
            continue;
        }
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        assert_eq!(xml.matches(marker).count(), 1);
        let start = xml.find(marker).unwrap();
        xml.replace_range(start..start + marker.len(), "앞 문단 보존");
        let paragraph_end = start + xml[start..].find("</hp:p>").unwrap() + "</hp:p>".len();
        assert!(xml[paragraph_end..].starts_with("</hp:subList>"));
        xml.insert_str(paragraph_end, &format!(
            r#"<hp:p id="949" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>{marker}</hp:t></hp:run></hp:p>"#,
        ));
        output.write_all(xml.as_bytes()).unwrap();
        updated = true;
    }
    assert!(updated);
    let bytes = output.finish().unwrap().into_inner();
    rhwp_wrap::open_document(&bytes).unwrap().encode(wrap_format(format)).unwrap()
}

fn two_paragraph_texts(editor: &Jueony, version: DocumentVersion) -> Vec<String> {
    let table = editor.tables(version, ANCHOR).unwrap()[0];
    let cell = |row, column, paragraph| CellParagraph { table, row, column, paragraph };
    let mut texts = vec![editor.paragraph(version, BODY).unwrap().to_owned()];
    for (row, column, paragraph) in [(0, 0, 0), (0, 1, 0), (0, 1, 1), (1, 0, 0), (1, 1, 0)] {
        texts.push(editor.cell_paragraph(version, cell(row, column, paragraph)).unwrap().to_owned());
    }
    texts
}

/// A body marker below the story anchor, a header with two markers, an odd footer with one and
/// an even footer without any.
fn story_form(format: DocumentFormat) -> Vec<u8> {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let split = editor.split_paragraph(blank, TextPosition { paragraph: BODY, byte: 0 }).unwrap();
    let paragraph = split.caret.paragraph;
    let version = editor.replace_text(ReplaceText {
        version: split.version, range: TextRange { paragraph, bytes: 0..0 }, replacement: "본문 {{부서}}",
    }).unwrap();
    let mut version = version;
    for (kind, pages, text) in [
        (HeaderFooterKind::Header, HeaderFooterPages::All, "수신 {{부서}} · 안내 {{본문:안내}}"),
        (HeaderFooterKind::Footer, HeaderFooterPages::Odd, "발신 {{부서}}"),
        (HeaderFooterKind::Footer, HeaderFooterPages::Even, "짝수 쪽 원문"),
    ] {
        let created = editor.create_header_footer(version, 0, kind, pages).unwrap();
        version = editor.replace_header_footer_text(ReplaceHeaderFooterText {
            version: created.version, address: created.address, bytes: 0..0, replacement: text,
        }).unwrap();
    }
    editor.encode_document(version, format).unwrap()
}

fn story_texts(editor: &Jueony, version: DocumentVersion) -> Vec<String> {
    let mut texts = vec![editor.paragraph(version, ANCHOR).unwrap().to_owned()];
    for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
        let address = editor.direct_page_header_footer(version, 0, kind).unwrap().unwrap();
        texts.push(editor.header_footer_text(version, address).unwrap().to_owned());
    }
    texts
}

/// A fixture, its texts, and how many body, table cell and header/footer paragraphs it fills.
type Fixture = (&'static str, fn(DocumentFormat) -> Vec<u8>, fn(&Jueony, DocumentVersion) -> Vec<String>, [usize; 3]);

const FIXTURES: [Fixture; 4] = [
    ("body", body_form, body_texts, [2, 0, 0]),
    ("merged", merged_table_form, merged_table_texts, [1, 2, 0]),
    ("two-paragraph", two_paragraph_form, two_paragraph_texts, [1, 3, 0]),
    ("stories", story_form, story_texts, [1, 0, 2]),
];

#[test]
fn n040_agent_tool_payload_and_reply_keep_to_the_form_fields() {
    let mut editor = open();
    let version = editor.open_document(&body_form(DocumentFormat::Hwpx)).unwrap();
    let target = FormAgentTarget::capture(&editor, version, DocumentFormat::Hwpx).unwrap();
    assert_eq!(target.version(), version);
    assert_eq!(target.fields().collect::<Vec<_>>(), [("부서", false), ("안내", true)]);

    // One required string per field and nothing else.
    let tool = target.tool();
    assert_eq!(tool.name, FORM_TOOL);
    assert_eq!(tool.parameters, json!({
        "type": "object", "properties": { "부서": { "type": "string" }, "안내": { "type": "string" } },
        "required": ["부서", "안내"], "additionalProperties": false,
    }));

    // The payload carries the field names, their kinds and the reviewed facts, never the form text.
    let facts = FormFacts::new(FACTS).unwrap();
    assert_eq!(facts.text(), "부서: 합성 협력과\n안내: 다음 주 월요일 회의");
    let payload = target.payload(&facts);
    let (instruction, input) = payload.split_once("\n\n").unwrap();
    assert!(instruction.contains(FORM_TOOL) && !instruction.contains('\n'));
    assert_eq!(serde_json::from_str::<Value>(input).unwrap(), json!({
        "fields": [{ "name": "부서", "kind": "단답" }, { "name": "안내", "kind": "서술" }], "facts": facts.text(),
    }));
    for private in ["수신", "합성 회의 안내", "담당", "{{"] {
        assert!(!input.contains(private), "{private}");
    }
    let long = "가".repeat(2001);
    for refused in ["", "  ", "\u{7}사실", long.as_str()] {
        assert_eq!(FormFacts::new(refused), Err(FormAgentError::InvalidFacts), "{refused:?}");
    }

    // Only one object naming exactly the fields, each one plain line, is accepted.
    let values = target.parse(&reply()).unwrap();
    assert_eq!(values.get("부서").map(String::as_str), Some(DEPARTMENT));
    assert_eq!(values.get("안내").map(String::as_str), Some(NOTICE));
    let with = |name: &str, value: Value| {
        let mut object = json!({ "부서": DEPARTMENT, "안내": NOTICE });
        object[name] = value;
        object.to_string()
    };
    for (reply, error) in [
        (json!([DEPARTMENT, NOTICE]).to_string(), FormAgentError::InvalidReply),
        (json!({ "부서": DEPARTMENT }).to_string(), FormAgentError::InvalidReply),
        (with("날짜", json!("2026. 12. 2.")), FormAgentError::InvalidReply),
        (with("부서", json!(3)), FormAgentError::InvalidReply),
        ("부서=합성 협력과".to_owned(), FormAgentError::InvalidReply),
        (with("부서", json!("")), FormAgentError::InvalidField("부서".into())),
        (with("부서", json!(" 앞 공백")), FormAgentError::InvalidField("부서".into())),
        (with("안내", json!("줄\n바꿈")), FormAgentError::InvalidField("안내".into())),
        (with("안내", json!("{{부서}} 다시")), FormAgentError::InvalidField("안내".into())),
        (with("안내", json!("숨은\u{202e}문자")), FormAgentError::InvalidField("안내".into())),
        (with("부서", json!("가".repeat(181))), FormAgentError::InvalidField("부서".into())),
        (" ".repeat(16 * 1024 + 1), FormAgentError::InvalidReply),
    ] {
        assert_eq!(target.parse(&reply), Err(error), "{reply}");
    }

    // A document without markers has no form to fill.
    let blank = editor.create_document().unwrap();
    assert!(matches!(FormAgentTarget::capture(&editor, blank, DocumentFormat::Hwpx), Err(FormAgentError::Form(_))));
}

#[test]
fn n040_agent_fills_body_table_merged_two_paragraph_and_story_forms_through_one_undo_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    let facts = FormFacts::new(FACTS).unwrap();
    for (name, fixture, texts, places) in FIXTURES {
        for (format, extension) in FORMATS {
            let what = format!("{name} {extension}");
            let bytes = fixture(format);
            let source = scratch.path().join(format!("{name}.{extension}"));
            std::fs::write(&source, &bytes).unwrap();
            let mut editor = open();
            let version = editor.open_file(source.clone()).unwrap();
            let original = texts(&editor, version);
            let expected: Vec<String> = original.iter().map(|text| filled(text)).collect();
            assert_ne!(original, expected, "{what}");

            // One strict tool turn with this form's own tool.
            let target = FormAgentTarget::capture(&editor, version, format).unwrap_or_else(|error| panic!("{what}: {error}"));
            assert_eq!(target.fields().map(|(name, _)| name).collect::<Vec<_>>(), ["부서", "안내"], "{what}");
            let (port, provider) = strict_port(&target, vec![Ok(reply())]);
            let values = target.fill(&port, &facts, &Cancellation::default(), TIMEOUT).unwrap();
            let calls = provider.calls.lock().unwrap().clone();
            assert_eq!(calls.len(), 1, "{what}");
            assert_eq!((calls[0].0.as_str(), calls[0].1.as_str()), (target.payload(&facts).as_str(), FORM_TOOL), "{what}");
            assert_eq!(calls[0].2, target.tool().parameters, "{what}");

            // Staged on a reopened copy: one change per filled paragraph; the live document is untouched.
            let review = target.stage(&editor, &values).unwrap_or_else(|error| panic!("{what}: {error}"));
            assert_eq!(review.version(), version);
            let count = |place| review.changes().iter().filter(|change| change.place == place).count();
            assert_eq!([count(FormPlace::Body), count(FormPlace::TableCell), count(FormPlace::HeaderFooter)], places,
                "{what}: {:?}", review.changes());
            assert!(review.changes().iter().all(|change| change.before != change.after && change.after == filled(&change.before)),
                "{what}: {:?}", review.changes());
            let (before, after) = review.text();
            assert!(before.contains("{{부서}}") && !after.contains("{{") && after.contains(DEPARTMENT), "{what}");
            assert_eq!(texts(&editor, version), original, "{what}: staging changed the document");
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{what}");

            // Approved once: one revision, every marker filled, nothing written to the file.
            let applied = review.approve().apply(&mut editor, version).unwrap_or_else(|error| panic!("{what}: {error}"));
            assert_eq!(applied.revision, version.revision + 1, "{what}: one edit");
            assert_eq!(texts(&editor, applied), expected, "{what}");
            assert!(matches!(FormAgentTarget::capture(&editor, applied, format), Err(FormAgentError::Form(_))), "{what}: markers left");
            assert_eq!(std::fs::read(&source).unwrap(), bytes, "{what}: the source file was written");

            // The saved copy keeps the fill.
            let copy = scratch.path().join(format!("{name}-filled.{extension}"));
            editor.save_new_file(applied, copy.clone()).unwrap();
            let mut reader = open();
            let saved = reader.open_file(copy).unwrap();
            assert_eq!(texts(&reader, saved), expected, "{what}: saved copy");

            // One Undo restores every marker; there is no second step.
            let undone = editor.undo(applied).unwrap();
            assert_eq!(texts(&editor, undone), original, "{what}: undo");
            assert!(FormAgentTarget::capture(&editor, undone, format).is_ok(), "{what}: markers back");
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable), "{what}");
            println!("{what}: filled, saved and undone once");
        }
    }
}

#[test]
fn n040_agent_refuses_failed_turns_stale_reviews_and_locks_and_keeps_the_original_in_both_formats() {
    use jueony_editor_native::workspaces::{
        FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore,
    };
    let scratch = tempfile::tempdir().unwrap();
    let facts = FormFacts::new(FACTS).unwrap();
    for (format, extension) in FORMATS {
        let bytes = body_form(format);
        let source = scratch.path().join(format!("refused.{extension}"));
        std::fs::write(&source, &bytes).unwrap();
        let mut editor = open();
        let version = editor.open_file(source.clone()).unwrap();
        let original = body_texts(&editor, version);
        let target = FormAgentTarget::capture(&editor, version, format).unwrap();

        // A failed turn and a reply that misses a field return nothing to stage.
        let (port, _) = strict_port(&target, vec![
            Err(ModelFailure::InvalidResponse), Ok(json!({ "부서": DEPARTMENT }).to_string()),
        ]);
        let cancellation = Cancellation::default();
        assert_eq!(target.fill(&port, &facts, &cancellation, TIMEOUT), Err(FormAgentError::Model(ModelFailure::InvalidResponse)));
        assert_eq!(target.fill(&port, &facts, &cancellation, TIMEOUT), Err(FormAgentError::InvalidReply));
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{extension}");

        // A review of an earlier revision is refused once the document changes, before anything is written.
        let values = target.parse(&reply()).unwrap();
        let stale = target.stage(&editor, &values).unwrap();
        let stale_at_review = target.stage(&editor, &values).unwrap();
        let edited = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: Paragraph { index: 1, ..BODY }, bytes: 0..0 }, replacement: "변경 ",
        }).unwrap();
        assert_eq!(stale.approve().apply(&mut editor, edited), Err(FormAgentError::ChangedContext), "{extension}");
        assert_eq!(target.stage(&editor, &values).err(), Some(FormAgentError::ChangedContext), "{extension}");
        // The earlier revision's policy check fails as stale: that is a changed document, never a lock.
        assert_eq!(stale_at_review.approve().apply(&mut editor, version), Err(FormAgentError::ChangedContext), "{extension}");
        let earlier = FormAgentTarget::capture(&editor, version, format).err();
        assert_eq!(earlier, Some(FormAgentError::ChangedContext), "{extension}");
        let shown = earlier.unwrap().to_string();
        assert!(shown.contains("바뀌어") && !shown.contains("잠금"), "{extension}: {shown}");
        let changed = body_texts(&editor, edited);
        assert_eq!(changed[1], format!("변경 {}", original[1]), "{extension}");

        // A protected workspace file is refused when the form is read and when the fill is committed.
        let profile = scratch.path().join(format!("profile-{extension}"));
        std::fs::create_dir(&profile).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "양식 잠금" }).unwrap() else { panic!() };
        store.set_work_root(workspace, Some(scratch.path())).unwrap();
        let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
        let policy = WorkspaceMutations::for_workspace(root, &profile, workspace).unwrap();
        let relative = FolderRelativePath::parse(Path::new(source.file_name().unwrap())).unwrap();
        editor.bind_workspace_edit_policy(edited, Some(profile.clone()), source.clone());
        let current = FormAgentTarget::capture(&editor, edited, format).unwrap();
        let locked = current.stage(&editor, &values).unwrap().approve();
        policy.protect_file(&relative, true).unwrap();
        assert_eq!(FormAgentTarget::capture(&editor, edited, format).err(), Some(FormAgentError::Locked), "{extension}");
        assert_eq!(locked.apply(&mut editor, edited), Err(FormAgentError::Locked), "{extension}");
        policy.protect_file(&relative, false).unwrap();

        // Every refusal left the document at the manual edit and the file as it was.
        assert_eq!(body_texts(&editor, edited), changed, "{extension}");
        let before_edit = editor.undo(edited).unwrap();
        assert_eq!(body_texts(&editor, before_edit), original, "{extension}");
        assert_eq!(editor.undo(before_edit), Err(DocumentError::HistoryUnavailable), "{extension}");
        assert_eq!(std::fs::read(&source).unwrap(), bytes, "{extension}");
    }
}

/// One OpenAI-compatible chat completion server on 127.0.0.1. It answers a single request with
/// `content` and hands back the request body.
fn local_model(content: &str) -> (NonZeroU16, mpsc::Receiver<Vec<u8>>, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = NonZeroU16::new(listener.local_addr().unwrap().port()).unwrap();
    let response = json!({
        "choices": [{ "index": 0, "message": { "role": "assistant", "content": content }, "finish_reason": "stop" }],
    }).to_string();
    let (sent, received) = mpsc::channel();
    let server = std::thread::spawn(move || {
        let (mut stream, peer) = listener.accept().unwrap();
        assert!(peer.ip().is_loopback());
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert_eq!(line, "POST /v1/chat/completions HTTP/1.1\r\n");
        let mut length = 0;
        loop {
            line.clear();
            assert_ne!(reader.read_line(&mut line).unwrap(), 0, "EOF in request headers");
            if line == "\r\n" {
                break;
            }
            let (name, value) = line.split_once(':').unwrap();
            assert!(!name.eq_ignore_ascii_case("authorization"), "a local model gets no credentials");
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap();
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",
            response.len()).unwrap();
        sent.send(body).unwrap();
    });
    (port, received, server)
}

#[test]
#[ignore = "requires Windows loopback access"]
fn n040_agent_local_loopback_model_fills_the_form_over_127_0_0_1_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    let facts = FormFacts::new(FACTS).unwrap();
    for (format, extension) in FORMATS {
        let bytes = merged_table_form(format);
        let source = scratch.path().join(format!("local.{extension}"));
        std::fs::write(&source, &bytes).unwrap();
        let mut editor = open();
        let version = editor.open_file(source.clone()).unwrap();
        let original = merged_table_texts(&editor, version);
        let target = FormAgentTarget::capture(&editor, version, format).unwrap();

        // The local model answers the same JSON object in text; it receives no key.
        let (port, request, server) = local_model(&reply());
        let selection = ModelSelection::openai_compatible_loopback("synthetic-local".into(), port).unwrap();
        let approved = ApprovedModel::new(selection.clone(), NetworkConsent::from_user_approval(&selection), None).unwrap();
        let local = LoopbackTurnPort::new(Arc::new(approved)).unwrap();
        let values = target.fill(&local, &facts, &Cancellation::default(), TIMEOUT).unwrap();
        let body: Value = serde_json::from_slice(&request.recv_timeout(Duration::from_secs(10)).unwrap()).unwrap();
        server.join().unwrap();
        assert_eq!(body["model"], "synthetic-local");
        assert_eq!(body["messages"][0]["content"], target.payload(&facts));
        assert!(!body.to_string().contains("표 원문 보존"), "{extension}: form text was sent");

        let applied = target.stage(&editor, &values).unwrap().approve().apply(&mut editor, version).unwrap();
        assert_eq!(merged_table_texts(&editor, applied), original.iter().map(|text| filled(text)).collect::<Vec<_>>());
        let undone = editor.undo(applied).unwrap();
        assert_eq!(merged_table_texts(&editor, undone), original);
        assert_eq!(std::fs::read(&source).unwrap(), bytes);
    }
}

/// The two application forms have the same one-row sequence: name, blank, area, value.
/// Match that sequence in document order; the package's paragraph indices are not editor IDs.
fn official_application_area_cells(editor: &Jueony, version: DocumentVersion) -> [CellParagraph; 2] {
    let mut matches = Vec::new();
    for index in 0.. {
        let anchor = Paragraph { section: 0, index };
        let Ok(tables) = editor.tables(version, anchor) else { break };
        for table in tables {
            let cell = |column| CellParagraph { table, row: 0, column, paragraph: 0 };
            let text = |column| editor.cell_paragraph(version, cell(column));
            if text(0).is_ok_and(|name| name.split_whitespace().eq(["성", "명"]) || name.trim() == "성명")
                && text(1) == Ok("") && text(2).is_ok_and(|label| label.trim() == "지원분야") {
                matches.push(cell(3));
            }
        }
    }
    matches.try_into().expect("the public document contains two matching application tables")
}

/// Save the first application in the workspace, then undo the single edit and save again.
/// Reopen each saved version as a separate editor document and check the adjacent application.
fn manually_fill_public_application(editor: &mut Jueony, version: DocumentVersion, path: &Path) {
    use jueony_editor_native::{CellTextRange, ReplaceCellText};
    const VALUE: &str = "자료관리 검수";
    let [first, second] = official_application_area_cells(editor, version);
    assert!(editor.cell_paragraph(version, first) == Ok("") && editor.cell_paragraph(version, second) == Ok(""));
    let filled = editor.replace_cell_text(ReplaceCellText {
        version, range: CellTextRange { paragraph: first, bytes: 0..0 }, replacement: VALUE,
    }).expect("edit the first blank application area in the workspace copy").version;
    let saved = editor.save_document(filled).expect("save the manually edited public HWPX copy");
    assert_eq!(saved.format, DocumentFormat::Hwpx);
    assert_eq!(saved.path.canonicalize().unwrap(), path.canonicalize().unwrap());
    let verify_saved = |expected: &str| {
        let mut reopened = open();
        let saved = reopened.open_file(path.to_owned()).unwrap();
        let [first, second] = official_application_area_cells(&reopened, saved);
        assert!(reopened.cell_paragraph(saved, first) == Ok(expected));
        assert!(reopened.cell_paragraph(saved, second) == Ok(""));
    };
    verify_saved(VALUE);
    let undone = editor.undo(filled).expect("undo the single manual entry");
    assert!(editor.cell_paragraph(undone, first) == Ok(""));
    editor.save_document(undone).expect("save the restored blank application");
    verify_saved("");
}

/// The registered-form viewer and the workspace import command both accept unmodified originals.
/// Keep the public corpus outside Git. Only names, lengths and SHA-256 fingerprints are pinned.
#[test]
#[ignore = "requires the two official files in JUEONY_N040_PUBLIC_DOCUMENTS"]
fn n040_registered_public_institution_forms_copy_and_reopen_without_changing_originals() {
    use std::{fs, path::PathBuf};
    use jueony_editor_native::{
        business_form::BusinessFormTemplate,
        macro_store::MacroStore,
        workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceStore},
    };
    use sha2::{Digest, Sha256};

    let public = PathBuf::from(std::env::var_os("JUEONY_N040_PUBLIC_DOCUMENTS")
        .expect("set JUEONY_N040_PUBLIC_DOCUMENTS to the verified public document directory"));
    let cases = [
        ("mcst-bid-2026.hwp", DocumentFormat::Hwp, 141_312,
            "c61a13b249183a675d38d5badfa3af610edcf99a403622440fc81b7f52b348f2"),
        ("acrc-recruit-2026.hwpx", DocumentFormat::Hwpx, 2_301_667,
            "2defe5692d27170d89e4b679974414216ab942fd358b4317d3937c1aa1254ec9"),
    ];
    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    let definitions = scratch.path().join("macros");
    let work = scratch.path().join("work");
    for dir in [&profile, &definitions, &work] { fs::create_dir(dir).unwrap(); }
    let mut store = WorkspaceStore::open(&profile).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "공개 양식 검토" }).unwrap();
    let workspace = store.state().active_workspace().unwrap();
    store.set_work_root(workspace, Some(&work)).unwrap();
    let destination = FolderRelativePath::root();
    let identity = store.resolve_work_root_directory(workspace, &destination).unwrap().identity().unwrap();
    let revision = store.state().revision();

    for (name, format, size, expected_sha) in cases {
        let source = public.join(name);
        let original = fs::read(&source).unwrap();
        assert_eq!(original.len(), size, "{name}");
        assert_eq!(format!("{:x}", Sha256::digest(&original)), expected_sha, "{name}");
        let template = BusinessFormTemplate::open(source.clone()).unwrap();
        assert_eq!(template.format(), format);
        let reviewed = template.local_binding().unwrap();
        let macros = MacroStore::open(&definitions).unwrap();
        let chosen = macros.save(workspace, name, "합성 입력", "${term}").unwrap();
        macros.set_local_template(workspace, &chosen, Some((&template, &reviewed))).unwrap();
        let reopened_macros = MacroStore::open(&definitions).unwrap();
        let stored = reopened_macros.list(workspace).unwrap().into_iter().find(|d| d.name() == name).unwrap();
        let bound = stored.local_template().unwrap();
        assert_eq!(bound, &reviewed);
        let registered = BusinessFormTemplate::open_registered(bound).unwrap();
        assert!(registered.registered_view_bytes(bound).unwrap() == original.as_slice(), "{name}");

        let copy = store.import_work_document_copy(workspace, revision, &destination, identity, bound.path()).unwrap();
        let target = work.join(copy.as_path());
        assert!(target.canonicalize().unwrap() != source.canonicalize().unwrap());
        let mut editor = open();
        let version = editor.open_file(target.clone()).unwrap();
        let layout = editor.page_layout(version, 0..1).unwrap();
        assert!(layout.total_pages > 0 && !layout.pages.is_empty(), "{name}");
        assert_eq!(format!("{:x}", Sha256::digest(fs::read(&target).unwrap())), expected_sha);
        if format == DocumentFormat::Hwpx {
            manually_fill_public_application(&mut editor, version, &target);
        }
        let unchanged = BusinessFormTemplate::open_registered(bound).unwrap();
        assert!(unchanged.registered_view_bytes(bound).unwrap() == original.as_slice(), "{name}");
    }
}
