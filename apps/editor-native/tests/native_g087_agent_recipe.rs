#![cfg(windows)]
//! G087: the AI agent proposes one saved workspace recipe with values for its variables, and the
//! editor reruns it only through the recipe review and approval. The model is an injected
//! scripted port, so no network or provider is involved.

use std::{cell::{Cell, RefCell}, collections::VecDeque, path::PathBuf, time::Duration};

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, Jueony, Paragraph, ReplaceText, TextPosition, TextRange, open,
    agent_context::AgentInstruction,
    agent_ports::AgentModelPort,
    agent_recipe::{
        MAX_RECIPES, MAX_VALUE_CHARACTERS, RecipeAgentEnd, RecipeAgentError, RecipeAgentReply, RecipeCatalog,
        ReviewedRecipeRun, UNSUPPORTED, decode_recipe_reply, propose_saved_recipe,
    },
    macro_recipe::{BodyReplacementRecipe, MacroRecipeError},
    macro_store::MacroStore,
    model_runtime::{Cancellation, ModelFailure},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceId, WorkspaceStore},
};
use serde_json::{Value, json};

const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
const SECOND: Paragraph = Paragraph { section: 0, index: 1 };
const FIRST_TEXT: &str = "기획 부서 보고서";
const SECOND_TEXT: &str = "PRIVATE_BODY 기획 부서와 협의 🧩";
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
const TIMEOUT: Duration = Duration::from_secs(5);
const INSTRUCTION: &str = "보고서의 부서 이름을 영업으로 바꿔 주세요.";
const DEPARTMENT: &str = "부서 이름 바꾸기";
const GREETING: &str = "인사말";
const WHO: &str = "이름만";
const OTHER_ONLY: &str = "회계 전용";

struct Fixture {
    editor: Jueony,
    version: DocumentVersion,
    file: PathBuf,
    original: Vec<u8>,
    _scratch: tempfile::TempDir,
}

fn open_fixture(format: DocumentFormat) -> Fixture {
    let scratch = tempfile::tempdir().unwrap();
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let at = TextPosition { paragraph: FIRST, byte: 0 };
    let filled = seed.paste_body(blank, at, at, &format!("{FIRST_TEXT}\n{SECOND_TEXT}")).unwrap().version;
    let file = scratch.path().join(match format {
        DocumentFormat::Hwp => "recipe.hwp",
        DocumentFormat::Hwpx => "recipe.hwpx",
    });
    let original = seed.encode_document(filled, format).unwrap();
    std::fs::write(&file, &original).unwrap();
    let mut editor = open();
    let version = editor.open_file(file.clone()).unwrap();
    Fixture { editor, version, file, original, _scratch: scratch }
}

fn assert_unchanged(fixture: &mut Fixture) {
    assert_eq!(fixture.editor.paragraph(fixture.version, FIRST), Ok(FIRST_TEXT));
    assert_eq!(fixture.editor.paragraph(fixture.version, SECOND), Ok(SECOND_TEXT));
    assert_eq!(fixture.editor.undo(fixture.version), Err(DocumentError::HistoryUnavailable));
    assert_eq!(std::fs::read(&fixture.file).unwrap(), fixture.original);
}

/// Two workspaces with a definition of the same name and different templates.
struct Saved {
    store: MacroStore,
    first: WorkspaceId,
    second: WorkspaceId,
    _scratch: tempfile::TempDir,
}

fn saved() -> Saved {
    let scratch = tempfile::tempdir().unwrap();
    let store = MacroStore::open(scratch.path()).unwrap();
    let mut workspaces = WorkspaceStore::open(scratch.path()).unwrap();
    let mut create = |name: &'static str| match workspaces.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
        WorkspaceChange::WorkspaceCreated(workspace) => workspace,
        _ => panic!("workspace"),
    };
    let (first, second) = (create("합성 보고"), create("합성 회계"));
    store.save(first, DEPARTMENT, "${old} 부서", "${new} 부서").unwrap();
    store.save(first, GREETING, "안녕하세요", "반갑습니다").unwrap();
    store.save(first, WHO, "${who}", "${who}님").unwrap();
    store.save(second, DEPARTMENT, "${old} 팀", "${new} 팀").unwrap();
    store.save(second, OTHER_ONLY, "지출", "집행").unwrap();
    Saved { store, first, second, _scratch: scratch }
}

fn catalog(saved: &Saved) -> RecipeCatalog {
    RecipeCatalog::new(saved.first, &saved.store.list(saved.first).unwrap()).unwrap()
}

fn run(name: &str, variables: Value) -> Result<String, ModelFailure> {
    Ok(json!({ "action": "run_recipe", "name": name, "variables": variables }).to_string())
}

fn department(old: &str, new: &str) -> Result<String, ModelFailure> {
    run(DEPARTMENT, json!({ "old": old, "new": new }))
}

struct ScriptedModel {
    replies: RefCell<VecDeque<Result<String, ModelFailure>>>,
    payloads: RefCell<Vec<String>>,
}

impl ScriptedModel {
    fn new(replies: impl IntoIterator<Item = Result<String, ModelFailure>>) -> Self {
        Self { replies: RefCell::new(replies.into_iter().collect()), payloads: RefCell::default() }
    }

    fn turns(&self) -> usize {
        self.payloads.borrow().len()
    }

    fn unused(&self) -> usize {
        self.replies.borrow().len()
    }
}

impl AgentModelPort for ScriptedModel {
    fn turn(&self, payload: &str, _cancellation: &Cancellation, timeout: Duration) -> Result<String, ModelFailure> {
        assert_eq!(timeout, TIMEOUT);
        self.payloads.borrow_mut().push(payload.to_owned());
        self.replies.borrow_mut().pop_front().expect("the run asked for a turn the script does not have")
    }
}

#[test]
fn g087_agent_proposes_a_saved_recipe_with_variables_and_reruns_it_through_the_recipe_review_in_both_formats() {
    let saved = saved();
    let definitions = saved.store.list(saved.first).unwrap();
    let catalog = RecipeCatalog::new(saved.first, &definitions).unwrap();
    assert_eq!((catalog.workspace(), catalog.recipes().len()), (saved.first, 3));
    let offered = catalog.recipes().iter().find(|recipe| recipe.name == DEPARTMENT).unwrap();
    assert_eq!((offered.needle_template.as_str(), offered.variables.as_slice()), ("${old} 부서", ["old", "new"].map(String::from).as_slice()));
    let instruction = AgentInstruction::new(INSTRUCTION).unwrap();

    for format in FORMATS {
        let mut fixture = open_fixture(format);
        let model = ScriptedModel::new([department("기획", "영업"), department("영업", "총무")]);
        let proposal = propose_saved_recipe(&model, &catalog, &instruction, &Cancellation::default(), TIMEOUT).unwrap();

        // The request is exactly the approved text: this workspace's definitions, no document text.
        {
            let payloads = model.payloads.borrow();
            assert_eq!(payloads[0], catalog.request(&instruction));
            assert!(payloads[0].contains(INSTRUCTION) && payloads[0].contains("${old} 부서") && payloads[0].contains(GREETING));
            assert!(payloads[0].contains(r#"{"action":"unsupported","answer":"#));
            assert!(!payloads[0].contains("${old} 팀") && !payloads[0].contains(OTHER_ONLY));
            assert!(!payloads[0].contains("PRIVATE_BODY") && !payloads[0].contains("recipe.hw"));
        }
        assert_eq!((proposal.workspace(), proposal.name()), (saved.first, DEPARTMENT));
        assert!(proposal.is_current(&definitions));
        let described = proposal.describe();
        assert!(described.contains("변수 old = 기획") && described.contains("변수 new = 영업"), "{described}");

        // The agent's preview is the one a person's run of the same definition makes.
        let person = BodyReplacementRecipe::new("${old} 부서", "${new} 부서").unwrap()
            .preview(&fixture.editor, fixture.version, proposal.variables()).unwrap();
        let agent = proposal.preview(&fixture.editor, fixture.version).unwrap();
        let (person, agent) = (person.review(), agent.review());
        assert_eq!((agent.needle, agent.replacement, agent.matches, agent.replacements),
            (person.needle, person.replacement, person.matches, person.replacements));
        assert_eq!((agent.needle, agent.replacement, agent.matches, agent.replacements), ("기획 부서", "영업 부서", 2, 2));

        // Approve: one reviewed apply.
        let reviews = Cell::new(0);
        let outcome = proposal.run_reviewed(&mut fixture.editor, fixture.version, |name, review| {
            assert_eq!((name, review.needle, review.replacement, review.matches, review.replacements),
                (DEPARTMENT, "기획 부서", "영업 부서", 2, 2));
            reviews.set(reviews.get() + 1);
            true
        }).unwrap();
        let ReviewedRecipeRun::Applied(first) = outcome else { panic!("{outcome:?}") };
        assert_eq!((reviews.get(), first.replaced), (1, 2));
        let sales = (FIRST_TEXT.replace("기획", "영업"), SECOND_TEXT.replace("기획", "영업"));
        assert_eq!(fixture.editor.paragraph(first.version, FIRST), Ok(sales.0.as_str()));
        assert_eq!(fixture.editor.paragraph(first.version, SECOND), Ok(sales.1.as_str()));

        // Rerun: the same saved definition, new values from the next turn, its own review.
        let rerun = propose_saved_recipe(&model, &catalog, &instruction, &Cancellation::default(), TIMEOUT).unwrap();
        let outcome = rerun.run_reviewed(&mut fixture.editor, first.version, |name, review| {
            name == DEPARTMENT && (review.needle, review.replacement, review.matches) == ("영업 부서", "총무 부서", 2)
        }).unwrap();
        let ReviewedRecipeRun::Applied(second) = outcome else { panic!("{outcome:?}") };
        assert_eq!(second.replaced, 2);
        let general = FIRST_TEXT.replace("기획", "총무");
        assert_eq!(fixture.editor.paragraph(second.version, FIRST), Ok(general.as_str()));
        assert_eq!((model.turns(), model.unused()), (2, 0));

        // Each run is one undo unit, and the file on disk was never written.
        let undone = fixture.editor.undo(second.version).unwrap();
        assert_eq!(fixture.editor.paragraph(undone, FIRST), Ok(sales.0.as_str()));
        let undone = fixture.editor.undo(undone).unwrap();
        assert_eq!(fixture.editor.paragraph(undone, FIRST), Ok(FIRST_TEXT));
        assert_eq!(fixture.editor.paragraph(undone, SECOND), Ok(SECOND_TEXT));
        assert_eq!(fixture.editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&fixture.file).unwrap(), fixture.original);
        println!("{format:?}: offered definitions only, person-identical review, two approved runs, two undo units");
    }
}

#[test]
fn g087_agent_refuses_anything_but_an_offered_definition_with_its_own_variables() {
    let saved = saved();
    let catalog = catalog(&saved);
    let instruction = AgentInstruction::new(INSTRUCTION).unwrap();
    let long = "가".repeat(MAX_VALUE_CHARACTERS + 1);
    let reason = "표를 만드는 저장 정의는 없습니다.";
    let cases: Vec<(Result<String, ModelFailure>, RecipeAgentEnd)> = vec![
        // A definition of another workspace, or none at all, is never accepted.
        (run(OTHER_ONLY, json!({})), RecipeAgentEnd::Invalid(RecipeAgentError::UnknownRecipe)),
        (run("없는 정의", json!({})), RecipeAgentEnd::Invalid(RecipeAgentError::UnknownRecipe)),
        (run(DEPARTMENT, json!({ "old": "기획" })), RecipeAgentEnd::Invalid(RecipeAgentError::VariableMismatch)),
        (run(DEPARTMENT, json!({ "old": "기획", "new": "영업", "extra": "값" })), RecipeAgentEnd::Invalid(RecipeAgentError::VariableMismatch)),
        (run(GREETING, json!({ "old": "기획" })), RecipeAgentEnd::Invalid(RecipeAgentError::VariableMismatch)),
        (department("기획", "줄\n바꿈"), RecipeAgentEnd::Invalid(RecipeAgentError::InvalidText)),
        (department("기획", &long), RecipeAgentEnd::Invalid(RecipeAgentError::InvalidText)),
        (run(WHO, json!({ "who": "" })), RecipeAgentEnd::Invalid(RecipeAgentError::Recipe(MacroRecipeError::EmptyNeedle))),
        (Ok("부서 이름을 바꿨습니다.".into()), RecipeAgentEnd::Invalid(RecipeAgentError::Malformed)),
        // G018: a foreign command or an explicit refusal ends as a refusal, never a success.
        (Ok(json!({ "action": "delete_definition", "name": DEPARTMENT }).to_string()), RecipeAgentEnd::Unsupported(None)),
        (Ok(json!({ "action": "unsupported", "answer": reason }).to_string()), RecipeAgentEnd::Unsupported(Some(reason.into()))),
        (Err(ModelFailure::TimedOut), RecipeAgentEnd::Model(ModelFailure::TimedOut)),
        (Err(ModelFailure::Cancelled), RecipeAgentEnd::Cancelled),
    ];
    for (index, (reply, expected)) in cases.into_iter().enumerate() {
        let mut fixture = open_fixture(FORMATS[index % 2]);
        let model = ScriptedModel::new([reply]);
        let end = propose_saved_recipe(&model, &catalog, &instruction, &Cancellation::default(), TIMEOUT).unwrap_err();
        assert_eq!(end, expected, "case {index}");
        assert_eq!((model.turns(), model.unused()), (1, 0), "case {index}");
        let status = end.describe();
        assert!(status.contains("바꾸지 않았습니다") || status.contains("바뀌지 않았습니다"), "case {index}: {status}");
        assert_unchanged(&mut fixture);
    }
    assert_eq!(RecipeAgentEnd::Unsupported(Some(reason.into())).describe(), format!("{UNSUPPORTED} 모델이 밝힌 이유: {reason}"));

    // A stop before the request sends nothing.
    let stopped = Cancellation::default();
    stopped.cancel();
    let model = ScriptedModel::new([department("기획", "영업")]);
    assert_eq!(propose_saved_recipe(&model, &catalog, &instruction, &stopped, TIMEOUT).unwrap_err(), RecipeAgentEnd::Cancelled);
    assert_eq!(model.turns(), 0);
}

#[test]
fn g087_agent_proposal_changes_nothing_when_declined_unmatched_stale_or_its_definition_changed_in_both_formats() {
    let saved = saved();
    let catalog = catalog(&saved);
    let accept = |reply: Result<String, ModelFailure>| catalog.accept(&reply.unwrap()).unwrap();
    for format in FORMATS {
        let mut fixture = open_fixture(format);
        let declined = accept(department("기획", "영업"));
        assert_eq!(declined.run_reviewed(&mut fixture.editor, fixture.version, |_, _| false), Ok(ReviewedRecipeRun::Declined));
        for unmatched in [department("없는", "영업"), run(GREETING, json!({}))] {
            let unmatched = accept(unmatched);
            assert_eq!(unmatched.run_reviewed(&mut fixture.editor, fixture.version, |_, _| panic!("nothing to review")),
                Ok(ReviewedRecipeRun::NothingToReplace));
        }
        assert_unchanged(&mut fixture);

        // An approval reviewed on an older revision meets the same refusal a person's run meets.
        let reviewed = accept(department("기획", "영업")).preview(&fixture.editor, fixture.version).unwrap();
        let moved = fixture.editor.replace_text(ReplaceText {
            version: fixture.version, range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: "앞 ",
        }).unwrap();
        assert_eq!(reviewed.approve().apply(&mut fixture.editor, moved).unwrap_err(), MacroRecipeError::StaleRevision);
        let moved_text = format!("앞 {FIRST_TEXT}");
        assert_eq!(fixture.editor.paragraph(moved, FIRST), Ok(moved_text.as_str()));
        assert_eq!(fixture.editor.paragraph(moved, SECOND), Ok(SECOND_TEXT));
        assert_eq!(std::fs::read(&fixture.file).unwrap(), fixture.original);
    }

    // The chosen definition must still be saved, unchanged, in the workspace it came from.
    let proposal = accept(department("기획", "영업"));
    let current = saved.store.list(saved.first).unwrap();
    assert!(proposal.is_current(&current));
    assert!(!proposal.is_current(&saved.store.list(saved.second).unwrap()));
    let selected = current.iter().find(|definition| definition.name() == DEPARTMENT).unwrap();
    assert!(saved.store.remove(saved.first, selected).unwrap());
    assert!(!proposal.is_current(&saved.store.list(saved.first).unwrap()));
    saved.store.save(saved.first, DEPARTMENT, "${old} 부서", "${new} 본부").unwrap();
    assert!(!proposal.is_current(&saved.store.list(saved.first).unwrap()));
}

#[test]
fn g087_agent_catalog_offers_only_valid_definitions_of_one_workspace_within_its_limit() {
    let saved = saved();
    let second = saved.store.list(saved.second).unwrap();
    assert_eq!(RecipeCatalog::new(saved.first, &second), Err(RecipeAgentError::NoRecipes));
    assert_eq!(RecipeCatalog::new(saved.first, &[]), Err(RecipeAgentError::NoRecipes));
    let other = RecipeCatalog::new(saved.second, &second).unwrap();
    let offered = other.recipes().iter().find(|recipe| recipe.name == DEPARTMENT).unwrap();
    assert_eq!(offered.needle_template, "${old} 팀");

    for index in 0..MAX_RECIPES {
        saved.store.save(saved.second, &format!("추가 정의 {index:02}"), &format!("찾기 {index}"), "바꾸기").unwrap();
    }
    let crowded = saved.store.list(saved.second).unwrap();
    assert!(crowded.len() > MAX_RECIPES);
    assert_eq!(RecipeCatalog::new(saved.second, &crowded), Err(RecipeAgentError::TooManyRecipes));

    let recipe = BodyReplacementRecipe::new("${b}와 ${a}", "${a}·${c}·${b}").unwrap();
    assert_eq!(recipe.variable_names(), ["b", "a", "c"]);
    assert!(BodyReplacementRecipe::new("고정", "문구").unwrap().variable_names().is_empty());
}

#[test]
fn g087_agent_wire_reads_only_the_two_recipe_steps() {
    let name = DEPARTMENT.to_owned();
    assert_eq!(decode_recipe_reply(&json!({ "action": "run_recipe", "name": DEPARTMENT, "variables": { "old": "기획", "new": "영업" } }).to_string()),
        Ok(RecipeAgentReply::Run { name: name.clone(), variables: [("new", "영업"), ("old", "기획")].map(|(k, v)| (k.to_owned(), v.to_owned())).into() }));
    // The strict-tool null form and an omitted variables object both mean no variables.
    assert_eq!(decode_recipe_reply(&json!({ "action": "run_recipe", "name": DEPARTMENT, "variables": null, "answer": null }).to_string()),
        Ok(RecipeAgentReply::Run { name: name.clone(), variables: Default::default() }));
    assert_eq!(decode_recipe_reply(&json!({ "action": "run_recipe", "name": DEPARTMENT }).to_string()),
        Ok(RecipeAgentReply::Run { name, variables: Default::default() }));
    assert_eq!(decode_recipe_reply(r#"{"action":"unsupported","answer":"  "}"#), Ok(RecipeAgentReply::Unsupported { reason: None }));
    for (reply, expected) in [
        ("부서를 바꿨습니다.".to_owned(), RecipeAgentError::Malformed),
        (r#"[{"action":"run_recipe","name":"가"}]"#.to_owned(), RecipeAgentError::Malformed),
        (r#"{"action":"run_recipe","name":"가","variables":{"old":1}}"#.to_owned(), RecipeAgentError::Malformed),
        (r#"{"action":"run_recipe","name":"가","rows":1}"#.to_owned(), RecipeAgentError::Malformed),
        (r#"{"action":"insert_table","rows":1}"#.to_owned(), RecipeAgentError::UnknownAction),
        (r#"{"action":"run_recipe"}"#.to_owned(), RecipeAgentError::FieldMismatch),
        (r#"{"action":"run_recipe","name":"가","answer":"했습니다"}"#.to_owned(), RecipeAgentError::FieldMismatch),
        (r#"{"action":"unsupported","name":"가"}"#.to_owned(), RecipeAgentError::FieldMismatch),
        (r#"{"action":"run_recipe","name":""}"#.to_owned(), RecipeAgentError::InvalidText),
        (r#"{"action":"run_recipe","name":"가\u0007"}"#.to_owned(), RecipeAgentError::InvalidText),
        (json!({ "action": "unsupported", "answer": "가".repeat(600) }).to_string(), RecipeAgentError::InvalidText),
        (json!({ "action": "unsupported", "answer": "가".repeat(6_000) }).to_string(), RecipeAgentError::TooLarge),
    ] {
        assert_eq!(decode_recipe_reply(&reply), Err(expected), "{reply}");
    }
}

#[test]
fn g087_agent_wire_refuses_every_reply_that_is_not_one_json_object() {
    // serde would fill the reply struct from a positional array; only an object is a reply.
    for reply in [
        r#"["run_recipe","부서 이름 바꾸기",{"old":"기획","new":"영업"},null]"#,
        r#"["unsupported",null,null,"이유"]"#,
        r#"["run_recipe"]"#,
        r#""run_recipe""#,
        "7",
        "null",
        "true",
    ] {
        assert_eq!(decode_recipe_reply(reply), Err(RecipeAgentError::Malformed), "{reply}");
    }
    // Through the catalog an array is an invalid reply: never run, and never read as a refusal.
    let saved = saved();
    let catalog = catalog(&saved);
    let array = json!(["run_recipe", DEPARTMENT, { "old": "기획", "new": "영업" }, null]).to_string();
    assert_eq!(catalog.accept(&array).unwrap_err(), RecipeAgentEnd::Invalid(RecipeAgentError::Malformed));
    // The same fields as one object are a proposal.
    let proposal = catalog.accept(&department("기획", "영업").unwrap()).unwrap();
    assert_eq!(proposal.name(), DEPARTMENT);
}
