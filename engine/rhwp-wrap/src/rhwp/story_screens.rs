//! 바탕쪽 and 머리말/꼬리말 editing screens: the story opens as a document of its own whose body
//! stands where the story stands on the page, and what is edited there goes back into it as one
//! edit, as a 숨은 설명's does (`hidden_comment`).
//!
//! Hangul 2024's help: a section without a 바탕쪽 goes on with the one before it, editing it there
//! changes that section's, and turning 앞 구역 바탕쪽 연결 off gives the section its own.

use ::rhwp::model::control::Control;
use ::rhwp::model::document::{Document as Model, Section, SectionDef};
use ::rhwp::model::header_footer::{HeaderFooterApply, MasterPage};
use ::rhwp::model::page::{BindingMethod, PageAreas, PageDef};
use ::rhwp::model::paragraph::{CharShapeRef, Paragraph};
use ::rhwp::parser::tags::HWPTAG_LIST_HEADER;

use super::box_links;
use super::caption_screen;
use super::hidden_comment::info_grew;
use super::modify_data::{keep_stored, keep_stored_added, stored_before};
use super::object_geometry::follow_connectors;
use super::text_box_screen;
use super::{body_paragraph, EngineDocument};
use crate::{
    BodyParagraph, EditDocumentError, EditedStory, HeaderFooterAddress, HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate,
    MasterPageChange, MasterPageInfo, MasterPageKind, NewDocument, StoryScreen,
};

/// The section flags naming the stored kinds: 양쪽, 짝수 쪽, 홀수 쪽.
const KIND_FLAGS: u32 = 0xe000_0000;
/// Pages looked at for one a story is drawn on.
const MAX_SEARCHED_PAGES: u32 = 64;

fn kind_of(page: &MasterPage) -> MasterPageKind {
    if page.is_extension {
        return if page.ext_flags & 0x04 != 0 {
            MasterPageKind::Page(page.hwpx_page_number.unwrap_or(0))
        } else {
            MasterPageKind::Last
        };
    }
    match page.apply_to {
        HeaderFooterApply::Both => MasterPageKind::Both,
        HeaderFooterApply::Odd => MasterPageKind::Odd,
        HeaderFooterApply::Even => MasterPageKind::Even,
    }
}

fn info(section: usize, index: usize, page: &MasterPage) -> MasterPageInfo {
    MasterPageInfo {
        section, index, kind: kind_of(page), overlap: page.is_extension && !page.replace_base, front: page.page_front,
    }
}

/// `page` made one of `kind`.
fn set_kind(page: &mut MasterPage, kind: MasterPageKind, overlap: bool) {
    page.apply_to = match kind {
        MasterPageKind::Odd => HeaderFooterApply::Odd,
        MasterPageKind::Even => HeaderFooterApply::Even,
        _ => HeaderFooterApply::Both,
    };
    page.is_extension = matches!(kind, MasterPageKind::Last | MasterPageKind::Page(_));
    page.hwpx_page_number = match kind {
        MasterPageKind::Page(number) => Some(number),
        _ => None,
    };
    page.replace_base = page.is_extension && !overlap;
    // Hancom sets the overlap bit on every one for the last or a named page.
    page.overlap = page.is_extension;
    seal(page);
}

/// The list header HWP keeps for `page`, from what it says now.
fn seal(page: &mut MasterPage) {
    page.ext_flags = match (page.is_extension, page.hwpx_page_number) {
        (false, _) => 0,
        (true, None) => 0x03,
        (true, Some(_)) => 0x07,
    };
    page.raw_list_header = page.hwp_list_header();
}

/// Takes the stored lists of 바탕쪽 out of a section definition's records; what the model holds is
/// written instead. Lists without a size are not 바탕쪽 and stay.
fn drop_stored_masters(definition: &mut SectionDef) {
    let Some(top) = definition.extra_child_records.iter().filter(|raw| raw.tag_id == HWPTAG_LIST_HEADER).map(|raw| raw.level).min() else {
        return;
    };
    let mut dropping = false;
    definition.extra_child_records.retain(|raw| {
        if raw.tag_id == HWPTAG_LIST_HEADER && raw.level == top {
            dropping = raw.data.get(8..16).is_none_or(|size| size.iter().any(|byte| *byte != 0));
        }
        !dropping
    });
}

/// After `section`'s 바탕쪽 changed: their order and flags as HWP keeps them, and the copy the first
/// paragraph's 구역 정의 holds.
fn finish_masters(section: &mut Section) {
    let definition = &mut section.section_def;
    definition.master_pages.sort_by_key(|page| match (page.is_extension, page.apply_to) {
        (false, HeaderFooterApply::Both) => 0,
        (false, HeaderFooterApply::Even) => 1,
        (false, HeaderFooterApply::Odd) => 2,
        (true, _) => 3,
    });
    for page in &mut definition.master_pages {
        seal(page);
    }
    definition.flags &= !KIND_FLAGS;
    for page in definition.master_pages.iter().filter(|page| !page.is_extension) {
        definition.flags |= match page.apply_to {
            HeaderFooterApply::Both => 0x2000_0000,
            HeaderFooterApply::Even => 0x4000_0000,
            HeaderFooterApply::Odd => 0x8000_0000,
        };
    }
    // The section record counts those for the last or a named page.
    if definition.raw_ctrl_extra.len() >= 4 {
        let count = MasterPage::extension_count(&definition.master_pages);
        definition.raw_ctrl_extra[2..4].copy_from_slice(&count.to_le_bytes());
    }
    drop_stored_masters(definition);
    finish_definition(section);
}

pub(super) fn finish_definition(section: &mut Section) {
    let definition = section.section_def.clone();
    for control in section.paragraphs.iter_mut().flat_map(|paragraph| paragraph.controls.iter_mut()) {
        if let Control::SectionDef(kept) = control {
            **kept = definition.clone();
        }
    }
    section.raw_stream = None;
}

/// An empty paragraph in 바탕글.
fn empty_paragraph(document: &Model) -> Paragraph {
    let style = document.doc_info.styles.first();
    let mut paragraph = Paragraph::new_empty();
    paragraph.style_id = 0;
    paragraph.para_shape_id = style.map_or(0, |style| style.para_shape_id);
    paragraph.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: style.map_or(0, |style| u32::from(style.char_shape_id)) }];
    paragraph
}

pub(super) fn paper(page: &PageDef) -> (u32, u32) {
    if page.landscape { (page.height, page.width) } else { (page.width, page.height) }
}

/// The index of a 바탕쪽 of `kind` among `pages`; 구역 임의 쪽 by its number.
fn position(pages: &[MasterPage], kind: MasterPageKind) -> Option<usize> {
    pages.iter().position(|page| kind_of(page) == kind)
}

fn apply_marker(pages: HeaderFooterPages) -> u8 {
    match pages {
        HeaderFooterPages::All => 0,
        HeaderFooterPages::Even => 1,
        HeaderFooterPages::Odd => 2,
    }
}

/// A section like `around` for a story alone on a page numbered `number`: the same paper without
/// 바탕쪽, page borders or hidden empty lines.
pub(super) fn story_ground(around: &SectionDef, number: u32) -> Section {
    let mut definition = around.clone();
    definition.master_pages.clear();
    drop_stored_masters(&mut definition);
    definition.flags &= !KIND_FLAGS;
    definition.page_border_fill = Default::default();
    definition.extra_page_border_fills.clear();
    definition.hide_empty_line = false;
    definition.flags &= !0x0008_0000;
    definition.page_num = u16::try_from(number).unwrap_or(1);
    definition.page_num_type = 0;
    definition.flags &= !0x0030_0000;
    Section { section_def: definition, paragraphs: Vec::new(), raw_stream: None, raw_provenance: None }
}

fn paragraphs_of(model: &Model, story: EditedStory) -> Option<&Vec<Paragraph>> {
    match story {
        EditedStory::MasterPage { section, index } => Some(&model.sections.get(section)?.section_def.master_pages.get(index)?.paragraphs),
        EditedStory::HeaderFooter(address) => {
            let control = model.sections.get(address.anchor.section)?.paragraphs.get(address.anchor.paragraph)?.controls.get(address.control)?;
            match (control, address.kind) {
                (Control::Header(story), HeaderFooterKind::Header) => Some(&story.paragraphs),
                (Control::Footer(story), HeaderFooterKind::Footer) => Some(&story.paragraphs),
                _ => None,
            }
        }
        EditedStory::TextBox(place) => text_box_screen::paragraphs(model, &place),
    }
}

fn paragraphs_of_mut(model: &mut Model, story: EditedStory) -> Option<&mut Vec<Paragraph>> {
    match story {
        EditedStory::MasterPage { section, index } => Some(&mut model.sections.get_mut(section)?.section_def.master_pages.get_mut(index)?.paragraphs),
        EditedStory::HeaderFooter(address) => {
            match model.sections.get_mut(address.anchor.section)?.paragraphs.get_mut(address.anchor.paragraph)?.controls.get_mut(address.control)? {
                Control::Header(story) => Some(&mut story.paragraphs),
                Control::Footer(story) => Some(&mut story.paragraphs),
                _ => None,
            }
        }
        EditedStory::TextBox(place) => text_box_screen::paragraphs_mut(model, &place),
    }
}

fn unsupported<T>(_: T) -> EditDocumentError {
    EditDocumentError::UnsupportedContent
}

fn failed<T>(_: T) -> EditDocumentError {
    EditDocumentError::EditFailed
}

impl EngineDocument {
    pub(crate) fn master_pages(&self) -> Vec<MasterPageInfo> {
        self.core.document().sections.iter().enumerate().flat_map(|(section, body)| {
            body.section_def.master_pages.iter().enumerate().map(move |(index, page)| info(section, index, page))
        }).collect()
    }

    pub(crate) fn masters_hidden_on_first_pages(&self) -> Vec<bool> {
        self.core.document().sections.iter().map(|section| section.section_def.hide_master_page).collect()
    }

    /// The section of page `page` and the number shown on it.
    pub(super) fn page_place(&self, page: u32) -> Option<(usize, u32)> {
        if page >= self.core.page_count() {
            return None;
        }
        let info: serde_json::Value = serde_json::from_str(&self.core.get_page_info_native(page).ok()?).ok()?;
        let section = usize::try_from(info.get("sectionIndex")?.as_u64()?).ok()?;
        Some((section, u32::try_from(info.get("pageNumber")?.as_u64()?).ok()?))
    }

    /// The pages of the section page `page` is in.
    fn section_pages(&self, page: u32) -> Option<std::ops::Range<u32>> {
        let (section, _) = self.page_place(page)?;
        let same = |page: u32| self.page_place(page).is_some_and(|(other, _)| other == section);
        let mut first = page;
        while first > 0 && same(first - 1) {
            first -= 1;
        }
        let mut end = page + 1;
        while same(end) {
            end += 1;
        }
        Some(first..end)
    }

    /// The 바탕쪽 for 홀수 or 짝수 pages of `section`: its own or the nearest one before it.
    fn base_master(&self, section: usize, odd: bool) -> Option<MasterPageInfo> {
        let sections = &self.core.document().sections;
        let own = if odd { MasterPageKind::Odd } else { MasterPageKind::Even };
        (0..=section.min(sections.len().checked_sub(1)?)).rev().find_map(|at| {
            let pages = &sections[at].section_def.master_pages;
            let index = position(pages, own).or_else(|| position(pages, MasterPageKind::Both))?;
            Some(info(at, index, &pages[index]))
        })
    }

    pub(crate) fn page_master(&self, page: u32) -> Option<MasterPageInfo> {
        let (section, number) = self.page_place(page)?;
        let pages = &self.core.document().sections.get(section)?.section_def.master_pages;
        if pages.iter().any(|page| page.is_extension) {
            let range = self.section_pages(page)?;
            let place = u16::try_from(page - range.start + 1).ok()?;
            let last = page + 1 == range.end;
            let named = position(pages, MasterPageKind::Page(place))
                .or_else(|| if last { position(pages, MasterPageKind::Last) } else { None });
            if let Some(index) = named {
                return Some(info(section, index, &pages[index]));
            }
        }
        self.base_master(section, number % 2 == 1)
    }

    pub(crate) fn change_master_pages(&mut self, change: MasterPageChange) -> Result<Option<EditedStory>, EditDocumentError> {
        use EditDocumentError::{InvalidRange, UnsupportedContent};
        let document = self.core.document();
        let mut staged = document.clone();
        let count = staged.sections.len();
        let mut changed: Vec<usize> = Vec::new();
        let mut made = None;
        match change {
            MasterPageChange::Create { section, kind, overlap, front, whole } => {
                if section >= count || kind == MasterPageKind::Page(0) {
                    return Err(InvalidRange);
                }
                let extension = matches!(kind, MasterPageKind::Last | MasterPageKind::Page(_));
                let first = if whole && !extension { 0 } else { section };
                if position(&staged.sections[first].section_def.master_pages, kind).is_some() {
                    return Err(UnsupportedContent);
                }
                if !extension {
                    for later in first + 1..count {
                        let pages = &mut staged.sections[later].section_def.master_pages;
                        let before = pages.len();
                        pages.retain(|page| kind_of(page) != kind);
                        if pages.len() != before {
                            changed.push(later);
                        }
                    }
                }
                let areas = PageAreas::from_page_def_for_page(&staged.sections[first].section_def.page_def, 1);
                let body = &areas.body_area;
                let mut page = MasterPage {
                    paragraphs: vec![empty_paragraph(document)],
                    text_width: u32::try_from(body.right - body.left).map_err(unsupported)?,
                    text_height: u32::try_from(body.bottom - body.top).map_err(unsupported)?,
                    page_front: front,
                    ..MasterPage::default()
                };
                set_kind(&mut page, kind, overlap);
                staged.sections[first].section_def.master_pages.push(page);
                changed.push(first);
                made = Some((first, kind));
            }
            MasterPageChange::Delete { section, index } => {
                let pages = &mut staged.sections.get_mut(section).ok_or(InvalidRange)?.section_def.master_pages;
                if index >= pages.len() {
                    return Err(InvalidRange);
                }
                pages.remove(index);
                changed.push(section);
            }
            MasterPageChange::DeleteSection { section } => {
                let pages = &mut staged.sections.get_mut(section).ok_or(InvalidRange)?.section_def.master_pages;
                if pages.is_empty() {
                    return Err(InvalidRange);
                }
                pages.clear();
                changed.push(section);
            }
            MasterPageChange::DeleteAll => {
                for (index, section) in staged.sections.iter_mut().enumerate() {
                    if !section.section_def.master_pages.is_empty() {
                        section.section_def.master_pages.clear();
                        changed.push(index);
                    }
                }
                if changed.is_empty() {
                    return Err(InvalidRange);
                }
            }
            MasterPageChange::SetFront { section, index, on } => {
                let page = staged.sections.get_mut(section).and_then(|section| section.section_def.master_pages.get_mut(index)).ok_or(InvalidRange)?;
                page.page_front = on;
                made = Some((section, kind_of(page)));
                changed.push(section);
            }
            MasterPageChange::SetOverlap { section, index, on } => {
                let page = staged.sections.get_mut(section).and_then(|section| section.section_def.master_pages.get_mut(index)).ok_or(InvalidRange)?;
                if !page.is_extension {
                    return Err(InvalidRange);
                }
                page.replace_base = !on;
                page.overlap = true;
                made = Some((section, kind_of(page)));
                changed.push(section);
            }
            MasterPageChange::SetHideFirst { section, on } => {
                let target = staged.sections.get_mut(section).ok_or(InvalidRange)?;
                target.section_def.hide_master_page = on;
                if on {
                    target.section_def.flags |= 0x0004;
                } else {
                    target.section_def.flags &= !0x0004;
                }
                finish_definition(target);
            }
            MasterPageChange::Copy { from, to } => {
                let source = staged.sections.get(from.0).and_then(|section| section.section_def.master_pages.get(from.1)).ok_or(InvalidRange)?;
                if from == to {
                    return Err(InvalidRange);
                }
                let (paragraphs, width, height) = (source.paragraphs.clone(), source.text_width, source.text_height);
                let target = staged.sections.get_mut(to.0).and_then(|section| section.section_def.master_pages.get_mut(to.1)).ok_or(InvalidRange)?;
                target.paragraphs = paragraphs;
                target.text_width = width;
                target.text_height = height;
                made = Some((to.0, kind_of(target)));
                changed.push(to.0);
            }
            MasterPageChange::Unlink { section, from } => {
                let page = staged.sections.get(from.0).and_then(|section| section.section_def.master_pages.get(from.1)).cloned().ok_or(InvalidRange)?;
                let kind = kind_of(&page);
                if from.0 >= section || section >= count || page.is_extension
                    || position(&staged.sections[section].section_def.master_pages, kind).is_some()
                {
                    return Err(InvalidRange);
                }
                staged.sections[section].section_def.master_pages.push(page);
                made = Some((section, kind));
                changed.push(section);
            }
        }
        for &index in &changed {
            finish_masters(&mut staged.sections[index]);
        }
        let story = match made {
            Some((section, kind)) => {
                let index = position(&staged.sections[section].section_def.master_pages, kind).ok_or(EditDocumentError::EditFailed)?;
                Some(EditedStory::MasterPage { section, index })
            }
            None => None,
        };
        self.atomic_edit(|core| {
            core.set_document(staged);
            Ok(())
        })?;
        Ok(story)
    }

    pub(crate) fn header_footers(&self) -> Vec<HeaderFooterAddress> {
        let pages = |apply: HeaderFooterApply| match apply {
            HeaderFooterApply::Both => HeaderFooterPages::All,
            HeaderFooterApply::Even => HeaderFooterPages::Even,
            HeaderFooterApply::Odd => HeaderFooterPages::Odd,
        };
        let mut found = Vec::new();
        for (section, body) in self.core.document().sections.iter().enumerate() {
            for (paragraph, host) in body.paragraphs.iter().enumerate() {
                for (control, story) in host.controls.iter().enumerate() {
                    let (kind, pages) = match story {
                        Control::Header(story) => (HeaderFooterKind::Header, pages(story.apply_to)),
                        Control::Footer(story) => (HeaderFooterKind::Footer, pages(story.apply_to)),
                        _ => continue,
                    };
                    found.push(HeaderFooterAddress { anchor: BodyParagraph { section, paragraph }, control, kind, pages });
                }
            }
        }
        found
    }

    pub(crate) fn shown_header_footer(&self, page: u32, kind: HeaderFooterKind) -> Option<HeaderFooterAddress> {
        use ::rhwp::renderer::render_tree::HeaderFooterKind as Rendered;
        if page >= self.core.page_count() {
            return None;
        }
        let rendered = match kind {
            HeaderFooterKind::Header => Rendered::Header,
            HeaderFooterKind::Footer => Rendered::Footer,
        };
        let tree = self.core.build_page_render_tree(page).ok()?;
        let (section, source) = tree.root.children.iter().filter_map(|node| node.header_footer_source.as_ref())
            .find(|(_, source)| source.kind == rendered)?;
        self.header_footers().into_iter().find(|address| {
            address.kind == kind && address.anchor == (BodyParagraph { section: *section, paragraph: source.outer_para_index })
                && address.control == source.outer_control_index
        })
    }

    pub(crate) fn create_story_header_footer(
        &mut self, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages, template: HeaderFooterTemplate,
    ) -> Result<HeaderFooterAddress, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let anchor = BodyParagraph { section, paragraph: 0 };
        body_paragraph(&self.core, anchor).ok_or(InvalidRange)?;
        let before = self.header_footers();
        if before.iter().any(|other| other.anchor.section == section && other.kind == kind && other.pages == pages) {
            return Err(UnsupportedContent);
        }
        let kept = stored_before(&self.core, section)?;
        self.atomic_edit(|core| {
            let header = kind == HeaderFooterKind::Header;
            match template {
                HeaderFooterTemplate::Empty => core.create_header_footer_native(section, header, apply_marker(pages)),
                _ => core.apply_hf_template_native(section, header, apply_marker(pages), template as u8),
            }.map_err(failed)?;
            Ok(())
        })?;
        let made = self.header_footers().into_iter().find(|address| {
            address.anchor == anchor && address.kind == kind && address.pages == pages
        }).ok_or(EditFailed)?;
        if let Some(before) = &kept {
            keep_stored_added(&mut self.core, section, before, (0, made.control));
        }
        Ok(made)
    }

    pub(super) fn edited_story_exists(&self, story: EditedStory) -> bool {
        paragraphs_of(self.core.document(), story).is_some()
    }

    /// Whether `story` is drawn on page `page`.
    fn story_on_page(&self, story: EditedStory, page: u32) -> bool {
        match story {
            EditedStory::MasterPage { section, index } => self.page_master(page).is_some_and(|found| (found.section, found.index) == (section, index)),
            EditedStory::HeaderFooter(address) => self.shown_header_footer(page, address.kind) == Some(address),
            EditedStory::TextBox(place) => self.text_box_on_page(place, page),
        }
    }

    /// `page` when `story` is drawn there, else the first page it is drawn on, else the first of
    /// its section.
    fn story_page(&self, story: EditedStory, page: u32) -> u32 {
        if self.story_on_page(story, page) {
            return page;
        }
        let count = self.core.page_count();
        if let EditedStory::TextBox(place) = story {
            let near = self.core.find_pages_for_paragraph(place.anchor.section, place.anchor.paragraph).unwrap_or_default();
            if let Some(page) = near.into_iter().find(|&page| self.story_on_page(story, page)) {
                return page;
            }
        }
        let first = (0..count).find(|&page| self.page_place(page).is_some_and(|(section, _)| section >= story.section())).unwrap_or(0);
        (first..count.min(first.saturating_add(MAX_SEARCHED_PAGES))).find(|&page| self.story_on_page(story, page)).unwrap_or(first)
    }

    /// The section `story` is edited in: its own paper, with the body standing in the story's
    /// area on page `shown`, numbered `number`. Also that area, and a text box's frame and turn.
    fn story_section(&self, story: EditedStory, shown: u32, number: u32) -> Result<(Section, text_box_screen::BoxArea), EditDocumentError> {
        let around = self.core.document().sections.get(story.section()).ok_or(EditDocumentError::InvalidRange)?;
        let mut ground = story_ground(&around.section_def, number);
        let definition = &mut ground.section_def;
        // The paper as it is seen; only a 머리말/꼬리말 that turns with its vertical section keeps
        // lying on its side while it is laid out.
        let turned = matches!(story, EditedStory::HeaderFooter(_)) && definition.vertical_header && definition.text_direction != 0;
        if !turned {
            definition.page_def = ::rhwp::renderer::vertical_writing::seen_page(&definition.page_def);
            definition.text_direction = 0;
            definition.vertical_header = false;
        }
        let page = &mut definition.page_def;
        if let EditedStory::TextBox(place) = story {
            let (width, height) = paper(page);
            let found = self.text_box_area(place, shown, (width, height)).ok_or(EditDocumentError::UnsupportedContent)?;
            definition.text_direction = self.text_box_paper(place, page, found.area, (width, height));
            return Ok((ground, found));
        }
        let areas = PageAreas::from_page_def_for_page(page, number);
        let (width, height) = paper(page);
        // The areas of a turned one lie on the paper's side.
        let (width, height) = if turned { (height, width) } else { (width, height) };
        let whole = match story {
            EditedStory::MasterPage { index, .. } => around.section_def.master_pages.get(index).is_some_and(|master| master.text_width + 75 >= width),
            EditedStory::HeaderFooter(_) | EditedStory::TextBox(_) => false,
        };
        let (area, end) = match story {
            EditedStory::MasterPage { .. } => (&areas.body_area, areas.body_area.bottom),
            // A tall 머리말 goes on over the body, a 꼬리말 to the paper's end.
            EditedStory::HeaderFooter(address) if address.kind == HeaderFooterKind::Header => (&areas.header_area, areas.body_area.bottom),
            EditedStory::HeaderFooter(_) | EditedStory::TextBox(_) => (&areas.footer_area, i32::try_from(height).unwrap_or(i32::MAX)),
        };
        let unsigned = |value: i32| u32::try_from(value).unwrap_or(0);
        let area = if whole { [0, 0, width, height] } else { [unsigned(area.left), unsigned(area.top), unsigned(area.right), unsigned(area.bottom)] };
        let end = if whole { height } else { unsigned(end) };
        page.margin_left = area[0];
        page.margin_right = width.saturating_sub(area[2]);
        page.margin_top = area[1];
        page.margin_bottom = height.saturating_sub(end);
        page.margin_header = 0;
        page.margin_footer = 0;
        page.margin_gutter = 0;
        page.binding = BindingMethod::SingleSided;
        // The binding's bits, beside the paper's direction.
        page.attr &= !0x6;
        if turned {
            // 머리말/꼬리말에 세로쓰기 적용 has nothing left to say on this paper.
            definition.vertical_header = false;
            definition.page_def.writing = definition.text_direction;
        }
        let area = if turned { [height.saturating_sub(area[3]), area[0], height.saturating_sub(area[1]), area[2]] } else { area };
        let found = text_box_screen::BoxArea { area, frame: area.map(|value| value as i32), turn: 0 };
        Ok((ground, found))
    }

    pub(crate) fn story_screen(&self, story: EditedStory, page: u32) -> Result<StoryScreen, EditDocumentError> {
        use EditDocumentError::InvalidRange;
        if !self.edited_story_exists(story) {
            return Err(InvalidRange);
        }
        if matches!(story, EditedStory::TextBox(place) if self.text_box_locked(place)) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let page = self.story_page(story, page);
        let number = self.page_place(page).map_or(1, |(_, number)| number);
        let (around, text_box_screen::BoxArea { area, frame, turn }) = self.story_section(story, page, number)?;
        // 쪽 번호 and 파일 이름 in a 머리말/꼬리말 open as the controls Hangul writes for them.
        let lowered = match story {
            EditedStory::HeaderFooter(_) => Some(self.core.document_with_story_fields_native(self.opened_format != Some(crate::DocumentFormat::Hwp))),
            EditedStory::MasterPage { .. } | EditedStory::TextBox(_) => None,
        };
        let paragraphs = paragraphs_of(lowered.as_ref().unwrap_or_else(|| self.core.document()), story).cloned().ok_or(InvalidRange)?;
        let document = self.comment_screen_in(paragraphs, &around)?;
        Ok(StoryScreen { document, backdrop: self.story_backdrop(story, page).unwrap_or_default(), page, area, frame, turn })
    }

    /// Page `page` as it prints without `story`, as a PDF.
    fn story_backdrop(&self, story: EditedStory, page: u32) -> Option<Vec<u8>> {
        let mut model = self.core.document().clone();
        let blank = empty_paragraph(&model);
        *paragraphs_of_mut(&mut model, story)? = vec![blank];
        let mut behind = EngineDocument::create(NewDocument::A4Portrait).ok()?;
        behind.core.set_document(model);
        if page >= behind.core.page_count() {
            return None;
        }
        behind.core.render_pages_pdf_native_omitting(&[page], 0).ok()
    }

    /// Closing the editing screen of `story`: it takes the paragraphs of `screen`, with their
    /// 글자·문단 모양, tables and pictures, as one edit.
    pub(super) fn set_edited_story(&mut self, story: EditedStory, screen: &[u8]) -> Result<(), EditDocumentError> {
        use EditDocumentError::InvalidRange;
        if !self.edited_story_exists(story) {
            return Err(InvalidRange);
        }
        let section = story.section();
        // A text box's lines are as long as its drawn frame, which needs its page.
        let page = if matches!(story, EditedStory::TextBox(_)) { self.story_page(story, 0) } else { 0 };
        let (around, _) = self.story_section(story, page, 1)?;
        let (mut paragraphs, merged) = self.story_paragraphs_in(&around, screen)?;
        restore_places(&mut paragraphs, screen);
        let kept = match story {
            EditedStory::HeaderFooter(_) | EditedStory::TextBox(_) => stored_before(&self.core, section)?,
            EditedStory::MasterPage { .. } => None,
        };
        let mut staged = self.core.document().clone();
        if info_grew(&staged.doc_info, &merged.doc_info) || staged.bin_data_content.len() != merged.bin_data_content.len() {
            staged.doc_info = merged.doc_info;
            staged.bin_data_content = merged.bin_data_content;
        }
        let size = |model: &Model| match story {
            EditedStory::TextBox(place) => text_box_screen::size_of(model, place),
            _ => None,
        };
        let before_size = size(&staged);
        // Links made on the screen were counted there, without the rest of the document.
        paragraphs_of_mut(&mut staged, story).ok_or(InvalidRange)?.clear();
        box_links::keep_apart(&staged, &mut paragraphs);
        *paragraphs_of_mut(&mut staged, story).ok_or(InvalidRange)? = paragraphs;
        let caption = match story {
            EditedStory::TextBox(place) if place.is_caption() => Some(place),
            _ => None,
        };
        if caption.is_some() {
            ::rhwp::parser::assign_auto_numbers(&mut staged);
        }
        match story {
            EditedStory::MasterPage { .. } => finish_masters(&mut staged.sections[section]),
            EditedStory::HeaderFooter(_) | EditedStory::TextBox(_) => text_box_screen::forget_records(&mut staged.sections[section]),
        }
        let grown = match story {
            EditedStory::TextBox(place) => text_box_screen::grow_to_text(&mut staged, place),
            _ => None,
        };
        let resized = size(&staged) != before_size;
        self.atomic_edit(|core| {
            core.set_document(staged);
            if let Some((section, paragraph, inline)) = grown {
                core.relayout_objects_native(&[(section, paragraph)], inline);
            }
            if let Some(place) = &caption {
                // Its stored records are kept below, after a split table was fitted again.
                return caption_screen::lay_out(core, place);
            }
            if resized {
                follow_connectors(core, &mut [], false)?;
            }
            if let Some(before) = &kept {
                keep_stored(core, section, before, None);
            }
            Ok(())
        })?;
        if let Some(place) = caption {
            let owner = place.path().address();
            if !owner.is_inner() {
                // The caption is in already; a table that cannot be fitted keeps the height it had.
                let _ = self.refit_split_table_for_caption(owner);
            }
            if let Some(before) = &kept {
                keep_stored(&mut self.core, section, before, None);
            }
        }
        Ok(())
    }

    pub(super) fn delete_edited_story(&mut self, story: EditedStory) -> Result<(), EditDocumentError> {
        let address = match story {
            EditedStory::MasterPage { section, index } => return self.change_master_pages(MasterPageChange::Delete { section, index }).map(drop),
            EditedStory::HeaderFooter(address) => address,
            // 글상자 속성 없애기 is the way to take a box's text away.
            EditedStory::TextBox(_) => return Err(EditDocumentError::UnsupportedContent),
        };
        if !self.edited_story_exists(story) {
            return Err(EditDocumentError::InvalidRange);
        }
        let target = address.anchor;
        let kept = stored_before(&self.core, target.section)?;
        let links = super::control_codes::field_ids(&self.core, target);
        let count = self.header_footers().len();
        self.atomic_edit(|core| {
            core.delete_control_native(target.section, target.paragraph, address.control).map_err(unsupported)?;
            super::control_codes::repoint_field_ranges(core, target, &links)?;
            if let Some(before) = &kept {
                keep_stored(core, target.section, before, Some((target.paragraph, address.control)));
            }
            Ok(())
        })?;
        if self.header_footers().len() + 1 == count { Ok(()) } else { Err(EditDocumentError::EditFailed) }
    }
}

/// The lines of `paragraphs` at the places they had on the screen, whose first paragraph starts
/// at the story's top: putting them in below another paragraph moved them.
pub(super) fn restore_places(paragraphs: &mut [Paragraph], screen: &[u8]) {
    let Ok(screen) = ::rhwp::DocumentCore::from_bytes(screen) else { return };
    let Some(section) = screen.document().sections.first() else { return };
    let matches = section.paragraphs.len() == paragraphs.len()
        && section.paragraphs.iter().zip(paragraphs.iter()).all(|(there, here)| there.line_segs.len() == here.line_segs.len());
    if matches {
        for (there, here) in section.paragraphs.iter().zip(paragraphs.iter_mut()) {
            for (from, to) in there.line_segs.iter().zip(here.line_segs.iter_mut()) {
                to.vertical_pos = from.vertical_pos;
            }
        }
        return;
    }
    let Some(top) = paragraphs.first().and_then(|first| first.line_segs.first()).map(|line| line.vertical_pos) else { return };
    for line in paragraphs.iter_mut().flat_map(|paragraph| paragraph.line_segs.iter_mut()) {
        line.vertical_pos = line.vertical_pos.saturating_sub(top).max(0);
    }
}
