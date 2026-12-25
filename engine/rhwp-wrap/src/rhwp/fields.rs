use std::ops::Range;

use ::rhwp::model::{
    control::{Control, FieldType, Parameter, CTRL_CHAR_CODE_UNITS},
    paragraph::{FieldRange, Paragraph},
    raw_provenance::section_model_digest,
    shape::{Caption, ShapeObject},
};

use super::{
    has_unmapped_paragraph_metadata,
    preservation::{character_shapes, copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild},
    EngineDocument,
};
use crate::{BodyField, BodyFieldAddress, BodyFieldError, BodyParagraph, EditDocumentError, TextRange};
use crate::{CellInputField, CellInputFieldAddress};

fn has_unrepresentable_field_data(control: &Control) -> bool {
    let Control::Field(field) = control else { return false };
    // The pinned HWP memo tail writer emits a default list header. The
    // reader does not restore a non-default HWPX memo writing direction.
    if field.field_type == FieldType::Memo
        && field.memo_text_direction.as_deref().is_some_and(|direction| direction != "HORIZONTAL")
    {
        return true;
    }
    // A mail merge field made as Hangul makes one: HWP drops the other parameters, as Hangul's own
    // HWP save does, and they follow from the name again.
    if field.field_type == FieldType::MailMerge && field.parameters == super::mail_merge::hangul_parameters(&field.command) {
        return false;
    }
    let command = field.command.replace('\\', "");
    field.parameters.items.iter().any(|item| {
        let name = match item {
            Parameter::Boolean { name, .. } | Parameter::Integer { name, .. }
            | Parameter::Float { name, .. } | Parameter::String { name, .. } => name,
            Parameter::List(list) => &list.name,
        };
        match name.as_deref() {
            Some("Command" | "Number") => false,
            // A block bookmark has no command: HWP keeps its name and its property byte, as Hangul
            // 2024 saves one.
            Some("Prop") if field.field_type == FieldType::Bookmark => false,
            // Hangul 2024 also writes the parts of a field's command as parameters of their own
            // (every field of the files it made, 12-20): HWP keeps the command, and they follow
            // from it again.
            Some(name) if !command.is_empty() && DERIVED.contains(&name) => match item {
                Parameter::String { value, .. } if WORDS.contains(&name) => {
                    !command.contains(value.replace('\\', "").trim())
                }
                _ => false,
            },
            // HWP CTRL_DATA has no slots for the other HWPX field parameters.
            _ => true,
        }
    })
}

/// The parameters of Hangul's own fields that say again what the command says.
const DERIVED: [&str; 27] = [
    "Prop", "ID", "Author", "MemoShapeIDRef", "CreateDateTime", "Direction", "HelpState", "Formula", "ResultFormat", "LastResult",
    "DateFormat", "DateNation", "Category", "TargetType", "DocOpenType", "Path", "Property", "Format", "Fiexde",
    "RefContentType", "RefHyperLink", "RefOpenType", "RefPath", "RefType", "ToolTip", "FieldType", "FieldValue",
];
/// Those of them whose words must be in the command.
const WORDS: [&str; 8] = ["Author", "Direction", "HelpState", "Formula", "ResultFormat", "LastResult", "Path", "ToolTip"];

#[derive(Clone, Copy)]
struct StoryCheck {
    control: fn(&Control) -> bool,
    shape: fn(&ShapeObject) -> bool,
}

impl StoryCheck {
    fn paragraphs(self, paragraphs: &[Paragraph]) -> bool {
        paragraphs.iter().flat_map(|paragraph| &paragraph.controls).any(|control| {
            (self.control)(control) || match control {
                Control::Field(field) => self.paragraphs(&field.memo_paragraphs),
                Control::Table(table) => self.caption(table.caption.as_ref())
                    || table.cells.iter().any(|cell| self.paragraphs(&cell.paragraphs)),
                Control::Shape(shape) => self.shape(shape),
                Control::Picture(picture) => self.caption(picture.caption.as_ref()),
                Control::Header(header) => self.paragraphs(&header.paragraphs),
                Control::Footer(footer) => self.paragraphs(&footer.paragraphs),
                Control::Footnote(note) => self.paragraphs(&note.paragraphs),
                Control::Endnote(note) => self.paragraphs(&note.paragraphs),
                Control::HiddenComment(comment) => self.paragraphs(&comment.paragraphs),
                Control::SectionDef(section) => section.master_pages.iter()
                    .any(|page| self.paragraphs(&page.paragraphs)),
                _ => false,
            }
        })
    }

    fn caption(self, caption: Option<&Caption>) -> bool {
        caption.is_some_and(|caption| self.paragraphs(&caption.paragraphs))
    }

    fn shape(self, shape: &ShapeObject) -> bool {
        if (self.shape)(shape) {
            return true;
        }
        let special_caption = match shape {
            ShapeObject::Group(group) => return self.caption(group.caption.as_ref())
                || group.children.iter().any(|shape| self.shape(shape)),
            ShapeObject::Picture(picture) => return self.caption(picture.caption.as_ref()),
            ShapeObject::Chart(chart) => chart.caption.as_ref(),
            ShapeObject::Ole(ole) => ole.caption.as_ref(),
            _ => None,
        };
        self.caption(special_caption) || shape.drawing().is_some_and(|drawing| {
            self.caption(drawing.caption.as_ref()) || drawing.text_box.as_ref()
                .is_some_and(|text_box| self.paragraphs(&text_box.paragraphs))
        })
    }

    fn document(self, document: &EngineDocument) -> bool {
        document.core.document().sections.iter().any(|section| {
            self.paragraphs(&section.paragraphs)
                || section.section_def.master_pages.iter().any(|page| self.paragraphs(&page.paragraphs))
        })
    }
}

impl EngineDocument {
    pub(super) fn has_unrepresentable_hwp_field_data(&self) -> bool {
        StoryCheck { control: has_unrepresentable_field_data, shape: |_| false }.document(self)
    }

    pub(super) fn has_reserved_textbox_alignment(&self) -> bool {
        // HWPX has no vertAlign value for the reserved HWP LIST_HEADER code.
        StoryCheck {
            control: |_| false,
            shape: |shape| shape.drawing().and_then(|drawing| drawing.text_box.as_ref())
                .is_some_and(|text_box| ((text_box.list_attr >> 5) & 3) == 3),
        }.document(self)
    }
}

impl EngineDocument {
    pub(crate) fn cell_input_field(&self, address: CellInputFieldAddress) -> Option<CellInputField<'_>> {
        let field = self.cell_input_field_in(address.paragraph)?;
        (field.address == address).then_some(field)
    }

    pub(super) fn cell_input_field_in(&self, target: crate::CellParagraph) -> Option<CellInputField<'_>> {
        let table = super::body_table(&self.core, target.table)?;
        let (_, cell) = super::unmerged_cell(table, target.row, target.column).ok()?;
        if table.common.locked || cell.cell_protect() {
            return None;
        }
        let paragraph = cell.paragraphs.get(target.paragraph)?;
        read_simple_cell_field(target, paragraph)
    }
}

pub(super) fn read_simple_cell_field(target: crate::CellParagraph, paragraph: &Paragraph) -> Option<CellInputField<'_>> {
    let [Control::Field(field)] = paragraph.controls.as_slice() else { return None };
    let [range] = paragraph.field_ranges.as_slice() else { return None };
    if range.control_idx != 0 || field.field_type != FieldType::ClickHere
        || field.field_id == 0 || field.ctrl_id == 0
        || range.inner_slot_count != 0
    {
        return None;
    }
    let bytes = range_bytes(&paragraph.text, range)?;
    let value = &paragraph.text[bytes.clone()];
    if value.is_empty() || value.chars().any(|ch| ch.is_control() || ch == '\u{fffc}') {
        return None;
    }
    let address = CellInputFieldAddress { paragraph: target, control: 0, field_id: field.field_id };
    Some(CellInputField { address, bytes, value })
}

impl EngineDocument {
    pub(crate) fn body_fields(&self) -> Result<Vec<BodyField>, BodyFieldError> {
        let mut fields = Vec::new();
        for (section, value) in self.core.document().sections.iter().enumerate() {
            for (paragraph, owner) in value.paragraphs.iter().enumerate() {
                let anchor = BodyParagraph { section, paragraph };
                for range in &owner.field_ranges {
                    let Some(Control::Field(field)) = owner.controls.get(range.control_idx) else { continue };
                    if field.field_type != FieldType::ClickHere || range.inner_slot_count != 0 {
                        continue;
                    }
                    let bytes = range_bytes(&owner.text, range).ok_or(BodyFieldError::UnsupportedContent)?;
                    fields.push(BodyField {
                        address: BodyFieldAddress { anchor, control: range.control_idx, field_id: field.field_id },
                        range: TextRange { paragraph: anchor, bytes: bytes.clone() },
                        name: field.field_name().map(str::to_owned),
                        value: owner.text[bytes].to_owned(),
                    });
                }
            }
        }
        Ok(fields)
    }

    /// Empty body 누름틀 and their prompt text, which Hangul shows in their place.
    pub(crate) fn empty_field_guides(&self) -> Vec<(crate::TextPosition, String)> {
        let mut guides = Vec::new();
        for (section, value) in self.core.document().sections.iter().enumerate() {
            for (paragraph, owner) in value.paragraphs.iter().enumerate() {
                for range in &owner.field_ranges {
                    let Some(Control::Field(field)) = owner.controls.get(range.control_idx) else { continue };
                    if field.field_type != FieldType::ClickHere || range.start_char_idx != range.end_char_idx {
                        continue;
                    }
                    let Some(bytes) = range_bytes(&owner.text, range) else { continue };
                    let guide = field.guide_text().unwrap_or("").to_owned();
                    if guide.is_empty() {
                        continue;
                    }
                    let anchor = BodyParagraph { section, paragraph };
                    guides.push((crate::TextPosition { paragraph: anchor, byte: bytes.start }, guide));
                }
            }
        }
        guides
    }

    /// Typing and deleting inside a 누름틀, which stay in it as in Hangul: in an empty one, in the
    /// middle of one with text, and at its end right after typing there. None where the edit is
    /// not inside one; text typed before it, or at its end after the caret came from elsewhere,
    /// goes outside.
    pub(super) fn edit_in_field(
        &mut self, range: &TextRange, replacement: &str, snapshot: Option<u32>,
    ) -> Result<Option<super::AppliedEdit>, EditDocumentError> {
        use super::body_objects::{kept, with_objects};
        use EditDocumentError::EditFailed;
        let typing = self.field_typing.take().filter(|at| at.paragraph == range.paragraph);
        let target = range.paragraph;
        let Ok(paragraph) = with_objects(&self.core, target) else { return Ok(None) };
        let Some(selected) = paragraph.text.get(range.bytes.clone()) else { return Ok(None) };
        if selected == replacement || replacement.chars().any(char::is_control) || replacement.contains('\u{fffc}') {
            return Ok(None);
        }
        let start = paragraph.text[..range.bytes.start].chars().count();
        let count = selected.chars().count();
        let end = start + count;
        let found = paragraph.field_ranges.iter().position(|field| {
            let (first, last) = (field.start_char_idx, field.end_char_idx);
            matches!(paragraph.controls.get(field.control_idx), Some(Control::Field(owner))
                if owner.field_type == FieldType::ClickHere && owner.ctrl_id != 0) && field.inner_slot_count == 0
                && if count > 0 { first <= start && end <= last } else {
                    first == last && start == first || first < start && start < last
                        || start == last && first < last && typing.as_ref().is_some_and(|at| at.byte == range.bytes.start)
                }
        });
        let Some(found) = found else { return Ok(None) };
        let field = &paragraph.field_ranges[found];
        let (first, last) = (field.start_char_idx, field.end_char_idx);
        let Some(Control::Field(owner)) = paragraph.controls.get(field.control_idx) else { return Ok(None) };
        let id = owner.field_id;
        // Text at the ends, or in place of some, is set as the field's value: which side of its end
        // marks it is on is then known.
        let whole = !replacement.is_empty() && (count > 0 || start == first || start == last);
        if whole && self.core.collect_all_fields().iter().filter(|info| info.field.field_id == id).count() != 1 {
            return Ok(None);
        }
        let added = replacement.chars().count();
        let value: String = paragraph.text.chars().skip(first).take(start - first).chain(replacement.chars())
            .chain(paragraph.text.chars().skip(end).take(last - end)).collect();
        let ranges: Vec<(usize, usize)> = paragraph.field_ranges.iter().enumerate().map(|(index, other)| {
            let moved = |place: usize| place + added - count;
            let (from, to) = (other.start_char_idx, other.end_char_idx);
            if index == found { (from, moved(to)) }
            else if from >= last && index > found { (moved(from), moved(to)) }
            else if to >= last && from <= first && index < found && to > first { (from, moved(to)) }
            else { (from, to) }
        }).collect();
        let controls = kept(paragraph);
        let mut expected = paragraph.text.clone();
        expected.replace_range(range.bytes.clone(), replacement);
        let apply = |core: &mut super::DocumentCore| {
            if whole {
                core.set_field_value_by_id(id, &value).map_err(|_| EditFailed)?;
            } else if count > 0 {
                core.delete_text_native(target.section, target.paragraph, start, count).map_err(|_| EditFailed)?;
            } else {
                core.insert_text_at_caret_native(target.section, target.paragraph, start, true, replacement).map_err(|_| EditFailed)?;
            }
            let paragraph = super::body_paragraph(core, target).ok_or(EditFailed)?;
            (paragraph.text == expected && kept(paragraph) == controls
                && paragraph.field_ranges.iter().map(|field| (field.start_char_idx, field.end_char_idx)).eq(ranges.iter().copied()))
                .then_some(()).ok_or(EditFailed)
        };
        match snapshot {
            Some(snapshot) => Self::apply_with_rollback(&mut self.core, snapshot, apply)?,
            None => self.atomic_edit(apply)?,
        }
        let after = crate::TextPosition { paragraph: target, byte: range.bytes.start + replacement.len() };
        if start + added == last + added - count {
            self.field_typing = Some(after);
        }
        Ok(Some(super::AppliedEdit { changed: true, affected_from: target, insertion_end: Some(after) }))
    }

    fn supported_body_field(&self, address: BodyFieldAddress) -> Result<(&Paragraph, &FieldRange, Range<usize>), BodyFieldError> {
        let anchor = address.anchor;
        let owner = super::body_paragraph(&self.core, anchor).ok_or(BodyFieldError::NotFound)?;
        let Some(Control::Field(field)) = owner.controls.get(address.control) else { return Err(BodyFieldError::NotFound) };
        if field.field_type != FieldType::ClickHere || field.field_id != address.field_id || field.ctrl_id == 0 {
            return Err(BodyFieldError::NotFound);
        }
        let [range] = owner.field_ranges.as_slice() else { return Err(BodyFieldError::UnsupportedContent) };
        if range.control_idx != address.control || range.inner_slot_count != 0 || has_unmapped_paragraph_metadata(owner)
            || owner.text.chars().any(|ch| ch.is_control() || ch == '\u{fffc}')
            || owner.controls.len() != address.control + 1
            || !owner.controls[..address.control].iter().all(|control| matches!(control, Control::SectionDef(_) | Control::ColumnDef(_)))
        {
            return Err(BodyFieldError::UnsupportedContent);
        }
        let bytes = range_bytes(&owner.text, range).ok_or(BodyFieldError::UnsupportedContent)?;
        let (offsets, count) = field_stream_offsets(
            &owner.text, address.control, range.start_char_idx, range.end_char_idx,
        ).ok_or(BodyFieldError::UnsupportedContent)?;
        if owner.char_offsets != offsets || owner.char_count != count {
            return Err(BodyFieldError::UnsupportedContent);
        }
        let mut fields = self.core.collect_all_fields().into_iter().filter(|info| info.field.field_id == address.field_id);
        let info = fields.next().ok_or(BodyFieldError::UnsupportedContent)?;
        if fields.next().is_some() || info.location.section_index != anchor.section || info.location.para_index != anchor.paragraph
            || !info.location.nested_path.is_empty() || info.field_range_index != 0 || info.value != owner.text[bytes.clone()]
        {
            return Err(BodyFieldError::UnsupportedContent);
        }
        Ok((owner, range, bytes))
    }

    pub(crate) fn body_field_view_text(&self, address: BodyFieldAddress) -> Result<&str, BodyFieldError> {
        let (owner, _, bytes) = self.supported_body_field(address)?;
        if bytes.is_empty() {
            return Err(BodyFieldError::UnsupportedContent);
        }
        Ok(&owner.text[bytes])
    }

    pub(crate) fn replace_body_field_value(&mut self, address: BodyFieldAddress, value: &str) -> Result<bool, BodyFieldError> {
        if value.chars().any(char::is_control) || value.contains('\u{fffc}') {
            return Err(BodyFieldError::InvalidText);
        }
        let anchor = address.anchor;
        let (owner, range, bytes) = self.supported_body_field(address)?;
        let start = range.start_char_idx;
        let old_end = range.end_char_idx;
        let new_end = start + value.chars().count();
        let mut styles = character_shapes(owner).ok_or(BodyFieldError::UnsupportedContent)?;
        if owner.text[bytes.clone()] == *value {
            return Ok(false);
        }
        let style_id = styles.get(start).copied().or_else(|| styles.last().copied())
            .or_else(|| owner.char_shapes.first().map(|shape| shape.char_shape_id))
            .ok_or(BodyFieldError::UnsupportedContent)?;
        if !value.is_empty() && styles[start..old_end].iter().any(|&style| style != style_id) {
            return Err(BodyFieldError::UnsupportedContent);
        }
        styles.splice(start..old_end, std::iter::repeat_n(style_id, new_end - start));

        let document = self.core.document();
        let section = &document.sections[anchor.section];
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(BodyFieldError::UnsupportedContent);
        }
        let target = &mut expected.paragraphs[anchor.paragraph];
        target.text.replace_range(bytes, value);
        let (offsets, count) = field_stream_offsets(&target.text, address.control, start, new_end)
            .ok_or(BodyFieldError::UnsupportedContent)?;
        target.char_offsets = offsets;
        target.char_count = count;
        target.field_ranges[0].end_char_idx = new_end;
        if !value.is_empty() {
            let Control::Field(field) = &mut target.controls[address.control] else { return Err(BodyFieldError::NotFound) };
            field.properties |= 1 << 15;
        }
        let neighbors = other_section_state(document, anchor.section);
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            core.set_field_value_by_id(address.field_id, value).map_err(|_| EditDocumentError::EditFailed)?;
            let document = core.document();
            let actual = &document.sections[anchor.section];
            let owner = &actual.paragraphs[anchor.paragraph];
            if character_shapes(owner).as_ref() != Some(&styles) {
                return Err(EditDocumentError::EditFailed);
            }
            expected.paragraphs[anchor.paragraph].char_shapes.clone_from(&owner.char_shapes);
            for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
                before.line_segs.clone_from(&after.line_segs);
                before.hwpx_axis_shift = after.hwpx_axis_shift;
                before.layout_only_fill_lines = after.layout_only_fill_lines;
                before.stored_text_partition_dirty = after.stored_text_partition_dirty;
            }
            if section_model_digest(actual) != section_model_digest(&expected)
                || other_section_state(document, anchor.section) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => BodyFieldError::RecoveryFailed,
            _ => BodyFieldError::UpdateFailed,
        })?;
        Ok(true)
    }
}

pub(super) fn supports_body_caret(paragraph: &::rhwp::model::paragraph::Paragraph) -> bool {
    let [range] = paragraph.field_ranges.as_slice() else { return false };
    range.inner_slot_count == 0 && paragraph.controls.iter().enumerate().all(|(index, control)| {
        match control {
            Control::SectionDef(_) | Control::ColumnDef(_) => index < range.control_idx,
            Control::Field(field) => index == range.control_idx && field.field_type == FieldType::ClickHere,
            _ => false,
        }
    }) && matches!(paragraph.controls.get(range.control_idx), Some(Control::Field(_)))
}

pub(super) fn range_bytes(text: &str, field: &FieldRange) -> Option<Range<usize>> {
    let indices = || text.char_indices().map(|(byte, _)| byte).chain(std::iter::once(text.len()));
    let start = indices().nth(field.start_char_idx)?;
    let end = indices().nth(field.end_char_idx)?;
    text.get(start..end).map(|_| start..end)
}

fn field_stream_offsets(text: &str, leading_controls: usize, start: usize, end: usize) -> Option<(Vec<u32>, u32)> {
    let prefix = u32::try_from(leading_controls).ok()?.checked_mul(CTRL_CHAR_CODE_UNITS)?;
    let count = u32::try_from(text.encode_utf16().count()).ok()?.checked_add(prefix)?
        .checked_add(2 * CTRL_CHAR_CODE_UNITS + 1)?;
    let mut next = prefix;
    let positions = text.chars().enumerate().map(|(index, ch)| {
        let here = next + CTRL_CHAR_CODE_UNITS * (u32::from(index == start) + u32::from(index == end));
        next = here + ch.len_utf16() as u32;
        here
    }).collect();
    Some((positions, count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, NewDocument};

    #[test]
    fn reserved_hwp_textbox_alignment_rejects_only_cross_format_save() {
        use crate::{DocumentFormat, EncodeDocumentError, open_document};
        let source = include_bytes!("../../../../apps/editor-native/tests/fixtures/textbox-reserved-alignment.hwp");
        let mut document = open_document(source).unwrap();
        assert_eq!(document.encode(DocumentFormat::Hwpx), Err(EncodeDocumentError::ContentLoss));
        let encoded = document.encode(DocumentFormat::Hwp).unwrap();
        let reopened = open_document(&encoded).unwrap();
        assert!(reopened.inner.has_reserved_textbox_alignment());
        assert_eq!(reopened.encode(DocumentFormat::Hwpx), Err(EncodeDocumentError::ContentLoss));
        let control = document.inner.core.document().sections[0].paragraphs[0].controls.iter()
            .position(|control| matches!(control, Control::Shape(_))).unwrap();
        let Control::Shape(shape) = &reopened.inner.core.document().sections[0].paragraphs[0].controls[control]
            else { panic!("text box owner changed") };
        assert_eq!(shape.drawing().unwrap().text_box.as_ref().unwrap().list_attr, 0x10060);
        let Control::Shape(shape) = &mut document.inner.core.document_mut().sections[0].paragraphs[0].controls[control]
            else { panic!("text box owner changed") };
        shape.drawing_mut().unwrap().text_box.as_mut().unwrap().list_attr = 3 << 5;
        for alignment in ["Top", "Center", "Bottom"] {
            document.inner.core.set_shape_properties_native(
                0, 0, control, &format!(r#"{{"tbVerticalAlign":"{alignment}"}}"#),
            ).unwrap();
            assert!(!document.inner.has_reserved_textbox_alignment());
            let converted = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
            let roundtrip = open_document(&converted.encode(DocumentFormat::Hwp).unwrap()).unwrap();
            for copy in [&converted, &roundtrip] {
                let properties = copy.inner.core.get_shape_properties_native(0, 0, control).unwrap();
                let properties: serde_json::Value = serde_json::from_str(&properties).unwrap();
                assert_eq!(properties["tbVerticalAlign"], alignment);
                assert_eq!(properties["tbVerticalAlignKnown"], true);
            }
        }
    }

    #[test]
    fn hwpx_only_field_parameter_refuses_hwp_but_keeps_the_hwpx_copy() {
        let mut fixture = new_document(NewDocument::default()).unwrap();
        fixture.inner.core.insert_click_here_field_at(0, 0, 0, "입력", "", "이름", true).unwrap();
        let field = fixture.inner.core.document_mut().sections[0].paragraphs[0].controls.iter_mut()
            .find_map(|control| match control { Control::Field(field) => Some(field), _ => None }).unwrap();
        field.parameters.items.push(Parameter::Integer { name: Some("Direction".into()), value: 1 });
        let xml = fixture.encode(DocumentFormat::Hwpx).unwrap();
        let parsed = open_document(&xml).unwrap();
        assert!(parsed.inner.has_unrepresentable_hwp_field_data());
        assert_eq!(parsed.encode(DocumentFormat::Hwp), Err(crate::EncodeDocumentError::ContentLoss));
        let reopened = open_document(&parsed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert!(reopened.inner.has_unrepresentable_hwp_field_data());
    }

    #[test]
    fn table_cell_memo_preserves_ownership_or_refuses_lossy_hwp_conversion() {
        use ::rhwp::model::control::Field;
        use crate::EncodeDocumentError;

        fn memo_in_first_cell(document: &mut crate::Document) -> &mut Field {
            let cell = document.inner.core.document_mut().sections[0].paragraphs.iter_mut()
                .flat_map(|paragraph| &mut paragraph.controls)
                .find_map(|control| match control {
                    Control::Table(table) => table.cells.iter_mut()
                        .find(|cell| cell.row == 0 && cell.col == 0),
                    _ => None,
                })
                .unwrap();
            let owner = &mut cell.paragraphs[0];
            assert_eq!(owner.text, "구분");
            let field = owner.controls.iter_mut().find_map(|control| match control {
                Control::Field(field) if field.field_type == FieldType::Memo => Some(field),
                _ => None,
            }).unwrap();
            assert_eq!(field.memo_index, 2);
            assert_eq!(field.memo_paragraphs[0].text, "Cell memo");
            field
        }

        let source = include_bytes!("../../tests/fixtures/n002-cell-memo-vertical.hwpx");
        let mut document = open_document(source).unwrap();
        assert_eq!(memo_in_first_cell(&mut document).memo_text_direction.as_deref(), Some("VERTICAL"));
        let before = document.encode(DocumentFormat::Hwpx).unwrap();
        assert!(matches!(document.encode(DocumentFormat::Hwp), Err(EncodeDocumentError::ContentLoss)));
        assert_eq!(document.encode(DocumentFormat::Hwpx).unwrap(), before);
        let mut same_format = open_document(&before).unwrap();
        assert_eq!(memo_in_first_cell(&mut same_format).memo_text_direction.as_deref(), Some("VERTICAL"));

        // The same memo with default writing direction can roundtrip through HWP.
        memo_in_first_cell(&mut document).memo_text_direction = None;
        let horizontal = document.encode(DocumentFormat::Hwpx).unwrap();
        let hwp = open_document(&horizontal).unwrap().encode(DocumentFormat::Hwp).unwrap();
        let mut binary = open_document(&hwp).unwrap();
        assert_eq!(memo_in_first_cell(&mut binary).memo_text_direction, None);
        let hwpx = binary.encode(DocumentFormat::Hwpx).unwrap();
        let mut reopened = open_document(&hwpx).unwrap();
        assert_eq!(memo_in_first_cell(&mut reopened).memo_text_direction, None);
    }

    #[test]
    fn typing_away_from_fields_keeps_them_in_both_formats() {
        let mut document = new_document(NewDocument::default()).unwrap();
        document.inner.core.insert_text_native(0, 0, 0, "이름: 끝메모 문단").unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let second = BodyParagraph { section: 0, paragraph: 1 };
        let split = crate::TextPosition { paragraph: anchor, byte: "이름: 끝".len() };
        document.apply(crate::DocumentEdit::SplitParagraph { at: split }).unwrap();
        let field_at = crate::TextPosition { paragraph: anchor, byte: "이름: ".len() };
        document.apply(crate::DocumentEdit::InsertInputField { at: field_at, guide: "입력" }).unwrap();
        let memo_at = crate::TextPosition { paragraph: second, byte: "메모".len() };
        document.apply(crate::DocumentEdit::InsertMemo { at: memo_at, text: "확인", author: "사용자" }).unwrap();
        // Typing in the memo's paragraph, away from the memo, is accepted too.
        let memo_text = document.paragraph_text(second).unwrap().to_owned();
        let tail = crate::TextRange { paragraph: second, bytes: memo_text.len()..memo_text.len() };
        let result = document.apply(crate::DocumentEdit::ReplaceText { range: tail, replacement: "입니다" });
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(document.paragraph_text(second).unwrap(), "메모 문단입니다");
        let text = document.paragraph_text(anchor).unwrap().to_owned();
        assert_eq!(text, "이름: 끝");
        // Typing at the end, well away from both, is accepted.
        let end = crate::TextRange { paragraph: anchor, bytes: text.len()..text.len() };
        document.apply(crate::DocumentEdit::ReplaceText { range: end, replacement: "입니다" }).unwrap();
        assert_eq!(document.paragraph_text(anchor).unwrap(), "이름: 끝입니다");
        // Typing at the field's place fills it, and taking that out leaves it empty again.
        let at_field = crate::TextRange { paragraph: anchor, bytes: field_at.byte..field_at.byte };
        document.apply(crate::DocumentEdit::ReplaceText { range: at_field, replacement: "x" }).unwrap();
        assert_eq!(document.body_fields().unwrap()[0].value, "x");
        let typed = crate::TextRange { paragraph: anchor, bytes: field_at.byte..field_at.byte + 1 };
        document.apply(crate::DocumentEdit::ReplaceText { range: typed, replacement: "" }).unwrap();
        let field = document.body_fields().unwrap().pop().unwrap();
        assert_eq!(field.range.bytes, field_at.byte..field_at.byte);
        assert_eq!(document.body_memos().unwrap().pop().unwrap().position, memo_at);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(anchor).unwrap(), "이름: 끝입니다", "{format:?}");
            assert_eq!(reopened.body_fields().unwrap().len(), 1, "{format:?}");
            assert_eq!(reopened.body_memos().unwrap().len(), 1, "{format:?}");
        }
    }

    #[test]
    fn inserted_memo_is_listed_with_its_text_and_author() {
        let mut document = new_document(NewDocument::default()).unwrap();
        document.inner.core.insert_text_native(0, 0, 0, "검토할 문장").unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let at = crate::TextPosition { paragraph: anchor, byte: "검토할".len() };
        document.apply(crate::DocumentEdit::InsertMemo { at, text: "다시 확인", author: "사용자" }).unwrap();
        let memo = document.body_memos().unwrap().pop().unwrap();
        assert_eq!((memo.position, memo.text.as_str(), memo.author.as_str()), (at, "다시 확인", "사용자"));
        assert_eq!(document.paragraph_text(anchor).unwrap(), "검토할 문장");
        assert!(document.apply(crate::DocumentEdit::InsertMemo { at, text: "", author: "사용자" }).is_err());
    }

    #[test]
    fn inserted_input_field_is_listed_and_takes_a_value() {
        let mut document = new_document(NewDocument::default()).unwrap();
        document.inner.core.insert_text_native(0, 0, 0, "Name: ").unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let at = crate::TextPosition { paragraph: anchor, byte: "Name: ".len() };
        document.apply(crate::DocumentEdit::InsertInputField { at, guide: "여기에 입력" }).unwrap();
        let field = document.body_fields().unwrap().pop().unwrap();
        assert_eq!(field.range, TextRange { paragraph: anchor, bytes: at.byte..at.byte });
        assert_eq!(document.empty_field_guides(), vec![(at, "여기에 입력".to_owned())]);
        assert!(document.replace_body_field_value(field.address, "홍길동").unwrap());
        assert!(document.empty_field_guides().is_empty());
        assert_eq!(document.paragraph_text(anchor).unwrap(), "Name: 홍길동");
        assert!(document.apply(crate::DocumentEdit::InsertInputField { at, guide: "줄\n바꿈" }).is_err());
    }

    #[test]
    fn body_input_field_value_preserves_identity_and_surrounding_text() {
        let mut fixture = new_document(NewDocument::default()).unwrap();
        let core = &mut fixture.inner.core;
        core.insert_text_native(0, 0, 0, "가😀나다").unwrap();
        core.insert_click_here_field_at(0, 0, 2, "입력", "", "신청자", true).unwrap();
        let id = core.collect_all_fields()[0].field.field_id;
        core.set_field_value_by_id(id, "기존").unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let start = "가😀".len();
        for storage in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&fixture.encode(storage).unwrap()).unwrap();
            let field = document.body_fields().unwrap().pop().unwrap();
            assert_eq!(field.name.as_deref(), Some("신청자"));
            assert_eq!(field.range, TextRange { paragraph: anchor, bytes: start..start + "기존".len() });
            assert_eq!(field.value, "기존");
            assert_eq!(document.body_field_view_text(field.address), Ok("기존"));
            let mut other = field.address;
            other.field_id = other.field_id.wrapping_add(1);
            assert!(document.body_field_view_text(other).is_err());
            assert_eq!(document.replace_body_field_value(field.address, "줄\n바꿈"), Err(BodyFieldError::InvalidText));
            let checkpoint = document.checkpoint().unwrap();
            assert!(document.replace_body_field_value(field.address, "새🙂").unwrap());
            assert!(!document.replace_body_field_value(field.address, "새🙂").unwrap());
            let mut reopened = open_document(&document.encode(storage).unwrap()).unwrap();
            let changed = reopened.body_fields().unwrap().pop().unwrap();
            assert_eq!(changed.address, field.address);
            assert_eq!(changed.name, field.name);
            assert_eq!(changed.range.bytes, start..start + "새🙂".len());
            assert_eq!(changed.value, "새🙂");
            assert_eq!(reopened.body_field_view_text(changed.address), Ok("새🙂"));
            assert_eq!(reopened.paragraph_text(anchor).unwrap(), "가😀새🙂나다");
            assert!(reopened.replace_body_field_value(changed.address, "").unwrap());
            let emptied = open_document(&reopened.encode(storage).unwrap()).unwrap();
            let empty = emptied.body_fields().unwrap().pop().unwrap();
            assert_eq!(empty.range.bytes, start..start);
            assert_eq!(empty.value, "");
            assert_eq!(emptied.body_field_view_text(empty.address), Err(BodyFieldError::UnsupportedContent));
            assert_eq!(emptied.paragraph_text(anchor).unwrap(), "가😀나다");
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.body_fields().unwrap(), vec![field]);
            let owner = &mut document.inner.core.document_mut().sections[0].paragraphs[0];
            let offsets = owner.char_offsets.clone();
            owner.char_offsets[0] += 1;
            assert_eq!(document.body_field_view_text(changed.address), Err(BodyFieldError::UnsupportedContent), "{storage:?} damaged offsets");
            assert_eq!(document.replace_body_field_value(changed.address, "기존"), Err(BodyFieldError::UnsupportedContent));
            let owner = &mut document.inner.core.document_mut().sections[0].paragraphs[0];
            let mut malformed = offsets.clone();
            malformed[0] += 1;
            assert_eq!(owner.char_offsets, malformed);
            owner.char_offsets = offsets;
            let overlapping = owner.field_ranges[0].clone();
            owner.field_ranges.push(overlapping);
            let before = document.inner.core.document().sections[0].paragraphs[0].field_ranges.len();
            assert_eq!(document.body_field_view_text(changed.address), Err(BodyFieldError::UnsupportedContent));
            assert_eq!(document.inner.core.document().sections[0].paragraphs[0].field_ranges.len(), before);
        }
    }
}
