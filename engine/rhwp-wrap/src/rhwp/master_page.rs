use ::rhwp::model::{
    control::Control,
    document::Document,
    header_footer::HeaderFooterApply,
    raw_provenance::record_digest,
    style::{Alignment, CharShapeMods, ParaShapeMods},
};

use super::page_setup::{matches_updated_section, valid_geometry};
use super::preservation::{
    copy_section_model, doc_info_can_rebuild, document_resource_state,
    document_resource_state_with_doc_info, other_section_state, raw_section_can_rebuild,
};
use super::EngineDocument;
use crate::{EditDocumentError, MasterPageText, PageLength, PageSetupError};

impl EngineDocument {
    pub(crate) fn section_master_text(&self, index: usize) -> Result<Option<MasterPageText>, PageSetupError> {
        let document = self.core.document();
        if index >= document.sections.len() {
            return Err(PageSetupError::SectionNotFound);
        }
        let reply = self.core.get_master_pages_native(index).map_err(|_| PageSetupError::UnsupportedContent)?;
        if !reply.starts_with(r#"{"editable":true,"ok":true,"pages":"#) {
            return Err(PageSetupError::UnsupportedContent);
        }
        read_master(document, index)
    }

    pub(crate) fn set_section_master_text(
        &mut self, index: usize, master: Option<&MasterPageText>,
    ) -> Result<bool, PageSetupError> {
        let unsupported = PageSetupError::UnsupportedContent;
        let existing = self.section_master_text(index)?;
        if existing.as_ref() == master {
            return Ok(false);
        }
        let setup = self.section_page_setup(index)?;
        if !valid_geometry(setup) {
            return Err(PageSetupError::InvalidGeometry);
        }
        let document = self.core.document();
        let original = &document.sections[index];
        let mut expected = copy_section_model(original);
        if !raw_section_can_rebuild(original, &expected) || !doc_info_can_rebuild(document) {
            return Err(unsupported);
        }
        let mut info = document.doc_info.clone();
        let command = if let Some(master) = master {
            let (width, height) = setup.oriented_size();
            let text = &master.text;
            if master.x.0 >= width.0 || master.y.0 >= height.0
                || master.x.0 > i32::MAX as u32 / 2 || master.y.0 > i32::MAX as u32 / 2
                || !(100..=7200).contains(&master.font_size)
                || text.chars().count() > 4000 || text.split('\n').count() > 100
                || text.chars().any(|ch| ch.is_control() && ch != '\n')
            {
                return Err(PageSetupError::InvalidGeometry);
            }
            let old = original.section_def.master_pages.first().and_then(|page| page.paragraphs.first());
            let char_id = old.and_then(|paragraph| paragraph.char_shapes.first()).map_or(0, |shape| shape.char_shape_id as usize);
            let para_id = old.map_or(0, |paragraph| usize::from(paragraph.para_shape_id));
            let [red, green, blue] = master.color;
            let mut character = CharShapeMods {
                base_size: Some(i32::from(master.font_size)),
                text_color: Some(u32::from_le_bytes([red, green, blue, 0])),
                bold: Some(master.bold),
                ..Default::default()
            }.apply_to(info.char_shapes.get(char_id).ok_or(unsupported)?);
            character.raw_data = None;
            info.char_shapes.push(character);
            let base = info.para_shapes.get(para_id).ok_or(unsupported)?.clone();
            for (line, _) in text.split('\n').enumerate() {
                let mut shape = ParaShapeMods {
                    alignment: Some(Alignment::Left),
                    margin_left: Some(master.x.0 as i32 * 2),
                    margin_right: Some(0),
                    indent: Some(0),
                    spacing_before: Some(if line == 0 { master.y.0 as i32 * 2 } else { 0 }),
                    spacing_after: Some(0),
                    ..Default::default()
                }.apply_to(&base);
                shape.raw_data = None;
                info.para_shapes.push(shape);
            }
            let text = text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
            let MasterPageText { x: PageLength(x), y: PageLength(y), font_size, bold, .. } = master;
            format!(r##"{{"text":"{text}","x":{x},"y":{y},"fontSize":{font_size},"color":"#{red:02x}{green:02x}{blue:02x}","bold":{bold}}}"##)
        } else {
            r#"{"delete":true}"#.to_owned()
        };
        // Parsed HWP can also store the original master list as raw section records.
        let mut subtree = None;
        expected.section_def.extra_child_records.retain(|record| {
            if subtree.is_some_and(|level| record.level > level) {
                return false;
            }
            subtree = None;
            if record.tag_id == ::rhwp::parser::tags::HWPTAG_LIST_HEADER
                && record.data.get(8..16).is_some_and(|size| size.iter().any(|&byte| byte != 0))
                && record.data.len() >= 18
            {
                subtree = Some(record.level);
                return false;
            }
            true
        });
        expected.section_def.flags &= !0xe000_0000;
        let neighbors = other_section_state(document, index);
        let resources = document_resource_state_with_doc_info(document, &info);
        let mut original_definition = original.section_def.clone();
        original_definition.master_pages.clear();
        let pages = self.core.page_count();
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            core.set_master_page_text_native(index, "both", &command).map_err(|_| failed)?;
            let document = core.document();
            let actual = document.sections.get(index).ok_or(failed)?;
            if read_master(document, index).map_err(|_| failed)?.as_ref() != master
                || other_section_state(document, index) != neighbors
                || document_resource_state(document) != resources
                || core.page_count() != pages
            {
                return Err(failed);
            }
            if let Some(page) = actual.section_def.master_pages.first() {
                let start = document.doc_info.para_shapes.len().checked_sub(page.paragraphs.len()).ok_or(failed)?;
                let character = document.doc_info.char_shapes.len().checked_sub(1).ok_or(failed)?;
                if page.paragraphs.iter().enumerate().any(|(offset, paragraph)| {
                    usize::from(paragraph.para_shape_id) != start + offset
                        || !paragraph.controls.is_empty()
                        || paragraph.char_shapes.len() != 1
                        || paragraph.char_shapes[0].char_shape_id as usize != character
                }) {
                    return Err(failed);
                }
            }
            expected.section_def.master_pages.clone_from(&actual.section_def.master_pages);
            let mut owners = expected.paragraphs.iter_mut().flat_map(|paragraph| &mut paragraph.controls).filter_map(|control| {
                match control {
                    Control::SectionDef(owner) => Some(owner),
                    _ => None,
                }
            });
            let owner = owners.next().ok_or(failed)?;
            // The HWPX parser resolves master-page references on the section
            // after reading the owning secPr control.
            let mut previous_owner = owner.as_ref().clone();
            previous_owner.master_pages.clear();
            if owners.next().is_some() || record_digest(&previous_owner) != record_digest(&original_definition) {
                return Err(failed);
            }
            **owner = expected.section_def.clone();
            if !matches_updated_section(expected, actual, false) {
                return Err(failed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => PageSetupError::RecoveryFailed,
            _ => PageSetupError::UpdateFailed,
        })?;
        Ok(true)
    }
}

fn read_master(document: &Document, index: usize) -> Result<Option<MasterPageText>, PageSetupError> {
    let unsupported = PageSetupError::UnsupportedContent;
    let page = match document.sections[index].section_def.master_pages.as_slice() {
        [] => return Ok(None),
        [page] if page.apply_to == HeaderFooterApply::Both => page,
        _ => return Err(unsupported),
    };
    let first = page.paragraphs.first().ok_or(unsupported)?;
    let char_id = first.char_shapes.first().map_or(0, |shape| shape.char_shape_id as usize);
    let cs = document.doc_info.char_shapes.get(char_id).ok_or(unsupported)?;
    let ps = document.doc_info.para_shapes.get(usize::from(first.para_shape_id)).ok_or(unsupported)?;
    let [red, green, blue, _] = cs.text_color.to_le_bytes();
    Ok(Some(MasterPageText {
        text: page.paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect::<Vec<_>>().join("\n"),
        x: PageLength(u32::try_from(ps.margin_left / 2).map_err(|_| unsupported)?),
        y: PageLength(u32::try_from(ps.spacing_before / 2).map_err(|_| unsupported)?),
        font_size: u16::try_from(cs.base_size).map_err(|_| unsupported)?,
        color: [red, green, blue],
        bold: cs.bold,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, FontWeight, NewDocument, PageRange};

    #[test]
    fn shared_master_can_be_created_updated_and_deleted_in_both_formats() {
        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        core.insert_text_native(0, 0, 0, "본문").unwrap();
        core.insert_section_break_native(0, 0, 2).unwrap();
        core.insert_text_native(1, 0, 0, "다음 구역").unwrap();
        let first = MasterPageText {
            text: "바탕🙂\n\"문구\"\\".into(), x: PageLength(1200), y: PageLength(3000),
            font_size: 1300, color: [30, 70, 110], bold: true,
        };
        let second = MasterPageText { text: "수정 바탕".into(), ..first.clone() };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let neighbor = document.layout(PageRange(1..2)).unwrap();
            assert_eq!(document.section_master_text(0), Ok(None));
            assert_eq!(document.set_section_master_text(0, Some(&first)), Ok(true), "{format:?}");
            let mut document = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(document.section_master_text(0), Ok(Some(first.clone())));
            assert_eq!(document.set_section_master_text(0, Some(&first)), Ok(false));
            assert_eq!(document.set_section_master_text(0, Some(&second)), Ok(true), "{format:?}");
            let mut document = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(document.section_master_text(0), Ok(Some(second.clone())));
            assert_eq!(document.section_master_text(1), Ok(None));
            let layout = document.layout(PageRange(0..2)).unwrap();
            assert!(layout.pages[0].text.iter().any(|run| run.text == second.text && run.font_weight == FontWeight::Bold));
            // A section without a 바탕쪽 goes on with the one before it (seen in Hangul 2024, 12-20).
            assert!(layout.pages[1].text.iter().any(|run| run.text == second.text));
            assert_eq!(document.set_section_master_text(0, None), Ok(true));
            let document = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(document.section_master_text(0), Ok(None));
            assert_eq!(document.layout(PageRange(1..2)).unwrap(), neighbor);
        }
    }
}
