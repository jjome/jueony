use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentVersion, Jueony, Paragraph, ReplaceCellText, ReplaceText,
    TextPosition, TextRange, open,
};
use std::fmt::Debug;
use std::path::Path;
use std::process::ExitCode;

const TITLE: &str = "한글 문서 작성과 출력 비교";
const FIRST: Paragraph = Paragraph { section: 0, index: 0 };

fn checked<T, E: Debug>(result: Result<T, E>, operation: &str) -> Result<T, String> {
    result.map_err(|error| format!("Could not {operation} ({error:?})."))
}

fn add_paragraph(
    editor: &mut Jueony,
    version: DocumentVersion,
    paragraph: Paragraph,
    text: &str,
) -> Result<(DocumentVersion, Paragraph), String> {
    let written = checked(editor.replace_text(ReplaceText {
        version,
        range: TextRange { paragraph, bytes: 0..0 },
        replacement: text,
    }), "write body paragraph")?;
    let next = checked(editor.split_paragraph(
        written,
        TextPosition { paragraph, byte: text.len() },
    ), "insert paragraph break")?;
    Ok((next.version, next.caret.paragraph))
}

fn write_case(directory: &Path) -> Result<(), String> {
    let directory = checked(directory.canonicalize(), "open fixture directory")?;
    if !directory.is_dir() {
        return Err("The argument must be an existing output directory.".into());
    }
    for extension in ["hwp", "hwpx", "pdf"] {
        let target = directory.join(format!("authoring-case.{extension}"));
        if checked(target.try_exists(), "check fixture output")? {
            return Err(format!("The output already exists at {}.", target.display()));
        }
    }
    let mut editor = open();
    let mut version = checked(editor.create_document(), "create blank A4")?;
    let mut paragraph = FIRST;
    (version, paragraph) = add_paragraph(&mut editor, version, paragraph, TITLE)?;
    for index in 1..=44 {
        let line = format!("{index:02} 업무 계획과 결과를 확인했습니다.");
        (version, paragraph) = add_paragraph(&mut editor, version, paragraph, &line)?;
    }
    version = checked(editor.insert_table(
        version,
        TextPosition { paragraph, byte: 0 },
        2,
        2,
    ), "insert table")?;
    let tables = checked(editor.tables(version, paragraph), "resolve inserted table")?;
    let [table] = tables.as_slice() else {
        return Err("Expected one table in the last paragraph.".into());
    };
    for (row, column, replacement) in [
        (0, 0, "항목"), (0, 1, "검수 결과"), (1, 0, "문서 저장"), (1, 1, "확인 완료"),
    ] {
        let address = CellParagraph { table: *table, row, column, paragraph: 0 };
        version = checked(editor.replace_cell_text(ReplaceCellText {
            version,
            range: CellTextRange { paragraph: address, bytes: 0..0 },
            replacement,
        }), "edit table cell")?.version;
    }

    let pages = checked(editor.page_layout(version, 0..0), "read page count")?.total_pages;
    if pages != 2 {
        return Err(format!("Expected two automatically paginated pages, received {pages}."));
    }
    for extension in ["hwp", "hwpx"] {
        let path = directory.join(format!("authoring-case.{extension}"));
        checked(editor.save_new_file(version, path.clone()), "save authoring fixture")?;
        let reopened = checked(editor.open_file(path), "reopen authored document")?;
        let title = checked(editor.paragraph(reopened, FIRST), "read reopened title")?;
        let reopened_pages = checked(editor.page_layout(reopened, 0..0), "read reopened page count")?.total_pages;
        let tables = checked(editor.tables(reopened, paragraph), "read reopened table address")?;
        let [table] = tables.as_slice() else {
            return Err(format!("The reopened {extension} document has no matching table."));
        };
        let address = CellParagraph { table: *table, row: 1, column: 1, paragraph: 0 };
        let cell = checked(editor.cell_paragraph(reopened, address), "read reopened table text")?;
        if title != TITLE || reopened_pages != pages || cell != "확인 완료" {
            return Err(format!("The reopened {extension} document changed its title, page count or table text."));
        }
        checked(editor.close_document(reopened), "close verified document")?;
    }
    checked(editor.export_new_pdf(version, 0..pages, directory.join("authoring-case.pdf")), "export PDF")?;
    println!("pages={pages} fixture=authoring-case");
    Ok(())
}

fn main() -> ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    let Some(directory) = arguments.next() else {
        eprintln!("Usage: authoring_case <empty-output-directory>");
        return ExitCode::FAILURE;
    };
    if arguments.next().is_some() {
        eprintln!("Usage: authoring_case <empty-output-directory>");
        return ExitCode::FAILURE;
    }
    match write_case(Path::new(&directory)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
