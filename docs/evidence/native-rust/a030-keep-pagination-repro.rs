use rhwp::DocumentCore;
use rhwp_wrap::{new_document, open_document, BodyParagraph, Document, DocumentFormat, NewDocument, TextPosition};

const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
const KEEP_NEXT: u32 = 1 << 17;
const KEEP_LINES: u32 = 1 << 18;

fn at(paragraph: usize, byte: usize) -> TextPosition {
    TextPosition { paragraph: BodyParagraph { section: 0, paragraph }, byte }
}

fn encode(core: &DocumentCore, format: DocumentFormat) -> Vec<u8> {
    match format {
        DocumentFormat::Hwp => core.export_hwp_native().unwrap(),
        DocumentFormat::Hwpx => core.export_hwpx_native().unwrap(),
    }
}

fn fixture(format: DocumentFormat, paragraphs: &[String]) -> Vec<u8> {
    let blank = new_document(NewDocument::default()).unwrap();
    let mut core = DocumentCore::from_bytes(&blank.encode(format).unwrap()).unwrap();
    for (index, text) in paragraphs.iter().enumerate() {
        core.insert_text_native(0, index, 0, text).unwrap();
        if index + 1 < paragraphs.len() {
            core.split_paragraph_native(0, index, text.chars().count(), None).unwrap();
        }
    }
    core.apply_char_format_native(0, paragraphs.len() - 1, 0, 1, r#"{"bold":true,"italic":true}"#).unwrap();
    encode(&core, format)
}

fn pages(document: &Document, positions: [TextPosition; 2]) -> [u32; 2] {
    positions.map(|position| document.caret_rect(position).unwrap().page_index)
}

fn probe(format: DocumentFormat, source: &[u8], target: usize, positions: [TextPosition; 2], input: &str, bit: u32) {
    let before = open_document(source).unwrap();
    let before_rects = positions.map(|position| before.caret_rect(position).unwrap());
    assert_ne!(before_rects[0].page_index, before_rects[1].page_index, "fixture must cross a page");
    let mut core = DocumentCore::from_bytes(source).unwrap();
    let baseline = core.document();
    let shapes = baseline.sections[0].paragraphs.iter().enumerate().map(|(index, paragraph)| {
        (paragraph.text.clone(), before.body_character_format_at(at(index, 0)).unwrap())
    }).collect::<Vec<_>>();
    let original_shape = baseline.doc_info.para_shapes[usize::from(baseline.sections[0].paragraphs[target].para_shape_id)].clone();
    assert_eq!(original_shape.attr1 & bit, 0);
    let snapshot = core.save_snapshot_native();
    core.apply_para_format_native(0, target, input).unwrap();
    let edited_bytes = encode(&core, format);
    let reopened_core = DocumentCore::from_bytes(&edited_bytes).unwrap();
    let model = reopened_core.document();
    let shape = &model.doc_info.para_shapes[usize::from(model.sections[0].paragraphs[target].para_shape_id)];
    assert_eq!(shape.attr1 & bit, bit);
    assert_eq!(shape.attr1 & !bit, original_shape.attr1 & !bit);
    let reopened = open_document(&edited_bytes).unwrap();
    let after_rects = positions.map(|position| reopened.caret_rect(position).unwrap());
    for (index, (text, shape)) in shapes.iter().enumerate() {
        assert_eq!(reopened.paragraph_text(at(index, 0).paragraph), Ok(text.as_str()));
        assert_eq!(reopened.body_character_format_at(at(index, 0)), Ok(*shape));
    }
    println!("{format:?} paragraph {target}, {input}: {before_rects:?} -> {after_rects:?}");
    assert_eq!(before_rects, after_rects, "expected current pagination gap");
    core.restore_snapshot_native(snapshot).unwrap();
    let restored = open_document(&encode(&core, format)).unwrap();
    assert_eq!(positions.map(|position| restored.caret_rect(position).unwrap()), before_rects);
    let model = core.document();
    assert_eq!(model.doc_info.para_shapes[usize::from(model.sections[0].paragraphs[target].para_shape_id)].attr1 & bit, 0);
}

fn main() {
    for format in FORMATS {
        let short = (0..42).map(|index| format!("문단 {index:02} 유지")).collect::<Vec<_>>();
        let source = fixture(format, &short);
        let target = 40;
        probe(format, &source, target, [at(target, 0), at(target + 1, 0)], r#"{"keepWithNext":true}"#, KEEP_NEXT);

        let long = "같은 문단 안의 실제 줄이 다음 쪽과 갈라지는 합성 글 ".repeat(10);
        let standalone = open_document(&fixture(format, &[long.clone()])).unwrap();
        assert_eq!(pages(&standalone, [at(0, 0), at(0, long.len())]), [0, 0]);
        let target = 36;
        let mut paragraphs = short[..target].to_vec();
        paragraphs.push(long.clone());
        let source = fixture(format, &paragraphs);
        probe(format, &source, target, [at(target, 0), at(target, long.len())], r#"{"keepLines":true}"#, KEEP_LINES);
    }
}
