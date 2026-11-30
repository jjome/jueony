use super::*;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::file_dialog::modal_test::{DOCUMENT_OPEN_REQUEST, FORM_SAVE_REQUEST};
use crate::profile_directory::MACRO_TEST_PROFILE;
use jueony_editor_native::{
    Paragraph,
    business_template::{BusinessTemplateStore, SYNTHETIC_FORM_NOTICE, save_synthetic_official_letter},
    workspaces::WorkspaceCommand,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GW_OWNER, GetDlgItem, GetWindow, GetWindowTextLengthW, GetWindowTextW, IDCANCEL, IDOK, IDYES,
    KillTimer, LB_SETCURSEL, LBN_SELCHANGE, PostQuitMessage, SendDlgItemMessageW, SendMessageW, SetDlgItemTextW,
    SetTimer,
};
use windows::core::{PCWSTR, w};

const VALUES: u16 = 592;
const REVIEW_BEFORE: u16 = 108;
const REVIEW_AFTER: u16 = 109;
const SINGLE_LINE: u16 = 610;

/// One thing done to a modal found by its title.
enum Act {
    Select(u16, usize),
    Set(u16, String),
    Capture(u16),
    Click(usize),
}

struct Steps {
    steps: VecDeque<(Vec<u16>, Vec<Act>)>,
    deadline: Instant,
}

thread_local! {
    static STEPS: RefCell<Option<Steps>> = const { RefCell::new(None) };
    static CAPTURED: RefCell<Vec<(String, u16, String)>> = const { RefCell::new(Vec::new()) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn read_control(dialog: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(dialog), id.into()) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut units = vec![0; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut units) }.max(0) as usize;
    String::from_utf16_lossy(&units[..read])
}

unsafe extern "system" fn drive(owner: HWND, _: u32, _: usize, _: u32) {
    let next = STEPS.with_borrow_mut(|state| {
        let state = state.as_mut()?;
        let (title, _) = state.steps.front()?;
        let dialog = unsafe { FindWindowExW(None, None, w!("#32770"), PCWSTR(title.as_ptr())) }.ok()
            .filter(|dialog| unsafe { GetWindow(*dialog, GW_OWNER) }.ok() == Some(owner));
        match dialog {
            Some(dialog) => state.steps.pop_front().map(|(title, acts)| (dialog, title, acts)),
            None => {
                if Instant::now() > state.deadline {
                    unsafe { PostQuitMessage(1) };
                }
                None
            }
        }
    });
    let Some((dialog, title, acts)) = next else { return };
    let title = String::from_utf16_lossy(&title[..title.len() - 1]);
    for act in acts {
        match act {
            Act::Select(list, row) => unsafe {
                let selected = SendDlgItemMessageW(dialog, list.into(), LB_SETCURSEL, WPARAM(row), LPARAM(0));
                assert_eq!(selected.0, row as isize, "{title}");
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(usize::from(list) | (LBN_SELCHANGE as usize) << 16)), Some(LPARAM(0)));
            },
            Act::Set(id, text) => unsafe { SetDlgItemTextW(dialog, id.into(), PCWSTR(wide(&text).as_ptr())).unwrap() },
            Act::Capture(id) => {
                let text = read_control(dialog, id);
                CAPTURED.with_borrow_mut(|captured| captured.push((title.clone(), id, text)));
            }
            Act::Click(command) => unsafe {
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command)), Some(LPARAM(0)));
            },
        }
    }
}

/// Opens the template catalog from the real menu and answers each modal in order.
fn run(window: &Window, steps: Vec<(&str, Vec<Act>)>, open: Option<PathBuf>, save: Option<PathBuf>) -> Vec<(String, u16, String)> {
    drive_steps(window, steps, open, save, || unsafe {
        SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::BusinessTemplates as usize)), Some(LPARAM(0)));
    })
}

/// Answers each modal in order while `invoke` runs, then checks every expected modal appeared.
fn drive_steps(
    window: &Window, steps: Vec<(&str, Vec<Act>)>, open: Option<PathBuf>, save: Option<PathBuf>, invoke: impl FnOnce(),
) -> Vec<(String, u16, String)> {
    STEPS.set(Some(Steps {
        steps: steps.into_iter().map(|(title, acts)| (wide(title), acts)).collect(),
        deadline: Instant::now() + Duration::from_secs(15),
    }));
    CAPTURED.set(Vec::new());
    DOCUMENT_OPEN_REQUEST.set(open);
    FORM_SAVE_REQUEST.set(save.map(|path| (path, false)));
    let timer = unsafe { SetTimer(Some(window.hwnd), 7, 20, Some(drive)) };
    assert_ne!(timer, 0);
    invoke();
    unsafe {
        let _ = KillTimer(Some(window.hwnd), timer);
    }
    let remaining: Vec<_> = STEPS.take().unwrap().steps.into_iter()
        .map(|(title, _)| String::from_utf16_lossy(&title[..title.len() - 1])).collect();
    assert!(remaining.is_empty(), "unconsumed template dialogs {remaining:?}, notice {:?}",
        window.state.preview.borrow().notice());
    assert!(DOCUMENT_OPEN_REQUEST.take().is_none(), "open picker invocation");
    assert!(FORM_SAVE_REQUEST.take().is_none(), "save picker invocation");
    CAPTURED.take()
}

fn captured(entries: &[(String, u16, String)], title: &str, id: u16) -> String {
    entries.iter().find(|(seen, control, _)| seen == title && *control == id)
        .map(|(_, _, text)| text.clone()).unwrap_or_else(|| panic!("no capture of {id} in {title}"))
}

const FACTS: &str = "기관명=합성 기관\r\n부서=기록팀\r\n담당자=담당자 갑\r\n연락처=000-0000-0000";

fn values(department: &str) -> String {
    format!(
        "기관명=합성 기관\r\n수신=수신 부서장\r\n제목=연습 협조 요청\r\n요청 내용=합성 자료를 검토해 주시기 바랍니다.\r\n붙임=검토 자료 1부\r\n부서={department}\r\n담당자=담당자 갑\r\n연락처=000-0000-0000\r\n문서번호=기록팀-0001\r\n시행일=2026. 12. 1."
    )
}

fn filled(department: &str) -> [String; 9] {
    [
        SYNTHETIC_FORM_NOTICE.to_owned(),
        "합성 기관".to_owned(),
        "수신: 수신 부서장".to_owned(),
        "제목: 연습 협조 요청".to_owned(),
        "합성 자료를 검토해 주시기 바랍니다.".to_owned(),
        "붙임: 검토 자료 1부".to_owned(),
        format!("담당: {department} 담당자 갑 (000-0000-0000)"),
        "시행: 기록팀-0001 · 2026. 12. 1.".to_owned(),
        format!("발신: 합성 기관 {department}"),
    ]
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_business_template_registers_prefills_reviews_and_saves_both_formats() {
    on_test_desktop("BusinessTemplates", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspace_directory = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspace_directory).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "합성 기관 양식 업무" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let window = Window::create().unwrap();
        window.state.enable_document_tabs(window.hwnd).unwrap();
        assert!(window.state.preview.borrow_mut().insert_character('별'));
        let tab = window.state.active_document_tab();
        let active = window.state.preview.borrow().document_version();
        let assert_active = || {
            assert_eq!(window.state.active_document_tab(), tab);
            let preview = window.state.preview.borrow();
            assert_eq!(preview.document_version(), active);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, "별");
            assert!(preview.has_unsaved_changes());
        };
        let templates = || {
            let directory = ProfileDirectory::for_current_user(ProfileArea::BusinessTemplates).unwrap().ensure().unwrap();
            BusinessTemplateStore::open(&directory).unwrap().list(workspace).unwrap()
        };
        let (ok, cancel, yes) = (IDOK.0 as usize, IDCANCEL.0 as usize, IDYES.0 as usize);
        let catalog = dialog::CATALOG_TITLE;
        let review = crate::model_dialog::BUSINESS_TEMPLATE_REVIEW_TITLE;
        let select = || Act::Select(dialog::TEMPLATES, 0);

        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let source = scratch.path().join(format!("letter.{extension}"));
            let name = format!("연습 공문 {extension}");
            let label_steps = |name: &str| vec![
                ("업무 템플릿 이름", vec![Act::Set(SINGLE_LINE, name.to_owned()), Act::Click(ok)]),
                ("업무 템플릿 기관", vec![Act::Set(SINGLE_LINE, "합성 기관".to_owned()), Act::Click(ok)]),
                ("업무 템플릿 문서 종류", vec![Act::Click(ok)]),
                ("업무 템플릿 등록 확인", vec![Act::Click(yes)]),
                (catalog, vec![Act::Capture(dialog::STATUS), Act::Click(cancel)]),
            ];
            // HWP registers an existing practice file; HWPX writes a new one from the catalog.
            let registered = if format == DocumentFormat::Hwp {
                save_synthetic_official_letter(source.clone()).unwrap();
                let mut steps = vec![(catalog, vec![Act::Click(dialog::REGISTER as usize)])];
                steps.extend(label_steps(&name));
                run(&window, steps, Some(source.clone()), None)
            } else {
                let mut steps = vec![(catalog, vec![Act::Click(dialog::SAMPLE as usize)])];
                steps.extend(label_steps(&name));
                run(&window, steps, None, Some(source.clone()))
            };
            assert!(captured(&registered, catalog, dialog::STATUS).contains("등록했습니다"));
            let original = std::fs::read(&source).unwrap();
            let listed = templates();
            assert_eq!(listed.len(), 1);
            assert_eq!((listed[0].name(), listed[0].agency(), listed[0].kind().label()), (name.as_str(), "합성 기관", "공문"));
            assert_eq!(listed[0].fields().len(), 10);
            assert_active();

            let defaults = run(&window, vec![
                (catalog, vec![select(), Act::Click(dialog::DEFAULTS as usize)]),
                (dialog::DEFAULTS_TITLE, vec![Act::Capture(dialog::LINES), Act::Set(dialog::LINES, FACTS.to_owned()), Act::Click(ok)]),
                (catalog, vec![Act::Capture(dialog::STATUS), Act::Click(cancel)]),
            ], None, None);
            let shown = captured(&defaults, dialog::DEFAULTS_TITLE, dialog::LINES);
            assert!(shown.contains("기관명=") && shown.contains("제목=") && !shown.contains("요청 내용"));
            assert!(captured(&defaults, catalog, dialog::STATUS).contains("기본값 4개"));
            assert_eq!(templates()[0].defaults().len(), 4);

            // Saved agency facts prefill the form, and the reviewed copy opens in its own tab.
            let target = scratch.path().join(format!("filled.{extension}"));
            let filled_steps = run(&window, vec![
                (catalog, vec![select(), Act::Click(dialog::FILL as usize)]),
                ("기관 양식 항목 입력", vec![Act::Capture(VALUES), Act::Set(VALUES, values("기록팀")), Act::Click(ok)]),
                (review, vec![Act::Capture(REVIEW_BEFORE), Act::Capture(REVIEW_AFTER), Act::Click(ok)]),
            ], None, Some(target.clone()));
            let prefilled = captured(&filled_steps, "기관 양식 항목 입력", VALUES);
            assert!(prefilled.split("\r\n").any(|line| line == "기관명=합성 기관"), "{prefilled}");
            assert!(prefilled.split("\r\n").any(|line| line == "제목="), "{prefilled}");
            let summary = captured(&filled_steps, review, REVIEW_BEFORE);
            assert!(summary.contains(&format!("업무 템플릿: {name}")) && summary.contains("· 통과: 항목 10개 입력"), "{summary}");
            assert!(summary.contains("부서 · 일반 · 기본값 · 기록팀"), "{summary}");
            assert_eq!(captured(&filled_steps, review, REVIEW_AFTER), filled("기록팀").join("\r\n"));
            assert_eq!(window.state.preview.borrow().file_path(), Some(target.as_path()));
            assert!(window.state.preview.borrow().notice().is_some_and(|notice| notice.contains("결과 지문")));
            let mut reader = jueony_editor_native::open();
            let saved = reader.open_file(target.clone()).unwrap();
            for (index, row) in filled("기록팀").iter().enumerate() {
                assert_eq!(reader.paragraph(saved, Paragraph { section: 0, index }).unwrap(), row);
            }
            assert_eq!(std::fs::read(&source).unwrap(), original);
            window.state.close_active_tab(window.hwnd);
            assert_active();

            // A changed agency fact is offered for keeping after the copy is saved.
            let moved = scratch.path().join(format!("moved.{extension}"));
            let offered = run(&window, vec![
                (catalog, vec![select(), Act::Click(dialog::FILL as usize)]),
                ("기관 양식 항목 입력", vec![Act::Set(VALUES, values("총무팀")), Act::Click(ok)]),
                (review, vec![Act::Capture(REVIEW_BEFORE), Act::Click(ok)]),
                ("기관 기본값 저장 확인", vec![Act::Click(yes)]),
                (dialog::DEFAULTS_TITLE, vec![Act::Capture(dialog::LINES), Act::Click(ok)]),
            ], None, Some(moved.clone()));
            assert!(captured(&offered, review, REVIEW_BEFORE).contains("부서 · 일반 · 기본값 수정 · 총무팀"));
            let candidates = captured(&offered, dialog::DEFAULTS_TITLE, dialog::LINES);
            assert!(candidates.contains("부서=총무팀") && candidates.contains("기관명=합성 기관"), "{candidates}");
            assert_eq!(templates()[0].defaults().get("부서").map(String::as_str), Some("총무팀"));
            assert!(window.state.preview.borrow().notice().is_some_and(|notice| notice.contains("기관 기본값을 저장했습니다")));
            reader.open_file(moved).unwrap();
            window.state.close_active_tab(window.hwnd);
            assert_active();

            // Cancelling the review writes nothing and returns to the catalog.
            let declined = scratch.path().join(format!("declined.{extension}"));
            run(&window, vec![
                (catalog, vec![select(), Act::Click(dialog::FILL as usize)]),
                ("기관 양식 항목 입력", vec![Act::Set(VALUES, values("총무팀")), Act::Click(ok)]),
                (review, vec![Act::Click(cancel)]),
                (catalog, vec![Act::Click(cancel)]),
            ], None, None);
            assert!(!declined.exists());
            assert_active();

            // The same bytes in another file are not the registered form until it is linked again.
            let retired = scratch.path().join(format!("retired.{extension}"));
            std::fs::rename(&source, &retired).unwrap();
            std::fs::copy(&retired, &source).unwrap();
            let stale = run(&window, vec![
                (catalog, vec![select(), Act::Capture(dialog::STATUS), Act::Click(dialog::FILL as usize), Act::Click(cancel)]),
            ], None, None);
            assert!(captured(&stale, catalog, dialog::STATUS).contains("양식 다시 연결"));
            assert!(templates()[0].open_form().is_err());
            let relinked = run(&window, vec![
                (catalog, vec![select(), Act::Click(dialog::RELINK as usize)]),
                ("업무 템플릿 양식 연결 확인", vec![Act::Click(yes)]),
                (catalog, vec![Act::Capture(dialog::STATUS), Act::Click(cancel)]),
            ], Some(source.clone()), None);
            assert!(captured(&relinked, catalog, dialog::STATUS).contains("다시 연결했습니다"));
            let current = templates();
            assert!(current[0].open_form().is_ok());
            assert_eq!(current[0].defaults().len(), 4);
            assert_active();

            // Removing the template keeps every form file.
            let removed = run(&window, vec![
                (catalog, vec![select(), Act::Click(dialog::REMOVE as usize)]),
                ("업무 템플릿 삭제 확인", vec![Act::Click(yes)]),
                (catalog, vec![Act::Capture(dialog::STATUS), Act::Click(cancel)]),
            ], None, None);
            assert!(captured(&removed, catalog, dialog::STATUS).contains("삭제했습니다"));
            assert!(templates().is_empty());
            assert_eq!(std::fs::read(&source).unwrap(), original);
            assert!(retired.exists());
            assert_active();
        }
        MACRO_TEST_PROFILE.set(None);
    });
}

/// A workspace with one registered practice letter whose agency facts are already saved.
struct RegisteredLetter {
    scratch: tempfile::TempDir,
    source: PathBuf,
    original: Vec<u8>,
}

impl RegisteredLetter {
    fn new(extension: &str) -> Self {
        use jueony_editor_native::business_template::{BusinessTemplateKind, InspectedForm, TemplateLabel};
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let directory = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&directory).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "합성 기관 양식 업무" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let source = scratch.path().join(format!("letter.{extension}"));
        save_synthetic_official_letter(source.clone()).unwrap();
        let original = std::fs::read(&source).unwrap();
        let store = BusinessTemplateStore::open(
            &ProfileDirectory::for_current_user(ProfileArea::BusinessTemplates).unwrap().ensure().unwrap(),
        ).unwrap();
        let label = TemplateLabel {
            name: format!("연습 공문 {extension}"), agency: "합성 기관".to_owned(), kind: BusinessTemplateKind::OfficialLetter,
        };
        let registered = store.register(workspace, &label, &InspectedForm::open(source.clone()).unwrap()).unwrap();
        let facts = registered.parse_default_lines(FACTS).unwrap();
        store.save_defaults(&registered, &facts).unwrap();
        Self { scratch, source, original }
    }
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_business_template_fills_into_an_untitled_tab_in_both_formats() {
    on_test_desktop("BusinessTemplateTab", |_| {
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let letter = RegisteredLetter::new(extension);
            let window = Window::create().unwrap();
            window.state.enable_document_tabs(window.hwnd).unwrap();
            assert!(window.state.preview.borrow_mut().insert_character('별'));
            let tab = window.state.active_document_tab();
            let active = window.state.preview.borrow().document_version();
            let assert_active = || {
                assert_eq!(window.state.active_document_tab(), tab);
                assert_eq!(window.state.preview.borrow().document_version(), active);
                assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().text, "별");
            };
            let (ok, cancel) = (IDOK.0 as usize, IDCANCEL.0 as usize);
            let (catalog, review) = (dialog::CATALOG_TITLE, crate::model_dialog::BUSINESS_TEMPLATE_REVIEW_TITLE);
            let open_tab = |answer: usize| {
                let mut steps = vec![
                    (catalog, vec![Act::Select(dialog::TEMPLATES, 0), Act::Click(dialog::FILL_IN_TAB as usize)]),
                    ("기관 양식 항목 입력", vec![Act::Set(VALUES, values("기록팀")), Act::Click(ok)]),
                    (review, vec![Act::Capture(REVIEW_BEFORE), Act::Capture(REVIEW_AFTER), Act::Click(answer)]),
                ];
                if answer == cancel {
                    steps.push((catalog, vec![Act::Click(cancel)]));
                }
                run(&window, steps, None, None)
            };

            // Cancelling the review opens nothing.
            open_tab(cancel);
            assert_active();

            let reviewed = open_tab(ok);
            assert!(captured(&reviewed, review, REVIEW_BEFORE).contains("결과 지문"));
            assert_eq!(captured(&reviewed, review, REVIEW_AFTER), filled("기록팀").join("\r\n"));
            assert_ne!(window.state.active_document_tab(), tab);
            {
                let preview = window.state.preview.borrow();
                assert!(preview.notice().is_some_and(|notice| notice.contains("새 탭에 열었습니다") && notice.contains("결과 지문")));
                assert!(preview.file_path().is_none());
                assert_eq!(preview.preferred_format(), format);
                assert_eq!(preview.paragraph_snapshot().unwrap().text, SYNTHETIC_FORM_NOTICE);
            }
            // The untitled copy holds the reviewed text; saving it is the user's ordinary first save.
            let copy = letter.scratch.path().join(format!("tab-copy.{extension}"));
            window.state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let mut reader = jueony_editor_native::open();
            let saved = reader.open_file(copy).unwrap();
            for (index, row) in filled("기록팀").iter().enumerate() {
                assert_eq!(reader.paragraph(saved, Paragraph { section: 0, index }).unwrap(), row);
            }
            window.state.close_active_tab(window.hwnd);
            assert_active();
            assert_eq!(std::fs::read(&letter.source).unwrap(), letter.original);
            MACRO_TEST_PROFILE.set(None);
        }
    });
}

#[cfg(feature = "model-loopback-tests")]
#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_business_template_suggests_a_blank_narrative_field_through_the_local_review() {
    use crate::model_job::{LOCAL_OFFLINE_ONLY, LOCAL_OFFLINE_REPLY};
    use serde_json::{Value, json};
    use std::sync::mpsc;

    const MEMO: &str = "합성 메모: 검토 자료 준비 완료";
    const SUGGESTION: &str = "준비한 합성 자료를 검토해 주시기 바랍니다.";
    on_test_desktop("BusinessTemplateSuggestion", |_| {
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let letter = RegisteredLetter::new(extension);
            let window = Window::create().unwrap();
            window.state.enable_document_tabs(window.hwnd).unwrap();
            assert!(window.state.preview.borrow_mut().insert_character('별'));
            let tab = window.state.active_document_tab();
            let active = window.state.preview.borrow().document_version();
            let ok = IDOK.0 as usize;
            let target = letter.scratch.path().join(format!("suggested.{extension}"));
            let blank_narrative = values("기록팀").replace("요청 내용=합성 자료를 검토해 주시기 바랍니다.", "요청 내용=");

            LOCAL_OFFLINE_ONLY.set(true);
            let (sent, observed) = mpsc::channel();
            LOCAL_OFFLINE_REPLY.set(Some(Box::new(move |payload| {
                sent.send(payload).unwrap();
                let fields = json!([{ "name": "요청 내용", "value": SUGGESTION }]);
                json!({"choices":[{"message":{"role":"assistant","content":json!({"fields":fields}).to_string()},
                    "finish_reason":"stop"}]}).to_string().into_bytes()
            })));
            let captures = drive_steps(&window, vec![
                (dialog::CATALOG_TITLE, vec![Act::Select(dialog::TEMPLATES, 0), Act::Click(dialog::FILL as usize)]),
                ("기관 양식 항목 입력", vec![
                    Act::Capture(VALUES), Act::Set(VALUES, blank_narrative), Act::Click(usize::from(crate::macro_dialog::SUGGEST_FORM)),
                ]),
                ("서술형 작성 메모", vec![Act::Set(SINGLE_LINE, MEMO.to_owned()), Act::Click(ok)]),
                ("OpenAI 호환 로컬 모델", vec![
                    Act::Set(111, "3210".to_owned()), Act::Set(100, "synthetic-form-suggestion".to_owned()), Act::Click(ok),
                ]),
                ("빈 서술형 문구 로컬 전송 확인", vec![Act::Capture(105), Act::Capture(106), Act::Capture(107), Act::Click(ok)]),
                ("기관 양식 항목 확인", vec![Act::Capture(REVIEW_AFTER), Act::Click(ok)]),
            ], None, Some(target.clone()), || {
                unsafe {
                    SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::BusinessTemplates as usize)), Some(LPARAM(0)));
                }
                // The catalog closed with the request pending; the answer continues in the ordinary review.
                assert!(window.state.pending_form_suggestions.borrow().is_some());
                let deadline = Instant::now() + Duration::from_secs(5);
                let worker = loop {
                    let worker = window.state.model_session.test_worker().unwrap();
                    if worker.finished { break worker.id; }
                    assert!(Instant::now() < deadline);
                    std::thread::yield_now();
                };
                unsafe {
                    let _ = SendMessageW(window.hwnd, WM_TIMER, Some(WPARAM(worker)), None);
                }
            });
            LOCAL_OFFLINE_ONLY.set(false);

            let prefilled = captured(&captures, "기관 양식 항목 입력", VALUES);
            assert!(prefilled.split("\r\n").any(|line| line == "기관명=합성 기관"), "{prefilled}");
            assert_eq!(captured(&captures, "빈 서술형 문구 로컬 전송 확인", 105), "synthetic-form-suggestion");
            assert_eq!(captured(&captures, "빈 서술형 문구 로컬 전송 확인", 107), "http://127.0.0.1:3210/v1/chat/completions");
            let prompt = captured(&captures, "빈 서술형 문구 로컬 전송 확인", 106).replace("\r\n", "\n");
            let reviewed: Value = serde_json::from_str(prompt.split_once("\n\n").unwrap().1).unwrap();
            assert_eq!(reviewed, json!({"names": ["요청 내용"], "memo": MEMO}));
            for outside in ["합성 기관", "수신 부서장", "{{", "연습 공문"] {
                assert!(!prompt.contains(outside), "{outside} must stay local");
            }
            let wire: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
            assert_eq!(wire["model"], json!("synthetic-form-suggestion"));
            assert_eq!(wire["messages"][0]["content"], json!(prompt));
            assert!(LOCAL_OFFLINE_REPLY.take().is_none());

            let mut expected = filled("기록팀");
            expected[4] = SUGGESTION.to_owned();
            assert_eq!(captured(&captures, "기관 양식 항목 확인", REVIEW_AFTER), expected.join("\r\n"));
            assert!(window.state.pending_form_suggestions.borrow().is_none());
            assert!(!window.state.model_session.has_request());
            assert_eq!(window.state.preview.borrow().file_path(), Some(target.as_path()));
            assert_eq!(window.state.preview.borrow().preferred_format(), format);
            let mut reader = jueony_editor_native::open();
            let saved = reader.open_file(target).unwrap();
            for (index, row) in expected.iter().enumerate() {
                assert_eq!(reader.paragraph(saved, Paragraph { section: 0, index }).unwrap(), row);
            }
            window.state.close_active_tab(window.hwnd);
            assert_eq!(window.state.active_document_tab(), tab);
            assert_eq!(window.state.preview.borrow().document_version(), active);
            assert_eq!(std::fs::read(&letter.source).unwrap(), letter.original);
            MACRO_TEST_PROFILE.set(None);
        }
    });
}
