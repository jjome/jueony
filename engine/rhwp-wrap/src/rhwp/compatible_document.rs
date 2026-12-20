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
            // Hangul lays the whole document out again under the new switches.
            core.relayout_for_compatible_document();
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


/// 호환 문서 layout against documents Hangul 2024 typed and saved itself (12-15/16): the
/// engine lays them out again and must arrive at Hangul's lines.
#[cfg(test)]
mod layout_tests {
    use ::rhwp::model::compatible_document::CompatibleDocument;

    use crate::{open_document, BodyParagraph, CompatibleProgram, Document, ParagraphBreaking};

    /// Each line of each body paragraph: (start, height, baseline, spacing).
    fn lines(document: &Document) -> Vec<Vec<(u32, i32, i32, i32)>> {
        document.inner.core.document().sections[0].paragraphs.iter()
            .map(|para| para.line_segs.iter().map(|seg| (seg.text_start, seg.line_height, seg.baseline_distance, seg.line_spacing)).collect())
            .collect()
    }

    /// Hangul's lines of a fixture and the engine's own after laying every paragraph out again.
    fn hangul_and_engine(bytes: &[u8]) -> (Vec<Vec<(u32, i32, i32, i32)>>, Vec<Vec<(u32, i32, i32, i32)>>) {
        let mut document = open_document(bytes).unwrap();
        let hangul = lines(&document);
        document.inner.core.relayout_for_compatible_document();
        (hangul, lines(&document))
    }

    #[test]
    fn an_ms_word_document_gets_hanguls_lines() {
        // 30 paragraphs in 함초롬바탕 10pt: Latin, 한글, mixed, each line spacing type, paragraph
        // spacing, offsets, a 20pt run. Hangul: 1692 = 1266 + 426 with spacing 1016, more
        // characters on a Latin line (blanks 0.3 em), a fixed 12pt pitch as spacing -492.
        let (hangul, engine) = hangul_and_engine(include_bytes!("../../tests/fixtures/hangul-compatible-layout-word.hwpx"));
        assert_eq!(hangul.len(), 30);
        assert_eq!(hangul[0], [(0, 1692, 1266, 1016), (101, 1692, 1266, 1016), (186, 1692, 1266, 1016), (272, 1692, 1266, 1016)]);
        assert_eq!(hangul[15][0], (0, 1692, 1266, -492));
        assert_eq!(hangul[26], [(0, 3383, 2531, 2028)]);
        for (index, (hangul, engine)) in hangul.iter().zip(&engine).enumerate() {
            // Not the switches: the engine fits one more "i" in a line in a 한글 문서 too.
            if index == 6 {
                continue;
            }
            // Text lowered and raised by half its size: Hangul moves the line down by 500 and the
            // next one by 500 more; the engine folds both into the row.
            if index == 20 {
                assert_eq!(engine, &[(0, 2692, 1766, 1016)]);
                continue;
            }
            assert_eq!(engine, hangul, "paragraph {index}");
        }
    }

    #[test]
    fn each_font_gives_hanguls_line_height() {
        // "Ag가" in 29 fonts at 10pt, four fonts at 16 sizes, and 한글·Latin font pairs.
        let (hangul, engine) = hangul_and_engine(include_bytes!("../../tests/fixtures/hangul-compatible-layout-fonts.hwpx"));
        assert_eq!(hangul.len(), 134);
        assert_eq!(hangul[3], [(0, 1729, 1288, 1036)], "맑은 고딕");
        assert_eq!(hangul[94], [(0, 1150, 938, 688)], "Latin only in Arial");
        let mut spacing_off = 0;
        for (index, (hangul, engine)) in hangul.iter().zip(&engine).enumerate() {
            // 한자 in a font without it: Hangul draws it with another font (not followed).
            if index == 116 {
                continue;
            }
            assert_eq!(engine.len(), hangul.len(), "paragraph {index}");
            for (engine, hangul) in engine.iter().zip(hangul) {
                assert_eq!((engine.0, engine.1, engine.2), (hangul.0, hangul.1, hangul.2), "paragraph {index}");
                assert!((engine.3 - hangul.3).abs() <= 4, "paragraph {index}: spacing {} for {}", engine.3, hangul.3);
                spacing_off += usize::from(engine.3 != hangul.3);
            }
        }
        // The percentage's rounding to 4 is not Hangul's in every line.
        assert!(spacing_off <= 12, "{spacing_off} spacings differ");
    }

    #[test]
    fn a_single_blank_between_latin_characters_is_the_fonts_blank() {
        let (hangul, engine) = hangul_and_engine(include_bytes!("../../tests/fixtures/hangul-compatible-layout-blanks.hwpx"));
        // "a 1 " fills 98 characters a line (80 in a 한글 문서), "a □ " and "a あ " stay at 66.
        assert_eq!(hangul[2][1].0 - hangul[2][0].0, 98);
        assert_eq!(hangul[10][1].0 - hangul[10][0].0, 66);
        for index in [2, 3, 4, 5, 6, 7, 10, 13, 14, 15, 16, 17, 19, 20, 21, 23, 25, 26, 27, 28, 29, 31, 32, 33, 34, 35, 37] {
            assert_eq!(engine[index], hangul[index], "paragraph {index}");
        }
        // The last line of 한글 alone under a taller Latin font (굴림 + Cambria) grows by the
        // bottom of the 한글; with a blank on the line it is the Latin font's height.
        assert_eq!(hangul[38].last(), Some(&(126, 1816, 1126, 916)));
        assert_eq!(engine[38], hangul[38]);
        assert_eq!(engine[42], hangul[42]);
        // Two sizes and two fonts on a line: the tallest font and the largest top.
        assert_eq!(hangul[41], [(0, 1729, 1408, 1036)]);
        assert_eq!(engine[39..=41], hangul[39..=41]);
    }

    #[test]
    fn the_switches_are_followed_only_under_a_target_and_one_by_one() {
        let hangul_document = include_bytes!("../../tests/fixtures/hangul-compatible-hangul.hwpx");
        let with = |target: u32, layout: [u32; 5]| {
            let mut document = open_document(hangul_document).unwrap();
            document.inner.atomic_edit(|core| {
                CompatibleDocument { target, layout }.write_records(&mut core.document_mut().doc_info.extra_records);
                core.relayout_for_compatible_document();
                Ok(())
            }).unwrap();
            lines(&document)[0].clone()
        };
        let plain = [(0, 1000, 850, 600)];
        assert_eq!(with(0, [0; 5]), plain);
        // Hangul drops the switches of a 한글 문서 and follows single ones under MS 워드.
        assert_eq!(with(0, [0x1e3, 0x00cf_f8ff, 0x4f, 0x1ec, 0]), plain);
        assert_eq!(with(2, [0; 5]), plain);
        assert_eq!(with(2, [0x80, 0, 0, 0, 0]), plain);
        assert_eq!(with(2, [0, 1 << 4, 0, 0, 0]), [(0, 1692, 1266, 1016)]);
        assert_eq!(with(3, [0, 0x0031_0001, 0, 0x24, 0]), plain, "훈민정음 has neither switch");
    }

    #[test]
    fn choosing_a_program_lays_the_document_out_again() {
        let mut document = open_document(include_bytes!("../../tests/fixtures/hangul-compatible-hangul.hwpx")).unwrap();
        assert_eq!(lines(&document)[0], [(0, 1000, 850, 600)]);
        let checkpoint = document.checkpoint().unwrap();
        document.set_compatible_program(CompatibleProgram::MsWord).unwrap();
        assert_eq!(lines(&document)[0], [(0, 1692, 1266, 1016)]);
        // Saved and opened again the lines are the same, in both formats.
        for format in [crate::DocumentFormat::Hwpx, crate::DocumentFormat::Hwp] {
            let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
            reopened.inner.core.relayout_for_compatible_document();
            assert_eq!(lines(&reopened)[0], [(0, 1692, 1266, 1016)], "{format:?}");
        }
        document.set_compatible_program(CompatibleProgram::Hangul2007).unwrap();
        assert_eq!(lines(&document)[0], [(0, 1000, 850, 600)]);
        document.set_compatible_program(CompatibleProgram::MsWord).unwrap();
        document.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(lines(&document)[0], [(0, 1000, 850, 600)]);
    }

    /// Every body line in order: (vertical position, start, height, baseline, spacing).
    fn placed_lines(document: &Document) -> Vec<(i32, u32, i32, i32, i32)> {
        document.inner.core.document().sections[0].paragraphs.iter()
            .flat_map(|para| para.line_segs.iter().map(|seg| (seg.vertical_pos, seg.text_start, seg.line_height, seg.baseline_distance, seg.line_spacing)))
            .collect()
    }

    /// The room over each line of Hangul's: what its vertical position adds to the line before
    /// (the position itself at the top of a page).
    fn hangul_room_over(lines: &[(i32, u32, i32, i32, i32)]) -> Vec<i32> {
        (0..lines.len()).map(|index| match index.checked_sub(1).map(|before| lines[before]) {
            Some(before) if lines[index].0 >= before.0 => lines[index].0 - before.0 - before.2 - before.4,
            _ => lines[index].0,
        }).collect()
    }

    /// The room over each line of the engine's, which folds raised and lowered text into its rows:
    /// the row's growth over Hangul's baseline plus the growth of the row before under it.
    fn engine_room_over(hangul: &[(i32, u32, i32, i32, i32)], engine: &[(i32, u32, i32, i32, i32)]) -> Vec<i32> {
        let over = |index: usize| engine[index].3 - hangul[index].3;
        let under = |index: usize| engine[index].2 - hangul[index].2 - over(index);
        (0..engine.len()).map(|index| match index.checked_sub(1) {
            Some(before) if hangul[index].0 >= hangul[before].0 => over(index) + under(before),
            _ => over(index),
        }).collect()
    }

    #[test]
    fn raised_and_lowered_text_widens_its_line_as_in_hangul() {
        // 12-16: one-line paragraphs between plain lines in 함초롬바탕 10pt under MS 워드 호환:
        // lowered 20 % → 200 under, raised 20 % → 200 over, ±100 % → 1000, 20pt lowered 30 % →
        // 600, 50 % 상대 크기 raised 50 % → 500 (the base size counts), a 한글-only offset on
        // Latin text → 0 and on 한글 → 500, lowered 20 % and 10 % and raised 20 % → 200 each
        // side, raised 100 % on the second line of three → 1000 at the top of the next page.
        // Then 10pt in a 20pt line: lowered 50 % → 74 (426 + 500 past 852), raised 50 % and
        // lowered 20 % → 0; fixed spacing → 0; lowered 50 % on the first of three lines → 500.
        for (bytes, lines) in [
            (&include_bytes!("../../tests/fixtures/hangul-compatible-layout-offsets.hwpx")[..], 24),
            (&include_bytes!("../../tests/fixtures/hangul-compatible-layout-offsets-mixed.hwpx")[..], 16),
        ] {
            let mut document = open_document(bytes).unwrap();
            let hangul = placed_lines(&document);
            document.inner.core.relayout_for_compatible_document();
            let engine = placed_lines(&document);
            assert_eq!(hangul.len(), lines);
            assert_eq!(engine.len(), lines);
            for (hangul, engine) in hangul.iter().zip(&engine) {
                assert_eq!((engine.1, engine.4), (hangul.1, hangul.4), "start and spacing of {hangul:?}");
            }
            assert_eq!(engine_room_over(&hangul, &engine), hangul_room_over(&hangul));
        }
        let hangul = placed_lines(&open_document(include_bytes!("../../tests/fixtures/hangul-compatible-layout-offsets.hwpx")).unwrap());
        assert_eq!(hangul_room_over(&hangul)[..10], [0, 0, 0, 200, 200, 0, 0, 1000, 1000, 0]);
        assert_eq!(hangul_room_over(&hangul)[21], 1000, "the second line of three, on the next page");
        let mixed = placed_lines(&open_document(include_bytes!("../../tests/fixtures/hangul-compatible-layout-offsets-mixed.hwpx")).unwrap());
        assert_eq!(hangul_room_over(&mixed)[..10], [0, 0, 0, 74, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn offsets_widen_no_line_outside_the_word_set() {
        let mut document = open_document(include_bytes!("../../tests/fixtures/hangul-compatible-layout-offsets.hwpx")).unwrap();
        let plain = |document: &Document| placed_lines(document).iter().all(|line| (line.2, line.3) == (1000, 850) || (line.2, line.3) == (2000, 1700));
        document.set_compatible_program(CompatibleProgram::Hangul).unwrap();
        assert!(plain(&document));
        // The switch alone widens the lines of the font size: 10pt lowered 20 % → 150 + 200 - 150.
        document.inner.atomic_edit(|core| {
            CompatibleDocument { target: 2, layout: [1 << 6, 0, 0, 0, 0] }.write_records(&mut core.document_mut().doc_info.extra_records);
            core.relayout_for_compatible_document();
            Ok(())
        }).unwrap();
        let lines = placed_lines(&document);
        assert_eq!((lines[2].2, lines[2].3, lines[2].4), (1200, 850, 600));
        assert_eq!((lines[4].2, lines[4].3), (1200, 1050));
    }

    /// The line starts of each paragraph: Hangul's and the engine's after laying it out again.
    fn starts(bytes: &[u8]) -> (Vec<Vec<u32>>, Vec<Vec<u32>>) {
        let (hangul, engine) = hangul_and_engine(bytes);
        let starts = |lines: Vec<Vec<(u32, i32, i32, i32)>>| -> Vec<Vec<u32>> {
            lines.into_iter().map(|para| para.into_iter().map(|line| line.0).collect()).collect()
        };
        (starts(hangul), starts(engine))
    }

    #[test]
    fn a_tab_past_the_right_edge_goes_where_hangul_puts_it() {
        // One document saved by Hangul 2024 as a 한글 문서 and as a 훈민정음 호환 문서 (12-16).
        // 함초롬바탕 10pt "가" is 972 HWPUNIT, the line 42520, tab stops every 4000.
        let (hangul, engine) = starts(include_bytes!("../../tests/fixtures/hangul-compatible-layout-tabs-hangul.hwpx"));
        let (hunmin, hunmin_engine) = starts(include_bytes!("../../tests/fixtures/hangul-compatible-layout-tabs-hunmin.hwpx"));
        assert_eq!((hangul.len(), hunmin.len()), (47, 47));
        // "a␉b␉c␉" × 12: a 한글 문서 starts the next line with the tab (91 = ten letters and tabs
        // and one letter, a tab being 8 units); 훈민정음 keeps it and starts with the letter.
        assert_eq!(hangul[1], [0, 91, 181, 271]);
        assert_eq!(hunmin[1], [0, 99, 198, 297]);
        // 42 "가", a tab and "끝"; with three tabs every tab stays.
        assert_eq!((&hangul[3][..], &hunmin[3][..]), (&[0, 42][..], &[0, 50][..]));
        assert_eq!((&hangul[16][..], &hunmin[16][..]), (&[0, 42][..], &[0, 66][..]));
        // 41 "가" and eight blanks: 훈민정음 keeps all eight on the line.
        assert_eq!((&hangul[10][..], &hunmin[10][..]), (&[0, 47][..], &[0, 49][..]));
        // Every paragraph, those with their own stops too (12-17): a left stop past the edge,
        // right·center·decimal text put against the line end when it does not fit before its stop
        // (or a tab of no room when it does not fit at all, the text running on to the next line).
        assert_eq!(hangul[22], [0, 41, 49], "own left stop 45000: the tab alone on a line");
        assert_eq!(hunmin[22], [0, 49]);
        assert_eq!(hangul[28], [0, 48], "7 digits wider than the room: no room for the tab");
        for (index, (engine, hangul)) in engine.iter().zip(&hangul).enumerate() {
            assert_eq!(engine, hangul, "한글 문서 paragraph {index}");
        }
        for (index, (engine, hunmin)) in hunmin_engine.iter().zip(&hunmin).enumerate() {
            assert_eq!(engine, hunmin, "훈민정음 paragraph {index}");
        }
    }

    #[test]
    fn tab_stops_count_from_the_column_and_text_too_wide_goes_to_the_line_end() {
        // Saved by Hangul 2024 from one document as a 한글 문서 and as a 훈민정음 호환 문서 (12-17).
        // 0 title; 1-9 left margins and indents with own and section stops ("가가␉나" with a 10000
        // margin and a stop at 41000 stays on one line: the stop counts from the column);
        // 10-18 right·center·decimal text near the line end.
        let (hangul, engine) = starts(include_bytes!("../../tests/fixtures/hangul-compatible-layout-hunmin-hangul.hwpx"));
        let (hunmin, hunmin_engine) = starts(include_bytes!("../../tests/fixtures/hangul-compatible-layout-hunmin-hunmin.hwpx"));
        assert_eq!((hangul.len(), hunmin.len()), (38, 38));
        assert_eq!(hangul[5], [0], "10000 margin, 가가 and a stop at 41000");
        assert_eq!(hangul[16], [0, 50], "R42000 \"1␉2\": the second tab starts the next line");
        assert_eq!(hunmin[16], [0, 58]);
        assert_eq!(hangul[18], [0, 51], "center text wider than the room: 13 more 가 on the line");
        for index in 0..19 {
            assert_eq!(engine[index], hangul[index], "한글 문서 paragraph {index}");
            assert_eq!(hunmin_engine[index], hunmin[index], "훈민정음 paragraph {index}");
        }
    }

    #[test]
    fn hunmin_blanks_after_the_first_character_do_not_make_a_line_taller() {
        // Paragraphs 19-27 of the same documents: 30pt blanks and tabs in 10pt text. Hangul keeps
        // the line's own height in a 훈민정음 문서 (`doNotApplyWhiteSpaceHeight`): the line advances
        // by 1000 + 600 although the stored height stays 3000. A blank starting the line, or a
        // line of blanks alone, still counts. Compared: start, text height, baseline, spacing.
        let text_lines = |document: &Document| -> Vec<Vec<(u32, i32, i32, i32)>> {
            document.inner.core.document().sections[0].paragraphs.iter()
                .map(|para| para.line_segs.iter().map(|seg| (seg.text_start, seg.text_height, seg.baseline_distance, seg.line_spacing)).collect())
                .collect()
        };
        for (bytes, target) in [
            (&include_bytes!("../../tests/fixtures/hangul-compatible-layout-hunmin-hangul.hwpx")[..], "한글 문서"),
            (&include_bytes!("../../tests/fixtures/hangul-compatible-layout-hunmin-hunmin.hwpx")[..], "훈민정음"),
        ] {
            let mut document = open_document(bytes).unwrap();
            let hangul = text_lines(&document);
            document.inner.core.relayout_for_compatible_document();
            let engine = text_lines(&document);
            for index in 19..28 {
                assert_eq!(engine[index], hangul[index], "{target} paragraph {index}");
            }
            if target == "훈민정음" {
                assert_eq!(hangul[19], [(0, 1000, 850, 600)], "가 + 30pt blank + 나");
                assert_eq!(hangul[22], [(0, 3000, 2550, 1800)], "a 30pt blank starting the line");
            } else {
                assert_eq!(hangul[19], [(0, 3000, 2550, 1800)]);
            }
        }
    }

    #[test]
    fn hunmin_lets_a_period_ending_a_justified_line_stand_past_the_edge() {
        // 43 "가" and "." then 나… (paragraph 28): Hangul justifies the whole first line to the
        // right edge (51024 HWPUNIT from the paper's left) in a 한글 문서; in a 훈민정음 문서
        // (`doNotAlignLastPeriod`) the 가 fill the line and the period starts at the edge
        // (page images at 300 dpi, 12-17: its ink ends 14 px further right). A comma too.
        let edge = 51024.0 * 96.0 / 7200.0;
        // The rightmost period and comma of the document (the ones ending a line).
        let rightmost = |bytes: &[u8], mark: &str| -> f64 {
            let document = open_document(bytes).unwrap();
            let total = document.layout(crate::PageRange(0..1)).unwrap().total_pages;
            let layout = document.layout(crate::PageRange(0..total)).unwrap();
            layout.pages.iter().flat_map(|page| page.text.iter())
                .filter(|run| run.text.trim_end().ends_with(mark))
                .map(|run| run.bounds.x + run.bounds.width)
                .fold(f64::MIN, f64::max)
        };
        for mark in [".", ","] {
            let hangul = rightmost(include_bytes!("../../tests/fixtures/hangul-compatible-layout-hunmin-hangul.hwpx"), mark);
            let hunmin = rightmost(include_bytes!("../../tests/fixtures/hangul-compatible-layout-hunmin-hunmin.hwpx"), mark);
            // Hangul: 14 px at 300 dpi (4.5 DIPs) further right; the period is 320 HWPUNIT.
            let moved = hunmin - hangul;
            assert!((3.5..6.0).contains(&moved), "{mark} ends at {hangul} in a 한글 문서 and {hunmin} in 훈민정음 (edge {edge})");
        }
    }

    #[test]
    fn hunmin_keeps_the_line_of_an_empty_paragraph_holding_a_table() {
        // Paragraph 22 holds only a 자리 차지 table (Hangul's 표 만들기 at the end, 12-17). Hangul
        // writes its line with no width in a 한글 문서 (taken into the table's band) and with
        // the full width below the table in a 훈민정음 문서 (`doNotAdjustEmptyAnchorLine`).
        let width = |document: &Document| document.inner.core.document().sections[0].paragraphs[22].line_segs[0].segment_width;
        let hangul = open_document(include_bytes!("../../tests/fixtures/hangul-compatible-layout-objects-hangul.hwpx")).unwrap();
        let hunmin = open_document(include_bytes!("../../tests/fixtures/hangul-compatible-layout-objects-hunmin.hwpx")).unwrap();
        assert_eq!((width(&hangul), width(&hunmin)), (0, 42520));
        let mut document = open_document(include_bytes!("../../tests/fixtures/hangul-compatible-layout-objects-hangul.hwpx")).unwrap();
        // Opened, the line is read as Hangul wrote it; laid out again it is a line of its own
        // below the table, as in a 훈민정음 문서 (Jueony does so in a 한글 문서 too).
        assert_eq!(width(&document), 0);
        document.set_compatible_program(CompatibleProgram::Hunmin).unwrap();
        assert_eq!(width(&document), 42520);
    }

    #[test]
    fn choosing_hunmin_keeps_blank_lines_low() {
        let mut document = open_document(include_bytes!("../../tests/fixtures/hangul-compatible-layout-hunmin-hangul.hwpx")).unwrap();
        let height = |document: &Document, index: usize| {
            let seg = &document.inner.core.document().sections[0].paragraphs[index].line_segs[0];
            (seg.text_height, seg.line_spacing)
        };
        document.set_compatible_program(CompatibleProgram::Hunmin).unwrap();
        assert_eq!(height(&document, 19), (1000, 600));
        document.set_compatible_program(CompatibleProgram::Hangul).unwrap();
        assert_eq!(height(&document, 19), (3000, 1800));
    }

    #[test]
    fn choosing_hunmin_keeps_tabs_and_blanks_at_the_line_end() {
        let mut document = open_document(include_bytes!("../../tests/fixtures/hangul-compatible-layout-tabs-hangul.hwpx")).unwrap();
        let starts = |document: &Document| -> Vec<Vec<u32>> {
            lines(document).into_iter().map(|para| para.into_iter().map(|line| line.0).collect()).collect()
        };
        document.set_compatible_program(CompatibleProgram::Hunmin).unwrap();
        let hunmin = starts(&document);
        assert_eq!((&hunmin[1][..], &hunmin[3][..], &hunmin[10][..]), (&[0, 99, 198, 297][..], &[0, 50][..], &[0, 49][..]));
        // MS Word keeps the blanks (`doNotAlignWhitespaceOnRight`) but breaks before the tab
        // (`breakTabOverLine`), as Hangul does.
        document.set_compatible_program(CompatibleProgram::MsWord).unwrap();
        let word = starts(&document);
        assert_eq!((&word[1][..], &word[3][..], &word[10][..]), (&[0, 91, 181, 271][..], &[0, 42][..], &[0, 49][..]));
        document.set_compatible_program(CompatibleProgram::Hangul).unwrap();
        let hangul = starts(&document);
        assert_eq!((&hangul[1][..], &hangul[3][..], &hangul[10][..]), (&[0, 91, 181, 271][..], &[0, 42][..], &[0, 47][..]));
    }

    /// The fixture of objects, paragraph borders and raised text Hangul 2024 saved as an MS 워드
    /// 호환 문서 (12-16).
    const BORDERS_WORD: &[u8] = include_bytes!("../../tests/fixtures/hangul-compatible-layout-borders-word.hwpx");
    const BORDERS_HANGUL: &[u8] = include_bytes!("../../tests/fixtures/hangul-compatible-layout-borders-hangul.hwpx");

    #[test]
    fn an_object_placed_like_a_character_stands_on_the_baseline_in_ms_word() {
        // Paragraphs 2..=13: "가 [rectangle 2000 wide] 나" with rectangles 500, 1000, 1500, 2500,
        // 3000 and 5000 tall, a 20pt run with 2000, 3000 and 4000, the rectangle alone, between
        // Latin letters, and before a long run. Hangul: the baseline comes down to the object and
        // the line grows by the text under the baseline only when the object is taller.
        let (hangul, engine) = hangul_and_engine(BORDERS_WORD);
        assert_eq!(hangul[4], [(0, 1692, 1500, 1016)]);
        assert_eq!(hangul[7], [(0, 5426, 5000, 1016)]);
        assert_eq!(hangul[10], [(0, 4852, 4000, 2028)]);
        for index in (2..=13).filter(|index| *index != 11) {
            assert_eq!(engine[index], hangul[index], "paragraph {index}");
        }
        // The rectangle alone: Hangul writes the line 3000 tall with 3426 of text and the
        // baseline at 3000, and the next paragraph starts 3426 + 1016 lower (12-17: the engine
        // follows it).
        assert_eq!(engine[11], hangul[11]);
        assert_eq!(hangul[11], [(0, 3000, 3000, 1016)]);
        let mut document = open_document(BORDERS_WORD).unwrap();
        let text_height = |document: &Document| document.inner.core.document().sections[0].paragraphs[11].line_segs[0].text_height;
        assert_eq!(text_height(&document), 3426);
        document.inner.core.relayout_for_compatible_document();
        assert_eq!(text_height(&document), 3426, "the next paragraph starts under the text of the object's line");
        // A 한글 문서 keeps the object as tall as the line with the baseline at 85 %.
        let (hangul, engine) = hangul_and_engine(BORDERS_HANGUL);
        assert_eq!(hangul[6], [(0, 3000, 2550, 600)]);
        for index in 2..=13 {
            assert_eq!(engine[index], hangul[index], "paragraph {index} in a 한글 문서");
        }
    }


    /// The first line's top over Hangul's and the last line's bottom under Hangul's, laid out
    /// again: what the engine folds into the paragraph's rows.
    fn rooms(hangul: &Document, engine: &Document, index: usize) -> (i32, i32) {
        let para = |document: &Document| document.inner.core.document().sections[0].paragraphs[index].line_segs.clone();
        let (hangul, engine) = (para(hangul), para(engine));
        let over = engine[0].baseline_distance - hangul[0].baseline_distance;
        let last = engine.len() - 1;
        let under = (engine[last].line_height - engine[last].baseline_distance) - (hangul[last].line_height - hangul[last].baseline_distance)
;
        (over, under)
    }

    #[test]
    fn a_bordered_block_pushes_its_lines_apart_in_ms_word() {
        // Paragraphs 15..=27 of the fixture, each line 1692 + 1016 in Hangul. The room Hangul
        // leaves between paragraphs over the lines and the paragraph spacing: 113 around a
        // 0.4 mm border with no offsets, 333 and 728 for offsets 300/700 with 0.12/0.1 mm lines,
        // 613 and 1113 around offsets 500 and 1000 of the same border (two blocks), 1113 above
        // and below a block of three lines, 613 around a filled border with spacing 1000, and
        // 113 around two paragraphs of the same border that make one block.
        let hangul = open_document(BORDERS_WORD).unwrap();
        let starts: Vec<i32> = hangul.inner.core.document().sections[0].paragraphs.iter().map(|para| para.line_segs[0].vertical_pos).collect();
        let pitch = 2708;
        let gap = |index: usize, lines: i32, spacing: i32| starts[index] - starts[index - 1] - lines * pitch - spacing;
        assert_eq!([gap(15, 1, 0), gap(16, 1, 0), gap(17, 1, 0), gap(18, 1, 0)], [113, 113, 333, 728]);
        assert_eq!([gap(19, 1, 0), gap(20, 1, 0), gap(21, 1, 0)], [613, 613 + 1113, 1113]);
        assert_eq!([gap(22, 1, 0), gap(23, 3, 0), gap(24, 1, 1000), gap(25, 1, 1000)], [1113, 1113, 613, 613]);
        assert_eq!([gap(26, 1, 1000), gap(27, 1, 0), gap(28, 1, 1000)], [113, 0, 113]);
        let mut engine = open_document(BORDERS_WORD).unwrap();
        engine.inner.core.relayout_for_compatible_document();
        let expected = [
            (15, (113, 113)), (17, (333, 728)), (19, (613, 613)), (20, (1113, 1113)), (22, (1113, 1113)),
            (24, (613, 613)), (26, (113, 0)), (27, (0, 113)), (16, (0, 0)), (21, (0, 0)),
        ];
        for (index, room) in expected {
            assert_eq!(rooms(&hangul, &engine, index), room, "paragraph {index}");
        }
        // Only the first line of the three takes the room above, only the last the room below.
        let lines = &engine.inner.core.document().sections[0].paragraphs[22].line_segs;
        assert_eq!(lines.iter().map(|seg| seg.line_height).collect::<Vec<_>>(), [1692 + 1113, 1692, 1692 + 1113]);
        // The later lines stand below the widened first one (12-18).
        assert_eq!([lines[1].vertical_pos - lines[0].vertical_pos, lines[2].vertical_pos - lines[1].vertical_pos], [2708 + 1113, 2708]);
        // Typing in one paragraph lays it out again with its room (12-17), in a document laid
        // out again and in one as Hangul saved it; the paragraphs of a block keep theirs.
        for relaid in [true, false] {
            let mut edited = open_document(BORDERS_WORD).unwrap();
            if relaid {
                edited.inner.core.relayout_for_compatible_document();
            }
            for index in [15, 17, 20, 22, 26, 27] {
                edited.inner.core.insert_text_native(0, index, 0, "가").unwrap();
            }
            for (index, room) in [(15, (113, 113)), (17, (333, 728)), (20, (1113, 1113)), (22, (1113, 1113)), (26, (113, 0)), (27, (0, 113))] {
                assert_eq!(rooms(&hangul, &edited, index), room, "paragraph {index} typed in (laid out again: {relaid})");
            }
        }
        // A 한글 문서 leaves no room for borders (Hangul's lines there are plain).
        let hangul_document = open_document(BORDERS_HANGUL).unwrap();
        let mut plain = open_document(BORDERS_HANGUL).unwrap();
        plain.inner.core.relayout_for_compatible_document();
        for index in [15, 17, 19, 20, 22, 24, 26, 27] {
            assert_eq!(rooms(&hangul_document, &plain, index), (0, 0), "paragraph {index} in a 한글 문서");
        }
    }

    /// Every horizontal edge drawn for paragraph borders and backgrounds on the page holding
    /// `text`, in HWPUNIT below the top of the body, with the body's top found from the first
    /// "보통 문단" of that page (Hangul's line there starts at 0, baseline 1266).
    fn box_edges(document: &Document, text: &str) -> (Vec<i64>, Vec<(i64, i64)>, i64) {
        let total = document.layout(crate::PageRange(0..1)).unwrap().total_pages;
        let layout = document.layout(crate::PageRange(0..total)).unwrap();
        let hu = |px: f64| (px * 7200.0 / 96.0).round() as i64;
        let page = layout.pages.iter().find(|page| page.text.iter().any(|run| run.text.starts_with(text))).unwrap();
        let top = page.text.iter().find(|run| run.text.starts_with("보통")).map(|run| hu(run.baseline_y) - 1266).unwrap();
        let mut edges = Vec::new();
        let mut sides = Vec::new();
        for (rect, _, _) in &page.paragraph_borders {
            edges.extend([hu(rect.y) - top, hu(rect.y + rect.height) - top]);
            sides.push((hu(rect.x), hu(rect.x + rect.width)));
        }
        for (rect, _) in &page.paragraph_backgrounds {
            edges.extend([hu(rect.y) - top, hu(rect.y + rect.height) - top]);
            sides.push((hu(rect.x), hu(rect.x + rect.width)));
        }
        edges.extend(page.rules.iter().filter(|rule| rule.from.1 == rule.to.1).map(|rule| hu(rule.from.1) - top));
        let baseline = page.text.iter().find(|run| run.text.starts_with(text)).map(|run| hu(run.baseline_y) - top).unwrap();
        (edges, sides, baseline)
    }

    #[test]
    fn a_bordered_block_is_drawn_without_its_paragraph_spacing_in_ms_word() {
        // Hangul 2024's page image (200 dpi, 12-16) of the MS 워드 fixture: each box runs from
        // the room above its first line (offset + line width, read from Hangul's line positions)
        // to the room below its last line's spacing, the paragraph spacing left out, and its
        // lines are drawn inside that room (a 0.4 mm line from 113 above the text to the text).
        // Blocks as (top of the room above, bottom of the room below, half the top and bottom
        // line widths), in HWPUNIT below the body top: paragraphs 15, 17 (0.12/0.1 mm lines),
        // 19, 20, 22 (three lines), 24 (filled, spacing 1000 around it) and 26..=27 (one block,
        // spacing 1000 before and after it).
        let blocks = [
            (2821 - 113, 2821 + 2708 + 113, 56, 56),
            (8683 - 333, 8683 + 2708 + 728, 16, 14),
            (15440 - 613, 15440 + 2708 + 613, 56, 56),
            (19874 - 1113, 19874 + 2708 + 1113, 56, 56),
            (27516 - 1113, 32932 + 2708 + 1113, 56, 56),
            (41074 - 613, 41074 + 2708 + 613, 56, 56),
            (49216 - 113, 51924 + 2708 + 113, 56, 56),
        ];
        let stored = open_document(BORDERS_WORD).unwrap();
        let mut relaid = open_document(BORDERS_WORD).unwrap();
        relaid.inner.core.relayout_for_compatible_document();
        for (name, document) in [("as Hangul saved it", &stored), ("laid out again", &relaid)] {
            let (edges, _, baseline) = box_edges(document, "테두리");
            // The text stands where Hangul puts it: the room above the block is laid out.
            assert!((baseline - (2821 + 1266)).abs() <= 2, "{name}: baseline {baseline}");
            for (top, bottom, top_half, bottom_half) in blocks {
                // Laid out again, the paragraph of three lines (22) keeps the room below its
                // last line too (12-18; its later lines used to stay where they were before the
                // room above was added, 1113 high with everything after them).
                for edge in [top + top_half, bottom - bottom_half] {
                    assert!(edges.iter().any(|drawn| (drawn - edge).abs() <= 2), "{name}: no edge at {edge} in {edges:?}");
                }
            }
            // Nothing is drawn in the paragraph spacing around the filled paragraph 24.
            assert!(!edges.iter().any(|edge| (41074 - 1000 - 613..41074 - 613 - 60).contains(edge)), "{name}: {edges:?}");
        }
        // A 한글 문서 keeps the box around the paragraph spacing: paragraph 24 (line at 2600 on its
        // page) is filled from 1000 of spacing and 500 of offset above its line. (`box_edges`
        // takes the body top from an MS 워드 baseline, 1266; a 한글 문서 line's is 850.)
        let hangul = open_document(BORDERS_HANGUL).unwrap();
        let (edges, _, _) = box_edges(&hangul, "선과");
        assert!(edges.iter().any(|edge| (edge - (2600 - 1000 - 500 + 1266 - 850)).abs() <= 2), "{edges:?}");
    }

    #[test]
    fn a_bordered_box_stands_outside_the_paragraph_margins_in_ms_word() {
        // Hangul 2024's page image (200 dpi, 12-16): two paragraphs with left margin 3000, offsets
        // 1000 and a 0.4 mm line, one with 문단 여백 무시 and one without, are one box whose left
        // line lies from 1113 to 1000 left of the text and whose right line as far right of the
        // column (x 289..291 and 1446..1448 px).
        let document = open_document(include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-margins-word.hwpx")).unwrap();
        let (_, sides, _) = box_edges(&document, "여백");
        let (left, right) = (8504 + 3000 - 1000 - 56, 8504 + 42520 + 1000 + 56);
        assert!(sides.iter().any(|(x0, x1)| (x0 - left).abs() <= 2 && (x1 - right).abs() <= 2), "{sides:?}");
    }

    #[test]
    fn a_box_follows_the_margins_only_with_the_margin_flag_in_a_hangul_document() {
        // Hangul 2024's page image (200 dpi, 12-18) of a 한글 문서: paragraphs with left margin
        // 3000, offsets 1000 and a 0.4 mm line, with 문단 여백 무시 (`ignoreMargin` 1) and without.
        // The box of the first has its left line 1000 left of the text (x 291..293 px), that of
        // the second 1000 left of the column (207..209); both end 1000 right of the column.
        let document = open_document(include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-margins-hangul.hwpx")).unwrap();
        let (_, sides, _) = box_edges(&document, "여백");
        let right = 8504 + 42520 + 1000;
        for left in [8504 + 3000 - 1000, 8504 - 1000] {
            assert!(sides.iter().any(|(x0, x1)| (x0 - left).abs() <= 2 && (x1 - right).abs() <= 2), "{left}: {sides:?}");
        }
    }

    #[test]
    fn a_bordered_box_in_a_table_cell_follows_the_word_set() {
        // Hangul 2024 (12-18) on an MS 워드 호환 문서 with a 30000 wide cell (inner margins 510 and
        // 141) holding plain paragraphs and bordered ones (0.4 mm lines): offsets 0 with spacing
        // 1000 around it, offsets 1000, offsets 1000 with left margin 3000 and two lines with
        // offsets 1000. The lines in the cell part by the rooms as in the body (113 and 1113 on
        // top of the spacing: 3821, 12463, 21105, 29747), and the page image shows each box from
        // the room above its first line to the room below its last line's spacing, its lines
        // inside the room and outside the paragraph's margins by offset and line.
        let bytes = include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-cells-word.hwpx");
        let hangul = open_document(bytes).unwrap();
        let mut relaid = open_document(bytes).unwrap();
        relaid.inner.core.relayout_for_compatible_document();
        // In HWPUNIT from the cell's top left corner: the inner margins 141 and 510.
        let content = 141;
        let boxes = [(3821, 2708, 113), (12463, 2708, 1113), (21105, 2708, 1113), (29747, 2708 * 2, 1113)];
        for (name, document) in [("as Hangul saved it", &hangul), ("laid out again", &relaid)] {
            let cell = &document.inner.core.document().sections[0].paragraphs[2].controls;
            let ::rhwp::model::control::Control::Table(table) = &cell[0] else { panic!("{name}: no table") };
            let starts: Vec<i32> = table.cells[0].paragraphs.iter().map(|para| para.line_segs[0].vertical_pos).collect();
            // Laid out again, the room above is folded into the first line (as in the body).
            let folded = if name == "laid out again" { [113, 1113, 1113, 1113] } else { [0; 4] };
            assert_eq!([starts[1], starts[3], starts[5], starts[7]], [3821 - folded[0], 12463 - folded[1], 21105 - folded[2], 29747 - folded[3]], "{name}");
            let boxes_drawn = cell_boxes(document);
            for (start, lines, room) in boxes {
                for edge in [content + start - room + 56, content + start + lines + room - 56] {
                    assert!(boxes_drawn.iter().any(|drawn| (drawn.1 - edge).abs() <= 2 || (drawn.3 - edge).abs() <= 2), "{name}: no edge at {edge} in {boxes_drawn:?}");
                }
            }
            let (inner_left, inner_right) = (510, 30000 - 510);
            for (left, right) in [(inner_left - 56, inner_right + 56), (inner_left + 3000 - 1000 - 56, inner_right + 1000 + 56)] {
                assert!(boxes_drawn.iter().any(|drawn| (drawn.0 - left).abs() <= 2 && (drawn.2 - right).abs() <= 2), "{name}: {left}..{right} in {boxes_drawn:?}");
            }
            // The preview shows them cut at the cell's edges: the box of offsets 1000 from the
            // cell's left to its right.
            let (_, sides, _) = box_edges(document, "칸");
            let (cell_left, cell_right) = (8504 + 283, 8504 + 283 + 30000);
            assert!(sides.iter().any(|(x0, x1)| (x0 - cell_left).abs() <= 2 && (x1 - cell_right).abs() <= 2), "{name}: {sides:?}");
            assert!(sides.iter().any(|(x0, _)| (x0 - (cell_left + 510 - 56)).abs() <= 2), "{name}: {sides:?}");
        }
    }

    /// The stroked rectangles drawn in the first table cell of the first page, as (left, top,
    /// right, bottom) in HWPUNIT from the cell's top left corner.
    fn cell_boxes(document: &Document) -> Vec<(i64, i64, i64, i64)> {
        use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
        fn find_cell(node: &RenderNode) -> Option<&RenderNode> {
            if matches!(node.node_type, RenderNodeType::TableCell(_)) {
                return Some(node);
            }
            node.children.iter().find_map(find_cell)
        }
        fn collect(node: &RenderNode, out: &mut Vec<(f64, f64, f64, f64)>) {
            if let RenderNodeType::Rectangle(rectangle) = &node.node_type {
                if rectangle.style.stroke_width > 0.0 && rectangle.style.stroke_color.is_some() {
                    out.push((node.bbox.x, node.bbox.y, node.bbox.x + node.bbox.width, node.bbox.y + node.bbox.height));
                }
            }
            for child in &node.children {
                collect(child, out);
            }
        }
        let tree = document.inner.core.build_page_render_tree(0).unwrap();
        let cell = find_cell(&tree.root).expect("a table cell");
        let mut rectangles = Vec::new();
        collect(cell, &mut rectangles);
        let hu = |px: f64| (px * 75.0).round() as i64;
        let (x, y) = (cell.bbox.x, cell.bbox.y);
        rectangles.into_iter().map(|(x0, y0, x1, y1)| (hu(x0 - x), hu(y0 - y), hu(x1 - x), hu(y1 - y))).collect()
    }

    #[test]
    fn page_breaks_count_the_room_of_bordered_blocks_in_ms_word() {
        // Hangul 2024 (12-18) saving MS 워드 호환 문서 of 40 pairs of a plain paragraph and a
        // bordered one (offsets 1000, 0.4 mm lines, spacing 1000 around it) and of 30 pairs whose
        // bordered paragraph runs to two lines: six pages each, the pages starting where below.
        let page_of = |document: &Document, text: &str| -> usize {
            let total = document.layout(crate::PageRange(0..1)).unwrap().total_pages;
            let layout = document.layout(crate::PageRange(0..total)).unwrap();
            // The page's text without blanks holds `text` not followed by a digit.
            let needle: String = text.chars().filter(|ch| !ch.is_whitespace()).collect();
            let holds = |page: &crate::Page| {
                let hay: String = page.text.iter().flat_map(|run| run.text.chars()).filter(|ch| !ch.is_whitespace()).collect();
                hay.match_indices(&needle).any(|(at, _)| !hay[at + needle.len()..].starts_with(|ch: char| ch.is_ascii_digit()))
            };
            layout.pages.iter().position(holds).unwrap_or_else(|| {
                let first: Vec<&str> = layout.pages[0].text.iter().take(12).map(|run| run.text.as_str()).collect();
                panic!("no {text}; page 1 runs {first:?}")
            })
        };
        let pages = |document: &Document| document.layout(crate::PageRange(0..1)).unwrap().total_pages;
        let short = open_document(include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-pages-word.hwpx")).unwrap();
        assert_eq!(pages(&short), 6);
        for (text, page) in [("테두리 문단 6", 0), ("테두리 문단 7", 1), ("보통 문단 13", 1), ("보통 문단 14", 2), ("테두리 문단 34", 4), ("보통 문단 35", 5)] {
            assert_eq!(page_of(&short, text), page, "{text}");
        }
        let long = open_document(include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-long-word.hwpx")).unwrap();
        assert_eq!(pages(&long), 6);
        for (text, page) in [("테두리 문단 5", 0), ("보통 문단 6", 1), ("테두리 문단 10", 1), ("테두리 문단 11", 2), ("보통 문단 22", 4), ("테두리 문단 27", 5)] {
            assert_eq!(page_of(&long, text), page, "{text}");
        }
    }

    /// The room a single 10pt line of the relaid MS 워드 fixture holds above and below its text.
    fn folded(document: &Document, index: usize) -> (i32, i32) {
        let lines = &document.inner.core.document().sections[0].paragraphs[index].line_segs;
        let (first, last) = (&lines[0], &lines[lines.len() - 1]);
        (first.baseline_distance - 1266, last.line_height - last.baseline_distance - 426)
    }

    #[test]
    fn changing_a_shape_or_merging_counts_the_neighbours_room_again() {
        // Paragraph 15 (0.4 mm border, offsets 0), 16 plain, 17 (another border), 18 plain. Given
        // 15's shape, 17 is a block of its own; merging 16 into 15 makes 15 and 17 neighbours of
        // one block, so the room between them goes (Hangul's rule of 12-16); 17 given its own
        // shape back parts them again.
        let mut document = open_document(BORDERS_WORD).unwrap();
        document.inner.core.relayout_for_compatible_document();
        let shape = |document: &Document, index: usize| document.inner.core.document().sections[0].paragraphs[index].para_shape_id;
        let (bordered, own) = (shape(&document, 15), shape(&document, 17));
        assert_eq!([folded(&document, 15), folded(&document, 17)], [(113, 113), (333, 728)]);
        document.inner.core.set_para_shape_id_native(0, 17, bordered).unwrap();
        assert_eq!([folded(&document, 15), folded(&document, 16), folded(&document, 17)], [(113, 113), (0, 0), (113, 113)]);
        document.inner.core.merge_paragraph_native(0, 16).unwrap();
        assert_eq!([folded(&document, 15), folded(&document, 16)], [(113, 0), (0, 113)]);
        document.inner.core.set_para_shape_id_native(0, 16, own).unwrap();
        assert_eq!([folded(&document, 15), folded(&document, 16)], [(113, 113), (333, 728)]);
        // The lines follow one another without the room that went.
        let lines = &document.inner.core.document().sections[0].paragraphs;
        assert_eq!(lines[16].line_segs[0].vertical_pos, lines[15].line_segs[0].vertical_pos + 2708 + 226);
    }

    /// The lines of the first cell of the table of the cells fixture: per paragraph, its first
    /// line's position and baseline and its last line's height under the baseline.
    fn cell_lines(document: &Document) -> Vec<(i32, i32, i32)> {
        let controls = &document.inner.core.document().sections[0].paragraphs[2].controls;
        let ::rhwp::model::control::Control::Table(table) = &controls[0] else { panic!("no table") };
        table.cells[0].paragraphs.iter().map(|para| {
            let (first, last) = (&para.line_segs[0], &para.line_segs[para.line_segs.len() - 1]);
            (first.vertical_pos, first.baseline_distance, last.line_height - last.baseline_distance)
        }).collect()
    }

    #[test]
    fn typing_in_a_bordered_cell_paragraph_keeps_its_room() {
        // The cells fixture (Hangul 2024, 12-18): bordered paragraphs 1, 3, 5 and 7 in a cell of
        // an MS 워드 호환 문서, 113 or 1113 apart from their neighbours. Laying the whole document
        // out again folds that room into their first and last lines; typing in one of them lays
        // that paragraph out again with the same room, and the cell's lines stay where they were.
        let bytes = include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-cells-word.hwpx");
        let mut relaid = open_document(bytes).unwrap();
        relaid.inner.core.relayout_for_compatible_document();
        let expected = cell_lines(&relaid);
        for (index, room) in [(1, 113), (3, 1113), (5, 1113), (7, 1113)] {
            assert_eq!((expected[index].1 - 1266, expected[index].2 - 426), (room, room), "paragraph {index} laid out again");
        }
        for stored in [false, true] {
            let mut edited = open_document(bytes).unwrap();
            if !stored {
                edited.inner.core.relayout_for_compatible_document();
            }
            for index in [1, 3, 5] {
                edited.inner.core.insert_text_in_cell_native(0, 2, 0, 0, index, 0, "가").unwrap();
                edited.inner.core.delete_text_in_cell_native(0, 2, 0, 0, index, 0, 1).unwrap();
            }
            let lines = cell_lines(&edited);
            for (index, room) in [(1, 113), (3, 1113), (5, 1113)] {
                assert_eq!((lines[index].1 - 1266, lines[index].2 - 426), (room, room), "paragraph {index} typed in (as Hangul saved it: {stored})");
            }
            if !stored {
                assert_eq!(lines, expected, "the cell's lines after typing");
            }
        }
    }

    #[test]
    fn changing_a_cell_shape_or_merging_in_a_cell_counts_the_neighbours_room_again() {
        // The cells fixture laid out again: cell paragraphs 3 and 5 are bordered blocks of their
        // own (offsets 1000, 1113 around each), 4 between them is plain. Given 3's shape, 4 joins
        // them into one block (the same border and offsets), so the rooms between them go; 4
        // given its plain shape back parts them again. Merging 4 into 3 leaves 3 and the old 5
        // neighbours of one block. Each time the cell's lines are where laying the whole
        // document out again puts them.
        let bytes = include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-cells-word.hwpx");
        let shape = |document: &Document, index: usize| {
            let controls = &document.inner.core.document().sections[0].paragraphs[2].controls;
            let ::rhwp::model::control::Control::Table(table) = &controls[0] else { panic!("no table") };
            table.cells[0].paragraphs[index].para_shape_id
        };
        let rooms = |document: &Document, indices: &[usize]| -> Vec<(i32, i32)> {
            let lines = cell_lines(document);
            indices.iter().map(|index| (lines[*index].1 - 1266, lines[*index].2 - 426)).collect()
        };
        let relaid_again = |document: &mut Document| {
            let lines = cell_lines(document);
            document.inner.core.relayout_for_compatible_document();
            assert_eq!(lines, cell_lines(document), "the cell's lines against laying the document out again");
        };
        let mut document = open_document(bytes).unwrap();
        document.inner.core.relayout_for_compatible_document();
        let (bordered, plain) = (shape(&document, 3), shape(&document, 4));
        assert_eq!(rooms(&document, &[3, 4, 5]), [(1113, 1113), (0, 0), (1113, 1113)]);
        document.inner.core.set_cell_para_shape_id_native(0, 2, 0, 0, 4, bordered).unwrap();
        assert_eq!(rooms(&document, &[3, 4, 5]), [(1113, 0), (0, 0), (0, 1113)]);
        document.inner.core.set_cell_para_shape_id_native(0, 2, 0, 0, 4, plain).unwrap();
        assert_eq!(rooms(&document, &[3, 4, 5]), [(1113, 1113), (0, 0), (1113, 1113)]);
        relaid_again(&mut document);
        document.inner.core.merge_paragraph_in_cell_native(0, 2, 0, 0, 4).unwrap();
        assert_eq!(rooms(&document, &[3, 4]), [(1113, 0), (0, 1113)]);
        relaid_again(&mut document);
        // Through the paragraph shape dialog's path too: 4 in the joined block given offsets 500
        // parts the three into blocks of their own again.
        let mut document = open_document(bytes).unwrap();
        document.inner.core.relayout_for_compatible_document();
        document.inner.core.set_cell_para_shape_id_native(0, 2, 0, 0, 4, bordered).unwrap();
        document.inner.core.apply_para_format_in_cell_native(0, 2, 0, 0, 4, r#"{"borderSpacing":[0,0,500,500]}"#).unwrap();
        assert_eq!(rooms(&document, &[3, 4, 5]), [(1113, 1113), (613, 613), (1113, 1113)]);
        relaid_again(&mut document);
    }

    #[test]
    fn a_paragraph_fill_in_a_table_cell_is_drawn_in_its_box() {
        // Hangul 2024's page images (200 dpi, 12-18) of the cells fixture with a yellow fill in
        // the bordered paragraphs' border fill: the fill runs between the box's lines and stops
        // at the cell's edges, in an MS 워드 호환 문서 and in a 한글 문서 alike. Each box is
        // filled where it is drawn. A 한글 문서's box holds the paragraph spacing before and
        // after it (spacing 1000 and offsets 1000: from 2000 above the first line to 2000 under
        // the last line's spacing).
        for name in ["word", "hangul"] {
            let bytes: &[u8] = if name == "word" {
                include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-cell-fill-word.hwpx")
            } else {
                include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-cell-fill-hangul.hwpx")
            };
            let document = open_document(bytes).unwrap();
            let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
            let fills: Vec<&crate::Rect> = page.paragraph_backgrounds.iter().filter(|(_, color)| *color == [255, 255, 0]).map(|(rect, _)| rect).collect();
            assert_eq!(fills.len(), 4, "{name}: {:?}", page.paragraph_backgrounds);
            assert_eq!(page.paragraph_borders.len(), 4, "{name}");
            for (border, _, _) in &page.paragraph_borders {
                assert!(fills.iter().any(|fill| **fill == *border), "{name}: no fill at {border:?} in {fills:?}");
            }
            // Where Hangul's box lines (3 px) stand at 200 dpi down the column 1070 px from the
            // page's left (inside the cell, right of its text: only the boxes with offsets 1000
            // reach it), the fill between them; their centres in HWPUNIT from the cell's top (the
            // table's top line at 434 px).
            let hu = |px: f64| (px * 75.0).round() as i64;
            let cell_top = hu(page.table_cells[0].bounds.y);
            let column = 1070.0 * 7200.0 / 200.0 / 75.0;
            let mut runs: Vec<(i64, i64)> = fills.iter()
                .filter(|fill| fill.x <= column && column <= fill.x + fill.width)
                .map(|fill| (hu(fill.y) - cell_top, hu(fill.y + fill.height) - cell_top))
                .collect();
            runs.sort();
            let hangul: [(i64, i64); 3] = if name == "word" {
                [(755, 889), (995, 1129), (1235, 1444)]
            } else {
                [(691, 878), (897, 1028), (1048, 1248)]
            }
            .map(|(top, bottom)| ((top - 434) * 36, (bottom - 434) * 36));
            assert_eq!(runs.len(), 3, "{name}: {runs:?}");
            for ((top, bottom), (hangul_top, hangul_bottom)) in runs.iter().zip(hangul) {
                assert!((top - hangul_top).abs() <= 40 && (bottom - hangul_bottom).abs() <= 40, "{name}: {runs:?} against Hangul's {hangul:?}");
            }
        }
    }

    #[test]
    fn a_bordered_paragraph_split_over_pages_is_drawn_open_at_the_break_in_ms_word() {
        // Hangul 2024 (12-18) on the long fixture with 테두리 문단 5 (offsets 1000,
        // 0.4 mm lines, a yellow fill) running to nine lines: three stay on page 1 under the
        // room above (56929), the six others start page 2 at 0 without that room and the room
        // below follows the last (보통 문단 6 at 13540 + 2708 + 1113 + 1000). Its page images
        // (200 dpi): on page 1 the box has its top line and its fill runs to the last line's
        // spacing (65053) without a bottom line; on page 2 the fill starts at the body's top
        // without a top line and the bottom line stands in the room below.
        let bytes = include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-split-word.hwpx");
        let stored = open_document(bytes).unwrap();
        let lines: Vec<Vec<i32>> = stored.inner.core.document().sections[0].paragraphs.iter()
            .map(|para| para.line_segs.iter().map(|seg| seg.vertical_pos).collect())
            .filter(|lines: &Vec<i32>| lines.len() > 2)
            .collect();
        assert_eq!(lines, [[56929, 59637, 62345, 0, 2708, 5416, 8124, 10832, 13540]]);
        let mut relaid = open_document(bytes).unwrap();
        relaid.inner.core.relayout_for_compatible_document();
        let body_top = 5668 + 4252;
        for (name, document) in [("as Hangul saved it", &stored), ("laid out again", &relaid)] {
            let total = document.layout(crate::PageRange(0..1)).unwrap().total_pages;
            assert_eq!(total, 6, "{name}");
            let layout = document.layout(crate::PageRange(0..2)).unwrap();
            let hu = |px: f64| (px * 75.0).round() as i64 - body_top;
            // Per page: the fill's top and bottom, and the horizontal lines drawn.
            let page = |index: usize| {
                let page = &layout.pages[index];
                let fills: Vec<(i64, i64)> = page.paragraph_backgrounds.iter().filter(|(_, color)| *color == [255, 255, 0])
                    .map(|(rect, _)| (hu(rect.y), hu(rect.y + rect.height))).collect();
                let mut lines: Vec<i64> = page.rules.iter().filter(|rule| rule.from.1 == rule.to.1).map(|rule| hu(rule.from.1)).collect();
                for (rect, _, _) in &page.paragraph_borders {
                    lines.extend([hu(rect.y), hu(rect.y + rect.height)]);
                }
                (fills, lines)
            };
            let (fills, lines) = page(0);
            let split = fills.iter().find(|fill| (fill.0 - (56929 - 1113 + 56)).abs() <= 60).copied();
            let Some((_, bottom)) = split else { panic!("{name}: page 1 fills {fills:?}") };
            assert!((bottom - 65053).abs() <= 60, "{name}: page 1 fill ends at {bottom}");
            assert!(lines.iter().any(|line| (line - (56929 - 1113 + 56)).abs() <= 60), "{name}: no top line in {lines:?}");
            assert!(!lines.iter().any(|line| (line - 65053).abs() <= 200), "{name}: a bottom line at the break in {lines:?}");
            let (fills, lines) = page(1);
            let Some((top, bottom)) = fills.iter().find(|fill| fill.0 <= 60).copied() else { panic!("{name}: page 2 fills {fills:?}") };
            assert!(top.abs() <= 60 && (bottom - (13540 + 2708 + 1113 - 56)).abs() <= 60, "{name}: page 2 fill {fills:?}");
            assert!(!lines.iter().any(|line| line.abs() <= 200), "{name}: a top line at the break in {lines:?}");
            assert!(lines.iter().any(|line| (line - (13540 + 2708 + 1113 - 56)).abs() <= 60), "{name}: no bottom line in {lines:?}");
            let next = layout.pages[1].text.iter().find(|run| run.text.starts_with("보통")).map(|run| hu(run.baseline_y) - 1266);
            assert_eq!(next.map(|top| (top - (13540 + 2708 + 1113 + 1000)).abs() <= 2), Some(true), "{name}: 보통 문단 6 at {next:?}");
        }
    }

    /// The fixtures of 12-19 '머리말·주석의 상자': the body paragraphs of the borders fixture with
    /// a header, a footer and a note holding bordered paragraphs (a filled border with spacing
    /// 1000 around it and offsets 500; offsets 1000 with spacing 1000 around), and more body
    /// paragraphs of offsets 1000 and spacing 1000 (alone, two without 연결 and two with it), as
    /// Hangul 2024 saved them as a 한글 문서 and as an MS 워드 호환 문서.
    const STORIES_HANGUL: &[u8] = include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-stories-hangul.hwpx");
    const STORIES_WORD: &[u8] = include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-stories-word.hwpx");

    /// Per page of `document`: the top and bottom of each paragraph box and fill drawn, in px at
    /// 200 dpi (Hangul's page images), and the baseline of the first run starting with `text`.
    fn boxes_at_200_dpi(document: &Document) -> Vec<(Vec<(f64, f64)>, Vec<(f64, f64)>, crate::Page)> {
        let total = document.layout(crate::PageRange(0..1)).unwrap().total_pages;
        let layout = document.layout(crate::PageRange(0..total)).unwrap();
        let px = |value: f64| value * 200.0 / 96.0;
        layout.pages.into_iter().map(|page| {
            let borders = page.paragraph_borders.iter().map(|(rect, _, _)| (px(rect.y), px(rect.y + rect.height))).collect();
            let fills = page.paragraph_backgrounds.iter().map(|(rect, _)| (px(rect.y), px(rect.y + rect.height))).collect();
            (borders, fills, page)
        }).collect()
    }

    fn assert_boxes(name: &str, drawn: &[(f64, f64)], hangul: &[(f64, f64)]) {
        for (top, bottom) in hangul {
            assert!(
                drawn.iter().any(|(y0, y1)| (y0 - top).abs() <= 1.5 && (y1 - bottom).abs() <= 1.5),
                "{name}: no box at {top}..{bottom} in {drawn:?}"
            );
        }
    }

    #[test]
    fn a_box_holds_the_spacing_after_its_paragraph_in_a_hangul_document() {
        // Hangul 2024's page images (200 dpi, 12-19 '본문 상자') of the stories fixture as a 한글
        // 문서: the centres of the box lines down the column 1300 px from the left. A box runs
        // from the spacing before and the top offset above its first line to the spacing after
        // and the bottom offset under its last line's spacing; a filled box too (offsets 500,
        // spacing 1000 around it: 1254..1382). Neighbours of one border without 연결 are boxes of
        // their own that overlap by their offsets; with 연결 they are one box.
        let pages = boxes_at_200_dpi(&open_document(STORIES_HANGUL).unwrap());
        let (borders, fills, _) = &pages[1];
        let hangul = [(780.0, 824.0), (944.0, 1016.0), (974.0, 1074.0), (1254.5, 1382.0), (1413.0, 1485.0), (1485.0, 1557.0), (1796.0, 1952.0)];
        assert_boxes("page 2", borders, &hangul);
        assert_boxes("page 2 fill", fills, &[(1254.5, 1382.0)]);
        let (borders, _, _) = &pages[2];
        assert_boxes("page 3", borders, &[(519.0, 674.0), (619.0, 774.0), (763.0, 1019.0)]);
        assert!(!borders.iter().any(|(top, bottom)| (top - 763.0).abs() <= 1.5 && (bottom - 919.0).abs() <= 2.0), "page 3: 잇기 하나 alone in {borders:?}");
    }

    #[test]
    fn bordered_paragraphs_in_headers_footers_and_notes_are_boxed() {
        // Hangul 2024's page images (200 dpi, 12-19 '머리말·주석의 상자'). A 한글 문서 draws the
        // boxes of a header, a footer and a note as in the body: the filled one from 1500 above
        // its line to 3100 under its top (188..316 in the header, 1729..1857 in the note), those
        // of offsets 1000 from 2000 above to 3600 under (the header's two, 274..430 and 374..530,
        // overlapping by their offsets), the footer's 1943..2098. They used to be left out.
        let pages = boxes_at_200_dpi(&open_document(STORIES_HANGUL).unwrap());
        let (borders, fills, _) = &pages[0];
        assert_boxes("한글 문서", borders, &[(188.0, 316.0), (274.0, 430.0), (374.0, 530.0), (1729.0, 1857.0), (1815.0, 1970.0), (1943.0, 2098.0)]);
        assert_boxes("한글 문서 fills", fills, &[(188.0, 316.0), (1729.0, 1857.0)]);
        // An MS 워드 호환 문서: the header's lines part by the rooms of their blocks (Hangul's
        // lines at 4321, 10755, 15463 and 20284 under a 14000 high header, the last two drawn
        // past it), its boxes drawn without the paragraph spacing inside the rooms (262..368
        // filled; the two of offsets 1000 one block, 427..692). The footer's box stands as far
        // above and below its line's baseline (−64.5 and +69.5) as Hangul's.
        let pages = boxes_at_200_dpi(&open_document(STORIES_WORD).unwrap());
        let (borders, fills, page) = &pages[0];
        assert_boxes("MS 워드", borders, &[(262.0, 368.0), (427.0, 692.0)]);
        assert_boxes("MS 워드 fill", fills, &[(262.0, 368.0)]);
        let baseline = |text: &str| page.text.iter().find(|run| run.text.starts_with(text)).map(|run| run.baseline_y * 200.0 / 96.0).unwrap();
        let header_top = 5668.0 / 36.0;
        for (text, top) in [("머리 배경", 4321.0), ("머리 간격 둘", 15463.0), ("머리 끝", 20284.0)] {
            assert!((baseline(text) - (header_top + (top + 1266.0) / 36.0)).abs() <= 1.0, "{text} at {}", baseline(text));
        }
        let footer = baseline("꼬리 간격");
        assert_boxes("MS 워드 footer", borders, &[(footer - 64.5, footer + 69.5)]);
    }

    /// The baseline in px at 200 dpi (Hangul's page images) of the run `text` on `page`.
    fn baseline_at_200_dpi(page: &crate::Page, text: &str) -> f64 {
        page.text.iter().find(|run| run.text.trim() == text).map(|run| run.baseline_y * 200.0 / 96.0)
            .unwrap_or_else(|| panic!("no run {text}"))
    }

    #[test]
    fn notes_of_an_ms_word_document_hold_the_room_of_their_bordered_blocks() {
        // Hangul 2024's page images (200 dpi, 12-19 '본문 상자의 나머지') of the stories fixture as
        // an MS 워드 호환 문서: the note's lines stand as far apart as Hangul saved them (0, 4321,
        // 10755, 15576: the rooms of the bordered blocks between them), the filled box from
        // 50.8 above 주 배경's baseline to 55.2 under it and the box of offsets 1000 from 64.8
        // above 주 간격's to 69.2 under it, inside the rooms as in the header. They used to be
        // left out, and the lines stood without the rooms.
        let pages = boxes_at_200_dpi(&open_document(STORIES_WORD).unwrap());
        let (borders, fills, page) = &pages[0];
        let first = baseline_at_200_dpi(page, "주 보통");
        for (text, apart) in [("주 배경", 120.0), ("주 간격", 299.0), ("주 끝", 433.0)] {
            let line = baseline_at_200_dpi(page, text) - first;
            assert!((line - apart).abs() <= 1.0, "{text} {line} under 주 보통");
        }
        let (filled, spaced) = (baseline_at_200_dpi(page, "주 배경"), baseline_at_200_dpi(page, "주 간격"));
        assert_boxes("note boxes", borders, &[(filled - 50.8, filled + 55.2), (spaced - 64.8, spaced + 69.2)]);
        assert_boxes("note fill", fills, &[(filled - 50.8, filled + 55.2)]);
        // With the footer within its area (꼬리 간격 alone) the note ends its last line's spacing
        // (1016) above the footer, where Hangul draws 주 끝 (its baseline at 1929.8).
        let short = open_document(include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-footer-short-word.hwpx")).unwrap();
        let pages = boxes_at_200_dpi(&short);
        let end = baseline_at_200_dpi(&pages[0].2, "주 끝");
        assert!((end - 1929.8).abs() <= 1.0, "주 끝 at {end}");
    }

    #[test]
    fn an_ms_word_footer_taller_than_its_area_grows_upwards() {
        // Hangul 2024's page images (200 dpi, 12-19 '본문 상자의 나머지'): in an MS 워드 호환 문서 a
        // footer whose saved lines (with their spacing and the rooms of its bordered blocks) end
        // past its area (9000) is drawn higher by as much, its last line's spacing ending at the
        // area's bottom: 꼬리 간격 (saved at 2113) and 꼬리 끝 (6934, ending at 9642) at 2045.8
        // and 2179.8; two more lines (ending at 15058) put 꼬리 간격 at 1895.8 and 꼬리 끝3 at
        // 2179.8; 꼬리 간격 alone stays at its saved position (2063.8; Jueony used to leave out
        // its spacing before, 1113 lower than saved).
        for (bytes, lines) in [
            (STORIES_WORD, &[("꼬리 간격", 2045.8), ("꼬리 끝", 2179.8)][..]),
            (&include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-footer-tall-word.hwpx")[..], &[("꼬리 간격", 1895.8), ("꼬리 끝*", 2179.8)][..]),
            (&include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-footer-short-word.hwpx")[..], &[("꼬리 간격", 2063.8)][..]),
        ] {
            let pages = boxes_at_200_dpi(&open_document(bytes).unwrap());
            let (borders, _, page) = &pages[0];
            for (text, hangul) in lines {
                // `*`: the lowest line starting so (꼬리 끝3, whose digit is a run of its own).
                let ours = match text.strip_suffix('*') {
                    Some(start) => page.text.iter().filter(|run| run.text.starts_with(start)).map(|run| run.baseline_y * 200.0 / 96.0).fold(f64::MIN, f64::max),
                    None => baseline_at_200_dpi(page, text),
                };
                assert!((ours - hangul).abs() <= 1.0, "{text} at {ours}, Hangul's at {hangul}");
            }
            let footer = baseline_at_200_dpi(page, "꼬리 간격");
            assert_boxes("footer box", borders, &[(footer - 64.5, footer + 69.5)]);
        }
    }

    /// The lines of the cell holding the bordered paragraphs of the nested fixture (the cells
    /// fixture's table inside the one cell of an outer table), as [`cell_lines`] gives them.
    fn nested_cell_lines(document: &Document) -> Vec<(i32, i32, i32)> {
        let controls = &document.inner.core.document().sections[0].paragraphs[2].controls;
        let ::rhwp::model::control::Control::Table(outer) = &controls[0] else { panic!("no table") };
        let ::rhwp::model::control::Control::Table(table) = &outer.cells[0].paragraphs[0].controls[0] else { panic!("no inner table") };
        table.cells[0].paragraphs.iter().map(|para| {
            let (first, last) = (&para.line_segs[0], &para.line_segs[para.line_segs.len() - 1]);
            (first.vertical_pos, first.baseline_distance, last.line_height - last.baseline_distance)
        }).collect()
    }

    #[test]
    fn merging_paragraphs_in_a_table_inside_a_cell_counts_the_room_again() {
        // The cells fixture's table inside the cell of another table, as Hangul 2024 saved it
        // (12-19: the inner cell's lines where they are in the cells fixture). Merging plain
        // paragraph 4 into bordered 3 there leaves 3 and the old 5 neighbours of one block (the
        // same border and offsets): 3 keeps the room above it only and the old 5 the room below
        // it only, as merging in the table of the cells fixture gives them. The neighbour's room
        // used to stay as it was.
        let mut nested = open_document(include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-nested-word.hwpx")).unwrap();
        let mut flat = open_document(include_bytes!("../../tests/fixtures/hangul-compatible-layout-border-cells-word.hwpx")).unwrap();
        assert_eq!(nested_cell_lines(&nested), cell_lines(&flat));
        nested.inner.core.merge_paragraph_in_cell_by_path(0, 2, &[(0, 0, 0), (0, 0, 4)]).unwrap();
        flat.inner.core.merge_paragraph_in_cell_native(0, 2, 0, 0, 4).unwrap();
        let lines = nested_cell_lines(&nested);
        let rooms: Vec<(i32, i32)> = [3, 4].iter().map(|index| (lines[*index].1 - 1266, lines[*index].2 - 426)).collect();
        assert_eq!(rooms, [(1113, 0), (0, 1113)]);
        assert_eq!(lines, cell_lines(&flat));
    }

    #[test]
    fn partial_or_dashed_boxes_in_a_note_are_drawn_by_their_sides() {
        // The stories fixture as a 한글 문서 with the border of offsets 1000 given no left line and
        // a dashed top line: Hangul 2024 draws such a box by its sides (12-19 '본문 상자의
        // 나머지'), the note's (1815..1970 at 200 dpi) too. Its sides used to be left out of the
        // preview, which drew a header's and a footer's; the note's separator is no side.
        let mut document = open_document(STORIES_HANGUL).unwrap();
        document.inner.atomic_edit(|core| {
            let doc_info = &mut core.document_mut().doc_info;
            let id = doc_info.para_shapes[27].border_fill_id as usize;
            let fill = &mut doc_info.border_fills[id - 1];
            fill.raw_data = None;
            fill.borders[0].line_type = ::rhwp::model::style::BorderLineType::None;
            fill.borders[2].line_type = ::rhwp::model::style::BorderLineType::Dash;
            core.relayout_for_compatible_document();
            Ok(())
        }).unwrap();
        let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
        let px = |value: f64| value * 200.0 / 96.0;
        let near = |value: f64, hangul: f64| (px(value) - hangul).abs() <= 1.5;
        let top = page.rules.iter().find(|rule| rule.from.1 == rule.to.1 && near(rule.from.1, 1815.0));
        assert_eq!(top.map(|rule| rule.dash), Some(1), "no dashed top side in {:?}", page.rules);
        assert!(page.rules.iter().any(|rule| rule.from.0 == rule.to.0 && near(rule.from.1, 1815.0) && near(rule.to.1, 1970.0)), "no right side in {:?}", page.rules);
        assert!(page.rules.iter().any(|rule| rule.from.1 == rule.to.1 && near(rule.from.1, 1970.0)), "no bottom side in {:?}", page.rules);
        // The separator (0.12 mm, drawn 0.5 wide) is drawn too, once, above the note's box.
        let separator: Vec<_> = page.rules.iter().filter(|rule| rule.width < 1.0).collect();
        assert!(matches!(separator[..], [rule] if rule.from.1 == rule.to.1 && px(rule.from.1) < 1815.0), "{:?}", page.rules);
    }

    #[test]
    fn without_lines_outside_the_room_takes_half_of_each_line() {
        // Hangul 2024 (12-18) opening the fixture as HWP with the MS Word set less
        // `applyParaBorderToOutside`: paragraph 15 starts at 2764 (2708 + 56), 17 at 8552
        // (5528 + 2708 + 316) and 18 at 11974 (8552 + 2708 + 714).
        let mut document = open_document(BORDERS_WORD).unwrap();
        let word = CompatibleDocument::of_target(2).layout;
        document.inner.atomic_edit(|core| {
            CompatibleDocument { target: 2, layout: [word[0], word[1] & !(1 << 15), word[2], word[3], word[4]] }
                .write_records(&mut core.document_mut().doc_info.extra_records);
            core.relayout_for_compatible_document();
            Ok(())
        }).unwrap();
        assert_eq!([folded(&document, 15), folded(&document, 17)], [(56, 56), (316, 714)]);
    }

    #[test]
    fn raised_and_lowered_text_is_drawn_off_its_baseline() {
        // Paragraph 29: "기준 " then 10pt text raised 50 %, lowered 50 % and raised 100 %.
        // Hangul draws them 500, 500 and 1000 HWPUNIT off the baseline in a 한글 문서 and an MS
        // 워드 호환 문서 alike (page images at 200 dpi, 12-16); a 20pt run raised 25 % by 500.
        for bytes in [BORDERS_HANGUL, BORDERS_WORD] {
            let document = open_document(bytes).unwrap();
            let total = document.layout(crate::PageRange(0..1)).unwrap().total_pages;
            let layout = document.layout(crate::PageRange(0..total)).unwrap();
            // (page, baseline) of the run starting with `text` nearest `near` on the page `page`.
            let find = |text: &str, page: Option<usize>, near: f64| -> (usize, f64) {
                layout.pages.iter().enumerate()
                    .filter(|(index, _)| page.is_none_or(|page| page == *index))
                    .flat_map(|(index, page)| page.text.iter().map(move |run| (index, run)))
                    .filter(|(_, run)| run.text.starts_with(text))
                    .map(|(index, run)| (index, run.baseline_y))
                    .min_by(|a, b| (a.1 - near).abs().total_cmp(&(b.1 - near).abs()))
                    .unwrap_or_else(|| panic!("no run {text}"))
            };
            let px = |hwp: f64| hwp * 96.0 / 7200.0;
            let (page, base) = find("기준", None, 0.0);
            let baseline = |text: &str| find(text, Some(page), base).1;
            assert!((baseline("올림가") - (base - px(500.0))).abs() < 0.5, "{} for {base}", baseline("올림가"));
            assert!((baseline("내림가") - (base + px(500.0))).abs() < 0.5);
            assert!((baseline("100") - (base - px(1000.0))).abs() < 0.5);
            let (page, big) = find("큰기준", None, 0.0);
            assert!((find("큰올림", Some(page), big).1 - (big - px(500.0))).abs() < 0.5);
        }
    }

    /// The first `count` lines of page 1 drawn by the engine: their baselines in HWPUNIT.
    fn first_baselines(document: &Document, count: usize) -> (usize, Vec<i64>) {
        let layout = document.layout(crate::PageRange(0..1)).unwrap();
        let mut lines: Vec<i64> = layout.pages[0].text.iter().map(|run| (run.baseline_y * 7200.0 / 96.0).round() as i64).collect();
        lines.dedup();
        lines.truncate(count);
        (layout.total_pages as usize, lines)
    }

    #[test]
    fn lines_stand_on_the_line_grid_as_in_hangul() {
        // 12-17: the 30 paragraphs of the MS Word fixture under 줄 격자 1500 and 2000, opened in
        // Hangul 2024 as a 한글 문서 and as an MS 워드 호환 문서 and saved. A 한글 문서 starts every
        // line on the grid (1000 + 600 on 1500 → 3000, on 2000 → 2000) and draws it in the middle
        // of its pitches; an MS 워드 호환 문서 advances a 160 % line by 160 % of the pitch or by
        // whole pitches (1692 on 1500 → 3000, on 2000 → 3200) and draws it in the middle of that
        // (page images at 150 dpi: 700, 200, 654 and 754 lower than without the grid).
        for (bytes, room, pages) in [
            (&include_bytes!("../../tests/fixtures/hangul-line-grid-1500-hangul.hwpx")[..], 700, 5),
            (&include_bytes!("../../tests/fixtures/hangul-line-grid-2000-hangul.hwpx")[..], 200, 4),
            (&include_bytes!("../../tests/fixtures/hangul-line-grid-1500-word.hwpx")[..], 654, 5),
            (&include_bytes!("../../tests/fixtures/hangul-line-grid-2000-word.hwpx")[..], 754, 5),
        ] {
            let saved = open_document(bytes).unwrap();
            let paragraphs = &saved.inner.core.document().sections[0].paragraphs;
            let hangul: Vec<i64> = paragraphs.iter().flat_map(|para| para.persisted_line_segs().iter().map(|seg| i64::from(seg.vertical_pos)).collect::<Vec<_>>()).take(8).collect();
            // Without the grid the first line's baseline stands its baseline distance under the body top (9920).
            let plain = 9920 + i64::from(paragraphs[0].persisted_line_segs()[0].baseline_distance);
            let mut engine = open_document(bytes).unwrap();
            engine.inner.core.relayout_for_compatible_document();
            let (total, lines) = first_baselines(&engine, 8);
            assert_eq!(total, pages, "pages, room {room}");
            assert!((lines[0] - plain - room).abs() <= 1, "first line {} under {plain} for room {room}", lines[0]);
            // The lines as Hangul saved them stand where the engine's own lines do (12-18).
            assert_eq!(first_baselines(&saved, 8).1, lines);
            for index in 1..8 {
                assert!(((lines[index] - lines[0]) - (hangul[index] - hangul[0])).abs() <= 1, "line {index} for room {room}: {lines:?} against {hangul:?}");
            }
        }
    }

    #[test]
    fn setting_a_line_grid_lays_the_lines_on_it() {
        // Jueony's 편집 용지 → 줄 격자 lays the section out again on the new grid at once.
        let bytes = include_bytes!("../../tests/fixtures/hangul-line-grid-2000-hangul.hwpx");
        let mut document = open_document(bytes).unwrap();
        assert_eq!(document.set_section_range_page_grid(0..1, (0, 0)), Ok(true));
        let (_, plain) = first_baselines(&document, 2);
        assert_eq!(plain[1] - plain[0], 1600);
        assert_eq!(document.set_section_range_page_grid(0..1, (2000, 0)), Ok(true));
        let (_, grid) = first_baselines(&document, 2);
        assert_eq!((grid[0] - plain[0], grid[1] - grid[0]), (200, 2000));
    }

    #[test]
    fn objects_reach_down_to_the_bottom_margin_under_the_switch() {
        // Paragraphs 17 and 18 of the objects fixture hold an 8504 tall rectangle 60000 and 66000
        // below them at the top of a page (body 9920..75682, bottom margin at 79934). Hangul
        // 2024 (12-17) keeps the first at 69920 in a 훈민정음 문서 (`extendVertLimitToPageMargins`,
        // also in the MS Word set) and moves it to the next page in a 한글 문서; the second goes
        // to the next page in both. Jueony pulls what does not fit up: to the body's bottom in a
        // 한글 문서 and to the bottom margin under the switch.
        let top = |bytes: &[u8], para: usize| -> f64 {
            let document = open_document(bytes).unwrap();
            let pages = document.inner.core.page_count();
            (0..pages).find_map(|page| {
                let tree = document.inner.core.build_page_render_tree(page).unwrap();
                let mut stack = vec![&tree.root];
                while let Some(node) = stack.pop() {
                    if let ::rhwp::renderer::render_tree::RenderNodeType::Rectangle(rectangle) = &node.node_type {
                        if rectangle.para_index == Some(para) && rectangle.control_index.is_some() {
                            return Some(node.bbox.y);
                        }
                    }
                    stack.extend(node.children.iter());
                }
                None
            }).unwrap_or_else(|| panic!("no rectangle in paragraph {para}"))
        };
        let px = |hwp: f64| hwp * 96.0 / 7200.0;
        let hangul = include_bytes!("../../tests/fixtures/hangul-compatible-layout-objects-hangul.hwpx");
        let hunmin = include_bytes!("../../tests/fixtures/hangul-compatible-layout-objects-hunmin.hwpx");
        assert!((top(hunmin, 17) - px(69920.0)).abs() < 1.0, "{}", top(hunmin, 17));
        assert!((top(hangul, 17) - px(75682.0 - 8504.0)).abs() < 1.0, "{}", top(hangul, 17));
        assert!((top(hunmin, 18) - px(79934.0 - 8504.0)).abs() < 1.0, "{}", top(hunmin, 18));
        assert!((top(hangul, 18) - px(75682.0 - 8504.0)).abs() < 1.0, "{}", top(hangul, 18));
    }


    /// The line starts of every body paragraph.
    fn line_starts(document: &Document) -> Vec<Vec<u32>> {
        document.inner.core.document().sections[0].paragraphs.iter()
            .map(|para| para.line_segs.iter().map(|seg| seg.text_start).collect())
            .collect()
    }

    #[test]
    fn lines_as_hangul_saved_them_stand_on_the_line_grid() {
        // 12-17: Hangul 2024 keeps its plain lines (1000 + 600, 1692 + 1016) in the records of a
        // 줄 격자 document and moves each line onto the grid; the lines inside a paragraph are drawn
        // as far apart as Hangul's records place them and as Jueony's own layout puts them.
        for bytes in [
            &include_bytes!("../../tests/fixtures/hangul-line-grid-1500-hangul.hwpx")[..],
            &include_bytes!("../../tests/fixtures/hangul-line-grid-2000-hangul.hwpx")[..],
            &include_bytes!("../../tests/fixtures/hangul-line-grid-1500-word.hwpx")[..],
            &include_bytes!("../../tests/fixtures/hangul-line-grid-2000-word.hwpx")[..],
        ] {
            let saved = open_document(bytes).unwrap();
            let paragraphs = &saved.inner.core.document().sections[0].paragraphs;
            let hangul: Vec<i64> = paragraphs.iter().flat_map(|para| para.persisted_line_segs().iter().map(|seg| i64::from(seg.vertical_pos)).collect::<Vec<_>>()).take(8).collect();
            let (_, lines) = first_baselines(&saved, 8);
            for index in 1..8 {
                assert!(((lines[index] - lines[0]) - (hangul[index] - hangul[0])).abs() <= 1, "line {index}: {lines:?} against {hangul:?}");
            }
        }
        // A 20pt paragraph (2000 + 1200 lines 4000 apart, 400 into their pitches), one without the
        // grid (12000, 13600) and one with it after the first (18000, 20000, 200 into the pitch).
        let objects = open_document(include_bytes!("../../tests/fixtures/hangul-grid-objects-2000-1200-hangul.hwpx")).unwrap();
        let (_, lines) = first_baselines(&objects, 7);
        let steps: Vec<i64> = lines.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert_eq!(steps, [4000, 4000, 12000 - 8000 - 400 - 1700 + 850, 1600, 18000 - 13600 + 200, 2000], "{lines:?}");
        // The first line of a paragraph saved by Hangul stands where Jueony's layout puts it.
        let bytes = include_bytes!("../../tests/fixtures/hangul-line-grid-1500-hangul.hwpx");
        let mut relaid = open_document(bytes).unwrap();
        relaid.inner.core.relayout_for_compatible_document();
        assert_eq!(first_baselines(&open_document(bytes).unwrap(), 8), first_baselines(&relaid, 8));
    }

    #[test]
    fn characters_take_the_char_grid_as_in_hangul() {
        // 12-17: the 30 paragraphs of the line grid fixture with 글자 격자 1200 (and 800), opened
        // in Hangul 2024 and saved. A 한글 문서 gives each character whole pitches (35 on a line
        // of 42520 on 1200; 가 two on 800) and breaks a line after any character; an MS 워드 호환
        // 문서 adds 200 after a full-width character and 100 after any other. Jueony breaks the
        // lines of (nearly) every paragraph where Hangul does.
        for (bytes, at_least) in [
            (&include_bytes!("../../tests/fixtures/hangul-char-grid-1200-hangul.hwpx")[..], 29),
            (&include_bytes!("../../tests/fixtures/hangul-char-grid-800-hangul.hwpx")[..], 25),
            (&include_bytes!("../../tests/fixtures/hangul-char-grid-1200-word.hwpx")[..], 28),
            (&include_bytes!("../../tests/fixtures/hangul-char-grid-800-word.hwpx")[..], 25),
            (&include_bytes!("../../tests/fixtures/hangul-grid-objects-2000-1200-hangul.hwpx")[..], 8),
        ] {
            let hangul = line_starts(&open_document(bytes).unwrap());
            let mut engine = open_document(bytes).unwrap();
            engine.inner.core.relayout_for_compatible_document();
            let ours = line_starts(&engine);
            let same = hangul.iter().zip(&ours).filter(|(a, b)| a == b).count();
            let diffs: Vec<_> = hangul.iter().zip(&ours).enumerate().filter(|(_, (a, b))| a != b).collect();
            assert!(same >= at_least, "{same} paragraphs alike: {diffs:?}");
        }
        // Each character is drawn alone in the middle of its pitches (한글 문서: 다람쥐 on 1200,
        // 가 970 wide 115 into its pitch), or with the extra after it (MS 워드: 1170 apart).
        let x_of = |bytes: &[u8], from: &str| -> Vec<f64> {
            let document = open_document(bytes).unwrap();
            let layout = document.layout(crate::PageRange(0..1)).unwrap();
            layout.pages[0].text.iter().skip_while(|run| run.text != from).take(3).map(|run| run.bounds.x * 7200.0 / 96.0).collect()
        };
        let hangul = x_of(include_bytes!("../../tests/fixtures/hangul-char-grid-1200-hangul.hwpx"), "다");
        assert!((hangul[1] - hangul[0] - 1200.0).abs() < 2.0 && (hangul[2] - hangul[1] - 1200.0).abs() < 2.0, "{hangul:?}");
        let word = x_of(include_bytes!("../../tests/fixtures/hangul-char-grid-1200-word.hwpx"), "다");
        assert!((word[1] - word[0] - 1170.0).abs() < 15.0, "{word:?}");
        // Setting a 글자 격자 in 편집 용지 lays the section out on it at once.
        let bytes = include_bytes!("../../tests/fixtures/hangul-char-grid-1200-hangul.hwpx");
        let hangul = line_starts(&open_document(bytes).unwrap());
        let mut document = open_document(bytes).unwrap();
        assert_eq!(document.set_section_range_page_grid(0..1, (0, 0)), Ok(true));
        assert_ne!(line_starts(&document), hangul);
        assert_eq!(document.set_section_range_page_grid(0..1, (0, 1200)), Ok(true));
        let same = hangul.iter().zip(&line_starts(&document)).filter(|(a, b)| a == b).count();
        assert!(same >= 29, "{same}");
    }

    #[test]
    fn paragraphs_on_the_line_grid_start_where_hangul_puts_them() {
        // 12-18: one-line paragraphs on lineGrid 2000 and 1500 (on the grid: 0, 1 (500 before,
        // 350 after), 2 (200 before), 4 (200), 5 (500/350), 8 (500/350), 9 (1500 before), 10;
        // off it: 3 (300 after), 6 (500 before), 7), saved by Hangul 2024. A paragraph on the
        // grid starts on the first grid line under the paragraph before and takes whole pitches
        // for its spacing before; the spacing after one takes whole pitches of its own. Laid out
        // again, every line stands where Hangul's records and the room of its pitch put it.
        let off_grid = [3, 6, 7];
        for (bytes, grid) in [
            (&include_bytes!("../../tests/fixtures/hangul-line-grid-spacing-2000-hangul.hwpx")[..], 2000),
            (&include_bytes!("../../tests/fixtures/hangul-line-grid-spacing-1500-hangul.hwpx")[..], 1500),
        ] {
            let saved = open_document(bytes).unwrap();
            let pitches = |height: i64| (height + grid - 1) / grid * grid;
            let expected: Vec<i64> = saved.inner.core.document().sections[0].paragraphs.iter().enumerate().map(|(index, para)| {
                let seg = &para.persisted_line_segs()[0];
                let plain = i64::from(seg.line_height + seg.line_spacing);
                let room = if off_grid.contains(&index) { 0 } else { (pitches(plain) - plain) / 2 };
                9920 + i64::from(seg.vertical_pos + seg.baseline_distance) + room
            }).collect();
            assert_eq!(expected.len(), 11);
            let mut engine = open_document(bytes).unwrap();
            engine.inner.core.relayout_for_compatible_document();
            // The first paragraph holds the section's empty 20pt run: Hangul's line is 2000 + 1200,
            // the engine's 1000 + 600, so the others are compared from paragraph 1 on.
            let (_, lines) = first_baselines(&engine, 11);
            assert_eq!(lines.len(), 11);
            for index in 2..11 {
                assert!(((lines[index] - lines[1]) - (expected[index] - expected[1])).abs() <= 1, "paragraph {index} on {grid}: {lines:?} against {expected:?}");
            }
            let (_, lines) = first_baselines(&saved, 11);
            for (index, (ours, hangul)) in lines.iter().zip(&expected).enumerate() {
                assert!((ours - hangul).abs() <= 1, "paragraph {index} on {grid} as saved: {lines:?} against {expected:?}");
            }
        }
    }

    #[test]
    fn centred_and_right_aligned_lines_stand_in_whole_cells() {
        // 12-18: 가나다라 centred, right aligned, left aligned and centred without the grid, then
        // "가 a b 다" centred, on 글자 격자 1200 (35 cells of a 42520 line) and 800 (53), saved by
        // Hangul 2024 (page images at 150 dpi): centred 15 and 22 cells in, right aligned 31 and
        // 45, "가 a b 다" 14 and 22 (half a cell to the left); Hangul records lines of 42000 and
        // 42400 on the grid and 42520 without it.
        for (bytes, pitch, center, right, mixed, width) in [
            (&include_bytes!("../../tests/fixtures/hangul-char-grid-align-1200-hangul.hwpx")[..], 1200.0, 15.0, 31.0, 14.0, 42000),
            (&include_bytes!("../../tests/fixtures/hangul-char-grid-align-800-hangul.hwpx")[..], 800.0, 22.0, 45.0, 22.0, 42400),
        ] {
            let saved = open_document(bytes).unwrap();
            let hangul: Vec<i32> = saved.inner.core.document().sections[0].paragraphs.iter().map(|para| para.line_segs[0].segment_width).collect();
            let mut engine = open_document(bytes).unwrap();
            engine.inner.core.relayout_for_compatible_document();
            let ours: Vec<i32> = engine.inner.core.document().sections[0].paragraphs.iter().map(|para| para.line_segs[0].segment_width).collect();
            assert_eq!(ours, hangul, "line widths on {pitch}");
            assert_eq!((ours[0], ours[3]), (width, 42520));
            // Set again in 편집 용지, the grid lays the section out the same way.
            let mut set = open_document(bytes).unwrap();
            assert_eq!(set.set_section_range_page_grid(0..1, (0, 0)), Ok(true));
            assert_eq!(set.set_section_range_page_grid(0..1, (0, pitch as i16)), Ok(true));
            for document in [&saved, &engine, &set] {
                let layout = document.layout(crate::PageRange(0..1)).unwrap();
                let x: Vec<f64> = layout.pages[0].text.iter().filter(|run| run.text.starts_with('가')).map(|run| run.bounds.x * 7200.0 / 96.0).collect();
                assert!(x.len() >= 5, "{x:?}");
                let cells = |at: f64| (at - x[2]) / pitch;
                assert!((cells(x[0]) - center).abs() < 0.05, "centred on {pitch}: {x:?}");
                assert!((cells(x[1]) - right).abs() < 0.05, "right aligned on {pitch}: {x:?}");
                assert!((cells(x[4]) - mixed).abs() < 0.05, "가 a b 다 on {pitch}: {x:?}");
            }
        }
    }

    #[test]
    fn headers_take_the_grids_as_in_hangul() {
        // 12-18: a header of a 51-character paragraph and a short one (함초롬바탕 10pt, header
        // margin 8000 from 5668) saved by Hangul 2024. A 한글 문서 stands the header lines on
        // the 줄 격자 like the body's (0, 2000, 4000 on 2000, drawn 200 lower; 0, 3000, 6000 on
        // 1500, 700 lower) and breaks them on the 글자 격자 (35 cells of 1200); an MS 워드 호환
        // 문서 (doNotApplyGridInHeaderFooter) takes neither (0, 2708, 5416, 43 characters).
        // Without a 줄 격자 the second paragraph starts after the first one's last line
        // spacing (0, 1600, 3200).
        for (bytes, tops, room, baseline, per_line) in [
            (&include_bytes!("../../tests/fixtures/hangul-header-grid-2000-1200-hangul.hwpx")[..], [0, 2000, 4000], 200, 850, 35),
            (&include_bytes!("../../tests/fixtures/hangul-header-grid-1500-hangul.hwpx")[..], [0, 3000, 6000], 700, 850, 43),
            (&include_bytes!("../../tests/fixtures/hangul-header-grid-2000-1200-word.hwpx")[..], [0, 2708, 5416], 0, 1266, 43),
            (&include_bytes!("../../tests/fixtures/hangul-header-grid-0-1200-hangul.hwpx")[..], [0, 1600, 3200], 0, 850, 35),
        ] {
            let header_lines = |document: &Document| -> Vec<i64> {
                let layout = document.layout(crate::PageRange(0..1)).unwrap();
                let mut lines: Vec<i64> = layout.pages[0].text.iter()
                    .map(|run| (run.baseline_y * 7200.0 / 96.0).round() as i64)
                    .filter(|&y| y < 13668)
                    .collect();
                lines.sort();
                lines.dedup_by(|a, b| (*a - *b).abs() <= 1);
                lines
            };
            let mut document = open_document(bytes).unwrap();
            for typed in [false, true] {
                if typed {
                    document.inner.core.insert_text_in_header_footer_native(0, true, 0, 0, 0, "나").unwrap();
                    let header = document.inner.core.document().sections[0].paragraphs[0].controls.iter().find_map(|control| match control {
                        ::rhwp::model::control::Control::Header(header) => Some(header.paragraphs[0].line_segs.clone()),
                        _ => None,
                    }).unwrap();
                    assert_eq!(header.get(1).map(|seg| seg.text_start), Some(per_line), "header line break after typing");
                }
                let lines = header_lines(&document);
                let expected: Vec<i64> = tops.iter().map(|top| 5668 + top + room + baseline).collect();
                assert_eq!(lines.len(), 3, "{lines:?}");
                for (ours, hangul) in lines.iter().zip(&expected) {
                    assert!((ours - hangul).abs() <= 2, "header lines (typed {typed}): {lines:?} against {expected:?}");
                }
            }
        }
    }

    #[test]
    fn words_centred_and_right_aligned_lines_stand_in_whole_cells() {
        // 12-18: the 가나다라 lines of the alignment fixtures in an MS 워드 호환 문서, saved by
        // Hangul 2024 (page images at 150 dpi): characters of 1170 on 1200 centred 15 cells in
        // and right aligned 31, of 770 on 800 24 and 49; the line records keep 42520.
        for (bytes, pitch, center, right) in [
            (&include_bytes!("../../tests/fixtures/hangul-char-grid-align-1200-word.hwpx")[..], 1200.0, 15.0, 31.0),
            (&include_bytes!("../../tests/fixtures/hangul-char-grid-align-800-word.hwpx")[..], 800.0, 24.0, 49.0),
        ] {
            let saved = open_document(bytes).unwrap();
            let mut engine = open_document(bytes).unwrap();
            engine.inner.core.relayout_for_compatible_document();
            assert_eq!(engine.inner.core.document().sections[0].paragraphs[0].line_segs[0].segment_width, 42520);
            for document in [&saved, &engine] {
                let layout = document.layout(crate::PageRange(0..1)).unwrap();
                let x: Vec<f64> = layout.pages[0].text.iter().filter(|run| run.text.starts_with('가')).map(|run| run.bounds.x * 7200.0 / 96.0).collect();
                assert!(x.len() >= 3, "{x:?}");
                let cells = |at: f64| (at - x[2]) / pitch;
                assert!((cells(x[0]) - center).abs() < 0.05, "centred on {pitch}: {x:?}");
                assert!((cells(x[1]) - right).abs() < 0.05, "right aligned on {pitch}: {x:?}");
            }
        }
    }

    #[test]
    fn words_paragraphs_on_the_line_grid_start_where_hangul_puts_them() {
        // 12-18: the spacing fixture on lineGrid 2000 as an MS 워드 호환 문서 saved by Hangul
        // 2024: a 160 % line advances 3200 on the grid and 2708 off it (paragraphs 3, 6, 7), and
        // the spacing before and after paragraphs is added off the grid (3700, 7450, 10650,
        // 13858, ...). The line stands in the middle of its 3200 ((3200 − 1692) / 2 = 754).
        let bytes = &include_bytes!("../../tests/fixtures/hangul-line-grid-spacing-2000-word.hwpx")[..];
        let saved = open_document(bytes).unwrap();
        let expected: Vec<i64> = saved.inner.core.document().sections[0].paragraphs.iter().enumerate().map(|(index, para)| {
            let seg = &para.line_segs[0];
            let room = if [3, 6, 7].contains(&index) { 0 } else { 754 };
            9920 + i64::from(seg.vertical_pos + seg.baseline_distance) + room
        }).collect();
        assert_eq!(expected.len(), 11);
        let mut engine = open_document(bytes).unwrap();
        engine.inner.core.relayout_for_compatible_document();
        for document in [&saved, &engine] {
            let (_, lines) = first_baselines(document, 11);
            assert_eq!(lines.len(), 11);
            for index in 1..11 {
                assert!(((lines[index] - lines[0]) - (expected[index] - expected[0])).abs() <= 1, "paragraph {index}: {lines:?} against {expected:?}");
            }
        }
    }

    #[test]
    fn pictures_tables_equations_and_text_boxes_overlap_as_in_hangul() {
        // Pages 2..22 of the fixtures (Hangul 2024, 12-19, saved by Hangul from one HWPX as a
        // 한글 문서 and an MS 워드 호환 문서): a red rectangle 8504 square (어울림) and a blue
        // picture, table, equation or text box 4000 right and 2000 below it in the same
        // paragraph, allowing overlap 1/0, 0/1, 0/0 and 1/1 each; then two tables 0/0 and 1/0;
        // a table and a picture anchored in the next paragraph (one line, 1600, lower) 0/0; a
        // picture then a rectangle 0/0. Hangul's page images put the later object right below
        // the earlier one (8504) by the same rule for every kind.
        use ::rhwp::renderer::render_tree::RenderNodeType as T;
        let gaps = |bytes: &[u8]| -> Vec<i64> {
            let document = open_document(bytes).unwrap();
            (1..22).map(|page| {
                let tree = document.inner.core.build_page_render_tree(page).unwrap();
                let mut tops = std::collections::BTreeMap::new();
                let mut stack = vec![&tree.root];
                while let Some(node) = stack.pop() {
                    let key = match &node.node_type {
                        T::Rectangle(n) => n.para_index.zip(n.control_index),
                        T::Image(n) => n.para_index.zip(n.control_index),
                        T::Table(n) => n.para_index.zip(n.control_index),
                        T::Equation(n) => n.para_index.zip(n.control_index),
                        _ => None,
                    };
                    match key {
                        Some(key) => {
                            let top = tops.entry(key).or_insert(i64::MAX);
                            *top = (*top).min((node.bbox.y * 75.0).round() as i64);
                        }
                        None => stack.extend(node.children.iter()),
                    }
                }
                let tops: Vec<i64> = tops.values().copied().collect();
                assert_eq!(tops.len(), 2, "page {page}: {tops:?}");
                tops[1] - tops[0]
            }).collect()
        };
        let (moved, apart) = (8504, 2000);
        let hangul = gaps(include_bytes!("../../tests/fixtures/hangul-compatible-layout-overlap-kinds-hangul.hwpx"));
        let either = [apart, apart, moved, apart];
        let expected: Vec<i64> = either.iter().cycle().take(16).copied().chain([moved, apart, moved, moved, moved]).collect();
        assert_eq!(hangul, expected);
        let word = gaps(include_bytes!("../../tests/fixtures/hangul-compatible-layout-overlap-kinds-word.hwpx"));
        let both = [moved, moved, moved, apart];
        let expected: Vec<i64> = both.iter().cycle().take(16).copied().chain([moved; 5]).collect();
        assert_eq!(word, expected);
    }

    #[test]
    fn objects_that_may_not_overlap_go_below_as_in_hangul() {
        // Pages 9..16 of the overlap fixtures (Hangul 2024, 12-18, saved by Hangul from one HWPX as
        // a 한글 문서 and an MS 워드 호환 문서) each hold a red rectangle 8504 square and a blue one
        // 4000 right and 2000 below it, allowing overlap 1/0, 0/1, 1/1 and 0/0 (어울림), 1/0 and
        // 0/1 (자리 차지), then 1/0 and 0/1 anchored in the next paragraph. Hangul's page images:
        // in a 한글 문서 the blue one stays unless both refuse, in an MS 워드 호환 문서
        // (`overlapBothAllowOverlap`) it goes right below the red unless both allow.
        let gaps = |bytes: &[u8]| -> Vec<i64> {
            let document = open_document(bytes).unwrap();
            (8..16).map(|page| {
                let tree = document.inner.core.build_page_render_tree(page).unwrap();
                let mut tops = Vec::new();
                let mut stack = vec![&tree.root];
                while let Some(node) = stack.pop() {
                    if let ::rhwp::renderer::render_tree::RenderNodeType::Rectangle(rectangle) = &node.node_type {
                        if let (Some(para), Some(control)) = (rectangle.para_index, rectangle.control_index) {
                            tops.push(((para, control), (node.bbox.y * 75.0).round() as i64));
                        }
                    }
                    stack.extend(node.children.iter());
                }
                tops.sort();
                assert_eq!(tops.len(), 2, "page {page}: {tops:?}");
                tops[1].1 - tops[0].1
            }).collect()
        };
        let hangul = gaps(include_bytes!("../../tests/fixtures/hangul-compatible-layout-overlap-hangul.hwpx"));
        assert_eq!(hangul, [2000, 2000, 2000, 8504, 2000, 2000, 1600, 1600]);
        let word = gaps(include_bytes!("../../tests/fixtures/hangul-compatible-layout-overlap-word.hwpx"));
        assert_eq!(word, [8504, 8504, 2000, 8504, 8504, 8504, 8504, 8504]);
    }

    /// The top (HWPUNIT from the page top) of the first drawn line of body paragraph `para` on
    /// page `page`.
    fn first_line_top(document: &Document, page: u32, para: usize) -> Option<i64> {
        use ::rhwp::renderer::render_tree::RenderNodeType;
        let tree = document.inner.core.build_page_render_tree(page).unwrap();
        let mut tops = Vec::new();
        let mut stack = vec![&tree.root];
        while let Some(node) = stack.pop() {
            match &node.node_type {
                RenderNodeType::TextLine(line) if line.para_index == Some(para) => tops.push((node.bbox.y * 75.0).round() as i64),
                RenderNodeType::Table(_) => continue,
                _ => {}
            }
            stack.extend(node.children.iter());
        }
        tops.into_iter().min()
    }

    #[test]
    fn an_object_pushes_the_lines_of_its_own_paragraph_as_in_hangul() {
        // 12-18: pages 1..7 of the overlap fixtures (Hangul 2024 saved one HWPX as a 한글 문서 and
        // an MS 워드 호환 문서; the HWP of the MS Word set less `applyPrevspacingBeneathObject`
        // saved again) hold a 10000 자리 차지 rectangle in an empty paragraph, in a paragraph with
        // spacing before 2000 and text, in a paragraph with text, 3000 below an empty paragraph,
        // and in a paragraph with spacing after 2000, each followed by paragraphs with spacing
        // before 2000. Laid out again, the lines stand where Hangul saved them: a line running
        // into its own paragraph's object goes right below it (in MS Word after the spacing
        // before), and the next paragraph under an object takes its spacing into the object.
        // 12-19: an empty paragraph holding only the object (pages 1 and 6) keeps its line under
        // the object, or above an object placed 3000 lower, where the next paragraph starts at
        // the object's bottom (after its spacing in the MS Word set).
        let cases: [(&[u8], &[(u32, usize, i64)]); 3] = [
            (OVERLAP_HANGUL, &[(1, 3, 15200), (6, 22, 14600), (2, 6, 11600), (2, 7, 13200), (3, 9, 11600), (3, 10, 15200), (7, 25, 11600), (7, 26, 17200)]),
            (OVERLAP_WORD, &[(1, 3, 17416), (6, 22, 17708), (2, 6, 14708), (2, 7, 17416), (3, 9, 12708), (3, 10, 17416), (7, 25, 12708), (7, 26, 19416)]),
            (OVERLAP_WORD_NO_PREV_SPACING, &[(1, 3, 17416), (6, 22, 17708), (2, 6, 12708), (2, 7, 15416), (3, 9, 12708), (3, 10, 17416), (7, 25, 12708), (7, 26, 19416)]),
        ];
        for (index, (bytes, expected)) in cases.iter().enumerate() {
            let mut document = open_document(bytes).unwrap();
            document.inner.core.relayout_for_compatible_document();
            for &(page, para, vpos) in expected.iter() {
                let top = first_line_top(&document, page, para);
                assert!(top.is_some_and(|top| (top - 9920 - vpos).abs() <= 2), "case {index} page {page} paragraph {para}: {top:?} against {}", 9920 + vpos);
            }
        }
    }

    const OVERLAP_HANGUL: &[u8] = include_bytes!("../../tests/fixtures/hangul-compatible-layout-overlap-hangul.hwpx");
    const OVERLAP_WORD: &[u8] = include_bytes!("../../tests/fixtures/hangul-compatible-layout-overlap-word.hwpx");
    const OVERLAP_WORD_NO_PREV_SPACING: &[u8] = include_bytes!("../../tests/fixtures/hangul-compatible-layout-overlap-word-no-prev-spacing.hwp");

    /// (page, top from the body top in HWPUNIT) of the first drawn line of every body paragraph.
    fn paragraph_line_tops(document: &Document) -> std::collections::BTreeMap<usize, (u32, i64)> {
        use ::rhwp::renderer::render_tree::RenderNodeType;
        let mut tops = std::collections::BTreeMap::new();
        for page in 0..document.inner.core.page_count() {
            let tree = document.inner.core.build_page_render_tree(page).unwrap();
            let mut stack = vec![&tree.root];
            while let Some(node) = stack.pop() {
                match &node.node_type {
                    RenderNodeType::TextLine(line) => {
                        if let Some(para) = line.para_index {
                            let top = (page, (node.bbox.y * 75.0).round() as i64 - 9920);
                            let entry = tops.entry(para).or_insert(top);
                            *entry = (*entry).min(top);
                        }
                    }
                    RenderNodeType::Table(_) => continue,
                    _ => {}
                }
                stack.extend(node.children.iter());
            }
        }
        tops
    }

    /// Where Hangul 2024 put the first line of each paragraph of a file it saved, as (page within
    /// its case, line position): every case starts on a new page, and a line position smaller than
    /// the one before starts the next page.
    fn hangul_case_lines(document: &Document) -> Vec<(usize, u32, i64)> {
        let paragraphs = &document.inner.core.document().sections[0].paragraphs;
        let (mut case, mut page, mut before) = (0, 0, i64::MAX);
        paragraphs.iter().map(|para| {
            let vpos = i64::from(para.line_segs[0].vertical_pos);
            if para.column_type == ::rhwp::model::paragraph::ColumnBreakType::Page {
                (case, page) = (case + 1, 0);
            } else if vpos < before {
                page += 1;
            }
            before = vpos;
            (case, page, vpos)
        }).collect()
    }

    /// Where each paragraph holding text in `document` stands against where Hangul saved it in
    /// `saved` (page within its case, and the line position on that page); cases in
    /// `skip` are left out. Returns the differences.
    fn text_lines_against_saved(saved: &Document, document: &Document, skip: &[usize]) -> Vec<String> {
        let hangul = hangul_case_lines(saved);
        let tops = paragraph_line_tops(document);
        let paragraphs = &saved.inner.core.document().sections[0].paragraphs;
        let mut case_start = std::collections::BTreeMap::new();
        for (index, &(case, _, _)) in hangul.iter().enumerate() {
            if let Some(&(page, _)) = tops.get(&index) {
                case_start.entry(case).or_insert(page);
            }
        }
        let mut errors = Vec::new();
        let mut checked = 0;
        for (index, &(case, page, vpos)) in hangul.iter().enumerate() {
            if case == 0 || skip.contains(&case) || !paragraphs[index].text.chars().any(|c| c > '\u{1f}' && c != '\u{fffc}') {
                continue;
            }
            checked += 1;
            let Some(&(drawn_page, top)) = tops.get(&index) else {
                errors.push(format!("paragraph {index} (case {case}) not drawn"));
                continue;
            };
            let drawn_page = drawn_page - case_start[&case];
            if drawn_page != page || (top - vpos).abs() > 2 {
                errors.push(format!("paragraph {index} (case {case}): page {drawn_page} at {top} against page {page} at {vpos}"));
            }
        }
        if checked < 10 {
            errors.push(format!("only {checked} paragraphs"));
        }
        errors
    }

    const EMPTY_OBJECT_HANGUL: &[u8] = include_bytes!("../../tests/fixtures/hangul-compatible-layout-empty-object-hangul.hwpx");
    const EMPTY_OBJECT_WORD: &[u8] = include_bytes!("../../tests/fixtures/hangul-compatible-layout-empty-object-word.hwpx");
    const EMPTY_OBJECT_OVERLAP_HANGUL: &[u8] = include_bytes!("../../tests/fixtures/hangul-compatible-layout-empty-object-overlap-hangul.hwpx");
    const EMPTY_OBJECT_OVERLAP_WORD: &[u8] = include_bytes!("../../tests/fixtures/hangul-compatible-layout-empty-object-overlap-word.hwpx");
    const OBJECT_PAGE_END_HANGUL: &[u8] = include_bytes!("../../tests/fixtures/hangul-compatible-layout-object-page-end-hangul.hwpx");
    const OBJECT_PAGE_END_WORD: &[u8] = include_bytes!("../../tests/fixtures/hangul-compatible-layout-object-page-end-word.hwpx");

    #[test]
    fn empty_paragraphs_holding_only_objects_keep_their_lines_as_in_hangul() {
        // 12-19: Hangul 2024 saved documents of cases (each on its own page) of a line, an empty
        // paragraph holding only a 자리 차지 or 어울림 rectangle (10000 high), picture or table
        // (8504), placed 0, 500, -500 or 3000 below it, with 겹침 허용 on or off, then a paragraph
        // with spacing before 2000, as a 한글 문서 and an MS 워드 호환 문서. A 한글 문서 puts the
        // empty line below an object that may be overlapped (the next paragraph 1600 + 2000 under
        // it) and takes it into the band of one that may not (the next paragraph at the object's
        // bottom, its spacing taken up); above an object placed lower the next paragraph also
        // starts at the object's bottom. An MS 워드 호환 문서 always puts the line below the object.
        // Laid out again, the text stands where Hangul saved it. 12-19 (-zzzzzt): tables in empty
        // paragraphs stand in the way of the line like pictures, and a negative offset raises the
        // object under `extendVertLimitToPageMargins` (MS Word). Not followed yet: 어울림 tables.
        for (name, bytes, skip) in [
            ("hangul", EMPTY_OBJECT_HANGUL, &[11, 12][..]),
            ("word", EMPTY_OBJECT_WORD, &[11, 12][..]),
            ("overlap hangul", EMPTY_OBJECT_OVERLAP_HANGUL, &[][..]),
            ("overlap word", EMPTY_OBJECT_OVERLAP_WORD, &[][..]),
        ] {
            let saved = open_document(bytes).unwrap();
            let mut relaid = open_document(bytes).unwrap();
            relaid.inner.core.relayout_for_compatible_document();
            let errors = text_lines_against_saved(&saved, &relaid, skip);
            assert!(errors.is_empty(), "{name}: {errors:#?}");
        }
    }

    #[test]
    fn a_negative_offset_raises_the_object_only_under_the_page_margin_switch() {
        // 12-19 (-zzzzzt): Hangul 2024 opened the MS Word case of an empty paragraph holding a
        // 10000 rectangle (or 8504 picture) at -500 in HWP files that carry the MS Word set less
        // one switch: only without `extendVertLimitToPageMargins` the offset counts as 0 (the
        // empty line 12708 under a top at 2708 instead of 12208, the next paragraph 17416 instead
        // of 16916); the target 한글 문서 with the MS Word set also counts it as 0. Laid out again,
        // the lines follow.
        let next_lines = |vert_limit: bool| {
            let mut document = open_document(EMPTY_OBJECT_OVERLAP_WORD).unwrap();
            let mut layout = CompatibleDocument::of_target(2).layout;
            if !vert_limit {
                layout[3] &= !(1 << 5);
            }
            document.inner.atomic_edit(|core| {
                CompatibleDocument { target: 2, layout }.write_records(&mut core.document_mut().doc_info.extra_records);
                core.relayout_for_compatible_document();
                Ok(())
            }).unwrap();
            let tops = paragraph_line_tops(&document);
            [27, 31].map(|para| tops[&para].1)
        };
        assert_eq!(next_lines(true), [16916, 15420]);
        assert_eq!(next_lines(false), [17416, 15920]);
    }

    #[test]
    fn empty_lines_taken_into_an_object_have_no_width_as_in_hangul() {
        // The same documents laid out again: the empty paragraphs of a 한글 문서 holding a picture or
        // rectangle 자리 차지 that may not be overlapped and stands in the way of the line get a line
        // of no width, as Hangul saves them; the others keep the column's width.
        for (bytes, empty) in [
            (EMPTY_OBJECT_HANGUL, &[(2, true), (6, true), (18, false), (22, true), (34, false)][..]),
            (EMPTY_OBJECT_OVERLAP_HANGUL, &[(2, false), (6, true), (14, true), (18, false), (26, true), (30, false), (10, true), (22, false)][..]),
            (EMPTY_OBJECT_WORD, &[(2, true), (6, true), (18, true), (22, true), (34, true)][..]),
        ] {
            let saved = open_document(bytes).unwrap();
            let mut relaid = open_document(bytes).unwrap();
            relaid.inner.core.relayout_for_compatible_document();
            for &(index, wide) in empty {
                let hangul = saved.inner.core.document().sections[0].paragraphs[index].line_segs[0].segment_width;
                let ours = relaid.inner.core.document().sections[0].paragraphs[index].line_segs[0].segment_width;
                assert_eq!((hangul > 0, ours > 0), (wide, wide), "paragraph {index}: {ours} against {hangul}");
            }
        }
    }

    #[test]
    fn typing_before_an_empty_object_paragraph_saves_its_lines_as_hangul() {
        // The same documents: typing into the line before each empty paragraph joins the
        // paragraphs after it to the flow again; their saved line positions are Hangul's (the
        // empty line under the object, kept above it or taken into its band, and the next
        // paragraph after it or at the object's bottom).
        // Tables stay out: their line and the paragraph after them are counted on the table's own path
        // (tables over pages and columns stand on it).
        for (bytes, skip) in [
            (EMPTY_OBJECT_HANGUL, &[9, 10, 11, 12][..]),
            (EMPTY_OBJECT_WORD, &[9, 10, 11, 12][..]),
            (EMPTY_OBJECT_OVERLAP_HANGUL, &[3, 6][..]),
            (EMPTY_OBJECT_OVERLAP_WORD, &[3, 6][..]),
        ] {
            let saved = open_document(bytes).unwrap();
            let hangul = hangul_case_lines(&saved);
            let mut typed = open_document(bytes).unwrap();
            let count = hangul.len();
            for index in 1..count - 1 {
                if typed.inner.core.document().sections[0].paragraphs[index + 1].controls.is_empty() || skip.contains(&hangul[index].0) {
                    continue;
                }
                typed.inner.core.insert_text_native(0, index, 0, "가").unwrap();
            }
            let paragraphs = &typed.inner.core.document().sections[0].paragraphs;
            for (index, &(case, _, vpos)) in hangul.iter().enumerate() {
                if case == 0 || skip.contains(&case) {
                    continue;
                }
                assert_eq!(i64::from(paragraphs[index].line_segs[0].vertical_pos), vpos, "paragraph {index} (case {case})");
            }
        }
    }

    #[test]
    fn paragraphs_pushed_below_their_objects_break_pages_as_in_hangul() {
        // 12-19: Hangul 2024 saved cases of 31..35 (한글 문서) or 17..20 (MS 워드 호환 문서) lines,
        // then a paragraph with spacing before 2000 and text holding a 10000 자리 차지 rectangle
        // that pushes its line (A), an empty paragraph holding it (E) or an empty paragraph holding
        // an 8504 picture that may not be overlapped (Q), then a paragraph with spacing before 2000
        // and one more line. Laid out again, every line stands on Hangul's page at Hangul's place
        // (-zzzzzt: also on the next page, where a paragraph the flow moved there keeps its
        // spacing before, 2000; and the last lines of Q34 and Q35, 64504 + 1000 of a 65762 body,
        // stay on the page without the 4 px safety). Not followed yet: an object that does not fit
        // at the page end goes to the next page alone in Hangul (the line stays; A35, E35, and
        // A20/E20 of the MS Word set where the paragraph goes along).
        for (name, bytes, skip) in [
            ("hangul", OBJECT_PAGE_END_HANGUL, &[5, 10][..]),
            ("word", OBJECT_PAGE_END_WORD, &[4, 8][..]),
        ] {
            let saved = open_document(bytes).unwrap();
            let mut relaid = open_document(bytes).unwrap();
            relaid.inner.core.relayout_for_compatible_document();
            let errors = text_lines_against_saved(&saved, &relaid, skip);
            assert!(errors.is_empty(), "{name}: {errors:#?}");
        }
    }

    #[test]
    fn typing_in_a_paragraph_keeps_its_lines_below_its_own_object() {
        // The same pages: typing into the anchor paragraph with spacing before 2000 (6) and the
        // one without (9) joins them to the flow again; their saved lines stand below their
        // rectangles where Hangul 2024 saved them, and the next paragraph follows.
        for (bytes, expected) in [
            (OVERLAP_HANGUL, [11600, 13200, 11600, 15200]),
            (OVERLAP_WORD, [14708, 17416, 12708, 17416]),
            (OVERLAP_WORD_NO_PREV_SPACING, [12708, 15416, 12708, 17416]),
        ] {
            let mut document = open_document(bytes).unwrap();
            document.inner.core.insert_text_native(0, 6, 0, "가").unwrap();
            document.inner.core.insert_text_native(0, 9, 0, "가").unwrap();
            let paragraphs = &document.inner.core.document().sections[0].paragraphs;
            let ours: Vec<i32> = [6, 7, 9, 10].iter().map(|&index| paragraphs[index].line_segs[0].vertical_pos).collect();
            assert_eq!(ours, expected);
        }
    }

    #[test]
    fn the_text_of_a_table_s_own_paragraph_stands_below_the_table() {
        // 12-18: a 2×2 table of 10000 (outer margins 283) anchored in a text paragraph at the end
        // of a full page moves to the next page (H2: 개체와 조판 부호를 같은 쪽에, and the MS Word set
        // less `doNotHoldAnchorOfTable`); Hangul 2024 puts the anchor line at 10566 under it and
        // the next paragraph 1600 later. Laid out again, the engine does the same.
        let mut document = open_document(OVERLAP_HANGUL).unwrap();
        document.inner.core.relayout_for_compatible_document();
        assert_eq!(first_line_top(&document, 19, 118), Some(9920 + 10566));
        assert_eq!(first_line_top(&document, 19, 119), Some(9920 + 12166));
    }

    /// Where body paragraph `para` is drawn: (page, top in HWPUNIT from the page top) of its
    /// first text line on each page, and of its tables.
    fn text_and_table_pages(document: &Document, para: usize) -> (Vec<(u32, i64)>, Vec<(u32, i64)>) {
        use ::rhwp::renderer::render_tree::RenderNodeType;
        let (mut text, mut tables) = (Vec::new(), Vec::new());
        for page in 0..document.inner.core.page_count() {
            let tree = document.inner.core.build_page_render_tree(page).unwrap();
            let mut lines = Vec::new();
            let mut stack = vec![&tree.root];
            while let Some(node) = stack.pop() {
                let top = (node.bbox.y * 75.0).round() as i64;
                match &node.node_type {
                    RenderNodeType::TextLine(line) if line.para_index == Some(para) => lines.push(top),
                    RenderNodeType::Table(table) => {
                        if table.para_index == Some(para) {
                            tables.push((page, top));
                        }
                        continue;
                    }
                    _ => {}
                }
                stack.extend(node.children.iter());
            }
            if let Some(top) = lines.into_iter().min() {
                text.push((page, top));
            }
        }
        (text, tables)
    }

    fn near(found: &[(u32, i64)], page: u32, top: i64) -> bool {
        found.len() == 1 && found[0].0 == page && (found[0].1 - top).abs() <= 3
    }

    #[test]
    fn a_page_end_table_not_kept_with_its_anchor_moves_alone_in_a_hangul_document() {
        // 12-18 (Hangul 2024 page images and line records of the overlap fixture saved as a 한글
        // 문서): a 2×2 자리 차지 table of 10000 (outer margins 283) anchored in the text paragraph
        // after 34 lines does not fit. Not kept with its anchor (H1 81, H4 192 placed 1000 below
        // its anchor) and not to be split, it goes alone to the top of the next page (offset
        // dropped) and the anchor line and the next paragraph stay at 56000 and 57600; the next
        // paragraph's page break opens yet another page. Kept with its anchor (H2 118), the anchor
        // line goes with it, 10566 below the top. A splittable table (H6 266, 12-19) goes whole
        // with its anchor line too, as Hangul 2024 does.
        let mut document = open_document(OVERLAP_HANGUL).unwrap();
        document.inner.core.relayout_for_compatible_document();
        for (para, page) in [(81usize, 16u32), (192, 22)] {
            let (text, tables) = text_and_table_pages(&document, para);
            assert!(near(&text, page, 9920 + 56000), "paragraph {para}: text {text:?}");
            assert!(near(&tables, page + 1, 9920 + 283), "paragraph {para}: table {tables:?}");
            let (next, _) = text_and_table_pages(&document, para + 1);
            assert!(near(&next, page, 9920 + 57600), "paragraph {}: {next:?}", para + 1);
            let (start, _) = text_and_table_pages(&document, para + 2);
            assert!(near(&start, page + 2, 9920), "paragraph {}: {start:?}", para + 2);
        }
        for (para, page) in [(118usize, 19u32), (266, 27)] {
            let (text, tables) = text_and_table_pages(&document, para);
            assert!(near(&text, page, 9920 + 10566), "paragraph {para}: text {text:?}");
            assert!(near(&tables, page, 9920 + 283), "paragraph {para}: table {tables:?}");
            let (next, _) = text_and_table_pages(&document, para + 1);
            assert!(near(&next, page, 9920 + 12166), "paragraph {}: {next:?}", para + 1);
        }
    }

    const TABLE_ANCHOR_WORD: &[u8] = include_bytes!("../../tests/fixtures/hangul-compatible-layout-table-anchor-word.hwpx");
    const TABLE_ANCHOR_WORD_HELD: &[u8] = include_bytes!("../../tests/fixtures/hangul-compatible-layout-table-anchor-word-held.hwp");

    #[test]
    fn a_page_end_table_stays_and_its_anchor_line_moves_under_do_not_hold_anchor_of_table() {
        // 12-18: an MS 워드 호환 문서 (Hangul 2024 saved it; lines of 2708, body 9920..75682)
        // with a 10000 자리 차지 table anchored in the paragraph after 20 lines (H1 22, kept with
        // its anchor H2 45, 1000 below it H4 91). With `doNotHoldAnchorOfTable` the table stays at
        // 56868 (+ offset + 283) running into the bottom margin and the anchor line goes to the
        // top of the next page, the next paragraph 2708 below it. The same HWP less the switch
        // moves the table to the next page and its anchor line below it (10566; 11566 for the table
        // placed 1000 below its anchor, which before 12-19 the engine drew on both pages).
        let mut word = open_document(TABLE_ANCHOR_WORD).unwrap();
        word.inner.core.relayout_for_compatible_document();
        let mut held = open_document(TABLE_ANCHOR_WORD_HELD).unwrap();
        held.inner.core.relayout_for_compatible_document();
        for (para, offset) in [(22usize, 0i64), (45, 0), (91, 1000)] {
            let (text, tables) = text_and_table_pages(&word, para);
            assert_eq!(tables.len(), 1, "paragraph {para}: table {tables:?}");
            let page = tables[0].0;
            assert!(near(&tables, page, 9920 + 56868 + offset + 283), "paragraph {para}: table {tables:?}");
            assert!(near(&text, page + 1, 9920), "paragraph {para}: text {text:?}");
            let (next, _) = text_and_table_pages(&word, para + 1);
            assert!(near(&next, page + 1, 9920 + 2708), "paragraph {}: {next:?}", para + 1);
            let (text, tables) = text_and_table_pages(&held, para);
            assert_eq!(tables.len(), 1, "held paragraph {para}: table {tables:?}");
            let page = tables[0].0;
            assert!(near(&tables, page, 9920 + offset + 283), "held paragraph {para}: table {tables:?}");
            assert!(near(&text, page, 9920 + 10566 + offset), "held paragraph {para}: text {text:?}");
            let (next, _) = text_and_table_pages(&held, para + 1);
            assert!(near(&next, page, 9920 + 13274 + offset), "held paragraph {}: {next:?}", para + 1);
        }
    }


    #[test]
    fn the_word_sets_keep_the_lines_before_a_multi_line_anchor_s_last_line() {
        // 12-19 (Hangul 2024's PDF of the same two documents): the three-line paragraph H8 182
        // after 20 lines holds a 10000 자리 차지 table. Hangul takes its last line as the anchor
        // line: the first two lines stay at 54160 and 56868. With `doNotHoldAnchorOfTable` the
        // table stands where the last line would (59576 + 283, into the bottom margin) and the
        // last line goes to the top of the next page; less the switch the table goes to the top
        // of the next page with the last line below it (10566). Before, the engine drew the whole
        // paragraph below the table, past the body bottom.
        let mut word = open_document(TABLE_ANCHOR_WORD).unwrap();
        word.inner.core.relayout_for_compatible_document();
        let mut held = open_document(TABLE_ANCHOR_WORD_HELD).unwrap();
        held.inner.core.relayout_for_compatible_document();
        let (text, tables) = text_and_table_pages(&word, 182);
        assert_eq!(tables.len(), 1, "table {tables:?}");
        let page = tables[0].0;
        assert!(near(&tables, page, 9920 + 59576 + 283), "table {tables:?}");
        assert!(text.len() == 2 && near(&text[..1], page, 9920 + 54160) && near(&text[1..], page + 1, 9920), "text {text:?}");
        let (next, _) = text_and_table_pages(&word, 183);
        assert!(near(&next, page + 1, 9920 + 2708), "next {next:?}");
        let (text, tables) = text_and_table_pages(&held, 182);
        assert_eq!(tables.len(), 1, "held table {tables:?}");
        let page = tables[0].0;
        assert!(near(&tables, page, 9920 + 283), "held table {tables:?}");
        assert!(text.len() == 2 && near(&text[..1], page - 1, 9920 + 54160) && near(&text[1..], page, 9920 + 10566), "held text {text:?}");
        let (next, _) = text_and_table_pages(&held, 183);
        assert!(near(&next, page, 9920 + 13274), "held next {next:?}");
    }

    #[test]
    fn typing_in_an_hwp_table_anchor_keeps_its_line_below_the_table() {
        // An HWP file edited in this session: typing into the anchor paragraph of a 자리 차지 table
        // lays it out again; its line stands under the table (12-18) and is drawn, where before
        // the edit session drew no line at all.
        let mut held = open_document(TABLE_ANCHOR_WORD_HELD).unwrap();
        held.inner.core.relayout_for_compatible_document();
        held.inner.core.insert_text_native(0, 22, 0, "가").unwrap();
        let (text, tables) = text_and_table_pages(&held, 22);
        assert_eq!(tables.len(), 1, "table {tables:?}");
        let (page, top) = tables[0];
        assert!(near(&text, page, top - 283 + 10566), "text {text:?} under {tables:?}");
    }

    #[test]
    fn a_paragraph_off_the_grid_gaining_a_line_moves_the_next_one_at_once() {
        // 12-18: paragraph 7 of the spacing fixtures is off the grid and paragraph 8 on it (500
        // before). Typing a second line into 7 moves 8 to the next grid line at once, as Hangul
        // 2024 does and as laying the section out again does.
        for bytes in [
            &include_bytes!("../../tests/fixtures/hangul-line-grid-spacing-2000-hangul.hwpx")[..],
            &include_bytes!("../../tests/fixtures/hangul-line-grid-spacing-1500-hangul.hwpx")[..],
        ] {
            let text = "가".repeat(50);
            let mut typed = open_document(bytes).unwrap();
            typed.inner.core.relayout_for_compatible_document();
            let before = first_baselines(&typed, 12).1;
            typed.inner.core.insert_text_native(0, 7, 0, &text).unwrap();
            assert_eq!(typed.inner.core.document().sections[0].paragraphs[7].line_segs.len(), 2);
            let mut relaid = open_document(bytes).unwrap();
            relaid.inner.core.insert_text_native(0, 7, 0, &text).unwrap();
            relaid.inner.core.relayout_for_compatible_document();
            let (typed_lines, relaid_lines) = (first_baselines(&typed, 12).1, first_baselines(&relaid, 12).1);
            assert_eq!(typed_lines.len(), 12);
            assert_ne!(typed_lines[9], before[8] + 1600, "paragraph 8 moved only by the new line");
            for index in 1..12 {
                assert!((typed_lines[index] - typed_lines[0] - (relaid_lines[index] - relaid_lines[0])).abs() <= 1, "line {index}: {typed_lines:?} against {relaid_lines:?}");
            }
        }
    }

    const GRID_NOTES_2000: &[u8] = include_bytes!("../../tests/fixtures/hangul-grid-header-notes-2000-hangul.hwpx");
    const GRID_NOTES_1500: &[u8] = include_bytes!("../../tests/fixtures/hangul-grid-header-notes-1500-hangul.hwpx");

    /// The distinct baselines (HWPUNIT) on page `page` of the runs from the first one whose text
    /// starts with `first` on, or all of them before `below`.
    fn page_baselines(document: &Document, page: usize, first: Option<&str>, below: i64) -> Vec<i64> {
        let layout = document.layout(crate::PageRange(page as u32..page as u32 + 1)).unwrap();
        let runs: Vec<(i64, &str)> = layout.pages[0].text.iter()
            .map(|run| ((run.baseline_y * 7200.0 / 96.0).round() as i64, run.text.as_str()))
            .collect();
        let from = first.map_or(i64::MIN, |first| {
            runs.iter().filter(|(_, text)| text.starts_with(first)).map(|(y, _)| *y).min().unwrap_or_else(|| panic!("no run {first}: {runs:?}"))
        });
        let mut lines: Vec<i64> = runs.iter().map(|(y, _)| *y).filter(|y| *y >= from - 2 && *y < below).collect();
        lines.sort();
        lines.dedup_by(|a, b| (*a - *b).abs() <= 2);
        lines
    }

    #[test]
    fn headers_with_spacing_and_paragraphs_off_the_grid_stand_as_in_hangul() {
        // 12-18: a header of seven paragraphs (two lines; 500 before and 350 after; two lines off
        // the grid; 200 before; plain; off the grid with 500 before; plain) under top margin 2000,
        // saved by Hangul 2024. Its line records and page images put the lines like the body's:
        // on 2000 at 0, 2000, 6000, 10000, 11600, 16000, 18000, 20500, 24000, the lines on the
        // grid drawn 200 lower; on 1500 at 0, 3000, 7500, 12000, 13600, 18000, 21000, 24500,
        // 27000, 700 lower.
        for (bytes, tops, room) in [
            (GRID_NOTES_2000, [0, 2000, 6000, 10000, 11600, 16000, 18000, 20500, 24000], 200),
            (GRID_NOTES_1500, [0, 3000, 7500, 12000, 13600, 18000, 21000, 24500, 27000], 700),
        ] {
            let off_grid = [3, 4, 7];
            let expected: Vec<i64> = tops.iter().enumerate()
                .map(|(line, top)| 2000 + top + if off_grid.contains(&line) { 0 } else { room } + 850)
                .collect();
            let document = open_document(bytes).unwrap();
            // The header overflows its 16000 into the body, as in Hangul; the body paragraphs are
            // two characters (가영, 가일 …) with their note numbers.
            let layout = document.layout(crate::PageRange(0..1)).unwrap();
            let mut lines: Vec<i64> = layout.pages[0].text.iter()
                .filter(|run| run.text.chars().count() > 2 || ["머리", "격자", "끔"].iter().any(|start| run.text.starts_with(start)))
                .map(|run| (run.baseline_y * 7200.0 / 96.0).round() as i64)
                .filter(|y| *y < 31000)
                .collect();
            lines.sort();
            lines.dedup_by(|a, b| (*a - *b).abs() <= 2);
            // Hangul draws the header past its 16000 into the body, and so does the engine on
            // the grid (12-18 -zzzzp; before, it stopped after the sixth line, top 16000).
            assert_eq!(lines.len(), 9, "{lines:?}");
            for (ours, hangul) in lines.iter().zip(&expected) {
                assert!((ours - hangul).abs() <= 2, "header lines: {lines:?} against {expected:?}");
            }
        }
    }

    #[test]
    fn footnotes_stand_on_the_line_grid_as_in_hangul() {
        // 12-18: a footnote of five paragraphs (plain; 500 before and 350 after, two lines; two
        // lines off the grid; 200 before; plain) and a second footnote of one line, saved by
        // Hangul 2024 (page images at 150 dpi). The note lays its paragraphs out like the body
        // from its own top: on 2000 at 0, 4000, 6000, 10000, 11600, 16000, 18000, the lines on
        // the grid 200 lower; the note ends one pitch under its last line (20000), and the next
        // note stands the space between notes (283) under that. On 1500 at 0, 4500, 7500, 12000,
        // 13600, 18000, 21000, 700 lower, the next note at 22500 + 283.
        for (bytes, tops, room, end) in [
            (GRID_NOTES_2000, [0, 4000, 6000, 10000, 11600, 16000, 18000], 200, 20000),
            (GRID_NOTES_1500, [0, 4500, 7500, 12000, 13600, 18000, 21000], 700, 22500),
        ] {
            let off_grid = [3, 4];
            let mut expected: Vec<i64> = tops.iter().enumerate()
                .map(|(line, top)| top + if off_grid.contains(&line) { 0 } else { room })
                .collect();
            expected.push(end + 283 + room);
            let document = open_document(bytes).unwrap();
            let lines = page_baselines(&document, 0, Some("주 보통"), i64::MAX);
            assert_eq!(lines.len(), expected.len(), "{lines:?}");
            for (ours, hangul) in lines.iter().zip(&expected) {
                assert!(((ours - lines[0]) - (hangul - expected[0])).abs() <= 2, "footnote lines: {lines:?} against {expected:?}");
            }
            // The footnotes end above the bottom margin (84188 − 4252), as Hangul draws them.
            assert!(*lines.last().unwrap() <= 84188 - 4252, "{lines:?}");
        }
    }

    #[test]
    fn endnotes_stand_on_the_line_grid_as_in_hangul() {
        // 12-18: the same five paragraphs as an endnote and a second endnote of one line, no
        // space between notes, at the end of the document (page 2), saved by Hangul 2024: on
        // 2000 at 0, 4000, 6000, 10000, 11600, 16000, 18000 and 20000, the lines on the grid 200
        // lower; on 1500 at 0, 4500, 7500, 12000, 13600, 18000, 21000 and 22500, 700 lower.
        for (bytes, tops, room) in [
            (GRID_NOTES_2000, [0, 4000, 6000, 10000, 11600, 16000, 18000, 20000], 200),
            (GRID_NOTES_1500, [0, 4500, 7500, 12000, 13600, 18000, 21000, 22500], 700),
        ] {
            let off_grid = [3, 4];
            let expected: Vec<i64> = tops.iter().enumerate()
                .map(|(line, top)| top + if off_grid.contains(&line) { 0 } else { room })
                .collect();
            let document = open_document(bytes).unwrap();
            let lines = page_baselines(&document, 1, Some("주 보통"), i64::MAX);
            assert_eq!(lines.len(), expected.len(), "{lines:?}");
            for (ours, hangul) in lines.iter().zip(&expected) {
                assert!(((ours - lines[0]) - (hangul - expected[0])).abs() <= 2, "endnote lines: {lines:?} against {expected:?}");
            }
        }
    }

    #[test]
    fn grid_documents_saved_and_read_again_stand_on_the_grid() {
        // A document read from HWPX keeps no records for the lines the engine laid out (Hangul
        // lays them out again, #1380). Read again, those lines are laid out on the 줄 격자 as an
        // edit lays them, so the lines stand where they stood before saving (before, the
        // paragraphs started off the grid: 10770, 13070 … for 10970, 14970 …).
        let mut problems = Vec::new();
        for (source, bytes) in [
            ("2000", &include_bytes!("../../tests/fixtures/hangul-line-grid-spacing-2000-hangul.hwpx")[..]),
            ("1500", &include_bytes!("../../tests/fixtures/hangul-line-grid-spacing-1500-hangul.hwpx")[..]),
        ] {
            let mut engine = open_document(bytes).unwrap();
            engine.inner.core.relayout_for_compatible_document();
            let (_, relaid) = first_baselines(&engine, 11);
            for (format, saved) in [
                ("hwp", engine.inner.core.export_hwp_with_adapter().unwrap()),
                ("hwpx", engine.inner.core.export_hwpx_native().unwrap()),
            ] {
                let reopened = open_document(&saved).unwrap();
                let (_, lines) = first_baselines(&reopened, 11);
                if lines.len() < 11 || (1..11).any(|index| ((lines[index] - lines[1]) - (relaid[index] - relaid[1])).abs() > 1) {
                    problems.push(format!("{source} → {format} lines: {lines:?} against {relaid:?}"));
                }
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    /// The baselines (HWPUNIT) on page `page` of the runs whose text starts with one of `starts`.
    fn baselines_of(document: &Document, page: u32, starts: &[&str]) -> Vec<i64> {
        let layout = document.layout(crate::PageRange(page..page + 1)).unwrap();
        let mut lines: Vec<i64> = layout.pages[0].text.iter()
            .filter(|run| starts.iter().any(|start| run.text.starts_with(start)))
            .map(|run| (run.baseline_y * 7200.0 / 96.0).round() as i64)
            .collect();
        lines.sort();
        lines.dedup_by(|a, b| (*a - *b).abs() <= 2);
        lines
    }

    #[test]
    fn headers_with_tables_stand_on_the_line_grid_as_in_hangul() {
        // 12-18 -zzzzp: a header (top margin 2000) of a line, a 20000 × 3000 table with 283 outer
        // margins anchored on an empty line, a line, a line with 500 before and 350 after and a
        // line, on 2000, saved by Hangul 2024 (page images at 150 dpi). A table above and below
        // the text: lines at 0, the table at 2000 + 283, the next lines at 6000, 10000, 14000. A
        // 글자처럼 취급 table: its line 3566 + 600 at 2000 stands 917 lower, the next lines at
        // 8000, 12000, 16000. The lines on the grid are drawn 200 lower; the cell's line stands
        // under the table's top, its inner margin 141 and its own 200.
        for (bytes, tops, cell) in [
            (&include_bytes!("../../tests/fixtures/hangul-grid-header-table-2000-hangul.hwpx")[..], [0, 6000, 10000, 14000], 2000 + 283 + 141 + 200),
            (&include_bytes!("../../tests/fixtures/hangul-grid-header-tac-table-2000-hangul.hwpx")[..], [0, 8000, 12000, 16000], 2000 + 917 + 283 + 141 + 200),
        ] {
            let document = open_document(bytes).unwrap();
            let expected: Vec<i64> = tops.iter().map(|top| 2000 + top + 200 + 850).collect();
            let lines = baselines_of(&document, 0, &["머리"]);
            assert_eq!(lines.len(), expected.len(), "{lines:?}");
            for (ours, hangul) in lines.iter().zip(&expected) {
                assert!((ours - hangul).abs() <= 2, "header lines: {lines:?} against {expected:?}");
            }
            // The cell's line, measured on the page image (one pixel is 48).
            let cell_line = baselines_of(&document, 0, &["칸"]);
            assert_eq!(cell_line.len(), 1, "{cell_line:?}");
            assert!((cell_line[0] - (2000 + cell + 850)).abs() <= 100, "cell line {cell_line:?} against {}", 2000 + cell + 850);
        }
    }

    #[test]
    fn notes_of_an_ms_word_document_stand_on_the_line_grid_as_in_hangul() {
        // 12-18: the five-paragraph footnote and endnote of the grid notes fixture as an MS 워드
        // 호환 문서 on 2000, saved by Hangul 2024 (page images at 150 dpi): the lines at 0 / 3700,
        // 6900 / 10450, 13158 (off the grid) / 16066 / 19266, a line on the grid advancing 160 %
        // of the pitch (3200) and drawn (3200 − 1692) / 2 = 754 lower, the paragraph spacing off
        // the grid. The note ends a whole advance under its last line, the next note the space
        // between notes (283 for footnotes, 0 for endnotes) under that (page image: 22656 ± 48).
        let document = open_document(include_bytes!("../../tests/fixtures/hangul-grid-header-notes-2000-word.hwpx")).unwrap();
        for (page, between) in [(0usize, 283), (1, 0)] {
            let tops = [0, 3700, 6900, 10450, 13158, 16066, 19266, 19266 + 3200 + between];
            let off_grid = [3, 4];
            let expected: Vec<i64> = tops.iter().enumerate()
                .map(|(line, top)| top + if off_grid.contains(&line) { 0 } else { 754 })
                .collect();
            let lines = page_baselines(&document, page, Some("주 보통"), i64::MAX);
            assert_eq!(lines.len(), expected.len(), "page {page}: {lines:?}");
            for (ours, hangul) in lines.iter().zip(&expected) {
                assert!(((ours - lines[0]) - (hangul - expected[0])).abs() <= 2, "page {page} note lines: {lines:?} against {expected:?}");
            }
        }
    }

    #[test]
    fn a_footnote_split_over_pages_stands_on_the_grid_on_each() {
        // 12-18: a footnote of 44 one-line paragraphs (every fourth from the second with 500
        // before and 350 after) on 2000, saved by Hangul 2024 over four pages: its lines restart
        // at 0 on each page — lines 1..16 on the first, 17..34 on the second — and stand on the
        // grid from there (the spaced ones 4000 after the line before and before the next).
        let document = open_document(include_bytes!("../../tests/fixtures/hangul-grid-footnote-split-2000-hangul.hwpx")).unwrap();
        let first = [0, 4000, 8000, 10000, 12000, 16000, 20000, 22000, 24000, 28000, 32000, 34000, 36000, 40000, 44000, 46000];
        let second = [0, 4000, 8000, 10000, 12000, 16000, 20000, 22000, 24000, 28000, 32000, 34000, 36000, 40000, 44000, 46000, 48000, 52000];
        for (page, tops) in [(0usize, &first[..]), (1, &second[..])] {
            let mut lines = baselines_of(&document, page as u32, &["주 줄"]);
            lines.truncate(tops.len());
            assert_eq!(lines.len(), tops.len(), "page {page}: {lines:?}");
            for (ours, hangul) in lines.iter().zip(tops) {
                assert!(((ours - lines[0]) - (hangul - tops[0])).abs() <= 2, "page {page} footnote lines: {lines:?} against {tops:?}");
            }
        }
        // The first two pages hold lines 1..16 and 17..34 only, the rest goes on to the next.
        assert_eq!(baselines_of(&document, 0, &["주 줄"]).len(), 16);
        assert_eq!(baselines_of(&document, 1, &["주 줄"]).len(), 18);
        let third = [0, 2000, 4000, 8000, 12000, 14000, 16000, 20000, 24000, 26000];
        let lines = (2..document.inner.core.page_count() as usize)
            .find(|page| !baselines_of(&document, *page as u32, &["주 줄"]).is_empty())
            .map(|page| baselines_of(&document, page as u32, &["주 줄"]))
            .unwrap_or_default();
        assert_eq!(lines.len(), third.len(), "{lines:?}");
        for (ours, hangul) in lines.iter().zip(&third) {
            assert!(((ours - lines[0]) - hangul).abs() <= 2, "third part: {lines:?} against {third:?}");
        }
    }

    #[test]
    fn page_breaks_count_the_notes_as_tall_as_on_the_grid() {
        // 12-18: the footnotes of the grid notes fixtures stand on the grid down to 20000 (22500 on
        // 1500) and the second one under that, where their lines as recorded add up to 7000. Page
        // breaks count them as tall as they stand: with nine more lines in the paragraph 가팔, laid
        // out again, no body line on the first page reaches the footnotes (before, the body ran
        // on into them).
        for bytes in [GRID_NOTES_2000, GRID_NOTES_1500] {
            let mut document = open_document(bytes).unwrap();
            let index = document.inner.core.document().sections[0].paragraphs.iter()
                .position(|para| para.text.starts_with("가팔"))
                .unwrap();
            document.inner.core.insert_text_native(0, index, 0, &"가".repeat(400)).unwrap();
            document.inner.core.relayout_for_compatible_document();
            let notes = baselines_of(&document, 0, &["주 보통"]);
            assert_eq!(notes.len(), 1, "{notes:?}");
            let body = baselines_of(&document, 0, &["가가가"]);
            assert!(!body.is_empty() || !baselines_of(&document, 1, &["가가가"]).is_empty());
            assert!(body.iter().all(|line| *line < notes[0] - 1500), "body {body:?} against the notes at {notes:?}");
        }
    }

    #[test]
    fn a_paragraph_joining_or_leaving_the_grid_moves_the_next_one_at_once() {
        // Paragraph 7 of the spacing fixture is off the grid, 8 on it (500 before); 4 on it (200
        // before), 5 on it. Joining or leaving the grid in 문단 모양 lays the next paragraph on
        // the grid out again at once, as laying the section out again does (Hangul 2024 moves it
        // at once).
        let bytes = include_bytes!("../../tests/fixtures/hangul-line-grid-spacing-2000-hangul.hwpx");
        for (index, grid) in [(7usize, true), (4, false)] {
            let target = BodyParagraph { section: 0, paragraph: index };
            let mut changed = open_document(bytes).unwrap();
            changed.inner.core.relayout_for_compatible_document();
            let (_, before) = first_baselines(&changed, 11);
            let breaking = changed.body_paragraph_breaking(target).unwrap();
            assert_eq!(breaking.grid, !grid);
            assert_eq!(changed.set_body_paragraph_breaking(target, ParagraphBreaking { grid, ..breaking }).map(|edit| edit.changed), Ok(true));
            let mut relaid = open_document(bytes).unwrap();
            relaid.set_body_paragraph_breaking(target, ParagraphBreaking { grid, ..breaking }).unwrap();
            relaid.inner.core.relayout_for_compatible_document();
            let (ours, theirs) = (first_baselines(&changed, 11).1, first_baselines(&relaid, 11).1);
            assert_ne!(ours[index + 1] - ours[0], before[index + 1] - before[0], "paragraph {} did not move", index + 1);
            for line in 1..11 {
                assert!(((ours[line] - ours[0]) - (theirs[line] - theirs[0])).abs() <= 1, "line {line} ({index} grid {grid}): {ours:?} against {theirs:?}");
            }
        }
    }

    #[test]
    fn a_footnote_cut_inside_a_paragraph_stands_on_the_grid_on_the_next_page() {
        // 12-19 -zzzzzc: the long footnote of the split fixture as nine paragraphs of five lines
        // (the second, fifth and eighth with 500 before and 350 after) on 2000, saved by Hangul
        // 2024 (page images at 150 dpi). The first page holds four paragraphs and the first line
        // of the fifth; the next page goes on with the other four lines of the fifth at 0, 2000,
        // 4000, 6000, then 10000 (350 after), 20000, 32000 (500 before) and 44000 for the next
        // paragraphs.
        let document = open_document(include_bytes!("../../tests/fixtures/hangul-grid-footnote-split-inside-2000-hangul.hwpx")).unwrap();
        let notes = |page: u32| baselines_of(&document, page, &["주주"]);
        let first = notes(0);
        assert_eq!(first.len(), 21, "{first:?}");
        let second = notes(1);
        let mut tops: Vec<i64> = vec![0, 2000, 4000, 6000];
        for start in [10000, 20000, 32000, 44000] {
            tops.extend((0..5).map(|line| start + line * 2000));
        }
        assert_eq!(second.len(), tops.len(), "{second:?}");
        for (ours, hangul) in second.iter().zip(&tops) {
            assert!(((ours - second[0]) - hangul).abs() <= 2, "second page: {second:?} against {tops:?}");
        }
        // The notes stand at the bottom of the body (Hangul's separator 21072..21168 from the
        // page top, 850 under the area's top), and the one-line second footnote of the same line,
        // which no longer fits under them (the area was squeezed up to the body top before), goes
        // on to the page after.
        let tree = document.inner.core.build_page_render_tree(1).unwrap();
        let area = tree.root.children.iter()
            .find(|node| matches!(node.node_type, ::rhwp::renderer::render_tree::RenderNodeType::FootnoteArea))
            .map(|node| node.bbox.y * 7200.0 / 96.0)
            .unwrap();
        assert!((area - 20270.0).abs() <= 60.0, "note area at {area}");
        assert!(baselines_of(&document, 1, &["둘째 주"]).is_empty());
        assert_eq!(baselines_of(&document, 2, &["둘째 주"]).len(), 1);
        // As in Hangul, the page holding only the rest of the notes holds no body text: the body
        // goes on from 가이 on the page after.
        assert!(baselines_of(&document, 1, &["가이", "비삼"]).is_empty());
        assert_eq!(baselines_of(&document, 2, &["가이"]).len(), 1);
    }

    /// The records of every body paragraph as a file keeps them (vertical position, height,
    /// text height, baseline, spacing per line).
    fn persisted(document: &Document) -> Vec<Vec<(i32, i32, i32, i32, i32)>> {
        document.inner.core.document().sections[0].paragraphs.iter()
            .map(|para| para.persisted_line_segs().iter().map(|seg| (seg.vertical_pos, seg.line_height, seg.text_height, seg.baseline_distance, seg.line_spacing)).collect())
            .collect()
    }

    #[test]
    fn grid_lines_go_to_files_as_hangul_saves_them_and_come_back_in_place() {
        // 12-19 -zzzzzc: Hangul 2024 keeps the plain line in the records of a 줄 격자 document
        // (1000 + 600, baseline 850) and only its top on the grid (the spacing fixtures saved by
        // Hangul as HWPX and as HWP). Jueony folds the grid's share into the lines it lays out
        // and into the lines it reads, and writes the plain lines back: a file read and saved
        // again keeps Hangul's records, lines laid out again or edited go out in Hangul's form,
        // and every line read back stands where it stood.
        let mut problems = Vec::new();
        for (source, bytes, grid) in [
            ("2000 hwp", &include_bytes!("../../tests/fixtures/hangul-line-grid-spacing-2000-hangul.hwp")[..], 2000),
            ("2000 hwpx", &include_bytes!("../../tests/fixtures/hangul-line-grid-spacing-2000-hangul.hwpx")[..], 2000),
            ("1500 hwp", &include_bytes!("../../tests/fixtures/hangul-line-grid-spacing-1500-hangul.hwp")[..], 1500),
            ("1500 hwpx", &include_bytes!("../../tests/fixtures/hangul-line-grid-spacing-1500-hangul.hwpx")[..], 1500),
        ] {
            let read = open_document(bytes).unwrap();
            let hangul = persisted(&read);
            let (_, read_lines) = first_baselines(&read, 11);
            // Hangul's records: plain lines.
            assert!(hangul[1..].iter().flatten().all(|line| line.1 == 1000 && line.3 == 850), "{source}: {hangul:?}");
            for mode in ["read", "edit", "relayout"] {
                let mut document = open_document(bytes).unwrap();
                match mode {
                    "edit" => {
                        document.inner.core.insert_text_native(0, 1, 0, "가나").unwrap();
                    }
                    "relayout" => document.inner.core.relayout_for_compatible_document(),
                    _ => {}
                }
                let (_, before) = first_baselines(&document, 11);
                if mode != "relayout" && before != read_lines {
                    problems.push(format!("{source} {mode}: lines {before:?} against {read_lines:?} as read"));
                }
                let records = persisted(&document);
                // The plain lines go out with their tops on the grid (paragraphs 3, 6 and 7 are
                // off it), as Hangul's own records.
                for (index, lines) in records.iter().enumerate().skip(1) {
                    for line in lines {
                        if line.1 != 1000 || line.3 != 850 || line.4 != 600 {
                            problems.push(format!("{source} {mode}: paragraph {index} line {line:?}"));
                        }
                    }
                    if mode != "relayout" && lines.iter().map(|line| line.0).collect::<Vec<_>>() != hangul[index].iter().map(|line| line.0).collect::<Vec<_>>() {
                        problems.push(format!("{source} {mode}: paragraph {index} at {lines:?}, Hangul {:?}", hangul[index]));
                    }
                    if mode == "relayout" && ![3, 6, 7].contains(&index) && lines.iter().any(|line| (line.0 - records[1][0].0) % grid != 0) {
                        problems.push(format!("{source} {mode}: paragraph {index} off the grid {lines:?}"));
                    }
                }
                for (format, saved) in [
                    ("hwp", document.inner.core.export_hwp_with_adapter().unwrap()),
                    ("hwpx", document.inner.core.export_hwpx_native().unwrap()),
                ] {
                    let reopened = open_document(&saved).unwrap();
                    let (_, lines) = first_baselines(&reopened, 11);
                    if lines.len() < 11 || (1..11).any(|index| ((lines[index] - lines[1]) - (before[index] - before[1])).abs() > 1) {
                        problems.push(format!("{source} {mode} → {format}: lines {lines:?} against {before:?}"));
                    }
                    if mode == "read" && persisted(&reopened)[1..] != hangul[1..] {
                        problems.push(format!("{source} {mode} → {format}: records {:?} against {hangul:?}", persisted(&reopened)));
                    }
                }
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn the_first_line_holds_the_definitions_run_as_hangul_sizes_it() {
        // 12-19 -zzzzzn: the first paragraph of the spacing fixtures holds the section and column
        // definitions in a 20pt run before its 10pt text. Hangul 2024 sizes the line with that
        // run (2000 + 1200 in the files it saved as HWP and HWPX); laid out again, the line keeps
        // it, so the document stands where Hangul's records put it (it stood 2000 higher).
        for (source, bytes) in [
            ("hwp", &include_bytes!("../../tests/fixtures/hangul-line-grid-spacing-2000-hangul.hwp")[..]),
            ("hwpx", &include_bytes!("../../tests/fixtures/hangul-line-grid-spacing-2000-hangul.hwpx")[..]),
            ("1500 hwpx", &include_bytes!("../../tests/fixtures/hangul-line-grid-spacing-1500-hangul.hwpx")[..]),
        ] {
            let read = open_document(bytes).unwrap();
            let hangul = persisted(&read);
            let mut relaid = open_document(bytes).unwrap();
            relaid.inner.core.relayout_for_compatible_document();
            let ours = persisted(&relaid);
            assert_eq!((ours[0][0].1, ours[0][0].4), (2000, 1200), "{source}: {ours:?}");
            assert_eq!(ours[0], hangul[0], "{source}");
            for (index, (ours, hangul)) in ours.iter().zip(&hangul).enumerate() {
                // Within the 1 HWPUNIT the engine rounds paragraph spacing to.
                assert_eq!(ours.len(), hangul.len(), "{source}: paragraph {index}");
                assert!(ours.iter().zip(hangul).all(|(ours, theirs)| (ours.0 - theirs.0).abs() <= 1), "{source}: paragraph {index}: {ours:?} against {hangul:?}");
            }
            let (_, read_lines) = first_baselines(&read, 11);
            let (_, relaid_lines) = first_baselines(&relaid, 11);
            for (ours, theirs) in relaid_lines.iter().zip(&read_lines) {
                assert!((ours - theirs).abs() <= 1, "{source}: {relaid_lines:?} against {read_lines:?}");
            }
        }
    }

    /// The records (vertical position, height, spacing) of every line of the first table's cells.
    fn cell_records(document: &Document) -> Vec<Vec<(i32, i32, i32)>> {
        let section = &document.inner.core.document().sections[0];
        let table = section.paragraphs.iter()
            .flat_map(|para| para.controls.iter())
            .find_map(|control| match control { ::rhwp::model::control::Control::Table(table) => Some(table), _ => None })
            .unwrap();
        table.cells.iter()
            .map(|cell| cell.paragraphs.iter().flat_map(|para| para.line_segs.iter().map(|seg| (seg.vertical_pos, seg.line_height, seg.line_spacing))).collect())
            .collect()
    }

    #[test]
    fn cell_lines_on_the_grid_go_to_files_as_hangul_saves_them() {
        // 12-19 -zzzzzn: Hangul 2024 saves the lines of a table cell on a 줄 격자 as plain lines
        // (1000 + 600) with their tops on the grid from the cell's top (objects fixture on 2000: a
        // 12-line cell at 0, 2000 … 22000). A cell Jueony lays out again or edits keeps that form
        // (before, its lines went out 1600 apart), and its lines stand where the read cell's do.
        let bytes = include_bytes!("../../tests/fixtures/hangul-grid-objects-2000-1200-hangul.hwpx");
        let read = open_document(bytes).unwrap();
        let hangul = cell_records(&read);
        assert_eq!(hangul[0].iter().map(|line| line.0).collect::<Vec<_>>(), (0..12).map(|line| line * 2000).collect::<Vec<_>>());
        let mut relaid = open_document(bytes).unwrap();
        relaid.inner.core.relayout_for_compatible_document();
        assert_eq!(cell_records(&relaid), hangul);
        let (host, control) = {
            let section = &relaid.inner.core.document().sections[0];
            section.paragraphs.iter().enumerate()
                .find_map(|(index, para)| para.controls.iter().position(|control| matches!(control, ::rhwp::model::control::Control::Table(_))).map(|control| (index, control)))
                .unwrap()
        };
        let mut edited = open_document(bytes).unwrap();
        edited.inner.core.insert_text_in_cell_native(0, host, control, 1, 0, 0, "가나다라마바사아자차카타파하").unwrap();
        let records = cell_records(&edited);
        assert!(records[1].len() > 2, "{records:?}");
        for (index, line) in records[1].iter().enumerate() {
            assert_eq!(*line, (index as i32 * 2000, 1000, 600), "{records:?}");
        }
        for saved in [edited.inner.core.export_hwp_with_adapter().unwrap(), edited.inner.core.export_hwpx_native().unwrap()] {
            assert_eq!(cell_records(&open_document(&saved).unwrap())[1], records[1]);
        }
    }

    #[test]
    fn relaid_lines_restart_on_every_page_as_hangul_saves_them() {
        // 12-19 -zzzzzn: Hangul 2024 records the lines of every page from 0 (the grid footnote
        // fixture saved by Hangul on 2000: 가구, 1500 before, at 2000 at the top of its page, 끝
        // at 4000). Laid out again, the records restart on each page as well (before, they ran
        // on over the section).
        let bytes = include_bytes!("../../tests/fixtures/hangul-grid-footnote-split-2000-hangul.hwpx");
        let tops = |document: &Document| -> Vec<(String, i32)> {
            document.inner.core.document().sections[0].paragraphs.iter()
                .map(|para| (para.text.chars().take(2).collect(), para.persisted_line_segs().first().map_or(-1, |seg| seg.vertical_pos)))
                .collect()
        };
        let hangul = tops(&open_document(bytes).unwrap());
        let mut relaid = open_document(bytes).unwrap();
        relaid.inner.core.relayout_for_compatible_document();
        let ours = tops(&relaid);
        for text in ["가구", "끝"] {
            let theirs = hangul.iter().find(|(name, _)| name == text).unwrap();
            assert!(ours.contains(theirs), "{text}: {ours:?} against {hangul:?}");
        }
        // Without the grid (set in 편집 용지) the relaid records never ran on over the section:
        // each paragraph's lines start at 0 (Hangul lays them out again on opening), which the
        // page breaks beside objects rely on, so they stay so; the pages read back the same.
        let mut plain = open_document(include_bytes!("../../tests/fixtures/hangul-line-grid-2000-hangul.hwpx")).unwrap();
        assert_eq!(plain.set_section_range_page_grid(0..1, (0, 0)), Ok(true));
        let pages = plain.inner.core.page_count();
        assert!(pages > 1);
        let paragraphs = &plain.inner.core.document().sections[0].paragraphs;
        assert!(paragraphs.iter().all(|para| para.persisted_line_segs().first().map_or(true, |seg| seg.vertical_pos == 0)));
        let reopened = open_document(&plain.inner.core.export_hwpx_native().unwrap()).unwrap();
        assert_eq!(reopened.inner.core.page_count(), pages);
    }
}
