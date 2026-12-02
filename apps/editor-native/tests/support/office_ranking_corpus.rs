#[path = "excel_fixture.rs"]
mod excel;
#[path = "pdf_fixture.rs"]
mod pdf;
#[path = "word_fixture.rs"]
mod word;

pub const QUERY: &str = "CITE-48000";
pub const ROWS: &[&str] = &[
    "a.xlsx · 현행!C1",
    "a.xlsx · 현행!C2",
    "a.xlsx · 현행!C10",
    "b.pdf · 1쪽",
    "b.pdf · 3쪽",
    "c.docx · 1번째 문단",
    "c.docx · 3번째 문단",
];

pub const RANGES: &[(usize, usize)] = &[
    (0, 10), (7, 17), (7, 17), (0, 10), (0, 10), (0, 10), (22, 32),
];

pub fn workbook() -> Vec<u8> {
    excel::ranked_fixture("이전")
}

pub fn replaced_workbook() -> Vec<u8> {
    excel::ranked_fixture("갱신")
}

pub fn pdf() -> Vec<u8> {
    pdf::document("CITE-48000 PDF-FIRST", "CITE-48000 PDF-LAST")
}

pub fn replaced_pdf() -> Vec<u8> {
    pdf::document("CITE-48000 NEW-PDF-FIRST", "CITE-48000 PDF-LAST")
}

pub fn document() -> Vec<u8> {
    document_with_tail("")
}

pub fn document_with_tail(tail: &str) -> Vec<u8> {
    word::package(&word::XML
        .replace("미선택 예산 &amp; 😀", "CITE-48000 WORD-FIRST")
        .replace("다음 줄", &format!("CITE-48000 WORD-LAST{tail}")))
}

pub fn replaced_document() -> Vec<u8> {
    word::package(&word::XML
        .replace("미선택 예산 &amp; 😀", "CITE-48000 REPLACED")
        .replace("다음 줄", "CITE-48000 WORD-LAST"))
}

pub fn foreign_document() -> Vec<u8> {
    word::package(&word::XML.replace("미선택 예산 &amp; 😀", "CITE-48000 FOREIGN"))
}
