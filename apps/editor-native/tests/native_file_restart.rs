use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentFormat, DocumentVersion, FileError, Jueony, Paragraph,
    ReplaceCellText, ReplaceText, TextPosition, TextRange, open,
};
use std::{
    env, fs,
    io::Write,
    path::Path,
    process::Command,
    thread,
    time::{Duration, Instant},
};

const CASE: &str = "korean_a4_document_survives_a_new_process";
const PHASE: &str = "JUEONY_NATIVE_FILE_RESTART_TEST_PHASE";
const DIRECTORY: &str = "JUEONY_NATIVE_FILE_RESTART_TEST_DIRECTORY";
const SCRATCH_PREFIX: &str = "jueony-native-file-restart-";
const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const TABLE: Paragraph = Paragraph { section: 0, index: 1 };
const BODY_TEXT: &str = "한글 행정 문서 검증";
const CELL_TEXT: &str = "담당 부서와 검토 결과";
const FILES: [(&str, DocumentFormat); 2] = [
    ("업무 문서.hwp", DocumentFormat::Hwp),
    ("업무 문서.hwpx", DocumentFormat::Hwpx),
];

#[test]
fn korean_a4_document_survives_a_new_process() {
    if let Ok(phase) = env::var(PHASE) {
        let directory = env::var_os(DIRECTORY).unwrap();
        let directory = Path::new(&directory);
        assert!(directory.is_absolute());
        assert!(directory.file_name().unwrap().to_str().unwrap().starts_with(SCRATCH_PREFIX));
        let witness = match phase.as_str() {
            "write" => {
                author_and_save(directory);
                "write.ok"
            }
            "read" => {
                reopen_and_verify(directory);
                "read.ok"
            }
            _ => panic!("unexpected restart test phase {phase}"),
        };
        fs::OpenOptions::new().write(true).create_new(true).open(directory.join(witness))
            .unwrap().write_all(&std::process::id().to_le_bytes()).unwrap();
        return;
    }

    let scratch = tempfile::Builder::new().prefix(SCRATCH_PREFIX).tempdir().unwrap();
    let deadline = Instant::now() + Duration::from_secs(40);
    run_child(scratch.path(), "write", deadline);
    for (name, _) in FILES {
        assert!(scratch.path().join(name).is_file());
    }
    run_child(scratch.path(), "read", deadline);
}

fn run_child(directory: &Path, phase: &str, deadline: Instant) {
    let mut child = Command::new(env::current_exe().unwrap())
        .args(["--exact", CASE])
        .env(PHASE, phase)
        .env(DIRECTORY, directory)
        .spawn()
        .unwrap();
    let pid = child.id();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success(), "restart {phase} child failed: {status}");
            assert_eq!(fs::read(directory.join(format!("{phase}.ok"))).unwrap(), pid.to_le_bytes());
            return;
        }
        if Instant::now() >= deadline {
            child.kill().expect("could not terminate the test-owned child");
            panic!("restart {phase} child timed out");
        }
        thread::sleep(Duration::from_millis(25));
    }
}

fn author_and_save(directory: &Path) {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let body = editor.replace_text(ReplaceText {
        version: blank,
        range: TextRange { paragraph: BODY, bytes: 0..0 },
        replacement: BODY_TEXT,
    }).unwrap();
    let split = editor.split_paragraph(body, TextPosition { paragraph: BODY, byte: BODY_TEXT.len() }).unwrap();
    assert_eq!(split.caret.paragraph, TABLE);
    let table = editor.insert_table(split.version, split.caret, 2, 2).unwrap();
    let address = first_cell(&editor, table);
    let edit = editor.replace_cell_text(ReplaceCellText {
        version: table,
        range: CellTextRange { paragraph: address, bytes: 0..0 },
        replacement: CELL_TEXT,
    }).unwrap();

    let mut saved = Vec::new();
    for (name, format) in FILES {
        let path = directory.join(name);
        let receipt = editor.save_new_file(edit.version, path.clone()).unwrap();
        assert_eq!(receipt.version, edit.version);
        assert_eq!(receipt.format, format);
        assert_eq!(receipt.path, path);
        saved.push((path.clone(), fs::read(path).unwrap()));
    }
    for (path, original) in saved {
        assert_eq!(fs::read(path).unwrap(), original);
    }
}

fn reopen_and_verify(directory: &Path) {
    let mut editor = open();
    for (name, _) in FILES {
        let path = directory.join(name);
        let original = fs::read(&path).unwrap();
        let version = editor.open_file(path.clone())
            .unwrap_or_else(|error| panic!("Could not reopen {name}. {error:?}"));
        assert_eq!(version.revision, 0);
        assert_eq!(editor.paragraph(version, BODY).unwrap(), BODY_TEXT);
        let address = first_cell(&editor, version);
        assert_eq!(editor.cell_paragraph(version, address).unwrap(), CELL_TEXT);
        assert_eq!(editor.cell_paragraph(version, CellParagraph { column: 1, ..address }).unwrap(), "");

        let layout = editor.page_layout(version, 0..1).unwrap();
        assert_eq!(layout.total_pages, 1);
        let page = &layout.pages[0];
        assert_eq!(page.index, 0);
        assert_eq!(page.tables.len(), 1);
        let dimensions_mm = (page.size.width * 25.4 / 96.0, page.size.height * 25.4 / 96.0);
        assert!(
            (dimensions_mm.0 - 210.0).abs() < 0.1 && (dimensions_mm.1 - 297.0).abs() < 0.1,
            "{name} did not reopen at A4 size. {dimensions_mm:?} mm"
        );

        assert_eq!(editor.save_new_file(version, path.clone()), Err(FileError::TargetExists));
        assert_eq!(fs::read(path).unwrap(), original);
    }
}

fn first_cell(editor: &Jueony, version: DocumentVersion) -> CellParagraph {
    let tables = editor.tables(version, TABLE).unwrap();
    assert_eq!(tables.len(), 1);
    CellParagraph { table: tables[0], row: 0, column: 0, paragraph: 0 }
}
