use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use super::super::super::window_institution_policy_test::set_institutional_policy_fixture;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

const TOOL: &str = "insert_simple_table_row";
const PROMPT: &str = "로컬에서 지정한 빈 행 삽입을 제안하세요.";

#[test]
fn native_openai_a035_simple_row_menu() {
    window_tabs_test::on_worker_desktop("native_openai_a035_simple_row_menu", || run_row_menu(None, false));
}

#[test]
fn native_openai_n007_first_body_row_menu_hwpx() {
    window_tabs_test::on_worker_desktop("native_openai_n007_first_body_row_menu_hwpx", || run_row_menu(Some(DocumentFormat::Hwpx), false));
}

#[test]
fn native_openai_n007_first_body_row_menu_hwp() {
    window_tabs_test::on_worker_desktop("native_openai_n007_first_body_row_menu_hwp", || run_row_menu(Some(DocumentFormat::Hwp), false));
}

#[test]
fn native_openai_n007_delete_first_body_row_hwpx() {
    window_tabs_test::on_worker_desktop("native_openai_n007_delete_first_body_row_hwpx", || run_row_menu(Some(DocumentFormat::Hwpx), true));
}

#[test]
fn native_openai_n007_delete_first_body_row_hwp() {
    window_tabs_test::on_worker_desktop("native_openai_n007_delete_first_body_row_hwp", || run_row_menu(Some(DocumentFormat::Hwp), true));
}

fn run_row_menu(repeated_format: Option<DocumentFormat>, deleting: bool) {
    run_row_menu_with_merge(repeated_format, deleting, false);
}

#[test]
fn native_openai_n007_vertical_merge_row_hwp() {
    window_tabs_test::on_worker_desktop("native_openai_n007_vertical_merge_row_hwp", || {
        run_row_menu_with_merge(Some(DocumentFormat::Hwp), false, true);
    });
}

#[test]
fn native_openai_n007_vertical_merge_row_hwpx() {
    window_tabs_test::on_worker_desktop("native_openai_n007_vertical_merge_row_hwpx", || {
        run_row_menu_with_merge(Some(DocumentFormat::Hwpx), false, true);
    });
}

#[test]
fn native_openai_n007_vertical_reverse_binary() {
    window_tabs_test::on_worker_desktop("native_openai_n007_vertical_reverse_binary", || {
        run_row_menu_with_merge(Some(DocumentFormat::Hwp), true, true);
    });
}

#[test]
fn native_openai_n007_vertical_reverse_xml() {
    window_tabs_test::on_worker_desktop("native_openai_n007_vertical_reverse_xml", || {
        run_row_menu_with_merge(Some(DocumentFormat::Hwpx), true, true);
    });
}

fn run_row_menu_with_merge(repeated_format: Option<DocumentFormat>, deleting: bool, vertical: bool) {
    run_row_menu_case(repeated_format, deleting, vertical, false);
}

#[test]
fn native_openai_n007_first_title_binary() {
    window_tabs_test::on_worker_desktop("native_openai_n007_first_title_binary", || {
        run_row_menu_case(Some(DocumentFormat::Hwp), true, false, true);
    });
}

#[test]
fn native_openai_n007_first_title_xml() {
    window_tabs_test::on_worker_desktop("native_openai_n007_first_title_xml", || {
        run_row_menu_case(Some(DocumentFormat::Hwpx), true, false, true);
    });
}

#[test]
fn native_openai_n007_prepend_title_binary() {
    window_tabs_test::on_worker_desktop("native_openai_n007_prepend_title_binary", || {
        run_row_menu_case(Some(DocumentFormat::Hwp), false, false, true);
    });
}

#[test]
fn native_openai_n007_prepend_title_xml() {
    window_tabs_test::on_worker_desktop("native_openai_n007_prepend_title_xml", || {
        run_row_menu_case(Some(DocumentFormat::Hwpx), false, false, true);
    });
}

#[test]
#[ignore = "requires generated first-title fixtures and an isolated desktop"]
fn native_openai_n007_edit_two_page_first_title_binary() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_edit_two_page_first_title_binary", || {
        exercise_two_page_first_title_menu(DocumentFormat::Hwp);
    });
}

#[test]
#[ignore = "requires generated first-title fixtures and an isolated desktop"]
fn native_openai_n007_edit_two_page_first_title_xml() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_edit_two_page_first_title_xml", || {
        exercise_two_page_first_title_menu(DocumentFormat::Hwpx);
    });
}

fn exercise_two_page_first_title_menu(format: DocumentFormat) {
    for deleting in [false, true] {
        run_row_menu_case_with_title_fixture(Some(format), deleting, false, true, false, false, true);
    }
}

#[test]
fn native_openai_n007_last_title_binary() {
    window_tabs_test::on_worker_desktop("native_openai_n007_last_title_binary", || {
        run_row_menu_case_with_title(Some(DocumentFormat::Hwp), true, false, false, true);
    });
}

#[test]
fn native_openai_n007_last_title_xml() {
    window_tabs_test::on_worker_desktop("native_openai_n007_last_title_xml", || {
        run_row_menu_case_with_title(Some(DocumentFormat::Hwpx), true, false, false, true);
    });
}

#[test]
fn native_openai_n007_append_title_binary() {
    window_tabs_test::on_worker_desktop("native_openai_n007_append_title_binary", || {
        run_row_menu_case_with_title(Some(DocumentFormat::Hwp), false, false, false, true);
    });
}

#[test]
fn native_openai_n007_append_title_xml() {
    window_tabs_test::on_worker_desktop("native_openai_n007_append_title_xml", || {
        run_row_menu_case_with_title(Some(DocumentFormat::Hwpx), false, false, false, true);
    });
}

fn run_row_menu_case(repeated_format: Option<DocumentFormat>, deleting: bool, vertical: bool, first_title: bool) {
    run_row_menu_case_with_title(repeated_format, deleting, vertical, first_title, false);
}

fn run_row_menu_case_with_title(repeated_format: Option<DocumentFormat>, deleting: bool, vertical: bool, first_title: bool, at_end_of_titles: bool) {
    run_row_menu_case_with_title_fixture(repeated_format, deleting, vertical, first_title, at_end_of_titles, false, false);
}

#[test]
fn native_openai_n007_delete_third_title_xml() {
    window_tabs_test::on_worker_desktop("native_openai_n007_delete_third_title_xml", || {
        run_row_menu_case_with_title_fixture(Some(DocumentFormat::Hwpx), true, false, false, true, true, false);
    });
}

#[test]
fn native_openai_n007_delete_third_title_binary() {
    window_tabs_test::on_worker_desktop("native_openai_n007_delete_third_title_binary", || {
        run_row_menu_case_with_title_fixture(Some(DocumentFormat::Hwp), true, false, false, true, true, false);
    });
}

#[test]
#[ignore = "requires generated N007 two-page fixtures and an isolated desktop"]
fn native_openai_n007_delete_two_page_title_binary() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_delete_two_page_title_binary", || {
        run_row_menu_case_with_title_fixture(Some(DocumentFormat::Hwp), true, false, false, true, false, true);
    });
}

#[test]
#[ignore = "requires generated N007 two-page fixtures and an isolated desktop"]
fn native_openai_n007_delete_two_page_title_xml() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_delete_two_page_title_xml", || {
        run_row_menu_case_with_title_fixture(Some(DocumentFormat::Hwpx), true, false, false, true, false, true);
    });
}

#[test]
#[ignore = "requires generated N007 two-page insertion fixtures and an isolated desktop"]
fn native_openai_n007_append_two_page_title_binary() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_append_two_page_title_binary", || {
        run_row_menu_case_with_title_fixture(Some(DocumentFormat::Hwp), false, false, false, true, false, true);
    });
}

#[test]
#[ignore = "requires generated N007 two-page insertion fixtures and an isolated desktop"]
fn native_openai_n007_append_two_page_title_xml() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_append_two_page_title_xml", || {
        run_row_menu_case_with_title_fixture(Some(DocumentFormat::Hwpx), false, false, false, true, false, true);
    });
}

#[test]
#[ignore = "requires generated first-title fixtures and an isolated desktop"]
fn native_openai_n007_insert_before_last_title_binary() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_insert_before_last_title_binary", || {
        exercise_before_last_title_menu(DocumentFormat::Hwp);
    });
}

#[test]
#[ignore = "requires generated first-title fixtures and an isolated desktop"]
fn native_openai_n007_insert_before_last_title_xml() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_insert_before_last_title_xml", || {
        exercise_before_last_title_menu(DocumentFormat::Hwpx);
    });
}

fn exercise_before_last_title_menu(format: DocumentFormat) {
    for (three_titles, two_pages) in [(false, false), (false, true), (true, false)] {
        run_row_menu_case_with_fixture(Some(format), false, false, false, true, three_titles, two_pages, false, Some(LastTitleSelection::Flat));
    }
}

#[test]
#[ignore = "requires an isolated desktop with local model replies"]
fn native_openai_n007_insert_before_merged_last_title() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_insert_before_merged_last_title", || {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            run_row_menu_case_with_fixture(Some(format), false, false, false, true, false, false, false,
                Some(LastTitleSelection::Merged));
        }
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LastTitleSelection { Flat, Merged }

#[test]
#[ignore = "requires generated N007 two-page first-body fixtures and an isolated desktop"]
fn native_openai_n007_delete_two_page_first_body_binary() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_delete_two_page_first_body_binary", || {
        run_row_menu_case_with_title_fixture(Some(DocumentFormat::Hwp), true, false, false, false, false, true);
    });
}

#[test]
#[ignore = "requires generated N007 two-page first-body insertion fixtures and an isolated desktop"]
fn native_openai_n007_insert_two_page_first_body_binary() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_insert_two_page_first_body_binary", || {
        run_row_menu_case_with_title_fixture(Some(DocumentFormat::Hwp), false, false, false, false, false, true);
    });
}

#[test]
#[ignore = "requires generated N007 two-page first-body fixtures and an isolated desktop"]
fn native_openai_n007_delete_two_page_first_body_xml() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_delete_two_page_first_body_xml", || {
        run_row_menu_case_with_title_fixture(Some(DocumentFormat::Hwpx), true, false, false, false, false, true);
    });
}

#[test]
#[ignore = "requires generated N007 two-page first-body insertion fixtures and an isolated desktop"]
fn native_openai_n007_insert_two_page_first_body_xml() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_insert_two_page_first_body_xml", || {
        run_row_menu_case_with_title_fixture(Some(DocumentFormat::Hwpx), false, false, false, false, false, true);
    });
}

#[test]
#[ignore = "requires generated N007 continuation-span fixtures and an isolated desktop"]
fn native_openai_n007_insert_two_page_first_body_with_span_binary() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_insert_two_page_first_body_with_span_binary", || {
        run_row_menu_case_with_fixture(Some(DocumentFormat::Hwp), false, false, false, false, false, true, true, None);
    });
}

#[test]
#[ignore = "requires generated N007 continuation-span fixtures and an isolated desktop"]
fn native_openai_n007_insert_two_page_first_body_with_span_xml() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_insert_two_page_first_body_with_span_xml", || {
        run_row_menu_case_with_fixture(Some(DocumentFormat::Hwpx), false, false, false, false, false, true, true, None);
    });
}

#[test]
#[ignore = "requires generated N007 continuation-span deletion fixtures and an isolated desktop"]
fn native_openai_n007_delete_two_page_first_body_with_span_binary() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_delete_two_page_first_body_with_span_binary", || {
        run_row_menu_case_with_fixture(Some(DocumentFormat::Hwp), true, false, false, false, false, true, true, None);
    });
}

#[test]
#[ignore = "requires generated N007 continuation-span deletion fixtures and an isolated desktop"]
fn native_openai_n007_delete_two_page_first_body_with_span_xml() {
    window_tabs_test::on_ignored_worker_desktop("native_openai_n007_delete_two_page_first_body_with_span_xml", || {
        run_row_menu_case_with_fixture(Some(DocumentFormat::Hwpx), true, false, false, false, false, true, true, None);
    });
}

fn run_row_menu_case_with_title_fixture(repeated_format: Option<DocumentFormat>, deleting: bool, vertical: bool, first_title: bool, at_end_of_titles: bool, three_titles: bool, two_pages: bool) {
    run_row_menu_case_with_fixture(repeated_format, deleting, vertical, first_title, at_end_of_titles, three_titles, two_pages, false, None);
}

fn run_row_menu_case_with_fixture(repeated_format: Option<DocumentFormat>, deleting: bool, vertical: bool, first_title: bool, at_end_of_titles: bool, three_titles: bool, two_pages: bool, continuation_span: bool, last_title_selection: Option<LastTitleSelection>) {
    let before_selected_title = last_title_selection.is_some();
    let merged_last_title = last_title_selection == Some(LastTitleSelection::Merged);
    let last_title = at_end_of_titles && deleting;
    let append_title = at_end_of_titles && !deleting;
    let two_page_leading_title = two_pages && first_title;
    let two_page_insert = two_pages && append_title;
    let two_page_body_delete = two_pages && deleting && !at_end_of_titles && !first_title && !vertical;
    let two_page_body_insert = two_pages && !deleting && !vertical && !first_title && !at_end_of_titles;
    let repeated = repeated_format.is_some();
    let title_delete = deleting && (first_title || last_title);
    let reverse = vertical && deleting;
    use jueony_editor_native::{TablePageBreak, TablePagination};
    let prepend_title = first_title && !deleting;
    let insert_title = prepend_title || append_title;
    let (command, tool, prompt, selected_row) = if before_selected_title {
        (MenuCommand::ModelInsertLastRepeatedTitleRow, "insert_last_repeated_title_row",
         "로컬에서 지정한 반복 제목 표의 마지막 제목 행 바로 앞에 빈 제목 행 삽입을 제안하세요.", 1)
    } else if append_title {
        (MenuCommand::ModelInsertLastRepeatedTitleRow, "insert_last_repeated_title_row",
         "로컬에서 지정한 반복 제목 표의 마지막 제목과 첫 본문 사이에 빈 제목 행 삽입을 제안하세요.", 2)
    } else if prepend_title {
        (MenuCommand::ModelInsertFirstRepeatedTitleRow, "insert_first_repeated_title_row",
         "로컬에서 지정한 반복 제목 표의 맨 위에 빈 제목 행 삽입을 제안하세요.", 0)
    } else if last_title {
        (MenuCommand::ModelDeleteEmptyLastTitleRow, "delete_empty_last_title_row",
         "로컬에서 지정한 반복 제목 표의 마지막 빈 제목 행 삭제를 제안하세요.", 1)
    } else if first_title {
        (MenuCommand::ModelDeleteEmptyFirstTitleRow, "delete_empty_first_title_row",
         "로컬에서 지정한 반복 제목 표의 첫 빈 제목 행 삭제를 제안하세요.", 0)
    } else if reverse {
        (MenuCommand::ModelDeleteVerticalMergeRow, "delete_vertical_merge_row",
         "로컬에서 지정한 세로 병합 표의 가운데 빈 행 삭제를 제안하세요.", 1)
    } else if vertical {
        (MenuCommand::ModelInsertVerticalMergeRow, "insert_vertical_merge_row",
         "로컬에서 지정한 세로 병합 경계에 빈 행 삽입을 제안하세요.", 1)
    } else if deleting {
        (MenuCommand::ModelDeleteRepeatedBodyRow, "delete_repeated_table_first_body_row",
         "반복 제목 표에서 로컬로 지정한 첫 본문 행 삭제를 제안하세요.", 2)
    } else if repeated {
        (MenuCommand::ModelInsertRepeatedBodyRow, "insert_repeated_table_first_body_row",
         "반복 제목 표의 첫 본문 행 앞에 빈 행 삽입을 제안하세요.", 2)
    } else {
        (MenuCommand::ModelInsertSimpleRow, TOOL, PROMPT, 0)
    };
    let heading = TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true };
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOW); }
    let scratch = tempfile::tempdir().unwrap();
    let work = scratch.path().join("work");
    std::fs::create_dir(&work).unwrap();
    let protected_profile = scratch.path().join("protected-profile");
    std::fs::create_dir(&protected_profile).unwrap();
    let mut store = WorkspaceStore::open(&protected_profile).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 표 보호" }).unwrap();
    let workspace = store.state().active_workspace().unwrap();
    store.set_work_root(workspace, Some(&work)).unwrap();
    if repeated {
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        let model = ModelSelection::openai(MODEL.into()).unwrap();
        store.set_chat_model(workspace, thread, store.state().revision(), Some(model)).unwrap();
    }
    let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
    let mutations = WorkspaceMutations::for_workspace(root, store.directory(), workspace).unwrap();
    let (fallback, _) = mpsc::channel();
    let profile = if repeated { protected_profile.clone() } else { scratch.path().to_owned() };
    FIXTURE.set(Some(Fixture { directory: profile, port: SyntheticPort(fallback), pdf_tool: None }));
    state.last_provider.set(ProviderId::OpenAiResponses);
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider: ProviderId::OpenAiResponses, model: MODEL.into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let policy = scratch.path().join("policy.json");
    let destination = ModelSelection::openai(MODEL.into()).unwrap().destination();
    std::fs::write(&policy, json!({"version":1,"rules":[{
        "provider":"open_ai","model":MODEL,"destination":destination,"uploads":["prompt"]
    }]}).to_string()).unwrap();
    let mut editor = jueony_editor_native::open();
    let parsed = if vertical {
        editor.open_document(include_bytes!("../tests/fixtures/g098-vertical-row.hwpx")).unwrap()
    } else if repeated {
        use jueony_editor_native::{PageLength, Paragraph, TextPosition};
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let created = editor.insert_table_with_width(blank, at, 4, 2, PageLength(18000)).unwrap();
        let mut version = created.version;
        if insert_title {
            for (row, height) in [2600, 2700, 2800, 2900].into_iter().enumerate() {
                let cell = jueony_editor_native::CellParagraph { table: created.table, row: row as u16, column: 0, paragraph: 0 };
                let (width, _) = editor.table_cell_size(version, cell).unwrap();
                version = editor.set_table_cell_size(version, cell, (width, PageLength(height))).unwrap();
            }
        }
        for (row, column, text) in [(0, 0, "한😀"), (1, u16::from(!merged_last_title), "제목 둘"), (2, 0, "본문 첫 행"), (3, 0, "본문 끝")] {
            if title_delete && row == selected_row { continue; }
            version = editor.replace_cell_text(jueony_editor_native::ReplaceCellText {
                version,
                range: jueony_editor_native::CellTextRange {
                    paragraph: jueony_editor_native::CellParagraph { table: created.table, row, column, paragraph: 0 },
                    bytes: 0..0,
                },
                replacement: text,
            }).unwrap().version;
        }
        editor.set_table_pagination(version, created.table, heading).unwrap()
    } else {
        editor.open_document(&fixture::fixture(3500, false)).unwrap()
    };
    let seed_table = editor.tables(parsed, fixture::BODY).unwrap()[0];
    let (reverse_seed, reverse_hwpx) = if reverse {
        let format = repeated_format.unwrap();
        let raw: &[u8] = if format == DocumentFormat::Hwp { include_bytes!("../tests/fixtures/g098-vertical-row.hwp") }
            else { include_bytes!("../tests/fixtures/g098-vertical-row.hwpx") };
        let seed = editor.open_document(raw).unwrap();
        let table = editor.tables(seed, fixture::BODY).unwrap()[0];
        let inserted = editor.insert_table_row(seed, table, 1).unwrap().version;
        (editor.encode_document(inserted, format).unwrap(), editor.encode_document(inserted, DocumentFormat::Hwpx).unwrap())
    } else { (Vec::new(), Vec::new()) };
    let parsed = if vertical { parsed } else { editor.replace_cell_text(jueony_editor_native::ReplaceCellText {
        version: parsed,
        range: jueony_editor_native::CellTextRange {
            paragraph: jueony_editor_native::CellParagraph { table: seed_table, row: if repeated { 2 } else { 1 }, column: 1, paragraph: 0 },
            bytes: 0..0,
        },
        replacement: "아래 이웃",
    }).unwrap().version };
    let parsed = if insert_title {
        let bytes = editor.encode_document(parsed, DocumentFormat::Hwpx).unwrap();
        let exact = crate::window::window_table_cell_size::tests::rewrite_table_fixture(&bytes, |mut xml| {
            let tree = roxmltree::Document::parse(&xml).unwrap();
            let table = tree.descendants().find(|node| node.tag_name().name() == "tbl").unwrap();
            let frame_height = table.children().find(|node| node.tag_name().name() == "sz").unwrap()
                .attribute_node("height").unwrap().range_value();
            xml.replace_range(frame_height, "11000");
            xml
        });
        editor.open_document(&exact).unwrap()
    } else { parsed };
    let simple_cases = [
        ("deny", DocumentFormat::Hwpx, "hwpx"), ("policy", DocumentFormat::Hwpx, "hwpx"),
        ("coordinates", DocumentFormat::Hwpx, "hwpx"), ("revision", DocumentFormat::Hwpx, "hwpx"),
        ("address", DocumentFormat::Hwpx, "hwpx"), ("duplicate", DocumentFormat::Hwpx, "hwpx"),
        ("stale", DocumentFormat::Hwpx, "hwpx"), ("decline", DocumentFormat::Hwpx, "hwpx"),
        ("tab", DocumentFormat::Hwpx, "hwpx"), ("apply", DocumentFormat::Hwpx, "hwpx"),
        ("deny", DocumentFormat::Hwp, "hwp"), ("coordinates", DocumentFormat::Hwp, "hwp"),
        ("decline", DocumentFormat::Hwp, "hwp"), ("apply", DocumentFormat::Hwp, "hwp"),
        ("readonly", DocumentFormat::Hwp, "hwp"), ("readonly-late", DocumentFormat::Hwp, "hwp"),
        ("workspace-late", DocumentFormat::Hwp, "hwp"), ("identity", DocumentFormat::Hwp, "hwp"),
        ("protected-cell", DocumentFormat::Hwp, "hwp"), ("locked-table", DocumentFormat::Hwp, "hwp"),
        ("readonly", DocumentFormat::Hwpx, "hwpx"), ("readonly-late", DocumentFormat::Hwpx, "hwpx"),
        ("workspace-late", DocumentFormat::Hwpx, "hwpx"), ("identity", DocumentFormat::Hwpx, "hwpx"),
        ("protected-cell", DocumentFormat::Hwpx, "hwpx"), ("locked-table", DocumentFormat::Hwpx, "hwpx"),
    ];
    let repeated_cases = repeated_format.into_iter().flat_map(|format| {
        let ext = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        ["deny", "wrong-boundary", "later-body", "slot", "coordinates", "duplicate", "value", "stale", "tab",
         "workspace-switch", "file-lock", "identity", "decline", "apply", "protected-cell", "locked-table", "readonly-late", "tsf"].into_iter().map(move |case| (case, format, ext))
    });
    let mut cases: Vec<_> = if repeated { repeated_cases.collect() } else { simple_cases.to_vec() };
    if last_title || (repeated && !vertical && !first_title && !at_end_of_titles) {
        let (_, format, ext) = cases[0];
        cases.insert(1, ("stale-across-boundary", format, ext));
    }
    if reverse {
        let format = repeated_format.unwrap();
        let ext = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        assert_eq!(cases.pop(), Some(("tsf", format, ext)));
        cases.extend(["occupied", "height-mismatch", "workspace-late"].map(|case| (case, format, ext)));
        cases.extend([("tsf", format, ext), ("post-tsf", format, ext)]);
    }
    if title_delete {
        let format = repeated_format.unwrap();
        let ext = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        assert_eq!(cases.pop(), Some(("tsf", format, ext)));
        cases.push(("occupied", format, ext));
        if last_title {
            cases.extend(["revision", "first-body"].map(|case| (case, format, ext)));
        }
        cases.push(("tsf", format, ext));
    }
    if append_title {
        let (format, ext) = cases.first().map(|&(_, format, ext)| (format, ext)).unwrap();
        cases.insert(2, ("revision", format, ext));
        cases.push(("apply-expanded", format, ext));
        cases.push(("apply-heading-span", format, ext));
        cases.push(("apply-two-heading-spans", format, ext));
        cases.push(("local-title-edit-flow", format, ext));
    }
    if three_titles || two_pages {
        let format = repeated_format.expect("three-title and two-page cases require a file format");
        let ext = match format { DocumentFormat::Hwp => "hwp", DocumentFormat::Hwpx => "hwpx" };
        cases = ["first-body", "occupied", "decline", "apply"].into_iter()
            .map(|case| (case, format, ext)).collect();
        if two_pages { cases.insert(1, ("continuation", format, ext)); }
        if two_page_insert {
            cases = ["wrong-boundary", "continuation", "protected-insert", "height-mismatch", "coordinates", "decline", "apply"]
                .into_iter().map(|case| (case, format, ext)).collect();
        }
        if two_page_body_delete {
            cases = ["wrong-boundary", "continuation", "occupied", "coordinates", "stale-across-boundary", "tab", "decline", "apply"]
                .into_iter().map(|case| (case, format, ext)).collect();
        }
        if two_page_body_insert {
            cases = ["wrong-boundary", "continuation", "protected-insert", "coordinates",
                "stale-across-boundary", "tab", "decline", "apply"]
                .into_iter().map(|case| (case, format, ext)).collect();
        }
        if two_page_leading_title {
            cases = ["first-body", "decline", "apply"].into_iter().map(|case| (case, format, ext)).collect();
        }
        if continuation_span && deleting {
            cases = ["wrong-boundary", "occupied", "protected-delete", "crossing-span", "coordinates",
                "stale-across-boundary", "tab", "decline", "apply"]
                .into_iter().map(|case| (case, format, ext)).collect();
        } else if continuation_span {
            cases = ["wrong-boundary", "later-body", "protected-insert", "crossing-span", "coordinates",
                "stale-across-boundary", "workspace-switch", "decline", "apply"]
                .into_iter().map(|case| (case, format, ext)).collect();
        }
    }
    if before_selected_title {
        let format = repeated_format.unwrap();
        let ext = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        cases = ["wrong-boundary", "coordinates", "stale-across-boundary", "decline", "apply"]
            .into_iter().map(|case| (case, format, ext)).collect();
        if merged_last_title { cases.insert(0, ("wrong-merged-row", format, ext)); }
    }
    for (case, format, ext) in cases {
        let two_spans = case == "apply-two-heading-spans";
        let expanded = case == "apply-expanded" || two_spans;
        let heading_span = case == "apply-heading-span" || two_spans;
        let selected_row = if two_page_insert { 1 } else if three_titles { 2 } else if expanded { 3 } else { selected_row };
        let grid_protected = matches!(case, "protected-cell" | "locked-table");
        let original = if continuation_span && deleting {
            let directory = std::path::PathBuf::from(std::env::var_os("JUEONY_N007_TWO_PAGE_BODY_SPAN_DELETE_FIXTURES").unwrap());
            let fixture = if matches!(case, "occupied" | "protected-delete" | "crossing-span") { case } else { "delete" };
            std::fs::read(directory.join(format!("{fixture}.{ext}"))).unwrap()
        } else if continuation_span {
            let directory = std::path::PathBuf::from(std::env::var_os("JUEONY_N007_TWO_PAGE_BODY_SPAN_FIXTURES").unwrap());
            let fixture = if matches!(case, "protected-insert" | "crossing-span") { case } else { "insert" };
            std::fs::read(directory.join(format!("{fixture}.{ext}"))).unwrap()
        } else if merged_last_title {
            let row = usize::from(case != "wrong-merged-row");
            merged_heading_fixture(&mut editor, parsed, format, row..row + 1)
        } else if before_selected_title && two_pages {
            let directory = std::path::PathBuf::from(std::env::var_os("JUEONY_N007_LEADING_TITLE_FIXTURES").unwrap());
            std::fs::read(directory.join(format!("leading-insert.{ext}"))).unwrap()
        } else if two_page_insert || two_page_body_insert {
            let fixture_env = if two_page_body_insert { "JUEONY_N007_TWO_PAGE_FIRST_BODY_INSERT_FIXTURES" }
                else { "JUEONY_N007_TWO_PAGE_INSERT_FIXTURES" };
            let directory = std::path::PathBuf::from(std::env::var_os(fixture_env).unwrap());
            let fixture = if matches!(case, "protected-insert" | "height-mismatch") { case } else { "insert" };
            std::fs::read(directory.join(format!("{fixture}.{ext}"))).unwrap()
        } else if two_page_leading_title {
            let directory = std::path::PathBuf::from(std::env::var_os("JUEONY_N007_LEADING_TITLE_FIXTURES").unwrap());
            let name = if deleting { "leading-delete" } else { "leading-insert" };
            std::fs::read(directory.join(format!("{name}.{ext}"))).unwrap()
        } else if two_pages {
            let fixture_env = if two_page_body_delete { "JUEONY_N007_TWO_PAGE_FIRST_BODY_FIXTURES" }
                else { "JUEONY_N007_TWO_PAGE_FIXTURES" };
            let directory = std::path::PathBuf::from(std::env::var_os(fixture_env).unwrap());
            let fixture = if case == "occupied" { "occupied" } else { "blank" };
            std::fs::read(directory.join(format!("{fixture}.{ext}"))).unwrap()
        } else if three_titles {
            let empty_rows: &[u16] = match (before_selected_title, case) {
                (true, _) | (_, "occupied") => &[],
                (_, "first-body") => &[2, 3],
                _ => &[2],
            };
            expanded_title_fixture_with_blank(&mut editor, format, heading, 2, empty_rows)
        } else if two_spans {
            let flat = expanded_title_fixture(&mut editor, DocumentFormat::Hwpx, heading, 2);
            let source = editor.open_document(&flat).unwrap();
            merged_heading_fixture(&mut editor, source, format, 0..2)
        } else if expanded {
            expanded_title_fixture(&mut editor, format, heading, 3)
        } else if heading_span {
            merged_heading_fixture(&mut editor, parsed, format, 0..1)
        } else if grid_protected {
            let bytes = if reverse { reverse_hwpx.clone() } else { editor.encode_document(parsed, DocumentFormat::Hwpx).unwrap() };
            let fixture = if case == "protected-cell" { fixture::protect_first_cell(&bytes) }
                else { fixture::set_first_grid_flag(&bytes, "tbl", "lock") };
            let mut probe = jueony_editor_native::open();
            let source = probe.open_document(&fixture).unwrap();
            let encoded = if format == DocumentFormat::Hwp { probe.encode_document(source, format).unwrap() } else { fixture };
            let version = probe.open_document(&encoded).unwrap();
            let table = probe.tables(version, fixture::BODY).unwrap()[0];
            let layout = probe.page_layout(version, 0..1).unwrap();
            if append_title {
                assert!(probe.insert_last_repeated_title_row(version, table).is_err());
            } else if prepend_title {
                assert!(probe.insert_first_repeated_title_row(version, table).is_err());
            } else if last_title {
                assert!(probe.delete_empty_last_title_row(version, table, selected_row).is_err());
            } else if first_title {
                assert!(probe.delete_empty_first_title_row(version, table, 0).is_err());
            } else if reverse {
                let cell = jueony_editor_native::CellParagraph { table, row: 1, column: 1, paragraph: 0 };
                assert!(probe.delete_table_strip(version, cell, true).is_err());
            } else if vertical {
                assert!(probe.insert_table_row(version, table, selected_row).is_err());
            } else if deleting {
                assert!(probe.delete_repeated_first_body_row(version, table, selected_row).is_err());
            } else {
                assert!(probe.insert_simple_table_row(version, table, 1).is_err());
            }
            assert!(probe.undo(version).is_err());
            assert_eq!(probe.page_layout(version, 0..1).unwrap(), layout);
            encoded
        } else if (reverse || title_delete) && case == "occupied" {
            let source = if title_delete {
                let bytes = editor.encode_document(parsed, format).unwrap();
                editor.open_document(&bytes).unwrap()
            } else { editor.open_document(&reverse_seed).unwrap() };
            let table = editor.tables(source, fixture::BODY).unwrap()[0];
            let changed = editor.replace_cell_text(jueony_editor_native::ReplaceCellText {
                version: source, replacement: "유지",
                range: jueony_editor_native::CellTextRange { bytes: 0..0, paragraph: jueony_editor_native::CellParagraph {
                    table, row: selected_row, column: 1, paragraph: 0,
                }},
            }).unwrap().version;
            editor.encode_document(changed, format).unwrap()
        } else if reverse && case == "height-mismatch" {
            let changed = crate::window::window_table_cell_size::tests::rewrite_table_fixture(&reverse_hwpx, |mut xml| {
                let tree = roxmltree::Document::parse(&xml).unwrap();
                let table = tree.descendants().find(|node| node.tag_name().name() == "tbl").unwrap();
                let mut cells = table.descendants()
                    .filter(|node| node.tag_name().name() == "cellSz")
                    .map(|node| node.attribute_node("height").unwrap().range_value());
                let left = cells.next().unwrap();
                let middle = cells.nth(1).unwrap();
                let frame = table.children().find(|node| node.tag_name().name() == "sz").unwrap()
                    .attribute_node("height").unwrap().range_value();
                assert_eq!((&xml[left.clone()], &xml[middle.clone()], &xml[frame.clone()]), ("7600", "2800", "7600"));
                let mut changes = [(left, "7700"), (middle, "2900"), (frame, "7700")];
                changes.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
                for (range, height) in changes { xml.replace_range(range, height); }
                xml
            });
            let source = editor.open_document(&changed).unwrap();
            if format == DocumentFormat::Hwp { editor.encode_document(source, format).unwrap() } else { changed }
        } else if reverse {
            reverse_seed.clone()
        } else if vertical {
            if format == DocumentFormat::Hwp {
                include_bytes!("../tests/fixtures/g098-vertical-row.hwp").to_vec()
            } else {
                include_bytes!("../tests/fixtures/g098-vertical-row.hwpx").to_vec()
            }
        } else {
            editor.encode_document(parsed, format).unwrap()
        };
        let name = format!("{case}.{ext}");
        let path = work.join(&name);
        std::fs::write(&path, &original).unwrap();
        assert!(state.create_document_tab(owner, Some(path.clone())));
        if two_pages {
            menu(owner, MenuCommand::FitPage);
            if case == "continuation" { menu(owner, MenuCommand::NextPage); }
        }
        if vertical && !reverse && case == "later-body" { continue; }
        let row = match case { "wrong-merged-row" => 0, "wrong-boundary" if three_titles && before_selected_title => 1,
            "wrong-boundary" if vertical || last_title || append_title => 0, "wrong-boundary" => 1,
            "first-body" if three_titles => 3, "first-body" => 2,
            "continuation" if two_page_insert || two_page_body_insert => 10, "continuation" => 11,
            "later-body" if reverse => 2, "later-body" => 3, _ => selected_row };
        let mut expected_page = u32::from(case == "continuation");
        if continuation_span && case == "later-body" {
            let source = editor.open_document(&original).unwrap();
            let plan = editor.page_layout(source, 0..2).unwrap();
            expected_page = plan.pages.iter().find(|page| page.table_cells.iter()
                .any(|cell| cell.row == row && cell.column == 0)).unwrap().index;
            if expected_page == 1 { menu(owner, MenuCommand::NextPage); }
        }
        let hit_merged = merged_last_title && case != "wrong-boundary";
        window_tabs_test::click_table_cell(&window, row, u16::from(vertical || grid_protected), hit_merged);
        if hit_merged {
            let selected = state.preview.borrow().selected_merged_cell().unwrap();
            assert_eq!((selected.row, selected.column), (row, 0));
        }
        if two_pages {
            let source = editor.open_document(&original).unwrap();
            let layout = editor.page_layout(source, 0..2).unwrap();
            assert_eq!(layout.total_pages, 2);
            let expected = layout.pages[expected_page as usize].table_cells.iter()
                .find(|cell| cell.row == row && cell.column == 0).unwrap();
            let (actual_page, actual) = state.preview.borrow().test_single_table_cell_owner().unwrap();
            assert_eq!((actual_page, actual.table, actual.row, actual.column, actual.paragraph),
                (expected_page, expected.table, row, 0, 0));
        }
        let invoke = || menu(owner, command);
        let stamp = || state.preview.borrow().page_with_version().unwrap().0;
        let before = stamp();
        if case == "local-title-edit-flow" {
            let source = editor.open_document(&original).unwrap();
            let table = editor.tables(source, fixture::BODY).unwrap()[0];
            let before_layout = editor.page_layout(source, 0..1).unwrap();
            let cell = jueony_editor_native::CellParagraph { table, row, column: 0, paragraph: 0 };
            let confirm = |command, title: &str| {
                OBSERVED.take();
                REVIEW_ACTION.set(Some((true, Instant::now() + Duration::from_secs(5))));
                assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
                menu(owner, command);
                unsafe { let _ = KillTimer(Some(owner), 127); }
                assert!(REVIEW_ACTION.take().is_none(), "{ext}: missing {title}");
                assert_eq!(OBSERVED.take().unwrap()[0], title);
                assert!(!state.model_session.has_request());
            };
            let read_saved = |editor: &mut jueony_editor_native::Jueony, step: &str| {
                let output = scratch.path().join(format!("local-title-{step}.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                editor.open_file(output).unwrap()
            };
            confirm(MenuCommand::InsertTrailingRepeatedTitleRow, "표에 빈 행 추가 확인");
            assert_eq!(stamp().revision, before.revision + 1);
            assert_eq!(state.preview.borrow().test_single_table_cell_owner(), Some((0, cell)));
            let inserted = read_saved(&mut editor, "inserted");
            assert_eq!(editor.table_pagination(inserted, table).unwrap().header_rows, 3);
            assert_eq!(editor.cell_paragraph(inserted, cell), Ok(""));

            unsafe { SendMessageW(owner, WM_CHAR, Some(WPARAM('새' as usize)), Some(LPARAM(1))); }
            assert_eq!(stamp().revision, before.revision + 2);
            let typed = read_saved(&mut editor, "typed");
            assert_eq!(editor.cell_paragraph(typed, cell), Ok("새"));
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp().revision, before.revision + 3);
            let blank_again = read_saved(&mut editor, "input-undone");
            assert_eq!(editor.cell_paragraph(blank_again, cell), Ok(""));
            assert_eq!(editor.table_pagination(blank_again, table).unwrap().header_rows, 3);

            window_tabs_test::click_table_cell(&window, row, 0, false);
            confirm(MenuCommand::DeleteTrailingEmptyRepeatedTitleRow, "마지막 빈 반복 제목 행 삭제 확인");
            assert_eq!(stamp().revision, before.revision + 4);
            let deleted = read_saved(&mut editor, "deleted");
            assert_eq!(editor.table_pagination(deleted, table), editor.table_pagination(source, table));
            assert_eq!(editor.page_layout(deleted, 0..1).unwrap(), before_layout);
            assert_eq!(std::fs::read(&path).unwrap(), original);
            println!("{ext}: local title insertion, direct character input, Undo and empty title deletion verified");
            continue;
        }
        let permissions = std::fs::metadata(&path).unwrap().permissions();
        let set_readonly = || {
            let mut readonly = permissions.clone();
            readonly.set_readonly(true);
            std::fs::set_permissions(&path, readonly).unwrap();
        };
        if matches!(case, "readonly" | "wrong-boundary" | "wrong-merged-row" | "first-body" | "later-body" | "occupied" | "height-mismatch" | "continuation" | "protected-insert" | "protected-delete" | "crossing-span") || grid_protected {
            if case == "readonly" {
                set_readonly();
                assert!(matches!(state.preview.borrow().prepare_agent_simple_row(state.active_document_tab(), crate::agent_review::agent_simple_row::RowInsertion::BelowSelection),
                    Err(crate::agent_review::AgentEditError::ProtectedRange)));
            }
            if three_titles || two_pages || merged_last_title {
                let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                listener.set_nonblocking(true).unwrap();
                let port = listener.local_addr().unwrap().port();
                OPENAI_WIRE.set(Some(port));
                set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
                invoke();
                set_institutional_policy_fixture(None);
                assert_eq!(OPENAI_WIRE.take(), Some(port), "{case}: transport was consumed");
                assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                assert!(!state.model_session.has_review());
            } else {
                invoke();
            }
            assert!(!state.model_session.has_request());
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp(), before);
            assert_eq!(std::fs::read(&path).unwrap(), original);
            if case == "readonly" { std::fs::set_permissions(&path, permissions.clone()).unwrap(); }
            println!("{ext}/{case}: rejected before transmission and preserved original and Undo");
            continue;
        }
        if case == "deny" {
            if deleting {
                let workspace = state.repeated_row_workspace().unwrap();
                use crate::agent_review::agent_empty_row_delete::RowDeletion;
                let prepared = state.preview.borrow().prepare_agent_empty_row_delete(state.active_document_tab(), Some(workspace),
                    if last_title { RowDeletion::LastTitle } else if first_title { RowDeletion::FirstTitle } else if reverse { RowDeletion::VerticalMerge } else { RowDeletion::RepeatedBody });
                assert!(prepared.is_ok(), "{ext}: local delete preparation failed: {:?}", prepared.err());
            } else if repeated {
                let prepared = state.preview.borrow().prepare_agent_simple_row(
                    state.active_document_tab(), if append_title {
                        crate::agent_review::agent_simple_row::RowInsertion::AfterLastRepeatedTitleRow
                    } else if prepend_title {
                        crate::agent_review::agent_simple_row::RowInsertion::BeforeFirstRepeatedTitleRow
                    } else if vertical {
                        crate::agent_review::agent_simple_row::RowInsertion::InsideVerticalMerge
                    } else { crate::agent_review::agent_simple_row::RowInsertion::BeforeFirstRepeatedTableBodyRow },
                );
                assert!(prepared.is_ok(), "{ext}: local preparation failed: {:?}", prepared.err());
            }
            decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, invoke);
            assert!(!state.model_session.has_request());
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp(), before);
            assert_eq!(std::fs::read(&path).unwrap(), original);
            if repeated { println!("{ext}/{case}: declined transmission, original and Undo preserved"); }
            continue;
        }
        if case == "policy" {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            listener.set_nonblocking(true).unwrap();
            let port = listener.local_addr().unwrap().port();
            OPENAI_WIRE.set(Some(port));
            set_institutional_policy_fixture(Some(scratch.path().join("missing.json").into_os_string()));
            with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
            set_institutional_policy_fixture(None);
            assert_eq!(OPENAI_WIRE.take(), Some(port));
            assert!(listener.accept().is_err());
            assert!(!state.model_session.has_request());
            assert_eq!(state.preview.borrow().notice(), Some(jueony_editor_native::model_runtime::institutional_policy::PolicyError::Read.to_string().as_str()));
            assert_eq!(stamp(), before);
            continue;
        }
        let args = match case { "value" => json!({"slot":0,"value":"injected"}), "slot" => json!({"slot":1}), "coordinates" => json!({"slot":0,"row":1}), "address" => json!({"slot":0,"address":{"section":0,"control":0}}), _ => json!({"slot":0}) };
        let call = json!({"type":"function_call","status":"completed","call_id":"call_grid","name":tool,"arguments":args.to_string()});
        let output = if case == "duplicate" { vec![call.clone(), call] } else { vec![call] };
        let payload = serde_json::to_vec(&json!({"status":"completed","output":output})).unwrap();
        let (release, gate) = mpsc::channel();
        let (port, wire, server) = openai_server_with_response_gate(payload, false, Some(gate));
        OPENAI_WIRE.set(Some(port));
        set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
        with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
        set_institutional_policy_fixture(None);
        assert!(state.model_session.has_request());
        let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
        if case == "stale" {
            window_tabs_test::click_table_cell(&window, if vertical { 0 } else { selected_row }, 1, false);
        }
        if case == "stale-across-boundary" {
            // Keep the column and document fixed. Cross the title/body boundary
            // only after the request captured the original row.
            let changed_row = if before_selected_title { selected_row + 1 } else if last_title { 2 } else { 1 };
            window_tabs_test::click_table_cell(&window, changed_row, 0, false);
            assert_eq!(stamp(), before);
        }
        if case == "tab" {
            let replacement = scratch.path().join(format!("another-document.{ext}"));
            std::fs::write(&replacement, &original).unwrap();
            assert!(state.create_document_tab(owner, Some(replacement)));
        }
        if case == "revision" {
            assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
        }
        if case == "readonly-late" { set_readonly(); }
        let relative = FolderRelativePath::parse(std::path::Path::new(&name)).unwrap();
        if case == "workspace-late" {
            mutations.protect_file(&relative, true).unwrap();
            FIXTURE.with_borrow_mut(|fixture| fixture.as_mut().unwrap().directory.clone_from(&protected_profile));
            assert!(!state.active_document_allows_cell_edit());
        }
        if case == "identity" {
            let displaced = scratch.path().join(format!("displaced.{ext}"));
            std::fs::rename(&path, &displaced).unwrap();
            std::fs::copy(displaced, &path).unwrap();
        }
        if case == "workspace-switch" {
            let mut current = WorkspaceStore::open(&protected_profile).unwrap();
            let name = format!("합성 다른 업무 {ext}");
            current.apply(WorkspaceCommand::CreateWorkspace { name: &name }).unwrap();
            assert_ne!(current.state().active_workspace(), Some(workspace));
            assert!(state.active_document_allows_cell_edit());
        }
        let lock = if case == "file-lock" {
            use std::os::windows::fs::OpenOptionsExt;
            Some(std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap())
        } else { None };
        let active = stamp();
        release.send(()).unwrap();
        server.join().unwrap();
        wait_for_worker(state);
        let worker = state.model_session.test_worker().unwrap().id;
        assert_eq!(sent["input"], prompt);
        if vertical {
            let wire = sent.to_string();
            assert!(!wire.contains(&name) && !wire.contains("4800") && !wire.contains("7600")
                && !wire.contains("2800") && !wire.contains("병합🙂") && !wire.contains("아래🗑"));
        }
        if deleting {
            let wire = sent.to_string();
            assert!(!wire.contains("본문 첫 행") && !wire.contains("아래 이웃") && !wire.contains(&name));
            if two_page_body_delete {
                assert!(!wire.contains("첫제목") && !wire.contains("둘째제목") && !wire.contains("처음데이터"));
                if continuation_span { assert!(!wire.contains("마지막데이터")); }
            }
        }
        if two_page_body_insert {
            assert!(!sent.to_string().contains(&name));
            assert!(!sent.to_string().contains("가🙂") && !sent.to_string().contains("나😀"));
            if continuation_span { assert!(!sent.to_string().contains("마지막데이터")); }
        }
        if insert_title || last_title {
            let wire = sent.to_string();
            assert!(!wire.contains(&name) && !wire.contains("제목 둘") && !wire.contains("본문 첫 행")
                && !wire.contains("한😀") && !wire.contains("2600"));
            if three_titles { assert!(!wire.contains("검수") && !wire.contains("2800")); }
            if two_page_insert { assert!(!wire.contains("처음데이터") && !wire.contains("첫제목") && !wire.contains("둘째제목") && !wire.contains("1282")); }
        }
        assert_eq!(sent["tools"].as_array().unwrap().len(), 1);
        assert_eq!(sent["tool_choice"], json!({"type":"function","name":tool}));
        if before_selected_title {
            assert_eq!(sent["tools"][0]["description"], "Propose inserting a blank heading immediately before the locally selected last title row at slot 0.");
        }
        assert_eq!(sent["tools"][0]["parameters"], json!({
            "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
            "required":["slot"],"additionalProperties":false
        }));
        if matches!(case, "duplicate" | "coordinates" | "address" | "slot" | "value") {
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
            assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp(), before);
            assert_eq!(std::fs::read(&path).unwrap(), original);
            if repeated { println!("{ext}/{case}: invalid model response, original and Undo preserved"); }
            continue;
        }
        if case == "tsf" {
            assert!(state.tsf.borrow().as_ref().unwrap().set_test_composition(true));
        }
        let apply = matches!(case, "apply" | "apply-expanded" | "apply-heading-span" | "apply-two-heading-spans" | "readonly-late" | "identity");
        let skipped_review = matches!(case, "stale" | "stale-across-boundary" | "tab" | "revision" | "workspace-late" | "workspace-switch" | "file-lock" | "tsf");
        REVIEW_ACTION.set(Some((apply, Instant::now() + Duration::from_secs(5))));
        assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
        unsafe { let _ = KillTimer(Some(owner), 127); }
        assert_eq!(REVIEW_ACTION.take().is_some(), skipped_review, "{ext}/{case}: {:?}", state.preview.borrow().notice());
        if case == "tsf" {
            assert!(state.tsf_is_composing());
            let _ = state.tsf.borrow().as_ref().unwrap().set_test_composition(false);
            assert!(!state.tsf_is_composing());
            if reverse || at_end_of_titles {
                // The composition guard defers WM_TIMER before consuming the finished
                // worker. The harness must deliver the next timer after composition.
                assert!(state.model_session.test_worker().unwrap().finished);
                assert!(state.model_session.has_request());
                assert!(!state.model_session.has_review() && !state.file_prompt.get());
                REVIEW_ACTION.set(Some((false, Instant::now() + Duration::from_secs(5))));
                assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                unsafe { let _ = KillTimer(Some(owner), 127); }
                assert!(REVIEW_ACTION.take().is_none());
                let [title, _, _] = OBSERVED.take().unwrap();
                assert_eq!(title, if last_title { "AI 반복 제목 표 마지막 빈 제목 행 삭제 확인" }
                    else if append_title { "AI 빈 행 추가 확인" } else { "AI 세로 병합 표 가운데 빈 행 삭제 확인" });
                assert!(!state.model_session.has_request() && !state.model_session.has_review() && !state.file_prompt.get());
                assert_eq!(stamp(), before);
                println!("{ext}/tsf: deferred timer delivered, review declined, and pending state cleared");
            }
        }
        drop(lock);
        let mut displayed_heights = None;
        if skipped_review {
            assert_eq!(stamp(), active);
        } else {
            let [title, old, proposed] = OBSERVED.take().unwrap();
            assert_eq!(title, if last_title { "AI 반복 제목 표 마지막 빈 제목 행 삭제 확인" }
                else if first_title && deleting { "AI 반복 제목 표 첫 빈 제목 행 삭제 확인" }
                else if reverse { "AI 세로 병합 표 가운데 빈 행 삭제 확인" }
                else if deleting { "AI 반복 제목 표 첫 본문 행 삭제 확인" } else { "AI 빈 행 추가 확인" });
            assert!(old.contains(&format!("{case}.{ext}")));
            if deleting && !reverse && !title_delete {
                if two_page_body_delete {
                    assert!(old.contains("1쪽 · 3행 1열"));
                    assert!(old.contains("1열 [셀 값 시작][셀 값 끝]"));
                    assert!(old.contains("2열 [셀 값 시작][셀 값 끝]"));
                } else {
                    assert!(old.contains("1열 [셀 값 시작]본문 첫 행[셀 값 끝]"));
                    assert!(old.contains("2열 [셀 값 시작]아래 이웃[셀 값 끝]"));
                }
            }
            let expected = if before_selected_title {
                let headings = if three_titles { 3 } else { 2 };
                let bodies = if two_pages { 9 } else { 2 };
                assert!(old.contains(&format!("반복 제목 {headings}행 · 본문 {bodies}행")));
                assert!(proposed.contains(&format!("반복 제목 {}행", headings + 1)));
                if three_titles { "마지막 제목 행 바로 앞에 빈 제목 행 삽입 · 2800 HWPUNIT" }
                else if merged_last_title { "마지막 제목 행 바로 앞에 빈 제목 행 삽입 · 2600 HWPUNIT" }
                else { "마지막 제목 행 바로 앞에 빈 제목 행 삽입" }
            } else if two_page_insert {
                assert!(old.contains("반복 제목 1행 · 본문 10행"));
                "마지막 제목과 첫 본문 사이에 빈 제목 행 삽입 · 1282 HWPUNIT · 반복 제목 2행"
            } else if two_page_leading_title && prepend_title {
                assert!(old.contains("반복 제목 2행 · 본문 9행"));
                assert!(proposed.contains("반복 제목 3행"));
                "맨 위에 빈 제목 행 삽입"
            } else if insert_title {
                assert!(old.contains(if expanded { "반복 제목 3행 · 본문 2행" } else { "반복 제목 2행 · 본문 2행" }));
                assert!(proposed.contains("기존 제목과 본문 보존 · 원본 파일 유지"));
                if expanded { "마지막 제목과 첫 본문 사이에 빈 제목 행 삽입 · 2900 HWPUNIT · 반복 제목 4행" }
                else if append_title { "마지막 제목과 첫 본문 사이에 빈 제목 행 삽입 · 2800 HWPUNIT · 반복 제목 3행" }
                else { "맨 위에 빈 제목 행 삽입 · 2600 HWPUNIT · 반복 제목 3행" }
            } else if three_titles {
                assert!(old.contains("마지막 제목 행: 빈 셀 · 반복 제목 3행"));
                "마지막 빈 제목 행 삭제 · 앞 제목 행 유지 · 반복 제목 2행"
            } else if last_title {
                assert!(old.contains("마지막 제목 행: 빈 셀 · 반복 제목 2행"));
                "마지막 빈 제목 행 삭제 · 앞 제목 행 유지 · 반복 제목 1행"
            } else if first_title {
                assert!(old.contains("첫 제목 행 1·2열: 빈 셀 · 반복 제목 2행"));
                "기존 둘째 제목 행을 첫 제목 행으로 유지 · 반복 제목 1행"
            } else if reverse {
                assert!(old.contains("2행 2열: 빈 셀 · 삭제 행 2800 HWPUNIT"));
                "가운데 빈 행 삭제 · 왼쪽 1–2행 병합 4800 HWPUNIT · 오른쪽 2000, 2800 HWPUNIT"
            } else if vertical {
                assert!(old.contains("1–2행 병합 · 4800 HWPUNIT"));
                "1–3행 병합 · 7600 HWPUNIT · 추가 행 2800 HWPUNIT"
            } else if deleting { "반복 제목 유지 · 첫 본문 행 삭제 (3행)" } else if repeated { "첫 본문 행 앞에 빈 행 하나 삽입 (3행)" } else { "바로 아래에 빈 행 하나 삽입 (2행)" };
            assert!(proposed.contains(expected));
            if before_selected_title && apply {
                assert_eq!(state.preview.borrow().notice(), Some("마지막 제목 행 바로 앞에 빈 제목 행을 추가했습니다."));
            }
            if vertical {
                displayed_heights = Some((old, proposed));
            }
        }
        if two_pages && case == "apply" {
            use jueony_editor_native::CellParagraph;
            let initial = editor.open_document(&original).unwrap();
            let baseline = editor.page_layout(initial, 0..2).unwrap();
            let table = baseline.pages[0].table_cells[0].table;
            assert_eq!(stamp().revision, before.revision + 1);
            let output = scratch.path().join(format!("two-page-edited.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved_bytes = std::fs::read(&output).unwrap();
            let signature: &[u8] = if format == DocumentFormat::Hwp { b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1" } else { b"PK\x03\x04" };
            assert!(saved_bytes.starts_with(signature));
            let saved = editor.open_file(output).unwrap();
            let layout = editor.page_layout(saved, 0..2).unwrap();
            assert_eq!(layout.total_pages, 2);
            let expected_headings = if two_page_leading_title && prepend_title || before_selected_title { 3 }
                else if two_page_insert || two_page_body_insert || two_page_body_delete { 2 } else { 1 };
            assert_eq!(editor.table_pagination(saved, table), Ok(TablePagination { header_rows: expected_headings, ..heading }));
            let first_heading = if two_page_leading_title && deleting { (0, "둘째제목") }
                else if two_page_leading_title { (1, "첫제목") } else { (0, "첫제목") };
            for page in &layout.pages {
                assert!(page.text.iter().any(|run| run.text == first_heading.1));
                if two_page_body_delete || two_page_leading_title && prepend_title || before_selected_title {
                    assert!(page.text.iter().any(|run| run.text == "둘째제목"));
                }
            }
            let last_body = if two_page_insert || two_page_body_insert || two_page_leading_title && prepend_title { 11 } else { 10 };
            let middle = if two_page_leading_title && prepend_title || before_selected_title { (2, "둘째제목") }
                else if two_page_body_insert || two_page_body_delete { (1, "둘째제목") }
                else if two_page_insert { (2, "처음데이터") } else { (1, "처음데이터") };
            for (row, marker) in [first_heading, middle, (last_body, "마지막데이터")] {
                if continuation_span && row == last_body {
                    // Plain cell read intentionally excludes merged representatives.
                    continue;
                }
                assert_eq!(editor.cell_paragraph(saved, CellParagraph { table, row, column: 0, paragraph: 0 }), Ok(marker));
            }
            if continuation_span {
                assert!(baseline.pages[0].merged_cells.is_empty() && layout.pages[0].merged_cells.is_empty());
                let [before_span] = baseline.pages[1].merged_cells.as_slice() else { panic!("one source span"); };
                let [saved_span] = layout.pages[1].merged_cells.as_slice() else { panic!("one saved span"); };
                let (old_row, new_row) = if deleting { (11, 10) } else { (10, 11) };
                assert_eq!((before_span.table, before_span.row, before_span.column), (table, old_row, 0));
                assert_eq!((saved_span.table, saved_span.row, saved_span.column), (table, new_row, 0));
                assert!((saved_span.bounds.x - before_span.bounds.x).abs() < 0.02);
                assert!((saved_span.bounds.width - before_span.bounds.width).abs() < 0.02);
                assert!((saved_span.bounds.height - before_span.bounds.height).abs() < 0.02);
                for (page, span) in [(&baseline.pages[1], before_span), (&layout.pages[1], saved_span)] {
                    let text = heading_frame_runs(page, span.bounds).iter()
                        .map(|run| run.text.as_str()).collect::<String>();
                    assert_eq!(text, "마지막데이터");
                }
            }
            if two_page_body_delete {
                for row in 0..=last_body {
                    if continuation_span && row == last_body { continue; }
                    let old_row = if row < 2 { row } else { row + 1 };
                    for column in 0..2 {
                        let cell = CellParagraph { table, row, column, paragraph: 0 };
                        assert_eq!(editor.cell_paragraph(saved, cell),
                            editor.cell_paragraph(initial, CellParagraph { row: old_row, ..cell }));
                        let bounds = |pages: &[jueony_editor_native::DocumentPage], row| {
                            let cell = pages.iter().flat_map(|page| &page.table_cells)
                                .find(|cell| (cell.table, cell.row, cell.column) == (table, row, column)).unwrap();
                            (cell.bounds.width, cell.bounds.height)
                        };
                        let (width, height) = bounds(&layout.pages, row);
                        let (old_width, old_height) = bounds(&baseline.pages, old_row);
                        assert!((width - old_width).abs() < 0.02 && (height - old_height).abs() < 0.02);
                    }
                }
            }
            if two_page_body_insert {
                for page in &layout.pages {
                    assert!(page.text.iter().any(|run| run.text == "둘째제목"));
                }
                for (column, marker) in [(0, "가🙂"), (1, "나😀")] {
                    let cell = CellParagraph { table, row: 2, column, paragraph: 0 };
                    assert_eq!(editor.cell_paragraph(initial, cell), Ok(marker));
                    assert_eq!(editor.cell_paragraph(saved, cell), Ok(""));
                    assert_eq!(editor.cell_paragraph(saved, CellParagraph { row: 3, ..cell }), Ok(marker));
                    let part = |page: &jueony_editor_native::DocumentPage, row| {
                        page.table_cells.iter().find(|part| (part.table, part.row, part.column) == (table, row, column))
                            .map(|part| part.bounds.height)
                    };
                    assert_eq!(part(&layout.pages[0], 2).map(|height| (height * 75.0).round() as u32), Some(1282));
                    let survivor = layout.pages.iter().find_map(|page| part(page, 3)).unwrap();
                    assert!((survivor - part(&baseline.pages[0], 2).unwrap()).abs() < 0.02);
                    assert!(part(&layout.pages[1], 2).is_none());
                }
            }
            if two_page_insert {
                for column in 0..2 {
                    assert_eq!(editor.cell_paragraph(saved, CellParagraph { table, row: 1, column, paragraph: 0 }), Ok(""));
                    let added = layout.pages[0].table_cells.iter()
                        .find(|cell| (cell.table, cell.row, cell.column) == (table, 1, column)).unwrap();
                    if before_selected_title {
                        let prior = baseline.pages[0].table_cells.iter()
                            .find(|cell| (cell.table, cell.row, cell.column) == (table, 1, column)).unwrap();
                        assert!((added.bounds.height - prior.bounds.height).abs() < 0.02);
                    } else {
                        assert_eq!((added.bounds.height * 75.0).round() as u32, 1282);
                    }
                }
            }
            if two_page_leading_title && prepend_title {
                for column in 0..2 {
                    assert_eq!(editor.cell_paragraph(saved, CellParagraph { table, row: 0, column, paragraph: 0 }), Ok(""));
                }
            }
            let verify_display = |expected: &[jueony_editor_native::DocumentPage]| {
                assert_eq!(state.preview.borrow().page().unwrap(), &expected[0]);
                menu(owner, MenuCommand::NextPage);
                assert_eq!(state.preview.borrow().page().unwrap(), &expected[1]);
                menu(owner, MenuCommand::PreviousPage);
            };
            verify_display(&layout.pages);
            menu(owner, MenuCommand::Undo);
            verify_display(&baseline.pages);
            let undone = stamp();
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp(), undone);
            menu(owner, MenuCommand::Redo);
            assert_eq!(stamp().revision, undone.revision + 1);
            verify_display(&layout.pages);
            let redone = stamp();
            menu(owner, MenuCommand::Redo);
            assert_eq!(stamp(), redone);
            let redone_copy = scratch.path().join(format!("two-page-redone.{ext}"));
            state.preview.borrow_mut().save_new_file(redone_copy.clone()).unwrap();
            let reopened = editor.open_file(redone_copy.clone()).unwrap();
            assert_eq!(editor.page_layout(reopened, 0..2).unwrap(), layout);
            let source_after = std::fs::read(&path).unwrap();
            assert_eq!(source_after, original);
            if two_page_body_insert || two_page_body_delete {
                use sha2::{Digest, Sha256};
                println!("{ext}/apply: source_sha256={:x} saved_sha256={:x} redone_sha256={:x}",
                    Sha256::digest(&source_after), Sha256::digest(&saved_bytes),
                    Sha256::digest(std::fs::read(redone_copy).unwrap()));
            }
        } else if three_titles && deleting && case == "apply" {
            use jueony_editor_native::CellParagraph;
            use sha2::{Digest, Sha256};
            let source_digest = Sha256::digest(&original);
            let initial = editor.open_document(&original).unwrap();
            let table = editor.tables(initial, fixture::BODY).unwrap()[0];
            let baseline = editor.page_layout(initial, 0..1).unwrap();
            let addresses = |row, column| CellParagraph { table, row, column, paragraph: 0 };
            let heights = |page: &jueony_editor_native::DocumentPage| {
                page.table_cells.iter().filter(|cell| cell.column == 0)
                    .map(|cell| (cell.bounds.height * 75.0).round() as u32).collect::<Vec<_>>()
            };
            assert_eq!(baseline.total_pages, 1);
            assert_eq!(baseline.pages[0].table_cells.len(), 10);
            assert_eq!(heights(&baseline.pages[0]), [2600, 2700, 2800, 2900, 3000]);
            assert_eq!(editor.table_pagination(initial, table), Ok(TablePagination { header_rows: 3, ..heading }));
            for column in 0..2 { assert_eq!(editor.cell_paragraph(initial, addresses(2, column)), Ok("")); }
            assert_eq!(stamp().revision, before.revision + 1);
            let output = scratch.path().join(format!("three-title-deleted.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            if format == DocumentFormat::Hwp {
                assert!(std::fs::read(&output).unwrap().starts_with(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"));
            }
            let saved = editor.open_file(output).unwrap();
            let layout = editor.page_layout(saved, 0..1).unwrap();
            assert_eq!(layout.total_pages, 1);
            assert_eq!(editor.table_pagination(saved, table), Ok(heading));
            assert_eq!(layout.pages[0].table_cells.len(), 8);
            assert_eq!(heights(&layout.pages[0]), [2600, 2700, 2900, 3000]);
            for (row, old_row) in [0, 1, 3, 4].into_iter().enumerate() {
                for column in 0..2 {
                    let label = format!("검수{old_row}{column}");
                    assert_eq!(editor.cell_paragraph(initial, addresses(old_row, column)), Ok(label.as_str()));
                    assert_eq!(editor.cell_paragraph(saved, addresses(row as u16, column)), Ok(label.as_str()));
                }
            }
            assert_eq!(state.preview.borrow().page().unwrap(), &layout.pages[0]);
            menu(owner, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page().unwrap(), &baseline.pages[0]);
            let undone = stamp();
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp(), undone);
            menu(owner, MenuCommand::Redo);
            assert_eq!(stamp().revision, undone.revision + 1);
            assert_eq!(state.preview.borrow().page().unwrap(), &layout.pages[0]);
            let redone = stamp();
            menu(owner, MenuCommand::Redo);
            assert_eq!(stamp(), redone);
            let output = scratch.path().join(format!("three-title-redone.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved_again = editor.open_file(output).unwrap();
            assert_eq!(editor.page_layout(saved_again, 0..1).unwrap(), layout);
            assert_eq!(editor.table_pagination(saved_again, table), Ok(heading));
            let source_after = std::fs::read(&path).unwrap();
            assert_eq!(Sha256::digest(&source_after), source_digest);
            assert_eq!(source_after, original);
        } else if matches!(case, "apply" | "apply-expanded" | "apply-heading-span" | "apply-two-heading-spans") && (first_title || at_end_of_titles) {
            assert_eq!(stamp().revision, before.revision + 1);
            let initial = editor.open_document(&original).unwrap();
            let baseline = editor.page_layout(initial, 0..1).unwrap();
            let table = editor.tables(initial, fixture::BODY).unwrap()[0];
            let output = scratch.path().join(format!("title-remaining-{case}.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            let layout = editor.page_layout(saved, 0..1).unwrap();
            assert_eq!(layout.total_pages, 1);
            assert_eq!(editor.table_pagination(saved, table), Ok(TablePagination {
                header_rows: if expanded || three_titles { 4 } else if insert_title { 3 } else { 1 }, ..heading
            }));
            if merged_last_title {
                let [old] = baseline.pages[0].merged_cells.as_slice() else { panic!("one source title span") };
                let [new] = layout.pages[0].merged_cells.as_slice() else { panic!("one surviving title span") };
                assert_eq!((old.table, old.row, old.column), (table, 1, 0));
                assert_eq!((new.table, new.row, new.column), (table, 2, 0));
                for (actual, prior) in [(new.bounds.x, old.bounds.x), (new.bounds.width, old.bounds.width),
                    (new.bounds.height, old.bounds.height), (new.bounds.y, old.bounds.y + 2600.0 / 75.0)] {
                    assert!((actual - prior).abs() < 0.02);
                }
                for (page, bounds) in [(&baseline.pages[0], old.bounds), (&layout.pages[0], new.bounds)] {
                    let runs = heading_frame_runs(page, bounds);
                    assert_eq!(runs.into_iter().map(|run| run.text.as_str()).collect::<String>(), "제목 둘");
                }
                let coordinates = layout.pages[0].table_cells.iter().map(|cell| (cell.table, cell.row, cell.column));
                let expected = [0, 1, 3, 4].into_iter().flat_map(|row| [(table, row, 0), (table, row, 1)]);
                assert!(coordinates.eq(expected));
            } else if heading_span {
                let merged = &layout.pages[0].merged_cells;
                assert_eq!(merged.len(), if two_spans { 2 } else { 1 });
                assert_eq!(*merged, baseline.pages[0].merged_cells);
                let markers: &[&str] = if two_spans { &["검수00", "검수10"] } else { &["한😀"] };
                for (row, (cell, &marker)) in merged.iter().zip(markers).enumerate() {
                    assert_eq!((cell.table, cell.row, cell.column), (table, row as u16, 0));
                    assert_eq!(cell.bounds.width, layout.pages[0].tables[0].width);
                    let target = jueony_editor_native::CellParagraph { table, row: cell.row, column: cell.column, paragraph: 0 };
                    let before = heading_frame_runs(&baseline.pages[0], cell.bounds);
                    let after = heading_frame_runs(&layout.pages[0], cell.bounds);
                    let text = |runs: &[&jueony_editor_native::PageTextRun]| {
                        runs.iter().map(|run| run.text.as_str()).collect::<String>()
                    };
                    println!("{ext}/{case}: {target:?} original={before:?} reopened={after:?}");
                    assert_eq!(text(&before), marker);
                    assert_eq!(text(&after), marker);
                    assert_eq!(after, before, "text geometry and formatting in {target:?}");
                }
            } else {
                assert!(layout.pages[0].merged_cells.is_empty());
            }
            if !merged_last_title {
                assert_eq!(layout.pages[0].table_cells.len(),
                    if heading_span { 8 } else if expanded { 18 } else if three_titles { 12 } else if insert_title { 10 } else { 6 });
            }
            let columns = if expanded && !two_spans { 3 } else { 2 };
            if insert_title {
                let units = |height: f64| (height * 75.0).round() as u32;
                let mut bands: Vec<_> = layout.pages[0].merged_cells.iter().chain(&layout.pages[0].table_cells)
                    .filter(|cell| cell.column == 0).collect();
                bands.sort_by_key(|cell| cell.row);
                let heights: Vec<_> = bands.into_iter().map(|cell| units(cell.bounds.height)).collect();
                let expected: &[u32] = if expanded { &[2600, 2700, 2800, 2900, 2900, 3000] }
                    else if three_titles { &[2600, 2700, 2800, 2800, 2900, 3000] }
                    else if merged_last_title { &[2600, 2600, 2700, 2800, 2900] }
                    else if before_selected_title { &[2600, 2700, 2700, 2800, 2900] }
                    else if append_title { &[2600, 2700, 2800, 2800, 2900] }
                    else { &[2600, 2600, 2700, 2800, 2900] };
                assert_eq!(heights, expected);
                for column in 0..columns {
                    let cell = jueony_editor_native::CellParagraph { table, row: selected_row, column, paragraph: 0 };
                    assert_eq!(editor.cell_paragraph(saved, cell), Ok(""));
                }
            }
            for row in 0..if expanded || three_titles { 5 } else if insert_title { 4 } else { 3 } {
                for column in 0..columns {
                    if heading_span && row < if two_spans { 2 } else { 1 } { continue; }
                    if merged_last_title && row == 1 { continue; }
                    let cell = jueony_editor_native::CellParagraph { table, row, column, paragraph: 0 };
                    let (before_row, after_row) = if insert_title { (row, row + u16::from(row >= selected_row)) } else if last_title && row == 0 { (0, 0) } else { (row + 1, row) };
                    assert_eq!(editor.cell_paragraph(saved, jueony_editor_native::CellParagraph { row: after_row, ..cell }),
                        editor.cell_paragraph(initial, jueony_editor_native::CellParagraph { row: before_row, ..cell }));
                }
            }
            if last_title {
                let old = &baseline.pages[0];
                let new = &layout.pages[0];
                let removed = old.table_cells.iter().find(|cell| (cell.row, cell.column) == (1, 0)).unwrap();
                assert_eq!((old.tables[0].x, old.tables[0].y, old.tables[0].width),
                    (new.tables[0].x, new.tables[0].y, new.tables[0].width));
                assert!((old.tables[0].height - new.tables[0].height - removed.bounds.height).abs() < 0.01);
                for cell in &layout.pages[0].table_cells {
                    let original_row = if cell.row == 0 { 0 } else { cell.row + 1 };
                    let previous = baseline.pages[0].table_cells.iter()
                        .find(|prior| (prior.row, prior.column) == (original_row, cell.column)).unwrap();
                    assert!((cell.bounds.height - previous.bounds.height).abs() < 0.01);
                    assert!((cell.bounds.width - previous.bounds.width).abs() < 0.01);
                }
            }
            assert_eq!(&layout.pages[0], state.preview.borrow().page().unwrap());
            menu(owner, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page().unwrap(), &baseline.pages[0]);
            let undone = stamp();
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp(), undone);
            if expanded || heading_span || last_title || before_selected_title {
                menu(owner, MenuCommand::Redo);
                assert_eq!(stamp().revision, undone.revision + 1);
                assert_eq!(state.preview.borrow().page().unwrap(), &layout.pages[0]);
                let redone = stamp();
                menu(owner, MenuCommand::Redo);
                assert_eq!(stamp(), redone);
                let output = scratch.path().join(format!("title-redone-{case}.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let saved_again = editor.open_file(output).unwrap();
                assert_eq!(editor.page_layout(saved_again, 0..1).unwrap(), layout);
                assert_eq!(editor.table_pagination(saved_again, table), editor.table_pagination(saved, table));
                if last_title {
                    for row in 0..3 {
                        for column in 0..2 {
                            let cell = jueony_editor_native::CellParagraph { table, row, column, paragraph: 0 };
                            assert_eq!(editor.cell_paragraph(saved_again, cell), editor.cell_paragraph(saved, cell));
                        }
                    }
                }
                println!("{ext}/{case}: same-format reopen, single Undo and Redo verified");
            } else if insert_title {
                println!("{ext}: three repeated title rows, all eight surviving cells and single Undo verified");
            } else {
                println!("{ext}: two title rows became one; all six surviving cells and single Undo verified");
            }
        } else if case == "apply" && vertical {
            assert_eq!(stamp().revision, before.revision + 1);
            let version = editor.open_document(&original).unwrap();
            let baseline = editor.page_layout(version, 0..1).unwrap();
            let output = scratch.path().join(format!("vertical-saved.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            let layout = editor.page_layout(saved, 0..1).unwrap();
            let page = &layout.pages[0];
            let old = &baseline.pages[0];
            let units = |height: f64| (height * 75.0).round() as u32;
            assert_eq!(layout.total_pages, 1);
            let row_heights = page.table_cells.iter().map(|part| units(part.bounds.height)).collect::<Vec<_>>();
            assert_eq!(row_heights, if reverse { &[2000, 2800][..] } else { &[2000, 2800, 2800][..] });
            assert_eq!(units(page.merged_cells[0].bounds.height), if reverse { 4800 } else { 7600 });
            let (before_text, after_text) = displayed_heights.unwrap();
            let original_height = units(old.merged_cells[0].bounds.height);
            let merged_height = units(page.merged_cells[0].bounds.height);
            let row_height = units(if reverse { &old.table_cells } else { &page.table_cells }.iter()
                .find(|part| (part.row, part.column) == (1, 1)).unwrap().bounds.height);
            if reverse {
                assert!(before_text.contains(&format!("삭제 행 {row_height} HWPUNIT")));
                assert!(before_text.contains(&format!("왼쪽 1–3행 병합 {original_height} HWPUNIT")));
                assert!(after_text.contains(&format!("왼쪽 1–2행 병합 {merged_height} HWPUNIT · 오른쪽 {}, {} HWPUNIT", row_heights[0], row_heights[1])));
            } else {
                assert!(before_text.contains(&format!("1–2행 병합 · {original_height} HWPUNIT")));
                assert!(after_text.contains(&format!("1–3행 병합 · {merged_height} HWPUNIT · 추가 행 {row_height} HWPUNIT")));
            }
            println!("{ext}: review matched reopened heights {original_height} → {merged_height}, selected row {row_height}");
            assert_eq!((page.tables[0].x, page.tables[0].y, page.tables[0].width), (old.tables[0].x, old.tables[0].y, old.tables[0].width));
            let lower = jueony_editor_native::CellParagraph { table: page.table_cells[0].table,
                row: if reverse { 1 } else { 2 }, column: 1, paragraph: 0 };
            assert_eq!(editor.cell_paragraph(saved, lower), editor.cell_paragraph(version,
                jueony_editor_native::CellParagraph { row: if reverse { 2 } else { 1 }, ..lower }));
            assert_eq!(if reverse { editor.cell_paragraph(version, lower) } else {
                editor.cell_paragraph(saved, jueony_editor_native::CellParagraph { row: 1, ..lower })
            }, Ok(""));
            let content = |page: &jueony_editor_native::DocumentPage| page.text.iter()
                .map(|run| (run.text.clone(), run.font_family.clone(), run.font_size, run.font_weight, run.font_slant, run.underline))
                .collect::<Vec<_>>();
            assert_eq!(content(page), content(old));
            menu(owner, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page().unwrap(), old);
            let undone = stamp();
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp(), undone);
        } else if case == "apply" {
            assert_eq!(stamp().revision, before.revision + 1);
            let initial = editor.open_document(&original).unwrap();
            let table = editor.tables(initial, fixture::BODY).unwrap()[0];
            let cell = jueony_editor_native::CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            let baseline = editor.page_layout(initial, 0..1).unwrap();
            let original_cells = if repeated { 8 } else { 4 };
            let phases = if repeated { &["changed", "undo", "redo", "restored"][..] } else { &["changed", "undo"][..] };
            for &phase in phases {
                match phase {
                    "undo" | "restored" => menu(owner, MenuCommand::Undo),
                    "redo" => menu(owner, MenuCommand::Redo),
                    _ => {}
                }
                let changed = matches!(phase, "changed" | "redo");
                let cells = match (changed, deleting) {
                    (true, true) => original_cells - 2,
                    (true, false) => original_cells + 2,
                    (false, _) => original_cells,
                };
                let output = scratch.path().join(format!("{case}-{phase}.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let version = editor.open_file(output).unwrap();
                let layout = editor.page_layout(version, 0..1).unwrap();
                assert_eq!(layout.total_pages, 1);
                assert_eq!(layout.pages[0].table_cells.len(), cells);
                assert!(layout.pages[0].table_cells.iter().all(|cell| cell.table == table));
                assert_eq!(editor.cell_paragraph(version, cell), Ok("한😀"));
                let insertion_row = if repeated { 2 } else { 1 };
                let neighbor_row = insertion_row + u16::from(changed && !deleting);
                if repeated {
                    assert_eq!(editor.table_pagination(version, table), Ok(heading));
                    assert_eq!(editor.cell_paragraph(version, jueony_editor_native::CellParagraph { row: 1, column: 1, ..cell }), Ok("제목 둘"));
                    if changed && deleting {
                        assert_eq!(editor.cell_paragraph(version, jueony_editor_native::CellParagraph { row: neighbor_row, ..cell }), Ok("본문 끝"));
                        assert!(!layout.pages[0].text.iter().any(|run| run.text.contains("본문 첫 행") || run.text.contains("아래 이웃")));
                    } else {
                        assert_eq!(editor.cell_paragraph(version, jueony_editor_native::CellParagraph { row: neighbor_row, ..cell }), Ok("본문 첫 행"));
                        assert_eq!(editor.cell_paragraph(version, jueony_editor_native::CellParagraph { row: neighbor_row + 1, ..cell }), Ok("본문 끝"));
                    }
                }
                if !changed || !deleting {
                    assert_eq!(editor.cell_paragraph(version, jueony_editor_native::CellParagraph {
                        row: neighbor_row, column: 1, ..cell
                    }), Ok("아래 이웃"));
                }
                if changed && !deleting {
                    for column in 0..2 {
                        assert_eq!(editor.cell_paragraph(version, jueony_editor_native::CellParagraph {
                            row: insertion_row, column, ..cell
                        }), Ok(""));
                    }
                }
                for original in &baseline.pages[0].table_cells {
                    let row = if changed && deleting {
                        match original.row.cmp(&insertion_row) {
                            std::cmp::Ordering::Equal => continue,
                            std::cmp::Ordering::Greater => original.row - 1,
                            std::cmp::Ordering::Less => original.row,
                        }
                    } else {
                        original.row + u16::from(changed && original.row >= insertion_row)
                    };
                    let actual = layout.pages[0].table_cells.iter()
                        .find(|cell| cell.row == row && cell.column == original.column).unwrap();
                    if repeated {
                        assert_eq!(actual.bounds.x, original.bounds.x);
                        if !changed || original.row < insertion_row {
                            assert_eq!(actual.bounds.y, original.bounds.y);
                        }
                        let paragraph = jueony_editor_native::CellParagraph { row, column: original.column, ..cell };
                        let previous = jueony_editor_native::CellParagraph { row: original.row, ..paragraph };
                        assert_eq!(editor.cell_paragraph(version, paragraph), editor.cell_paragraph(initial, previous));
                    }
                    assert_eq!((actual.bounds.width * 75.0).round(), (original.bounds.width * 75.0).round());
                    assert_eq!((actual.bounds.height * 75.0).round(), (original.bounds.height * 75.0).round());
                }
            }
            let undone = stamp();
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp(), undone);
        } else {
            assert_eq!(stamp(), active);
            if case == "stale-across-boundary" || ((vertical || at_end_of_titles || two_page_body_insert || continuation_span) && matches!(case, "stale" | "tab")) {
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), active);
                assert!(!state.preview.borrow().has_unsaved_changes());
            }
        }
        if matches!(case, "readonly-late" | "identity" | "workspace-late" | "workspace-switch" | "file-lock" | "tsf" | "post-tsf" | "decline") {
            menu(owner, MenuCommand::Undo);
            assert_eq!(stamp(), before);
            assert!(!state.preview.borrow().has_unsaved_changes());
            println!("{ext}/{case}: no edit and original and Undo retained");
        }
        if case == "readonly-late" { std::fs::set_permissions(&path, permissions).unwrap(); }
        if case == "workspace-late" {
            let profile: &std::path::Path = if repeated { &protected_profile } else { scratch.path() };
            FIXTURE.with_borrow_mut(|fixture| fixture.as_mut().unwrap().directory = profile.to_owned());
            mutations.protect_file(&relative, false).unwrap();
        }
        if case == "workspace-switch" {
            WorkspaceStore::open(&protected_profile).unwrap().apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        }
        assert!(std::fs::read(path).unwrap() == original);
        if repeated { println!("{ext}/{case}: passed"); }
    }
    FIXTURE.take();
}

fn heading_frame_runs(
    page: &jueony_editor_native::DocumentPage, bounds: jueony_editor_native::PageRect,
) -> Vec<&jueony_editor_native::PageTextRun> {
    const TOLERANCE: f64 = 0.02;
    page.text.iter().filter(|run| {
        !run.text.is_empty() && run.baseline_y >= bounds.y && run.baseline_y < bounds.y + bounds.height
            && run.bounds.x >= bounds.x - TOLERANCE
            && run.bounds.x + run.bounds.width <= bounds.x + bounds.width + TOLERANCE
    }).collect()
}

fn expanded_title_fixture(
    editor: &mut jueony_editor_native::Jueony,
    format: DocumentFormat,
    heading: jueony_editor_native::TablePagination,
    columns: u16,
) -> Vec<u8> {
    expanded_title_fixture_with_blank(editor, format, heading, columns, &[])
}

fn expanded_title_fixture_with_blank(
    editor: &mut jueony_editor_native::Jueony,
    format: DocumentFormat,
    heading: jueony_editor_native::TablePagination,
    columns: u16,
    blank_rows: &[u16],
) -> Vec<u8> {
    use jueony_editor_native::{CellParagraph, CellTextRange, PageLength, Paragraph, ReplaceCellText, TextPosition};
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let created = editor.insert_table_with_width(blank, at, 5, columns, PageLength(18000)).unwrap();
    let mut version = created.version;
    for (row, height) in [2600, 2700, 2800, 2900, 3000].into_iter().enumerate() {
        let row = row as u16;
        let cell = CellParagraph { table: created.table, row, column: 0, paragraph: 0 };
        let (width, _) = editor.table_cell_size(version, cell).unwrap();
        version = editor.set_table_cell_size(version, cell, (width, PageLength(height))).unwrap();
        if blank_rows.contains(&row) { continue; }
        for column in 0..columns {
            version = editor.replace_cell_text(ReplaceCellText {
                version,
                range: CellTextRange { paragraph: CellParagraph { column, ..cell }, bytes: 0..0 },
                replacement: &format!("검수{row}{column}"),
            }).unwrap().version;
        }
    }
    version = editor.set_table_pagination(version, created.table, jueony_editor_native::TablePagination {
        header_rows: 3, ..heading
    }).unwrap();
    let bytes = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let exact = crate::window::window_table_cell_size::tests::rewrite_table_fixture(&bytes, |mut xml| {
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let table = tree.descendants().find(|node| node.tag_name().name() == "tbl").unwrap();
        let height = table.children().find(|node| node.tag_name().name() == "sz").unwrap()
            .attribute_node("height").unwrap().range_value();
        xml.replace_range(height, "14000");
        xml
    });
    let version = editor.open_document(&exact).unwrap();
    editor.encode_document(version, format).unwrap()
}

fn merged_heading_fixture(
    editor: &mut jueony_editor_native::Jueony,
    version: jueony_editor_native::DocumentVersion,
    format: DocumentFormat,
    merged_rows: std::ops::Range<usize>,
) -> Vec<u8> {
    let bytes = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let merged = crate::window::window_table_cell_size::tests::rewrite_table_fixture(&bytes, |mut xml| {
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let table = tree.descendants().find(|node| node.tag_name().name() == "tbl").unwrap();
        let mut edits = Vec::new();
        for row in table.children().filter(|node| node.tag_name().name() == "tr")
            .skip(merged_rows.start).take(merged_rows.len()) {
            let cells = row.children().filter(|node| node.tag_name().name() == "tc").collect::<Vec<_>>();
            let [left, right] = cells.as_slice() else { panic!("expected two title cells"); };
            let span = left.children().find(|node| node.tag_name().name() == "cellSpan").unwrap()
                .attribute_node("colSpan").unwrap().range_value();
            let width = |cell: roxmltree::Node<'_, '_>| {
                let attr = cell.children().find(|node| node.tag_name().name() == "cellSz")
                    .unwrap().attribute_node("width").unwrap();
                (attr.range_value(), attr.value().parse::<u32>().unwrap())
            };
            let (left_range, left_width) = width(*left);
            let total = (left_width + width(*right).1).to_string();
            edits.extend([(span, "2".to_owned()), (left_range, total), (right.range(), String::new())]);
        }
        edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
        for (range, replacement) in edits {
            xml.replace_range(range, &replacement);
        }
        xml
    });
    let version = editor.open_document(&merged).unwrap();
    editor.encode_document(version, format).unwrap()
}
