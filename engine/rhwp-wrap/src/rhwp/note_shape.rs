//! 주석 모양 (Hangul 2024's 각주 모양 / 미주 모양): a section's footnote or endnote shape.

use ::rhwp::model::control::Control;
use ::rhwp::model::footnote::{FootnoteNumbering, FootnotePlacement, FootnoteShape, NumberFormat};

use super::EngineDocument;
use crate::{AppliedEdit, BodyParagraph, EditDocumentError, NoteShape};

/// The 번호 모양 codes in Hangul's list order: table 134 codes 0..=16, then `*, †, ‡, §`
/// (0x80) and the user symbol (0x81) that `*, **, ***`, `#, ##, ###`, `+, ++, +++` and 기호 share.
fn number_format(code: u8) -> Option<NumberFormat> {
    match code {
        0..=16 | 0x80 | 0x81 => Some(FootnoteShape::number_format_from_attr_code(u32::from(code))),
        _ => None,
    }
}

fn char_or_none(ch: char) -> Option<char> {
    (ch != '\0').then_some(ch)
}

fn read(shape: &FootnoteShape) -> NoteShape {
    NoteShape {
        number_format: FootnoteShape::number_format_attr_code(shape.number_format) as u8,
        user_char: char_or_none(shape.user_char),
        prefix: char_or_none(shape.prefix_char),
        suffix: char_or_none(shape.suffix_char),
        start_number: shape.start_number.max(1),
        numbering: match shape.numbering {
            FootnoteNumbering::Continue => 0,
            FootnoteNumbering::RestartSection => 1,
            FootnoteNumbering::RestartPage => 2,
        },
        placement: match shape.placement {
            FootnotePlacement::EachColumn => 0,
            FootnotePlacement::BelowText => 1,
            FootnotePlacement::RightColumn => 2,
        },
        beneath_text: shape.print_inline_after_text,
        small_number: shape.number_code_superscript,
        separator_length: shape.separator_length,
        separator_type: shape.separator_line_type,
        separator_width: shape.separator_line_width,
        separator_color: shape.separator_color & 0x00ff_ffff,
        above: shape.separator_above_margin_hu(),
        below: shape.separator_below_margin_hu(),
        between: shape.between_notes_margin_hu(),
    }
}

/// `value` laid over `base`, or `None` when a choice is out of range.
fn written(base: &FootnoteShape, value: &NoteShape, endnote: bool) -> Option<FootnoteShape> {
    let mut shape = base.clone();
    shape.number_format = number_format(value.number_format)?;
    if endnote && matches!(shape.number_format, NumberFormat::FourSymbol | NumberFormat::UserChar) {
        // Hangul's 미주 모양 offers no symbol shapes.
        return None;
    }
    if shape.number_format == NumberFormat::UserChar && value.user_char.is_none() {
        return None;
    }
    shape.user_char = value.user_char.unwrap_or('\0');
    shape.prefix_char = value.prefix.unwrap_or('\0');
    shape.suffix_char = value.suffix.unwrap_or('\0');
    shape.deco_chars_from_source = true;
    shape.start_number = value.start_number.max(1);
    shape.numbering = match (value.numbering, endnote) {
        (0, _) => FootnoteNumbering::Continue,
        (1, _) => FootnoteNumbering::RestartSection,
        (2, false) => FootnoteNumbering::RestartPage,
        _ => return None,
    };
    shape.placement = match (value.placement, endnote) {
        (0, _) => FootnotePlacement::EachColumn,
        (1, _) => FootnotePlacement::BelowText,
        (2, false) => FootnotePlacement::RightColumn,
        _ => return None,
    };
    shape.print_inline_after_text = value.beneath_text && !endnote;
    shape.number_code_superscript = value.small_number;
    if value.separator_type > 11 || value.separator_width > 15 || value.separator_length < -4 {
        return None;
    }
    shape.separator_length = value.separator_length;
    shape.separator_line_type = value.separator_type;
    shape.separator_line_width = value.separator_width;
    shape.separator_color = value.separator_color & 0x00ff_ffff;
    shape.separator_margin_top = value.above.max(0);
    shape.separator_margin_bottom = 0;
    shape.note_spacing = value.below.max(0);
    shape.raw_unknown = value.between;
    Some(shape)
}

impl EngineDocument {
    /// The footnote (or endnote) shape of `section`.
    pub(crate) fn note_shape(&self, section: usize, endnote: bool) -> Option<NoteShape> {
        let def = &self.core.document().sections.get(section)?.section_def;
        Some(read(if endnote { &def.endnote_shape } else { &def.footnote_shape }))
    }

    /// 주석 모양 설정: `shape` for every section (`None`, Hangul's 문서 전체) or one, as one
    /// edit. Every note of the kind is renumbered and takes the new number look, like Hangul.
    pub(crate) fn set_note_shape(&mut self, section: Option<usize>, endnote: bool, shape: &NoteShape) -> Result<AppliedEdit, EditDocumentError> {
        self.set_note_shapes(&[(section, endnote, shape)])
    }

    /// Several 주석 모양 settings (각주 모양 and 미주 모양 tabs) as one edit.
    pub(crate) fn set_note_shapes(&mut self, changes: &[(Option<usize>, bool, &NoteShape)]) -> Result<AppliedEdit, EditDocumentError> {
        let count = self.core.document().sections.len();
        let mut planned = Vec::new();
        let mut changed = false;
        let mut first = count;
        for &(section, endnote, shape) in changes {
            let sections: Vec<usize> = match section {
                Some(index) if index < count => vec![index],
                Some(_) => return Err(EditDocumentError::InvalidRange),
                None => (0..count).collect(),
            };
            for index in sections {
                let def = &self.core.document().sections[index].section_def;
                let base = if endnote { &def.endnote_shape } else { &def.footnote_shape };
                planned.push((index, endnote, written(base, shape, endnote).ok_or(EditDocumentError::InvalidRange)?));
                if self.note_shape(index, endnote).as_ref() != Some(shape) {
                    changed = true;
                    first = first.min(index);
                }
            }
        }
        let first = BodyParagraph { section: if first == count { 0 } else { first }, paragraph: 0 };
        if !changed {
            return Ok(AppliedEdit { changed: false, affected_from: first, insertion_end: None });
        }
        self.atomic_edit(|core| {
            for (index, endnote, shape) in planned {
                core.set_note_shape_native(index, endnote, shape).map_err(|_| EditDocumentError::EditFailed)?;
            }
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: None })
    }

    /// The number a body note shows, as its section's shape writes it (`1)`, `(가]`, `**`).
    pub(crate) fn note_marker_label(&self, section: usize, paragraph: usize, control: usize) -> Option<String> {
        let host = self.core.document().sections.get(section)?.paragraphs.get(paragraph)?;
        let (number, shape, user, before, after) = match host.controls.get(control)? {
            Control::Footnote(note) => (note.number, note.number_shape, note.user_char, note.before_decoration_letter, note.after_decoration_letter),
            Control::Endnote(note) => (note.number, note.number_shape, note.user_char, note.before_decoration_letter, note.after_decoration_letter),
            _ => return None,
        };
        Some(::rhwp::model::footnote::note_marker_text(number, shape, user, before, after))
    }
}

#[cfg(test)]
mod tests {
    use crate::{new_document, open_document, BodyNoteKind, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, NoteShape, TextPosition, TextRange};
    use ::rhwp::model::footnote::format_note_number;

    fn section_xml(bytes: &[u8]) -> String {
        ::rhwp::parser::hwpx::reader::HwpxReader::open(bytes).unwrap().read_file("Contents/section0.xml").unwrap()
    }

    /// The numbers the first paragraph's notes show, in order.
    fn labels(document: &crate::Document) -> Vec<String> {
        (0..32).filter_map(|control| document.note_marker_label(BodyParagraph { section: 0, paragraph: 0 }, control)).collect()
    }

    fn with_notes() -> crate::Document {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "one two three" }).unwrap();
        document.add_body_note(TextPosition { paragraph, byte: "one".len() }, BodyNoteKind::Footnote).unwrap();
        document.add_body_note(TextPosition { paragraph, byte: "one two".len() }, BodyNoteKind::Footnote).unwrap();
        document.add_body_note(TextPosition { paragraph, byte: "one two three".len() }, BodyNoteKind::Endnote).unwrap();
        document
    }

    /// The defaults Hangul 2024 reports through FootnoteOption (12-14): 1,2,3 with `)`, 5 cm
    /// (-1) solid 0.12 mm black line, 3/2/1 mm spacing for 각주 and 0 mm between 미주.
    #[test]
    fn a_new_document_has_hangul_default_note_shapes() {
        let document = new_document(NewDocument::default()).unwrap();
        let footnote = document.note_shape(0, false).unwrap();
        assert_eq!((footnote.number_format, footnote.suffix, footnote.prefix, footnote.start_number), (0, Some(')'), None, 1));
        assert_eq!((footnote.separator_type, footnote.separator_width, footnote.separator_color), (1, 1, 0));
        assert_eq!((footnote.above, footnote.below, footnote.between), (850, 567, 283));
        let endnote = document.note_shape(0, true).unwrap();
        assert_eq!((endnote.above, endnote.below, endnote.between), (850, 567, 0));
    }

    /// What Hangul 2024 wrote after its 주석 모양 dialog (12-14, private instance): user symbol
    /// `%` with `(` `]`, 현재 구역부터 새로 시작 at 5, 작게, 30 mm-ish custom line, 4/2.5/1.5 mm.
    fn hangul_like_footnote() -> NoteShape {
        NoteShape {
            number_format: 0x81, user_char: Some('%'), prefix: Some('('), suffix: Some(']'),
            start_number: 5, numbering: 1, placement: 0, beneath_text: false, small_number: true,
            separator_length: 14173, separator_type: 3, separator_width: 6, separator_color: 0x0000ff,
            above: 1133, below: 708, between: 425,
        }
    }

    #[test]
    fn a_footnote_shape_renumbers_and_restyles_every_footnote_and_survives_saving() {
        let mut document = with_notes();
        let shape = hangul_like_footnote();
        assert!(document.set_note_shape(None, false, &shape).unwrap().changed);
        assert!(!document.set_note_shape(None, false, &shape).unwrap().changed, "the same shape changes nothing");
        assert_eq!(document.note_shape(0, false), Some(shape.clone()));
        // 미주 keep their own shape.
        assert_eq!(labels(&document), ["(%%%%%]", "(%%%%%%]", "1)"]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.note_shape(0, false), Some(shape.clone()), "{format:?}");
            assert_eq!(labels(&reopened), ["(%%%%%]", "(%%%%%%]", "1)"], "{format:?}");
        }
    }

    /// Hangul's HWPX for the same settings: the shape's line type 3 is `DASH`, and each note
    /// carries flag 129, its number, userChar 37, prefixChar 40 and suffixChar 93.
    #[test]
    fn the_hwpx_note_fields_match_what_hangul_writes() {
        let mut document = with_notes();
        document.set_note_shape(None, false, &hangul_like_footnote()).unwrap();
        let bytes = document.encode(DocumentFormat::Hwpx).unwrap();
        let section = section_xml(&bytes);
        assert!(section.contains(r##"<hp:autoNumFormat type="USER_CHAR" userChar="%" prefixChar="(" suffixChar="]" supscript="1"/><hp:noteLine length="14173" type="DASH" width="0.4 mm" color="#FF0000"/><hp:noteSpacing betweenNotes="425" belowLine="708" aboveLine="1133"/><hp:numbering type="ON_SECTION" newNum="5"/>"##), "{section}");
        assert!(section.contains(r#"flag="129" number="5" userChar="37" prefixChar="40" suffixChar="93""#), "{section}");
        assert!(section.contains(r#"flag="129" number="6" userChar="37" prefixChar="40" suffixChar="93""#), "{section}");
    }

    #[test]
    fn endnote_shapes_refuse_symbols_and_place_at_the_section_end() {
        let mut document = with_notes();
        let mut shape = document.note_shape(0, true).unwrap();
        shape.number_format = 0x80;
        assert!(document.set_note_shape(Some(0), true, &shape).is_err());
        shape.number_format = 8;
        shape.placement = 1;
        shape.separator_length = -2;
        document.set_note_shape(Some(0), true, &shape).unwrap();
        assert_eq!(labels(&document)[2], "가)");
        let section = section_xml(&document.encode(DocumentFormat::Hwpx).unwrap());
        assert!(section.contains(r#"<hp:placement place="END_OF_SECTION""#), "{section}");
        assert!(section.contains(r#"<hp:noteLine length="-2""#), "{section}");
        assert!(document.set_note_shape(Some(3), true, &shape).is_err());
        // Both tabs in one edit: a refused one leaves the other unapplied too.
        let footnote = hangul_like_footnote();
        let mut symbols = shape.clone();
        symbols.number_format = 0x81;
        assert!(document.set_note_shapes(&[(None, false, &footnote), (None, true, &symbols)]).is_err());
        assert_ne!(document.note_shape(0, false), Some(footnote.clone()));
        let applied = document.set_note_shapes(&[(None, false, &footnote), (Some(0), true, &shape)]).unwrap();
        assert!(applied.changed);
        assert_eq!(document.note_shape(0, false), Some(footnote));
        assert_eq!(document.note_shape(0, true), Some(shape));
    }

    /// What a section XML says about notes, without instance ids: the shape element and each
    /// note's attributes and first autoNum format.
    fn note_fields(section: &str, endnote: bool) -> Vec<String> {
        let (shape, note) = if endnote { ("endNotePr", "<hp:endNote ") } else { ("footNotePr", "<hp:footNote ") };
        let mut fields = Vec::new();
        let open = format!("<hp:{shape}>");
        let close = format!("</hp:{shape}>");
        let start = section.find(&open).unwrap();
        fields.push(section[start..section[start..].find(&close).unwrap() + start].to_owned());
        for (at, _) in section.match_indices(note) {
            let head = &section[at..at + section[at..].find('>').unwrap()];
            fields.push(head.split(" instId=").next().unwrap().to_owned());
            let auto = &section[at..];
            let format = auto.find("<hp:autoNumFormat ").unwrap();
            fields.push(auto[format..format + auto[format..].find("/>").unwrap()].to_owned());
        }
        fields
    }

    /// Hangul 2024 (private COM instance, 주석 모양 dialog on 12-14) saved the same three-note
    /// document before and after its 각주 모양 (기호 `%`, `(` `]`, 현재 구역부터 5, 작게, 5 cm
    /// as 사용자 50 mm, 4/2.5/1.5 mm) and 미주 모양 (가,나,다, `<` `>`, 3부터, 구역의 끝, 2 cm, 이중
    /// 실선 0.5 mm, 미주 사이 1 mm). Jueony applying the shape it reads from Hangul's result to
    /// Hangul's "before" file writes the same shape, note flags, symbols, numbers and autoNum
    /// formats, and draws the same numbers, in both formats.
    #[test]
    fn applying_hanguls_note_shapes_writes_what_hangul_writes() {
        const CASES: [(&[u8], &[u8], &[u8], &[u8], bool); 2] = [
            (
                include_bytes!("../../tests/fixtures/hangul-note-shape-before.hwpx"),
                include_bytes!("../../tests/fixtures/hangul-note-shape-before.hwp"),
                include_bytes!("../../tests/fixtures/hangul-note-shape-footnote.hwpx"),
                include_bytes!("../../tests/fixtures/hangul-note-shape-footnote.hwp"),
                false,
            ),
            (
                include_bytes!("../../tests/fixtures/hangul-note-shape-endnote-before.hwpx"),
                include_bytes!("../../tests/fixtures/hangul-note-shape-endnote-before.hwp"),
                include_bytes!("../../tests/fixtures/hangul-note-shape-endnote.hwpx"),
                include_bytes!("../../tests/fixtures/hangul-note-shape-endnote.hwp"),
                true,
            ),
        ];
        for (before_hwpx, before_hwp, after_hwpx, after_hwp, endnote) in CASES {
            let hangul = open_document(after_hwpx).unwrap();
            let shape = hangul.note_shape(0, endnote).unwrap();
            assert_eq!(open_document(after_hwp).unwrap().note_shape(0, endnote), Some(shape.clone()), "Hangul's HWP reads the same");
            let expected_labels = labels(&hangul);
            assert_eq!(expected_labels.len(), 3);
            let expected = note_fields(&section_xml(after_hwpx), endnote);
            for before in [before_hwpx, before_hwp] {
                let mut document = open_document(before).unwrap();
                assert!(document.set_note_shape(None, endnote, &shape).unwrap().changed);
                assert_eq!(labels(&document), expected_labels);
                assert_eq!(note_fields(&section_xml(&document.encode(DocumentFormat::Hwpx).unwrap()), endnote), expected, "endnote {endnote}");
                let reopened = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
                assert_eq!(reopened.note_shape(0, endnote), Some(shape.clone()));
                assert_eq!(labels(&reopened), expected_labels);
            }
        }
    }

    /// Hangul 2024 (private COM instance, 12-14): `alpha`[각주][미주]` be|ta`[각주] / `gamma`[각주]
    /// [미주]` delta`[각주] with the caret at the bar, then 주석 모양 각주 가,나,다 and 적용 범위
    /// 새 구역으로 (one choice for both tabs). Hangul splits the paragraph at the caret (the new
    /// section starts with `ta`), gives only the new section the shapes, numbers on (2, 3, 4 with
    /// flag 8) and undoes it all in one step. Jueony splitting Hangul's "before" file there and
    /// giving the new section Hangul's shapes writes the same shapes, notes and autoNum formats.
    #[test]
    fn note_shapes_in_a_new_section_split_where_hangul_splits() {
        const BEFORE_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-note-new-section-before.hwpx");
        const BEFORE_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-note-new-section-before.hwp");
        const AFTER_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-note-new-section.hwpx");
        const AFTER_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-note-new-section.hwp");
        let xml = |bytes: &[u8], section: usize| {
            ::rhwp::parser::hwpx::reader::HwpxReader::open(bytes).unwrap().read_file(&format!("Contents/section{section}.xml")).unwrap()
        };
        let hangul = open_document(AFTER_HWPX).unwrap();
        let (footnote, endnote) = (hangul.note_shape(1, false).unwrap(), hangul.note_shape(1, true).unwrap());
        assert_eq!((hangul.note_shape(0, false).unwrap().number_format, footnote.number_format), (0, 8));
        assert_eq!(open_document(AFTER_HWP).unwrap().note_shape(1, false), Some(footnote.clone()), "Hangul's HWP reads the same");
        let first = BodyParagraph { section: 0, paragraph: 0 };
        let new = BodyParagraph { section: 1, paragraph: 0 };
        for before in [BEFORE_HWPX, BEFORE_HWP] {
            let mut document = open_document(before).unwrap();
            assert_eq!(document.paragraph_text(first).unwrap(), "alpha beta");
            let split = document.insert_section_break(TextPosition { paragraph: first, byte: "alpha be".len() }).unwrap();
            assert_eq!(split.insertion_end, Some(TextPosition { paragraph: new, byte: 0 }));
            document.set_note_shapes(&[(Some(1), false, &footnote), (Some(1), true, &endnote)]).unwrap();
            assert_eq!(document.paragraph_text(first).unwrap(), "alpha be");
            assert_eq!(document.paragraph_text(new).unwrap(), "ta");
            assert_eq!(document.paragraph_text(BodyParagraph { section: 1, paragraph: 1 }).unwrap(), "gamma delta");
            let bytes = document.encode(DocumentFormat::Hwpx).unwrap();
            for section in 0..2 {
                for endnote in [false, true] {
                    assert_eq!(note_fields(&xml(&bytes, section), endnote), note_fields(&xml(AFTER_HWPX, section), endnote), "section {section} endnote {endnote}");
                }
            }
            let reopened = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
            assert_eq!(reopened.note_shape(1, false), Some(footnote.clone()));
            assert_eq!(reopened.note_shape(0, false), hangul.note_shape(0, false));
            assert_eq!(reopened.paragraph_text(new).unwrap(), "ta");
        }
    }

    /// Hangul 2024 (12-14) puts a break at a paragraph start before that paragraph, without an
    /// empty one. The new section keeps the old one's numbering, so with 현재 구역부터 새로
    /// 시작 the footnotes that move into it restart at the start number; the 미주 count on.
    #[test]
    fn a_break_at_a_paragraph_start_moves_the_paragraph_and_renumbers_restarting_notes() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        let second = BodyParagraph { section: 0, paragraph: 1 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "one two" }).unwrap();
        document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: first, byte: "one two".len() } }).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: second, bytes: 0..0 }, replacement: " three" }).unwrap();
        document.add_body_note(TextPosition { paragraph: first, byte: "one".len() }, BodyNoteKind::Footnote).unwrap();
        document.add_body_note(TextPosition { paragraph: first, byte: "one two".len() }, BodyNoteKind::Footnote).unwrap();
        document.add_body_note(TextPosition { paragraph: second, byte: " t".len() }, BodyNoteKind::Endnote).unwrap();
        document.add_body_note(TextPosition { paragraph: second, byte: " three".len() }, BodyNoteKind::Footnote).unwrap();
        let mut shape = document.note_shape(0, false).unwrap();
        (shape.numbering, shape.start_number) = (1, 7);
        document.set_note_shape(Some(0), false, &shape).unwrap();
        let split = document.insert_section_break(TextPosition { paragraph: second, byte: 0 }).unwrap();
        let new = BodyParagraph { section: 1, paragraph: 0 };
        assert_eq!(split.insertion_end, Some(TextPosition { paragraph: new, byte: 0 }));
        assert_eq!(document.paragraph_text(first).unwrap(), "one two");
        assert_eq!(document.paragraph_text(new).unwrap(), " three");
        assert!(document.paragraph_text(BodyParagraph { section: 0, paragraph: 1 }).is_err());
        assert_eq!(document.note_shape(1, false), Some(shape));
        // 7), 8) stay in the first section; the moved footnote restarts at 7) in the new one.
        assert_eq!(labels(&document), ["7)", "8)"]);
        let moved: Vec<String> = (0..8).filter_map(|control| document.note_marker_label(new, control)).collect();
        assert_eq!(moved, ["1)", "7)"], "the 미주 counts on, the 각주 restarts");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(new).unwrap(), " three", "{format:?}");
            assert_eq!((0..8).filter_map(|control| reopened.note_marker_label(new, control)).collect::<Vec<_>>(), moved, "{format:?}");
        }
    }

    /// The page draws the new look: body markers in the shape's number and decorations, and
    /// the footnote separator in its kind (점선 = dots, 이중 실선 = a double line).
    #[test]
    fn the_page_draws_note_numbers_and_separator_in_the_new_shape() {
        use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
        use ::rhwp::renderer::{LineRenderType, StrokeDash};
        fn walk(node: &RenderNode, markers: &mut Vec<String>, lines: &mut Vec<(StrokeDash, LineRenderType)>, in_notes: bool) {
            match &node.node_type {
                RenderNodeType::FootnoteMarker(marker) => markers.push(marker.text.clone()),
                RenderNodeType::Line(line) if in_notes => lines.push((line.style.dash, line.style.line_type)),
                _ => {}
            }
            let in_notes = in_notes || matches!(node.node_type, RenderNodeType::FootnoteArea);
            for child in &node.children {
                walk(child, markers, lines, in_notes);
            }
        }
        let mut document = with_notes();
        let mut shape = hangul_like_footnote();
        for (kind, drawn) in [(3, (StrokeDash::Dot, LineRenderType::Single)), (8, (StrokeDash::Solid, LineRenderType::Double))] {
            shape.separator_type = kind;
            document.set_note_shape(None, false, &shape).unwrap();
            let tree = document.inner.core.build_page_render_tree(0).unwrap();
            let (mut markers, mut lines) = (Vec::new(), Vec::new());
            walk(&tree.root, &mut markers, &mut lines, false);
            assert!(markers.contains(&"(%%%%%]".to_owned()) && markers.contains(&"(%%%%%%]".to_owned()), "{markers:?}");
            assert_eq!(lines, [drawn], "separator kind {kind}");
        }
    }

    /// Each page's footnote numbers: the body markers and the footnote area labels, in order.
    fn page_numbers(document: &crate::Document) -> Vec<(Vec<String>, Vec<String>)> {
        use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
        fn walk(node: &RenderNode, markers: &mut Vec<String>, area: &mut Vec<String>, in_notes: bool) {
            match &node.node_type {
                RenderNodeType::FootnoteMarker(marker) if !in_notes => markers.push(marker.text.clone()),
                RenderNodeType::TextRun(run) if in_notes && run.text == " " && run.char_start == Some(0) => {
                    if let Some(label) = run.display_text.as_ref() {
                        area.push(label.clone());
                    }
                }
                _ => {}
            }
            let in_notes = in_notes || matches!(node.node_type, RenderNodeType::FootnoteArea);
            for child in &node.children {
                walk(child, markers, area, in_notes);
            }
        }
        (0..document.inner.core.page_count()).map(|page| {
            let tree = document.inner.core.build_page_render_tree(page).unwrap();
            let (mut markers, mut area) = (Vec::new(), Vec::new());
            walk(&tree.root, &mut markers, &mut area, false);
            (markers, area)
        }).collect()
    }

    fn pages(labels: &[&[&str]]) -> Vec<(Vec<String>, Vec<String>)> {
        labels.iter().map(|page| {
            let page: Vec<String> = page.iter().map(|label| (*label).to_owned()).collect();
            (page.clone(), page)
        }).collect()
    }

    /// Hangul 2024 (private COM instance, 12-14): two footnotes on page 1 and two on page 2
    /// (쪽 나누기), then 주석 모양 쪽마다 새로 시작. Hangul draws 1) 2) on each page and saves
    /// those page numbers in each note and its autoNum; a footnote added at the start of page 2
    /// makes that page 1) 2) 3) and is saved with the same flag (256). Jueony applying Hangul's
    /// shape to Hangul's "before" file draws and saves the same, and so does adding the note.
    #[test]
    fn footnotes_restart_on_each_page_like_hangul() {
        const BEFORE_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-note-page-restart-before.hwpx");
        const BEFORE_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-note-page-restart-before.hwp");
        const AFTER_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-note-page-restart.hwpx");
        const AFTER_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-note-page-restart.hwp");
        const INSERTED_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-note-page-restart-inserted.hwpx");
        const INSERTED_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-note-page-restart-inserted.hwp");
        let two_pages = pages(&[&["1)", "2)"], &["1)", "2)"]]);
        let inserted = pages(&[&["1)", "2)"], &["1)", "2)", "3)"]]);
        let hangul = open_document(AFTER_HWPX).unwrap();
        let shape = hangul.note_shape(0, false).unwrap();
        assert_eq!(shape.numbering, 2);
        for (file, expected) in [(AFTER_HWPX, &two_pages), (AFTER_HWP, &two_pages), (INSERTED_HWPX, &inserted), (INSERTED_HWP, &inserted)] {
            assert_eq!(&page_numbers(&open_document(file).unwrap()), expected, "Hangul's own file");
        }
        let after_fields = note_fields(&section_xml(AFTER_HWPX), false);
        let inserted_fields = note_fields(&section_xml(INSERTED_HWPX), false);
        for before in [BEFORE_HWPX, BEFORE_HWP] {
            let mut document = open_document(before).unwrap();
            assert_eq!(page_numbers(&document), pages(&[&["1)", "2)"], &["3)", "4)"]]));
            assert!(document.set_note_shape(None, false, &shape).unwrap().changed);
            assert_eq!(page_numbers(&document), two_pages);
            assert_eq!(note_fields(&section_xml(&document.encode(DocumentFormat::Hwpx).unwrap()), false), after_fields);
            let page_two = BodyParagraph { section: 0, paragraph: 1 };
            document.add_body_note(TextPosition { paragraph: page_two, byte: 0 }, BodyNoteKind::Footnote).unwrap();
            assert_eq!(page_numbers(&document), inserted);
            assert_eq!(note_fields(&section_xml(&document.encode(DocumentFormat::Hwpx).unwrap()), false), inserted_fields);
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(page_numbers(&reopened), inserted, "{format:?}");
            }
        }
    }

    /// The footnote separator's y and whether each area number is drawn raised, per page.
    fn footnote_area_look(document: &crate::Document) -> Vec<(f64, Vec<bool>)> {
        use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
        fn walk(node: &RenderNode, line: &mut Option<f64>, raised: &mut Vec<bool>) {
            match &node.node_type {
                RenderNodeType::Line(_) if line.is_none() => *line = Some(node.bbox.y + node.bbox.height / 2.0),
                RenderNodeType::TextRun(run) if run.text == " " && run.char_start == Some(0) && run.display_text.is_some() => {
                    raised.push(run.style.superscript);
                }
                _ => {}
            }
            for child in &node.children {
                walk(child, line, raised);
            }
        }
        (0..document.inner.core.page_count()).map(|page| {
            let tree = document.inner.core.build_page_render_tree(page).unwrap();
            let area = tree.root.children.iter().find(|node| matches!(node.node_type, RenderNodeType::FootnoteArea)).unwrap();
            let (mut line, mut raised) = (None, Vec::new());
            walk(area, &mut line, &mut raised);
            (line.unwrap(), raised)
        }).collect()
    }

    /// Hangul 2024 with 각주 세로 위치 본문 아래 and 내용 번호 작게 (12-14, the page-restart
    /// document above): page 1 has one body line from 133 to 145.7 px (96 dpi) and Hangul draws
    /// the separator at 157 px, right under the text instead of above the footer (974 px), and
    /// the footnote area numbers small and raised. Jueony draws the same, also after setting
    /// those choices itself.
    #[test]
    fn footnotes_beneath_text_with_small_numbers_like_hangul() {
        const HANGUL_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-note-beneath-small.hwpx");
        const HANGUL_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-note-beneath-small.hwp");
        const BEFORE: &[u8] = include_bytes!("../../tests/fixtures/hangul-note-page-restart-before.hwpx");
        let check = |document: &crate::Document, what: &str| {
            let look = footnote_area_look(document);
            assert_eq!(look.len(), 2, "{what}");
            for (line, raised) in &look {
                assert!((line - 157.0).abs() < 1.5, "{what}: separator at {line}");
                assert!(!raised.is_empty() && raised.iter().all(|&small| small), "{what}: {raised:?}");
            }
        };
        let hangul = open_document(HANGUL_HWPX).unwrap();
        let shape = hangul.note_shape(0, false).unwrap();
        assert!(shape.beneath_text && shape.small_number);
        check(&hangul, "Hangul's HWPX");
        check(&open_document(HANGUL_HWP).unwrap(), "Hangul's HWP");
        let mut document = open_document(BEFORE).unwrap();
        let plain = footnote_area_look(&document);
        assert!(plain.iter().all(|(line, raised)| *line > 900.0 && raised.iter().all(|&small| !small)), "{plain:?}");
        document.set_note_shape(None, false, &shape).unwrap();
        check(&document, "set by Jueony");
    }

    /// A note added after a 주석 모양 change takes the section's shape and the next number
    /// in its numbering (it used to get `1)` and a number counted from 1 in its section).
    #[test]
    fn a_note_added_after_a_shape_change_takes_the_shape_and_number() {
        let mut document = with_notes();
        document.set_note_shape(None, false, &hangul_like_footnote()).unwrap();
        let mut endnote = document.note_shape(0, true).unwrap();
        (endnote.number_format, endnote.prefix, endnote.suffix, endnote.numbering, endnote.start_number) = (8, Some('<'), Some('>'), 1, 3);
        document.set_note_shape(None, true, &endnote).unwrap();
        assert_eq!(labels(&document), ["(%%%%%]", "(%%%%%%]", "<다>"]);
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.add_body_note(TextPosition { paragraph, byte: 0 }, BodyNoteKind::Footnote).unwrap();
        document.add_body_note(TextPosition { paragraph, byte: 1 }, BodyNoteKind::Endnote).unwrap();
        // The new 미주 comes first: it is <다> and the one after it becomes <라>.
        let expected = ["(%%%%%]", "<다>", "(%%%%%%]", "(%%%%%%%]", "<라>"];
        assert_eq!(labels(&document), expected);
        let section = section_xml(&document.encode(DocumentFormat::Hwpx).unwrap());
        assert!(section.contains(r#"flag="129" number="5" userChar="37" prefixChar="40" suffixChar="93""#), "{section}");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            assert_eq!(labels(&open_document(&document.encode(format).unwrap()).unwrap()), expected, "{format:?}");
        }
    }

    /// Root footnotes drawn in a shape whose number is not `N)` (가,나,다 with `(` `]`) are
    /// read on the page like any other: alone, and sharing the page with another note.
    #[test]
    fn notes_in_any_shape_are_read_on_the_page() {
        fn add_note(document: &mut crate::Document, marker: usize, paragraphs: &[&str]) -> crate::BodyNoteAddress {
            let core = &mut document.inner.core;
            let made: serde_json::Value = serde_json::from_str(&core.insert_footnote_native(0, 0, marker).unwrap()).unwrap();
            let control = usize::try_from(made["controlIdx"].as_u64().unwrap()).unwrap();
            core.insert_text_in_footnote_native(0, 0, control, 0, 2, paragraphs[0]).unwrap();
            let mut end = paragraphs[0].chars().count() + 3;
            for (index, text) in paragraphs.iter().enumerate().skip(1) {
                core.split_paragraph_in_footnote_native(0, 0, control, index - 1, end, None).unwrap();
                core.insert_text_in_footnote_native(0, 0, control, index, 0, text).unwrap();
                end = text.chars().count();
            }
            crate::BodyNoteAddress { anchor: BodyParagraph { section: 0, paragraph: 0 }, control, paragraph: 0, kind: BodyNoteKind::Footnote }
        }
        let mut shape = new_document(NewDocument::default()).unwrap().note_shape(0, false).unwrap();
        (shape.number_format, shape.prefix, shape.suffix) = (8, Some('('), Some(']'));
        let mut seed = new_document(NewDocument::default()).unwrap();
        seed.inner.core.insert_text_native(0, 0, 0, "본문 표시 위치").unwrap();
        let three = ["첫째", "둘째", "셋째"];
        add_note(&mut seed, 2, &three);
        seed.set_note_shape(None, false, &shape).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let [owner] = document.body_notes(BodyParagraph { section: 0, paragraph: 0 }).unwrap()
                .into_iter().filter(|note| note.paragraph == 0).collect::<Vec<_>>().try_into().unwrap();
            assert_eq!(page_numbers(&document)[0], (vec!["(가]".to_owned()], vec!["(가]".to_owned()]), "{format:?}");
            let text = format!("  {}\r\n{}\r\n{}", three[0], three[1], three[2]);
            assert_eq!(document.three_paragraph_footnote_view(0, owner), Ok(text.clone()), "{format:?} alone");
            let other = add_note(&mut document, 5, &["다른 각주", "끝"]);
            assert_eq!(page_numbers(&document)[0].0, ["(가]", "(나]"], "{format:?}");
            assert_eq!(document.three_paragraph_footnote_view(0, owner), Ok(text), "{format:?} with another note");
            assert_eq!(document.two_paragraph_footnote_view(0, other), Ok(Some("  다른 각주\r\n끝".to_owned())), "{format:?}");
        }
    }

    #[test]
    fn note_numbers_follow_hangul_number_shapes() {
        let cases = [
            (0, 12, "12"), (1, 3, "③"), (2, 4, "IV"), (3, 9, "ix"), (4, 27, "AA"), (5, 2, "b"),
            (6, 1, "Ⓐ"), (7, 2, "ⓑ"), (8, 3, "다"), (9, 1, "㉮"), (10, 2, "ㄴ"), (11, 1, "㉠"),
            (12, 21, "이십일"), (13, 11, "十一"), (14, 2, "㊁"), (15, 3, "병"), (16, 1, "甲"),
            (0x80, 1, "*"), (0x80, 2, "\u{2020}"), (0x80, 5, "**"),
        ];
        for (code, number, text) in cases {
            assert_eq!(format_note_number(number, code, '\0'), text, "code {code} number {number}");
        }
        assert_eq!(format_note_number(3, 0x81, '#'), "###");
        assert_eq!(format_note_number(15, 8, '\0'), "15", "past the table it falls back to digits");
    }

    /// One page of a `Line N` document: per column (left to right) the first and last body
    /// line number, and per footnote area its separator (x, y, length) and note texts.
    #[derive(Debug)]
    struct ColumnPage {
        columns: Vec<(u32, u32)>,
        areas: Vec<(f64, f64, f64, Vec<String>)>,
    }

    fn column_pages(document: &crate::Document) -> Vec<ColumnPage> {
        use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
        fn text(node: &RenderNode, out: &mut String) {
            if let RenderNodeType::TextRun(run) = &node.node_type {
                if !run.style.superscript {
                    out.push_str(run.display_or_text());
                }
            }
            for child in &node.children {
                text(child, out);
            }
        }
        fn lines(node: &RenderNode, out: &mut Vec<String>) {
            if let RenderNodeType::TextLine(_) = &node.node_type {
                let mut line = String::new();
                text(node, &mut line);
                out.push(line);
                return;
            }
            for child in &node.children {
                lines(child, out);
            }
        }
        fn columns(node: &RenderNode, out: &mut Vec<(f64, (u32, u32))>) {
            if let RenderNodeType::Column(_) = &node.node_type {
                let mut found = Vec::new();
                lines(node, &mut found);
                let numbers: Vec<u32> = found.iter().filter_map(|line| line.trim().strip_prefix("Line")).filter_map(|rest| rest.trim().parse().ok()).collect();
                if let (Some(first), Some(last)) = (numbers.first(), numbers.last()) {
                    out.push((node.bbox.x, (*first, *last)));
                }
                return;
            }
            for child in &node.children {
                columns(child, out);
            }
        }
        (0..document.inner.core.page_count()).map(|page| {
            let tree = document.inner.core.build_page_render_tree(page).unwrap();
            let mut found = Vec::new();
            columns(&tree.root, &mut found);
            found.sort_by(|a, b| a.0.total_cmp(&b.0));
            let areas = tree.root.children.iter().filter(|node| matches!(node.node_type, RenderNodeType::FootnoteArea)).map(|area| {
                let line = area.children.iter().find_map(|node| match &node.node_type {
                    RenderNodeType::Line(line) => Some((line.x1, line.y1, line.x2 - line.x1)),
                    _ => None,
                }).unwrap_or((f64::NAN, f64::NAN, f64::NAN));
                let mut notes = Vec::new();
                lines(area, &mut notes);
                (line.0, line.1, line.2, notes)
            }).collect();
            ColumnPage { columns: found.into_iter().map(|(_, range)| range).collect(), areas }
        }).collect()
    }

    /// Checks `document` against Hangul 2024's pages: per page the body line numbers each
    /// column starts and ends with, and per footnote area its separator (x, y, length) and how
    /// many notes it holds, all at 96 dpi within 2 px.
    fn assert_column_pages(document: &crate::Document, expected: &[(&[(u32, u32)], &[(f64, f64, f64, usize)])], what: &str, y_tolerance: f64) {
        let pages = column_pages(document);
        assert_eq!(pages.len(), expected.len(), "{what}: {pages:?}");
        for (index, (page, (columns, areas))) in pages.iter().zip(expected).enumerate() {
            assert_eq!(page.columns, *columns, "{what} page {index}: {page:?}");
            let mut found: Vec<_> = page.areas.iter().map(|(x, y, length, notes)| (*x, *y, *length, notes.len())).collect();
            found.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert_eq!(found.len(), areas.len(), "{what} page {index}: {page:?}");
            for (got, want) in found.iter().zip(areas.iter()) {
                let close = (got.0 - want.0).abs() < 2.0 && (got.1 - want.1).abs() < y_tolerance && (got.2 - want.2).abs() < 2.0;
                assert!(close && got.3 == want.3, "{what} page {index}: separator {got:?}, Hangul {want:?}");
            }
        }
    }

    // Hangul 2024 (12-14, private COM instance): an A4 section in three columns (8 mm apart) of
    // one-line paragraphs `Line 1` .. `Line 141` with footnotes on lines 3 and 6 (column 1), 100
    // (column 3), 130, 137 and 140 (one per column on page 2), saved after 주석 모양 > 단 각주
    // 위치 and 본문 아래. Its page images (CreatePageImage, 96 dpi) and stored line positions.
    const EACH: &[(&[(u32, u32)], &[(f64, f64, f64, usize)])] = &[
        (&[(1, 39), (40, 80), (81, 120)], &[(113.4, 974.0, 168.8, 2), (510.6, 990.0, 168.8, 1)]),
        (&[(121, 135), (136, 138), (139, 141)], &[(113.4, 990.0, 168.8, 1), (312.0, 990.0, 168.8, 1), (510.6, 990.0, 168.8, 1)]),
    ];
    const MERGED: &[(&[(u32, u32)], &[(f64, f64, f64, usize)])] = &[
        (&[(1, 38), (39, 76), (77, 114)], &[(113.4, 958.0, 189.0, 3)]),
        (&[(115, 135), (136, 138), (139, 141)], &[(113.4, 958.0, 189.0, 3)]),
    ];
    const RIGHT: &[(&[(u32, u32)], &[(f64, f64, f64, usize)])] = &[
        (&[(1, 41), (42, 82), (83, 120)], &[(510.6, 958.0, 168.8, 3)]),
        (&[(121, 135), (136, 138), (139, 141)], &[(510.6, 958.0, 168.8, 3)]),
    ];
    const EACH_BENEATH: &[(&[(u32, u32)], &[(f64, f64, f64, usize)])] = &[
        (&[(1, 39), (40, 80), (81, 120)], &[(113.4, 968.0, 168.8, 2), (510.6, 989.0, 168.8, 1)]),
        (&[(121, 135), (136, 138), (139, 141)], &[(113.4, 456.0, 168.8, 1), (312.0, 200.0, 168.8, 1), (510.6, 200.0, 168.8, 1)]),
    ];
    const MERGED_BENEATH: &[(&[(u32, u32)], &[(f64, f64, f64, usize)])] = &[
        (&[(1, 38), (39, 76), (77, 114)], &[(113.4, 946.0, 189.0, 3)]),
        (&[(115, 135), (136, 138), (139, 141)], &[(113.4, 584.0, 189.0, 3)]),
    ];
    const RIGHT_BENEATH: &[(&[(u32, u32)], &[(f64, f64, f64, usize)])] = &[
        (&[(1, 41), (42, 82), (83, 120)], &[(510.6, 946.0, 168.8, 3)]),
        (&[(121, 135), (136, 138), (139, 141)], &[(510.6, 200.0, 168.8, 3)]),
    ];

    /// 주석 모양의 단 각주 위치 in several columns like Hangul 2024: 각 단 아래 gives each
    /// column its own footnote area (its separator from the column's left edge, at most the
    /// column wide) and shortens only that column; 전단 puts one area across the page and
    /// shortens every column by all the page's notes; 오른쪽 단 아래 puts all the page's notes
    /// under the right column and shortens only it. With 본문 아래 an area rises to just under
    /// its column's text (전단: the longest column's). Hangul's own files draw the same.
    #[test]
    fn footnotes_in_columns_like_hangul() {
        const FILES: [(&[u8], &str); 7] = [
            (include_bytes!("../../tests/fixtures/hangul-note-columns-each.hwpx"), "each"),
            (include_bytes!("../../tests/fixtures/hangul-note-columns-each.hwp"), "each (HWP)"),
            (include_bytes!("../../tests/fixtures/hangul-note-columns-merged.hwpx"), "merged"),
            (include_bytes!("../../tests/fixtures/hangul-note-columns-right.hwpx"), "right"),
            (include_bytes!("../../tests/fixtures/hangul-note-columns-each-beneath.hwpx"), "each, beneath"),
            (include_bytes!("../../tests/fixtures/hangul-note-columns-merged-beneath.hwpx"), "merged, beneath"),
            (include_bytes!("../../tests/fixtures/hangul-note-columns-right-beneath.hwpx"), "right, beneath"),
        ];
        let expected = [EACH, EACH, MERGED, RIGHT, EACH_BENEATH, MERGED_BENEATH, RIGHT_BENEATH];
        let choices = [(0, false), (0, false), (1, false), (2, false), (0, true), (1, true), (2, true)];
        for (((bytes, what), pages), (placement, beneath)) in FILES.iter().zip(expected).zip(choices) {
            let hangul = open_document(bytes).unwrap();
            let shape = hangul.note_shape(0, false).unwrap();
            assert_eq!((shape.placement, shape.beneath_text), (placement, beneath), "{what}");
            assert_column_pages(&hangul, pages, &format!("Hangul's {what}"), 2.0);
        }
    }

    /// The same choices set by Jueony on a three-column section it made itself (no stored line
    /// positions, so the engine breaks every column): page 1 holds the lines Hangul puts there
    /// and the areas sit where Hangul draws them. The new notes take the 각주 style (9 pt, 130 %)
    /// as in Hangul, and a column's notes are reserved exactly (no page-level safety margin), so
    /// under 각 단 아래 the third column (one note) holds line 120 as in Hangul: its last line
    /// ends 0.6 px above the note area.
    #[test]
    fn footnote_column_placement_set_in_jueony_lays_out_like_hangul() {
        let page_one = |pages: &[(&'static [(u32, u32)], &'static [(f64, f64, f64, usize)])]| pages[0];
        let rest_merged: (&[(u32, u32)], &[(f64, f64, f64, usize)]) = (&[(115, 120)], &[]);
        let cases = [
            ((0, false), vec![page_one(EACH)]),
            ((1, false), vec![page_one(MERGED), rest_merged]),
            ((2, false), vec![page_one(RIGHT)]),
            ((0, true), vec![page_one(EACH_BENEATH)]),
            ((1, true), vec![page_one(MERGED_BENEATH), rest_merged]),
            ((2, true), vec![page_one(RIGHT_BENEATH)]),
        ];
        for ((placement, beneath), pages) in cases {
            let mut document = columns_with_notes(3);
            let mut shape = document.note_shape(0, false).unwrap();
            (shape.placement, shape.beneath_text) = (placement, beneath);
            document.set_note_shape(None, false, &shape).unwrap();
            assert_column_pages(&document, &pages, &format!("Jueony's ({placement}, {beneath})"), 2.0);
        }
    }

    /// 단 각주 위치 changed on Hangul's own file (stored line positions start every column at
    /// `vertpos` 0): Hangul re-breaks the columns with the new reservation (12-14: the same
    /// document saved under 전단 holds 38 lines in every column), and so does Jueony, the same
    /// as the file Hangul saved under the new placement. One undo brings back the old breaks.
    #[test]
    fn changing_the_column_placement_of_hanguls_file_rebreaks_the_columns() {
        let files: [(&[u8], &[(&[(u32, u32)], &[(f64, f64, f64, usize)])]); 3] = [
            (include_bytes!("../../tests/fixtures/hangul-note-columns-each.hwpx"), EACH),
            (include_bytes!("../../tests/fixtures/hangul-note-columns-merged.hwpx"), MERGED),
            (include_bytes!("../../tests/fixtures/hangul-note-columns-right.hwpx"), RIGHT),
        ];
        for (from, before) in files {
            for (placement, after) in [(0u8, EACH), (1, MERGED), (2, RIGHT)] {
                let mut document = open_document(from).unwrap();
                let mut shape = document.note_shape(0, false).unwrap();
                if shape.placement == placement {
                    continue;
                }
                let what = format!("{} → {placement}", shape.placement);
                let undo = document.checkpoint().unwrap();
                shape.placement = placement;
                assert!(document.set_note_shape(None, false, &shape).unwrap().changed);
                assert_column_pages(&document, after, &what, 2.0);
                document.restore_checkpoint(&undo).unwrap();
                assert_column_pages(&document, before, &format!("{what}, undone"), 2.0);
            }
        }
    }

    /// A new footnote is written in the 각주 style's paragraph and character shapes, not the
    /// body text's (Hangul 2024, 12-15: even after 15 pt bold text the note is 9 pt, not bold,
    /// 130 %, its line 900 high with 272 spacing, `paraPrIDRef`/`charPrIDRef` of 각주), and a
    /// later note follows the first one.
    #[test]
    fn a_new_footnote_takes_the_footnote_style_like_hangul() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "Alpha Beta" }).unwrap();
        document.add_body_note(TextPosition { paragraph, byte: "Alpha".len() }, BodyNoteKind::Footnote).unwrap();
        document.add_body_note(TextPosition { paragraph, byte: "Alpha Beta".len() }, BodyNoteKind::Footnote).unwrap();
        let model = document.inner.core.document();
        let style = model.doc_info.styles.iter().find(|style| style.local_name == "각주").unwrap();
        let notes: Vec<_> = model.sections[0].paragraphs[0].controls.iter().filter_map(|control| match control {
            ::rhwp::model::control::Control::Footnote(note) => note.paragraphs.first(),
            _ => None,
        }).collect();
        assert_eq!(notes.len(), 2);
        assert_eq!(model.doc_info.char_shapes[usize::from(style.char_shape_id)].base_size, 900);
        for note in notes {
            assert_eq!((note.para_shape_id, note.char_shapes[0].char_shape_id), (style.para_shape_id, u32::from(style.char_shape_id)));
            let line = &note.line_segs[0];
            assert_eq!((line.line_height, line.line_spacing), (900, 272), "Hangul's note line");
        }
    }

    /// Two columns (Hangul 2024, 각 단 아래): each column's notes sit under it with a 5 cm
    /// separator from its left edge, and only that column is shortened.
    #[test]
    fn footnotes_under_each_of_two_columns_like_hangul() {
        let document = open_document(include_bytes!("../../tests/fixtures/hangul-note-columns-two.hwpx")).unwrap();
        assert_column_pages(&document, &[
            (&[(1, 39), (40, 79)], &[(113.4, 974.0, 189.0, 2), (411.6, 990.0, 189.0, 1)]),
            (&[(80, 95), (96, 98)], &[(113.4, 990.0, 189.0, 1), (411.6, 990.0, 189.0, 1)]),
        ], "two columns", 2.0);
    }

    /// A Jueony-made section of `columns` columns 8 mm apart holding one-line paragraphs
    /// `Line 1` .. `Line 120` with footnotes on lines 3 and 6 and 100, as in Hangul's files but
    /// with no stored line positions, so the engine lays every line out itself.
    fn columns_with_notes(columns: u8) -> crate::Document {
        lines_with_notes(columns, 120, &[(3, "note a"), (6, "note b"), (100, "note c")])
    }

    /// A Jueony-made A4 section of `columns` columns (8 mm apart when several) holding one-line
    /// paragraphs `Line 1` .. `Line last` with a footnote after each line listed in `notes`.
    fn lines_with_notes(columns: u8, last: usize, notes: &[(usize, &str)]) -> crate::Document {
        let mut document = new_document(NewDocument::default()).unwrap();
        if columns > 1 {
            assert_eq!(document.set_section_columns(0, columns, crate::PageLength(2268)), Ok(true));
        }
        let core = &mut document.inner.core;
        for _ in 1..last {
            core.split_paragraph_native(0, 0, 0, None).unwrap();
        }
        for line in 1..=last {
            let text = format!("Line {line}");
            core.insert_text_native(0, line - 1, 0, &text).unwrap();
            if let Some(note) = notes.iter().find(|(at, _)| *at == line).map(|(_, note)| note) {
                let made: serde_json::Value = serde_json::from_str(&core.insert_footnote_native(0, line - 1, text.chars().count()).unwrap()).unwrap();
                let control = usize::try_from(made["controlIdx"].as_u64().unwrap()).unwrap();
                core.insert_text_in_footnote_native(0, line - 1, control, 0, 2, note).unwrap();
            }
        }
        document
    }

    type Pages = &'static [(&'static [(u32, u32)], &'static [(f64, f64, f64, usize)])];

    // Hangul 2024 (12-16, private COM instance): an A4 section in one column of one-line
    // paragraphs `Line 1` .. `Line 60` with one-line footnotes after the listed lines. Its page
    // images (CreatePageImage, 96 dpi): the body lines on each page and the separator (x, y,
    // length) with the number of note lines under it. The notes end at the body's bottom edge
    // (1009 px); a page holds 41 lines without notes, 40 with one note (0.6 px to spare), 39
    // with two and 37 with five, which is the body height less 구분선 위 850, 구분선 아래 567,
    // the note lines (900 each) and 각주 사이 283 between notes, with no other margin.
    const ONE_NOTE: Pages = &[(&[(1, 40)], &[(113.4, 990.0, 189.0, 1)]), (&[(41, 60)], &[])];
    const TWO_NOTES: Pages = &[(&[(1, 39)], &[(113.4, 974.0, 189.0, 2)]), (&[(40, 60)], &[])];
    /// Three notes (measured 12-16 after the others): 38 lines, the separator at 958 px.
    const THREE_NOTES: Pages = &[(&[(1, 38)], &[(113.4, 958.0, 189.0, 3)]), (&[(39, 60)], &[])];
    const FIVE_NOTES: Pages = &[(&[(1, 37)], &[(113.4, 926.0, 189.0, 5)]), (&[(38, 60)], &[])];
    /// A five-line note after line 3: its lines are 900 high and 272 apart.
    const LONG_NOTE: Pages = &[(&[(1, 37)], &[(113.4, 927.0, 189.0, 5)]), (&[(38, 60)], &[])];
    /// The only note after line 40: the line stays, the page is full with it.
    const NOTE_ON_LINE_40: Pages = &[(&[(1, 40)], &[(113.4, 990.0, 189.0, 1)]), (&[(41, 60)], &[])];
    /// The only note after line 41, the last line a page without notes holds: Hangul keeps the
    /// line on page 1 and puts its note on page 2.
    const NOTE_ON_LINE_41: Pages = &[(&[(1, 41)], &[]), (&[(42, 60)], &[(113.4, 990.0, 189.0, 1)])];

    fn single_column_cases() -> Vec<(&'static str, Vec<(usize, String)>, Pages)> {
        let long = vec!["word"; 70].join(" ");
        let notes = |lines: &[usize]| lines.iter().zip(["note a", "note b", "note c", "note d", "note e"]).map(|(at, note)| (*at, note.to_owned())).collect::<Vec<_>>();
        vec![
            ("one note", notes(&[3]), ONE_NOTE),
            ("two notes", notes(&[3, 6]), TWO_NOTES),
            ("three notes", notes(&[3, 6, 9]), THREE_NOTES),
            ("five notes", notes(&[3, 6, 9, 12, 15]), FIVE_NOTES),
            ("a note on line 40", notes(&[40]), NOTE_ON_LINE_40),
            ("a note on line 41", notes(&[41]), NOTE_ON_LINE_41),
            ("a five-line note", vec![(3, long)], LONG_NOTE),
        ]
    }

    /// Footnotes in one column reserve exactly what Hangul 2024 reserves: Hangul's own files
    /// draw the lines and separators of its page images.
    #[test]
    fn hanguls_single_column_footnote_pages_are_drawn_like_hangul() {
        let files: [(&[u8], &str, Pages); 7] = [
            (include_bytes!("../../tests/fixtures/hangul-note-single-one.hwpx"), "one note", ONE_NOTE),
            (include_bytes!("../../tests/fixtures/hangul-note-single-one.hwp"), "one note (HWP)", ONE_NOTE),
            (include_bytes!("../../tests/fixtures/hangul-note-single-two.hwpx"), "two notes", TWO_NOTES),
            (include_bytes!("../../tests/fixtures/hangul-note-single-three.hwpx"), "three notes", THREE_NOTES),
            (include_bytes!("../../tests/fixtures/hangul-note-single-five.hwpx"), "five notes", FIVE_NOTES),
            (include_bytes!("../../tests/fixtures/hangul-note-single-last-line.hwpx"), "a note on line 41", NOTE_ON_LINE_41),
            (include_bytes!("../../tests/fixtures/hangul-note-single-long.hwpx"), "a five-line note", LONG_NOTE),
        ];
        for (bytes, what, pages) in files {
            assert_column_pages(&open_document(bytes).unwrap(), pages, &format!("Hangul's {what}"), 2.0);
        }
    }

    /// The same documents made in Jueony (no stored line positions, the engine breaks every
    /// page): the pages hold the lines Hangul puts there. Before 12-16 a page with notes kept a
    /// 40 px safety margin, took back the empty footer band and left 4 px for drift, so one note
    /// left only 39 lines on the page.
    #[test]
    fn single_column_footnotes_made_in_jueony_fill_the_page_like_hangul() {
        for (what, notes, pages) in single_column_cases() {
            let notes: Vec<(usize, &str)> = notes.iter().map(|(at, note)| (*at, note.as_str())).collect();
            assert_column_pages(&lines_with_notes(1, 60, &notes), pages, &format!("Jueony's {what}"), 2.0);
        }
    }

    /// A Jueony-made A4 section in one column of one-line paragraphs `Line 1` .. `Line last`
    /// with a footnote of the given paragraphs after each line listed in `notes`.
    fn lines_with_long_notes(last: usize, notes: &[(usize, Vec<String>)]) -> crate::Document {
        columns_with_long_notes(1, last, notes)
    }

    /// `lines_with_long_notes` in a section of `columns` columns (8 mm apart when several).
    fn columns_with_long_notes(columns: u8, last: usize, notes: &[(usize, Vec<String>)]) -> crate::Document {
        let mut document = lines_with_notes(columns, last, &[]);
        let core = &mut document.inner.core;
        for (line, paragraphs) in notes {
            let text = format!("Line {line}");
            let made: serde_json::Value = serde_json::from_str(&core.insert_footnote_native(0, line - 1, text.chars().count()).unwrap()).unwrap();
            let control = usize::try_from(made["controlIdx"].as_u64().unwrap()).unwrap();
            for (index, paragraph) in paragraphs.iter().enumerate() {
                let start = if index == 0 { 2 } else { 0 };
                if index > 0 {
                    let previous = paragraphs[index - 1].chars().count() + if index == 1 { 2 } else { 0 };
                    core.split_paragraph_in_footnote_native(0, line - 1, control, index - 1, previous, None).unwrap();
                }
                core.insert_text_in_footnote_native(0, line - 1, control, index, start, paragraph).unwrap();
            }
        }
        document
    }

    // Hangul 2024 (12-16, private COM instance): the same A4 page of one-line paragraphs with
    // a long footnote on a line near the page bottom. Hangul keeps the line and as many of the
    // note's lines as fit under it on its page, and continues the rest at the bottom of the next
    // page under a separator of its own, before that page's own notes and without a number
    // (page images by CreatePageImage at 96 dpi; the separator moves up 15.6 px per note line).
    /// Ten one-line note paragraphs after line 34: nine on page 1, one on page 2.
    const SPLIT_34: Pages = &[(&[(1, 34)], &[(113.4, 865.0, 189.0, 9)]), (&[(35, 60)], &[(113.4, 990.0, 189.0, 1)])];
    /// After line 38: three and seven.
    const SPLIT_38: Pages = &[(&[(1, 38)], &[(113.4, 958.0, 189.0, 3)]), (&[(39, 60)], &[(113.4, 896.0, 189.0, 7)])];
    /// After line 40: one and nine.
    const SPLIT_40: Pages = &[(&[(1, 40)], &[(113.4, 990.0, 189.0, 1)]), (&[(41, 60)], &[(113.4, 865.0, 189.0, 9)])];
    /// Three paragraphs after line 39: two and one.
    const SPLIT_THREE_39: Pages = &[(&[(1, 39)], &[(113.4, 974.0, 189.0, 2)]), (&[(40, 60)], &[(113.4, 990.0, 189.0, 1)])];
    /// One paragraph of nine lines after line 38: its lines split three and six.
    const SPLIT_WRAP: Pages = &[(&[(1, 38)], &[(113.4, 958.0, 189.0, 3)]), (&[(39, 60)], &[(113.4, 911.0, 189.0, 6)])];
    /// A hundred lines, ten paragraphs after line 38 and a one-line note after line 45: page 2
    /// holds the seven continued lines and then note 2, and 34 body lines.
    const SPLIT_CONTINUED: Pages = &[
        (&[(1, 38)], &[(113.4, 958.0, 189.0, 3)]),
        (&[(39, 72)], &[(113.4, 880.0, 189.0, 8)]),
        (&[(73, 100)], &[]),
    ];

    fn split_note_cases() -> Vec<(&'static str, usize, Vec<(usize, Vec<String>)>, Pages)> {
        let ten = |line: usize, count: usize| (line, (1..=count).map(|k| format!("Note {line}-{k}")).collect::<Vec<_>>());
        let wrap = vec![vec!["word"; 140].join(" ")];
        vec![
            ("ten after line 34", 60, vec![ten(34, 10)], SPLIT_34),
            ("ten after line 38", 60, vec![ten(38, 10)], SPLIT_38),
            ("ten after line 40", 60, vec![ten(40, 10)], SPLIT_40),
            ("three after line 39", 60, vec![ten(39, 3)], SPLIT_THREE_39),
            ("a nine-line paragraph after line 38", 60, vec![(38, wrap)], SPLIT_WRAP),
            ("a continued note before note 2", 100, vec![ten(38, 10), ten(45, 1)], SPLIT_CONTINUED),
        ]
    }

    /// Hangul's own files with a footnote split across two pages are drawn as Hangul draws them.
    #[test]
    fn hanguls_long_footnotes_continue_on_the_next_page() {
        let files: [(&[u8], &str, Pages); 7] = [
            (include_bytes!("../../tests/fixtures/hangul-note-split-34.hwpx"), "ten after line 34", SPLIT_34),
            (include_bytes!("../../tests/fixtures/hangul-note-split-38.hwpx"), "ten after line 38", SPLIT_38),
            (include_bytes!("../../tests/fixtures/hangul-note-split-38.hwp"), "ten after line 38 (HWP)", SPLIT_38),
            (include_bytes!("../../tests/fixtures/hangul-note-split-40.hwpx"), "ten after line 40", SPLIT_40),
            (include_bytes!("../../tests/fixtures/hangul-note-split-three-39.hwpx"), "three after line 39", SPLIT_THREE_39),
            (include_bytes!("../../tests/fixtures/hangul-note-split-wrap.hwpx"), "a nine-line paragraph", SPLIT_WRAP),
            (include_bytes!("../../tests/fixtures/hangul-note-split-continued.hwpx"), "a continued note", SPLIT_CONTINUED),
        ];
        for (bytes, what, pages) in files {
            assert_column_pages(&open_document(bytes).unwrap(), pages, &format!("Hangul's {what}"), 2.0);
        }
    }

    /// The same documents made in Jueony: a footnote that does not fit under its line is split
    /// by lines like Hangul's, not moved whole to the next page (before 12-16 it was moved whole
    /// when it lacked more than 4 px, and kept whole over the body bottom otherwise).
    #[test]
    fn long_footnotes_made_in_jueony_continue_on_the_next_page_like_hangul() {
        for (what, last, notes, pages) in split_note_cases() {
            assert_column_pages(&lines_with_long_notes(last, &notes), pages, &format!("Jueony's {what}"), 2.0);
        }
    }

    // Hangul 2024 (12-16, private COM instance): an A4 section in three columns (8 mm apart) of
    // one-line paragraphs `Line 1` .. `Line 150` with a footnote of ten one-line paragraphs after
    // line 36 (column 1), 78 (column 2) or 116 (column 3), under each 단 각주 위치 (set by
    // replacing `Place` in the document's HWPML text). Page images by CreatePageImage at 96 dpi.
    // 각 단 아래: the line stays at the foot of its column with as many note lines as fit under
    // it, and the rest continue under the next column (the next page's first column after the
    // last column) under a separator of their own; that column holds as many lines as its
    // continued notes leave.
    const SPLIT_EACH_36: Pages = &[
        (&[(1, 36), (37, 73), (74, 114)], &[(113.4, 911.0, 168.8, 6), (312.0, 943.0, 168.8, 4)]),
        (&[(115, 150)], &[]),
    ];
    const SPLIT_EACH_78: Pages = &[
        (&[(1, 41), (42, 78), (79, 115)], &[(312.0, 927.0, 168.8, 5), (510.6, 927.0, 168.8, 5)]),
        (&[(116, 150)], &[]),
    ];
    const SPLIT_EACH_116: Pages = &[
        (&[(1, 41), (42, 82), (83, 116)], &[(510.6, 865.0, 168.8, 9)]),
        (&[(117, 150)], &[(113.4, 990.0, 168.8, 1)]),
    ];
    /// 전단: the page's area spans all columns and shortens each of them. A note that fits on
    /// the page stays whole; after line 116 only two of its lines fit with the line still on the
    /// page (39 lines a column), and the other eight continue on page 2.
    const SPLIT_MERGED_36: Pages = &[
        (&[(1, 33), (34, 66), (67, 99)], &[(113.4, 849.0, 189.0, 10)]),
        (&[(100, 140), (141, 150)], &[]),
    ];
    const SPLIT_MERGED_116: Pages = &[
        (&[(1, 39), (40, 78), (79, 117)], &[(113.4, 974.0, 189.0, 2)]),
        (&[(118, 150)], &[(113.4, 880.0, 189.0, 8)]),
    ];
    /// 오른쪽 단 아래: a note met in an earlier column goes whole under the right column, which
    /// it shortens; after line 116 (in the right column) nine lines fit and the last one
    /// continues under page 2's right column, although that page's text fills only column 1.
    const SPLIT_RIGHT_36: Pages = &[
        (&[(1, 41), (42, 82), (83, 115)], &[(510.6, 849.0, 168.8, 10)]),
        (&[(116, 150)], &[]),
    ];
    const SPLIT_RIGHT_116: Pages = &[
        (&[(1, 41), (42, 82), (83, 116)], &[(510.6, 865.0, 168.8, 9)]),
        (&[(117, 150)], &[(510.6, 990.0, 168.8, 1)]),
    ];
    /// Two columns, `Line 1` .. `Line 110`, ten note lines after line 36.
    const SPLIT_TWO_EACH: Pages = &[
        (&[(1, 36), (37, 73)], &[(113.4, 911.0, 189.0, 6), (411.6, 943.0, 189.0, 4)]),
        (&[(74, 110)], &[]),
    ];
    const SPLIT_TWO_RIGHT: Pages = &[
        (&[(1, 41), (42, 74)], &[(411.6, 849.0, 189.0, 10)]),
        (&[(75, 110)], &[]),
    ];

    /// (what, columns, placement, last line, anchor line, Hangul's pages).
    fn column_split_cases() -> [(&'static str, u8, u8, usize, usize, Pages); 9] {
        [
            ("three columns, each, after line 36", 3, 0, 150, 36, SPLIT_EACH_36),
            ("three columns, each, after line 78", 3, 0, 150, 78, SPLIT_EACH_78),
            ("three columns, each, after line 116", 3, 0, 150, 116, SPLIT_EACH_116),
            ("three columns, merged, after line 36", 3, 1, 150, 36, SPLIT_MERGED_36),
            ("three columns, merged, after line 116", 3, 1, 150, 116, SPLIT_MERGED_116),
            ("three columns, right, after line 36", 3, 2, 150, 36, SPLIT_RIGHT_36),
            ("three columns, right, after line 116", 3, 2, 150, 116, SPLIT_RIGHT_116),
            ("two columns, each, after line 36", 2, 0, 110, 36, SPLIT_TWO_EACH),
            ("two columns, right, after line 36", 2, 2, 110, 36, SPLIT_TWO_RIGHT),
        ]
    }

    /// Hangul's own files with a long footnote in several columns are drawn as Hangul draws them.
    #[test]
    fn hanguls_long_footnotes_in_columns_continue_like_hangul() {
        let files: [&[u8]; 9] = [
            include_bytes!("../../tests/fixtures/hangul-note-split-columns-36-each.hwpx"),
            include_bytes!("../../tests/fixtures/hangul-note-split-columns-78-each.hwpx"),
            include_bytes!("../../tests/fixtures/hangul-note-split-columns-116-each.hwpx"),
            include_bytes!("../../tests/fixtures/hangul-note-split-columns-36-merged.hwpx"),
            include_bytes!("../../tests/fixtures/hangul-note-split-columns-116-merged.hwpx"),
            include_bytes!("../../tests/fixtures/hangul-note-split-columns-36-right.hwpx"),
            include_bytes!("../../tests/fixtures/hangul-note-split-columns-116-right.hwpx"),
            include_bytes!("../../tests/fixtures/hangul-note-split-two-columns-each.hwpx"),
            include_bytes!("../../tests/fixtures/hangul-note-split-two-columns-right.hwpx"),
        ];
        for (bytes, (what, _, placement, _, _, pages)) in files.into_iter().zip(column_split_cases()) {
            let document = open_document(bytes).unwrap();
            assert_eq!(document.note_shape(0, false).unwrap().placement, placement, "{what}");
            assert_column_pages(&document, pages, &format!("Hangul's {what}"), 2.0);
        }
    }

    /// The same documents made in Jueony (no stored line positions): the long note is split and
    /// continued where Hangul splits and continues it, for every 단 각주 위치.
    #[test]
    fn long_footnotes_in_columns_made_in_jueony_continue_like_hangul() {
        for (what, columns, placement, last, anchor, pages) in column_split_cases() {
            let note = (anchor, (1..=10).map(|k| format!("Note {anchor}-{k}")).collect::<Vec<_>>());
            let mut document = columns_with_long_notes(columns, last, &[note]);
            if placement != 0 {
                let mut shape = document.note_shape(0, false).unwrap();
                shape.placement = placement;
                document.set_note_shape(None, false, &shape).unwrap();
            }
            assert_column_pages(&document, pages, &format!("Jueony's {what}"), 2.0);
        }
    }

    /// 구분선 위·구분선 아래·각주 사이 changed on Hangul's own file (its stored line positions
    /// break page 1 after line 39): Hangul breaks the pages again with the new reservation
    /// (12-16: 구분선 위 10 mm leaves 38 lines, 구분선 아래 10 mm 37, 구분선 위 1 mm with 각주
    /// 사이 5 mm 38, 구분선 위 1 mm alone 39), and so does Jueony. One undo brings back the
    /// stored breaks. A Jueony-made document breaks the same way.
    #[test]
    fn changing_only_the_note_spacings_rebreaks_the_pages_like_hangul() {
        const HANGUL: &[u8] = include_bytes!("../../tests/fixtures/hangul-note-single-two.hwpx");
        // (구분선 위, 구분선 아래, 각주 사이) and Hangul's last line and separator y on page 1.
        let cases: [((i16, i16, u16), u32, f64); 4] = [((2834, 567, 283), 38, 974.0), ((850, 2834, 283), 37, 944.0), ((283, 566, 1417), 38, 959.0), ((283, 567, 283), 39, 974.0)];
        for ((above, below, between), last, y) in cases {
            for hanguls in [true, false] {
                let mut document = if hanguls { open_document(HANGUL).unwrap() } else { lines_with_notes(1, 60, &[(3, "note a"), (6, "note b")]) };
                let what = format!("{} file with ({above}, {below}, {between})", if hanguls { "Hangul's" } else { "Jueony's" });
                assert_column_pages(&document, TWO_NOTES, &format!("{what}, before"), 2.0);
                let undo = document.checkpoint().unwrap();
                let mut shape = document.note_shape(0, false).unwrap();
                (shape.above, shape.below, shape.between) = (above, below, between);
                assert!(document.set_note_shape(None, false, &shape).unwrap().changed);
                let pages = column_pages(&document);
                assert_eq!(pages.len(), 2, "{what}: {pages:?}");
                assert_eq!((pages[0].columns.as_slice(), pages[1].columns.as_slice()), (&[(1, last)][..], &[(last + 1, 60)][..]), "{what}: {pages:?}");
                assert_eq!(pages[0].areas.len(), 1, "{what}: {pages:?}");
                assert!((pages[0].areas[0].1 - y).abs() < 2.0 && pages[0].areas[0].3.len() == 2, "{what}: {pages:?}");
                document.restore_checkpoint(&undo).unwrap();
                assert_column_pages(&document, TWO_NOTES, &format!("{what}, undone"), 2.0);
            }
        }
    }

    /// 구분선 길이 like Hangul 2024 (12-16): an area across the page (one column, or 전단 in
    /// several) measures 단 너비의 1/3 and 단 너비 on the body width (189 px and 567 px on A4),
    /// an area under a column (각 단 아래, 오른쪽 단 아래) on that column's width (56 px and
    /// 169 px in three columns, where 5 cm is cut to the column's 169 px); 2 cm is 76 px.
    #[test]
    fn the_separator_length_follows_the_area_it_is_drawn_in_like_hangul() {
        let lengths = |document: &mut crate::Document, placement: u8, length: i32| {
            let mut shape = document.note_shape(0, false).unwrap();
            (shape.placement, shape.separator_length) = (placement, length);
            document.set_note_shape(None, false, &shape).unwrap();
            column_pages(document)[0].areas.iter().map(|area| area.2).collect::<Vec<f64>>()
        };
        let mut one = open_document(include_bytes!("../../tests/fixtures/hangul-note-single-two.hwpx")).unwrap();
        for (length, hangul) in [(-1, 189.0), (-2, 75.6), (-3, 189.0), (-4, 566.9)] {
            let found = lengths(&mut one, 0, length);
            assert!(found.len() == 1 && (found[0] - hangul).abs() < 2.0, "one column, {length}: {found:?}");
        }
        let mut three = open_document(include_bytes!("../../tests/fixtures/hangul-note-columns-each.hwpx")).unwrap();
        let cases: [(u8, i32, &[f64]); 10] = [
            (0, -1, &[168.8, 168.8]), (0, -2, &[75.6, 75.6]), (0, -3, &[56.3, 56.3]), (0, -4, &[168.8, 168.8]),
            (1, -1, &[189.0]), (1, -3, &[189.0]), (1, -4, &[566.9]),
            (2, -1, &[168.8]), (2, -3, &[56.3]), (2, -4, &[168.8]),
        ];
        for (placement, length, hangul) in cases {
            let found = lengths(&mut three, placement, length);
            assert_eq!(found.len(), hangul.len(), "three columns, {placement}, {length}: {found:?}");
            assert!(found.iter().zip(hangul).all(|(got, want)| (got - want).abs() < 2.0), "three columns, {placement}, {length}: {found:?}");
        }
    }

    // Hangul 2024 (12-16): five one-line paragraphs in one column, then a 다단 설정 나누기 into
    // two columns (새 다단으로) holding `Line 6` .. `Line 90` with footnotes after lines 10 and
    // 60. The two-column zone starts 500 HWPUNIT under the first zone and each of its columns
    // holds 36 lines without notes; a note under a column leaves it 34 (각 단 아래), both notes
    // under the right column leave it 33 (오른쪽 단 아래).
    const ZONES_EACH: Pages = &[
        (&[(1, 5), (6, 39), (40, 73)], &[(113.4, 990.0, 189.0, 1), (412.0, 990.0, 189.0, 1)]),
        (&[(74, 90)], &[]),
    ];
    const ZONES_RIGHT: Pages = &[(&[(1, 5), (6, 41), (42, 74)], &[(412.0, 974.0, 189.0, 2)]), (&[(75, 90)], &[])];
    /// With a footnote after line 2 as well: Hangul starts the two-column zone on page 2, since
    /// the first zone's note area sits at the foot of page 1.
    const ZONES_AFTER_NOTE: Pages = &[
        (&[(1, 5)], &[(113.4, 990.0, 189.0, 1)]),
        (&[(6, 45), (46, 85)], &[(113.4, 990.0, 189.0, 1), (412.0, 990.0, 189.0, 1)]),
        (&[(86, 90)], &[]),
    ];

    /// A page whose column count changes (다단 설정 나누기): the notes of its last zone sit
    /// under that zone's columns as on any page of several columns, and a zone that follows
    /// footnotes starts on the next page, as in Hangul 2024's files.
    #[test]
    fn footnotes_on_a_page_of_two_column_zones_like_hangul() {
        let files: [(&[u8], &str, Pages); 3] = [
            (include_bytes!("../../tests/fixtures/hangul-note-zones-each.hwpx"), "each", ZONES_EACH),
            (include_bytes!("../../tests/fixtures/hangul-note-zones-right.hwpx"), "right", ZONES_RIGHT),
            (include_bytes!("../../tests/fixtures/hangul-note-zones-after-note.hwpx"), "after a note", ZONES_AFTER_NOTE),
        ];
        for (bytes, what, pages) in files {
            assert_column_pages(&open_document(bytes).unwrap(), pages, &format!("Hangul's zones, {what}"), 2.0);
        }
        // 오른쪽 단 아래 set on the 각 단 아래 file breaks the columns again: both notes go under
        // the right column where Hangul draws them and only that column is shortened (33 lines
        // as in Hangul). The zones now start 1134 HWPUNIT apart as in Hangul (12-16), but the fit on
        // the file's stored lines keeps its 4 px drift margin, so the left column still holds 35
        // lines where Hangul's holds 36 (3 px to spare).
        let mut document = open_document(files[0].0).unwrap();
        let mut shape = document.note_shape(0, false).unwrap();
        shape.placement = 2;
        assert!(document.set_note_shape(None, false, &shape).unwrap().changed);
        let pages = column_pages(&document);
        assert_eq!(pages[0].columns, [(1, 5), (6, 40), (41, 73)], "zones, each → right: {pages:?}");
        let areas: Vec<_> = pages[0].areas.iter().map(|area| (area.0.round(), area.1.round(), area.2.round(), area.3.len())).collect();
        assert_eq!(areas, [(412.0, 973.0, 189.0, 2)], "zones, each → right: {pages:?}");
    }

    /// Writes what the engine draws for the single-column cases to the file named by
    /// `JUEONY_WG_PROBE_OUT` (the files in `JUEONY_VO_PROBE` too); does nothing without it.
    #[test]
    fn probe_single_column_notes() {
        use std::fmt::Write as _;
        let Ok(out) = std::env::var("JUEONY_WG_PROBE_OUT") else { return };
        let mut text = String::new();
        let mut dump = |name: &str, document: &crate::Document| {
            writeln!(text, "== {name}").unwrap();
            for (index, page) in column_pages(document).iter().enumerate() {
                writeln!(text, "  page {index}: {:?}", page.columns).unwrap();
                for area in &page.areas {
                    writeln!(text, "    area sep x={:.1} y={:.1} len={:.1} {} lines", area.0, area.1, area.2, area.3.len()).unwrap();
                }
            }
        };
        for (name, notes, _) in single_column_cases() {
            let notes: Vec<(usize, &str)> = notes.iter().map(|(at, note)| (*at, note.as_str())).collect();
            dump(&format!("fresh {name}"), &lines_with_notes(1, 60, &notes));
        }
        for (above, below, between) in [(2834, 567, 283), (850, 2834, 283), (283, 566, 1417), (283, 567, 283)] {
            for hanguls in [true, false] {
                let mut document = if hanguls { open_document(include_bytes!("../../tests/fixtures/hangul-note-single-two.hwpx")).unwrap() } else { lines_with_notes(1, 60, &[(3, "note a"), (6, "note b")]) };
                let mut shape = document.note_shape(0, false).unwrap();
                (shape.above, shape.below, shape.between) = (above, below, between);
                document.set_note_shape(None, false, &shape).unwrap();
                dump(&format!("spacing ({above}, {below}, {between}) hangul={hanguls}"), &document);
            }
        }
        let mut paths: Vec<String> = std::env::var("JUEONY_VO_PROBE").map(|list| list.split(';').map(str::to_owned).collect()).unwrap_or_default();
        if let Ok(list) = std::fs::read_to_string(format!("{out}.list")) {
            paths.extend(list.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_owned));
        }
        for path in &paths {
            let mut document = open_document(&std::fs::read(path).unwrap()).unwrap();
            dump(path, &document);
            let mut shape = document.note_shape(0, false).unwrap();
            for placement in [0, 1, 2] {
                if shape.placement != placement && document.section_columns(0).is_ok() && path.contains("D2-") {
                    shape.placement = placement;
                    document.set_note_shape(None, false, &shape).unwrap();
                    dump(&format!("{path} → placement {placement}"), &document);
                }
            }
        }
        std::fs::write(out, text).unwrap();
    }

    #[test]
    #[ignore]
    fn probe_fresh_column_notes() {
        for (placement, beneath) in [(0, false), (1, false), (2, false), (0, true), (1, true), (2, true)] {
            let mut document = columns_with_notes(3);
            let mut shape = document.note_shape(0, false).unwrap();
            (shape.placement, shape.beneath_text) = (placement, beneath);
            document.set_note_shape(None, false, &shape).unwrap();
            eprintln!("== fresh {placement} {beneath}");
            for (index, page) in column_pages(&document).iter().enumerate() {
                eprintln!("  page {index}: {:?}", page.columns);
                for area in &page.areas {
                    eprintln!("    area sep x={:.1} y={:.1} len={:.1} {:?}", area.0, area.1, area.2, area.3);
                }
            }
        }
    }

    // Hangul 2024 (12-17, private COM instance): the same A4 sections in three (and two) columns
    // with a footnote of 60 or 100 one-line paragraphs after line 36, two ten-line notes after
    // lines 36 and 73, and a ten-line note in the middle of a wrapped paragraph. Page images by
    // CreatePageImage at 96 dpi. A continued note that does not fit the next column fills it (55
    // note lines, no body text) and goes on under the column after it; 54 lines leave room for
    // one body line. 오른쪽 단 아래 fills the right column with the note met in column 1 and
    // continues it under page 2's right column.
    const LONG_EACH_60: Pages = &[
        (&[(1, 36), (37, 37), (38, 78)], &[(113.4, 911.0, 168.8, 6), (312.0, 161.0, 168.8, 54)]),
        (&[(79, 119), (120, 150)], &[]),
    ];
    const LONG_RIGHT_60: Pages = &[
        (&[(1, 41), (42, 82)], &[(510.6, 146.0, 168.8, 55)]),
        (&[(83, 123), (124, 150)], &[(510.6, 927.0, 168.8, 5)]),
    ];
    const LONG_EACH_100: Pages = &[
        (&[(1, 36), (37, 48)], &[(113.4, 911.0, 168.8, 6), (312.0, 146.0, 168.8, 55), (510.6, 396.0, 168.8, 39)]),
        (&[(49, 89), (90, 130), (131, 150)], &[]),
    ];
    const LONG_RIGHT_100: Pages = &[
        (&[(1, 41), (42, 82)], &[(510.6, 146.0, 168.8, 55)]),
        (&[(83, 123), (124, 150)], &[(510.6, 302.0, 168.8, 45)]),
    ];
    const LONG_TWO_EACH_60: Pages = &[
        (&[(1, 36), (37, 37)], &[(113.4, 911.0, 189.0, 6), (411.6, 161.0, 189.0, 54)]),
        (&[(38, 78), (79, 110)], &[]),
    ];
    const LONG_TWO_RIGHT_60: Pages = &[
        (&[(1, 41)], &[(411.6, 146.0, 189.0, 55)]),
        (&[(42, 82), (83, 110)], &[(411.6, 927.0, 189.0, 5)]),
    ];
    const LONG_TWO_EACH_100: Pages = &[
        (&[(1, 36)], &[(113.4, 911.0, 189.0, 6), (411.6, 146.0, 189.0, 55)]),
        (&[(37, 48), (49, 89)], &[(113.4, 396.0, 189.0, 39)]),
        (&[(90, 110)], &[]),
    ];
    /// Two notes split on one page: the rest of note 1 (4 lines) and the first line of note 2
    /// under column 2, the other 9 lines of note 2 under column 3.
    const TWO_SPLITS_EACH: Pages = &[
        (&[(1, 36), (37, 73), (74, 107)], &[(113.4, 911.0, 168.8, 6), (312.0, 927.0, 168.8, 5), (510.6, 865.0, 168.8, 9)]),
        (&[(108, 148), (149, 150)], &[]),
    ];
    /// `Line 30` goes on with 60 words (twelve lines in a column) and carries the note after
    /// word 25 (its fifth line) or 40 (its eighth): column 1 ends with that line and the rest of
    /// the paragraph starts column 2, as if the line were a one-line paragraph.
    const MIDDLE_LINE_EACH: Pages = &[
        (&[(1, 29), (31, 63), (64, 104)], &[(113.4, 865.0, 168.8, 9), (312.0, 990.0, 168.8, 1)]),
        (&[(105, 145), (146, 150)], &[]),
    ];
    const LATER_LINE_EACH: Pages = &[
        (&[(1, 29), (31, 63), (64, 104)], &[(113.4, 927.0, 168.8, 5), (312.0, 927.0, 168.8, 5)]),
        (&[(105, 145), (146, 150)], &[]),
    ];
    const MIDDLE_LINE_RIGHT: Pages = &[
        (&[(1, 29), (31, 71), (72, 104)], &[(510.6, 849.0, 168.8, 10)]),
        (&[(105, 145), (146, 150)], &[]),
    ];

    /// Hangul's own files of those notes continued past a whole column are drawn as Hangul draws
    /// them: their note lines restart at 0 twice (100 lines), the right column's note is stored
    /// whole after column 1, and the columns full of notes hold no body line.
    #[test]
    fn hanguls_longer_footnotes_in_columns_continue_like_hangul() {
        let files: [(&[u8], &str, u8, Pages); 6] = [
            (include_bytes!("../../tests/fixtures/hangul-note-split-columns-60-each.hwpx"), "three columns, each, 60 lines", 0, LONG_EACH_60),
            (include_bytes!("../../tests/fixtures/hangul-note-split-columns-60-right.hwpx"), "three columns, right, 60 lines", 2, LONG_RIGHT_60),
            (include_bytes!("../../tests/fixtures/hangul-note-split-columns-100-each.hwpx"), "three columns, each, 100 lines", 0, LONG_EACH_100),
            (include_bytes!("../../tests/fixtures/hangul-note-split-columns-100-right.hwpx"), "three columns, right, 100 lines", 2, LONG_RIGHT_100),
            (include_bytes!("../../tests/fixtures/hangul-note-split-two-columns-60-right.hwpx"), "two columns, right, 60 lines", 2, LONG_TWO_RIGHT_60),
            (include_bytes!("../../tests/fixtures/hangul-note-split-two-columns-100-each.hwpx"), "two columns, each, 100 lines", 0, LONG_TWO_EACH_100),
        ];
        for (bytes, what, placement, pages) in files {
            let document = open_document(bytes).unwrap();
            assert_eq!(document.note_shape(0, false).unwrap().placement, placement, "{what}");
            assert_column_pages(&document, pages, &format!("Hangul's {what}"), 2.0);
        }
    }

    /// Long footnotes in several columns that Hangul 2024 continued past a whole column, split
    /// twice on one page or anchored in the middle of a wrapped paragraph: Jueony-made documents
    /// (no stored line positions) draw the pages Hangul draws, the first column's body lines
    /// counted too (34 and 37 lines with the wrapped paragraph).
    #[test]
    fn longer_footnotes_in_columns_made_in_jueony_continue_like_hangul() {
        let cases: [(&str, u8, u8, usize, Vec<(usize, usize)>, Vec<(usize, usize, usize)>, Pages); 11] = [
            ("three columns, each, 60 lines", 3, 0, 150, vec![(36, 60)], vec![], LONG_EACH_60),
            ("three columns, right, 60 lines", 3, 2, 150, vec![(36, 60)], vec![], LONG_RIGHT_60),
            ("three columns, each, 100 lines", 3, 0, 150, vec![(36, 100)], vec![], LONG_EACH_100),
            ("three columns, right, 100 lines", 3, 2, 150, vec![(36, 100)], vec![], LONG_RIGHT_100),
            ("two columns, each, 60 lines", 2, 0, 110, vec![(36, 60)], vec![], LONG_TWO_EACH_60),
            ("two columns, right, 60 lines", 2, 2, 110, vec![(36, 60)], vec![], LONG_TWO_RIGHT_60),
            ("two columns, each, 100 lines", 2, 0, 110, vec![(36, 100)], vec![], LONG_TWO_EACH_100),
            ("three columns, each, notes after lines 36 and 73", 3, 0, 150, vec![(36, 10), (73, 10)], vec![], TWO_SPLITS_EACH),
            ("three columns, each, a note on the fifth line of a paragraph", 3, 0, 150, vec![(30, 10)], vec![(30, 60, 25)], MIDDLE_LINE_EACH),
            ("three columns, each, a note on the eighth line of a paragraph", 3, 0, 150, vec![(30, 10)], vec![(30, 60, 40)], LATER_LINE_EACH),
            ("three columns, right, a note on the fifth line of a paragraph", 3, 2, 150, vec![(30, 10)], vec![(30, 60, 25)], MIDDLE_LINE_RIGHT),
        ];
        for (what, columns, placement, last, notes, wraps, pages) in cases {
            let mut document = columns_with_wrapped_notes(columns, last, &notes, &wraps);
            if placement != 0 {
                let mut shape = document.note_shape(0, false).unwrap();
                shape.placement = placement;
                document.set_note_shape(None, false, &shape).unwrap();
            }
            assert_column_pages(&document, pages, &format!("Jueony's {what}"), 2.0);
            if !wraps.is_empty() && placement == 0 {
                let first = column_line_counts(&document)[0][0];
                assert_eq!(first, if wraps[0].2 == 25 { 34 } else { 37 }, "Jueony's {what}: column 1 lines");
            }
        }
    }

    /// A Jueony-made section like `columns_with_long_notes` whose listed lines go on with
    /// `words` words `w1` .. and carry their note after word `at` (or at the paragraph end).
    fn columns_with_wrapped_notes(columns: u8, last: usize, notes: &[(usize, usize)], wraps: &[(usize, usize, usize)]) -> crate::Document {
        let mut document = lines_with_notes(columns, last, &[]);
        let core = &mut document.inner.core;
        for &(line, words, _) in wraps {
            let tail: String = (1..=words).map(|k| format!(" w{k}")).collect();
            core.insert_text_native(0, line - 1, format!("Line {line}").chars().count(), &tail).unwrap();
        }
        for &(line, count) in notes {
            let mut at = format!("Line {line}").chars().count();
            if let Some(&(_, words, after)) = wraps.iter().find(|wrap| wrap.0 == line) {
                at += (1..=after.min(words)).map(|k| format!(" w{k}").chars().count()).sum::<usize>();
            }
            let made: serde_json::Value = serde_json::from_str(&core.insert_footnote_native(0, line - 1, at).unwrap()).unwrap();
            let control = usize::try_from(made["controlIdx"].as_u64().unwrap()).unwrap();
            let paragraphs: Vec<String> = (1..=count).map(|k| format!("Note {line}-{k}")).collect();
            for (index, paragraph) in paragraphs.iter().enumerate() {
                let start = if index == 0 { 2 } else { 0 };
                if index > 0 {
                    let previous = paragraphs[index - 1].chars().count() + if index == 1 { 2 } else { 0 };
                    core.split_paragraph_in_footnote_native(0, line - 1, control, index - 1, previous, None).unwrap();
                }
                core.insert_text_in_footnote_native(0, line - 1, control, index, start, paragraph).unwrap();
            }
        }
        document
    }

    /// Per page, per column (left to right): how many text lines the column draws.
    fn column_line_counts(document: &crate::Document) -> Vec<Vec<usize>> {
        use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
        fn count(node: &RenderNode) -> usize {
            if let RenderNodeType::TextLine(_) = &node.node_type {
                return 1;
            }
            node.children.iter().map(count).sum()
        }
        fn columns(node: &RenderNode, out: &mut Vec<(f64, usize)>) {
            if let RenderNodeType::Column(_) = &node.node_type {
                out.push((node.bbox.x, count(node)));
                return;
            }
            for child in &node.children {
                columns(child, out);
            }
        }
        (0..document.inner.core.page_count()).map(|page| {
            let tree = document.inner.core.build_page_render_tree(page).unwrap();
            let mut found = Vec::new();
            columns(&tree.root, &mut found);
            found.sort_by(|a, b| a.0.total_cmp(&b.0));
            found.into_iter().map(|(_, lines)| lines).filter(|lines| *lines > 0).collect()
        }).collect()
    }

    #[test]
    #[ignore]
    fn probe_column_notes() {
        let list = std::env::var("JUEONY_VO_PROBE").unwrap();
        let base = list.split(';').next().unwrap().to_owned();
        for path in list.split(';') {
            let mut document = open_document(&std::fs::read(path).unwrap()).unwrap();
            if std::env::var("JUEONY_VO_SET").is_ok() {
                let shape = document.note_shape(0, false).unwrap();
                document = open_document(&std::fs::read(&base).unwrap()).unwrap();
                document.set_note_shape(None, false, &shape).unwrap();
            }
            eprintln!("== {path} {:?}", document.note_shape(0, false).map(|shape| (shape.placement, shape.beneath_text)));
            for (index, page) in column_pages(&document).iter().enumerate() {
                eprintln!("  page {index}: {:?}", page.columns);
                for area in &page.areas {
                    eprintln!("    area sep x={:.1} y={:.1} len={:.1} {:?}", area.0, area.1, area.2, area.3);
                }
            }
        }
    }
}
