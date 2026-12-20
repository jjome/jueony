use std::ops::Range;

#[path = "note_structure.rs"]
pub(super) mod structure;

use ::rhwp::{
    model::{control::{AutoNumberType, Control}, document::Section, paragraph::Paragraph, raw_provenance::section_model_digest},
    DocumentCore,
};

use super::{
    has_unmapped_annotations, header_footer::paragraph_properties_preserved, header_footer_view::plain_style,
    preservation::{character_shapes, copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild},
    replacement_source, EngineDocument,
};
use crate::{AppliedBodyNoteEdit, BodyNoteAddress, BodyNoteError, BodyNoteKind, BodyParagraph, EditDocumentError, TextPosition};

impl EngineDocument {
    pub(crate) fn checked_style_order_footnote(
        &self,
    ) -> Result<(BodyNoteAddress, TextPosition, u8), EditDocumentError> {
        let (address, marker, id) = self.style_order_footnote_owner()?;
        self.direct_footnote_style_alignment(address, marker, id)?;
        footnote_alignment_layout(self, address)?;
        Ok((address, marker, id))
    }

    pub(crate) fn style_order_footnote_owner(
        &self,
    ) -> Result<(BodyNoteAddress, TextPosition, u8), EditDocumentError> {
        let address = direct_footnote_on_page(&self.core, 0)?;
        let marker = self.body_note_return_position(address).map_err(|_| UNSUPPORTED)?;
        let id = note_paragraph(&self.core, address).map_err(|_| UNSUPPORTED)?.style_id;
        Ok((address, marker, id))
    }

    pub(crate) fn checked_style_order_endnote(&self) -> Result<(BodyNoteAddress, TextPosition, u8, u32, u64), EditDocumentError> {
        let info = self.style_order_endnote_owner()?;
        self.checked_direct_note_style(info.0, info.1, info.2)?;
        Ok(info)
    }

    pub(crate) fn style_order_endnote_owner(&self) -> Result<(BodyNoteAddress, TextPosition, u8, u32, u64), EditDocumentError> {
        let [section] = self.core.document().sections.as_slice() else { return Err(UNSUPPORTED); };
        let mut candidates = section.paragraphs.iter().enumerate().flat_map(|(paragraph, owner)| {
            owner.controls.iter().enumerate().filter_map(move |(control, node)| {
                matches!(node, Control::Endnote(_)).then_some(BodyNoteAddress {
                    anchor: BodyParagraph { section: 0, paragraph }, control, paragraph: 0, kind: BodyNoteKind::Endnote,
                })
            })
        });
        let address = candidates.next().ok_or(UNSUPPORTED)?;
        if candidates.next().is_some() { return Err(UNSUPPORTED); }
        let marker = self.body_note_return_position(address).map_err(|_| UNSUPPORTED)?;
        let style = note_paragraph(&self.core, address).map_err(|_| UNSUPPORTED)?.style_id;
        // Native pagination resolves the original direct body control; a text
        // match or a virtual index alone does not establish ownership.
        let raw = self.core.get_note_edit_info_native(0, address.anchor.paragraph, address.control).map_err(|_| UNSUPPORTED)?;
        let owner: serde_json::Value = serde_json::from_str(&raw).map_err(|_| UNSUPPORTED)?;
        let page = owner["pageNum"].as_u64().and_then(|page| u32::try_from(page).ok()).ok_or(UNSUPPORTED)?;
        let virtual_index = owner["virtualParaIndex"].as_u64().ok_or(UNSUPPORTED)?;
        if owner["ok"].as_bool() != Some(true) || owner["kind"].as_str() != Some("endnote")
            || owner["fnParaIndex"].as_u64() != Some(0) || page >= self.core.page_count()
            || virtual_index < section.paragraphs.len() as u64
        {
            return Err(UNSUPPORTED);
        }
        Ok((address, marker, style, page, virtual_index))
    }

    pub(crate) fn page_direct_footnote_style_alignment(
        &self, page: u32, id: u8,
    ) -> Result<(BodyNoteAddress, TextPosition, u16, crate::ParagraphAlignment), EditDocumentError> {
        let address = direct_footnote_on_page(&self.core, page)?;
        let marker = self.body_note_return_position(address).map_err(|_| UNSUPPORTED)?;
        let (shape, alignment) = self.direct_footnote_style_alignment(address, marker, id)?;
        Ok((address, marker, shape, alignment))
    }

    pub(crate) fn direct_footnote_style_alignment(
        &self, address: BodyNoteAddress, marker: TextPosition, id: u8,
    ) -> Result<(u16, crate::ParagraphAlignment), EditDocumentError> {
        if address.kind != BodyNoteKind::Footnote { return Err(UNSUPPORTED); }
        self.checked_direct_note_style(address, marker, id)
    }

    fn checked_direct_note_style(
        &self, address: BodyNoteAddress, marker: TextPosition, id: u8,
    ) -> Result<(u16, crate::ParagraphAlignment), EditDocumentError> {
        use ::rhwp::model::control::AutoNumberType;
        self.check_style_reference_resources()?;
        let (max_pages, number_type) = match address.kind {
            BodyNoteKind::Footnote => (1, AutoNumberType::Footnote),
            BodyNoteKind::Endnote => (2, AutoNumberType::Endnote),
        };
        let document = self.core.document();
        let [section] = document.sections.as_slice() else { return Err(UNSUPPORTED); };
        let plain_section = |definition: &::rhwp::model::document::SectionDef| {
            definition.master_pages.is_empty()
                && definition.extra_child_records.is_empty()
                && definition.raw_ctrl_extra.iter().all(|&byte| byte == 0)
        };
        if self.opened_format.is_none() || address.anchor.section != 0 || address.paragraph != 0
            || id == 0 || document.header.encrypted || document.header.distribution
            || !(1..=max_pages).contains(&self.core.page_count())
            || !plain_section(&section.section_def)
            || section.paragraphs.iter().enumerate().any(|(index, owner)| {
                owner.style_id == id || usize::from(owner.style_id) >= document.doc_info.styles.len()
                    || super::has_unmapped_paragraph_metadata(owner) || has_unmapped_annotations(owner)
                    || owner.text.chars().any(char::is_control) || owner.ctrl_data_records.iter().any(Option::is_some)
                    || owner.controls.iter().enumerate().any(|(control, value)| match value {
                        Control::SectionDef(definition) => !plain_section(definition),
                        Control::ColumnDef(columns) => columns.column_count != 1,
                        Control::Footnote(note) if address.kind == BodyNoteKind::Footnote =>
                            index != address.anchor.paragraph || control != address.control || note.paragraphs.len() != 1,
                        Control::Endnote(note) if address.kind == BodyNoteKind::Endnote =>
                            index != address.anchor.paragraph || control != address.control || note.paragraphs.len() != 1,
                        _ => true,
                    })
            })
            || self.body_note_return_position(address).map_err(|_| UNSUPPORTED)? != marker
        {
            return Err(UNSUPPORTED);
        }
        let target = note_paragraph(&self.core, address).map_err(|_| UNSUPPORTED)?;
        let style = document.doc_info.styles.get(usize::from(id)).ok_or(UNSUPPORTED)?;
        let shape = document.doc_info.para_shapes.get(usize::from(style.para_shape_id)).ok_or(UNSUPPORTED)?;
        if style.style_type != 0 || target.style_id != id || target.para_shape_id != style.para_shape_id
            || !super::paragraph_alignment::raw_shape_can_rebuild(shape)
            || target.text.is_empty() || target.text.chars().any(char::is_control)
            || target.line_segs.len() != 1 || target.line_segs[0].line_height <= 0
            || target.ctrl_data_records.iter().any(Option::is_some)
            || super::has_unmapped_paragraph_metadata(target) || has_unmapped_annotations(target)
            || !matches!(target.controls.as_slice(), [] | [Control::AutoNumber(_)])
            || target.controls.first().is_some_and(|control| !matches!(control,
                Control::AutoNumber(number) if number.number_type == number_type
                    && note_marker_scalar(target, 0) == Some(0)))
        {
            return Err(UNSUPPORTED);
        }
        Ok((style.para_shape_id, super::paragraph_alignment::public_alignment(shape.alignment)))
    }

    pub(crate) fn set_direct_footnote_style_alignment(
        &mut self, address: BodyNoteAddress, marker: TextPosition, id: u8, expected_shape: u16,
        alignment: crate::ParagraphAlignment,
    ) -> Result<bool, EditDocumentError> {
        use ::rhwp::model::style::{Alignment, ParaShapeMods};
        let failed = EditDocumentError::EditFailed;
        let (shape, current) = self.direct_footnote_style_alignment(address, marker, id)?;
        if shape != expected_shape { return Err(UNSUPPORTED); }
        let requested = match alignment {
            crate::ParagraphAlignment::Left => Alignment::Left,
            crate::ParagraphAlignment::Center => Alignment::Center,
            crate::ParagraphAlignment::Right => Alignment::Right,
            _ => return Err(UNSUPPORTED),
        };
        let before = footnote_alignment_layout(self, address)?;
        if current == alignment { return Ok(false); }
        let format = self.opened_format.ok_or(UNSUPPORTED)?;
        let document = self.core.document();
        let desired = ParaShapeMods { alignment: Some(requested), ..Default::default() }
            .apply_to(&document.doc_info.para_shapes[usize::from(shape)]);
        let mut expected = copy_section_model(&document.sections[0]);
        if !raw_section_can_rebuild(&document.sections[0], &expected) { return Err(UNSUPPORTED); }
        let mut plan = document.clone();
        let replacement = super::paragraph_alignment::stage_alignment_shape(&mut plan.doc_info, id, format, desired)?;
        let Control::Footnote(note) = &mut expected.paragraphs[address.anchor.paragraph].controls[address.control] else {
            return Err(UNSUPPORTED);
        };
        note.paragraphs[0].para_shape_id = replacement;
        plan.sections[0].paragraphs[address.anchor.paragraph].controls[address.control] =
            expected.paragraphs[address.anchor.paragraph].controls[address.control].clone();
        plan.sections[0].raw_stream = None;
        let expected_section = section_model_digest(&expected);
        let expected_resources = document_resource_state(&plan);
        let preserved = |core: &DocumentCore| {
            let model = core.document();
            document_resource_state(model) == expected_resources
                && model.sections.first().is_some_and(|section| section_model_digest(section) == expected_section)
        };
        let mut staged = crate::new_document(crate::NewDocument::default()).map_err(|_| failed)?;
        staged.inner.core.set_document(plan);
        let copy = staged.encode(format).map_err(|_| failed)?;
        let reopened = crate::open_document(&copy).map_err(|_| failed)?;
        for candidate in [&staged.inner, &reopened.inner] {
            if !preserved(&candidate.core)
                || candidate.body_note_return_position(address).map_err(|_| failed)? != marker
            {
                return Err(failed);
            }
            let mut after = footnote_alignment_layout(candidate, address)?;
            let delta = after.1[0].bounds.x - before.1[0].bounds.x;
            if !delta.is_finite() || delta.abs() < 1.0 || after.1.len() != before.1.len() {
                return Err(failed);
            }
            for (new, old) in after.1.iter_mut().zip(&before.1) {
                if ((new.bounds.x - old.bounds.x) - delta).abs() > 0.05 { return Err(failed); }
                new.bounds.x = old.bounds.x;
            }
            if after != before { return Err(failed); }
        }
        self.atomic_edit(|core| {
            core.set_document(staged.inner.core.document().clone());
            if !preserved(core) { return Err(failed); }
            Ok(true)
        })
    }

    pub(crate) fn adjacent_body_note(
        &self, from: BodyNoteAddress, forward: bool,
    ) -> Result<Option<BodyNoteAddress>, BodyNoteError> {
        note_paragraph(&self.core, from)?;
        let mut previous = None;
        let mut found = false;
        for (section, model) in self.core.document().sections.iter().enumerate() {
            for paragraph in 0..model.paragraphs.len() {
                let anchor = BodyParagraph { section, paragraph };
                for address in self.body_notes(anchor)? {
                    if address.kind != from.kind || address.paragraph != 0 {
                        continue;
                    }
                    if address.anchor == from.anchor && address.control == from.control {
                        if !forward {
                            return Ok(previous);
                        }
                        found = true;
                    } else if found {
                        return Ok(Some(address));
                    }
                    previous = Some(address);
                }
            }
        }
        Ok(None)
    }

    pub(crate) fn body_notes(&self, anchor: BodyParagraph) -> Result<Vec<BodyNoteAddress>, BodyNoteError> {
        let owner = body(&self.core, anchor)?;
        Ok(owner.controls.iter().enumerate().flat_map(|(control, value)| {
            let (kind, count) = match value {
                Control::Footnote(note) => (BodyNoteKind::Footnote, note.paragraphs.len()),
                Control::Endnote(note) => (BodyNoteKind::Endnote, note.paragraphs.len()),
                _ => return None,
            };
            Some((0..count).map(move |paragraph| BodyNoteAddress { anchor, control, paragraph, kind }))
        }).flatten().collect())
    }

    pub(crate) fn body_note_text(&self, address: BodyNoteAddress) -> Result<&str, BodyNoteError> {
        Ok(&note_paragraph(&self.core, address)?.text)
    }

    pub(crate) fn two_paragraph_footnote_view(
        &self, page: u32, address: BodyNoteAddress,
    ) -> Result<Option<String>, BodyNoteError> {
        let unsupported = BodyNoteError::UnsupportedContent;
        if address.kind != BodyNoteKind::Footnote || address.paragraph != 0 {
            return Err(unsupported);
        }
        let host = body(&self.core, address.anchor)?;
        let Some(Control::Footnote(note)) = host.controls.get(address.control) else {
            return Err(BodyNoteError::NoteNotFound);
        };
        if note.paragraphs.len() == 1 {
            return Ok(None);
        }
        let model = self.core.document();
        let [first, second] = note.paragraphs.as_slice() else { return Err(unsupported) };
        if model.header.encrypted || model.header.distribution || model.provenance.hwp3_lineage
            || !supports_body_caret(host) || host.ctrl_data_records.get(address.control).is_some_and(Option::is_some)
            || note.list_header_property != 0
            || !matches!(first.controls.as_slice(), [Control::AutoNumber(number)] if number.number_type == AutoNumberType::Footnote)
            || first.control_text_positions() != [0] || !second.controls.is_empty()
            || first.text.encode_utf16().count() + 2 + second.text.encode_utf16().count() > FOOTNOTE_VIEW_MAX_UTF16
            || plain_style(first, &model.doc_info).is_none() || plain_style(second, &model.doc_info).is_none()
        {
            return Err(unsupported);
        }
        if sole_footnote_on_page(&self.core, page).ok() != Some(address) {
            return self.grouped_root_footnote_view(page, address, 2..=2).map(Some);
        }
        let marker = self.body_note_return_position(address)?;
        if !self.caret_rect(marker).is_ok_and(|rect| rect.page_index == page) {
            return Err(unsupported);
        }
        if rendered_root_footnote_paragraphs(&self.core, page, address.anchor.section).is_none() {
            // A note that goes on to the next page is read only through the page proof.
            return self.grouped_root_footnote_view(page, address, 2..=2).map(Some);
        }
        Ok(Some(format!("{}\r\n{}", first.text, second.text)))
    }

    /// Reads `address` when its marker and the start of its text are on `page`
    /// among the page's checked footnotes, with a paragraph count in `counts`.
    /// A note drawn only in part on `page` is read when the next page starts
    /// with the rest of it, from exactly where `page` stops, to its end.
    fn grouped_root_footnote_view(
        &self, page: u32, address: BodyNoteAddress, counts: std::ops::RangeInclusive<usize>,
    ) -> Result<String, BodyNoteError> {
        let unsupported = BodyNoteError::UnsupportedContent;
        let notes = self.page_footnotes(page, Some((address, counts)))?;
        let (source, end) = notes.iter().find_map(|drawn| match &drawn.note {
            PageFootnote::Body { owner, source, continued: false, .. } if *owner == address => Some((source, drawn.end)),
            _ => None,
        }).ok_or(unsupported)?;
        if end != (source.len(), 0) {
            let following = page.checked_add(1).ok_or(unsupported)?;
            let next = self.page_footnotes(following, None).map_err(|_| unsupported)?;
            let continues = next.first().is_some_and(|drawn| {
                drawn.start == end && drawn.end == (source.len(), 0)
                    && matches!(&drawn.note, PageFootnote::Body { owner, continued: true, .. } if *owner == address)
            });
            if !continues {
                return Err(unsupported);
            }
        }
        Ok(source.join("\r\n"))
    }

    pub(crate) fn three_paragraph_footnote_view(
        &self, page: u32, address: BodyNoteAddress,
    ) -> Result<String, BodyNoteError> {
        self.exact_root_footnote_view::<3>(page, address)
    }

    pub(crate) fn four_paragraph_footnote_view(
        &self, page: u32, address: BodyNoteAddress,
    ) -> Result<String, BodyNoteError> {
        self.exact_root_footnote_view::<4>(page, address)
    }

    pub(crate) fn extended_root_footnote_view(
        &self, page: u32, address: BodyNoteAddress,
    ) -> Result<String, BodyNoteError> {
        let unsupported = BodyNoteError::UnsupportedContent;
        let (source, _, _) = self.root_footnote_source(page, address, None, 5..=MAX_FOOTNOTE_VIEW_PARAGRAPHS)?;
        if sole_footnote_on_page(&self.core, page).ok() != Some(address) {
            return self.grouped_root_footnote_view(page, address, 5..=MAX_FOOTNOTE_VIEW_PARAGRAPHS);
        }
        let labels = self.root_note_labels(address)?;
        let paint = self.core.build_page_render_tree(page).map_err(|_| unsupported)?;
        if !footnote_paint_matches_models(&paint.root, [(&source[..], &labels.area[..])], true) {
            // A note that goes on to the next page is read only through the page proof.
            return self.grouped_root_footnote_view(page, address, 5..=MAX_FOOTNOTE_VIEW_PARAGRAPHS);
        }
        Ok(source.join("\r\n"))
    }

    /// Reads the only footnote rendered on `page` when a paragraph of a direct,
    /// unmerged, unprotected table cell owns it and the whole note is drawn
    /// there. Notes of one to sixteen plain paragraphs are read; paragraphs
    /// are joined by CRLF and each paragraph's format digest is returned.
    pub(crate) fn page_cell_footnote_view(&self, page: u32) -> Result<crate::CellFootnoteView, BodyNoteError> {
        let unsupported = BodyNoteError::UnsupportedContent;
        if self.core.get_page_footnote_info_native(page, 1).is_ok() {
            return Err(unsupported);
        }
        let Ok([view]) = <[_; 1]>::try_from(self.page_cell_footnote_views(page)?) else { return Err(unsupported) };
        Ok(view)
    }

    /// Reads every footnote of a direct table cell drawn on `page`, in page
    /// order, when the page's footnotes, of cells or of the body, are one to
    /// sixteen plain notes drawn whole and in order with their own numbers.
    pub(crate) fn page_cell_footnote_views(&self, page: u32) -> Result<Vec<crate::CellFootnoteView>, BodyNoteError> {
        Ok(self.page_footnotes(page, None)?.into_iter().filter_map(|drawn| match drawn.note {
            PageFootnote::Cell(cell) => Some(crate::CellFootnoteView {
                cell: cell.cell, control: cell.control, number: cell.number,
                text: cell.source.join("\r\n"), style_fingerprints: cell.styles,
            }),
            _ => None,
        }).collect())
    }

    /// Reads every footnote of a cell of a table inside a table cell drawn on `page`, in page
    /// order, under the same page proof as [`Self::page_cell_footnote_views`].
    pub(crate) fn page_nested_cell_footnote_views(&self, page: u32) -> Result<Vec<crate::NestedCellFootnoteView>, BodyNoteError> {
        Ok(self.page_footnotes(page, None)?.into_iter().filter_map(|drawn| match drawn.note {
            PageFootnote::Nested(note) => Some(crate::NestedCellFootnoteView {
                address: note.address, byte: note.byte, control: note.control, number: note.number,
                text: note.source.join("\r\n"),
            }),
            _ => None,
        }).collect())
    }

    /// Reads every footnote of a body text box drawn whole on `page`, in page
    /// order, under the same page proof as cell footnotes. A text box is read
    /// only while it holds a single footnote, since the page names the text
    /// box but not the paragraph inside it.
    pub(crate) fn page_text_box_footnote_views(
        &self, page: u32,
    ) -> Result<Vec<crate::TextBoxFootnoteView>, BodyNoteError> {
        Ok(self.page_footnotes(page, None)?.into_iter().filter_map(|drawn| match drawn.note {
            PageFootnote::TextBox(note) => Some(crate::TextBoxFootnoteView {
                owner: note.owner, paragraph: note.paragraph, control: note.control, number: note.number,
                text: note.source.join("\r\n"), style_fingerprints: note.styles,
            }),
            _ => None,
        }).collect())
    }

    /// Checks every footnote drawn on `page`: one to sixteen root footnotes,
    /// footnotes of direct table cells or of body text boxes, each a plain
    /// note of one to sixteen paragraphs with its own number and owner, and
    /// root footnotes with their own body markers, painted in page order.
    ///
    /// Every note is drawn whole, except that the first may be the rest of a
    /// root footnote whose marker is on the previous page and the last may be
    /// a root footnote that goes on to the next page. Each note's drawn span is
    /// returned. `selected` names a root footnote whose marker must be on the
    /// page, with a paragraph count in its range; its own errors are kept.
    fn page_footnotes(
        &self, page: u32, selected: Option<(BodyNoteAddress, std::ops::RangeInclusive<usize>)>,
    ) -> Result<Vec<DrawnNote<'_>>, BodyNoteError> {
        let unsupported = BodyNoteError::UnsupportedContent;
        let core = &self.core;
        let count = (0..=MAX_PAGE_FOOTNOTE_GROUP)
            .find(|&slot| core.get_page_footnote_info_native(page, slot).is_err())
            .ok_or(unsupported)?;
        if count == 0 {
            return Err(unsupported);
        }
        let mut notes = Vec::with_capacity(count);
        for slot in 0..count {
            let note = if let Ok(owner) = page_root_footnote_owner(core, page, slot) {
                let chosen = selected.as_ref().filter(|(address, _)| *address == owner);
                let range = chosen.map_or(1..=MAX_FOOTNOTE_VIEW_PARAGRAPHS, |(_, counts)| counts.clone());
                match self.root_footnote_source(page, owner, None, range) {
                    Ok((source, marker, number)) => {
                        let labels = self.root_note_labels(owner)?;
                        PageFootnote::Body { owner, marker, source, number, continued: false, labels }
                    }
                    Err(error) if chosen.is_some() => return Err(error),
                    Err(_) if slot == 0 && page > 0 => {
                        // The rest of a note whose marker is on the previous page.
                        let (source, marker, number) = self
                            .root_footnote_source(page - 1, owner, None, 1..=MAX_FOOTNOTE_VIEW_PARAGRAPHS)
                            .map_err(|_| unsupported)?;
                        let labels = self.root_note_labels(owner)?;
                        PageFootnote::Body { owner, marker, source, number, continued: true, labels }
                    }
                    Err(_) => return Err(unsupported),
                }
            } else if core.page_cell_footnote_source_native(page, slot).ok().flatten().is_some() {
                PageFootnote::Cell(self.page_cell_footnote_source(page, slot)?)
            } else if core.page_nested_cell_footnote_source_native(page, slot).ok().flatten().is_some() {
                PageFootnote::Nested(self.page_nested_cell_footnote_source(page, slot)?)
            } else {
                PageFootnote::TextBox(self.page_text_box_footnote_source(page, slot)?)
            };
            notes.push(note);
        }
        // A continued note keeps the number of the page its marker is on, which a 쪽마다 새로
        // 시작 page may give again to a note of its own.
        let numbers: Vec<u16> = notes.iter()
            .filter(|note| !matches!(note, PageFootnote::Body { continued: true, .. }))
            .map(PageFootnote::number).collect();
        let mut owners = Vec::new();
        let mut markers = Vec::new();
        let mut marked = Vec::new();
        let mut body_numbers = Vec::new();
        let mut body_markers = Vec::new();
        let mut cells = Vec::new();
        let mut text_boxes = Vec::new();
        let mut nested = Vec::new();
        for note in &notes {
            match note {
                PageFootnote::Body { owner, marker, number, continued, labels, .. } => {
                    owners.push(*owner);
                    markers.push(*marker);
                    if !*continued {
                        marked.push(*owner);
                        body_numbers.push(*number);
                        body_markers.push(labels.marker.clone());
                    }
                }
                PageFootnote::Cell(cell) => cells.push((cell.cell, cell.control)),
                PageFootnote::Nested(note) => nested.push((note.address.clone(), note.control)),
                PageFootnote::TextBox(note) => text_boxes.push(note.owner),
            }
        }
        if !distinct(&numbers) || !distinct(&owners) || !distinct(&markers) || !distinct(&cells)
            || !distinct(&text_boxes) || !distinct(&nested)
            || selected.as_ref().is_some_and(|(address, _)| !marked.contains(address))
        {
            return Err(unsupported);
        }
        let paint = core.build_page_render_tree(page).map_err(|_| unsupported)?;
        // The rest of a continued note starts where its first drawn run does.
        let starts = notes.iter().map(|note| match note {
            PageFootnote::Body { continued: true, .. } => first_drawn_footnote_point(&paint.root, 0)
                .filter(|start| *start != (0, 0)),
            _ => Some((0, 0)),
        }).collect::<Option<Vec<_>>>().ok_or(unsupported)?;
        let models: Vec<(&[&str], &[String], (usize, usize))> = notes.iter().zip(&starts)
            .map(|(note, start)| (note.source(), &note.labels().area[..], *start))
            .collect();
        // Cell and text box markers lie inside table and shape nodes, which the
        // body marker walk does not enter; a continued note's marker is on the previous page.
        if !marked.is_empty() && !root_body_note_markers_match_numbers(&paint.root, &marked, &body_numbers, &body_markers) {
            return Err(unsupported);
        }
        let ends = footnote_paint_spans(&paint.root, &models, true).ok_or(unsupported)?;
        let last = notes.len() - 1;
        let mut drawn = Vec::with_capacity(notes.len());
        for (slot, ((note, start), end)) in notes.into_iter().zip(starts).zip(ends).enumerate() {
            let whole_end = (note.source().len(), 0);
            let open_end = end != whole_end;
            let allowed = match &note {
                // A continued note finishes here; it may only lead the page.
                PageFootnote::Body { continued: true, .. } => slot == 0 && !open_end,
                // A note that goes on may only close the page.
                PageFootnote::Body { continued: false, .. } => !open_end || slot == last,
                PageFootnote::Cell(_) | PageFootnote::Nested(_) | PageFootnote::TextBox(_) => !open_end,
            };
            if !allowed {
                return Err(unsupported);
            }
            drawn.push(DrawnNote { note, start, end });
        }
        Ok(drawn)
    }

    /// Checks the footnote in `slot` of `page` as the only footnote of a body
    /// text box, a plain note of one to sixteen paragraphs. The page query
    /// names the text box but not the paragraph that owns the note, so a text
    /// box holding another footnote is refused.
    fn page_text_box_footnote_source(&self, page: u32, slot: usize) -> Result<TextBoxNoteSource<'_>, BodyNoteError> {
        let unsupported = BodyNoteError::UnsupportedContent;
        let core = &self.core;
        let raw = core.get_page_footnote_info_native(page, slot).map_err(|_| unsupported)?;
        let owner: serde_json::Value = serde_json::from_str(&raw).map_err(|_| unsupported)?;
        if owner["sourceType"].as_str() != Some("shape") {
            return Err(unsupported);
        }
        let index = |field: &str| owner[field].as_u64().and_then(|value| usize::try_from(value).ok()).ok_or(unsupported);
        let anchor = BodyParagraph { section: index("sectionIdx")?, paragraph: index("paraIdx")? };
        let shape_control = index("controlIdx")?;
        let host = body(core, anchor).map_err(|_| unsupported)?;
        let Some(Control::Shape(shape)) = host.controls.get(shape_control) else { return Err(unsupported) };
        let text_box = shape.drawing().and_then(|drawing| drawing.text_box.as_ref()).ok_or(unsupported)?;
        let mut notes = text_box.paragraphs.iter().enumerate().flat_map(|(paragraph, item)| {
            item.controls.iter().enumerate().filter_map(move |(control, object)| match object {
                Control::Footnote(note) => Some((paragraph, item, control, note)),
                _ => None,
            })
        });
        let (Some((paragraph, item, control, note)), None) = (notes.next(), notes.next()) else {
            return Err(unsupported);
        };
        let (source, styles) = self.plain_note_paragraphs(item, control, note)?;
        Ok(TextBoxNoteSource {
            owner: crate::BodyObjectAddress { anchor, control: shape_control },
            paragraph,
            control,
            number: note.number,
            source,
            styles,
            labels: note_labels(core, anchor.section, note).ok_or(unsupported)?,
        })
    }

    /// Checks the footnote at `control` of `host` as a plain note of one to
    /// sixteen paragraphs: an automatic number first (in any note shape), no other controls,
    /// plain paragraph formats and the view's length limit. Returns the
    /// paragraph texts and each paragraph's format digest.
    fn plain_note_paragraphs<'a>(
        &'a self, host: &'a Paragraph, control: usize, note: &'a ::rhwp::model::footnote::Footnote,
    ) -> Result<(Vec<&'a str>, Vec<[u8; 32]>), BodyNoteError> {
        let unsupported = BodyNoteError::UnsupportedContent;
        let paragraphs = note.paragraphs.as_slice();
        if paragraphs.is_empty() || paragraphs.len() > MAX_FOOTNOTE_VIEW_PARAGRAPHS {
            return Err(unsupported);
        }
        let first = &paragraphs[0];
        let [Control::AutoNumber(marker)] = first.controls.as_slice() else { return Err(unsupported) };
        let model = self.core.document();
        let source: Vec<&str> = paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect();
        let max_text_units = FOOTNOTE_VIEW_MAX_UTF16 - (source.len() - 1) * 2;
        if model.header.encrypted || model.header.distribution || model.provenance.hwp3_lineage
            || has_unmapped_annotations(host) || host.ctrl_data_records.get(control).is_some_and(Option::is_some)
            || note.list_header_property != 0
            || marker.number_type != AutoNumberType::Footnote
            || first.control_text_positions() != [0] || !source[0].starts_with(' ')
            || paragraphs[1..].iter().any(|paragraph| !paragraph.controls.is_empty())
            || source.iter().flat_map(|text| text.encode_utf16()).take(max_text_units + 1).count() > max_text_units
        {
            return Err(unsupported);
        }
        let styles = paragraphs.iter().map(|paragraph| plain_style(paragraph, &model.doc_info))
            .collect::<Option<Vec<_>>>().ok_or(unsupported)?;
        Ok((source, styles))
    }

    /// Checks the footnote in `slot` of `page` as a plain note of one to
    /// sixteen paragraphs owned by a paragraph of a direct, unmerged,
    /// unprotected table cell and drawn whole on that page.
    fn page_cell_footnote_source(&self, page: u32, slot: usize) -> Result<CellNoteSource<'_>, BodyNoteError> {
        let unsupported = BodyNoteError::UnsupportedContent;
        let core = &self.core;
        let Some((section, paragraph, control, cell_index, cell_paragraph, cell_control, number, whole)) =
            core.page_cell_footnote_source_native(page, slot).map_err(|_| unsupported)?
        else {
            return Err(unsupported);
        };
        if !whole {
            return Err(unsupported);
        }
        let table_address = crate::TableAddress { anchor: BodyParagraph { section, paragraph }, control };
        let table = super::body_table(core, table_address).ok_or(unsupported)?;
        if table.common.locked {
            return Err(unsupported);
        }
        let listed = table.cells.get(cell_index).ok_or(unsupported)?;
        // A merged cell, named by its first row and column, holds footnotes as any cell (Hangul
        // 2024 puts them there, 12-17).
        let (index, cell) = super::caret_cell(table, listed.row, listed.col).map_err(|_| unsupported)?;
        if index != cell_index || cell.cell_protect() {
            return Err(unsupported);
        }
        let host = cell.paragraphs.get(cell_paragraph).ok_or(unsupported)?;
        let Some(Control::Footnote(note)) = host.controls.get(cell_control) else { return Err(unsupported) };
        if note.number != number {
            return Err(unsupported);
        }
        let (source, styles) = self.plain_note_paragraphs(host, cell_control, note)?;
        Ok(CellNoteSource {
            cell: crate::CellParagraph { table: table_address, row: listed.row, column: listed.col, paragraph: cell_paragraph },
            control: cell_control,
            number,
            source,
            styles,
            labels: note_labels(core, section, note).ok_or(unsupported)?,
        })
    }

    /// Checks the footnote in `slot` of `page` as a plain note of a cell of a table inside a
    /// table cell (patch `-zzzzq`), drawn whole on that page, and names its cell by rows and
    /// columns from the body table down.
    fn page_nested_cell_footnote_source(&self, page: u32, slot: usize) -> Result<NestedNoteSource<'_>, BodyNoteError> {
        let unsupported = BodyNoteError::UnsupportedContent;
        let core = &self.core;
        let Some((section, paragraph, path, control, number, whole)) =
            core.page_nested_cell_footnote_source_native(page, slot).map_err(|_| unsupported)?
        else {
            return Err(unsupported);
        };
        if !whole || path.len() < 2 {
            return Err(unsupported);
        }
        let anchor = BodyParagraph { section, paragraph };
        let mut host = body(core, anchor).map_err(|_| unsupported)?;
        let mut steps = Vec::with_capacity(path.len());
        for &(table_control, cell_index, cell_paragraph) in &path {
            let Some(Control::Table(table)) = host.controls.get(table_control) else { return Err(unsupported) };
            if table.common.locked {
                return Err(unsupported);
            }
            let cell = table.cells.get(cell_index).ok_or(unsupported)?;
            if cell.cell_protect() {
                return Err(unsupported);
            }
            steps.push(crate::CellPathStep { control: table_control, row: cell.row, column: cell.col, paragraph: cell_paragraph });
            host = cell.paragraphs.get(cell_paragraph).ok_or(unsupported)?;
        }
        let Some(Control::Footnote(note)) = host.controls.get(control) else { return Err(unsupported) };
        if note.number != number {
            return Err(unsupported);
        }
        let scalar = *host.control_text_positions().get(control).ok_or(unsupported)?;
        let byte = host.text.char_indices().nth(scalar).map_or(host.text.len(), |(byte, _)| byte);
        let (source, _) = self.plain_note_paragraphs(host, control, note)?;
        Ok(NestedNoteSource {
            address: crate::NestedCellAddress { anchor, path: steps },
            byte,
            control,
            number,
            source,
            labels: note_labels(core, section, note).ok_or(unsupported)?,
        })
    }

    fn exact_root_footnote_view<const N: usize>(
        &self, page: u32, address: BodyNoteAddress,
    ) -> Result<String, BodyNoteError> {
        let unsupported = BodyNoteError::UnsupportedContent;
        let (source, _, _) = self.exact_root_footnote_source::<N>(page, address, None)?;
        if sole_footnote_on_page(&self.core, page).ok() != Some(address) {
            return self.grouped_root_footnote_view(page, address, N..=N);
        }
        let labels = self.root_note_labels(address)?;
        let paint = self.core.build_page_render_tree(page).map_err(|_| unsupported)?;
        if !footnote_paint_matches_models(&paint.root, [(&source[..], &labels.area[..])], N == 4) {
            // A note that goes on to the next page is read only through the page proof.
            return self.grouped_root_footnote_view(page, address, N..=N);
        }
        Ok(source.join("\r\n"))
    }

    fn exact_root_footnote_source<const N: usize>(
        &self, page: u32, address: BodyNoteAddress, number: Option<u16>,
    ) -> Result<([&str; N], TextPosition, u16), BodyNoteError> {
        let (source, marker, number) = self.root_footnote_source(page, address, number, N..=N)?;
        Ok((source.try_into().map_err(|_| BodyNoteError::UnsupportedContent)?, marker, number))
    }

    /// Checks a root footnote and returns its paragraphs, marker position and
    /// stored number. `number` names the number the note must carry; `None`
    /// takes the note's own number. A missing body or note keeps its own error.
    fn root_footnote_source(
        &self, page: u32, address: BodyNoteAddress, number: Option<u16>, counts: std::ops::RangeInclusive<usize>,
    ) -> Result<(Vec<&str>, TextPosition, u16), BodyNoteError> {
        let unsupported = BodyNoteError::UnsupportedContent;
        if address.kind != BodyNoteKind::Footnote || address.paragraph != 0 {
            return Err(unsupported);
        }
        let host = body(&self.core, address.anchor)?;
        let Some(Control::Footnote(note)) = host.controls.get(address.control) else {
            return Err(BodyNoteError::NoteNotFound);
        };
        let paragraphs = note.paragraphs.as_slice();
        if !counts.contains(&paragraphs.len()) || paragraphs.is_empty() { return Err(unsupported); }
        let first = &paragraphs[0];
        let [Control::AutoNumber(marker)] = first.controls.as_slice() else { return Err(unsupported) };
        let model = self.core.document();
        let source: Vec<_> = paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect();
        let max_text_units = FOOTNOTE_VIEW_MAX_UTF16 - (source.len() - 1) * 2;
        if model.header.encrypted || model.header.distribution || model.provenance.hwp3_lineage
            || !supports_body_caret(host) || host.ctrl_data_records.get(address.control).is_some_and(Option::is_some)
            || note.list_header_property != 0 || number.is_some_and(|expected| note.number != expected)
            || marker.number_type != AutoNumberType::Footnote
            || first.control_text_positions() != [0] || !source[0].starts_with(' ')
            || paragraphs[1..].iter().any(|paragraph| !paragraph.controls.is_empty())
            || source.iter().flat_map(|text| text.encode_utf16()).take(max_text_units + 1).count() > max_text_units
            || paragraphs.iter().any(|paragraph| plain_style(paragraph, &model.doc_info).is_none())
        {
            return Err(unsupported);
        }
        let marker = self.body_note_return_position(address)?;
        if !self.caret_rect(marker).is_ok_and(|rect| rect.page_index == page) {
            return Err(unsupported);
        }
        Ok((source, marker, note.number))
    }

    /// The labels the root footnote at `address` shows in its section's note shape.
    fn root_note_labels(&self, address: BodyNoteAddress) -> Result<NoteLabels, BodyNoteError> {
        let host = body(&self.core, address.anchor)?;
        let Some(Control::Footnote(note)) = host.controls.get(address.control) else {
            return Err(BodyNoteError::NoteNotFound);
        };
        note_labels(&self.core, address.anchor.section, note).ok_or(BodyNoteError::UnsupportedContent)
    }

    pub(crate) fn body_note_view_text(&self, address: BodyNoteAddress) -> Result<&str, BodyNoteError> {
        let owner = body(&self.core, address.anchor)?;
        let notes = self.body_notes(address.anchor)?;
        let simple_note = |note| note_paragraph(&self.core, note).is_ok_and(|paragraph| {
            !has_unmapped_annotations(paragraph)
                && !paragraph.text.chars().any(char::is_control)
                && paragraph.controls.iter().all(|control| matches!(control, Control::AutoNumber(_)))
        });
        let supported = match notes.as_slice() {
            [only] => *only == address && simple_note(address),
            [first, second] => {
                let only_two_note_controls = owner.controls.iter()
                    .filter(|control| matches!(control, Control::Footnote(_) | Control::Endnote(_))).count() == 2;
                let text_length = owner.text.chars().count();
                let distinct_markers = note_marker_scalar(owner, first.control)
                    .zip(note_marker_scalar(owner, second.control))
                    .is_some_and(|(a, b)| a != b && a <= text_length && b <= text_length);
                (*first == address || *second == address)
                    && [first, second].into_iter().all(|note| note.kind == BodyNoteKind::Endnote
                        && note.paragraph == 0 && simple_note(*note))
                    && only_two_note_controls && distinct_markers
            }
            _ => false,
        };
        if !supported || !supports_body_caret(owner) {
            return Err(BodyNoteError::UnsupportedContent);
        }
        self.body_note_text(address)
    }

    pub(crate) fn body_note_return_position(&self, address: BodyNoteAddress) -> Result<TextPosition, BodyNoteError> {
        note_paragraph(&self.core, address)?;
        let owner = body(&self.core, address.anchor)?;
        let scalar = note_marker_scalar(owner, address.control).ok_or(BodyNoteError::UnsupportedContent)?;
        let byte = if scalar == owner.text.chars().count() {
            owner.text.len()
        } else {
            owner.text.char_indices().nth(scalar).ok_or(BodyNoteError::UnsupportedContent)?.0
        };
        Ok(TextPosition { paragraph: address.anchor, byte })
    }

    pub(crate) fn replace_body_note_text(
        &mut self,
        address: BodyNoteAddress,
        bytes: Range<usize>,
        replacement: &str,
    ) -> Result<AppliedBodyNoteEdit, BodyNoteError> {
        let paragraph = note_paragraph(&self.core, address)?;
        let (prefix, selected) = replacement_source(&paragraph.text, &bytes, replacement)
            .map_err(|error| match error {
                EditDocumentError::InvalidRange => BodyNoteError::InvalidRange,
                _ => BodyNoteError::UnsupportedContent,
            })?;
        let start = prefix.chars().count();
        let removed = selected.chars().count();
        let new_end = start + replacement.chars().count();
        if has_unmapped_annotations(paragraph)
            || paragraph.text.chars().any(char::is_control)
            || !paragraph.controls.iter().enumerate().all(|(index, control)| {
                matches!(control, Control::AutoNumber(_))
                    && note_marker_scalar(paragraph, index).is_some_and(|marker| marker < start)
            })
        {
            return Err(BodyNoteError::UnsupportedContent);
        }
        let result = AppliedBodyNoteEdit {
            changed: selected != replacement,
            caret_byte: bytes.start + replacement.len(),
            return_to: self.body_note_return_position(address)?,
        };
        if !result.changed {
            return Ok(result);
        }

        let section_index = address.anchor.section;
        let document = self.core.document();
        let section = &document.sections[section_index];
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(BodyNoteError::UnsupportedContent);
        }
        let before = take_note_paragraph(&mut expected, address).ok_or(BodyNoteError::NoteNotFound)?;
        let styles = character_shapes(&before).ok_or(BodyNoteError::UnsupportedContent)?;
        let markers = before.logical_control_positions();
        let mut expected_text = before.text.clone();
        expected_text.replace_range(bytes, replacement);
        let expected_section = section_model_digest(&expected);
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);

        self.atomic_edit(|core| {
            let BodyNoteAddress { anchor, control, paragraph, .. } = address;
            // Insert first so replacing all text retains the initial character style.
            if !replacement.is_empty() {
                core.insert_text_in_footnote_native(section_index, anchor.paragraph, control, paragraph, start, replacement)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            if removed != 0 {
                core.delete_text_in_footnote_native(section_index, anchor.paragraph, control, paragraph, new_end, removed)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            let updated = note_paragraph(core, address).map_err(|_| EditDocumentError::EditFailed)?;
            let after_styles = character_shapes(updated).ok_or(EditDocumentError::EditFailed)?;
            let active_style = styles.get(start.saturating_sub(1)).copied()
                .or_else(|| before.char_shapes.first().map(|shape| shape.char_shape_id)).unwrap_or(0);
            if updated.text != expected_text
                || after_styles.get(..start) != styles.get(..start)
                || after_styles.get(new_end..) != styles.get(start + removed..)
                || !after_styles[start..new_end].iter().all(|&style| style == active_style)
                || updated.logical_control_positions() != markers
                || !paragraph_properties_preserved(before, updated)
            {
                return Err(EditDocumentError::EditFailed);
            }
            let document = core.document();
            let mut section = copy_section_model(&document.sections[section_index]);
            if take_note_paragraph(&mut section, address).is_none()
                || section_model_digest(&section) != expected_section
                || other_section_state(document, section_index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => BodyNoteError::RecoveryFailed,
            _ => BodyNoteError::UpdateFailed,
        })?;
        Ok(result)
    }
}

const UNSUPPORTED: EditDocumentError = EditDocumentError::UnsupportedContent;
const FOOTNOTE_VIEW_MAX_UTF16: usize = 4096;
/// Most paragraphs a read-only root footnote view reads, as in text box stories.
const MAX_FOOTNOTE_VIEW_PARAGRAPHS: usize = 16;
/// Most footnotes one page may carry when a note is read among others.
const MAX_PAGE_FOOTNOTE_GROUP: usize = 16;

/// The number a footnote shows, as its section's 주석 모양 writes it (`1)`, `(가]`, `**`):
/// `marker` beside the body text, and `area` before its text in the footnote area. The
/// area draws the section shape's label, or for an unedited stored layout the note's own
/// automatic number as saved; both are accepted.
#[derive(Clone, Debug, PartialEq)]
struct NoteLabels {
    marker: String,
    area: [String; 2],
}

impl NoteLabels {
    /// The plain `N)` look of a note in a default shape.
    #[cfg(test)]
    fn plain(number: u16) -> Self {
        Self { marker: format!("{number})"), area: [format!("{number})"), format!("{number})")] }
    }
}

fn note_labels(core: &DocumentCore, section: usize, note: &::rhwp::model::footnote::Footnote) -> Option<NoteLabels> {
    use ::rhwp::model::footnote::{format_note_number, note_marker_text};
    let shape = &core.document().sections.get(section)?.section_def.footnote_shape;
    let marker = note_marker_text(
        note.number, note.number_shape, note.user_char, note.before_decoration_letter, note.after_decoration_letter,
    );
    let from_shape = shape.area_number_label(note.number);
    let stored = match note.paragraphs.first().and_then(|first| first.controls.first()) {
        Some(Control::AutoNumber(auto)) if auto.number_type == AutoNumberType::Footnote => {
            let mut label: String = Some(auto.prefix_char).filter(|ch| *ch != '\0').into_iter().collect();
            label.push_str(&format_note_number(note.number, u32::from(auto.format), auto.user_symbol));
            label.extend(Some(auto.suffix_char).filter(|ch| *ch != '\0'));
            label
        }
        _ => from_shape.clone(),
    };
    Some(NoteLabels { marker, area: [from_shape, stored] })
}

/// A plain footnote of a direct table cell drawn whole on a page.
struct CellNoteSource<'a> {
    cell: crate::CellParagraph,
    control: usize,
    number: u16,
    source: Vec<&'a str>,
    styles: Vec<[u8; 32]>,
    labels: NoteLabels,
}

/// A plain footnote that is the only footnote of a body text box.
struct TextBoxNoteSource<'a> {
    owner: crate::BodyObjectAddress,
    paragraph: usize,
    control: usize,
    number: u16,
    source: Vec<&'a str>,
    styles: Vec<[u8; 32]>,
    labels: NoteLabels,
}

/// One footnote drawn on a page, checked for a read-only view.
enum PageFootnote<'a> {
    /// A root footnote; `continued` when its marker is on the previous page
    /// and this page draws the rest of it.
    Body { owner: BodyNoteAddress, marker: TextPosition, source: Vec<&'a str>, number: u16, continued: bool, labels: NoteLabels },
    Cell(CellNoteSource<'a>),
    /// A footnote of a cell of a table inside a table cell (12-18, patch `-zzzzq`).
    Nested(NestedNoteSource<'a>),
    TextBox(TextBoxNoteSource<'a>),
}

/// A plain footnote of a cell of a table inside a table cell drawn whole on a page.
struct NestedNoteSource<'a> {
    address: crate::NestedCellAddress,
    /// The mark's byte in the cell paragraph.
    byte: usize,
    control: usize,
    number: u16,
    source: Vec<&'a str>,
    labels: NoteLabels,
}

impl PageFootnote<'_> {
    fn labels(&self) -> &NoteLabels {
        match self {
            Self::Body { labels, .. } => labels,
            Self::Cell(cell) => &cell.labels,
            Self::Nested(note) => &note.labels,
            Self::TextBox(note) => &note.labels,
        }
    }

    fn number(&self) -> u16 {
        match self {
            Self::Body { number, .. } => *number,
            Self::Cell(cell) => cell.number,
            Self::Nested(note) => note.number,
            Self::TextBox(note) => note.number,
        }
    }

    fn source(&self) -> &[&str] {
        match self {
            Self::Body { source, .. } => source,
            Self::Cell(cell) => &cell.source,
            Self::Nested(note) => &note.source,
            Self::TextBox(note) => &note.source,
        }
    }
}

/// A checked footnote and the span of it a page draws, as (paragraph,
/// character) points; the end of the note is (paragraph count, 0).
struct DrawnNote<'a> {
    note: PageFootnote<'a>,
    start: (usize, usize),
    end: (usize, usize),
}

/// The (paragraph, character) point where the first drawn run of the note in
/// page slot `ordinal` begins.
fn first_drawn_footnote_point(root: &::rhwp::renderer::render_tree::RenderNode, ordinal: usize) -> Option<(usize, usize)> {
    use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

    fn find(node: &RenderNode, ordinal: usize) -> Option<(usize, usize)> {
        if !node.visible || node.editor_only {
            return None;
        }
        if let RenderNodeType::TextRun(run) = &node.node_type {
            if run.section_index == Some(ordinal) && !run.display_or_text().is_empty() {
                let paragraph = FIRST_FOOTNOTE_PARAGRAPH.checked_sub(run.para_index?)?;
                return Some((paragraph, run.char_start?));
            }
        }
        node.children.iter().find_map(|child| find(child, ordinal))
    }

    let mut areas = root.children.iter().filter(|node| matches!(node.node_type, RenderNodeType::FootnoteArea));
    let area = areas.next()?;
    if areas.next().is_some() {
        return None;
    }
    find(area, ordinal)
}

fn distinct<T: PartialEq>(keys: &[T]) -> bool {
    keys.iter().enumerate().all(|(index, key)| !keys[..index].contains(key))
}
// The pinned renderer uses this base for the first paragraph of each footnote.
const FIRST_FOOTNOTE_PARAGRAPH: usize = usize::MAX - 2000;

fn rendered_root_footnote_paragraphs(core: &DocumentCore, page: u32, section: usize) -> Option<[String; 2]> {
    use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};


    fn collect(node: &RenderNode, section: usize, text: &mut [String; 2]) {
        if !node.visible || node.editor_only {
            return;
        }
        if let RenderNodeType::TextRun(run) = &node.node_type {
            let paragraph = run.para_index.and_then(|id| FIRST_FOOTNOTE_PARAGRAPH.checked_sub(id));
            if run.section_index == Some(section) && run.char_start.is_some()
                && [node.bbox.x, node.bbox.y, node.bbox.width, node.bbox.height].iter().all(|value| value.is_finite())
                && node.bbox.width > 0.0 && node.bbox.height > 0.0
            {
                if let Some(fragment) = paragraph.and_then(|index| text.get_mut(index)) {
                    fragment.push_str(run.display_or_text());
                }
            }
        }
        for child in &node.children {
            collect(child, section, text);
        }
    }

    let tree = core.build_page_render_tree(page).ok()?;
    let mut areas = tree.root.children.iter().filter(|node| matches!(node.node_type, RenderNodeType::FootnoteArea));
    let area = areas.next()?;
    if areas.next().is_some() {
        return None;
    }
    let mut text = [String::new(), String::new()];
    collect(area, section, &mut text);
    text.iter().all(|paragraph| !paragraph.is_empty()).then_some(text)
}

#[cfg(test)]
fn root_footnote_paint_matches_model<const N: usize>(
    root: &::rhwp::renderer::render_tree::RenderNode, source: [&str; N], number: &str,
) -> bool {
    footnote_paint_matches_models(root, [(&source[..], &[number.to_owned()][..])], N == 4)
}

/// The pair numbered `1)` and `2)`, as the existing paint tests build it.
#[cfg(test)]
fn paired_footnote_paint_matches_model(
    root: &::rhwp::renderer::render_tree::RenderNode, owners: [BodyNoteAddress; 2], source: [[&str; 2]; 2],
) -> bool {
    let [one, two] = source;
    let [first, second] = [NoteLabels::plain(1), NoteLabels::plain(2)];
    root_body_note_markers_match_numbers(root, &owners, &[1, 2], &[first.marker.clone(), second.marker.clone()])
        && footnote_paint_matches_models(root, [(&one[..], &first.area[..]), (&two[..], &second.area[..])], true)
}

/// Each body marker of `owners` is painted once on the page with its own number
/// and its own label (`texts`, as the note's shape writes it).
fn root_body_note_markers_match_numbers(
    root: &::rhwp::renderer::render_tree::RenderNode, owners: &[BodyNoteAddress], numbers: &[u16], texts: &[String],
) -> bool {
    use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

    fn collect(
        node: &RenderNode, owners: &[BodyNoteAddress], numbers: &[u16], texts: &[String], seen: &mut [bool],
        page: (f64, f64),
    ) -> Option<()> {
        if !node.visible || node.editor_only {
            return Some(());
        }
        match &node.node_type {
            RenderNodeType::FootnoteMarker(marker) => {
                let slot = owners.iter().position(|owner| {
                    (marker.section_index, marker.para_index, marker.control_index)
                        == (owner.anchor.section, owner.anchor.paragraph, owner.control)
                })?;
                if seen[slot] || marker.number != numbers[slot] || marker.text != texts[slot]
                    || !on_footnote_page(node, page)
                {
                    return None;
                }
                seen[slot] = true;
            }
            RenderNodeType::Body { .. } | RenderNodeType::Column(_) | RenderNodeType::TextLine(_) => {
                for child in &node.children {
                    collect(child, owners, numbers, texts, seen, page)?;
                }
            }
            _ => {}
        }
        Some(())
    }

    if owners.len() != numbers.len() || owners.len() != texts.len() {
        return false;
    }
    let Some(page) = footnote_page_size(root) else { return false };
    let mut body = root.children.iter().filter(|node| matches!(node.node_type, RenderNodeType::Body { .. }));
    let Some(body_node) = body.next() else { return false };
    if body.next().is_some() {
        return false;
    }
    let mut seen = vec![false; owners.len()];
    collect(body_node, owners, numbers, texts, &mut seen, page).is_some() && seen.iter().all(|&marked| marked)
}

const FOOTNOTE_PAINT_EPSILON: f64 = 1e-6;

fn footnote_page_size(root: &::rhwp::renderer::render_tree::RenderNode) -> Option<(f64, f64)> {
    use ::rhwp::renderer::render_tree::RenderNodeType;
    let RenderNodeType::Page(page) = &root.node_type else { return None };
    // Callers build the tree for the page they check, so any page index is valid.
    (page.width.is_finite() && page.height.is_finite()
        && page.width > 0.0 && page.height > 0.0).then_some((page.width, page.height))
}

fn on_footnote_page(node: &::rhwp::renderer::render_tree::RenderNode, (width, height): (f64, f64)) -> bool {
    let b = node.bbox;
    [b.x, b.y, b.width, b.height].iter().all(|value| value.is_finite())
        && b.width > 0.0 && b.height > 0.0
        && b.x >= -FOOTNOTE_PAINT_EPSILON && b.y >= -FOOTNOTE_PAINT_EPSILON
        && b.x + b.width <= width + FOOTNOTE_PAINT_EPSILON && b.y + b.height <= height + FOOTNOTE_PAINT_EPSILON
}

fn footnote_paint_matches_models<const NOTES: usize>(
    root: &::rhwp::renderer::render_tree::RenderNode,
    models: [(&[&str], &[String]); NOTES], require_order: bool,
) -> bool {
    footnote_paint_matches_model_list(root, &models, require_order)
}

/// Each note of `models` is painted whole in the one footnote area, with its
/// number, and with `require_order` in page order without overlap.
fn footnote_paint_matches_model_list(
    root: &::rhwp::renderer::render_tree::RenderNode,
    models: &[(&[&str], &[String])], require_order: bool,
) -> bool {
    let from_start: Vec<(&[&str], &[String], (usize, usize))> =
        models.iter().map(|(source, number)| (*source, *number, (0, 0))).collect();
    footnote_paint_spans(root, &from_start, require_order)
        .is_some_and(|ends| ends.iter().zip(models).all(|(end, (source, _))| *end == (source.len(), 0)))
}

/// Matches the one footnote area against `models`, each note drawn from its
/// given (paragraph, character) start: (0, 0) for a note that begins on the
/// page, which must then show its number first. Runs must repeat the model
/// text without gaps, and with `require_order` the notes follow in page order
/// without overlap. Returns how far each note is drawn: (paragraph count, 0)
/// for a note drawn to its end. A note that draws nothing is refused.
fn footnote_paint_spans(
    root: &::rhwp::renderer::render_tree::RenderNode,
    models: &[(&[&str], &[String], (usize, usize))], require_order: bool,
) -> Option<Vec<(usize, usize)>> {
    use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

    struct Coverage {
        offsets: Vec<usize>,
        numbered: bool,
        next_paragraph: usize,
        vertical_bounds: Option<(f64, f64)>,
    }

    fn match_runs(
        node: &RenderNode, models: &[(&[&str], &[String], (usize, usize))], coverage: &mut [Coverage],
        page: Option<(f64, f64)>, next_note: &mut usize,
    ) -> Option<()> {
        if !node.visible || node.editor_only {
            return Some(());
        }
        if let RenderNodeType::TextRun(run) = &node.node_type {
            if !run.display_or_text().is_empty() {
                // Here section_index is the ordinal in PageContent.footnotes.
                let note = run.section_index?;
                let (source, number, _) = models.get(note)?;
                let coverage = coverage.get_mut(note)?;
                let index = FIRST_FOOTNOTE_PARAGRAPH.checked_sub(run.para_index?)?;
                let paragraph = source.get(index)?;
                let offset = coverage.offsets.get_mut(index)?;
                if run.char_start != Some(*offset) || run.cell_context.is_some() || run.is_vertical
                    || run.rotation != 0.0 || run.char_overlap.is_some() || run.text.is_empty()
                    || ![node.bbox.x, node.bbox.y, node.bbox.width, node.bbox.height].iter().all(|value| value.is_finite())
                    || node.bbox.width <= 0.0 || node.bbox.height <= 0.0
                {
                    return None;
                }
                if let Some(page) = page {
                    if note != *next_note || index != coverage.next_paragraph || !on_footnote_page(node, page) {
                        return None;
                    }
                    let top = node.bbox.y;
                    let bottom = top + node.bbox.height;
                    coverage.vertical_bounds = Some(coverage.vertical_bounds.map_or(
                        (top, bottom), |(old_top, old_bottom)| (old_top.min(top), old_bottom.max(bottom)),
                    ));
                }
                let count = run.text.chars().count();
                if !paragraph.chars().skip(*offset).take(count).eq(run.text.chars()) {
                    return None;
                }
                if index == 0 && *offset == 0 {
                    if coverage.numbered || run.text != " " || !run.display_text.as_deref().is_some_and(|shown| number.iter().any(|label| label == shown)) {
                        return None;
                    }
                    coverage.numbered = true;
                } else if run.display_or_text() != run.text {
                    return None;
                }
                *offset += count;
                if page.is_some() && *offset == paragraph.chars().count() {
                    coverage.next_paragraph += 1;
                    if coverage.next_paragraph == source.len() {
                        *next_note += 1;
                    }
                }
            }
        }
        for child in &node.children {
            match_runs(child, models, coverage, page, next_note)?;
        }
        Some(())
    }

    let mut areas = root.children.iter().filter(|node| matches!(node.node_type, RenderNodeType::FootnoteArea));
    let area = areas.next()?;
    if areas.next().is_some() {
        return None;
    }
    let page = if require_order { Some(footnote_page_size(root)?) } else { None };
    let mut coverage = Vec::with_capacity(models.len());
    for (source, _, (start_paragraph, start_offset)) in models {
        let lengths: Vec<usize> = source.iter().map(|text| text.chars().count()).collect();
        if *start_paragraph >= source.len() || *start_offset >= lengths[*start_paragraph] {
            return None;
        }
        // Paragraphs before the start were drawn on an earlier page.
        let mut offsets = lengths[..*start_paragraph].to_vec();
        offsets.push(*start_offset);
        offsets.resize(source.len(), 0);
        coverage.push(Coverage { offsets, numbered: false, next_paragraph: *start_paragraph, vertical_bounds: None });
    }
    let mut next_note = 0;
    match_runs(area, models, &mut coverage, page, &mut next_note)?;
    let mut ends = Vec::with_capacity(models.len());
    for (covered, (source, _, start)) in coverage.iter().zip(models) {
        let end = source.iter().enumerate()
            .find(|(index, text)| covered.offsets[*index] < text.chars().count())
            .map_or((source.len(), 0), |(index, _)| (index, covered.offsets[index]));
        if (*start == (0, 0) && !covered.numbered) || end == *start {
            return None;
        }
        ends.push(end);
    }
    let ordered = coverage.windows(2).all(|pair| {
        pair[0].vertical_bounds.zip(pair[1].vertical_bounds)
            .is_some_and(|((_, bottom), (top, _))| bottom <= top + FOOTNOTE_PAINT_EPSILON)
    });
    ordered.then_some(ends)
}

fn direct_footnote_on_page(core: &DocumentCore, page: u32) -> Result<BodyNoteAddress, EditDocumentError> {
    if page != 0 || core.page_count() != 1 || core.get_page_footnote_info_native(page, 1).is_ok() {
        return Err(UNSUPPORTED);
    }
    page_root_footnote_owner(core, page, 0)
}

/// The only root footnote rendered on `page`, on any page of the document.
/// Read-only footnote views use this; editing paths keep the one-page rule.
fn sole_footnote_on_page(core: &DocumentCore, page: u32) -> Result<BodyNoteAddress, EditDocumentError> {
    if core.get_page_footnote_info_native(page, 1).is_ok() {
        return Err(UNSUPPORTED);
    }
    page_root_footnote_owner(core, page, 0)
}

fn page_root_footnote_owner(core: &DocumentCore, page: u32, slot: usize) -> Result<BodyNoteAddress, EditDocumentError> {
    let raw = core.get_page_footnote_info_native(page, slot).map_err(|_| UNSUPPORTED)?;
    let owner: serde_json::Value = serde_json::from_str(&raw).map_err(|_| UNSUPPORTED)?;
    if owner["sourceType"].as_str() != Some("body") { return Err(UNSUPPORTED); }
    let index = |field: &str| owner[field].as_u64()
        .and_then(|value| usize::try_from(value).ok()).ok_or(UNSUPPORTED);
    Ok(BodyNoteAddress {
        anchor: BodyParagraph { section: index("sectionIdx")?, paragraph: index("paraIdx")? },
        control: index("controlIdx")?,
        paragraph: 0,
        kind: BodyNoteKind::Footnote,
    })
}

fn footnote_alignment_layout(
    document: &EngineDocument, address: BodyNoteAddress,
) -> Result<(crate::Page, Vec<crate::PageTextRun>), EditDocumentError> {
    use ::rhwp::renderer::render_tree::RenderNodeType;
    let core = &document.core;
    if direct_footnote_on_page(core, 0)? != address { return Err(UNSUPPORTED); }
    let tree = core.build_page_render_tree(0).map_err(|_| UNSUPPORTED)?;
    let mut areas = tree.root.children.iter().filter(|node| matches!(node.node_type, RenderNodeType::FootnoteArea));
    let area = areas.next().ok_or(UNSUPPORTED)?;
    if areas.next().is_some() { return Err(UNSUPPORTED); }
    let mut lines = area.children.iter().filter(|node| matches!(node.node_type, RenderNodeType::TextLine(_)));
    let line = lines.next().ok_or(UNSUPPORTED)?;
    if lines.next().is_some() { return Err(UNSUPPORTED); }
    let [mut page]: [crate::Page; 1] = document.layout(crate::PageRange(0..1))
        .map_err(|_| UNSUPPORTED)?.pages.try_into().map_err(|_| UNSUPPORTED)?;
    let mut runs = Vec::new();
    page.text.retain(|run| {
        let in_note = run.bounds.y >= line.bbox.y - 0.05
            && run.bounds.y < line.bbox.y + line.bbox.height;
        if in_note { runs.push(run.clone()); }
        !in_note
    });
    if runs.is_empty() || runs.len() != line.children.iter()
        .filter(|node| matches!(node.node_type, RenderNodeType::TextRun(_))).count()
    {
        return Err(UNSUPPORTED);
    }
    Ok((page, runs))
}

fn body(core: &DocumentCore, anchor: BodyParagraph) -> Result<&Paragraph, BodyNoteError> {
    core.document().sections.get(anchor.section)
        .and_then(|section| section.paragraphs.get(anchor.paragraph))
        .ok_or(BodyNoteError::BodyNotFound)
}

fn note_marker_scalar(owner: &Paragraph, control: usize) -> Option<usize> {
    let preceding = owner.controls.get(..control)?.iter().filter(|value| value.is_logical_inline()).count();
    owner.logical_control_positions().get(control)?.checked_sub(preceding)
}

pub(super) fn supports_body_caret(paragraph: &Paragraph) -> bool {
    super::memos::only_memo_ranges(paragraph) && paragraph.controls.iter().all(|control| {
        matches!(control, Control::SectionDef(_) | Control::ColumnDef(_) | Control::Bookmark(_) | Control::Footnote(_) | Control::Endnote(_)) || super::memos::is_memo_control(control)
    })
}

pub(super) fn body_caret_offset(paragraph: &Paragraph, scalar: usize) -> usize {
    let mut logical = scalar;
    for (control, position) in paragraph.controls.iter().zip(paragraph.logical_control_positions()) {
        if matches!(control, Control::Footnote(_) | Control::Endnote(_)) && position < logical {
            logical += 1;
        }
    }
    // A 글자 겹치기 takes one caret position of the core's; the caret at its text position is
    // drawn after it, where typed text goes.
    logical + super::char_overlap::overlaps_through(paragraph, scalar)
}

fn note_paragraph(core: &DocumentCore, address: BodyNoteAddress) -> Result<&Paragraph, BodyNoteError> {
    let owner = body(core, address.anchor)?;
    let paragraphs = match (owner.controls.get(address.control), address.kind) {
        (Some(Control::Footnote(note)), BodyNoteKind::Footnote) => &note.paragraphs,
        (Some(Control::Endnote(note)), BodyNoteKind::Endnote) => &note.paragraphs,
        _ => return Err(BodyNoteError::NoteNotFound),
    };
    paragraphs.get(address.paragraph).ok_or(BodyNoteError::NoteNotFound)
}

fn take_note_paragraph(section: &mut Section, address: BodyNoteAddress) -> Option<Paragraph> {
    let owner = section.paragraphs.get_mut(address.anchor.paragraph)?;
    let paragraphs = match (owner.controls.get_mut(address.control)?, address.kind) {
        (Control::Footnote(note), BodyNoteKind::Footnote) => &mut note.paragraphs,
        (Control::Endnote(note), BodyNoteKind::Endnote) => &mut note.paragraphs,
        _ => return None,
    };
    paragraphs.get_mut(address.paragraph).map(std::mem::take)
}

#[cfg(test)]
#[path = "two_paragraph_footnote_view_test.rs"]
mod two_paragraph_footnote_view_test;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, NewDocument};

    #[test]
    fn g039_direct_footnote_style_alignment_hwp() {
        exercise_direct_footnote_style_alignment(DocumentFormat::Hwp);
    }

    #[test]
    fn g039_direct_footnote_style_alignment_hwpx() {
        exercise_direct_footnote_style_alignment(DocumentFormat::Hwpx);
    }

    #[test]
    #[ignore = "requires an isolated fixture directory"]
    fn g039_export_direct_footnote_style_fixtures() {
        use std::io::Write;
        let directory = std::path::PathBuf::from(std::env::var_os("JUEONY_G039_SYNTHETIC_FIXTURES").unwrap());
        let (seed, _, _, _, _, _) = direct_footnote_style_fixture();
        for (format, name) in [(DocumentFormat::Hwp, "footnote.hwp"), (DocumentFormat::Hwpx, "footnote.hwpx")] {
            std::fs::File::create_new(directory.join(name)).unwrap()
                .write_all(&seed.encode(format).unwrap()).unwrap();
        }
    }

    fn direct_footnote_style_fixture() -> (crate::Document, BodyNoteAddress, TextPosition, u8, u8, (u16, u16)) {
        direct_note_style_fixture(BodyNoteKind::Footnote, "합성 각주", "G039 직속 각주")
    }

    fn direct_note_style_fixture(kind: BodyNoteKind, text: &str, name: &str)
        -> (crate::Document, BodyNoteAddress, TextPosition, u8, u8, (u16, u16))
    {
        use ::rhwp::model::paragraph::{CharShapeRef, LineSeg};

        let mut seed = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        seed.inner.core.insert_text_native(0, 0, 0, "앞😀본문").unwrap();
        let marker = TextPosition { paragraph: anchor, byte: "앞😀".len() };
        let note = seed.add_body_note(marker, kind).unwrap();
        seed.inner.core.insert_text_in_footnote_native(0, 0, note.control, 0, 2, text).unwrap();
        let original_style = note_paragraph(&seed.inner.core, note).unwrap().style_id;
        let style = seed.create_paragraph_style(original_style, name).unwrap();
        let other = seed.create_paragraph_style(style, "G039 인접 스타일").unwrap();
        let (shape, inherited_char) = seed.paragraph_style_shape_ids(style).unwrap();
        let model = seed.inner.core.document_mut();
        let direct = model.doc_info.char_shapes.iter().enumerate()
            .find(|(index, _)| *index != usize::from(inherited_char)).unwrap().0 as u32;
        let section = &mut model.sections[0];
        let mut target = take_note_paragraph(section, note).unwrap();
        target.style_id = style;
        target.para_shape_id = shape;
        target.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: direct }];
        target.line_segs = vec![LineSeg {
            line_height: 1000, text_height: 1000, baseline_distance: 850,
            line_spacing: 600, segment_width: 42520, tag: 393216, ..LineSeg::default()
        }];
        match &mut section.paragraphs[0].controls[note.control] {
            Control::Footnote(owner) => owner.paragraphs[0] = target,
            Control::Endnote(owner) => owner.paragraphs[0] = target,
            _ => unreachable!(),
        }
        section.raw_stream = None;
        let seed = open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        (seed, note, marker, style, other, (shape, inherited_char))
    }

    #[test]
    fn g038_direct_footnote_style_order_hwp() {
        exercise_g038_footnote_order(DocumentFormat::Hwp);
    }

    #[test]
    fn g038_direct_footnote_style_order_hwpx() {
        exercise_g038_footnote_order(DocumentFormat::Hwpx);
    }

    #[test]
    #[ignore = "requires an isolated G038 fixture directory"]
    fn g038_export_footnote_order_fixtures() {
        use std::io::Write;
        let directory = std::path::PathBuf::from(std::env::var_os("JUEONY_G038_SYNTHETIC_FIXTURES").unwrap());
        let (seed, _, _, _, _, _) = g038_footnote_order_fixture();
        for (format, name) in [(DocumentFormat::Hwp, "footnote-order.hwp"), (DocumentFormat::Hwpx, "footnote-order.hwpx")] {
            std::fs::File::create_new(directory.join(name)).unwrap().write_all(&seed.encode(format).unwrap()).unwrap();
        }
    }

    fn g038_footnote_order_fixture() -> (crate::Document, BodyNoteAddress, TextPosition, u8, u8, (u16, u16)) {
        let (mut seed, note, marker, style, other, shapes) = direct_footnote_style_fixture();
        assert_eq!(other, style + 1);
        seed.set_next_paragraph_style(style, other).unwrap();
        seed.set_next_paragraph_style(other, style).unwrap();
        // The inline footnote marker occupies one native logical position.
        seed.inner.core.split_paragraph_native(0, 0, 5, None).unwrap();
        seed.inner.core.insert_text_native(0, 1, 0, "독립 본문").unwrap();
        let section = &mut seed.inner.core.document_mut().sections[0];
        section.paragraphs[note.anchor.paragraph].style_id = other;
        section.paragraphs[1].style_id = other;
        section.raw_stream = None;
        section.raw_provenance = None;
        let seed = open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        (seed, note, marker, style, other, shapes)
    }

    fn exercise_g038_footnote_order(format: DocumentFormat) {
        use ::rhwp::model::raw_provenance::record_digest;
        let (seed, note, marker, style, other, shapes) = g038_footnote_order_fixture();
        let mut doc = open_document(&seed.encode(format).unwrap()).unwrap();
        let independent = BodyParagraph { section: 0, paragraph: 1 };
        assert_eq!(doc.body_paragraph_style(independent), Ok(other));
        let before = doc.encode(format).unwrap();
        let layout = doc.inner.layout(crate::PageRange(0..1)).unwrap();
        let mut body = doc.inner.core.document().sections[0].paragraphs[note.anchor.paragraph].clone();
        body.style_id = style;
        let Control::Footnote(owner) = &mut body.controls[note.control] else { unreachable!() };
        owner.paragraphs[0].style_id = other;
        for (from, to) in [(style, other), (other, style)] {
            let undo = doc.checkpoint().unwrap();
            assert_eq!(doc.move_paragraph_style(from, to), Ok(true), "{format:?}: {from}->{to}");
            let bytes = doc.encode(format).unwrap();
            let saved = open_document(&bytes).unwrap();
            let list = saved.paragraph_style_declarations();
            assert!(list.contains(&(other, "G039 직속 각주".to_owned())));
            assert!(list.contains(&(style, "G039 인접 스타일".to_owned())));
            assert_eq!(saved.next_paragraph_style(other), Ok(Some(style)));
            assert_eq!(saved.next_paragraph_style(style), Ok(Some(other)));
            assert_eq!(saved.body_paragraph_style(independent), Ok(style));
            assert_eq!(saved.paragraph_text(independent), Ok("독립 본문"));
            assert_eq!(saved.paragraph_style_shape_ids(other).unwrap(), shapes);
            assert_eq!(saved.inner.checked_style_order_footnote(), Ok((note, marker, other)));
            assert_eq!(saved.inner.layout(crate::PageRange(0..1)).unwrap(), layout);
            assert_eq!(record_digest(&saved.inner.core.document().sections[0].paragraphs[note.anchor.paragraph]),
                record_digest(&body));
            let redo = doc.checkpoint().unwrap();
            doc.restore_checkpoint(&undo).unwrap();
            assert_eq!(doc.encode(format).unwrap(), before);
            doc.restore_checkpoint(&redo).unwrap();
            assert_eq!(doc.encode(format).unwrap(), bytes);
            doc.restore_checkpoint(&undo).unwrap();
        }
    }

    #[test]
    fn g038_direct_endnote_style_order_hwp() {
        exercise_g038_endnote_order(DocumentFormat::Hwp);
    }

    #[test]
    fn g038_direct_endnote_style_order_hwpx() {
        exercise_g038_endnote_order(DocumentFormat::Hwpx);
    }

    #[test]
    #[ignore = "requires an isolated G038 fixture directory"]
    fn g038_export_endnote_order_fixtures() {
        use std::io::Write;
        let directory = std::path::PathBuf::from(std::env::var_os("JUEONY_G038_SYNTHETIC_FIXTURES").unwrap());
        let (seed, note, marker, style, _, _) = g038_two_page_endnote_fixture();
        let outputs = [(DocumentFormat::Hwp, "endnote-order.hwp"), (DocumentFormat::Hwpx, "endnote-order.hwpx")]
            .map(|(format, name)| {
                let bytes = seed.encode(format).unwrap();
                let readback = open_document(&bytes).unwrap();
                assert_g038_second_page_endnote(&readback, note, marker, style);
                (name, bytes)
            });
        for (name, bytes) in outputs {
            std::fs::File::create_new(directory.join(name)).unwrap().write_all(&bytes).unwrap();
        }
    }

    fn g038_two_page_endnote_fixture() -> (crate::Document, BodyNoteAddress, TextPosition, u8, u8, (u16, u16)) {
        let (mut seed, note, marker, style, other, shapes) =
            direct_note_style_fixture(BodyNoteKind::Endnote, "합성 미주", "G038 직속 미주");
        assert_eq!(other, style + 1);
        seed.set_next_paragraph_style(style, other).unwrap();
        seed.set_next_paragraph_style(other, style).unwrap();
        // The inline endnote occupies one native position in addition to the four scalars.
        seed.inner.core.split_paragraph_native(0, 0, 5, None).unwrap();
        seed.inner.core.insert_text_native(0, 1, 0, "독립 본문").unwrap();
        seed.inner.core.mark_page_break_at_paragraph_start_native(0, 1).unwrap();
        let section = &mut seed.inner.core.document_mut().sections[0];
        section.paragraphs[0].style_id = other;
        section.paragraphs[1].style_id = other;
        section.raw_stream = None;
        section.raw_provenance = None;
        let seed = open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        (seed, note, marker, style, other, shapes)
    }

    fn assert_g038_second_page_endnote(doc: &crate::Document, note: BodyNoteAddress, marker: TextPosition, style: u8) -> u64 {
        let (owner, recorded_marker, prior_style, page, virtual_index) =
            doc.inner.checked_style_order_endnote().expect("renderer must report the direct body endnote's page");
        assert_eq!((owner, recorded_marker, prior_style, page), (note, marker, style, 1));
        let layout = doc.inner.layout(crate::PageRange(0..2)).unwrap();
        assert_eq!(layout.total_pages, 2);
        let text = |index: usize| layout.pages[index].text.iter().map(|run| run.text.as_str()).collect::<String>();
        assert!(!text(0).contains("합성 미주"));
        assert!(text(1).contains("합성 미주"));
        virtual_index
    }

    fn exercise_g038_endnote_order(format: DocumentFormat) {
        use ::rhwp::model::raw_provenance::record_digest;
        let (seed, note, marker, style, other, shapes) = g038_two_page_endnote_fixture();
        let mut doc = open_document(&seed.encode(format).unwrap()).unwrap();
        let before = doc.encode(format).unwrap();
        let virtual_index = assert_g038_second_page_endnote(&doc, note, marker, style);
        let independent = BodyParagraph { section: 0, paragraph: 1 };
        assert_eq!(doc.body_paragraph_style(independent), Ok(other));
        let pages = 0..2;
        let layout = doc.inner.layout(crate::PageRange(pages.clone())).unwrap();
        let mut body = doc.inner.core.document().sections[0].paragraphs[0].clone();
        body.style_id = style;
        let Control::Endnote(endnote) = &mut body.controls[note.control] else { unreachable!() };
        endnote.paragraphs[0].style_id = other;
        for (from, to) in [(style, other), (other, style)] {
            let undo = doc.checkpoint().unwrap();
            assert_eq!(doc.move_paragraph_style(from, to), Ok(true), "{format:?}: {from}->{to}");
            let bytes = doc.encode(format).unwrap();
            let saved = open_document(&bytes).unwrap();
            assert_eq!(assert_g038_second_page_endnote(&saved, note, marker, other), virtual_index);
            assert_eq!(saved.body_paragraph_style(independent), Ok(style));
            assert_eq!(saved.paragraph_text(independent), Ok("독립 본문"));
            assert!(saved.paragraph_style_declarations().contains(&(other, "G038 직속 미주".to_owned())));
            assert_eq!(saved.next_paragraph_style(other), Ok(Some(style)));
            assert_eq!(saved.next_paragraph_style(style), Ok(Some(other)));
            assert_eq!(saved.paragraph_style_shape_ids(other).unwrap(), shapes);
            assert_eq!(saved.inner.layout(crate::PageRange(pages.clone())).unwrap(), layout);
            assert_eq!(record_digest(&saved.inner.core.document().sections[0].paragraphs[0]), record_digest(&body));
            let redo = doc.checkpoint().unwrap();
            doc.restore_checkpoint(&undo).unwrap();
            assert_eq!(doc.encode(format).unwrap(), before);
            doc.restore_checkpoint(&redo).unwrap();
            assert_eq!(doc.encode(format).unwrap(), bytes);
            doc.restore_checkpoint(&undo).unwrap();
        }
    }

    fn exercise_direct_footnote_style_alignment(format: DocumentFormat) {
        use ::rhwp::model::raw_provenance::record_digest;
        use crate::ParagraphAlignment::{Center, Left};
        let (seed, note, marker, style, other, (shape, inherited_char)) = direct_footnote_style_fixture();
        let anchor = note.anchor;
        let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
        let before = document.encode(format).unwrap();
        let mut expected_note = note_paragraph(&document.inner.core, note).unwrap().clone();
        let (expected_shape, initial) = document.direct_footnote_style_alignment(note, marker, style).unwrap();
        assert_eq!(document.page_direct_footnote_style_alignment(0, style),
            Ok((note, marker, expected_shape, initial)));
        assert_eq!(document.page_direct_footnote_style_alignment(1, style), Err(UNSUPPORTED));
        let requested = if initial == Center { Left } else { Center };
        assert_eq!(document.set_direct_footnote_style_alignment(note, TextPosition { byte: 0, ..marker },
            style, expected_shape, requested), Err(UNSUPPORTED));
        assert_eq!(document.set_direct_footnote_style_alignment(note, marker, other, expected_shape, requested),
            Err(UNSUPPORTED));
        assert_eq!(document.encode(format).unwrap(), before);
        let checkpoint = document.checkpoint().unwrap();
        assert_eq!(document.set_direct_footnote_style_alignment(note, marker, style, expected_shape, requested),
            Ok(true), "{format:?}");
        let saved = open_document(&document.encode(format).unwrap()).unwrap();
        let (shape_after, _) = saved.paragraph_style_shape_ids(style).unwrap();
        expected_note.para_shape_id = shape_after;
        assert_eq!(record_digest(note_paragraph(&saved.inner.core, note).unwrap()), record_digest(&expected_note));
        assert_eq!(saved.direct_footnote_style_alignment(note, marker, style), Ok((shape_after, requested)));
        assert_eq!(saved.body_note_return_position(note), Ok(marker));
        assert_eq!(saved.paragraph_text(anchor), Ok("앞😀본문"));
        assert_eq!(saved.paragraph_style_shape_ids(other).unwrap(), (shape, inherited_char));
        document.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(document.encode(format).unwrap(), before);
    }

    #[test]
    fn g039_changes_the_live_footnote_style_without_touching_other_owners() {
        use ::rhwp::{
            model::{paragraph::CharShapeRef, raw_provenance::record_digest, style::Alignment},
            wasm_api::HwpDocument,
        };
        use crate::{CellParagraph, CellTextRange, DocumentEdit};

        let mut fixture = new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        let second = BodyParagraph { paragraph: 1, ..first };
        let table_owner = BodyParagraph { paragraph: 2, ..first };
        let core = &mut fixture.inner.core;
        core.insert_text_native(0, 0, 0, "앞😀본문").unwrap();
        core.split_paragraph_native(0, 0, 5, None).unwrap();
        core.insert_text_native(0, 1, 0, "이웃 본문").unwrap();
        core.split_paragraph_native(0, 1, 5, None).unwrap();
        let target_at = TextPosition { paragraph: first, byte: "앞😀".len() };
        let sibling_at = TextPosition { paragraph: second, byte: "이웃".len() };
        let target = fixture.add_body_note(target_at, BodyNoteKind::Footnote).unwrap();
        let sibling = fixture.add_body_note(sibling_at, BodyNoteKind::Footnote).unwrap();
        let core = &mut fixture.inner.core;
        for (note, text) in [(target, "대상 메모😀"), (sibling, "이웃 메모")] {
            core.insert_text_in_footnote_native(0, note.anchor.paragraph, note.control, 0, 2, text).unwrap();
        }
        let style = note_paragraph(core, target).unwrap().style_id;
        let other_style = fixture.create_paragraph_style(style, "G039 다른 소유 스타일").unwrap();
        fixture.apply(DocumentEdit::InsertTable {
            at: TextPosition { paragraph: table_owner, byte: 0 },
            rows: 1, columns: 1,
        }).unwrap();
        let table = fixture.tables_in_paragraph(table_owner).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        fixture.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, "보호 셀").unwrap();

        let core = &mut fixture.inner.core;
        core.set_cell_properties_native(0, table_owner.paragraph, table.control, 0, r#"{"cellProtect":true}"#).unwrap();
        let model = core.document_mut();
        let definition = &model.doc_info.styles[usize::from(style)];
        let old_char = u32::from(definition.char_shape_id);
        let old_para = definition.para_shape_id;
        let direct_char = model.doc_info.char_shapes.iter().enumerate()
            .find(|(id, _)| *id as u32 != old_char).unwrap().0 as u32;
        let section = &mut model.sections[0];
        let mut edited = take_note_paragraph(section, target).unwrap();
        edited.para_shape_id = old_para;
        let final_offset = *edited.char_offsets.last().unwrap();
        edited.char_shapes = vec![
            CharShapeRef { start_pos: 0, char_shape_id: old_char },
            CharShapeRef { start_pos: final_offset, char_shape_id: direct_char },
        ];
        let Control::Footnote(note) = &mut section.paragraphs[first.paragraph].controls[target.control] else { unreachable!() };
        note.paragraphs[0] = edited;
        let Control::Footnote(note) = &mut section.paragraphs[second.paragraph].controls[sibling.control] else { unreachable!() };
        note.paragraphs[0].style_id = other_style;
        note.paragraphs[0].para_shape_id = old_para;
        note.paragraphs[0].char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: old_char }];
        let Control::Table(model_table) = &mut section.paragraphs[table_owner.paragraph].controls[table.control] else { unreachable!() };
        let paragraph = &mut model_table.cells[0].paragraphs[0];
        paragraph.style_id = other_style;
        paragraph.para_shape_id = old_para;
        paragraph.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: old_char }];
        section.raw_stream = None;

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let original = fixture.encode(format).unwrap();
            let source = open_document(&original).unwrap();
            let input = source.inner.core.document();
            let original_shapes = &input.doc_info;
            let old_char_count = original_shapes.char_shapes.len();
            let old_para_count = original_shapes.para_shapes.len();
            let size = original_shapes.char_shapes[old_char as usize].base_size + 100;
            let font_ids = original_shapes.char_shapes[old_char as usize].font_ids;
            let inherited = note_paragraph(&source.inner.core, target).unwrap();
            assert_eq!(inherited.para_shape_id, old_para, "{format:?} inherited source");
            assert_eq!(character_shapes(inherited).unwrap()[0], old_char, "{format:?} inherited source");
            let sibling_model = note_paragraph(&source.inner.core, sibling).unwrap();
            let sibling_shapes = (sibling_model.style_id, sibling_model.para_shape_id, character_shapes(sibling_model));
            assert_eq!((sibling_shapes.0, sibling_shapes.1), (other_style, old_para));
            assert!(sibling_shapes.2.as_ref().unwrap().iter().all(|&id| id == old_char));
            let cell_model = super::super::resolve_cell_paragraph(&source.inner.core, cell).unwrap();
            assert!(cell_model.cell.cell_protect());
            assert_eq!(cell_model.paragraph.style_id, other_style);
            assert_eq!(cell_model.paragraph.para_shape_id, old_para);
            assert_eq!(cell_model.paragraph.char_shapes[0].char_shape_id, old_char);
            let cell_shapes = character_shapes(cell_model.paragraph);

            let mut engine = HwpDocument::new(&original).unwrap();
            assert!(engine.update_style_shapes(u32::from(style), &format!(r#"{{"fontSize":{size}}}"#), r#"{"alignment":"center"}"#));
            let bytes = match format {
                DocumentFormat::Hwp => engine.export_hwp().unwrap(),
                DocumentFormat::Hwpx => engine.export_hwpx().unwrap(),
            };
            let parsed = open_document(&bytes).unwrap();
            let mut saved = open_document(&parsed.encode(format).unwrap()).unwrap();
            let model = saved.inner.core.document();
            let resources = &model.doc_info;
            let changed = &resources.styles[usize::from(style)];
            let paragraph = note_paragraph(&saved.inner.core, target).unwrap();
            assert_eq!(paragraph.style_id, style);
            assert_eq!(paragraph.para_shape_id, changed.para_shape_id, "{format:?} propagation");
            assert_eq!(resources.para_shapes[usize::from(changed.para_shape_id)].alignment, Alignment::Center);
            assert_eq!(resources.char_shapes[usize::from(changed.char_shape_id)].base_size, size);
            assert_eq!(resources.char_shapes[usize::from(changed.char_shape_id)].font_ids, font_ids);
            let runs = character_shapes(paragraph).unwrap();
            assert_eq!((runs[0], *runs.last().unwrap()), (u32::from(changed.char_shape_id), direct_char));

            assert_eq!(resources.char_shapes.len(), old_char_count + 1);
            assert_eq!(resources.para_shapes.len(), old_para_count + 1);
            assert_eq!(record_digest(&&resources.char_shapes[..old_char_count]), record_digest(&original_shapes.char_shapes));
            assert_eq!(record_digest(&&resources.para_shapes[..old_para_count]), record_digest(&original_shapes.para_shapes));
            assert_eq!(record_digest(&resources.font_faces), record_digest(&original_shapes.font_faces));
            for (index, definition) in resources.styles.iter().enumerate().filter(|(id, _)| *id != usize::from(style)) {
                assert_eq!(record_digest(definition), record_digest(&original_shapes.styles[index]));
            }
            let other = note_paragraph(&saved.inner.core, sibling).unwrap();
            assert_eq!((other.style_id, other.para_shape_id, character_shapes(other)), sibling_shapes);
            let protected = super::super::resolve_cell_paragraph(&saved.inner.core, cell).unwrap();
            assert!(protected.cell.cell_protect());
            assert_eq!(character_shapes(protected.paragraph), cell_shapes);

            assert_eq!(saved.body_notes(first).unwrap(), [target]);
            assert_eq!(saved.body_notes(second).unwrap(), [sibling]);
            assert!(saved.body_note_view_text(target).unwrap().ends_with("대상 메모😀"));
            assert!(saved.body_note_view_text(sibling).unwrap().ends_with("이웃 메모"));
            assert_eq!(saved.body_note_return_position(target), Ok(target_at));
            assert_eq!(saved.body_note_return_position(sibling), Ok(sibling_at));
            assert_eq!(saved.paragraph_text(first), Ok("앞😀본문"));
            assert_eq!(saved.paragraph_text(second), Ok("이웃 본문"));
            assert_eq!(saved.cell_paragraph_text(cell), Ok("보호 셀"));
            let before_failure = saved.encode(format).unwrap();
            assert_eq!(saved.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, "거절"),
                Err(EditDocumentError::UnsupportedContent));
            assert_eq!(saved.encode(format).unwrap(), before_failure);
            let selection = saved.body_note_view_text(target).unwrap().find("대상").unwrap();
            let checkpoint = saved.checkpoint().unwrap();
            let receipt = saved.replace_body_note_text(target, selection..selection + "대상".len(), "선택").unwrap();
            assert!(receipt.changed);
            assert_eq!(receipt.return_to, target_at);
            assert!(saved.body_note_view_text(target).unwrap().ends_with("선택 메모😀"));
            assert!(saved.body_note_view_text(sibling).unwrap().ends_with("이웃 메모"));
            assert_eq!(saved.cell_paragraph_text(cell), Ok("보호 셀"));
            saved.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(saved.encode(format).unwrap(), before_failure);
            assert_eq!(fixture.encode(format).unwrap(), original);
        }
    }

    #[test]
    fn navigates_same_kind_across_pages_after_reopening() {
        let mut fixture = new_document(NewDocument::default()).unwrap();
        let core = &mut fixture.inner.core;
        core.insert_text_native(0, 0, 0, "가😀나다둘째쪽").unwrap();
        core.insert_section_break_native(0, 0, 4).unwrap();
        for section in 0..2 {
            core.insert_footnote_native(section, 0, 1).unwrap();
            core.insert_endnote_native(section, 0, 2).unwrap();
        }
        for section in 0..2 {
            let notes = fixture.body_notes(BodyParagraph { section, paragraph: 0 }).unwrap();
            for note in notes {
                fixture.inner.core.insert_text_in_footnote_native(section, 0, note.control, 0, 2, "원문").unwrap();
            }
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&fixture.encode(format).unwrap()).unwrap();
            assert!(document.inner.core.page_count() >= 2);
            let first = document.body_notes(BodyParagraph { section: 0, paragraph: 0 }).unwrap();
            let second = document.body_notes(BodyParagraph { section: 1, paragraph: 0 }).unwrap();
            assert_eq!((first.len(), second.len()), (2, 2));
            let original = document.encode(format).unwrap();
            for (&from, &to) in first.iter().zip(&second) {
                assert_eq!(document.adjacent_body_note(from, true), Ok(Some(to)));
                assert_eq!(document.adjacent_body_note(to, false), Ok(Some(from)));
                assert_eq!(document.adjacent_body_note(from, false), Ok(None));
                assert_eq!(document.adjacent_body_note(to, true), Ok(None));
                let forged = BodyNoteAddress { paragraph: usize::MAX, ..from };
                assert_eq!(document.adjacent_body_note(forged, true), Err(BodyNoteError::NoteNotFound));
                assert_eq!(document.replace_body_note_text(from, usize::MAX..usize::MAX, "x"), Err(BodyNoteError::InvalidRange));
            }
            assert_eq!(document.paragraph_text(BodyParagraph { section: 0, paragraph: 0 }).unwrap(), "가😀나다");
            assert!(document.encode(format).unwrap() == original);
            let target = first[0];
            let old = document.body_note_text(target).unwrap();
            let start = old.find("원문").unwrap();
            let receipt = document.replace_body_note_text(target, start..start + "원문".len(), "새😀").unwrap();
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert!(reopened.inner.core.page_count() >= 2);
            assert_eq!(reopened.body_note_return_position(target), Ok(receipt.return_to));
            assert_eq!(reopened.adjacent_body_note(target, true), Ok(Some(second[0])));
            assert!(reopened.body_note_text(target).unwrap().ends_with("새😀"));
            for sibling in [first[1], second[0], second[1]] {
                assert!(reopened.body_note_text(sibling).unwrap().ends_with("원문"));
            }
        }
    }

    #[test]
    fn inserted_footnote_uses_the_named_style_after_the_index_moves() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let core = &mut document.inner.core;
        core.insert_text_native(0, 0, 0, "본문").unwrap();
        core.split_paragraph_native(0, 0, "본문".chars().count(), None).unwrap();
        let info = &mut core.document_mut().doc_info;
        let previous_index = info.styles.iter().position(|style| {
            style.style_type == 0 && (style.local_name == "각주" || style.english_name.eq_ignore_ascii_case("Footnote"))
        }).unwrap();
        let named = info.styles[previous_index].clone();
        info.styles[previous_index].local_name = "다른 문단 스타일".into();
        info.styles[previous_index].english_name = "Relocated note placeholder".into();
        info.styles[previous_index].raw_data = None;
        let new_index = u8::try_from(info.styles.len()).unwrap();
        assert_ne!(new_index, 11);
        info.styles.push(named.clone());
        info.raw_stream_dirty = true;

        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            for (local, english) in [("각주", "Note"), ("주석", "fOoTnOtE")] {
                let style = &mut document.inner.core.document_mut().doc_info.styles[new_index as usize];
                style.local_name = local.into();
                style.english_name = english.into();
                style.raw_data = None;
                let original = document.encode(format).unwrap();
                let mut input = open_document(&original).unwrap();
                let at = TextPosition { paragraph: anchor, byte: "본".len() };
                let resources = document_resource_state(input.inner.core.document());
                let address = input.add_body_note(at, BodyNoteKind::Footnote).unwrap();
                let empty = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 1 }, byte: 0 };
                assert_eq!(input.paragraph_text(empty.paragraph), Ok(""));
                let before_empty = input.encode(format).unwrap();
                let checkpoint = input.checkpoint().unwrap();
                assert!(input.add_body_note(empty, BodyNoteKind::Endnote).is_ok());
                input.restore_checkpoint(&checkpoint).unwrap();
                assert_eq!(input.encode(format).unwrap(), before_empty);
                let checkpoint = input.checkpoint().unwrap();
                let empty_note = input.add_body_note(empty, BodyNoteKind::Footnote).unwrap();
                assert!(document_resource_state(input.inner.core.document()) == resources);
                let reopened = open_document(&input.encode(format).unwrap()).unwrap();
                let paragraph = note_paragraph(&reopened.inner.core, address).unwrap();
                assert_eq!(paragraph.style_id, new_index);
                let info = &reopened.inner.core.document().doc_info;
                let stored = &info.styles[new_index as usize];
                assert_eq!((stored.local_name.as_str(), stored.english_name.as_str()), (local, english));
                assert_eq!(stored.para_shape_id, named.para_shape_id);
                assert_eq!(stored.char_shape_id, named.char_shape_id);
                assert_eq!(reopened.body_note_return_position(address).unwrap(), at);
                assert_eq!(reopened.body_notes(empty.paragraph).unwrap(), [empty_note]);
                assert_eq!(note_paragraph(&reopened.inner.core, empty_note).unwrap().style_id, new_index);
                assert_eq!(reopened.body_note_return_position(empty_note).unwrap(), empty);
                assert_eq!(reopened.paragraph_text(empty.paragraph), Ok(""));
                input.restore_checkpoint(&checkpoint).unwrap();
                assert_eq!(input.encode(format).unwrap(), before_empty);
            }
        }
    }

    #[test]
    fn invalid_named_footnote_style_preserves_document_and_checkpoint() {
        let mut fixture = new_document(NewDocument::default()).unwrap();
        fixture.inner.core.insert_text_native(0, 0, 0, "본문").unwrap();
        let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: "본".len() };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let source = fixture.encode(format).unwrap();
            for invalid in ["unnamed", "renamed", "duplicate", "wrong type", "style index", "paragraph reference", "character reference"] {
                let mut doc = open_document(&source).unwrap();
                let info = &mut doc.inner.core.document_mut().doc_info;
                let index = info.styles.iter().position(|style| {
                    style.local_name == "각주" || style.english_name.eq_ignore_ascii_case("Footnote")
                }).unwrap();
                let named = info.styles[index].clone();
                let style = &mut info.styles[index];
                style.raw_data = None;
                match invalid {
                    "unnamed" => {
                        style.local_name.clear();
                        style.english_name.clear();
                    }
                    "renamed" => {
                        style.local_name = "주석".into();
                        style.english_name = "Notes".into();
                    }
                    "duplicate" => info.styles.push(named),
                    "wrong type" => style.style_type = 1,
                    "style index" => {
                        style.local_name = "주석".into();
                        style.english_name = "Notes".into();
                        let padding = style.clone();
                        info.styles.resize(256, padding);
                        info.styles.push(named);
                    }
                    "paragraph reference" => style.para_shape_id = u16::MAX,
                    "character reference" => style.char_shape_id = u16::MAX,
                    _ => unreachable!(),
                }
                info.raw_stream_dirty = true;
                let resources = document_resource_state(doc.inner.core.document());
                let before = doc.encode(format).unwrap();
                if let Some(directory) = std::env::var_os("JUEONY_G100_FIXTURES") {
                    let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
                    let file = format!("{}.{extension}", invalid.replace(' ', "-"));
                    std::fs::write(std::path::PathBuf::from(directory).join(file), &before).unwrap();
                }
                let checkpoint = doc.checkpoint().unwrap();
                assert_eq!(doc.add_body_note(at, BodyNoteKind::Footnote), Err(BodyNoteError::UpdateFailed), "{format:?} {invalid}");
                assert_eq!(doc.encode(format).unwrap(), before, "{format:?} {invalid}");
                assert!(document_resource_state(doc.inner.core.document()) == resources, "{format:?} {invalid}");
                assert!(doc.body_notes(at.paragraph).unwrap().is_empty());
                doc.restore_checkpoint(&checkpoint).unwrap();
                assert_eq!(doc.encode(format).unwrap(), before);
            }
        }
    }

    #[test]
    fn body_note_edit_preserves_owner_sibling_text_style_and_checkpoint() {
        let mut fixture = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let core = &mut fixture.inner.core;
        core.insert_text_native(0, 0, 0, "가😀나다").unwrap();
        core.insert_footnote_native(0, 0, 2).unwrap();
        core.insert_footnote_native(0, 0, 4).unwrap();
        let addresses = fixture.body_notes(anchor).unwrap();
        assert_eq!(addresses.len(), 2);
        for (address, text) in addresses.iter().copied().zip(["각주😀끝", "다른 각주"]) {
            fixture.inner.core.insert_text_in_footnote_native(0, 0, address.control, 0, 2, text).unwrap();
        }
        let model = fixture.inner.core.document_mut();
        assert!(model.doc_info.char_shapes.len() >= 2);
        let Control::Footnote(note) = &mut model.sections[0].paragraphs[0].controls[addresses[0].control] else {
            panic!("body control is a footnote");
        };
        let paragraph = &mut note.paragraphs[0];
        let initial = paragraph.char_shapes[0].char_shape_id;
        let marker = paragraph.text.chars().position(|ch| ch == '😀').unwrap();
        paragraph.char_shapes.push(::rhwp::model::paragraph::CharShapeRef {
            start_pos: paragraph.char_offsets[marker],
            char_shape_id: u32::from(initial == 0),
        });

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = fixture.encode(format).unwrap();
            let mut document = open_document(&bytes).unwrap();
            let notes = document.body_notes(anchor).unwrap();
            let first = notes[0];
            let sibling = document.body_note_text(notes[1]).unwrap().to_owned();
            let text = document.body_note_text(first).unwrap().to_owned();
            let start = text.find('😀').unwrap();
            let end = start + '😀'.len_utf8();
            let before = note_paragraph(&document.inner.core, first).unwrap();
            let initial_styles = character_shapes(before).unwrap();
            let paragraph_style = (before.style_id, before.para_shape_id);
            let return_to = TextPosition { paragraph: anchor, byte: "가😀".len() };
            assert_eq!(document.body_note_return_position(first), Ok(return_to));
            assert!(document.caret_rect(return_to).is_ok());
            let wrong_kind = BodyNoteAddress { kind: BodyNoteKind::Endnote, ..first };
            assert_eq!(document.body_note_text(wrong_kind), Err(BodyNoteError::NoteNotFound));
            assert_eq!(document.replace_body_note_text(first, start + 1..end, "x"), Err(BodyNoteError::InvalidRange));
            let checkpoint = document.checkpoint().unwrap();
            let applied = document.replace_body_note_text(first, start..end, "한🙂").unwrap();
            assert_eq!(applied, AppliedBodyNoteEdit { changed: true, caret_byte: start + "한🙂".len(), return_to });
            let edited_bytes = document.encode(format).unwrap();
            let reopened = open_document(&edited_bytes).unwrap();
            let mut expected = text.clone();
            expected.replace_range(start..end, "한🙂");
            assert_eq!(reopened.body_notes(anchor).unwrap(), notes);
            assert_eq!(reopened.body_note_text(first).unwrap(), expected);
            assert_eq!(reopened.body_note_text(notes[1]).unwrap(), sibling);
            assert_eq!(reopened.body_note_return_position(first), Ok(return_to));
            let after = note_paragraph(&reopened.inner.core, first).unwrap();
            assert_eq!((after.style_id, after.para_shape_id), paragraph_style);
            let mut expected_styles = initial_styles;
            let scalar = text[..start].chars().count();
            assert_ne!(expected_styles[scalar - 1], expected_styles[scalar]);
            let inherited = expected_styles[scalar - 1];
            expected_styles.splice(scalar..scalar + 1, [inherited, inherited]);
            assert_eq!(character_shapes(after).unwrap(), expected_styles);
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.body_note_text(first).unwrap(), text);
            assert_eq!(document.body_note_text(notes[1]).unwrap(), sibling);
            assert_eq!(document.body_note_return_position(first), Ok(return_to));
        }
    }
}
