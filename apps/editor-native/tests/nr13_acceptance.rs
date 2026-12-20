#![cfg(windows)]
//! NR-13 구역·단·용지·바탕쪽 항목의 완료 조건 시험(A026·A027·A028·A040·A041·A044·A045·A046).
//!
//! 각 시험은 공개 편집기 API로 HWP·HWPX 두 형식에서 거절(바이트·이력 무변경), 한 번의 편집,
//! 다시 열기, 쪽·단 배치, 붙여 넣은 PNG 자산의 보존, 되돌리기·다시 실행을 확인한다.
//! 기존 기능별 시험(`native_section_merge.rs` 등)의 고정 문서 구성을 따른다. 한글 2024와의
//! 쪽·단 조판 대조는 외부 환경 검증으로 남긴다.

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, Jueony, PageLength, Paragraph, TextPosition, open,
};

const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn at(section: usize, index: usize, byte: usize) -> TextPosition {
    TextPosition { paragraph: Paragraph { section, index }, byte }
}

/// 붙여 넣을 2×1 RGB PNG.
fn png() -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[8, 64, 255, 7, 12, 184]).unwrap();
    writer.finish().unwrap();
    bytes
}

/// 문단 끝에 PNG 자산을 붙여 넣는다.
fn paste_png(editor: &mut Jueony, version: DocumentVersion, position: TextPosition, png: &[u8]) -> DocumentVersion {
    editor.insert_inline_png(version, position, PageLength(1800), PageLength(2400), png).unwrap()
}

/// 문서의 어느 쪽에든 같은 바이트의 PNG가 그려지는지 본다.
fn keeps_png(editor: &Jueony, version: DocumentVersion, png: &[u8]) -> bool {
    let total = editor.page_layout(version, 0..1).unwrap().total_pages;
    editor.page_layout(version, 0..total).unwrap().pages.iter()
        .flat_map(|page| &page.pictures)
        .any(|picture| picture.png == png)
}

/// 고정 문서를 `format`으로 저장해 다시 열고, 다시 연 문서와 그 저장 바이트를 돌려준다.
fn open_as(editor: &mut Jueony, seed: DocumentVersion, format: DocumentFormat) -> (DocumentVersion, Vec<u8>) {
    let bytes = editor.encode_document(seed, format).unwrap();
    let opened = editor.open_document(&bytes).unwrap();
    let baseline = editor.encode_document(opened, format).unwrap();
    (opened, baseline)
}

/// 편집 결과를 저장해 다시 연다. 저장 바이트(다시 실행 비교용)와 다시 연 문서를 돌려준다.
fn save_and_reopen(editor: &mut Jueony, edited: DocumentVersion, format: DocumentFormat) -> (DocumentVersion, Vec<u8>) {
    let saved = editor.encode_document(edited, format).unwrap();
    (editor.open_document(&saved).unwrap(), saved)
}

/// 되돌리면 원래 바이트로, 다시 실행하면 저장 바이트로 돌아가는지 본다. 돌려주는 판은 다시
/// 실행한 뒤 한 번 더 되돌린 현재 판이다(다시 실행하면 앞의 되돌린 판은 지난 판이 된다).
fn undo_redo_round_trip(
    editor: &mut Jueony, edited: DocumentVersion, format: DocumentFormat, baseline: &[u8], saved: &[u8],
) -> DocumentVersion {
    let undone = editor.undo(edited).unwrap();
    assert_eq!(editor.encode_document(undone, format).unwrap(), baseline, "{format:?}: one Undo restores the bytes");
    assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable), "{format:?}: the edit was one history step");
    let redone = editor.redo(undone).unwrap();
    assert_eq!(editor.encode_document(redone, format).unwrap(), saved, "{format:?}: Redo repeats the edit");
    let restored = editor.undo(redone).unwrap();
    assert_eq!(editor.encode_document(restored, format).unwrap(), baseline, "{format:?}: Undo after Redo restores the bytes");
    restored
}

/// 거절된 시도가 문서 바이트와 이력을 바꾸지 않았는지 본다.
fn unchanged(editor: &mut Jueony, version: DocumentVersion, format: DocumentFormat, baseline: &[u8]) {
    assert_eq!(editor.encode_document(version, format).unwrap(), baseline, "{format:?}: a refusal keeps the bytes");
    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{format:?}: a refusal adds no history");
}

#[test]
fn a026_section_merge_reopens_keeps_the_neighbor_png_and_undoes_in_both_formats() {
    let png = png();
    for format in FORMATS {
        let mut editor = open();
        // 세 구역: "왼쪽" | "오른쪽" | "이웃"+PNG. 1·2구역 경계를 합친다.
        let seed = editor.create_document().unwrap();
        let seed = editor.paste_body(seed, at(0, 0, 0), at(0, 0, 0), "왼쪽오른쪽이웃").unwrap().version;
        let seed = editor.insert_section_break(seed, at(0, 0, "왼쪽".len())).unwrap().version;
        let seed = editor.insert_section_break(seed, at(1, 0, "오른쪽".len())).unwrap().version;
        let seed = paste_png(&mut editor, seed, at(2, 0, "이웃".len()), &png);
        let (source, baseline) = open_as(&mut editor, seed, format);
        let before = editor.page_layout(source, 0..3).unwrap();
        assert_eq!(before.total_pages, 3, "{format:?}: each section starts a page");
        assert!(keeps_png(&editor, source, &png), "{format:?}: the pasted PNG is in the third section");
        let left = editor.section_page_setup(source, 0).unwrap();

        // 거절: 앞 구역이 없는 첫 구역, 없는 구역.
        assert!(editor.merge_section_boundary(source, 0).is_err(), "{format:?}");
        assert!(editor.merge_section_boundary(source, 9).is_err(), "{format:?}");
        unchanged(&mut editor, source, format, &baseline);
        // 다단인 왼쪽 구역도 합치고 단을 지킨다.
        let multi = editor.open_document(&baseline).unwrap();
        let multi = editor.set_section_columns(multi, 0, 2, PageLength(1200)).unwrap();
        let multi_bytes = editor.encode_document(multi, format).unwrap();
        let joined = editor.merge_section_boundary(multi, 1).unwrap();
        assert_eq!(editor.section_columns(joined.version, 0), Ok((2, PageLength(1200))), "{format:?}");
        let multi = editor.undo(joined.version).unwrap();
        assert_eq!(editor.encode_document(multi, format).unwrap(), multi_bytes);

        let merged = editor.merge_section_boundary(source, 1).unwrap();
        assert_eq!(merged.version.revision, source.revision + 1, "{format:?}: one edit");
        assert_eq!(merged.caret, at(0, 0, "왼쪽".len()), "{format:?}: the caret is at the join");
        let (reopened, saved) = save_and_reopen(&mut editor, merged.version, format);
        assert_eq!(editor.paragraph(reopened, Paragraph { section: 0, index: 0 }).unwrap(), "왼쪽오른쪽");
        assert_eq!(editor.section_page_setup(reopened, 0).unwrap(), left, "{format:?}: the left settings are kept");
        let after = editor.page_layout(reopened, 0..2).unwrap();
        assert_eq!(after.total_pages, 2, "{format:?}: the joined sections share one page");
        assert_eq!(after.pages[1].text, before.pages[2].text, "{format:?}: the neighbor page keeps its text layout");
        assert!(keeps_png(&editor, reopened, &png), "{format:?}: the neighbor's PNG asset survives merge and reopen");

        let undone = undo_redo_round_trip(&mut editor, merged.version, format, &baseline, &saved);
        assert_eq!(editor.page_layout(undone, 0..3).unwrap().total_pages, 3);
        assert!(keeps_png(&editor, undone, &png));
        println!("{format:?}: A026 merge refused the first and missing sections, kept the columns and the PNG");
    }
}

#[test]
fn a027_empty_section_removal_reopens_keeps_the_previous_png_and_undoes_in_both_formats() {
    use jueony_editor_native::{ReplaceText, TextRange};

    let png = png();
    for format in FORMATS {
        let mut editor = open();
        // 세 구역: "앞"+PNG | 빈 구역 | "뒤". 가운데 빈 구역을 지운다.
        // 빈 구역은 기본 문단·글자 모양이어야 하므로 기존 시험처럼 붙여넣기 대신 바로 입력한다.
        // 앞 구역의 그림은 삭제를 막지 않는다(엔진 계획이 거절하면 래퍼가 모델 사본으로 지운다).
        let seed = editor.create_document().unwrap();
        let seed = editor.replace_text(ReplaceText {
            version: seed, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "앞임뒤",
        }).unwrap();
        let seed = editor.insert_section_break(seed, at(0, 0, "앞".len())).unwrap().version;
        let seed = editor.insert_section_break(seed, at(1, 0, "임".len())).unwrap().version;
        let seed = editor.replace_text(ReplaceText {
            version: seed, range: TextRange { paragraph: Paragraph { section: 1, index: 0 }, bytes: 0.."임".len() },
            replacement: "",
        }).unwrap();
        let seed = paste_png(&mut editor, seed, at(0, 0, "앞".len()), &png);
        let (source, baseline) = open_as(&mut editor, seed, format);
        let empty = at(1, 0, 0);
        let before = editor.page_layout(source, 0..3).unwrap();
        assert_eq!(before.total_pages, 3, "{format:?}");
        assert!(keeps_png(&editor, source, &png), "{format:?}");
        let previous = editor.section_page_setup(source, 0).unwrap();
        let next = editor.section_page_setup(source, 2).unwrap();

        // 거절: 빈 구역이 아닌 구역의 머리, 빈 구역 안의 다른 자리.
        for section in [0, 2] {
            let boundary = at(section, 0, 0);
            assert!(!editor.can_remove_empty_section(source, boundary), "{format:?}: section {section}");
            assert_eq!(editor.remove_empty_section(source, boundary), Err(DocumentError::Unsupported), "{format:?}");
        }
        assert!(!editor.can_remove_empty_section(source, at(1, 0, 1)), "{format:?}");
        unchanged(&mut editor, source, format, &baseline);
        // 거절: 다단 설정이 있는 빈 구역(이웃과 구역 정의가 다르다).
        let multi = editor.open_document(&baseline).unwrap();
        let multi = editor.set_section_columns(multi, 1, 2, PageLength(1200)).unwrap();
        let multi_bytes = editor.encode_document(multi, format).unwrap();
        assert_eq!(editor.remove_empty_section(multi, empty), Err(DocumentError::Unsupported), "{format:?}");
        assert_eq!(editor.encode_document(multi, format).unwrap(), multi_bytes);
        // 거절: 지울 구역 안에 그림이 있는 문서. 지울 구역에는 구역·단 정의 말고 어떤 조판 부호도
        // 없어야 한다.
        let holding = editor.open_document(&baseline).unwrap();
        let holding = paste_png(&mut editor, holding, empty, &png);
        let holding_bytes = editor.encode_document(holding, format).unwrap();
        assert!(!editor.can_remove_empty_section(holding, empty), "{format:?}: a picture inside the removed section blocks removal");
        assert_eq!(editor.remove_empty_section(holding, empty), Err(DocumentError::Unsupported), "{format:?}");
        assert_eq!(editor.encode_document(holding, format).unwrap(), holding_bytes);

        assert!(editor.can_remove_empty_section(source, empty), "{format:?}: the PNG in the previous section does not block removal");
        let removed = editor.remove_empty_section(source, empty).unwrap();
        assert_eq!(removed.version.revision, source.revision + 1, "{format:?}: one edit");
        assert_eq!(removed.caret, empty, "{format:?}: the caret moves to the following section's start");
        let (reopened, saved) = save_and_reopen(&mut editor, removed.version, format);
        let after = editor.page_layout(reopened, 0..2).unwrap();
        assert_eq!(after.total_pages, 2, "{format:?}: the empty section's page is gone");
        assert_eq!(after.pages[0].text, before.pages[0].text, "{format:?}");
        assert_eq!(after.pages[0].pictures, before.pages[0].pictures, "{format:?}: the previous section's PNG keeps its place");
        assert_eq!(after.pages[1].text, before.pages[2].text, "{format:?}: the following section moves up unchanged");
        assert_eq!(editor.paragraph(reopened, Paragraph { section: 1, index: 0 }).unwrap(), "뒤");
        assert_eq!(editor.section_page_setup(reopened, 0).unwrap(), previous);
        assert_eq!(editor.section_page_setup(reopened, 1).unwrap(), next);
        assert!(keeps_png(&editor, reopened, &png), "{format:?}: the PNG asset survives removal and reopen");

        let undone = undo_redo_round_trip(&mut editor, removed.version, format, &baseline, &saved);
        assert_eq!(editor.page_layout(undone, 0..3).unwrap().total_pages, 3);
        println!("{format:?}: A027 removed only the compatible empty section and kept the PNG");
    }
}

#[test]
fn a028_section_break_reopens_inherits_paper_keeps_the_png_section_and_undoes_in_both_formats() {
    let png = png();
    for format in FORMATS {
        let mut editor = open();
        // 두 구역: "그림구역"+PNG | "앞문단뒤문단". 둘째 구역을 "앞문단" 뒤에서 나눈다.
        let seed = editor.create_document().unwrap();
        let seed = editor.paste_body(seed, at(0, 0, 0), at(0, 0, 0), "그림구역앞문단뒤문단").unwrap().version;
        let seed = editor.insert_section_break(seed, at(0, 0, "그림구역".len())).unwrap().version;
        let seed = paste_png(&mut editor, seed, at(0, 0, "그림구역".len()), &png);
        let (source, baseline) = open_as(&mut editor, seed, format);
        let split = at(1, 0, "앞문단".len());
        let before = editor.page_layout(source, 0..2).unwrap();
        assert_eq!(before.total_pages, 2, "{format:?}");
        let paper = editor.section_page_setup(source, 1).unwrap();

        // 거절: 글자 경계가 아닌 자리, 없는 문단.
        for position in [at(1, 0, 1), at(1, 4, 0)] {
            assert!(editor.insert_section_break(source, position).is_err(), "{format:?}: {position:?}");
        }
        unchanged(&mut editor, source, format, &baseline);
        // 그림이 있는 구역과 문단 머리에서도 나누고, 그림을 지킨다.
        for position in [at(0, 0, "그림".len()), at(1, 0, 0)] {
            let held = editor.open_document(&baseline).unwrap();
            let split = editor.insert_section_break(held, position).unwrap();
            let wire = editor.encode_document(split.version, format).unwrap();
            let again = editor.open_document(&wire).unwrap();
            assert!(keeps_png(&editor, again, &png), "{format:?}: {position:?}");
        }

        let broken = editor.insert_section_break(source, split).unwrap();
        assert_eq!(broken.version.revision, source.revision + 1, "{format:?}: one edit");
        assert_eq!(broken.caret, at(2, 0, 0), "{format:?}: the caret starts the new section");
        let (reopened, saved) = save_and_reopen(&mut editor, broken.version, format);
        assert_eq!(editor.paragraph(reopened, Paragraph { section: 1, index: 0 }).unwrap(), "앞문단");
        assert_eq!(editor.paragraph(reopened, Paragraph { section: 2, index: 0 }).unwrap(), "뒤문단");
        assert_eq!(editor.section_page_setup(reopened, 1).unwrap(), paper, "{format:?}");
        assert_eq!(editor.section_page_setup(reopened, 2).unwrap(), paper, "{format:?}: the new section inherits the paper");
        assert_eq!(editor.section_columns(reopened, 2), Ok((1, PageLength(0))), "{format:?}: one column like the source");
        let after = editor.page_layout(reopened, 0..3).unwrap();
        assert_eq!(after.total_pages, 3, "{format:?}: the new section starts a page");
        assert_eq!(after.pages[0].text, before.pages[0].text, "{format:?}: the PNG section keeps its layout");
        assert!(keeps_png(&editor, reopened, &png), "{format:?}: the PNG asset survives the split and reopen");

        let undone = undo_redo_round_trip(&mut editor, broken.version, format, &baseline, &saved);
        assert_eq!(editor.page_layout(undone, 0..2).unwrap().total_pages, 2);
        println!("{format:?}: A028 split the section, inherited its paper and kept the PNG");
    }
}

#[test]
fn a040_section_columns_reopen_with_a_visible_second_column_keep_the_png_section_and_undo_in_both_formats() {
    let png = png();
    let text = "본문 조판 ".repeat(400);
    for format in FORMATS {
        let mut editor = open();
        // 두 구역: 긴 본문 | "다음 구역"+PNG. 첫 구역을 두 단으로 바꾼다.
        let seed = editor.create_document().unwrap();
        let seed = editor.replace_text(jueony_editor_native::ReplaceText {
            version: seed,
            range: jueony_editor_native::TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: &format!("{text}다음 구역"),
        }).unwrap();
        let seed = editor.insert_section_break(seed, at(0, 0, text.len())).unwrap().version;
        let seed = paste_png(&mut editor, seed, at(1, 0, "다음 구역".len()), &png);
        let (source, baseline) = open_as(&mut editor, seed, format);
        assert_eq!(editor.section_columns(source, 0), Ok((1, PageLength(0))), "{format:?}");
        let paper = editor.section_page_setup(source, 0).unwrap();
        let pages = editor.page_layout(source, 0..1).unwrap().total_pages;
        let before = editor.page_layout(source, 0..pages).unwrap();

        // 거절: 0단, 1단의 간격, 본문 폭을 넘는 간격, 없는 구역.
        assert_eq!(editor.set_section_columns(source, 0, 0, PageLength(0)), Err(DocumentError::InvalidPageGeometry));
        assert_eq!(editor.set_section_columns(source, 0, 1, PageLength(1200)), Err(DocumentError::InvalidPageGeometry));
        assert_eq!(editor.set_section_columns(source, 0, 3, PageLength(32_767)), Err(DocumentError::InvalidPageGeometry));
        assert!(editor.set_section_columns(source, 9, 2, PageLength(1200)).is_err());
        unchanged(&mut editor, source, format, &baseline);

        // 그림이 있는 구역도 두 단으로 바뀌고 그림을 지킨다.
        let pictured = editor.open_document(&baseline).unwrap();
        let pictured = editor.set_section_columns(pictured, 1, 2, PageLength(1200)).unwrap();
        assert!(keeps_png(&editor, pictured, &png), "{format:?}");

        let columns = editor.set_section_columns(source, 0, 2, PageLength(1200)).unwrap();
        assert_eq!(columns.revision, source.revision + 1, "{format:?}: one edit");
        let (reopened, saved) = save_and_reopen(&mut editor, columns, format);
        assert_eq!(editor.section_columns(reopened, 0), Ok((2, PageLength(1200))), "{format:?}");
        assert_eq!(editor.section_columns(reopened, 1), Ok((1, PageLength(0))), "{format:?}: the neighbor stays one column");
        assert_eq!(editor.section_page_setup(reopened, 0).unwrap(), paper, "{format:?}");
        let total = editor.page_layout(reopened, 0..1).unwrap().total_pages;
        let after = editor.page_layout(reopened, 0..total).unwrap();
        let page = &after.pages[0];
        assert!(page.text.iter().any(|run| run.bounds.x > page.size.width / 2.0), "{format:?}: text flows into the second column");
        assert!(total <= pages, "{format:?}: two columns do not add pages");
        assert_eq!(after.pages.last().unwrap().text, before.pages.last().unwrap().text, "{format:?}: the neighbor page keeps its layout");
        assert!(keeps_png(&editor, reopened, &png), "{format:?}: the PNG asset survives and reopens");

        let undone = undo_redo_round_trip(&mut editor, columns, format, &baseline, &saved);
        assert_eq!(editor.section_columns(undone, 0), Ok((1, PageLength(0))));
        println!("{format:?}: A040 set two columns only on the plain section, showed the second column and kept the PNG");
    }
}

#[test]
fn a041_page_hide_flags_reopen_keep_layout_and_undo_in_hwpx_and_refuse_hwp_and_pictured_pages() {
    use jueony_editor_native::{PageHideFlags, ReplaceText, TextRange};

    let png = png();
    let flags = PageHideFlags { header: true, footer: true, master_page: true, border: true, fill: true, page_number: true };
    for format in FORMATS {
        let mut editor = open();
        // 한 구역 세 쪽: "one" | "two" | "three". 가운데 쪽의 감추기 플래그를 바꾼다.
        let seed = editor.create_document().unwrap();
        let seed = editor.replace_text(ReplaceText {
            version: seed, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "onetwothree",
        }).unwrap();
        let seed = editor.insert_page_break(seed, at(0, 0, 3)).unwrap().version;
        let seed = editor.insert_page_break(seed, at(0, 1, 3)).unwrap().version;
        let (source, baseline) = open_as(&mut editor, seed, format);
        let layout = editor.page_layout(source, 0..3).unwrap();
        assert_eq!(layout.total_pages, 3, "{format:?}");

        if format == DocumentFormat::Hwp {
            // HWP 원본은 HWPX 재열기 증명이 없어 쪽 감추기를 받지 않는다.
            assert!(editor.preview_page_hide(source, 1).is_err(), "HWP page hide is refused");
            unchanged(&mut editor, source, format, &baseline);
            println!("Hwp: A041 page hide was refused without changing the document");
            continue;
        }

        // 거절: 첫 쪽, 없는 쪽, 다른 쪽에 쓴 승인, 다른 쪽에 그림이 있는 문서.
        assert!(editor.preview_page_hide(source, 0).is_err());
        assert!(editor.preview_page_hide(source, 5).is_err());
        let preview = editor.preview_page_hide(source, 1).unwrap();
        assert_eq!(preview.flags(), PageHideFlags::default());
        assert_eq!(preview.paragraph(), Paragraph { section: 0, index: 1 });
        assert_eq!(editor.set_page_hide_flags(source, 2, preview, flags), Err(DocumentError::InvalidRange));
        unchanged(&mut editor, source, format, &baseline);
        let pictured = editor.open_document(&baseline).unwrap();
        let pictured = paste_png(&mut editor, pictured, at(0, 2, "three".len()), &png);
        let pictured_bytes = editor.encode_document(pictured, format).unwrap();
        assert!(editor.preview_page_hide(pictured, 1).is_err(), "a pasted PNG on another page blocks the plain-page proof");
        assert_eq!(editor.encode_document(pictured, format).unwrap(), pictured_bytes);
        assert!(keeps_png(&editor, pictured, &png));

        let preview = editor.preview_page_hide(source, 1).unwrap();
        let edited = editor.set_page_hide_flags(source, 1, preview, flags).unwrap();
        assert_eq!(edited.revision, source.revision + 1, "one edit");
        assert_eq!(editor.page_layout(edited, 0..3).unwrap(), layout, "hiding page parts keeps the body layout");
        let (reopened, saved) = save_and_reopen(&mut editor, edited, format);
        assert_eq!(editor.preview_page_hide(reopened, 1).unwrap().flags(), flags, "the flags reopen");
        assert_eq!(editor.page_layout(reopened, 0..3).unwrap(), layout, "the reopened pages keep their layout");

        let undone = undo_redo_round_trip(&mut editor, edited, format, &baseline, &saved);
        assert_eq!(editor.preview_page_hide(undone, 1).unwrap().flags(), PageHideFlags::default());
        println!("Hwpx: A041 page hide flags reopened, kept the layout and were undone once");
    }
}

/// 두 구역: "본문"+PNG | "다음 구역". 구역 단위 쪽 설정 시험이 함께 쓴다.
fn two_sections_with_png(editor: &mut Jueony, png: &[u8]) -> DocumentVersion {
    let seed = editor.create_document().unwrap();
    let seed = editor.paste_body(seed, at(0, 0, 0), at(0, 0, 0), "본문다음 구역").unwrap().version;
    let seed = editor.insert_section_break(seed, at(0, 0, "본문".len())).unwrap().version;
    paste_png(editor, seed, at(0, 0, "본문".len()), png)
}

#[test]
fn a044_solid_page_background_reopens_paints_only_its_section_keeps_the_png_and_undoes_in_both_formats() {
    let png = png();
    let color = [207, 229, 250];
    for format in FORMATS {
        let mut editor = open();
        let seed = two_sections_with_png(&mut editor, &png);
        let (source, baseline) = open_as(&mut editor, seed, format);
        let before = editor.page_layout(source, 0..2).unwrap();
        assert_eq!(before.total_pages, 2, "{format:?}");
        assert_eq!(editor.section_solid_background(source, 0), Ok(None), "{format:?}");
        let neighbor = editor.section_solid_background(source, 1).unwrap();

        // 거절: 없는 구역.
        assert!(editor.set_section_solid_background(source, 9, Some(color)).is_err(), "{format:?}");
        unchanged(&mut editor, source, format, &baseline);

        let painted = editor.set_section_solid_background(source, 0, Some(color)).unwrap();
        assert_eq!(painted.revision, source.revision + 1, "{format:?}: one edit");
        assert_eq!(editor.set_section_solid_background(painted, 0, Some(color)), Ok(painted), "{format:?}: the same color is no edit");
        let (reopened, saved) = save_and_reopen(&mut editor, painted, format);
        assert_eq!(editor.section_solid_background(reopened, 0), Ok(Some(color)), "{format:?}");
        assert_eq!(editor.section_solid_background(reopened, 1), Ok(neighbor), "{format:?}: the other section keeps its fill");
        let after = editor.page_layout(reopened, 0..2).unwrap();
        assert_eq!(after.total_pages, 2, "{format:?}");
        assert_eq!(after.pages[0].solid_background.map(|(_, color)| color), Some(color), "{format:?}: the page is painted");
        assert_eq!(after.pages[1].solid_background, before.pages[1].solid_background, "{format:?}");
        assert_eq!(after.pages[0].text, before.pages[0].text, "{format:?}: the body layout is unchanged");
        assert_eq!(after.pages[1].text, before.pages[1].text, "{format:?}");
        assert!(keeps_png(&editor, reopened, &png), "{format:?}: the PNG asset survives the background and reopen");

        // 지우기도 한 번의 편집으로 다시 열린다.
        let cleared = editor.set_section_solid_background(reopened, 0, None).unwrap();
        let (cleared, _) = save_and_reopen(&mut editor, cleared, format);
        assert_eq!(editor.section_solid_background(cleared, 0), Ok(None), "{format:?}");
        assert!(keeps_png(&editor, cleared, &png));

        let undone = undo_redo_round_trip(&mut editor, painted, format, &baseline, &saved);
        assert_eq!(editor.section_solid_background(undone, 0), Ok(None));
        println!("{format:?}: A044 solid background painted only section 0, reopened, cleared and was undone once");
    }
}

/// 쪽에 그려진 글자 중 바탕쪽 한 줄과 같은 조각이 있는지 본다.
fn shows_line(editor: &Jueony, version: DocumentVersion, page: u32, line: &str) -> bool {
    editor.page_layout(version, page..page + 1).unwrap().pages[0].text.iter().any(|run| run.text == line)
}

/// 둘째 쪽에서 바탕쪽 줄을 뺀 글자들.
fn without(layout: &jueony_editor_native::PageLayout, line: &str) -> Vec<jueony_editor_native::PageTextRun> {
    layout.pages[1].text.iter().filter(|run| run.text != line).cloned().collect()
}

#[test]
fn a045_master_line_reopens_on_its_section_pages_keeps_the_png_and_undoes_in_both_formats() {
    let png = png();
    let line = "바탕쪽 한 줄";
    for format in FORMATS {
        let mut editor = open();
        let seed = two_sections_with_png(&mut editor, &png);
        let (source, baseline) = open_as(&mut editor, seed, format);
        let before = editor.page_layout(source, 0..2).unwrap();
        assert_eq!(editor.section_master_line(source, 0), Ok(None), "{format:?}");

        // 거절: 빈 줄, 줄바꿈 같은 제어 문자, 없는 구역.
        assert_eq!(editor.set_section_master_line(source, 0, Some("")), Err(DocumentError::InvalidRange));
        assert_eq!(editor.set_section_master_line(source, 0, Some("두\n줄")), Err(DocumentError::InvalidRange));
        assert!(editor.set_section_master_line(source, 9, Some(line)).is_err(), "{format:?}");
        unchanged(&mut editor, source, format, &baseline);

        let set = editor.set_section_master_line(source, 0, Some(line)).unwrap();
        assert_eq!(set.revision, source.revision + 1, "{format:?}: one edit");
        let (reopened, saved) = save_and_reopen(&mut editor, set, format);
        assert_eq!(editor.section_master_line(reopened, 0), Ok(Some(line.to_owned())), "{format:?}");
        assert_eq!(editor.section_master_line(reopened, 1), Ok(None), "{format:?}: only the chosen section gets the master");
        assert!(shows_line(&editor, reopened, 0, line), "{format:?}: the master line is drawn on the section's page");
        // 한글 2024처럼 바탕쪽이 없는 다음 구역은 앞 구역의 바탕쪽을 이어 그린다.
        assert!(shows_line(&editor, reopened, 1, line), "{format:?}");
        let after = editor.page_layout(reopened, 0..2).unwrap();
        assert_eq!(after.total_pages, 2, "{format:?}");
        assert_eq!(without(&after, line), without(&before, line), "{format:?}: the other section's own text is unchanged");
        assert!(keeps_png(&editor, reopened, &png), "{format:?}: the PNG asset survives the master page and reopen");

        let undone = undo_redo_round_trip(&mut editor, set, format, &baseline, &saved);
        assert_eq!(editor.section_master_line(undone, 0), Ok(None));
        assert!(!shows_line(&editor, undone, 0, line));
        println!("{format:?}: A045 master line was set on section 0 only, reopened and was undone once");
    }
}

#[test]
fn a046_master_line_deletion_reopens_without_the_line_keeps_the_png_and_undoes_in_both_formats() {
    let png = png();
    let line = "지울 바탕쪽";
    for format in FORMATS {
        let mut editor = open();
        let seed = two_sections_with_png(&mut editor, &png);
        let seed = editor.set_section_master_line(seed, 0, Some(line)).unwrap();
        let (source, baseline) = open_as(&mut editor, seed, format);
        let before = editor.page_layout(source, 0..2).unwrap();
        assert_eq!(editor.section_master_line(source, 0), Ok(Some(line.to_owned())), "{format:?}");
        assert!(shows_line(&editor, source, 0, line), "{format:?}");

        // 거절: 없는 구역. 바탕쪽이 없는 구역에서 지우기는 편집이 아니다.
        assert!(editor.set_section_master_line(source, 9, None).is_err(), "{format:?}");
        assert_eq!(editor.set_section_master_line(source, 1, None), Ok(source), "{format:?}: nothing to delete");
        unchanged(&mut editor, source, format, &baseline);
        // 거절: 여러 줄 바탕쪽은 한 줄 삭제로 지우지 않는다.
        let mut multiline = rhwp_wrap::new_document(rhwp_wrap::NewDocument::default()).unwrap();
        multiline.set_section_master_text(0, Some(&rhwp_wrap::MasterPageText {
            text: "두 줄\n바탕".into(), x: rhwp_wrap::PageLength(1200), y: rhwp_wrap::PageLength(3000),
            font_size: 1000, color: [0; 3], bold: false,
        })).unwrap();
        let wire = if format == DocumentFormat::Hwp { rhwp_wrap::DocumentFormat::Hwp } else { rhwp_wrap::DocumentFormat::Hwpx };
        let multiline = editor.open_document(&multiline.encode(wire).unwrap()).unwrap();
        let multiline_bytes = editor.encode_document(multiline, format).unwrap();
        assert_eq!(editor.set_section_master_line(multiline, 0, None), Err(DocumentError::Unsupported), "{format:?}");
        assert_eq!(editor.encode_document(multiline, format).unwrap(), multiline_bytes);

        let deleted = editor.set_section_master_line(source, 0, None).unwrap();
        assert_eq!(deleted.revision, source.revision + 1, "{format:?}: one edit");
        let (reopened, saved) = save_and_reopen(&mut editor, deleted, format);
        assert_eq!(editor.section_master_line(reopened, 0), Ok(None), "{format:?}");
        assert!(!shows_line(&editor, reopened, 0, line), "{format:?}: the master line is gone from the page");
        let after = editor.page_layout(reopened, 0..2).unwrap();
        assert_eq!(after.total_pages, 2, "{format:?}");
        assert!(!shows_line(&editor, reopened, 1, line), "{format:?}: nor on the section that continued it");
        assert_eq!(without(&after, line), without(&before, line), "{format:?}: the other section's own text is unchanged");
        assert!(keeps_png(&editor, reopened, &png), "{format:?}: the PNG asset survives the deletion and reopen");

        let undone = undo_redo_round_trip(&mut editor, deleted, format, &baseline, &saved);
        assert_eq!(editor.section_master_line(undone, 0), Ok(Some(line.to_owned())));
        assert!(shows_line(&editor, undone, 0, line));
        println!("{format:?}: A046 master line was deleted from section 0, reopened and restored by one Undo");
    }
}
