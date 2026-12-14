//! 호환 문서: the program a document keeps compatible with. The engine keeps the setting in the
//! HWP `COMPATIBLE_DOCUMENT` and `LAYOUT_COMPATIBILITY` records (HWPX `hh:compatibleDocument` is
//! read into them and written from them); choosing a program gives it the layout switches
//! Hangul 2024 saves for that program.

use ::rhwp::model::compatible_document::CompatibleDocument;

use super::EngineDocument;
use crate::{AppliedEdit, BodyParagraph, CompatibleProgram, EditDocumentError};

impl CompatibleProgram {
    /// Hangul's target code (`HCompatibleDocument.TargetProgram`, HWP record value).
    pub(crate) fn code(self) -> u32 {
        match self {
            Self::Hangul => 0,
            Self::Hangul2007 => 1,
            Self::MsWord => 2,
            Self::Hunmin => 3,
        }
    }

    /// The program of a target code; an unknown code reads as 한글 문서, as `HWP201X`.
    pub(crate) fn from_code(code: u32) -> Self {
        match code {
            1 => Self::Hangul2007,
            2 => Self::MsWord,
            3 => Self::Hunmin,
            _ => Self::Hangul,
        }
    }
}

impl EngineDocument {
    /// The document's 호환 문서 program; 한글 문서 when the file does not name one.
    pub(crate) fn compatible_program(&self) -> CompatibleProgram {
        let doc_info = &self.core.document().doc_info;
        CompatibleDocument::from_records(&doc_info.extra_records)
            .or_else(|| doc_info.hwpx_head_tail.as_deref().and_then(CompatibleDocument::from_hwpx))
            .map_or(CompatibleProgram::Hangul, |setting| CompatibleProgram::from_code(setting.target))
    }

    /// Sets 호환 문서 to `program` with Hangul's layout switches for it, as one undo step.
    pub(crate) fn set_compatible_program(&mut self, program: CompatibleProgram) -> Result<AppliedEdit, EditDocumentError> {
        let first = BodyParagraph { section: 0, paragraph: 0 };
        let wanted = CompatibleDocument::of_target(program.code());
        let current = CompatibleDocument::from_records(&self.core.document().doc_info.extra_records);
        if current == Some(wanted) || (current.is_none() && self.compatible_program() == program && program == CompatibleProgram::Hangul) {
            return Ok(AppliedEdit { changed: false, affected_from: first, insertion_end: None });
        }
        self.atomic_edit(|core| {
            let doc_info = &mut core.document_mut().doc_info;
            wanted.write_records(&mut doc_info.extra_records);
            // A document without a provenance seal (a new one) would otherwise save its old DocInfo.
            doc_info.raw_stream_dirty = true;
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: None })
    }
}

#[cfg(test)]
mod tests {
    use crate::{new_document, open_document, BodyParagraph, CompatibleProgram, DocumentEdit, DocumentFormat, NewDocument, TextRange};

    /// Hangul 2024 saved one document (text "compat") with each target (12-14).
    fn fixture(name: &str) -> Vec<u8> {
        match name {
            "hangul-compatible-hangul.hwp" => include_bytes!("../../tests/fixtures/hangul-compatible-hangul.hwp").to_vec(),
            "hangul-compatible-hangul.hwpx" => include_bytes!("../../tests/fixtures/hangul-compatible-hangul.hwpx").to_vec(),
            "hangul-compatible-2007.hwp" => include_bytes!("../../tests/fixtures/hangul-compatible-2007.hwp").to_vec(),
            "hangul-compatible-2007.hwpx" => include_bytes!("../../tests/fixtures/hangul-compatible-2007.hwpx").to_vec(),
            "hangul-compatible-word.hwp" => include_bytes!("../../tests/fixtures/hangul-compatible-word.hwp").to_vec(),
            "hangul-compatible-word.hwpx" => include_bytes!("../../tests/fixtures/hangul-compatible-word.hwpx").to_vec(),
            "hangul-compatible-hunmin.hwp" => include_bytes!("../../tests/fixtures/hangul-compatible-hunmin.hwp").to_vec(),
            "hangul-compatible-hunmin.hwpx" => include_bytes!("../../tests/fixtures/hangul-compatible-hunmin.hwpx").to_vec(),
            _ => panic!("no fixture {name}"),
        }
    }

    const FILES: [(&str, CompatibleProgram); 4] = [
        ("hangul-compatible-hangul", CompatibleProgram::Hangul),
        ("hangul-compatible-2007", CompatibleProgram::Hangul2007),
        ("hangul-compatible-word", CompatibleProgram::MsWord),
        ("hangul-compatible-hunmin", CompatibleProgram::Hunmin),
    ];

    /// The `hh:compatibleDocument` element of a saved HWPX.
    fn hwpx_element(bytes: &[u8]) -> String {
        let header = ::rhwp::parser::hwpx::reader::HwpxReader::open(bytes).unwrap().read_file("Contents/header.xml").unwrap();
        let span = ::rhwp::model::compatible_document::hwpx_span(&header).expect("compatibleDocument");
        header[span].to_owned()
    }

    /// The two compatibility records of a saved HWP, as (target, layout bytes).
    fn hwp_records(bytes: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let document = ::rhwp::parser::parse_document(bytes).unwrap();
        let find = |tag: u16| document.doc_info.extra_records.iter().find(|record| record.tag_id == tag).map(|record| record.data.clone()).unwrap();
        (find(::rhwp::parser::tags::HWPTAG_COMPATIBLE_DOCUMENT), find(::rhwp::parser::tags::HWPTAG_LAYOUT_COMPATIBILITY))
    }

    #[test]
    fn hanguls_files_read_as_their_program_in_both_formats() {
        for (name, program) in FILES {
            for extension in ["hwp", "hwpx"] {
                let document = open_document(&fixture(&format!("{name}.{extension}"))).unwrap();
                assert_eq!(document.compatible_program(), program, "{name}.{extension}");
            }
        }
    }

    #[test]
    fn choosing_a_program_writes_what_hangul_writes_in_both_formats() {
        for (name, program) in FILES {
            let hangul_hwpx = hwpx_element(&fixture(&format!("{name}.hwpx")));
            let hangul_hwp = hwp_records(&fixture(&format!("{name}.hwp")));
            // From Hangul's own 한글 문서 files, and from a new Jueony document.
            let sources = [fixture("hangul-compatible-hangul.hwpx"), fixture("hangul-compatible-hangul.hwp"),
                new_document(NewDocument::default()).unwrap().encode(DocumentFormat::Hwpx).unwrap()];
            for source in sources {
                let mut document = open_document(&source).unwrap();
                let applied = document.set_compatible_program(program).unwrap();
                assert_eq!(applied.changed, program != CompatibleProgram::Hangul, "{name}");
                assert_eq!(document.compatible_program(), program);
                let hwpx = document.encode(DocumentFormat::Hwpx).unwrap();
                assert_eq!(hwpx_element(&hwpx), hangul_hwpx, "{name} HWPX");
                assert_eq!(open_document(&hwpx).unwrap().compatible_program(), program);
                let hwp = document.encode(DocumentFormat::Hwp).unwrap();
                assert_eq!(hwp_records(&hwp), hangul_hwp, "{name} HWP");
                assert_eq!(open_document(&hwp).unwrap().compatible_program(), program);
            }
        }
    }

    #[test]
    fn a_program_survives_conversion_between_formats_unchanged() {
        for (name, program) in FILES {
            let hwpx = open_document(&fixture(&format!("{name}.hwpx"))).unwrap();
            let as_hwp = hwpx.encode(DocumentFormat::Hwp).unwrap();
            assert_eq!(hwp_records(&as_hwp), hwp_records(&fixture(&format!("{name}.hwp"))), "{name} HWPX → HWP");
            let hwp = open_document(&fixture(&format!("{name}.hwp"))).unwrap();
            let as_hwpx = hwp.encode(DocumentFormat::Hwpx).unwrap();
            assert_eq!(hwpx_element(&as_hwpx), hwpx_element(&fixture(&format!("{name}.hwpx"))), "{name} HWP → HWPX");
            assert_eq!(open_document(&as_hwpx).unwrap().compatible_program(), program);
        }
    }

    #[test]
    fn the_change_is_one_undo_step_and_keeps_the_text() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "호환" }).unwrap();
        assert_eq!(document.compatible_program(), CompatibleProgram::Hangul);
        assert!(!document.set_compatible_program(CompatibleProgram::Hangul).unwrap().changed, "already 한글 문서");
        let checkpoint = document.checkpoint().unwrap();
        assert!(document.set_compatible_program(CompatibleProgram::MsWord).unwrap().changed);
        assert!(!document.set_compatible_program(CompatibleProgram::MsWord).unwrap().changed, "same program");
        document.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(document.compatible_program(), CompatibleProgram::Hangul);
        document.set_compatible_program(CompatibleProgram::Hunmin).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.compatible_program(), CompatibleProgram::Hunmin, "{format:?}");
            assert_eq!(reopened.paragraph_text(paragraph).unwrap(), "호환");
        }
    }

    #[test]
    fn codes_follow_hanguls_target_program() {
        for (code, program) in [(0, CompatibleProgram::Hangul), (1, CompatibleProgram::Hangul2007), (2, CompatibleProgram::MsWord), (3, CompatibleProgram::Hunmin)] {
            assert_eq!(program.code(), code);
            assert_eq!(CompatibleProgram::from_code(code), program);
        }
        assert_eq!(CompatibleProgram::from_code(9), CompatibleProgram::Hangul);
    }
}
