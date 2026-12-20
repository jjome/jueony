use ::rhwp::{
    model::{control::{Bookmark, Control, CTRL_CHAR_CODE_UNITS}, paragraph::Paragraph, raw_provenance::section_model_digest},
    DocumentCore,
};

use super::{
    has_unmapped_beside_field_ends,
    preservation::{character_shapes, copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild},
    EngineDocument,
};
use crate::{BodyBookmark, BodyBookmarkAddress, BodyBookmarkError, BodyParagraph, EditDocumentError, TextPosition};

impl EngineDocument {
    pub(crate) fn body_bookmarks(&self) -> Result<Vec<BodyBookmark>, BodyBookmarkError> {
        let mut bookmarks = Vec::new();
        for (section, value) in self.core.document().sections.iter().enumerate() {
            for (paragraph, owner) in value.paragraphs.iter().enumerate() {
                let anchor = BodyParagraph { section, paragraph };
                let positions = owner.control_text_positions();
                for (control, element) in owner.controls.iter().enumerate() {
                    let Control::Bookmark(bookmark) = element else { continue };
                    if has_unmapped_beside_field_ends(owner) || !record_is_supported(owner, control, &bookmark.name) {
                        return Err(BodyBookmarkError::UnsupportedContent);
                    }
                    let scalar = *positions.get(control).ok_or(BodyBookmarkError::UnsupportedContent)?;
                    let byte = scalar_byte(owner, scalar).ok_or(BodyBookmarkError::UnsupportedContent)?;
                    bookmarks.push(BodyBookmark {
                        address: BodyBookmarkAddress { anchor, control },
                        position: TextPosition { paragraph: anchor, byte },
                        name: bookmark.name.clone(),
                    });
                }
            }
        }
        Ok(bookmarks)
    }

    pub(crate) fn add_body_bookmark(
        &mut self, position: TextPosition, name: &str,
    ) -> Result<BodyBookmarkAddress, BodyBookmarkError> {
        check_name(name)?;
        let bookmarks = self.editable_bookmarks()?;
        if bookmarks.iter().any(|bookmark| bookmark.name == name) {
            return Err(BodyBookmarkError::DuplicateName);
        }
        let anchor = position.paragraph;
        match self.add_bookmark_in_plain_text(position, name) {
            Err(BodyBookmarkError::UnsupportedContent | BodyBookmarkError::UpdateFailed) => {}
            done => return done,
        }
        let control = self.add_bookmark_beside_objects(position, name).map_err(|error| match error {
            EditDocumentError::InvalidRange => BodyBookmarkError::InvalidPosition,
            EditDocumentError::UnsupportedContent => BodyBookmarkError::UnsupportedContent,
            EditDocumentError::RecoveryFailed => BodyBookmarkError::RecoveryFailed,
            _ => BodyBookmarkError::UpdateFailed,
        })?;
        Ok(BodyBookmarkAddress { anchor, control })
    }

    fn add_bookmark_in_plain_text(&mut self, position: TextPosition, name: &str) -> Result<BodyBookmarkAddress, BodyBookmarkError> {
        let anchor = position.paragraph;
        let owner = super::body_paragraph(&self.core, anchor).ok_or(BodyBookmarkError::NotFound)?;
        if position.byte == owner.text.len() {
            return Err(BodyBookmarkError::UnsupportedContent);
        }
        let prefix = owner.text.get(..position.byte).filter(|_| position.byte < owner.text.len())
            .ok_or(BodyBookmarkError::InvalidPosition)?;
        let scalar = prefix.chars().count();
        let control = owner.controls.len();
        if owner.control_text_positions().into_iter().any(|at| at > scalar) {
            return Err(BodyBookmarkError::UnsupportedContent);
        }
        self.edit_bookmark(anchor, |owner| {
            let position = *owner.char_offsets.get(scalar).ok_or(BodyBookmarkError::UnsupportedContent)?;
            let before = character_shapes(owner).ok_or(BodyBookmarkError::UnsupportedContent)?;
            owner.align_ctrl_data_records();
            owner.controls.push(Control::Bookmark(Bookmark { name: name.to_owned() }));
            owner.ctrl_data_records.push(Some(bookmark_record(name)));
            owner.char_count = shift_slot(owner.char_count)?;
            for offset in &mut owner.char_offsets[scalar..] {
                *offset = shift_slot(*offset)?;
            }
            for shape in &mut owner.char_shapes {
                if shape.start_pos >= position && shape.start_pos != 0 {
                    shape.start_pos = shift_slot(shape.start_pos)?;
                }
            }
            for line in &mut owner.line_segs {
                if line.text_start >= position && line.text_start != 0 {
                    line.text_start = shift_slot(line.text_start)?;
                }
            }
            owner.stored_text_partition_dirty = true;
            if character_shapes(owner).as_ref() != Some(&before)
                || owner.control_text_positions().get(control) != Some(&scalar)
            {
                return Err(BodyBookmarkError::UnsupportedContent);
            }
            Ok(BodyBookmarkAddress { anchor, control })
        }, |core| {
            core.document_mut().sections[anchor.section].paragraphs[anchor.paragraph].align_ctrl_data_records();
            core.add_bookmark_native(anchor.section, anchor.paragraph, scalar, name).map_err(|_| EditDocumentError::EditFailed)
        })
    }

    pub(crate) fn rename_body_bookmark(
        &mut self, address: BodyBookmarkAddress, name: &str,
    ) -> Result<bool, BodyBookmarkError> {
        check_name(name)?;
        let bookmarks = self.editable_bookmarks()?;
        let current = bookmarks.iter().find(|bookmark| bookmark.address == address).ok_or(BodyBookmarkError::NotFound)?;
        if bookmarks.iter().any(|bookmark| bookmark.address != address && bookmark.name == name) {
            return Err(BodyBookmarkError::DuplicateName);
        }
        if current.name == name {
            return Ok(false);
        }
        let anchor = address.anchor;
        self.edit_bookmark(anchor, |owner| {
            let Control::Bookmark(bookmark) = &mut owner.controls[address.control] else {
                return Err(BodyBookmarkError::NotFound);
            };
            if let Some(record) = owner.ctrl_data_records.get_mut(address.control) {
                if record.as_ref().is_some_and(|raw| raw != &bookmark_record(&bookmark.name)) {
                    return Err(BodyBookmarkError::UnsupportedContent);
                }
                *record = Some(bookmark_record(name));
            }
            bookmark.name = name.to_owned();
            Ok(true)
        }, |core| {
            core.rename_bookmark_native(anchor.section, anchor.paragraph, address.control, name)
                .map_err(|_| EditDocumentError::EditFailed)
        })
    }

    pub(crate) fn delete_body_bookmark(&mut self, address: BodyBookmarkAddress) -> Result<(), BodyBookmarkError> {
        let bookmarks = self.editable_bookmarks()?;
        let current = bookmarks.iter().find(|bookmark| bookmark.address == address).ok_or(BodyBookmarkError::NotFound)?;
        let anchor = address.anchor;
        self.edit_bookmark(anchor, |owner| {
            if !record_is_supported(owner, address.control, &current.name) {
                return Err(BodyBookmarkError::UnsupportedContent);
            }
            let start = bookmark_slot_start(owner, address.control).ok_or(BodyBookmarkError::UnsupportedContent)?;
            let before = character_shapes(owner).ok_or(BodyBookmarkError::UnsupportedContent)?;
            owner.char_count = owner.char_count.checked_sub(CTRL_CHAR_CODE_UNITS).ok_or(BodyBookmarkError::UnsupportedContent)?;
            let shift = |value: &mut u32| {
                if *value > start {
                    *value = value.saturating_sub(CTRL_CHAR_CODE_UNITS).max(start);
                }
            };
            owner.char_offsets.iter_mut().for_each(shift);
            for shape in &mut owner.char_shapes {
                shift(&mut shape.start_pos);
            }
            owner.controls.remove(address.control);
            if address.control < owner.ctrl_data_records.len() {
                owner.ctrl_data_records.remove(address.control);
            }
            owner.stored_text_partition_dirty = true;
            if character_shapes(owner).as_ref() != Some(&before) {
                return Err(BodyBookmarkError::UnsupportedContent);
            }
            Ok(())
        }, |core| {
            core.delete_bookmark_native(anchor.section, anchor.paragraph, address.control)
                .map_err(|_| EditDocumentError::EditFailed)
        })
    }

    fn editable_bookmarks(&self) -> Result<Vec<BodyBookmark>, BodyBookmarkError> {
        self.body_bookmarks()
    }

    fn edit_bookmark<T>(
        &mut self, anchor: BodyParagraph,
        prepare: impl FnOnce(&mut Paragraph) -> Result<T, BodyBookmarkError>,
        apply: impl FnOnce(&mut DocumentCore) -> Result<String, EditDocumentError>,
    ) -> Result<T, BodyBookmarkError> {
        let BodyParagraph { section: section_index, paragraph: paragraph_index } = anchor;
        let document = self.core.document();
        let section = &document.sections[section_index];
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(BodyBookmarkError::UnsupportedContent);
        }
        let result = prepare(&mut expected.paragraphs[paragraph_index])?;
        let expected_section = section_model_digest(&expected);
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);

        self.atomic_edit(|core| {
            let response = apply(core)?;
            let document = core.document();
            if response != r#"{"ok":true}"#
                || section_model_digest(&document.sections[section_index]) != expected_section
                || other_section_state(document, section_index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => BodyBookmarkError::RecoveryFailed,
            _ => BodyBookmarkError::UpdateFailed,
        })?;
        Ok(result)
    }
}

fn check_name(name: &str) -> Result<(), BodyBookmarkError> {
    if name.trim().is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return Err(BodyBookmarkError::InvalidName);
    }
    Ok(())
}

fn shift_slot(value: u32) -> Result<u32, BodyBookmarkError> {
    value.checked_add(CTRL_CHAR_CODE_UNITS).ok_or(BodyBookmarkError::UnsupportedContent)
}

fn bookmark_slot_start(owner: &Paragraph, control: usize) -> Option<u32> {
    let mut slot = u32::try_from(control).ok()?;
    let mut previous_end = 0u32;
    for (&offset, ch) in owner.char_offsets.iter().zip(owner.text.chars()) {
        let gap = offset.checked_sub(previous_end)?;
        if gap % CTRL_CHAR_CODE_UNITS != 0 {
            return None;
        }
        let slots = gap / CTRL_CHAR_CODE_UNITS;
        if slot < slots {
            return previous_end.checked_add(slot * CTRL_CHAR_CODE_UNITS);
        }
        slot -= slots;
        previous_end = offset.checked_add(ch.len_utf16() as u32)?;
    }
    None
}

fn record_is_supported(owner: &Paragraph, control: usize, name: &str) -> bool {
    owner.ctrl_data_records.get(control).and_then(Option::as_ref)
        .is_none_or(|raw| raw == &bookmark_record(name))
}

fn scalar_byte(owner: &Paragraph, scalar: usize) -> Option<usize> {
    owner.text.char_indices().map(|(byte, _)| byte).chain(std::iter::once(owner.text.len())).nth(scalar)
}

fn bookmark_record(name: &str) -> Vec<u8> {
    // HWP CTRL_DATA for one bookmark-name entry in the point bookmark parameter set.
    let length = name.encode_utf16().count() as u16;
    [0x021b, 1, 0, 0x4000, 1, length].into_iter().chain(name.encode_utf16()).flat_map(u16::to_le_bytes).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, NewDocument};

    #[test]
    fn point_bookmark_edit_retains_unicode_anchor_and_other_section() {
        let mut fixture = new_document(NewDocument::default()).unwrap();
        fixture.inner.core.insert_text_native(0, 0, 0, "가😀나다둘째").unwrap();
        fixture.inner.core.insert_section_break_native(0, 0, 4).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let second = BodyParagraph { section: 1, paragraph: 0 };
        let position = TextPosition { paragraph: anchor, byte: "가😀".len() };
        let other_position = TextPosition { paragraph: second, byte: "둘".len() };
        for storage in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&fixture.encode(storage).unwrap()).unwrap();
            assert_eq!(document.add_body_bookmark(TextPosition { byte: 1, ..position }, "처음"), Err(BodyBookmarkError::InvalidPosition));
            let address = document.add_body_bookmark(position, "처음").unwrap();
            let other = document.add_body_bookmark(other_position, "다른 위치").unwrap();
            assert_eq!(document.add_body_bookmark(other_position, "처음"), Err(BodyBookmarkError::DuplicateName));
            assert_eq!(document.rename_body_bookmark(address, "다른 위치"), Err(BodyBookmarkError::DuplicateName));
            assert!(!document.rename_body_bookmark(address, "처음").unwrap());
            assert!(document.rename_body_bookmark(address, "새 이름😀").unwrap());
            assert!(document.caret_rect(position).is_ok());
            let mut document = open_document(&document.encode(storage).unwrap()).unwrap();
            assert_eq!(document.body_bookmarks().unwrap(), vec![
                BodyBookmark { address, position, name: "새 이름😀".into() },
                BodyBookmark { address: other, position: other_position, name: "다른 위치".into() },
            ]);
            assert_eq!(document.paragraph_text(anchor).unwrap(), "가😀나다");
            let checkpoint = document.checkpoint().unwrap();
            document.delete_body_bookmark(address).unwrap();
            let reopened = open_document(&document.encode(storage).unwrap()).unwrap();
            assert_eq!(reopened.body_bookmarks().unwrap(), vec![
                BodyBookmark { address: other, position: other_position, name: "다른 위치".into() },
            ]);
            assert_eq!(reopened.paragraph_text(anchor).unwrap(), "가😀나다");
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.body_bookmarks().unwrap()[0].name, "새 이름😀");
        }
    }
}
