//! 양식 개체 (Hangul form objects): inserting one at a body caret, and listing those on a page
//! so the editor can draw them as Hangul does.

use ::rhwp::model::control::{Control, FormObject, FormType};
use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

use super::{page_rect, typable_paragraph, EngineDocument};
use crate::{AppliedEdit, EditDocumentError, FormMark, TextPosition};

/// The kinds in Hangul's 양식 개체 menu order: 명령 단추, 선택 상자, 콤보 상자, 라디오 단추, 입력 상자.
fn form_type(kind: u8) -> Option<FormType> {
    Some(match kind {
        0 => FormType::PushButton,
        1 => FormType::CheckBox,
        2 => FormType::ComboBox,
        3 => FormType::RadioButton,
        4 => FormType::Edit,
        _ => return None,
    })
}

fn kind_of(form_type: FormType) -> u8 {
    match form_type {
        FormType::PushButton => 0,
        FormType::CheckBox => 1,
        FormType::ComboBox => 2,
        FormType::RadioButton => 3,
        FormType::Edit => 4,
    }
}

/// Hangul 2024's default size (HWPUNIT), name stem and caption stem for a new form object,
/// as measured beside Hangul on the same page.
fn defaults(form_type: FormType) -> (u32, u32, &'static str, &'static str) {
    match form_type {
        FormType::PushButton => (7200, 1800, "PushButton", "명령 단추"),
        FormType::CheckBox => (9600, 1600, "CheckBox", "선택 상자"),
        FormType::ComboBox => (9500, 1600, "ComboBox", ""),
        FormType::RadioButton => (9600, 1600, "RadioButton", "라디오 단추"),
        FormType::Edit => (7000, 1600, "Edit", ""),
    }
}

impl EngineDocument {
    pub(super) fn insert_form_object(&mut self, at: TextPosition, kind: u8) -> Result<AppliedEdit, EditDocumentError> {
        let form_type = form_type(kind).ok_or(EditDocumentError::InvalidRange)?;
        let target = at.paragraph;
        let start = typable_paragraph(&self.core, target, &(at.byte..at.byte))?
            .text
            .get(..at.byte)
            .ok_or(EditDocumentError::InvalidRange)?
            .chars()
            .count();
        let (width, height, stem, caption_stem) = defaults(form_type);
        // Names count up per kind across the document, as Hangul's PushButton1, PushButton2.
        let taken = self.core.document().sections.iter()
            .flat_map(|section| section.paragraphs.iter())
            .flat_map(|paragraph| paragraph.controls.iter())
            .filter(|control| matches!(control, Control::Form(form) if form.form_type == form_type))
            .count();
        let name = format!("{stem}{}", taken + 1);
        let links = super::control_codes::field_ids(&self.core, target);
        self.atomic_edit(|core| {
            // The core places inline objects through its equation command; the placeholder is
            // then swapped for the form object, and a typed-and-removed space lays the line
            // out again at the form's own size.
            core.insert_equation_native(target.section, target.paragraph, start, "x", 1000, 0)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let paragraph = core.document_mut().sections.get_mut(target.section)
                .and_then(|section| section.paragraphs.get_mut(target.paragraph))
                .ok_or(EditDocumentError::EditFailed)?;
            let slot = paragraph.controls.iter().position(|control| matches!(control, Control::Equation(equation) if equation.script == "x" && equation.font_size == 1000))
                .ok_or(EditDocumentError::EditFailed)?;
            let Control::Equation(equation) = &paragraph.controls[slot] else { return Err(EditDocumentError::EditFailed) };
            let mut common = equation.common.clone();
            common.ctrl_id = 0x666f_726d;
            common.attr = 0;
            common.width = width;
            common.height = height;
            common.description = String::new();
            let caption = if caption_stem.is_empty() { String::new() } else { format!("{caption_stem}{}", taken + 1) };
            let form = FormObject {
                common, form_type, name, caption, text: String::new(), width, height,
                fore_color: 0, back_color: if form_type == FormType::PushButton { 0x00F0_F0F0 } else { 0x00FF_FFFF },
                value: 0, enabled: true, properties: Default::default(),
            };
            paragraph.controls[slot] = Control::Form(Box::new(form));
            core.insert_text_native(target.section, target.paragraph, 0, " ").map_err(|_| EditDocumentError::EditFailed)?;
            core.delete_text_native(target.section, target.paragraph, 0, 1).map_err(|_| EditDocumentError::EditFailed)?;
            super::control_codes::repoint_field_ranges(core, target, &links)?;
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: target, insertion_end: None })
    }

    /// Form objects drawn on a page: bounds, kind (as `form_type`), label and checked state.
    pub(crate) fn form_marks(&self, page_index: u32) -> Vec<FormMark> {
        let Ok(tree) = self.core.build_page_render_tree(page_index) else { return Vec::new() };
        let mut marks = Vec::new();
        collect(&tree.root, &mut marks);
        marks
    }
}

/// A paragraph holding form objects (and maybe 누름틀) but nothing else: its caret offsets are
/// plain text offsets, since the core counts only notes as extra caret positions.
/// Links (하이퍼링크) count the same way, so a linked line takes the caret too.
pub(super) fn supports_body_caret(paragraph: &::rhwp::model::paragraph::Paragraph) -> bool {
    use ::rhwp::model::control::FieldType;
    paragraph.controls.iter().any(|control| {
        matches!(control, Control::Form(_) | Control::NewNumber(_)) || matches!(control, Control::Field(field) if field.field_type == FieldType::Hyperlink
            || super::hyperlinks::is_proof_mark(&field.command))
    })
        && paragraph.controls.iter().all(|control| {
            matches!(control, Control::SectionDef(_) | Control::ColumnDef(_) | Control::Form(_) | Control::Field(_) | Control::NewNumber(_))
        })
}

/// An edit over text scalars `start..end` keeps every form object: it may sit at either end
/// but not inside, so typing beside a form never removes it.
pub(super) fn edit_keeps_forms(paragraph: &::rhwp::model::paragraph::Paragraph, start: usize, end: usize) -> bool {
    paragraph.controls.iter().zip(paragraph.control_text_positions())
        .all(|(control, position)| !matches!(control, Control::Form(_) | Control::NewNumber(_)) || start == end || position <= start || position >= end)
}

fn collect(node: &RenderNode, marks: &mut Vec<FormMark>) {
    if !node.visible {
        return;
    }
    if let RenderNodeType::FormObject(form) = &node.node_type {
        let (label, checked) = match form.form_type {
            // An empty combo or edit box shows its name, in red, as Hangul does while designing.
            FormType::ComboBox | FormType::Edit if form.display_or_text().is_empty() => (form.name.clone(), true),
            FormType::ComboBox | FormType::Edit => (form.display_or_text().to_owned(), false),
            _ => (form.caption.clone(), form.value != 0),
        };
        marks.push(FormMark { bounds: page_rect(node.bbox), kind: kind_of(form.form_type), label, checked });
    }
    for child in &node.children {
        collect(child, marks);
    }
}

#[cfg(test)]
mod tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange};

    #[test]
    fn every_form_kind_is_inserted_drawn_and_kept_in_both_formats() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "양식 " }).unwrap();
        for kind in 0..5 {
            document.apply(DocumentEdit::InsertFormObject { at: TextPosition { paragraph, byte: "양식 ".len() }, kind }).unwrap();
        }
        assert!(document.apply(DocumentEdit::InsertFormObject { at: TextPosition { paragraph, byte: 0 }, kind: 5 }).is_err());
        let marks = document.form_marks(0);
        assert_eq!(marks.iter().map(|mark| mark.kind).collect::<Vec<_>>(), vec![0, 1, 2, 3, 4]);
        assert_eq!(marks.iter().map(|mark| mark.label.as_str()).collect::<Vec<_>>(), vec!["명령 단추1", "선택 상자1", "ComboBox1", "라디오 단추1", "Edit1"]);
        assert!(marks[2].checked && marks[4].checked && !marks[0].checked);
        assert!(marks.iter().all(|mark| mark.bounds.width > 20.0 && mark.bounds.height > 5.0));
        // Side by side on the text line, each to the right of the one before.
        assert!(marks.windows(2).all(|pair| pair[1].bounds.x > pair[0].bounds.x));
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "양식 ");
        // Typing goes on around the forms, and erasing the letter before them keeps them.
        let end = "양식 ".len();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: end..end }, replacement: "끝" }).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫 " }).unwrap();
        let space = "첫 양식".len();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: space..space + 1 }, replacement: "" }).unwrap();
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "첫 양식끝");
        assert_eq!(document.form_marks(0).len(), 5);
        assert!(document.caret_rect(TextPosition { paragraph, byte: "첫 양식".len() }).is_ok());
        let marks = document.form_marks(0);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let kept = reopened.form_marks(0);
            assert_eq!(kept.iter().map(|mark| (mark.kind, mark.label.as_str())).collect::<Vec<_>>(),
                marks.iter().map(|mark| (mark.kind, mark.label.as_str())).collect::<Vec<_>>(), "{format:?}");
        }
    }
}

impl EngineDocument {
    /// 도형: a 가로 글상자 (kind 0) or 직사각형 (kind 1) anchored at `at`; text wraps around a rectangle and passes under a text box.
    pub(super) fn insert_shape(
        &mut self, at: TextPosition, kind: u8, size: (crate::PageLength, crate::PageLength),
        offset: (crate::PageLength, crate::PageLength), text: &str,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if text.chars().any(char::is_control) || (!matches!(kind, 0 | 7) && !text.is_empty()) {
            return Err(EditDocumentError::InvalidRange);
        }
        let shape_type = match kind {
            0 | 7 => "textbox",
            1 => "rectangle",
            2 => "ellipse",
            3 => "line",
            4 => "arc",
            5 | 6 => "polygon",
            _ => return Err(EditDocumentError::InvalidRange),
        };
        if size.0.0 < 283 || (kind != 3 && size.1.0 < 283) {
            return Err(EditDocumentError::InvalidRange);
        }
        let target = at.paragraph;
        // A shape is anchored, not typed, so any body paragraph takes one, even one that already
        // holds shapes or pictures.
        let start = super::body_paragraph(&self.core, target).ok_or(EditDocumentError::ParagraphNotFound)?
            .text
            .get(..at.byte)
            .ok_or(EditDocumentError::InvalidRange)?
            .chars()
            .count();
        // A 다각형 starts as a closed triangle in its box, as a drawn one ends where it began.
        let (w, h) = (size.0.0 as i32, size.1.0 as i32);
        let triangle = [(w / 2, 0), (w, h), (0, h), (w / 2, 0)].map(|(x, y)| ::rhwp::model::Point { x, y });
        // A 곡선 starts as a wave through its box; it is made as a polygon, then turned into a curve.
        let wave = [(0, h), (w / 3, 0), (w * 2 / 3, h), (w, 0)].map(|(x, y)| ::rhwp::model::Point { x, y });
        let points: &[::rhwp::model::Point] = match kind { 5 => &triangle, 6 => &wave, _ => &[] };
        let links = super::control_codes::field_ids(&self.core, target);
        self.atomic_edit(|core| {
            core.create_shape_control_native(
                target.section, target.paragraph, start, size.0.0, size.1.0, offset.0.0, offset.1.0,
                // Text flows around a rectangle (Square), which is also how Jueony can draw it; a
                // text box sits in front of the text, as Hangul places a drawn one.
                false, if matches!(kind, 0 | 7) { "InFrontOfText" } else { "Square" }, shape_type, false, false, points,
            ).map_err(|_| EditDocumentError::EditFailed)?;
            if !text.is_empty() {
                // The new box is the last shape control of its paragraph.
                let control = core.document().sections[target.section].paragraphs[target.paragraph].controls.iter()
                    .rposition(|control| matches!(control, Control::Shape(_))).ok_or(EditDocumentError::EditFailed)?;
                core.insert_text_in_cell_native(target.section, target.paragraph, control, 0, 0, 0, text)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            if kind == 7 {
                // 세로 글상자: the box's list writes top to bottom (direction 1 in bits 0 to 2).
                let paragraph = core.document_mut().sections.get_mut(target.section)
                    .and_then(|section| section.paragraphs.get_mut(target.paragraph))
                    .ok_or(EditDocumentError::EditFailed)?;
                let shape = paragraph.controls.iter_mut().rev().find_map(|control| match control {
                    Control::Shape(shape) => Some(shape),
                    _ => None,
                }).ok_or(EditDocumentError::EditFailed)?;
                let ::rhwp::model::shape::ShapeObject::Rectangle(rectangle) = shape.as_mut() else { return Err(EditDocumentError::EditFailed) };
                let text_box = rectangle.drawing.text_box.as_mut().ok_or(EditDocumentError::EditFailed)?;
                text_box.list_attr = (text_box.list_attr & !7) | 1;
            }
            if kind == 6 {
                let paragraph = core.document_mut().sections.get_mut(target.section)
                    .and_then(|section| section.paragraphs.get_mut(target.paragraph))
                    .ok_or(EditDocumentError::EditFailed)?;
                let shape = paragraph.controls.iter_mut().rev().find_map(|control| match control {
                    Control::Shape(shape) => Some(shape),
                    _ => None,
                }).ok_or(EditDocumentError::EditFailed)?;
                let ::rhwp::model::shape::ShapeObject::Polygon(polygon) = shape.as_ref() else { return Err(EditDocumentError::EditFailed) };
                let mut common = polygon.common.clone();
                let mut drawing = polygon.drawing.clone();
                let points = polygon.points.clone();
                // '$cur', Hangul's id for a curve.
                common.ctrl_id = 0x2463_7572;
                drawing.shape_attr.ctrl_id = 0x2463_7572;
                let segment_types = vec![1; points.len().saturating_sub(1)];
                **shape = ::rhwp::model::shape::ShapeObject::Curve(::rhwp::model::shape::CurveShape { common, drawing, points, segment_types });
            }
            super::control_codes::repoint_field_ranges(core, target, &links)?;
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: target, insertion_end: None })
    }
}

#[cfg(test)]
mod shape_tests {
    use ::rhwp::model::control::Control;
    use crate::{BodyObjectKind, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, PageLength, TextPosition, new_document, open_document};

    #[test]
    fn text_boxes_and_rectangles_are_inserted_and_saved() {
        for (kind, expected) in [(0, BodyObjectKind::TextBox), (1, BodyObjectKind::Shape), (2, BodyObjectKind::Shape), (3, BodyObjectKind::Shape), (4, BodyObjectKind::Shape), (5, BodyObjectKind::Shape), (6, BodyObjectKind::Shape), (7, BodyObjectKind::TextBox)] {
            let mut seed = new_document(NewDocument::default()).unwrap();
            let body = BodyParagraph { section: 0, paragraph: 0 };
            seed.apply(DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: body, bytes: 0..0 }, replacement: "본문" }).unwrap();
            seed.apply(DocumentEdit::InsertShape {
                at: TextPosition { paragraph: body, byte: 6 }, kind,
                size: (PageLength(11339), PageLength(5669)), offset: (PageLength(8504), PageLength(8504)),
                text: if matches!(kind, 0 | 7) { "상자 글" } else { "" },
            }).unwrap();
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = open_document(&seed.encode(format).unwrap()).unwrap();
                let objects = reopened.body_objects(body).unwrap();
                assert!(objects.iter().any(|object| object.kind == expected), "{kind} {format:?} {objects:?}");
                assert_eq!(reopened.paragraph_text(body).unwrap(), "본문");
                if matches!(kind, 0 | 7) {
                    let object = objects.iter().find(|object| object.kind == expected).unwrap();
                    let Control::Shape(shape) = &reopened.inner.core.document().sections[0].paragraphs[0].controls[object.address.control] else { panic!() };
                    let story = &shape.drawing().unwrap().text_box.as_ref().unwrap().paragraphs[0].text;
                    assert_eq!(story, "상자 글", "{format:?}");
                    let direction = shape.drawing().unwrap().text_box.as_ref().unwrap().list_attr & 7;
                    assert_eq!(direction, if kind == 7 { 1 } else { 0 }, "{kind} {format:?}");
                }
            }
        }
    }
}



