use super::{
    body, character_shapes, copy_section_model, document_resource_state, has_unmapped_annotations,
    note_paragraph, raw_section_can_rebuild, section_model_digest,
    BodyNoteAddress, BodyNoteError, BodyNoteKind, BodyParagraph, Control, EditDocumentError,
    EngineDocument, Paragraph, TextPosition,
};

impl EngineDocument {
    pub(crate) fn add_body_note(&mut self, at: TextPosition, kind: BodyNoteKind) -> Result<BodyNoteAddress, BodyNoteError> {
        match self.add_plain_body_note(at, kind) {
            Err(BodyNoteError::UnsupportedContent) => {
                let control = self.add_note_beside_objects(at, kind == BodyNoteKind::Endnote).map_err(|error| match error {
                    EditDocumentError::UnsupportedContent => BodyNoteError::UnsupportedContent,
                    EditDocumentError::InvalidRange => BodyNoteError::InvalidRange,
                    error => edit_error(error),
                })?;
                Ok(BodyNoteAddress { anchor: at.paragraph, control, paragraph: 0, kind })
            }
            done => done,
        }
    }

    fn add_plain_body_note(&mut self, at: TextPosition, kind: BodyNoteKind) -> Result<BodyNoteAddress, BodyNoteError> {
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
        let neighbors = numbered_neighbors(document, section);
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
            // The engine renumbers the notes after the new one, here and in sections numbered
            // on from this one (Hangul 2024's 앞 구역에 이어서); only their numbers may change.
            if digest_without_note_numbers(&actual) != digest_without_note_numbers(&expected)
                || !neighbors_kept(&numbered_neighbors(document, section), &neighbors)
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(edit_error)?;
        Ok(address)
    }
}

pub(in crate::rhwp) fn supports_structure_edit(owner: &Paragraph) -> bool {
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

/// `section`'s model digest with every footnote and endnote number left out.
pub(in crate::rhwp) fn digest_without_note_numbers(section: &::rhwp::model::document::Section) -> [u8; 32] {
    let mut copy = copy_section_model(section);
    clear_note_numbers(&mut copy.paragraphs);
    section_model_digest(&copy)
}

/// The digest of `paragraphs` (layout left out) with every footnote and endnote number left out.
pub(in crate::rhwp) fn paragraphs_digest_without_note_numbers(paragraphs: &[Paragraph]) -> [u8; 32] {
    let mut copy = paragraphs.to_vec();
    for paragraph in &mut copy {
        paragraph.line_segs.clear();
        paragraph.layout_only_fill_lines = 0;
        paragraph.hwpx_axis_shift = Default::default();
    }
    clear_note_numbers(&mut copy);
    ::rhwp::model::raw_provenance::record_digest(&copy)
}

fn clear_note_numbers(paragraphs: &mut [Paragraph]) {
    use ::rhwp::model::control::AutoNumberType;
    let clear_auto = |paragraphs: &mut [Paragraph], kind: AutoNumberType| {
        for item in paragraphs.iter_mut().flat_map(|paragraph| paragraph.controls.iter_mut()) {
            if let Control::AutoNumber(auto) = item {
                if auto.number_type == kind {
                    auto.number = 0;
                    auto.assigned_number = 0;
                }
            }
        }
    };
    for control in paragraphs.iter_mut().flat_map(|paragraph| paragraph.controls.iter_mut()) {
        match control {
            Control::Footnote(note) => {
                note.number = 0;
                clear_auto(&mut note.paragraphs, AutoNumberType::Footnote);
            }
            Control::Endnote(note) => {
                note.number = 0;
                clear_auto(&mut note.paragraphs, AutoNumberType::Endnote);
            }
            Control::Table(table) => {
                for cell in &mut table.cells {
                    clear_note_numbers(&mut cell.paragraphs);
                }
            }
            Control::Shape(shape) => {
                if let Some(text_box) = shape.drawing_mut().and_then(|drawing| drawing.text_box.as_mut()) {
                    clear_note_numbers(&mut text_box.paragraphs);
                }
            }
            _ => {}
        }
    }
}

pub(in crate::rhwp) type NeighborState = ([u8; 32], Option<[u8; 32]>, Option<::rhwp::model::raw_provenance::SectionSeal>);

/// Every other section's model without note numbers, raw stream digest and seal.
pub(in crate::rhwp) fn numbered_neighbors(document: &::rhwp::model::document::Document, target: usize) -> Vec<NeighborState> {
    document.sections.iter().enumerate().filter(|(index, _)| *index != target).map(|(_, section)| {
        (
            digest_without_note_numbers(section),
            section.raw_stream.as_deref().map(::rhwp::model::raw_provenance::bytes_digest),
            section.raw_provenance.clone(),
        )
    }).collect()
}

/// The other sections are unchanged but for note numbers, and a renumbered one may drop its
/// original stream (it is written again from the model).
pub(in crate::rhwp) fn neighbors_kept(after: &[NeighborState], before: &[NeighborState]) -> bool {
    after.len() == before.len() && after.iter().zip(before).all(|(now, was)| {
        now.0 == was.0 && now.2 == was.2 && (now.1 == was.1 || now.1.is_none())
    })
}
