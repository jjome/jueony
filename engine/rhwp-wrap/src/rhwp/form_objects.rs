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
        5 => FormType::ListBox,
        6 => FormType::ScrollBar,
        _ => return None,
    })
}

pub(super) fn kind_of(form_type: FormType) -> u8 {
    match form_type {
        FormType::PushButton => 0,
        FormType::CheckBox => 1,
        FormType::ComboBox => 2,
        FormType::RadioButton => 3,
        FormType::Edit => 4,
        FormType::ListBox => 5,
        FormType::ScrollBar => 6,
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
        FormType::ListBox => (9921, 7087, "ListBox", ""),
        FormType::ScrollBar => (1417, 7087, "ScrollBar", ""),
    }
}

/// The other values Hangul 2024 writes for a new object (read from the HWPX it saved, 12-20).
fn default_properties(form_type: FormType) -> std::collections::HashMap<String, String> {
    let border = match form_type {
        FormType::PushButton | FormType::ScrollBar => "4",
        FormType::CheckBox | FormType::RadioButton => "0",
        FormType::ComboBox | FormType::ListBox | FormType::Edit => "5",
    };
    let own: &[(&str, &str)] = match form_type {
        FormType::ComboBox => &[("ListBoxRows", "10"), ("ListBoxWidth", "0"), ("EditEnable", "1")],
        FormType::Edit => &[("PasswordChar", "")],
        FormType::ListBox => &[("ItemHeight", "0"), ("TopIndex", "-1")],
        FormType::ScrollBar => &[
            ("Delay", "500"), ("LargeChange", "10"), ("SmallChange", "1"), ("Min", "0"), ("Max", "100"), ("Page", "0"), ("Type", "1"),
        ],
        _ => &[],
    };
    [("BorderType", border)].iter().chain(own).map(|(key, value)| ((*key).to_owned(), (*value).to_owned())).collect()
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
                fore_color: 0, back_color: if matches!(form_type, FormType::PushButton | FormType::ListBox | FormType::ScrollBar) { 0x00F0_F0F0 } else { 0x00FF_FFFF },
                value: 0, enabled: true, properties: default_properties(form_type),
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
        matches!(control, Control::Form(_) | Control::NewNumber(_) | Control::Ruby(_) | Control::CharOverlap(_) | Control::AutoNumber(_) | Control::Equation(_)) || matches!(control, Control::Field(field) if field.field_type == FieldType::Hyperlink || field.field_type == FieldType::Memo
            || super::hyperlinks::is_proof_mark(&field.command))
    })
        && paragraph.controls.iter().all(|control| {
            matches!(control, Control::SectionDef(_) | Control::ColumnDef(_) | Control::Form(_) | Control::Field(_) | Control::NewNumber(_) | Control::Ruby(_) | Control::CharOverlap(_) | Control::AutoNumber(_) | Control::Equation(_))
        })
}

/// An edit over text scalars `start..end` keeps every form object: it may sit at either end
/// but not inside, so typing beside a form never removes it.
pub(super) fn edit_keeps_forms(paragraph: &::rhwp::model::paragraph::Paragraph, start: usize, end: usize) -> bool {
    paragraph.controls.iter().zip(paragraph.control_text_positions())
        .all(|(control, position)| !matches!(control, Control::Form(_) | Control::NewNumber(_) | Control::Ruby(_) | Control::CharOverlap(_) | Control::Equation(_)) || start == end || position <= start || position >= end)
}

fn collect(node: &RenderNode, marks: &mut Vec<FormMark>) {
    if !node.visible {
        return;
    }
    if let RenderNodeType::FormObject(form) = &node.node_type {
        let (label, checked) = match form.form_type {
            // A combo or edit box shows its text; an empty one stays blank (Hangul 2024, 12-20).
            FormType::ComboBox | FormType::Edit => (form.display_or_text().to_owned(), false),
            // The items, one a line, with the chosen one last after a blank line; or the bar's numbers.
            FormType::ListBox => (format!("{}\n\n{}", form.display_or_text(), form.text), false),
            FormType::ScrollBar => (format!("{} {}", form.display_or_text(), form.value), false),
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
        for kind in 0..7 {
            document.apply(DocumentEdit::InsertFormObject { at: TextPosition { paragraph, byte: "양식 ".len() }, kind }).unwrap();
        }
        assert!(document.apply(DocumentEdit::InsertFormObject { at: TextPosition { paragraph, byte: 0 }, kind: 7 }).is_err());
        let marks = document.form_marks(0);
        assert_eq!(marks.iter().map(|mark| mark.kind).collect::<Vec<_>>(), vec![0, 1, 2, 3, 4, 5, 6]);
        // Buttons show their caption; a combo box and an edit box show their text, none yet.
        assert_eq!(marks[..5].iter().map(|mark| mark.label.as_str()).collect::<Vec<_>>(), vec!["명령 단추1", "선택 상자1", "", "라디오 단추1", ""]);
        assert!(!marks[0].checked && !marks[1].checked && !marks[3].checked);
        assert!(marks.iter().all(|mark| mark.bounds.width > 15.0 && mark.bounds.height > 5.0));
        // Side by side on the text line, each to the right of the one before, until one does not fit.
        assert!(marks[..4].windows(2).all(|pair| pair[1].bounds.x > pair[0].bounds.x && pair[1].bounds.y == pair[0].bounds.y));
        assert!(marks[4].bounds.y > marks[3].bounds.y && marks[4].bounds.x < marks[1].bounds.x);
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "양식 ");
        // Typing goes on around the forms, and erasing the letter before them keeps them.
        let end = "양식 ".len();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: end..end }, replacement: "끝" }).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫 " }).unwrap();
        let space = "첫 양식".len();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: space..space + 1 }, replacement: "" }).unwrap();
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "첫 양식끝");
        assert_eq!(document.form_marks(0).len(), 7);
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
        if text.chars().any(char::is_control) || (!matches!(kind, 0 | 7 | 9) && !text.is_empty())
            || (kind == 9 && (text.chars().count() != 1 || at.byte != 0))
        {
            return Err(EditDocumentError::InvalidRange);
        }
        let shape_type = match kind {
            0 | 7 | 9 => "textbox",
            1 | 8 => "rectangle",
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
        // 문단 첫 글자 장식 sizes its own box: the letter height and a line pitch for each further line
        // (the caller names the lines, 2 or 3, in the offset).
        let size = if kind == 9 {
            let document = self.core.document();
            let host = super::body_paragraph(&self.core, target).ok_or(EditDocumentError::ParagraphNotFound)?;
            let letter = host.char_shapes.first().and_then(|shape| document.doc_info.char_shapes.get(shape.char_shape_id as usize))
                .map(|shape| shape.base_size).filter(|size| *size > 0).unwrap_or(1000) as u32;
            let pitch = document.doc_info.para_shapes.get(usize::from(host.para_shape_id))
                .filter(|shape| shape.line_spacing_type == ::rhwp::model::style::LineSpacingType::Percent && shape.line_spacing > 0)
                .map_or(letter * 160 / 100, |shape| letter * shape.line_spacing as u32 / 100);
            let side = letter + pitch * (offset.0.0.clamp(2, 3) - 1);
            (crate::PageLength(side), crate::PageLength(side))
        } else {
            size
        };
        // A shape is anchored, not typed, so any body paragraph takes one, even one that already
        // holds shapes or pictures.
        let start = super::body_paragraph(&self.core, target).ok_or(EditDocumentError::ParagraphNotFound)?
            .text
            .get(..at.byte)
            .ok_or(EditDocumentError::InvalidRange)?
            .chars()
            .count();
        // 문단 띠 goes before the paragraph's text wherever the caret is, as Hangul anchors it.
        let start = if kind == 8 { 0 } else { start };
        // A 다각형 starts as a closed triangle in its box, as a drawn one ends where it began.
        let (w, h) = (size.0.0 as i32, size.1.0 as i32);
        let triangle = [(w / 2, 0), (w, h), (0, h), (w / 2, 0)].map(|(x, y)| ::rhwp::model::Point { x, y });
        // A 곡선 starts as a wave through its box; it is made as a polygon, then turned into a curve.
        let wave = [(0, h), (w / 3, 0), (w * 2 / 3, h), (w, 0)].map(|(x, y)| ::rhwp::model::Point { x, y });
        let points: &[::rhwp::model::Point] = match kind { 5 => &triangle, 6 => &wave, _ => &[] };
        let links = super::control_codes::field_ids(&self.core, target);
        self.atomic_edit(|core| {
            if kind == 9 {
                // 문단 첫 글자 장식: the paragraph must start with the letter the box will hold.
                let first = core.document().sections[target.section].paragraphs[target.paragraph].text.chars().next();
                if first != text.chars().next() {
                    return Err(EditDocumentError::InvalidRange);
                }
            }
            let earlier_shapes = shape_instances(core, target);
            core.create_shape_control_native(
                target.section, target.paragraph, start, size.0.0, size.1.0,
                if kind == 9 { 0 } else { offset.0.0 }, if kind == 9 { 0 } else { offset.1.0 },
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
            if kind == 9 {
                // 문단 첫 글자 장식 as Hangul 2024 saves it (12-22): a locked, size-protected square box
                // marked DoubleLine or TripleLine, hung on the paragraph's corner with the text
                // flowing on its right, no line or fill, no inner margin and 3 mm to the text; its
                // side is the letter height plus a line pitch for each further line (2600 and 4200
                // for 10 pt at 160 %), and the centred letter is as tall as the box.
                let control = core.document().sections[target.section].paragraphs[target.paragraph].controls.iter()
                    .rposition(|control| matches!(control, Control::Shape(_))).ok_or(EditDocumentError::EditFailed)?;
                let side = size.1.0;
                core.apply_char_format_in_cell_native(
                    target.section, target.paragraph, control, 0, 0, 0, 1, &format!("{{\"fontSize\":{side}}}"),
                ).map_err(|_| EditDocumentError::EditFailed)?;
                core.apply_para_format_in_cell_native(target.section, target.paragraph, control, 0, 0, r#"{"alignment":"center"}"#)
                    .map_err(|_| EditDocumentError::EditFailed)?;
                core.set_shape_properties_native(target.section, target.paragraph, control, concat!(
                    r#"{"textWrap":"Square","lineType":0,"borderWidth":0,"fillType":"none","#,
                    r#""outerMarginLeft":0,"outerMarginTop":0,"outerMarginBottom":0,"outerMarginRight":850,"#,
                    r#""tbMarginLeft":0,"tbMarginRight":0,"tbMarginTop":0,"tbMarginBottom":0,"tbVerticalAlign":"Center","#,
                    r#""vertRelTo":"Para","horzRelTo":"Para","vertOffset":0,"horzOffset":0,"#,
                    r#""allowOverlap":true,"sizeProtect":true,"restrictInPage":true}"#,
                )).map_err(|_| EditDocumentError::EditFailed)?;
                let paragraph = core.document_mut().sections.get_mut(target.section)
                    .and_then(|section| section.paragraphs.get_mut(target.paragraph))
                    .ok_or(EditDocumentError::EditFailed)?;
                if let Some(Control::Shape(shape)) = paragraph.controls.get_mut(control) {
                    if let ::rhwp::model::shape::ShapeObject::Rectangle(rectangle) = shape.as_mut() {
                        // The caller names the lines in the offset; the box itself hangs at 0, 0.
                        rectangle.common.drop_cap_style = if offset.0.0 >= 3 {
                            ::rhwp::model::shape::DropCapStyle::TripleLine
                        } else {
                            ::rhwp::model::shape::DropCapStyle::DoubleLine
                        };
                        rectangle.common.text_flow = ::rhwp::model::shape::TextFlow::RightOnly;
                        rectangle.common.locked = true;
                        // Hangul's box also carries rotateimage="1".
                        rectangle.drawing.shape_attr.rotate_image = true;
                    }
                }
                // The letter leaves the line last: editing the text beside a placed box is what makes
                // the engine lay the lines out around it.
                core.set_section_def_all_native("{}").map_err(|_| EditDocumentError::EditFailed)?;
                core.delete_text_native(target.section, target.paragraph, 0, 1).map_err(|_| EditDocumentError::EditFailed)?;
            }
            if kind == 8 {
                paragraph_band(core, target, &earlier_shapes)?;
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

fn shape_instances(core: &::rhwp::DocumentCore, target: crate::BodyParagraph) -> Vec<u32> {
    core.document().sections.get(target.section)
        .and_then(|section| section.paragraphs.get(target.paragraph))
        .map(|paragraph| paragraph.controls.iter().filter_map(|control| match control {
            Control::Shape(shape) => Some(shape.common().instance_id),
            _ => None,
        }).collect())
        .unwrap_or_default()
}

/// 문단 띠 as Hangul 2024 stores it (measured 2026-12-13 from a band it inserted, HWP and HWPX):
/// a rectangle 100% of the paragraph wide and 300 HWPUNIT (1.06 mm) tall, placed at the
/// paragraph's corner (both offsets 0, relative to the paragraph), text above and below it, no
/// line and a solid black face. Its box keeps the absolute width it was made with as its
/// original and current size.
fn paragraph_band(
    core: &mut ::rhwp::DocumentCore, target: crate::BodyParagraph, earlier: &[u32],
) -> Result<(), EditDocumentError> {
    use ::rhwp::model::shape::SizeCriterion;
    let failed = EditDocumentError::EditFailed;
    let control = core.document().sections[target.section].paragraphs[target.paragraph].controls.iter()
        .position(|control| matches!(control, Control::Shape(shape) if !earlier.contains(&shape.common().instance_id)))
        .ok_or(failed)?;
    {
        let paragraph = core.document_mut().sections.get_mut(target.section)
            .and_then(|section| section.paragraphs.get_mut(target.paragraph))
            .ok_or(failed)?;
        let Some(Control::Shape(shape)) = paragraph.controls.get_mut(control) else { return Err(failed) };
        let common = shape.common_mut();
        common.width = 10000;
        common.width_criterion = SizeCriterion::Para;
        common.height_criterion = SizeCriterion::Absolute;
        common.flow_with_text = true;
        common.text_flow = ::rhwp::model::shape::TextFlow::BothSides;
        common.margin = ::rhwp::model::Padding { left: 0, right: 0, top: 0, bottom: 0 };
        let drawing = shape.drawing_mut().ok_or(failed)?;
        drawing.border_line.color = 0;
        drawing.border_line.width = 0;
        drawing.border_line.attr = 0;
        drawing.fill.fill_type = ::rhwp::model::style::FillType::Solid;
        drawing.fill.solid = Some(::rhwp::model::style::SolidFill { background_color: 0, pattern_color: 0, pattern_type: -1 });
        drawing.fill.gradient = None;
        drawing.fill.image = None;
        drawing.fill.alpha = 0;
        let height = i32::try_from(shape.common().height).map_err(|_| failed)?;
        // Hangul lays the paragraph's lines out below the band and stores them there (its first
        // line at 300); the engine draws from the stored positions, so they move down by the
        // band's height, as do the lines after it up to the next page or column start.
        let section = core.document_mut().sections.get_mut(target.section).ok_or(failed)?;
        let mut previous = i32::MIN;
        'shift: for paragraph in section.paragraphs.iter_mut().skip(target.paragraph) {
            for seg in paragraph.line_segs.iter_mut() {
                if seg.vertical_pos < previous {
                    break 'shift;
                }
                previous = seg.vertical_pos;
                seg.vertical_pos = seg.vertical_pos.saturating_add(height);
            }
        }
    }
    core.set_shape_properties_native(target.section, target.paragraph, control, concat!(
        r#"{"textWrap":"TopAndBottom","vertRelTo":"Para","horzRelTo":"Para","vertAlign":"Top","horzAlign":"Left","#,
        r#""vertOffset":0,"horzOffset":0,"treatAsChar":false,"allowOverlap":false,"#,
        r#""lineType":0,"borderWidth":0,"borderColor":0,"fillType":"solid","fillBgColor":0,"fillPatColor":0,"#,
        r#""description":"문단띠로 사각형입니다."}"#,
    )).map_err(|_| failed)?;
    // The call above redraws the corners from the relative width (10000); Hangul keeps them on the
    // box's own size.
    let paragraph = core.document_mut().sections.get_mut(target.section)
        .and_then(|section| section.paragraphs.get_mut(target.paragraph))
        .ok_or(failed)?;
    let Some(Control::Shape(shape)) = paragraph.controls.get_mut(control) else { return Err(failed) };
    let ::rhwp::model::shape::ShapeObject::Rectangle(rectangle) = shape.as_mut() else { return Err(failed) };
    let width = i32::try_from(rectangle.drawing.shape_attr.original_width).map_err(|_| failed)?;
    let height = i32::try_from(rectangle.drawing.shape_attr.original_height).map_err(|_| failed)?;
    rectangle.x_coords = [0, width, width, 0];
    rectangle.y_coords = [0, 0, height, height];
    Ok(())
}

#[cfg(test)]
mod shape_tests {
    use ::rhwp::model::control::Control;
    use crate::{BodyObjectKind, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, PageLength, TextPosition, new_document, open_document};

    /// Ctrl+N,L 문단 띠 stores what Hangul 2024 stored for a band it put on "가나다" (12-13,
    /// HWP and HWPX): the rectangle's attributes, its place before the text, and the text line
    /// moved down below the band. It draws as a black bar across the body.
    #[test]
    fn paragraph_band_matches_hangul() {
        use ::rhwp::model::shape::{HorzAlign, HorzRelTo, ShapeObject, SizeCriterion, TextFlow, TextWrap, VertAlign, VertRelTo};
        use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let mut document = new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: body, bytes: 0..0 }, replacement: "가나다" }).unwrap();
        document.inner.core.split_paragraph_native(0, 0, 3, None).unwrap();
        document.inner.core.insert_text_native(0, 1, 0, "둘째").unwrap();
        let before = document.inner.core.document().sections[0].paragraphs[1].line_segs[0].vertical_pos;
        // The editor passes the body width (A4, 30 mm margins) and Hangul's 1.06 mm height.
        document.apply(DocumentEdit::InsertShape {
            at: TextPosition { paragraph: body, byte: "가나다".len() }, kind: 8,
            size: (PageLength(42520), PageLength(300)), offset: (PageLength(0), PageLength(0)), text: "",
        }).unwrap();
        // Typing in the band's paragraph keeps the lines where Hangul stores them.
        document.inner.core.insert_text_native(0, 0, 3, "라").unwrap();
        document.inner.core.delete_text_native(0, 0, 3, 1).unwrap();
        let reopened = [DocumentFormat::Hwp, DocumentFormat::Hwpx].map(|format| open_document(&document.encode(format).unwrap()).unwrap());
        for (label, document) in [("edited", &document), ("hwp", &reopened[0]), ("hwpx", &reopened[1])] {
            let paragraphs = &document.inner.core.document().sections[0].paragraphs;
            let paragraph = &paragraphs[0];
            assert_eq!(paragraph.text, "가나다", "{label}");
            // Section and column definitions, then the band, then the text (Hangul: 24, 25, 26).
            assert_eq!(paragraph.char_offsets, [24, 25, 26], "{label}");
            assert_eq!(paragraph.line_segs[0].vertical_pos, 300, "{label}: the text starts below the band");
            assert_eq!(paragraphs[1].line_segs[0].vertical_pos, before + 300, "{label}: the next paragraph moves down too");
            let bands: Vec<_> = paragraph.controls.iter().filter_map(|control| match control {
                Control::Shape(shape) => match shape.as_ref() { ShapeObject::Rectangle(rectangle) => Some(rectangle), _ => None },
                _ => None,
            }).collect();
            let [band] = bands.as_slice() else { panic!("{label}: one band, {bands:?}") };
            let common = &band.common;
            assert_eq!((common.width, common.width_criterion, common.height, common.height_criterion), (10000, SizeCriterion::Para, 300, SizeCriterion::Absolute), "{label}");
            assert_eq!((common.vert_rel_to, common.vert_align, common.vertical_offset), (VertRelTo::Para, VertAlign::Top, 0), "{label}");
            assert_eq!((common.horz_rel_to, common.horz_align, common.horizontal_offset), (HorzRelTo::Para, HorzAlign::Left, 0), "{label}");
            assert_eq!((common.text_wrap, common.text_flow), (TextWrap::TopAndBottom, TextFlow::BothSides), "{label}");
            assert!(common.flow_with_text && !common.allow_overlap && !common.treat_as_char, "{label}");
            assert_eq!((common.margin.left, common.margin.right, common.margin.top, common.margin.bottom), (0, 0, 0, 0), "{label}");
            assert_eq!(common.description, "문단띠로 사각형입니다.", "{label}");
            let attr = &band.drawing.shape_attr;
            assert_eq!((attr.original_width, attr.original_height, attr.current_width, attr.current_height), (42520, 300, 42520, 300), "{label}");
            assert_eq!((band.x_coords, band.y_coords, band.round_rate), ([0, 42520, 42520, 0], [0, 0, 300, 300], 0), "{label}");
            let line = &band.drawing.border_line;
            assert_eq!((line.color, line.width, line.attr & 0x3F), (0, 0, 0), "{label}: no line");
            let fill = &band.drawing.fill;
            assert_eq!(fill.fill_type, ::rhwp::model::style::FillType::Solid, "{label}");
            let solid = fill.solid.as_ref().unwrap();
            assert_eq!((solid.background_color, solid.pattern_type), (0, -1), "{label}: a black face");
            assert!(band.drawing.text_box.is_none(), "{label}");

            // Drawn as a 566.9 x 4 DIP bar at the body's top left corner (30 mm, 35 mm).
            type Boxes = Vec<::rhwp::renderer::render_tree::BoundingBox>;
            fn walk(node: &RenderNode, bars: &mut Boxes, lines: &mut Boxes) {
                match &node.node_type {
                    RenderNodeType::Rectangle(rectangle) if rectangle.control_index.is_some() => bars.push(node.bbox),
                    RenderNodeType::TextLine(_) => lines.push(node.bbox),
                    _ => {}
                }
                node.children.iter().for_each(|child| walk(child, bars, lines));
            }
            let (mut bars, mut lines) = (Vec::new(), Vec::new());
            walk(&document.inner.core.build_page_render_tree(0).unwrap().root, &mut bars, &mut lines);
            let [bar] = bars.as_slice() else { panic!("{label}: {bars:?}") };
            let dip = |units: f64| units * 96.0 / 7200.0;
            assert!((bar.width - dip(42520.0)).abs() < 0.5 && (bar.height - dip(300.0)).abs() < 0.5, "{label}: {bar:?}");
            assert!((bar.x - dip(8504.0)).abs() < 0.5 && (bar.y - dip(5668.0 + 4252.0)).abs() < 0.5, "{label}: {bar:?}");
            // The band's paragraph is drawn just below the bar, as Hangul draws a band it made.
            let first = lines.iter().map(|line| line.y).fold(f64::INFINITY, f64::min);
            assert!((first - (bar.y + bar.height)).abs() < 0.5, "{label}: first line at {first}, bar {bar:?}");
        }
    }

    /// The paragraphs after a 문단 띠 are drawn where Hangul 2024 stores them. Hangul saved
    /// "가나다 / 라마바 / 사아자" with a band on the first paragraph (12-13, private tab): its
    /// lines at 300, 1900 and 3500, the band 300 tall on the first paragraph's top. The band
    /// takes its room through the stored line positions, so the next paragraph is not pushed
    /// down by the band's height a second time, for Hangul's file and for a band Jueony made.
    #[test]
    fn paragraphs_after_a_band_are_drawn_where_hangul_stores_them() {
        use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
        let hwp = open_document(include_bytes!("../../tests/fixtures/hangul-paragraph-band.hwp")).unwrap();
        let hwpx = open_document(include_bytes!("../../tests/fixtures/hangul-paragraph-band.hwpx")).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let mut made = new_document(NewDocument::default()).unwrap();
        made.apply(DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: body, bytes: 0..0 }, replacement: "가나다" }).unwrap();
        made.inner.core.split_paragraph_native(0, 0, 3, None).unwrap();
        made.inner.core.insert_text_native(0, 1, 0, "라마바").unwrap();
        made.inner.core.split_paragraph_native(0, 1, 3, None).unwrap();
        made.inner.core.insert_text_native(0, 2, 0, "사아자").unwrap();
        made.apply(DocumentEdit::InsertShape {
            at: TextPosition { paragraph: body, byte: 0 }, kind: 8,
            size: (PageLength(42520), PageLength(300)), offset: (PageLength(0), PageLength(0)), text: "",
        }).unwrap();
        let reopened = [DocumentFormat::Hwp, DocumentFormat::Hwpx].map(|format| open_document(&made.encode(format).unwrap()).unwrap());
        let dip = |units: f64| units * 96.0 / 7200.0;
        let mut wrong = Vec::new();
        for (label, document) in [("hangul hwp", &hwp), ("hangul hwpx", &hwpx), ("jueony", &made), ("jueony hwp", &reopened[0]), ("jueony hwpx", &reopened[1])] {
            let paragraphs = &document.inner.core.document().sections[0].paragraphs;
            let stored: Vec<i32> = paragraphs.iter().map(|paragraph| paragraph.line_segs.first().map_or(-1, |line| line.vertical_pos)).collect();
            if stored != [300, 1900, 3500] { wrong.push(format!("{label}: stored {stored:?}")); continue; }
            fn walk(node: &RenderNode, lines: &mut Vec<f64>) {
                if let RenderNodeType::TextLine(_) = &node.node_type {
                    lines.push(node.bbox.y);
                }
                node.children.iter().for_each(|child| walk(child, lines));
            }
            let mut lines = Vec::new();
            walk(&document.inner.core.build_page_render_tree(0).unwrap().root, &mut lines);
            lines.sort_by(f64::total_cmp);
            // A4 with Hangul's default margins: the body starts 20 mm + 15 mm from the top.
            let expected: Vec<f64> = stored.iter().map(|&vpos| dip(5668.0 + 4252.0 + f64::from(vpos))).collect();
            if lines.len() != 3 || lines.iter().zip(&expected).any(|(drawn, expected)| (drawn - expected).abs() >= 0.5) {
                wrong.push(format!("{label}: lines drawn at {lines:?}, Hangul's positions {expected:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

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




impl EngineDocument {
    /// 원고지: turns a blank one-paragraph section 0 into a manuscript sheet of `columns` by
    /// `rows` square cells of `cell` (1/7200 inch) ruled in `color`, built the way Hangul 2024
    /// builds its own (measured 12-24/25): the section carries the 줄 격자, the 글자 격자 and the
    /// 원고지 형식 mark, the squares are a table on the 바탕쪽, and the body is one empty paragraph
    /// whose characters take a square each. Above the squares is a row for the page's heading,
    /// between two rows of squares a lower row for corrections.
    pub(crate) fn make_manuscript(
        &mut self, columns: u16, rows: u16, cell: u32, color: [u8; 3],
    ) -> Result<(), EditDocumentError> {
        use ::rhwp::document_core::PageNumberEdit;
        use ::rhwp::model::header_footer::{HeaderFooterApply, MasterPage};
        let (paper_width, paper_height) = {
            let section = self.core.document().sections.first().ok_or(EditDocumentError::InvalidRange)?;
            if section.paragraphs.len() != 1 || !section.paragraphs[0].text.is_empty() || cell < 1000 || columns == 0 || rows == 0
                || !section.section_def.master_pages.is_empty()
            {
                return Err(EditDocumentError::UnsupportedContent);
            }
            super::story_screens::paper(&section.section_def.page_def)
        };
        // Hangul's 200자 sheet: squares of 2834, 1133 between two rows, 5669 above the first.
        const SLIVER: u32 = 40;
        let gap = cell * 2 / 5;
        let head = cell * 2;
        let pitch = cell + gap;
        let grid_width = cell * u32::from(columns);
        let grid_height = pitch * u32::from(rows);
        // The body is exactly the squares wide and `rows` lines high (with less than a line to
        // spare), in the middle of the paper with the heading row above it.
        let left = paper_width.checked_sub(grid_width).ok_or(EditDocumentError::UnsupportedContent)? / 2;
        let spare = paper_height.checked_sub(grid_height + head + gap).ok_or(EditDocumentError::UnsupportedContent)?;
        let top = head + gap + spare / 2;
        let bottom = paper_height - top - grid_height - pitch / 2;
        if i16::try_from(pitch).is_err() || bottom > paper_height {
            return Err(EditDocumentError::UnsupportedContent);
        }
        // A full-width character is two thirds of its square (Hangul: 1920 in 2834).
        let font = cell * 2 / 3;
        let table_rows = rows * 2 + 2;
        self.atomic_edit(|core| {
            core.split_paragraph_native(0, 0, 0, None).map_err(|_| EditDocumentError::EditFailed)?;
            core.split_paragraph_native(0, 1, 0, None).map_err(|_| EditDocumentError::EditFailed)?;
            // The heading, "No." and the page's number, made as a body paragraph and moved into
            // its cell below.
            let [red, green, blue] = color;
            core.insert_text_native(0, 2, 0, "No.   ").map_err(|_| EditDocumentError::EditFailed)?;
            core.apply_char_format_native(0, 2, 0, 6, &format!(r#"{{"fontSize":{}}}"#, cell / 2)).map_err(|_| EditDocumentError::EditFailed)?;
            core.apply_char_format_native(0, 2, 0, 3, &format!(r##"{{"textColor":"#{red:02x}{green:02x}{blue:02x}"}}"##))
                .map_err(|_| EditDocumentError::EditFailed)?;
            core.apply_para_format_native(0, 2, r#"{"alignment":"right"}"#).map_err(|_| EditDocumentError::EditFailed)?;
            core.edit_beside_page_numbers_native(0, 2, PageNumberEdit::Insert { at: 6, total: false }).map_err(|_| EditDocumentError::EditFailed)?;
            core.create_table_native(0, 1, 0, table_rows, columns).map_err(|_| EditDocumentError::EditFailed)?;
            let control = core.document().sections[0].paragraphs[1].controls.iter()
                .position(|control| matches!(control, Control::Table(_))).ok_or(EditDocumentError::EditFailed)?;
            // The heading row and the rows between the lines are one cell each.
            for row in (0..table_rows).filter(|row| *row == 0 || row % 2 == 1) {
                if columns > 1 {
                    core.merge_table_cells_native(0, 1, control, row, 0, row, columns - 1).map_err(|_| EditDocumentError::EditFailed)?;
                }
            }
            // The ruling: thin solid lines in the sheet's colour, on every edge of the squares and
            // of the rows between them, under the heading row only.
            let first_fill = core.document().sections[0].paragraphs[1].controls.iter().find_map(|control| match control {
                Control::Table(table) => table.cells.first().map(|item| item.border_fill_id),
                _ => None,
            }).ok_or(EditDocumentError::EditFailed)?;
            let mut ruling = core.document().doc_info.border_fills.get(usize::from(first_fill).saturating_sub(1))
                .cloned().ok_or(EditDocumentError::EditFailed)?;
            ruling.raw_data = None;
            let [r, g, b] = color;
            let line = ::rhwp::model::style::BorderLine {
                line_type: ::rhwp::model::style::BorderLineType::Solid, width: 0, color: u32::from_le_bytes([r, g, b, 0]),
            };
            let mut heading = ruling.clone();
            for border in &mut ruling.borders {
                *border = line;
            }
            for (index, border) in heading.borders.iter_mut().enumerate() {
                // Left, right, top, bottom.
                *border = ::rhwp::model::style::BorderLine {
                    line_type: if index == 3 { ::rhwp::model::style::BorderLineType::Solid } else { ::rhwp::model::style::BorderLineType::None },
                    ..line
                };
            }
            core.document_mut().doc_info.border_fills.push(ruling);
            let ruling_id = u16::try_from(core.document().doc_info.border_fills.len()).map_err(|_| EditDocumentError::EditFailed)?;
            core.document_mut().doc_info.border_fills.push(heading);
            let heading_id = ruling_id + 1;
            // The cells hold a 1 pt line each, so a row is as high as it is told to be.
            let small = {
                let shapes = &mut core.document_mut().doc_info.char_shapes;
                let mut shape = shapes.first().cloned().ok_or(EditDocumentError::EditFailed)?;
                shape.raw_data = None;
                shape.base_size = 100;
                shapes.push(shape);
                u32::try_from(shapes.len() - 1).map_err(|_| EditDocumentError::EditFailed)?
            };
            // The squares' own paragraphs stay off the section's grids (Hangul's do too): on them, a
            // row lower than a line of the grid grows to a whole line.
            let off_grid = {
                let shapes = &mut core.document_mut().doc_info.para_shapes;
                let mut shape = shapes.first().cloned().ok_or(EditDocumentError::EditFailed)?;
                shape.raw_data = None;
                shape.attr1 &= !(1 << 8);
                shapes.push(shape);
                u16::try_from(shapes.len() - 1).map_err(|_| EditDocumentError::EditFailed)?
            };
            let title_shape = {
                let own = core.document().sections[0].paragraphs.iter().find(|paragraph| paragraph.text.starts_with("No."))
                    .map(|paragraph| usize::from(paragraph.para_shape_id)).ok_or(EditDocumentError::EditFailed)?;
                let shapes = &mut core.document_mut().doc_info.para_shapes;
                let mut shape = shapes.get(own).cloned().ok_or(EditDocumentError::EditFailed)?;
                shape.raw_data = None;
                shape.attr1 &= !(1 << 8);
                shapes.push(shape);
                u16::try_from(shapes.len() - 1).map_err(|_| EditDocumentError::EditFailed)?
            };
            core.insert_text_native(0, 0, 0, "가").map_err(|_| EditDocumentError::EditFailed)?;
            core.apply_char_format_native(0, 0, 0, 1, &format!(r#"{{"fontSize":{font}}}"#)).map_err(|_| EditDocumentError::EditFailed)?;
            // The writing: one character's first-line indent (kept in half units), on the section's grid.
            let indent = font * 2;
            core.apply_para_format_native(0, 0, &format!(r#"{{"indent":{indent},"spacingBefore":0,"spacingAfter":0}}"#))
                .map_err(|_| EditDocumentError::EditFailed)?;
            core.delete_text_native(0, 0, 0, 1).map_err(|_| EditDocumentError::EditFailed)?;
            let model = core.document_mut();
            let section = &mut model.sections[0];
            let mut sheet = section.paragraphs.split_off(1);
            // A new table leaves an empty paragraph after its own; the heading comes behind it.
            let title = sheet.iter().position(|paragraph| paragraph.text.starts_with("No.")).ok_or(EditDocumentError::EditFailed)?;
            let mut title = sheet.remove(title);
            sheet.truncate(1);
            title.para_shape_id = title_shape;
            for line in &mut title.line_segs {
                line.segment_width = i32::try_from(grid_width).unwrap_or(0);
            }
            let Some(Control::Table(table)) = sheet[0].controls.get_mut(control) else { return Err(EditDocumentError::EditFailed) };
            for item in &mut table.cells {
                let (height, fill) = match item.row {
                    0 => (head, heading_id),
                    row if row % 2 == 1 => (gap, ruling_id),
                    _ => (cell, ruling_id),
                };
                item.width = cell * u32::from(item.col_span.max(1));
                item.height = height;
                item.border_fill_id = fill;
                item.padding = Default::default();
                item.set_apply_inner_margin(true);
                for paragraph in &mut item.paragraphs {
                    paragraph.para_shape_id = off_grid;
                    for run in &mut paragraph.char_shapes {
                        run.char_shape_id = small;
                    }
                    // A line of that 1 pt size (Hangul shows an empty document for cells without lines).
                    for line in &mut paragraph.line_segs {
                        (line.line_height, line.text_height, line.baseline_distance, line.line_spacing) = (100, 100, 85, 60);
                        line.segment_width = i32::try_from(item.width).unwrap_or(0);
                    }
                }
            }
            if let Some(heading) = table.cells.iter_mut().find(|item| item.row == 0) {
                heading.vertical_align = ::rhwp::model::table::VerticalAlign::Bottom;
                heading.paragraphs = vec![title];
            }
            table.rebuild_grid();
            let common = &mut table.common;
            common.treat_as_char = false;
            common.vert_rel_to = ::rhwp::model::shape::VertRelTo::Paper;
            common.horz_rel_to = ::rhwp::model::shape::HorzRelTo::Paper;
            common.text_wrap = ::rhwp::model::shape::TextWrap::BehindText;
            common.allow_overlap = true;
            // The first row of squares stands around the first line: a line is drawn in the middle
            // of its pitch, so the square starts half a gap below the body's top.
            common.vertical_offset = top + gap / 2 - gap - head;
            common.horizontal_offset = left;
            common.attr = (common.attr & !(0x1 | 0x18 | 0x300 | 0xE0_0000)) | (1 << 14) | (4 << 21);
            (common.width, common.height) = (grid_width, head + gap + grid_height);
            // HWP places the table by its own margins, so it has none.
            common.margin = Default::default();
            (table.outer_margin_left, table.outer_margin_right, table.outer_margin_top, table.outer_margin_bottom) = (0, 0, 0, 0);
            // The header bytes kept from creation would win over these fields when saved as HWP.
            table.raw_ctrl_data.clear();
            table.raw_ctrl_seal = None;
            // The section's own definition and the one its first paragraph holds: the same changes
            // to both (each keeps fields the other does not).
            let right = (paper_width - left - grid_width).saturating_sub(SLIVER);
            let char_pitch = i16::try_from(cell).map_err(|_| EditDocumentError::UnsupportedContent)?;
            let master = MasterPage {
                apply_to: HeaderFooterApply::Both,
                paragraphs: sheet,
                text_width: grid_width + SLIVER,
                text_height: grid_height + pitch / 2,
                ..MasterPage::default()
            };
            let mut set = |definition: &mut ::rhwp::model::document::SectionDef| {
                let page = &mut definition.page_def;
                (page.margin_left, page.margin_right, page.margin_top, page.margin_bottom) = (left, right, top, bottom);
                (page.margin_header, page.margin_footer, page.margin_gutter) = (0, 0, 0);
                definition.line_grid = pitch as i16;
                definition.char_grid = char_pitch;
                // 원고지 형식 is bit 22; Hangul 2024 writes it with bit 29, which its own sections carry.
                definition.flags |= 1 << 22 | 1 << 29;
                definition.master_pages = vec![master.clone()];
                definition.raw_master_pages_seal = None;
            };
            set(&mut section.section_def);
            for control in &mut section.paragraphs[0].controls {
                if let Control::SectionDef(own) = control {
                    set(own);
                }
            }
            section.raw_stream = None;
            // An empty page request makes the engine take the section's new page and grids; the
            // body is then laid out on them.
            core.set_page_def_native(0, "{}").map_err(|_| EditDocumentError::EditFailed)?;
            core.relayout_section_body_native(0);
            Ok(())
        })
    }
}


#[cfg(test)]
mod manuscript_tests {
    use crate::{BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextRange, new_document, open_document};
    use ::rhwp::model::control::Control;

    #[test]
    fn a_manuscript_sheet_takes_writing_and_survives_saving() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        seed.inner.make_manuscript(20, 10, 2126, [230, 40, 40]).unwrap();
        let text_paragraph = BodyParagraph { section: 0, paragraph: 0 };
        seed.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: text_paragraph, bytes: 0..0 }, replacement: "가나다라마바사아자차카타파하가나다라마바사아자" }).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&seed.encode(format).unwrap()).unwrap();
            assert!(reopened.paragraph_text(text_paragraph).unwrap().starts_with("가나다"), "{format:?}");
            // Hangul's build: the grids and the 원고지 형식 mark on the section, the squares on the 바탕쪽.
            let definition = &reopened.inner.core.document().sections[0].section_def;
            assert_eq!((definition.char_grid, definition.line_grid, definition.flags >> 22 & 1), (2126, 2126 + 850, 1), "{format:?}");
            assert_eq!(definition.master_pages.len(), 1, "{format:?}");
            let Some(Control::Table(table)) = definition.master_pages[0].paragraphs[0].controls.iter().find(|control| matches!(control, Control::Table(_))) else { panic!("{format:?}") };
            assert_eq!((table.row_count, table.col_count), (22, 20), "{format:?}");
            // The heading: "No." and the page's number.
            let heading = &table.cells[0].paragraphs[0];
            assert!(heading.text.starts_with("No."), "{format:?} {heading:?}");
            assert!(heading.controls.iter().any(|control| matches!(control, Control::AutoNumber(_))), "{format:?}");
            assert_eq!(table.cells.iter().filter(|cell| (cell.width, cell.height) == (2126, 2126)).count(), 200, "{format:?}");
            assert_eq!(reopened.inner.core.document().sections[0].paragraphs.len(), 1, "{format:?}");
        }
    }

    /// The editing view gets the squares' lines in the sheet's colour, not one frame round them.
    #[test]
    fn the_squares_of_a_sheet_are_shown() {
        let mut sheet = new_document(NewDocument::default()).unwrap();
        sheet.inner.make_manuscript(20, 10, 2126, [230, 40, 40]).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let page = open_document(&sheet.encode(format).unwrap()).unwrap().layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
            let red = |upright: bool| page.rules.iter().filter(|rule| rule.color == [230, 40, 40] && (rule.from.0 == rule.to.0) == upright).count();
            assert!(page.tables.is_empty(), "{format:?} {:?}", page.tables);
            // Ten rows of squares: nineteen lines between the squares of each at least, and a line
            // above and below each row and the heading.
            assert!(red(true) >= 21 && red(false) >= 21, "{format:?} {} {}", red(true), red(false));
        }
    }

    /// The writing stands on the squares: twenty characters a line, a line a row of squares.
    #[test]
    fn writing_on_a_sheet_takes_a_square_a_character() {
        let mut sheet = new_document(NewDocument::default()).unwrap();
        sheet.inner.make_manuscript(20, 10, 2126, [0, 0, 0]).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        let text = "가".repeat(45);
        sheet.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: &text }).unwrap();
        let lines = &sheet.inner.core.document().sections[0].paragraphs[0].line_segs;
        // The first line starts a square in.
        assert_eq!(lines.iter().map(|line| line.text_start).collect::<Vec<_>>(), [0, 19 + 16, 39 + 16], "{lines:?}");
        // Two small letters or digits share a square, capitals do not (Hangul 2024, 12-26).
        for (text, second) in [("ab".repeat(30), 38), ("12".repeat(30), 38), ("AB".repeat(15), 19)] {
            let mut sheet = new_document(NewDocument::default()).unwrap();
            sheet.inner.make_manuscript(20, 10, 2834, [0, 0, 0]).unwrap();
            sheet.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: &text }).unwrap();
            let lines = &sheet.inner.core.document().sections[0].paragraphs[0].line_segs;
            assert_eq!(lines[1].text_start, second + 16, "{text} {lines:?}");
        }
    }
}


#[cfg(test)]
mod drop_cap_tests {
    use ::rhwp::model::control::Control;
    use ::rhwp::model::shape::ShapeObject;

    use crate::{BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, PageLength, TextPosition, TextRange, new_document, open_document};

    #[test]
    fn a_drop_cap_moves_the_first_letter_into_a_box_the_lines_wrap_beside() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        let text = "Dropcap paragraph with enough words to wrap over several lines so that the decorated first letter has text beside it and below it in the body of the page.";
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: text }).unwrap();
        let plain: Vec<_> = document.inner.core.document().sections[0].paragraphs[0].line_segs.iter().map(|seg| (seg.column_start, seg.segment_width, seg.vertical_pos)).collect();
        document.apply(DocumentEdit::InsertShape {
            at: TextPosition { paragraph, byte: 0 }, kind: 9, size: (PageLength(3000), PageLength(3000)),
            offset: (PageLength(8504), PageLength(9921)), text: "D",
        }).unwrap();
        let host = &document.inner.core.document().sections[0].paragraphs[0];
        assert!(host.text.starts_with("ropcap"), "{}", host.text);
        let Some(Control::Shape(shape)) = host.controls.iter().find(|control| matches!(control, Control::Shape(_))) else { panic!("no box") };
        let ShapeObject::Rectangle(rectangle) = shape.as_ref() else { panic!("not a box") };
        let inner = &rectangle.drawing.text_box.as_ref().unwrap().paragraphs[0];
        assert_eq!(inner.text, "D");
        let size = document.inner.core.document().doc_info.char_shapes[inner.char_shapes[0].char_shape_id as usize].base_size;
        let wrapped: Vec<_> = host.line_segs.iter().map(|seg| (seg.column_start, seg.segment_width, seg.vertical_pos)).collect();
        assert!(size >= 1500, "{size}");
        assert_ne!(plain, wrapped, "the first lines make room for the box");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert!(reopened.paragraph_text(paragraph).unwrap().starts_with("ropcap"), "{format:?}");
        }
    }
}
