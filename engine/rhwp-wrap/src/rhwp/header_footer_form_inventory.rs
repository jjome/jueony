use super::{covered_pages, form_style, story_paragraphs, supports_form_section};
use crate::rhwp::{
    body_paragraph, has_unmapped_annotations, supports_plain_body_edit, Control, EngineDocument, Paragraph,
    preservation::{character_shapes, copy_section_model, erase_text_for_structure_check, form_resource_state,
        raw_section_can_rebuild, ResourceState},
};
use crate::{BodyParagraph, EditDocumentError, HeaderFooterAddress};
use ::rhwp::model::{document::Section, raw_provenance::section_model_digest};

const UNSUPPORTED: EditDocumentError = EditDocumentError::UnsupportedContent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectStoryFormTarget {
    Body { address: BodyParagraph, editable: bool },
    Story { address: HeaderFooterAddress, paragraph: usize, page: Option<u32> },
}

pub struct DirectStoryFormParagraph {
    pub target: DirectStoryFormTarget,
    pub text: String,
    pub character_shapes: Vec<u32>,
}

impl DirectStoryFormParagraph {
    pub(in crate::rhwp) fn body(address: BodyParagraph, source: &Paragraph) -> Result<Self, EditDocumentError> {
        let editable = supports_plain_body_edit(source);
        if !editable && (has_unmapped_annotations(source)
            || !source.controls.iter().all(|control| matches!(control,
                Control::SectionDef(_) | Control::ColumnDef(_) | Control::Header(_) | Control::Footer(_))))
        {
            return Err(UNSUPPORTED);
        }
        read_paragraph(DirectStoryFormTarget::Body { address, editable }, source)
    }
}

pub struct DirectStoryForm {
    pub paragraphs: Vec<DirectStoryFormParagraph>,
    bands: Vec<(HeaderFooterAddress, Vec<u32>)>,
    page_count: u32,
    structure: [u8; 32],
    resources: ResourceState,
}

impl DirectStoryForm {
    pub fn same_story_owners(&self, other: &Self) -> bool {
        self.page_count == other.page_count && self.bands == other.bands
    }

    pub fn preserves_structure(&self, other: &Self) -> bool {
        self.same_story_owners(other) && self.structure == other.structure && self.resources == other.resources
    }
}

impl EngineDocument {
    pub(crate) fn direct_story_form(&self) -> Result<DirectStoryForm, EditDocumentError> {
        let document = self.core.document();
        let [section] = document.sections.as_slice() else { return Err(UNSUPPORTED) };
        if !supports_form_section(document, section) || !section.section_def.master_pages.is_empty()
            || !section.section_def.extra_child_records.is_empty()
        {
            return Err(UNSUPPORTED);
        }
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) { return Err(UNSUPPORTED); }
        let mut paragraphs = Vec::new();
        for (index, source) in section.paragraphs.iter().enumerate() {
            let address = BodyParagraph { section: 0, paragraph: index };
            let row = DirectStoryFormParagraph::body(address, source)?;
            if matches!(row.target, DirectStoryFormTarget::Body { editable: true, .. }) {
                erase_text_for_structure_check(&mut expected.paragraphs[index]);
            }
            paragraphs.push(row);
        }
        let bands = self.append_direct_form_stories(section, &mut expected, &mut paragraphs)?;
        if bands.is_empty() { return Err(UNSUPPORTED); }
        Ok(DirectStoryForm {
            paragraphs, bands, page_count: self.core.page_count(), structure: section_model_digest(&expected),
            resources: form_resource_state(document),
        })
    }

    pub(in crate::rhwp) fn append_direct_form_stories(
        &self, section: &Section, expected: &mut Section, paragraphs: &mut Vec<DirectStoryFormParagraph>,
    ) -> Result<Vec<(HeaderFooterAddress, Vec<u32>)>, EditDocumentError> {
        let document = self.core.document();
        if !supports_form_section(document, section) { return Err(UNSUPPORTED); }
        let stories = self.section_header_footers(0).map_err(|_| UNSUPPORTED)?;
        let mut bands = Vec::new();
        for address in stories {
            let host = body_paragraph(&self.core, address.anchor).ok_or(UNSUPPORTED)?;
            let stored = story_rows(host, address.control).ok_or(UNSUPPORTED)?;
            // Nested/opaque story controls could hide form fields outside the
            // enumerable text. Reject the document rather than omit them.
            if stored.iter().any(|row| !row.controls.is_empty() || has_unmapped_annotations(row)) {
                return Err(UNSUPPORTED);
            }
            let active_pages = if story_paragraphs(section, address).is_some()
                && stored.iter().all(|row| form_style(row, &document.doc_info).is_some())
            {
                let text: Vec<_> = stored.iter().map(|row| row.text.as_str()).collect();
                covered_pages(&self.core, address, &text).unwrap_or_default()
            } else {
                Vec::new()
            };
            let page = active_pages.first().copied();
            if let Some(page) = page {
                if self.page_header_footer(page, address.kind, true).map_err(|_| UNSUPPORTED)? != Some(address) {
                    return Err(UNSUPPORTED);
                }
                let copied = &mut expected.paragraphs[address.anchor.paragraph].controls[address.control];
                let copied = match copied {
                    Control::Header(header) => &mut header.paragraphs,
                    Control::Footer(footer) => &mut footer.paragraphs,
                    _ => return Err(UNSUPPORTED),
                };
                for row in copied { erase_text_for_structure_check(row); }
            }
            for (paragraph, row) in stored.iter().enumerate() {
                paragraphs.push(read_paragraph(DirectStoryFormTarget::Story { address, paragraph, page }, row)?);
            }
            bands.push((address, active_pages));
        }
        Ok(bands)
    }
}

fn story_rows(paragraph: &Paragraph, index: usize) -> Option<&[Paragraph]> {
    match paragraph.controls.get(index)? {
        Control::Header(header) => Some(&header.paragraphs),
        Control::Footer(footer) => Some(&footer.paragraphs),
        _ => None,
    }
}

fn read_paragraph(target: DirectStoryFormTarget, source: &Paragraph) -> Result<DirectStoryFormParagraph, EditDocumentError> {
    if source.text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}' | '\u{fffc}')) {
        return Err(UNSUPPORTED);
    }
    Ok(DirectStoryFormParagraph {
        target, text: source.text.clone(), character_shapes: character_shapes(source).ok_or(UNSUPPORTED)?,
    })
}
