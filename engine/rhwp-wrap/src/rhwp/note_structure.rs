use super::{
    body, character_shapes, copy_section_model, document_resource_state, has_unmapped_annotations,
    note_paragraph, other_section_state, raw_section_can_rebuild, section_model_digest,
    BodyNoteAddress, BodyNoteError, BodyNoteKind, BodyParagraph, Control, EditDocumentError,
    EngineDocument, Paragraph, TextPosition,
};

impl EngineDocument {
    pub(crate) fn add_body_note(&mut self, at: TextPosition, kind: BodyNoteKind) -> Result<BodyNoteAddress, BodyNoteError> {
        let owner = body(&self.core, at.paragraph)?;
        let scalar = owner.text.get(..at.byte).ok_or(BodyNoteError::InvalidRange)?.chars().count();
        if !supports_structure_edit(owner) || (owner.text.is_empty() && kind != BodyNoteKind::Footnote) {
            return Err(BodyNoteError::UnsupportedContent);
        }
        let BodyParagraph { section, paragraph } = at.paragraph;
        let document = self.core.document();
        let original = &document.sections[section];
        let mut expected = copy_section_model(original);
        if !raw_section_can_rebuild(original, &expected) {
            return Err(BodyNoteError::UnsupportedContent);
        }
        let owner = &mut expected.paragraphs[paragraph];
        let positions = owner.control_text_positions();
        let control = positions.iter().position(|&position| position > scalar).unwrap_or(owner.controls.len());
        if owner.controls.iter().enumerate().any(|(index, control)| {
            control.is_logical_inline() && positions.get(index) == Some(&scalar)
        }) {
            return Err(BodyNoteError::UnsupportedContent);
        }
        let styles = character_shapes(owner).ok_or(BodyNoteError::UnsupportedContent)?;
        // The underlying insertion does not shift text coordinates when there
        // are no text offsets, even though it still writes an inline slot.
        if !owner.char_offsets.is_empty() {
            let marker_start = match owner.char_offsets.get(scalar) {
                Some(&offset) => offset,
                None => {
                    let last = owner.text.chars().last().ok_or(BodyNoteError::UnsupportedContent)?;
                    owner.char_offsets.last().and_then(|offset| offset.checked_add(last.len_utf16() as u32))
                        .ok_or(BodyNoteError::UnsupportedContent)?
                }
            };
            for offset in &mut owner.char_offsets[scalar..] {
                *offset = offset.checked_add(8).ok_or(BodyNoteError::UnsupportedContent)?;
            }
            for shape in &mut owner.char_shapes {
                if shape.start_pos >= marker_start && shape.start_pos != 0 {
                    shape.start_pos = shape.start_pos.checked_add(8).ok_or(BodyNoteError::UnsupportedContent)?;
                }
            }
        }
        owner.align_ctrl_data_records();
        owner.char_count = owner.char_count.checked_add(8).ok_or(BodyNoteError::UnsupportedContent)?;
        owner.control_mask |= 1 << 0x11;
        owner.has_para_text = true;
        if character_shapes(owner).as_ref() != Some(&styles) {
            return Err(BodyNoteError::UnsupportedContent);
        }
        let address = BodyNoteAddress { anchor: at.paragraph, control, paragraph: 0, kind };
        let resources = document_resource_state(document);
        let neighbors = other_section_state(document, section);
        self.atomic_edit(|core| {
            match kind {
                BodyNoteKind::Footnote => core.insert_footnote_native(section, paragraph, scalar),
                BodyNoteKind::Endnote => core.insert_endnote_native(section, paragraph, scalar),
            }.map_err(|_| EditDocumentError::EditFailed)?;
            note_paragraph(core, address).map_err(|_| EditDocumentError::EditFailed)?;
            let document = core.document();
            let mut actual = copy_section_model(&document.sections[section]);
            let after = &mut actual.paragraphs[paragraph];
            if after.control_text_positions().get(control) != Some(&scalar)
                || after.ctrl_data_records.get(control) != Some(&None)
                || after.controls.len() != positions.len() + 1
            {
                return Err(EditDocumentError::EditFailed);
            }
            after.controls.remove(control);
            after.ctrl_data_records.remove(control);
            copy_layout(&mut expected.paragraphs[paragraph], after);
            if section_model_digest(&actual) != section_model_digest(&expected)
                || other_section_state(document, section) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(edit_error)?;
        Ok(address)
    }
}

fn supports_structure_edit(owner: &Paragraph) -> bool {
    !has_unmapped_annotations(owner)
        && !owner.text.chars().any(|ch| ch.is_control() || ch == '\u{fffc}')
        && owner.ctrl_data_records.len() <= owner.controls.len()
        && owner.controls.iter().all(|control| matches!(control,
            Control::SectionDef(_) | Control::ColumnDef(_) | Control::Footnote(_) | Control::Endnote(_)))
}

fn copy_layout(expected: &mut Paragraph, actual: &Paragraph) {
    expected.line_segs.clone_from(&actual.line_segs);
    expected.hwpx_axis_shift = actual.hwpx_axis_shift;
    expected.layout_only_fill_lines = actual.layout_only_fill_lines;
    expected.stored_text_partition_dirty = actual.stored_text_partition_dirty;
}

fn edit_error(error: EditDocumentError) -> BodyNoteError {
    match error {
        EditDocumentError::RecoveryFailed => BodyNoteError::RecoveryFailed,
        _ => BodyNoteError::UpdateFailed,
    }
}
