//! Whole-section edits (용지, 단, 줄 번호, 구역 나누기·합치기) in sections holding any body content:
//! tables, pictures, notes, shapes, fields. The engine lays the content out again; what is
//! checked afterwards is that the content itself is still there, in the same order.
use ::rhwp::model::{
    control::Control,
    document::{Document as EngineModel, Section},
    paragraph::Paragraph,
};

use super::page_setup::matches_updated_section;
use super::preservation::copy_section_model;

/// A body paragraph's text, shape, style and the kinds of the controls in it. The section and
/// column definitions are left out: those are what the edits change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ParagraphContent {
    text: String,
    shape: u16,
    style: u8,
    controls: Vec<std::mem::Discriminant<Control>>,
    fields: usize,
}

pub(super) fn paragraph_content(paragraph: &Paragraph) -> ParagraphContent {
    ParagraphContent {
        text: paragraph.text.clone(),
        shape: paragraph.para_shape_id,
        style: paragraph.style_id,
        controls: paragraph.controls.iter()
            .filter(|control| !matches!(control, Control::SectionDef(_) | Control::ColumnDef(_)))
            .map(std::mem::discriminant).collect(),
        fields: paragraph.field_ranges.len(),
    }
}

pub(super) fn section_content(section: &Section) -> Vec<ParagraphContent> {
    section.paragraphs.iter().map(paragraph_content).collect()
}

/// Whether `actual` is `expected` after the engine laid it out again. Stored geometry inside
/// objects may follow the new width, so the content is compared when the models differ.
pub(super) fn laid_out_again(expected: &Section, actual: &Section) -> bool {
    matches_updated_section(copy_section_model(expected), actual, false)
        || matches_updated_section(copy_section_model(expected), actual, true)
        || section_content(expected) == section_content(actual)
}

/// Each section's content but `skip`'s: what an edit of that section must leave alone. Only
/// note numbers and layout may follow the edited section.
pub(super) fn other_content(document: &EngineModel, skip: std::ops::Range<usize>) -> Vec<Vec<ParagraphContent>> {
    document.sections.iter().enumerate().filter(|(index, _)| !skip.contains(index))
        .map(|(_, section)| section_content(section)).collect()
}

/// The text and the control kinds of sections one after the other, paragraph ends left out:
/// what splitting or joining them keeps.
pub(super) fn flat_content(sections: &[Section]) -> (String, Vec<std::mem::Discriminant<Control>>) {
    let mut text = String::new();
    let mut controls = Vec::new();
    for paragraph in sections.iter().flat_map(|section| &section.paragraphs) {
        text.push_str(&paragraph.text);
        controls.extend(paragraph_content(paragraph).controls);
    }
    (text, controls)
}

/// The core's splitting offset for the text position `scalar`: each note, object and 글자 겹치기
/// before the caret counts as one. The caret of a paragraph that a table opens is after the
/// table, and the one at a 글자 겹치기 after that, as typing there goes.
pub(super) fn split_offset(paragraph: &Paragraph, scalar: usize) -> usize {
    let positions = paragraph.control_text_positions();
    let before = paragraph.controls.iter().zip(&positions).filter(|(control, position)| match control {
        Control::CharOverlap(_) => **position <= scalar,
        Control::Shape(_) | Control::Table(_) | Control::Picture(_) | Control::Equation(_) | Control::Footnote(_)
        | Control::Endnote(_) | Control::AutoNumber(_) => {
            **position < scalar || (scalar == 0 && super::table_first_paragraph(paragraph) && matches!(control, Control::Table(_)))
        }
        _ => false,
    }).count();
    scalar + before
}
