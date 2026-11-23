use jueony_editor_native::{
    CellParagraph, CellTextRange, HeaderFooterKind, HeaderFooterPages, Paragraph,
    ReplaceCellText, ReplaceHeaderFooterText, ReplaceText, TextPosition, TextRange, open,
};
use std::{path::Path, process::ExitCode};

const TITLE: &str = "출시 검수 본문 Alpha";
const HEADER: &str = "출시 검수 머리말 Bravo";
const CELLS: [&str; 4] = ["항목 Charlie", "결과 Delta", "저장 Echo", "확인 Foxtrot"];

fn body(index: usize) -> String {
    if index == 0 {
        TITLE.into()
    } else {
        format!("본문 {index:02} 문서 배치 확인")
    }
}

fn describe(error: impl std::fmt::Debug) -> String {
    format!("{error:?}")
}

fn verify(directory: &Path) -> Result<(), String> {
    std::fs::create_dir(directory).map_err(describe)?;
    let directory = directory.canonicalize().map_err(describe)?;
    let mut editor = open();
    let mut version = editor.create_document().map_err(describe)?;
    let mut table_anchor = Paragraph { section: 0, index: 0 };
    for index in 0..=44 {
        let text = body(index);
        version = editor.replace_text(ReplaceText {
            version,
            range: TextRange { paragraph: table_anchor, bytes: 0..0 },
            replacement: &text,
        }).map_err(describe)?;
        let split = editor.split_paragraph(version, TextPosition {
            paragraph: table_anchor,
            byte: text.len(),
        }).map_err(describe)?;
        version = split.version;
        table_anchor = split.caret.paragraph;
    }
    version = editor.insert_table(version, TextPosition { paragraph: table_anchor, byte: 0 }, 2, 2).map_err(describe)?;
    let [table] = editor.tables(version, table_anchor).map_err(describe)?[..] else {
        return Err("Expected one authored table".into());
    };
    for (index, replacement) in CELLS.into_iter().enumerate() {
        let paragraph = CellParagraph {
            table, row: (index / 2) as u16, column: (index % 2) as u16, paragraph: 0,
        };
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
        }).map_err(describe)?.version;
    }
    let header = editor
        .create_header_footer(version, 0, HeaderFooterKind::Header, HeaderFooterPages::All)
        .map_err(|error| format!("Create running header: {error:?}"))?;
    version = editor
        .replace_header_footer_text(ReplaceHeaderFooterText {
            version: header.version,
            address: header.address,
            bytes: 0..0,
            replacement: HEADER,
        })
        .map_err(|error| format!("Write running header: {error:?}"))?;

    for extension in ["hwp", "hwpx"] {
        editor
            .save_new_file(version, directory.join(format!("a4.{extension}")))
            .map_err(|error| format!("{extension}: save fixture: {error:?}"))?;
    }
    for extension in ["hwp", "hwpx"] {
        let reopened = editor
            .open_file(directory.join(format!("a4.{extension}")))
            .map_err(|error| format!("{extension}: reopen fixture: {error:?}"))?;
        for index in 0..=44 {
            let paragraph = Paragraph { section: 0, index };
            if editor.paragraph(reopened, paragraph).map_err(describe)? != body(index) {
                return Err(format!("{extension}: changed body paragraph {index}"));
            }
        }
        let [header] = editor.header_footers(reopened, 0).map_err(describe)?[..] else {
            return Err(format!("{extension}: expected one reopened header"));
        };
        if header.kind != HeaderFooterKind::Header || header.pages != HeaderFooterPages::All
            || editor.header_footer_text(reopened, header).map_err(describe)? != HEADER
        {
            return Err(format!("{extension}: changed header"));
        }
        let [table] = editor.tables(reopened, table_anchor).map_err(describe)?[..] else {
            return Err(format!("{extension}: expected one reopened table"));
        };
        for (index, expected) in CELLS.into_iter().enumerate() {
            let paragraph = CellParagraph {
                table, row: (index / 2) as u16, column: (index % 2) as u16, paragraph: 0,
            };
            if editor.cell_paragraph(reopened, paragraph).map_err(describe)? != expected {
                return Err(format!("{extension}: changed table cell {index}"));
            }
        }
        let layout = editor.page_layout(reopened, 0..2).map_err(describe)?;
        if layout.total_pages != 2
            || layout.pages.iter().any(|page| {
                (page.size.width - 595.28 / 0.75).abs() > 0.1
                    || (page.size.height - 841.86 / 0.75).abs() > 0.1
            })
            || layout.pages.len() != 2
            || !layout.pages[0].tables.is_empty()
            || layout.pages[1].tables.len() != 1
            || layout.pages[1].table_cells.len() != 4
        {
            return Err(format!("{extension}: changed A4 pagination or table layout"));
        }
        editor
            .export_new_pdf(reopened, 0..2, directory.join(format!("a4-{extension}.pdf")))
            .map_err(|error| format!("{extension}: export reopened fixture to PDF: {error:?}"))?;
        println!("{extension}: two A4 pages, 45 body paragraphs, one header, four cells");
        editor.close_document(reopened).map_err(describe)?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    match (args.next(), args.next()) {
        (Some(directory), None) => match verify(Path::new(&directory)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("Usage: verify_authoring_pair <new-output-directory>");
            ExitCode::FAILURE
        }
    }
}
