use ::rhwp::model::{
    control::Control,
    document::Section,
    page::{BindingMethod, PageAreas, PageDef},
    raw_provenance::section_model_digest,
};

use super::preservation::{copy_section_model, document_resource_state, other_section_state};
use super::section_content::laid_out_again;
use super::EngineDocument;
use crate::{EditDocumentError, PageBinding, PageLength, PageMargins, PageOrientation, PageSetupError, SectionPageSetup};

impl EngineDocument {
    pub(crate) fn section_page_setup(&self, section: usize) -> Result<SectionPageSetup, PageSetupError> {
        let section = self.core.document().sections.get(section).ok_or(PageSetupError::SectionNotFound)?;
        Ok(read_page_setup(&section.section_def.page_def))
    }

    pub(crate) fn set_section_page_setup(
        &mut self,
        index: usize,
        setup: SectionPageSetup,
    ) -> Result<bool, PageSetupError> {
        self.set_page_setup_for_indices(index..=index, setup)
    }

    pub(crate) fn set_all_section_page_setup(
        &mut self, setup: SectionPageSetup,
    ) -> Result<bool, PageSetupError> {
        self.set_page_setup_for_indices(0..self.core.document().sections.len(), setup)
    }

    pub(crate) fn set_section_range_page_setup(
        &mut self, sections: std::ops::Range<usize>, setup: SectionPageSetup,
    ) -> Result<bool, PageSetupError> {
        if sections.is_empty() || sections.end > self.core.document().sections.len() {
            return Err(PageSetupError::SectionNotFound);
        }
        self.set_page_setup_for_indices(sections, setup)
    }

    pub(crate) fn section_page_binding(&self, section: usize) -> Result<PageBinding, PageSetupError> {
        let section = self.core.document().sections.get(section).ok_or(PageSetupError::SectionNotFound)?;
        Ok(read_binding(&section.section_def.page_def))
    }

    /// Stores 제본 (한쪽, 맞쪽 or 위로) for a run of sections, as one edit.
    pub(crate) fn set_section_range_page_binding(
        &mut self, sections: std::ops::Range<usize>, binding: PageBinding,
    ) -> Result<bool, PageSetupError> {
        let document = self.core.document();
        if sections.is_empty() || sections.end > document.sections.len() {
            return Err(PageSetupError::SectionNotFound);
        }
        let code: u32 = match binding {
            PageBinding::OneSide => 0,
            PageBinding::Facing => 1,
            PageBinding::Top => 2,
        };
        let mut plans = Vec::new();
        for index in sections {
            let original = &document.sections[index];
            if read_binding(&original.section_def.page_def) == binding {
                continue;
            }
            let current = read_page_setup(&original.section_def.page_def);
            if !valid_geometry(current) || !supports_page_edit(original) {
                return Err(PageSetupError::UnsupportedContent);
            }
            let mut expected = copy_section_model(original);
            let page = &mut expected.section_def.page_def;
            page.binding = match binding {
                PageBinding::OneSide => BindingMethod::SingleSided,
                PageBinding::Facing => BindingMethod::DuplexSided,
                PageBinding::Top => BindingMethod::TopFlip,
            };
            page.attr = (page.attr & !0x07) | u32::from(page.landscape) | (code << 1);
            let page = page.clone();
            for control in &mut expected.paragraphs[0].controls {
                if let Control::SectionDef(owner) = control {
                    owner.page_def = page;
                    break;
                }
            }
            plans.push((index, expected));
        }
        if plans.is_empty() {
            return Ok(false);
        }
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            for (index, expected) in plans {
                let neighbors = other_section_state(core.document(), index);
                core.set_page_def_native(index, &format!("{{\"binding\":{code}}}")).map_err(|_| failed)?;
                let document = core.document();
                let current = document.sections.get(index).ok_or(failed)?;
                if !laid_out_again(&expected, current)
                    || other_section_state(document, index) != neighbors
                    || document_resource_state(document) != resources
                {
                    return Err(failed);
                }
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => PageSetupError::RecoveryFailed,
            _ => PageSetupError::UpdateFailed,
        })?;
        Ok(true)
    }

    /// 줄 격자 and 글자 격자 of a section: each grid's pitch in HWPUNIT, 0 where it is off.
    pub(crate) fn section_page_grid(&self, section: usize) -> Result<(i16, i16), PageSetupError> {
        let section = self.core.document().sections.get(section).ok_or(PageSetupError::SectionNotFound)?;
        Ok((section.section_def.line_grid, section.section_def.char_grid))
    }

    /// Stores 줄 격자 and 글자 격자 pitches (HWPUNIT, 0 turns one off) for a run of sections, as one edit.
    pub(crate) fn set_section_range_page_grid(
        &mut self, sections: std::ops::Range<usize>, (lines, characters): (i16, i16),
    ) -> Result<bool, PageSetupError> {
        let document = self.core.document();
        if sections.is_empty() || sections.end > document.sections.len() {
            return Err(PageSetupError::SectionNotFound);
        }
        if lines < 0 || characters < 0 {
            return Err(PageSetupError::InvalidGeometry);
        }
        let mut plans = Vec::new();
        for index in sections {
            let original = &document.sections[index];
            if (original.section_def.line_grid, original.section_def.char_grid) == (lines, characters) {
                continue;
            }
            let current = read_page_setup(&original.section_def.page_def);
            if !valid_geometry(current) || !supports_page_edit(original) {
                return Err(PageSetupError::UnsupportedContent);
            }
            let mut expected = copy_section_model(original);
            expected.section_def.line_grid = lines;
            expected.section_def.char_grid = characters;
            for control in &mut expected.paragraphs[0].controls {
                if let Control::SectionDef(owner) = control {
                    owner.line_grid = lines;
                    owner.char_grid = characters;
                    break;
                }
            }
            plans.push((index, expected));
        }
        if plans.is_empty() {
            return Ok(false);
        }
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            for (index, expected) in plans {
                let neighbors = other_section_state(core.document(), index);
                let old_grids = core.document().sections.get(index).map(|section| (section.section_def.line_grid, section.section_def.char_grid));
                {
                    let section = core.document_mut().sections.get_mut(index).ok_or(failed)?;
                    section.section_def.line_grid = lines;
                    section.section_def.char_grid = characters;
                    for control in &mut section.paragraphs[0].controls {
                        if let Control::SectionDef(owner) = control {
                            owner.line_grid = lines;
                            owner.char_grid = characters;
                            break;
                        }
                    }
                }
                // An empty page request makes the engine drop the section's stale stream and lay it out again.
                core.set_page_def_native(index, "{}").map_err(|_| failed)?;
                // The lines move onto the new 줄 격자 (or off the old one) and the characters onto the new
                // 글자 격자, as in Hangul 2024.
                let regrid = old_grids != Some((lines, characters));
                if regrid {
                    core.relayout_section_body_native(index);
                }
                let document = core.document();
                let current = document.sections.get(index).ok_or(failed)?;
                if !laid_out_again(&expected, current)
                    || other_section_state(document, index) != neighbors
                    || document_resource_state(document) != resources
                {
                    return Err(failed);
                }
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => PageSetupError::RecoveryFailed,
            _ => PageSetupError::UpdateFailed,
        })?;
        Ok(true)
    }

    fn set_page_setup_for_indices(
        &mut self, indices: impl IntoIterator<Item = usize>, setup: SectionPageSetup,
    ) -> Result<bool, PageSetupError> {
        let document = self.core.document();
        let mut plans = Vec::new();
        for index in indices {
            let original = document.sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
            let current = read_page_setup(&original.section_def.page_def);
            if current == setup {
                continue;
            }
            if !valid_geometry(setup) {
                return Err(PageSetupError::InvalidGeometry);
            }
            if !valid_geometry(current) || !supports_page_edit(original) {
                return Err(PageSetupError::UnsupportedContent);
            }
            let mut expected = copy_section_model(original);
            let old_width = PageAreas::from_page_def(&original.section_def.page_def).body_area.width();
            let json = apply_expected_setup(&mut expected, setup);
            let new_width = PageAreas::from_page_def(&expected.section_def.page_def).body_area.width();
            fit_stored_column_widths(&mut expected, old_width, new_width);
            plans.push((index, expected, json, (old_width, new_width)));
        }
        if plans.is_empty() {
            return Ok(false);
        }

        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            for (index, expected, json, (old_width, new_width)) in plans {
                let neighbors = other_section_state(core.document(), index);
                if let Some(section) = core.document_mut().sections.get_mut(index) {
                    fit_stored_column_widths(section, old_width, new_width);
                }
                core.set_page_def_native(index, &json).map_err(|_| failed)?;
                let document = core.document();
                let current = document.sections.get(index).ok_or(failed)?;
                // A page too narrow for a paragraph's own margins leaves it without lines.
                // One the file stored without lines is laid out when it is drawn.
                let lined = current.paragraphs.iter().zip(&expected.paragraphs).all(|(paragraph, before)| {
                    paragraph.text.is_empty() || !paragraph.line_segs.is_empty() || before.line_segs.is_empty()
                });
                if !lined || !laid_out_again(&expected, current)
                    || other_section_state(document, index) != neighbors
                    || document_resource_state(document) != resources
                {
                    return Err(failed);
                }
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => PageSetupError::RecoveryFailed,
            _ => PageSetupError::UpdateFailed,
        })?;
        Ok(true)
    }
}

fn read_binding(page: &PageDef) -> PageBinding {
    match page.binding {
        BindingMethod::SingleSided => PageBinding::OneSide,
        BindingMethod::DuplexSided => PageBinding::Facing,
        BindingMethod::TopFlip => PageBinding::Top,
    }
}

fn read_page_setup(page: &PageDef) -> SectionPageSetup {
    SectionPageSetup {
        paper_width: PageLength(page.width),
        paper_height: PageLength(page.height),
        orientation: if page.landscape { PageOrientation::Landscape } else { PageOrientation::Portrait },
        margins: PageMargins {
            left: PageLength(page.margin_left),
            right: PageLength(page.margin_right),
            top: PageLength(page.margin_top),
            bottom: PageLength(page.margin_bottom),
            header: PageLength(page.margin_header),
            footer: PageLength(page.margin_footer),
            gutter: PageLength(page.margin_gutter),
        },
    }
}

pub(super) fn valid_geometry(setup: SectionPageSetup) -> bool {
    let (PageLength(width), PageLength(height)) = setup.oriented_size();
    let PageMargins {
        left: PageLength(left), right: PageLength(right), gutter: PageLength(gutter),
        top: PageLength(top), bottom: PageLength(bottom), header: PageLength(header), footer: PageLength(footer),
    } = setup.margins;
    // PageAreas uses signed geometry and adds the head/foot space to the body
    // margins. Compare without saturating into the engine's fallback area.
    setup.paper_width.0 <= setup.paper_height.0
        && width <= i32::MAX as u32 && height <= i32::MAX as u32
        && u64::from(left) + u64::from(right) + u64::from(gutter) < u64::from(width)
        && u64::from(top) + u64::from(bottom) + u64::from(header) + u64::from(footer) < u64::from(height)
}

/// Horizontal sections whose one definition sits in their first paragraph, whatever they hold.
fn supports_page_edit(section: &Section) -> bool {
    let mut owners = section.paragraphs.iter().enumerate().flat_map(|(index, paragraph)| {
        paragraph.controls.iter().filter_map(move |control| match control {
            Control::SectionDef(owner) => Some((index, owner)),
            _ => None,
        })
    });
    matches!(owners.next(), Some((0, _))) && owners.next().is_none()
}

/// Columns with widths of their own in HWPUNIT (HWPX) keep their shares of the new body width.
fn fit_stored_column_widths(section: &mut Section, old: i32, new: i32) {
    if old <= 0 || new <= 0 || old == new {
        return;
    }
    let fit = |value: &mut i16| {
        let scaled = (i64::from(*value) * i64::from(new) + i64::from(old) / 2) / i64::from(old);
        *value = i16::try_from(scaled).unwrap_or(*value);
    };
    for control in section.paragraphs.iter_mut().flat_map(|paragraph| &mut paragraph.controls) {
        if let Control::ColumnDef(columns) = control {
            if !columns.same_width && !columns.proportional_widths {
                columns.widths.iter_mut().for_each(fit);
                columns.gaps.iter_mut().for_each(fit);
            }
        }
    }
}

fn apply_expected_setup(expected: &mut Section, setup: SectionPageSetup) -> String {
    let page = &mut expected.section_def.page_def;
    let PageMargins {
        left: PageLength(left), right: PageLength(right), gutter: PageLength(gutter),
        top: PageLength(top), bottom: PageLength(bottom), header: PageLength(header), footer: PageLength(footer),
    } = setup.margins;
    let PageLength(width) = setup.paper_width;
    let PageLength(height) = setup.paper_height;
    let landscape = setup.orientation == PageOrientation::Landscape;
    page.width = width;
    page.height = height;
    page.margin_left = left;
    page.margin_right = right;
    page.margin_top = top;
    page.margin_bottom = bottom;
    page.margin_header = header;
    page.margin_footer = footer;
    page.margin_gutter = gutter;
    page.landscape = landscape;
    page.attr = (page.attr & !1) | u32::from(landscape);
    for control in &mut expected.paragraphs[0].controls {
        if let Control::SectionDef(owner) = control {
            owner.page_def = page.clone();
            break;
        }
    }
    format!(concat!(
        "{{\"width\":{width},\"height\":{height},\"landscape\":{landscape},",
        "\"marginLeft\":{left},\"marginRight\":{right},\"marginTop\":{top},\"marginBottom\":{bottom},",
        "\"marginHeader\":{header},\"marginFooter\":{footer},\"marginGutter\":{gutter}}}"
    ), width=width, height=height, landscape=landscape, left=left, right=right, top=top,
        bottom=bottom, header=header, footer=footer, gutter=gutter)
}

pub(super) fn matches_updated_section(mut expected: Section, actual: &Section, rewrapped: bool) -> bool {
    if rewrapped {
        for (expected, actual) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
            if !actual.text.is_empty() && actual.line_segs.is_empty() {
                return false;
            }
            // These cached rows are regenerated when the available width changes.
            expected.line_segs.clone_from(&actual.line_segs);
            expected.layout_only_fill_lines = actual.layout_only_fill_lines;
            expected.hwpx_axis_shift = actual.hwpx_axis_shift;
        }
    }
    section_model_digest(&expected) == section_model_digest(actual)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, DocumentFormat, NewDocument, PageRange};

    const PNG: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13,
        73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
        8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0,
        12, 73, 68, 65, 84, 120, 156, 99, 48, 41, 155, 2,
        0, 2, 32, 1, 63, 212, 17, 101, 144, 0, 0, 0,
        0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];

    #[test]
    fn binding_is_stored_survives_saving_and_mirrors_even_pages() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = crate::new_document(NewDocument::default()).unwrap();
            assert_eq!(document.section_page_binding(0), Ok(crate::PageBinding::OneSide));
            assert_eq!(document.set_section_range_page_binding(0..1, crate::PageBinding::OneSide), Ok(false));
            assert_eq!(document.set_section_range_page_binding(0..2, crate::PageBinding::Facing), Err(PageSetupError::SectionNotFound));
            let setup = document.section_page_setup(0).unwrap();
            assert_eq!(document.set_section_range_page_binding(0..1, crate::PageBinding::Facing), Ok(true));
            assert_eq!(document.section_page_binding(0), Ok(crate::PageBinding::Facing));
            assert_eq!(document.section_page_setup(0), Ok(setup), "{format:?}");
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_page_binding(0), Ok(crate::PageBinding::Facing), "{format:?}");
            assert_eq!(reopened.section_page_setup(0), Ok(setup), "{format:?}");
            assert_eq!(document.set_section_range_page_binding(0..1, crate::PageBinding::Top), Ok(true));
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_page_binding(0), Ok(crate::PageBinding::Top), "{format:?}");
        }
    }

    #[test]
    fn grid_is_stored_and_survives_saving() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = crate::new_document(NewDocument::default()).unwrap();
            assert_eq!(document.section_page_grid(0), Ok((0, 0)));
            assert_eq!(document.set_section_range_page_grid(0..1, (0, 0)), Ok(false));
            assert_eq!(document.set_section_range_page_grid(0..1, (-1, 0)), Err(PageSetupError::InvalidGeometry));
            let setup = document.section_page_setup(0).unwrap();
            assert_eq!(document.set_section_range_page_grid(0..1, (1200, 900)), Ok(true), "{format:?}");
            assert_eq!(document.section_page_setup(0), Ok(setup));
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_page_grid(0), Ok((1200, 900)), "{format:?}");
            assert_eq!(reopened.section_page_setup(0), Ok(setup), "{format:?}");
            assert_eq!(document.set_section_range_page_grid(0..1, (0, 0)), Ok(true));
            assert_eq!(document.section_page_grid(0), Ok((0, 0)));
        }
    }

    #[test]
    fn letter_landscape_roundtrip_preserves_the_next_sections_header_and_footer() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.core.insert_text_native(0, 0, 0, "첫째둘째").unwrap();
        document.core.insert_section_break_native(0, 0, 2).unwrap();
        for (header, text) in [(true, "이웃 머리말"), (false, "이웃 꼬리말")] {
            document.core.create_header_footer_native(1, header, 0).unwrap();
            document.core.insert_text_in_header_footer_native(1, header, 0, 0, 0, text).unwrap();
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut live = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            let a4 = live.section_page_setup(0).unwrap();
            assert_eq!(a4.oriented_size(), (PageLength(59_528), PageLength(84_186)));
            assert_eq!(a4.orientation, PageOrientation::Portrait);
            let letter = SectionPageSetup {
                paper_width: PageLength(61_200), paper_height: PageLength(79_200),
                orientation: PageOrientation::Landscape, ..a4
            };
            let neighbor_setup = live.section_page_setup(1).unwrap();
            let neighbor_layout = live.layout(PageRange(1..2)).unwrap();
            assert_eq!(neighbor_layout.total_pages, 2);
            for text in ["이웃 머리말", "이웃 꼬리말"] {
                assert_eq!(neighbor_layout.pages[0].text.iter().filter(|run| run.text == text).count(), 1);
            }
            for setup in [letter, a4] {
                assert_eq!(live.set_section_page_setup(0, setup), Ok(true));
                assert_eq!(live.layout(PageRange(1..2)).unwrap(), neighbor_layout);
                live = EngineDocument::open(&live.encode(format).unwrap()).unwrap();
                assert_eq!(live.section_page_setup(0), Ok(setup));
                assert_eq!(live.section_page_setup(1), Ok(neighbor_setup));
                assert_eq!(live.layout(PageRange(1..2)).unwrap(), neighbor_layout);
                let page = &live.layout(PageRange(0..1)).unwrap().pages[0];
                let (width, height) = setup.oriented_size();
                assert!((page.size.width - f64::from(width.0) / 75.0).abs() < 0.0001);
                assert!((page.size.height - f64::from(height.0) / 75.0).abs() < 0.0001);
                println!("{format:?}: {:?} {width:?} × {height:?}; next page exact", setup.orientation);
            }
        }
    }

    #[test]
    fn changed_geometry_rolls_back_if_an_existing_paragraph_cannot_reflow() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.core.insert_text_native(0, 0, 0, "여백 있는 본문").unwrap();
        document.core.apply_para_format_native(0, 0, r#"{"marginLeft":8000}"#).unwrap();
        let settings = document.section_page_setup(0).unwrap();
        let before = document.layout(PageRange(0..1)).unwrap();
        let formats = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
        let encodings = formats.map(|format| document.encode(format).unwrap());
        let mut setup = settings;
        setup.margins.right = PageLength(settings.paper_width.0 - settings.margins.left.0 - 100);
        assert!(valid_geometry(setup));
        assert_eq!(document.set_section_page_setup(0, setup), Err(PageSetupError::UpdateFailed));
        assert_eq!(document.section_page_setup(0), Ok(settings));
        assert_eq!(document.layout(PageRange(0..1)).unwrap(), before);
        assert_eq!(formats.map(|format| document.encode(format).unwrap()), encodings);
    }

    #[test]
    fn a_binary_body_stream_with_a_stray_tail_is_kept_until_an_edit_and_then_rewritten() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let section = &mut document.core.document_mut().sections[0];
        section.raw_stream.as_mut().unwrap().extend_from_slice(&[0x44, 0x51, 0x5A]);
        section.seal_raw_provenance();
        let before = document.encode(DocumentFormat::Hwp).unwrap();
        let mut reopened = EngineDocument::open(&before).unwrap();
        let mut updated = reopened.section_page_setup(0).unwrap();
        updated.orientation = PageOrientation::Landscape;
        assert_eq!(reopened.encode(DocumentFormat::Hwp).unwrap(), before, "nothing changed, so every byte stays");
        // An edit rewrites the body stream, as typing does.
        assert_eq!(reopened.set_section_page_setup(0, updated), Ok(true));
        let again = EngineDocument::open(&reopened.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        assert_eq!(again.section_page_setup(0).unwrap().orientation, PageOrientation::Landscape);
    }

    #[test]
    fn editing_one_reopened_section_preserves_neighbor_pages_and_picture_assets() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.core.insert_text_native(0, 0, 0, "앞🙂뒤편").unwrap();
        document.core.insert_section_break_native(0, 0, "앞🙂".chars().count()).unwrap();
        document.core.insert_picture_native(
            1, 0, 0, &[], PNG, 1800, 1800, 1, 1, "png", "참조 그림", None, None,
        ).unwrap();

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            let settings = reopened.section_page_setup(1).unwrap();
            let before = reopened.layout(PageRange(1..2)).unwrap();
            let mut setup = reopened.section_page_setup(0).unwrap();
            setup.orientation = PageOrientation::Landscape;
            setup.margins.left = PageLength(4_200);
            assert_eq!(reopened.set_section_page_setup(0, setup), Ok(true), "{format:?}");
            assert_eq!(reopened.section_page_setup(1), Ok(settings));
            assert_eq!(reopened.layout(PageRange(1..2)).unwrap(), before);
            assert_eq!(reopened.paragraph_text(BodyParagraph { section: 0, paragraph: 0 }).unwrap(), "앞🙂");

            let roundtrip = EngineDocument::open(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(roundtrip.section_page_setup(0), Ok(setup));
            assert_eq!(roundtrip.section_page_setup(1), Ok(settings));
            let assets = &roundtrip.core.document().bin_data_content;
            assert_eq!(assets.len(), 1);
            assert_eq!(assets[0].extension, "png");
            assert_eq!(assets[0].data.load(), PNG);
            assert!(roundtrip.core.document().sections[1].paragraphs.iter().any(|paragraph| {
                paragraph.controls.iter().any(|control| matches!(control, Control::Picture(_)))
            }));
        }
    }
}
