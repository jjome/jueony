use ::rhwp::model::{
    control::Control,
    paragraph::Paragraph,
    raw_provenance::record_digest,
    style::{BorderLineType, CenterLine, FillType},
};

use super::preservation::{copy_section_model, doc_info_can_rebuild, document_resource_state, other_section_state, raw_section_can_rebuild, resource_state};
use super::{supports_plain_body_edit, EngineDocument};
use crate::{AppliedEdit, BodyParagraph, EditDocumentError, TextPosition};

/// How the checked empty section is removed.
enum Removal {
    /// The engine's own plan accepted the document; the token binds its removal to that state.
    Engine(String),
    /// The engine plan refuses every document with an object in any section. When the only objects
    /// are pictures in other sections, the wrapper removes the section from a copy of the model and
    /// checks the result the same way as the engine route.
    Staged,
}

impl EngineDocument {
    pub(crate) fn can_remove_empty_section(&self, caret: TextPosition) -> bool {
        self.empty_section_token(caret).is_ok()
    }

    fn empty_section_token(&self, caret: TextPosition) -> Result<(Removal, TextPosition, usize), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let index = caret.paragraph.section;
        let doc = self.core.document();
        if caret.byte != 0 || caret.paragraph.paragraph != 0 || index >= doc.sections.len() {
            return Err(EditDocumentError::InvalidRange);
        }
        if index == 0 || !doc_info_can_rebuild(doc) {
            return Err(unsupported);
        }
        let section = &doc.sections[index];
        let [paragraph] = section.paragraphs.as_slice() else { return Err(unsupported) };
        let def = &section.section_def;
        // `supports_plain_body_edit` keeps only the section and column definitions, so a removed
        // section that holds a picture or any other control is refused here.
        if !paragraph.text.is_empty() || !supports_plain_body_edit(paragraph) || !paragraph.char_offsets.is_empty()
            || paragraph.para_shape_id != 0 || paragraph.style_id != 0
            || paragraph.char_shapes.iter().any(|shape| shape.char_shape_id != 0)
            || paragraph.ctrl_data_records.iter().any(Option::is_some)
            || !raw_section_can_rebuild(section, &copy_section_model(section))
            || def.hide_header || def.hide_footer || def.hide_master_page || def.hide_border || def.hide_fill
            || def.first_page_border || def.first_page_fill || def.page_num != 0 || def.line_numbers.enabled
            || [index - 1, index + 1].into_iter().filter(|&neighbor| neighbor < doc.sections.len()).any(|neighbor|
                record_digest(&doc.sections[neighbor].section_def) != record_digest(def))
        {
            return Err(unsupported);
        }
        if self.section_solid_background(index).map_err(|_| unsupported)?.is_some() {
            return Err(unsupported);
        }
        for slot in std::iter::once(&def.page_border_fill).chain(&def.extra_page_border_fills) {
            if let Some(id) = slot.border_fill_id.checked_sub(1) {
                let fill = doc.doc_info.border_fills.get(usize::from(id)).ok_or(unsupported)?;
                if fill.fill.fill_type != FillType::None || fill.three_d || fill.center_line != CenterLine::None
                    || fill.borders.iter().any(|line| line.line_type != BorderLineType::None)
                {
                    return Err(unsupported);
                }
            }
        }
        let (destination, offset) = if index + 1 < doc.sections.len() {
            (TextPosition { paragraph: BodyParagraph { section: index, paragraph: 0 }, byte: 0 }, 0)
        } else {
            let previous = &doc.sections[index - 1].paragraphs;
            let paragraph = previous.len().checked_sub(1).ok_or(unsupported)?;
            let text = &previous[paragraph].text;
            (TextPosition { paragraph: BodyParagraph { section: index - 1, paragraph }, byte: text.len() },
                text.chars().count())
        };
        let raw = self.core.get_empty_section_removal_plan_native(index).map_err(|_| unsupported)?;
        let plan: serde_json::Value = serde_json::from_str(&raw).map_err(|_| unsupported)?;
        if plan["ok"].as_bool() != Some(true) || plan["section"].as_u64() != Some(index as u64) {
            return Err(unsupported);
        }
        if plan["supported"].as_bool() == Some(false) {
            return if self.only_other_section_pictures_block_the_plan(index) && self.removed_section_is_one_page(index) {
                Ok((Removal::Staged, destination, offset))
            } else {
                Err(unsupported)
            };
        }
        if plan["supported"].as_bool() != Some(true)
            || plan["sectionCountBefore"].as_u64() != Some(doc.sections.len() as u64)
            || plan["pagesBefore"].as_u64() != Some(u64::from(self.core.page_count()))
            || plan["cursorSection"].as_u64() != Some(destination.paragraph.section as u64)
            || plan["cursorParagraph"].as_u64() != Some(destination.paragraph.paragraph as u64)
            || plan["cursorOffset"].as_u64() != Some(offset as u64)
        {
            return Err(unsupported);
        }
        plan["token"].as_str().filter(|token| token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(|token| (Removal::Engine(token.to_owned()), destination, offset)).ok_or(unsupported)
    }

    /// Every condition of the engine plan except its refusal of objects in other sections: the
    /// document is not of HWP3 lineage, stays inside the plan's size limits, and every section is
    /// plain one-column horizontal body without master pages, line numbers, memos, odd or even
    /// starts or raw extras. Paragraphs hold no fields, range tags or title marks, and the only
    /// controls besides the section and column definitions are pictures outside the removed
    /// section, at least one of them.
    fn only_other_section_pictures_block_the_plan(&self, index: usize) -> bool {
        let doc = self.core.document();
        if doc.provenance.hwp3_lineage {
            return false;
        }
        let (mut paragraphs, mut characters, mut pictures) = (0usize, 0usize, false);
        for (position, section) in doc.sections.iter().enumerate() {
            let def = &section.section_def;
            paragraphs += section.paragraphs.len();
            characters += section.paragraphs.iter().map(|paragraph| paragraph.text.chars().count()).sum::<usize>();
            if paragraphs > 5000 || characters > 100_000 || section.paragraphs.is_empty()
                || def.text_direction != 0 || def.hide_empty_line || def.page_num_type != 0
                || !def.master_pages.is_empty() || def.line_numbers.enabled || def.memo_shape_id != 0
                || !def.extra_child_records.is_empty() || def.raw_ctrl_extra.iter().any(|byte| *byte != 0)
            {
                return false;
            }
            for paragraph in &section.paragraphs {
                if !paragraph.field_ranges.is_empty() || !paragraph.orphan_field_ends.is_empty()
                    || !paragraph.range_tags.is_empty() || !paragraph.title_marks.is_empty()
                {
                    return false;
                }
                for control in &paragraph.controls {
                    match control {
                        Control::SectionDef(_) => {}
                        Control::ColumnDef(columns) if columns.column_count == 1 => {}
                        Control::Picture(_) if position != index => pictures = true,
                        _ => return false,
                    }
                }
            }
        }
        pictures
    }

    /// The engine plan also asks that the removed section lays out as exactly one page. The
    /// pagination names each physical page's section; pages come in section order. A caret
    /// probe of the neighbouring sections would refuse here, because `caret_rect` does not
    /// accept a paragraph that holds a picture.
    fn removed_section_is_one_page(&self, index: usize) -> bool {
        let mut pages = 0usize;
        for page in 0..self.core.page_count() {
            let Ok(info) = self.core.get_page_info_native(page) else { return false };
            let Ok(info) = serde_json::from_str::<serde_json::Value>(&info) else { return false };
            let Some(section) = info["sectionIndex"].as_u64() else { return false };
            if section > index as u64 {
                break;
            }
            if section == index as u64 {
                pages += 1;
            }
        }
        pages == 1
    }

    pub(crate) fn remove_empty_section(&mut self, caret: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        let (removal, destination, offset) = self.empty_section_token(caret)?;
        let index = caret.paragraph.section;
        let original = self.core.document().clone();
        let sections = original.sections.len();
        let pages = self.core.page_count();
        let retained = other_section_state(&original, index);
        let mut properties = original.doc_properties.clone();
        properties.section_count = u16::try_from(sections - 1).map_err(|_| EditDocumentError::UnsupportedContent)?;
        properties.raw_data = None;
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            match &removal {
                Removal::Engine(token) => {
                    let reply = core.remove_empty_section_native(index, token).map_err(|_| failed)?;
                    let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| failed)?;
                    if reply["ok"].as_bool() != Some(true)
                        || reply["removedSection"].as_u64() != Some(index as u64)
                        || reply["sectionIdx"].as_u64() != Some(destination.paragraph.section as u64)
                        || reply["paraIdx"].as_u64() != Some(destination.paragraph.paragraph as u64)
                        || reply["charOffset"].as_u64() != Some(offset as u64)
                    {
                        return Err(failed);
                    }
                }
                Removal::Staged => {
                    // The same model change as the engine route: drop the section, recount the
                    // sections, rebuild the DocInfo stream and stamp the caret at the destination.
                    let mut planned = original.clone();
                    planned.sections.remove(index);
                    planned.doc_properties.section_count = properties.section_count;
                    planned.doc_properties.raw_data = None;
                    planned.doc_info.raw_stream_dirty = true;
                    let landing = planned.sections.get(destination.paragraph.section)
                        .and_then(|section| section.paragraphs.get(destination.paragraph.paragraph))
                        .ok_or(failed)?;
                    let position = caret_utf16_at(landing, offset);
                    planned.doc_properties.caret_list_id = u32::try_from(destination.paragraph.section).map_err(|_| failed)?;
                    planned.doc_properties.caret_para_id = u32::try_from(destination.paragraph.paragraph).map_err(|_| failed)?;
                    planned.doc_properties.caret_char_pos = position;
                    core.set_document(planned);
                }
            }
            let actual = core.document();
            properties.caret_list_id = actual.doc_properties.caret_list_id;
            properties.caret_para_id = actual.doc_properties.caret_para_id;
            properties.caret_char_pos = actual.doc_properties.caret_char_pos;
            if actual.sections.len() + 1 != sections || core.page_count() + 1 != pages
                || other_section_state(actual, usize::MAX) != retained
                || document_resource_state(actual) != resource_state(&original, &original.doc_info, &properties)
            {
                return Err(failed);
            }
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: destination.paragraph, insertion_end: Some(destination) })
    }
}

/// The engine's UTF-16 caret position for a character index (`DocumentCore::caret_utf16_at`).
fn caret_utf16_at(paragraph: &Paragraph, character: usize) -> u32 {
    if let Some(position) = paragraph.char_offsets.get(character) {
        *position
    } else if let Some(last) = paragraph.char_offsets.len().checked_sub(1) {
        let width = paragraph.text.chars().nth(last).map_or(1, |ch| if u32::from(ch) > 0xFFFF { 2 } else { 1 });
        paragraph.char_offsets[last] + width
    } else {
        (paragraph.controls.len() as u32) * 8
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        BodyParagraph, Document, DocumentEdit, DocumentFormat, EditDocumentError, NewDocument, Page, PageLength,
        PageRange, TextPosition, TextRange, new_document, open_document,
    };

    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

    fn at(section: usize, byte: usize) -> TextPosition {
        TextPosition { paragraph: BodyParagraph { section, paragraph: 0 }, byte }
    }

    /// 2×1 RGB PNG.
    fn png() -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[8, 64, 255, 7, 12, 184]).unwrap();
        writer.finish().unwrap();
        bytes
    }

    /// 세 구역 "앞" | 빈 구역 | "뒤". 빈 구역은 기본 문단·글자 모양이어야 하므로 가운데 글자를
    /// 지워 만든다(편집기 `native_remove_empty_section.rs`와 같은 구성).
    fn three_sections() -> Document {
        let mut document = new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "앞임뒤" }).unwrap();
        document.insert_section_break(at(0, "앞".len())).unwrap();
        document.insert_section_break(at(1, "임".len())).unwrap();
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: BodyParagraph { section: 1, paragraph: 0 }, bytes: 0.."임".len() },
            replacement: "",
        }).unwrap();
        document
    }

    fn paste_png(document: &mut Document, position: TextPosition, png: &[u8]) {
        document.insert_inline_png(position, PageLength(1800), PageLength(2400), png).unwrap();
    }

    fn reopen(document: &Document, format: DocumentFormat) -> Document {
        open_document(&document.encode(format).unwrap()).unwrap()
    }

    fn pngs(page: &Page) -> Vec<Vec<u8>> {
        page.pictures.iter().map(|picture| picture.png.clone()).collect()
    }

    /// The page of the section after the removed one, as it should look one page earlier: its
    /// pictures now belong to the section one lower.
    fn moved_up(page: &Page) -> Page {
        let mut moved = page.clone();
        moved.index -= 1;
        for picture in &mut moved.pictures {
            picture.address.anchor.section -= 1;
        }
        moved
    }

    /// A027: a PNG in the previous and in the following section no longer blocks removing the empty
    /// section between them. The removal, and the saved and reopened copy, keep both sections'
    /// text, paper, PNG bytes and page layout, with the following section one page earlier.
    #[test]
    fn a027_empty_section_between_png_sections_is_removed_and_reopens_with_the_same_pictures_and_layout() {
        let png = png();
        for format in FORMATS {
            let mut seed = three_sections();
            paste_png(&mut seed, at(0, "앞".len()), &png);
            paste_png(&mut seed, at(2, "뒤".len()), &png);
            let mut source = reopen(&seed, format);
            let baseline = source.encode(format).unwrap();
            let empty = at(1, 0);
            let before = source.layout(PageRange(0..3)).unwrap();
            assert_eq!(before.total_pages, 3, "{format:?}");
            assert_eq!(pngs(&before.pages[0]), [png.clone()], "{format:?}");
            assert!(pngs(&before.pages[1]).is_empty(), "{format:?}");
            assert_eq!(pngs(&before.pages[2]), [png.clone()], "{format:?}");
            let papers = [source.section_page_setup(0).unwrap(), source.section_page_setup(2).unwrap()];

            assert!(source.can_remove_empty_section(empty), "{format:?}: pictures in other sections do not block removal");
            let removed = source.remove_empty_section(empty).unwrap();
            assert!(removed.changed, "{format:?}");
            assert_eq!(removed.insertion_end, Some(empty), "{format:?}: the caret moves to the following section's start");
            let saved = source.encode(format).unwrap();
            assert_ne!(saved, baseline, "{format:?}");
            let reopened = open_document(&saved).unwrap();
            for (label, document) in [("edited", &source), ("reopened", &reopened)] {
                let after = document.layout(PageRange(0..2)).unwrap();
                assert_eq!(after.total_pages, 2, "{format:?} {label}: the empty section's page is gone");
                assert_eq!(after.pages[0], before.pages[0], "{format:?} {label}: the previous section is unchanged");
                assert_eq!(after.pages[1], moved_up(&before.pages[2]), "{format:?} {label}: the following section moves up unchanged");
                assert_eq!(pngs(&after.pages[0]), [png.clone()], "{format:?} {label}");
                assert_eq!(pngs(&after.pages[1]), [png.clone()], "{format:?} {label}");
                assert_eq!(document.paragraph_text(BodyParagraph { section: 0, paragraph: 0 }).unwrap(), "앞", "{format:?} {label}");
                assert_eq!(document.paragraph_text(BodyParagraph { section: 1, paragraph: 0 }).unwrap(), "뒤", "{format:?} {label}");
                assert_eq!(document.pictures_in_paragraph(BodyParagraph { section: 1, paragraph: 0 }).unwrap().len(), 1, "{format:?} {label}");
                assert_eq!([document.section_page_setup(0).unwrap(), document.section_page_setup(1).unwrap()], papers, "{format:?} {label}");
                assert!(document.section_page_setup(2).is_err(), "{format:?} {label}: two sections remain");
            }
        }
    }

    /// A027: the removed section must hold nothing but its section and column definitions, so a
    /// picture inside it is refused; an object other than a picture elsewhere keeps the engine's
    /// refusal. A refusal leaves the document's bytes as they were.
    #[test]
    fn a027_empty_section_holding_a_picture_or_beside_a_table_is_refused_in_both_formats() {
        let png = png();
        for format in FORMATS {
            let mut holding = three_sections();
            paste_png(&mut holding, at(0, "앞".len()), &png);
            holding.inner.core.insert_picture_native(1, 0, 0, &[], &png, 1_800, 2_400, 2, 1, "png", "", None, None).unwrap();
            let mut tabled = three_sections();
            paste_png(&mut tabled, at(2, "뒤".len()), &png);
            tabled.inner.core.create_table_native(0, 0, 0, 1, 2).unwrap();
            for (label, seed) in [("picture in the removed section", &holding), ("table in another section", &tabled)] {
                let mut document = reopen(seed, format);
                let bytes = document.encode(format).unwrap();
                assert!(!document.can_remove_empty_section(at(1, 0)), "{format:?}: {label}");
                assert_eq!(document.remove_empty_section(at(1, 0)), Err(EditDocumentError::UnsupportedContent), "{format:?}: {label}");
                assert_eq!(document.encode(format).unwrap(), bytes, "{format:?}: {label}");
            }
        }
    }
}
