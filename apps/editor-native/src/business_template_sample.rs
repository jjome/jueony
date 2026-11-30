use std::path::PathBuf;

use crate::{
    DocumentError, DocumentFormat, DocumentVersion, FileError, Jueony, Paragraph, ReplaceText, SaveReceipt,
    TextPosition, TextRange,
};

/// The first line of every generated practice form. It states that the layout is not an agency original.
pub const SYNTHETIC_FORM_NOTICE: &str = "합성 연습 양식 · 실제 기관 서식이 아닙니다";

/// Body paragraphs of the practice official letter. No real agency form is reproduced here:
/// the rows only exercise repeated, plain and narrative `{{항목}}` fields.
pub const SYNTHETIC_OFFICIAL_LETTER_ROWS: [&str; 9] = [
    SYNTHETIC_FORM_NOTICE,
    "{{기관명}}",
    "수신: {{수신}}",
    "제목: {{제목}}",
    "{{본문:요청 내용}}",
    "붙임: {{붙임}}",
    "담당: {{부서}} {{담당자}} ({{연락처}})",
    "시행: {{문서번호}} · {{시행일}}",
    "발신: {{기관명}} {{부서}}",
];

fn stage_synthetic_official_letter() -> Result<(Jueony, DocumentVersion), DocumentError> {
    let mut editor = crate::open();
    let mut version = editor.create_document()?;
    let mut paragraph = Paragraph { section: 0, index: 0 };
    for (index, row) in SYNTHETIC_OFFICIAL_LETTER_ROWS.into_iter().enumerate() {
        if index != 0 {
            let previous = SYNTHETIC_OFFICIAL_LETTER_ROWS[index - 1];
            let split = editor.split_paragraph(version, TextPosition { paragraph, byte: previous.len() })?;
            version = split.version;
            paragraph = split.caret.paragraph;
        }
        version = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph, bytes: 0..0 }, replacement: row,
        })?;
    }
    Ok((editor, version))
}

/// Encodes the practice official letter in the requested format without touching a file.
pub fn synthetic_official_letter(format: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
    let (editor, version) = stage_synthetic_official_letter()?;
    editor.encode_document(version, format)
}

/// Writes the practice official letter to a new HWP or HWPX file. An existing file is never replaced.
pub fn save_synthetic_official_letter(path: PathBuf) -> Result<SaveReceipt, FileError> {
    let (mut editor, version) = stage_synthetic_official_letter().map_err(FileError::Document)?;
    editor.save_new_file(version, path)
}
