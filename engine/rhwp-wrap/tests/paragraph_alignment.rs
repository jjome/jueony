use rhwp_wrap::{
    new_document, open_document, BodyCharacterFormat, BodyParagraph, CharacterFormat, Document,
    DocumentEdit, DocumentFormat, EditDocumentError, FontSlant, FontWeight, NewDocument,
    ParagraphAlignment, TextPosition, TextRange,
};

const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const SECOND: BodyParagraph = BodyParagraph { section: 0, paragraph: 1 };
const FIRST_TEXT: &str = "정렬 한글🧭";
const SECOND_TEXT: &str = "그대로 둘 문단";
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn sample() -> Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: FIRST_TEXT,
    }).unwrap();
    document.apply(DocumentEdit::SplitParagraph {
        at: TextPosition { paragraph: FIRST, byte: FIRST_TEXT.len() },
    }).unwrap();
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: SECOND, bytes: 0..0 }, replacement: SECOND_TEXT,
    }).unwrap();
    document.set_body_character_format(
        TextRange { paragraph: FIRST, bytes: 0.."정렬".len() },
        CharacterFormat { weight: Some(FontWeight::Bold), slant: Some(FontSlant::Italic) },
    ).unwrap();
    document
}

#[test]
fn n011_character_definition_keeps_dotted_paragraph_border_in_four_transfers() {
    use rhwp::model::style::BorderLineType;
    let fixture = open_document(&sample().encode(DocumentFormat::Hwpx).unwrap()).unwrap();
    for from in FORMATS {
        let source_bytes = fixture.encode(from).unwrap();
        let fixture_directory = std::env::var_os("JUEONY_N011_SYNTHETIC_FIXTURES").map(std::path::PathBuf::from);
        let extension = |format| if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        if let Some(directory) = &fixture_directory {
            std::fs::write(directory.join(format!("source.{}", extension(from))), &source_bytes).unwrap();
        }
        let source = open_document(&source_bytes).unwrap();
        let style = source.character_style_declarations()[0].0;
        for to in FORMATS {
            let core_bytes = fixture.encode(to).unwrap();
            let mut core = rhwp::DocumentCore::from_bytes(&core_bytes).unwrap();
            let model = core.document_mut();
            let resource = &mut model.doc_info;
            let mut border = resource.border_fills[0].clone();
            border.raw_data = None;
            for line in &mut border.borders { line.line_type = BorderLineType::Dot; }
            resource.border_fills.push(border);
            let mut shape = resource.para_shapes[usize::from(model.sections[0].paragraphs[0].para_shape_id)].clone();
            shape.raw_data = None;
            shape.border_fill_id = resource.border_fills.len() as u16;
            let id = resource.para_shapes.len() as u16;
            resource.para_shapes.push(shape);
            resource.raw_stream_dirty = true;
            core.set_para_shape_id_native(0, 0, id).unwrap();
            let original = match to {
                DocumentFormat::Hwp => core.export_hwp_native().unwrap(),
                DocumentFormat::Hwpx => core.export_hwpx_native().unwrap(),
            };
            if let Some(directory) = &fixture_directory {
                std::fs::write(directory.join(format!("dotted-target.{}", extension(to))), &original).unwrap();
            }
            let mut target = open_document(&original).unwrap();
            let baseline = target.layout(rhwp_wrap::PageRange(0..1)).unwrap();
            let checkpoint = target.checkpoint().unwrap();
                        let added = target.import_character_style(&source, style, "합성 글자 전송").unwrap_or_else(|error| panic!("{from:?} -> {to:?}: {error:?}"));
            let edited = target.encode(to).unwrap();
            let reopened = open_document(&edited).unwrap();
            assert_eq!(reopened.layout(rhwp_wrap::PageRange(0..1)).unwrap(), baseline);
            assert_eq!(reopened.paragraph_text(FIRST), Ok(FIRST_TEXT));
            assert_eq!(reopened.paragraph_text(SECOND), Ok(SECOND_TEXT));
            assert!(reopened.character_style_declarations().contains(&(added, "합성 글자 전송".into())));
            let decoded = rhwp::DocumentCore::from_bytes(&edited).unwrap();
            let model = decoded.document();
            let definition = &model.doc_info.styles[usize::from(added)];
            let baseline_model = rhwp::DocumentCore::from_bytes(&original).unwrap();
            let baseline_info = &baseline_model.document().doc_info;
            assert_eq!(model.doc_info.char_shapes.len(), baseline_info.char_shapes.len());
            assert!(usize::from(definition.char_shape_id) < baseline_info.char_shapes.len());
            assert_eq!(model.doc_info.border_fills.len(), baseline_info.border_fills.len());
            let paragraph = &model.sections[0].paragraphs[0];
            let border_id = model.doc_info.para_shapes[usize::from(paragraph.para_shape_id)].border_fill_id;
            assert_eq!(model.doc_info.border_fills[usize::from(border_id) - 1].borders[0].line_type, BorderLineType::Dot);
            assert_eq!(target.import_character_style(&source, style, "합성 글자 전송"), Err(EditDocumentError::InvalidRange));
            target.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(target.encode(to).unwrap(), open_document(&original).unwrap().encode(to).unwrap());
            println!("{from:?} -> {to:?}: dotted border and resource reuse verified");
        }
    }
}

#[test]
fn percent_line_spacing_moves_wrapped_lines_and_roundtrips() {
    let text = "줄 간격 한글🙂 ".repeat(21);
    let mut source = new_document(NewDocument::default()).unwrap();
    let start = TextPosition { paragraph: FIRST, byte: 0 };
    let end = TextPosition { byte: text.len(), ..start };
    source.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: &text,
    }).unwrap();
    source.set_body_character_format(TextRange { paragraph: FIRST, bytes: 0.."줄".len() },
        CharacterFormat { weight: Some(FontWeight::Bold), slant: Some(FontSlant::Italic) }).unwrap();
    for format in FORMATS {
        let mut fixture = rhwp::DocumentCore::from_bytes(&source.encode(format).unwrap()).unwrap();
        fixture.apply_para_format_native(0, 0, r#"{"keepWithNext":true,"keepLines":true}"#).unwrap();
        let original = match format {
            DocumentFormat::Hwp => fixture.export_hwp_native().unwrap(),
            DocumentFormat::Hwpx => fixture.export_hwpx_native().unwrap(),
        };
        let mut document = open_document(&original).unwrap();
        let before = document.caret_rect(end).unwrap();
        assert!(before.y > document.caret_rect(start).unwrap().y);
        let original_spacing = document.body_percent_line_spacing(FIRST).unwrap();
        let shape = document.body_character_format_at(start).unwrap();
        let checkpoint = document.checkpoint().unwrap();
        assert_eq!(document.set_body_percent_line_spacing(FIRST, 501), Err(EditDocumentError::InvalidRange));
        assert_eq!(document.set_body_percent_line_spacing(FIRST, -1), Err(EditDocumentError::InvalidRange));
        assert!(document.set_body_percent_line_spacing(FIRST, 250).unwrap().changed, "{format:?}");
        let moved = document.caret_rect(end).unwrap();
        assert!(moved.y > before.y, "{format:?}: {before:?} -> {moved:?}");
        println!("{format:?}: {original_spacing}% -> 250%, last caret Y {:.2} -> {:.2} DIP", before.y, moved.y);
        let edited = document.encode(format).unwrap();
        let decoded = rhwp::DocumentCore::from_bytes(&edited).unwrap();
        let model = decoded.document();
        let stored = &model.doc_info.para_shapes[usize::from(model.sections[0].paragraphs[0].para_shape_id)];
        assert_eq!((stored.line_spacing, stored.line_spacing_v2), (250, 250));
        assert_eq!(stored.attr1 & (3 << 17), 3 << 17);
        let mut reopened = open_document(&edited).unwrap();
        assert_eq!(reopened.body_percent_line_spacing(FIRST), Ok(250));
        assert_eq!(reopened.caret_rect(end).unwrap(), moved);
        assert_eq!(reopened.paragraph_text(FIRST), Ok(text.as_str()));
        assert_eq!(reopened.body_character_format_at(start), Ok(shape));
        assert!(!reopened.set_body_percent_line_spacing(FIRST, 250).unwrap().changed);
        document.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(document.body_percent_line_spacing(FIRST), Ok(original_spacing));
        assert_eq!(document.caret_rect(end).unwrap(), before);
        assert_eq!(document.encode(format).unwrap(), open_document(&original).unwrap().encode(format).unwrap());
        let mut complex = open_document(&sample().encode(format).unwrap()).unwrap();
        let baseline = complex.encode(format).unwrap();
        assert_eq!(complex.set_body_percent_line_spacing(FIRST, 250), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(complex.encode(format).unwrap(), baseline);

        fixture.apply_para_format_native(0, 0, r#"{"lineSpacingType":"Fixed","lineSpacing":1000}"#).unwrap();
        let fixed = match format {
            DocumentFormat::Hwp => fixture.export_hwp_native().unwrap(),
            DocumentFormat::Hwpx => fixture.export_hwpx_native().unwrap(),
        };
        let mut fixed = open_document(&fixed).unwrap();
        let baseline = fixed.encode(format).unwrap();
        assert_eq!(fixed.set_body_percent_line_spacing(FIRST, 250), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(fixed.encode(format).unwrap(), baseline);
    }
}

#[test]
fn native_six_alignments_survive_hwp_and_hwpx_and_keep_other_text_and_styles() {
    use ParagraphAlignment::{Center, Distribute, Justify, Left, Right, Split};

    let original = sample();
    let target = TextPosition { paragraph: FIRST, byte: 0 };
    let neighbor = TextPosition { paragraph: SECOND, byte: 0 };
    let rich_text = BodyCharacterFormat { weight: FontWeight::Bold, slant: FontSlant::Italic };
    for format in FORMATS {
        let mut document = open_document(&original.encode(format).unwrap()).unwrap();
        let baseline = document.body_paragraph_alignment(SECOND).unwrap();
        let neighbor_caret = document.caret_rect(neighbor).unwrap();
        let mut caret_by_alignment = Vec::new();
        for alignment in [Left, Center, Right, Justify, Distribute, Split] {
            let result = document.set_body_paragraph_alignment(FIRST, alignment).unwrap();
            assert!(result.changed, "{format:?} {alignment:?}");
            assert_eq!(result.affected_from, FIRST);
            assert_eq!(result.insertion_end, None);
            assert_eq!(document.body_paragraph_alignment(FIRST), Ok(alignment));
            assert_eq!(document.body_paragraph_alignment(SECOND), Ok(baseline));
            assert_eq!(document.paragraph_text(FIRST), Ok(FIRST_TEXT));
            assert_eq!(document.paragraph_text(SECOND), Ok(SECOND_TEXT));
            assert_eq!(document.body_character_format_at(target), Ok(rich_text));
            assert_eq!(document.caret_rect(neighbor).unwrap(), neighbor_caret);
            caret_by_alignment.push(document.caret_rect(target).unwrap().x);

            let encoded = document.encode(format).unwrap();
            let mut reopened = open_document(&encoded).unwrap();
            assert_eq!(reopened.body_paragraph_alignment(FIRST), Ok(alignment));
            assert_eq!(reopened.body_paragraph_alignment(SECOND), Ok(baseline));
            assert_eq!(reopened.paragraph_text(FIRST), Ok(FIRST_TEXT));
            assert_eq!(reopened.paragraph_text(SECOND), Ok(SECOND_TEXT));
            assert_eq!(reopened.body_character_format_at(target), Ok(rich_text));
            assert!(!reopened.set_body_paragraph_alignment(FIRST, alignment).unwrap().changed);
            assert_eq!(reopened.encode(format).unwrap(), encoded);
        }
        assert!(caret_by_alignment[0] < caret_by_alignment[1] && caret_by_alignment[1] < caret_by_alignment[2]);
    }
}

#[test]
fn repeat_missing_and_table_anchors_are_non_destructive() {
    let mut original = sample();
    original.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: SECOND, byte: SECOND_TEXT.len() }, rows: 1, columns: 1,
    }).unwrap();
    let layout = original.layout(rhwp_wrap::PageRange(0..1)).unwrap();
    let anchor = layout.pages[0].table_cells[0].table.anchor;
    let missing = BodyParagraph { section: 0, paragraph: 100 };
    for format in FORMATS {
        let encoded = original.encode(format).unwrap();
        let mut document = open_document(&encoded).unwrap();
        let before = document.encode(format).unwrap();
        let same = document.body_paragraph_alignment(FIRST).unwrap();
        assert!(!document.set_body_paragraph_alignment(FIRST, same).unwrap().changed);
        assert_eq!(document.body_paragraph_alignment(anchor), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.set_body_paragraph_alignment(anchor, ParagraphAlignment::Center), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.body_paragraph_alignment(missing), Err(EditDocumentError::ParagraphNotFound));
        assert_eq!(document.set_body_paragraph_alignment(missing, ParagraphAlignment::Center), Err(EditDocumentError::ParagraphNotFound));
        assert!(document.encode(format).unwrap() == before, "{format:?} encoding changed after a rejected edit");
    }
}
